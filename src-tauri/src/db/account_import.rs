//! 科目表批量导入：把金蝶导出的科目表「粘贴 + 预览 + 确认」进本地科目表。
//!
//! 规格：`docs/spec/master-data/account_bulk_import.md`。
//! 只新增、不覆盖；层级由编码前缀推断；末级标记自动重算。

use std::collections::{HashMap, HashSet};
use std::path::Path;

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use super::system::now_iso;

/// 解析出来的一行；校验未通过时 `error` 非空，其余字段保留原样便于界面回显。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ParsedAccountRow {
    pub line_no: usize,
    pub raw: String,
    pub code: String,
    pub name: String,
    /// asset / liability / equity / cost / profit_loss
    pub account_type: String,
    /// debit / credit / auto
    pub balance_direction: String,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AccountImportFailure {
    pub line_no: usize,
    pub raw: String,
    pub reason: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AccountImportReport {
    pub added: Vec<String>,
    pub skipped: Vec<String>,
    pub failed: Vec<AccountImportFailure>,
}

/// 类别词 → `accounts.account_type`。兼容金蝶的「资产类 / 损益类」写法。
fn map_account_type(token: &str) -> Option<&'static str> {
    let t = token.trim().trim_end_matches('类');
    match t {
        "资产" | "asset" => Some("asset"),
        "负债" | "liability" => Some("liability"),
        "权益" | "所有者权益" | "equity" => Some("equity"),
        "成本" | "cost" => Some("cost"),
        "损益" | "profit_loss" => Some("profit_loss"),
        _ => None,
    }
}

/// 方向词 → `accounts.balance_direction`。
fn map_balance_direction(token: &str) -> Option<&'static str> {
    match token.trim() {
        "借" | "借方" | "debit" => Some("debit"),
        "贷" | "贷方" | "credit" => Some("credit"),
        "自动" | "auto" => Some("auto"),
        _ => None,
    }
}

/// 按行切字段：含 Tab 按 Tab、含逗号按逗号、否则按连续空白。
fn split_fields(line: &str) -> Vec<String> {
    let parts: Vec<String> = if line.contains('\t') {
        line.split('\t').map(|s| s.trim().to_string()).collect()
    } else if line.contains(',') || line.contains('，') {
        line.split([',', '，'])
            .map(|s| s.trim().to_string())
            .collect()
    } else {
        line.split_whitespace().map(|s| s.to_string()).collect()
    };
    parts.into_iter().filter(|s| !s.is_empty()).collect()
}

fn validate_code(code: &str) -> Result<(), String> {
    if code.is_empty() {
        return Err("科目编码为空".to_string());
    }
    if !code.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return Err(format!("科目编码只能包含数字与小数点: {code}"));
    }
    if !code.chars().any(|c| c.is_ascii_digit()) {
        return Err(format!("科目编码不合法: {code}"));
    }
    Ok(())
}

/// 表头 / 合计行里的固定词：命中就静默跳过，不计入失败。
const NOISE_WORDS: [&str; 8] = [
    "期间",
    "科目代码",
    "科目名称",
    "科目",
    "合计",
    "小计",
    "总计",
    "币别",
];

/// 形如科目编码：只含数字与小数点、至少 4 位、不以点开头或结尾。
fn looks_like_code(field: &str) -> bool {
    field.len() >= 4
        && !field.starts_with('.')
        && !field.ends_with('.')
        && field.chars().all(|c| c.is_ascii_digit() || c == '.')
        && field.chars().any(|c| c.is_ascii_digit())
}

/// 形如金额：只含数字、小数点、千分位逗号或负号。
fn looks_like_amount(field: &str) -> bool {
    !field.is_empty()
        && field
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-'))
        && field.chars().any(|c| c.is_ascii_digit())
}

/// 按编码首位推断类别（行内没写类别时用）。
///
/// 金蝶「科目余额表」不带类别列，只能靠编码规则：
/// `1` 资产、`2` 负债、`3` 权益、`4` 成本（企业会计准则）、
/// `5` 损益（小企业会计准则）、`6` 损益（企业会计准则）。
fn guess_account_type(code: &str) -> Option<&'static str> {
    match code.chars().next()? {
        '1' => Some("asset"),
        '2' => Some("liability"),
        '3' => Some("equity"),
        '4' => Some("cost"),
        '5' | '6' => Some("profit_loss"),
        _ => None,
    }
}

/// 纯解析，不触库。空行 / 表头 / 合计行忽略；非法行保留并带 `error`。
///
/// 兼容金蝶「科目余额表」整行粘贴：编码从**前三个字段**里找（第一列常是「期间」），
/// 名称取编码之后的连续字段，遇到金额列即停——因此
/// `9 / 1001 / 库存现金 / 672784.71 / …` 能正确解析。
pub fn parse_account_lines(text: &str) -> Vec<ParsedAccountRow> {
    let mut rows = Vec::new();
    for (idx, raw_line) in text.lines().enumerate() {
        let line_no = idx + 1;
        let raw = raw_line.trim();
        if raw.is_empty() {
            continue;
        }
        let fields = split_fields(raw);
        if fields.is_empty() {
            continue;
        }

        // 表头 / 合计行：命中固定词直接跳过，避免污染「失败」列表
        let is_noise = fields.iter().any(|f| {
            let compact: String = f.chars().filter(|c| !c.is_whitespace()).collect();
            NOISE_WORDS.contains(&compact.as_str())
        });
        if is_noise {
            continue;
        }

        let code_index = fields
            .iter()
            .take(3)
            .position(|f| looks_like_code(f))
            .unwrap_or(0);
        let code = fields[code_index].clone();
        let mut rest: Vec<String> = fields[code_index + 1..]
            .iter()
            .take_while(|f| !looks_like_amount(f))
            .cloned()
            .collect();

        // 从尾部最多剥两个词，识别「类别」「方向」；要求剩下至少一个词才是名称，
        // 避免把名字本身叫「成本」的科目误判成类别。
        let mut account_type = None;
        let mut balance_direction = None;
        for _ in 0..2 {
            if rest.len() < 2 {
                break;
            }
            let last = rest.last().map(|s| s.as_str()).unwrap_or_default();
            if account_type.is_none() {
                if let Some(t) = map_account_type(last) {
                    account_type = Some(t);
                    rest.pop();
                    continue;
                }
            }
            if balance_direction.is_none() {
                if let Some(d) = map_balance_direction(last) {
                    balance_direction = Some(d);
                    rest.pop();
                    continue;
                }
            }
            break;
        }

        let name = rest.join(" ").trim().to_string();
        let error = validate_code(&code)
            .err()
            .or_else(|| name.is_empty().then(|| "科目名称为空".to_string()));

        rows.push(ParsedAccountRow {
            line_no,
            raw: raw.to_string(),
            account_type: account_type
                .or_else(|| guess_account_type(&code))
                .unwrap_or("asset")
                .to_string(),
            balance_direction: balance_direction.unwrap_or("auto").to_string(),
            code,
            name,
            error,
        });
    }
    rows
}

/// 科目表文本文件的体积上限：真实科目表几百行，5 MB 已经远超合理范围。
pub const MAX_ACCOUNT_FILE_BYTES: u64 = 5 * 1024 * 1024;

/// 读取科目表文本文件（`.tsv` / `.csv` / `.txt`），只接受 UTF-8。
///
/// 拒绝而非猜测：金蝶导出的 CSV 默认是 GBK，静默按错误编码解码会得到乱码科目名，
/// 比直接报错危险得多，因此这里只做校验并把处置办法写进错误信息。
pub fn read_account_text(path: &Path) -> Result<String, String> {
    let meta =
        std::fs::metadata(path).map_err(|e| format!("打不开文件 {}：{e}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("不是文件：{}", path.display()));
    }
    if meta.len() > MAX_ACCOUNT_FILE_BYTES {
        return Err(format!(
            "文件过大（{} KB），科目表文本不应超过 {} MB",
            meta.len() / 1024,
            MAX_ACCOUNT_FILE_BYTES / 1024 / 1024
        ));
    }

    let bytes = std::fs::read(path).map_err(|e| format!("读取文件失败：{e}"))?;
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        return Err("文件是 UTF-16 编码，请另存为「UTF-8」后再导入".to_string());
    }
    let text = String::from_utf8(bytes).map_err(|_| {
        "文件不是 UTF-8 编码。金蝶导出的 CSV 多为 GBK：请在 Excel/金蝶里「另存为」\
         UTF-8 编码的 CSV 或 TSV 后再导入"
            .to_string()
    })?;
    Ok(text.trim_start_matches('\u{feff}').to_string())
}

/// 写入科目表：只新增、不覆盖，父级按编码前缀推断，末级标记重算。
pub fn import_accounts(
    conn: &Connection,
    rows: &[ParsedAccountRow],
) -> Result<AccountImportReport, String> {
    let mut report = AccountImportReport::default();

    let mut existing: HashMap<String, String> = HashMap::new();
    {
        let mut stmt = conn
            .prepare("SELECT code, id FROM accounts")
            .map_err(|e| format!("读取既有科目失败: {e}"))?;
        let iter = stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|e| format!("读取既有科目失败: {e}"))?;
        for item in iter {
            let (code, id) = item.map_err(|e| format!("读取既有科目失败: {e}"))?;
            existing.insert(code, id);
        }
    }

    // 1) 校验 + 去重（库内已有 / 本批重复）
    let mut accepted: Vec<&ParsedAccountRow> = Vec::new();
    let mut accepted_codes: HashSet<String> = HashSet::new();
    for row in rows {
        if let Some(reason) = &row.error {
            report.failed.push(AccountImportFailure {
                line_no: row.line_no,
                raw: row.raw.clone(),
                reason: reason.clone(),
            });
            continue;
        }
        if existing.contains_key(&row.code) || accepted_codes.contains(&row.code) {
            report.skipped.push(row.code.clone());
            continue;
        }
        accepted_codes.insert(row.code.clone());
        accepted.push(row);
    }

    // 2) 父级按编码前缀推断：父级必须在「既有 ∪ 本批」里；父级先写，避免外键失败
    let mut known_codes_hash: HashSet<String> = existing.keys().cloned().collect();
    known_codes_hash.extend(accepted_codes.iter().cloned());
    accepted.sort_by(|a, b| a.code.len().cmp(&b.code.len()).then(a.code.cmp(&b.code)));

    let mut parent_of: HashMap<String, Option<String>> = HashMap::new();
    for row in &accepted {
        let mut best: Option<&String> = None;
        for candidate in &known_codes_hash {
            let is_prefix = candidate.len() < row.code.len()
                && candidate.len() >= 4
                && row.code.starts_with(candidate.as_str());
            if !is_prefix {
                continue;
            }
            if best.map(|b| b.len() < candidate.len()).unwrap_or(true) {
                best = Some(candidate);
            }
        }
        parent_of.insert(row.code.clone(), best.cloned());
    }

    // 3) 单事务写入（任一行失败整体回滚，不留半张科目表）
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| format!("开启事务失败: {e}"))?;
    let now = now_iso();
    let mut new_ids: HashMap<String, String> = HashMap::new();
    for row in &accepted {
        let id = uuid::Uuid::new_v4().to_string();
        new_ids.insert(row.code.clone(), id.clone());
    }

    for row in &accepted {
        let id = new_ids
            .get(&row.code)
            .cloned()
            .ok_or_else(|| "内部错误: 缺少科目 id".to_string())?;
        let parent_id = parent_of
            .get(&row.code)
            .cloned()
            .flatten()
            .map(|code| {
                existing
                    .get(&code)
                    .or_else(|| new_ids.get(&code))
                    .cloned()
                    .unwrap_or_default()
            })
            .filter(|id| !id.is_empty());
        let is_leaf = if accepted_codes.iter().any(|child| {
            child.len() > row.code.len() && child.len() >= 4 && child.starts_with(row.code.as_str())
        }) {
            0
        } else {
            1
        };
        tx.execute(
            "INSERT INTO accounts
             (id, code, name, parent_id, account_type, balance_direction, is_leaf, is_active, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8, ?8)",
            params![
                id,
                row.code,
                row.name,
                parent_id,
                row.account_type,
                row.balance_direction,
                is_leaf,
                now
            ],
        )
        .map_err(|e| format!("写入科目 {} 失败: {e}", row.code))?;
        report.added.push(row.code.clone());
    }

    // 4) 既有科目成为父级时重算末级标记
    for (child_code, parent_code) in parent_of
        .iter()
        .filter_map(|(c, p)| p.as_ref().map(|p| (c, p)))
    {
        let _ = child_code;
        if existing.contains_key(parent_code) {
            tx.execute(
                "UPDATE accounts SET is_leaf = 0, updated_at = ?1 WHERE code = ?2 AND is_leaf <> 0",
                params![now, parent_code],
            )
            .map_err(|e| format!("更新末级标记失败: {e}"))?;
        }
    }

    tx.commit().map_err(|e| format!("提交事务失败: {e}"))?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_db;

    fn insert_existing(conn: &Connection, code: &str, name: &str) {
        conn.execute(
            "INSERT INTO accounts
             (id, code, name, parent_id, account_type, balance_direction, is_leaf, is_active, created_at, updated_at)
             VALUES (?1, ?2, ?3, NULL, 'asset', 'auto', 1, 1, '2026-01-01', '2026-01-01')",
            params![format!("id-{code}"), code, name],
        )
        .expect("插入既有科目失败");
    }

    fn account_row(conn: &Connection, code: &str) -> (Option<String>, String, i64) {
        conn.query_row(
            "SELECT parent_id, name, is_leaf FROM accounts WHERE code = ?1",
            params![code],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .expect("查询科目失败")
    }

    fn account_id(conn: &Connection, code: &str) -> String {
        conn.query_row(
            "SELECT id FROM accounts WHERE code = ?1",
            params![code],
            |row| row.get(0),
        )
        .expect("查询科目 id 失败")
    }

    #[test]
    fn parses_tab_comma_and_space_separators() {
        let tab = parse_account_lines("1002\t银行存款\t资产\t借\n");
        let comma = parse_account_lines("1002,银行存款,资产,借\n");
        let space = parse_account_lines("1002 银行存款 资产 借\n");

        for rows in [&tab, &comma, &space] {
            assert_eq!(rows.len(), 1, "应解析出 1 行: {rows:?}");
            let row = &rows[0];
            assert_eq!(row.code, "1002");
            assert_eq!(row.name, "银行存款");
            assert_eq!(row.account_type, "asset");
            assert_eq!(row.balance_direction, "debit");
            assert!(row.error.is_none(), "不应有错误: {:?}", row.error);
        }
    }

    #[test]
    fn defaults_type_and_direction_when_missing() {
        let rows = parse_account_lines("1001 库存现金");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].account_type, "asset");
        assert_eq!(rows[0].balance_direction, "auto");
        assert_eq!(rows[0].name, "库存现金");
        assert!(rows[0].error.is_none());
    }

    #[test]
    fn keeps_name_that_looks_like_a_type_word() {
        let rows = parse_account_lines("5001 成本");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].name, "成本", "单词名称不应被当成类别");
        assert_eq!(
            rows[0].account_type, "profit_loss",
            "5 开头按小企业会计准则推断为损益类"
        );
    }

    #[test]
    fn parses_full_kingdee_balance_sheet_row() {
        // 金蝶「科目余额表」整行粘贴：期间、科目代码、科目名称、期初/本期/期末金额
        let rows = parse_account_lines("9\t1001\t库存现金\t672784.71\t109531\t672784.71\n");
        assert_eq!(rows.len(), 1, "{rows:?}");
        let row = &rows[0];
        assert_eq!(row.code, "1001");
        assert_eq!(row.name, "库存现金", "金额列不得混进名称");
        assert!(row.error.is_none(), "{:?}", row.error);
    }

    #[test]
    fn skips_header_and_total_rows() {
        let text = "期间\t科目代码\t科目名称\n\
                    9\t1001\t库存现金\n\
                    9\t\t合   计\n";
        let rows = parse_account_lines(text);
        assert_eq!(rows.len(), 1, "表头与合计行应静默跳过: {rows:?}");
        assert_eq!(rows[0].code, "1001");
    }

    #[test]
    fn reads_utf8_file_and_strips_bom() {
        let dir = tempfile::tempdir().expect("临时目录");
        let path = dir.path().join("accounts.tsv");
        std::fs::write(
            &path,
            "\u{feff}期间\t科目代码\t科目名称\n9\t1001\t库存现金\n",
        )
        .expect("写入");

        let text = read_account_text(&path).expect("读取失败");
        assert!(!text.starts_with('\u{feff}'), "BOM 应被剥掉");
        let rows = parse_account_lines(&text);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].code, "1001");
    }

    #[test]
    fn rejects_non_utf8_file_with_encoding_hint() {
        let dir = tempfile::tempdir().expect("临时目录");
        let path = dir.path().join("gbk.csv");
        // GBK 编码的「库存现金」
        std::fs::write(&path, [0xBF, 0xE2, 0xB4, 0xE6, 0xCF, 0xD6, 0xBD, 0xF0]).expect("写入");

        let err = read_account_text(&path).expect_err("应拒绝非 UTF-8");
        assert!(err.contains("UTF-8"), "{err}");
        assert!(err.contains("GBK"), "错误信息应给出处置办法: {err}");
    }

    #[test]
    fn rejects_oversized_account_file() {
        let dir = tempfile::tempdir().expect("临时目录");
        let path = dir.path().join("huge.tsv");
        std::fs::write(&path, vec![b'1'; (MAX_ACCOUNT_FILE_BYTES + 1) as usize]).expect("写入");

        let err = read_account_text(&path).expect_err("应拒绝超大文件");
        assert!(err.contains("过大"), "{err}");
    }

    #[test]
    fn reads_real_kingdee_fixture_from_disk() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("无父目录")
            .join("tests/sample_data/accounts/202609_kingdee_accounts.tsv");
        let text = read_account_text(&path).expect("读取样表失败");
        assert_eq!(parse_account_lines(&text).len(), 86);
    }

    #[test]
    fn imports_real_kingdee_account_sheet_fixture() {
        // 脱敏后的真实科目余额表（2026-09，月满悦）：只保留 期间/科目代码/科目名称
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("CARGO_MANIFEST_DIR 无父目录")
            .join("tests/sample_data/accounts/202609_kingdee_accounts.tsv");
        let text = std::fs::read_to_string(&path).expect("读取科目样表失败");

        let rows = parse_account_lines(&text);
        let failures: Vec<&ParsedAccountRow> = rows.iter().filter(|r| r.error.is_some()).collect();
        assert!(failures.is_empty(), "不应有解析失败行: {failures:?}");

        let conn = test_db();
        let report = import_accounts(&conn, &rows).expect("导入失败");
        assert_eq!(
            report.added.len(),
            86,
            "样表共 86 个科目: {:?}",
            report.failed
        );
        assert!(report.failed.is_empty(), "{:?}", report.failed);
        assert!(report.skipped.is_empty(), "{:?}", report.skipped);

        // 层级：1002 银行存款 → 100201 民生银行某支行
        let bank_id = account_id(&conn, "1002");
        let (bank_child_parent, _, bank_leaf) = account_row(&conn, "100201");
        assert_eq!(bank_child_parent.as_deref(), Some(bank_id.as_str()));
        assert_eq!(bank_leaf, 1);
        let (_, _, bank_is_leaf) = account_row(&conn, "1002");
        assert_eq!(bank_is_leaf, 0, "有子科目后不再是末级");

        // 三级层级：221104 社会保险费 → 22110401 养老保险
        let social_id = account_id(&conn, "221104");
        let (pension_parent, _, pension_leaf) = account_row(&conn, "22110401");
        assert_eq!(pension_parent.as_deref(), Some(social_id.as_str()));
        assert_eq!(pension_leaf, 1);

        // 类别按编码首位推断
        let types = |code: &str| -> String {
            conn.query_row(
                "SELECT account_type FROM accounts WHERE code = ?1",
                params![code],
                |r| r.get(0),
            )
            .expect("查询类别失败")
        };
        assert_eq!(types("1001"), "asset");
        assert_eq!(types("2203"), "liability");
        assert_eq!(types("3103"), "equity");
        assert_eq!(types("5401"), "profit_loss");
        assert_eq!(types("5603"), "profit_loss");
    }

    #[test]
    fn infers_parent_by_code_prefix_and_recomputes_leaf() {
        let conn = test_db();
        let rows = parse_account_lines("1001 库存现金\n100101 现金-人民币\n");
        let report = import_accounts(&conn, &rows).expect("导入失败");
        assert_eq!(report.added.len(), 2, "{report:?}");

        let parent_id = account_id(&conn, "1001");
        let (child_parent, _, child_leaf) = account_row(&conn, "100101");
        assert_eq!(child_parent.as_deref(), Some(parent_id.as_str()));
        assert_eq!(child_leaf, 1, "子科目自身应是末级");
        let (parent_of_parent, _, parent_is_leaf) = account_row(&conn, "1001");
        assert_eq!(parent_of_parent, None);
        assert_eq!(parent_is_leaf, 0, "成为父级后不再是末级");
    }

    #[test]
    fn existing_parent_leaf_flag_is_recomputed() {
        let conn = test_db();
        insert_existing(&conn, "1001", "库存现金");
        let rows = parse_account_lines("100101 现金-人民币\n");
        import_accounts(&conn, &rows).expect("导入失败");

        let (_, _, parent_is_leaf) = account_row(&conn, "1001");
        assert_eq!(parent_is_leaf, 0, "既有科目成为父级后也要重算末级标记");
    }

    #[test]
    fn never_overwrites_existing_code() {
        let conn = test_db();
        insert_existing(&conn, "1001", "库存现金(旧)");
        let rows = parse_account_lines("1001 库存现金\n");
        let report = import_accounts(&conn, &rows).expect("导入失败");

        assert!(report.added.is_empty());
        assert_eq!(report.skipped, vec!["1001".to_string()]);
        let (_, name, _) = account_row(&conn, "1001");
        assert_eq!(name, "库存现金(旧)", "已存在科目不得被覆盖");
    }

    #[test]
    fn skips_duplicate_code_inside_one_batch() {
        let conn = test_db();
        let rows = parse_account_lines("1002 银行存款\n1002 银行存款(重复)\n");
        let report = import_accounts(&conn, &rows).expect("导入失败");

        assert_eq!(report.added, vec!["1002".to_string()]);
        assert_eq!(report.skipped, vec!["1002".to_string()]);
        let (_, name, _) = account_row(&conn, "1002");
        assert_eq!(name, "银行存款");
    }

    #[test]
    fn reports_bad_lines_but_still_writes_good_ones() {
        let conn = test_db();
        let rows = parse_account_lines("abc 坏编码\n  \n1001 库存现金\n");
        let report = import_accounts(&conn, &rows).expect("导入失败");

        assert_eq!(report.added, vec!["1001".to_string()]);
        assert_eq!(report.failed.len(), 1, "{report:?}");
        assert_eq!(report.failed[0].line_no, 1);
        assert!(
            report.failed[0].reason.contains("编码"),
            "失败原因应指出编码问题: {report:?}"
        );
    }

    #[test]
    fn empty_text_is_not_an_error() {
        let conn = test_db();
        let rows = parse_account_lines("   \n\n");
        assert!(rows.is_empty());
        let report = import_accounts(&conn, &rows).expect("空导入不应失败");
        assert!(report.added.is_empty());
        assert!(report.skipped.is_empty());
        assert!(report.failed.is_empty());
    }
}
