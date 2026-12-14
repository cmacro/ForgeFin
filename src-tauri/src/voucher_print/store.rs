//! 凭证打印的设置与打印记录（只依赖 `rusqlite::Connection`，不碰界面与 PDF）。
//!
//! 打印记录回答一个问题：「这张凭证打过几次、最近一次是哪天」，供重打前提示。
//! 它不是账簿数据，不参与任何报表与余额。

use std::collections::HashMap;

use rusqlite::{params, params_from_iter, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::db::system::now_iso;

use super::PrintSettings;

/// 批量打印的取数条件。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PrintSelection {
    /// `YYYY-MM-DD`（含端点）
    pub date_from: String,
    pub date_to: String,
    /// draft / unaudited / audited / posted；`None` = 不限
    pub status: Option<String>,
    /// 批次序号，从 0 开始
    pub batch_index: usize,
    /// 一个打印批的凭证上限
    pub batch_size: usize,
}

/// 本批里的一张凭证（含分录）。
#[derive(Clone, Debug)]
pub struct BatchVoucher {
    pub id: String,
    pub no: String,
    pub date: String,
    pub lines: Vec<crate::voucher_print::pdf::PrintLine>,
}

/// 一批凭证的取数结果（尚未渲染）。
#[derive(Clone, Debug)]
pub struct BatchPlan {
    /// 本次选中的批次序号（0 起）
    pub batch_index: usize,
    /// 一共切出几个批次
    pub batch_total: usize,
    /// 符合条件的凭证总数（不是本批张数）
    pub total_vouchers: usize,
    pub vouchers: Vec<BatchVoucher>,
    /// 本批中已打印过的凭证：`(凭证号, 已打印次数)`
    pub reprinted: Vec<(String, u32)>,
    /// 本批需要的 A4 张数
    pub sheet_count: usize,
}

/// 按期间/状态取一批凭证，并算出它在本批内的重打情况与纸张张数。
pub fn load_print_batch(
    conn: &Connection,
    selection: &PrintSelection,
) -> Result<BatchPlan, String> {
    let mut where_clause = String::from(" WHERE voucher_date >= ? AND voucher_date <= ?");
    let mut params_vec: Vec<String> = vec![selection.date_from.clone(), selection.date_to.clone()];
    if let Some(status) = &selection.status {
        where_clause.push_str(" AND status = ?");
        params_vec.push(status.clone());
    }

    let list_sql = format!(
        "SELECT id, voucher_no, voucher_date FROM vouchers{where_clause}
         ORDER BY voucher_date, voucher_no"
    );
    let mut stmt = conn
        .prepare(&list_sql)
        .map_err(|e| format!("查询待打印凭证失败: {e}"))?;
    let all: Vec<(String, String, String)> = stmt
        .query_map(rusqlite::params_from_iter(params_vec.iter()), |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .map_err(|e| format!("查询待打印凭证失败: {e}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("读取待打印凭证失败: {e}"))?;

    let total_vouchers = all.len();
    if total_vouchers == 0 {
        return Ok(BatchPlan {
            batch_index: 0,
            batch_total: 0,
            total_vouchers: 0,
            vouchers: Vec::new(),
            reprinted: Vec::new(),
            sheet_count: 0,
        });
    }
    let ranges = super::batch_ranges(total_vouchers, selection.batch_size);
    let batch_total = ranges.len();
    let Some((start, end)) = ranges.get(selection.batch_index).copied() else {
        return Err(format!(
            "第 {} 批次不存在（共 {} 批，{} 张凭证）",
            selection.batch_index + 1,
            batch_total,
            total_vouchers
        ));
    };

    let picked = &all[start..end];
    let mut vouchers = Vec::with_capacity(picked.len());
    for (id, no, date) in picked {
        vouchers.push(BatchVoucher {
            id: id.clone(),
            no: no.clone(),
            date: date.clone(),
            lines: load_print_lines(conn, id)?,
        });
    }

    let ids: Vec<String> = picked.iter().map(|(id, _, _)| id.clone()).collect();
    let counts = print_counts(conn, &ids)?;
    let reprinted = picked
        .iter()
        .filter_map(|(id, no, _)| counts.get(id).map(|times| (no.clone(), *times)))
        .collect();

    Ok(BatchPlan {
        batch_index: selection.batch_index,
        batch_total,
        total_vouchers,
        sheet_count: super::imposition(vouchers.len()).len(),
        vouchers,
        reprinted,
    })
}

fn load_print_lines(
    conn: &Connection,
    voucher_id: &str,
) -> Result<Vec<crate::voucher_print::pdf::PrintLine>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT COALESCE(summary, ''), account_code, account_name, debit, credit
             FROM voucher_entries WHERE voucher_id = ?1 ORDER BY line_no",
        )
        .map_err(|e| format!("查询凭证分录失败: {e}"))?;
    let lines = stmt
        .query_map(rusqlite::params![voucher_id], |r| {
            let debit: String = r.get(3)?;
            let credit: String = r.get(4)?;
            Ok(crate::voucher_print::pdf::PrintLine {
                summary: r.get(0)?,
                account_code: r.get(1)?,
                account_name: r.get(2)?,
                debit_cents: debit.trim().parse::<i64>().unwrap_or(0),
                credit_cents: credit.trim().parse::<i64>().unwrap_or(0),
            })
        })
        .map_err(|e| format!("查询凭证分录失败: {e}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("读取凭证分录失败: {e}"))?;
    Ok(lines)
}

/// 一次 PDF 生成（一个打印批）的头部记录。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PrintBatch {
    pub id: String,
    /// 本次打印内的批次序号（从 1 开始）
    pub batch_no: usize,
    pub voucher_count: usize,
    pub sheet_count: usize,
    pub file_path: String,
    pub operator_id: Option<String>,
    pub operator_name: Option<String>,
    pub printed_at: String,
}

/// 一张进了本次 PDF 的凭证。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PrintedVoucher {
    pub voucher_id: String,
    pub voucher_no: String,
}

/// 读本公司打印设置；没有行时返回默认值（不写库，避免读操作产生副作用）。
pub fn load_settings(conn: &Connection) -> Result<PrintSettings, String> {
    let row: Option<PrintSettings> = conn
        .query_row(
            "SELECT amount_mode, show_creator, show_auditor, show_bookkeeper,
                    show_cashier, show_manager, batch_size
             FROM voucher_print_settings WHERE id = 1",
            [],
            |r| {
                Ok(PrintSettings {
                    amount_mode: r.get(0)?,
                    show_creator: r.get::<_, i64>(1)? != 0,
                    show_auditor: r.get::<_, i64>(2)? != 0,
                    show_bookkeeper: r.get::<_, i64>(3)? != 0,
                    show_cashier: r.get::<_, i64>(4)? != 0,
                    show_manager: r.get::<_, i64>(5)? != 0,
                    batch_size: r.get::<_, i64>(6)?.max(1) as usize,
                })
            },
        )
        .optional()
        .map_err(|e| format!("读取打印设置失败: {e}"))?;
    Ok(row.unwrap_or_default())
}

/// 保存打印设置（单行，整体覆盖）。
pub fn save_settings(conn: &Connection, settings: &PrintSettings) -> Result<(), String> {
    settings.validate()?;
    conn.execute(
        "INSERT INTO voucher_print_settings
         (id, amount_mode, show_creator, show_auditor, show_bookkeeper,
          show_cashier, show_manager, batch_size, updated_at)
         VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT(id) DO UPDATE SET
             amount_mode = excluded.amount_mode,
             show_creator = excluded.show_creator,
             show_auditor = excluded.show_auditor,
             show_bookkeeper = excluded.show_bookkeeper,
             show_cashier = excluded.show_cashier,
             show_manager = excluded.show_manager,
             batch_size = excluded.batch_size,
             updated_at = excluded.updated_at",
        params![
            settings.amount_mode,
            settings.show_creator as i32,
            settings.show_auditor as i32,
            settings.show_bookkeeper as i32,
            settings.show_cashier as i32,
            settings.show_manager as i32,
            settings.batch_size as i64,
            now_iso()
        ],
    )
    .map_err(|e| format!("保存打印设置失败: {e}"))?;
    Ok(())
}

/// 记录一次打印：先写批次头，再逐张写记录；两者同一事务。
pub fn record_batch(
    conn: &Connection,
    batch: &PrintBatch,
    vouchers: &[PrintedVoucher],
) -> Result<(), String> {
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| format!("开启打印记录事务失败: {e}"))?;
    tx.execute(
        "INSERT INTO voucher_print_batches
         (id, batch_no, voucher_count, sheet_count, file_path,
          operator_id, operator_name, printed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            batch.id,
            batch.batch_no as i64,
            batch.voucher_count as i64,
            batch.sheet_count as i64,
            batch.file_path,
            batch.operator_id,
            batch.operator_name,
            batch.printed_at
        ],
    )
    .map_err(|e| format!("写入打印批次失败: {e}"))?;
    for voucher in vouchers {
        tx.execute(
            "INSERT INTO voucher_print_logs
             (id, batch_id, voucher_id, voucher_no, printed_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                uuid::Uuid::new_v4().to_string(),
                batch.id,
                voucher.voucher_id,
                voucher.voucher_no,
                batch.printed_at
            ],
        )
        .map_err(|e| format!("写入打印记录失败: {e}"))?;
    }
    tx.commit().map_err(|e| format!("提交打印记录失败: {e}"))?;
    Ok(())
}

/// 批量查打印次数；没打过的凭证不出现在结果里（调用方按 0 处理）。
pub fn print_counts(
    conn: &Connection,
    voucher_ids: &[String],
) -> Result<HashMap<String, u32>, String> {
    if voucher_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let placeholders = std::iter::repeat("?")
        .take(voucher_ids.len())
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!(
        "SELECT voucher_id, COUNT(*) FROM voucher_print_logs
         WHERE voucher_id IN ({placeholders}) GROUP BY voucher_id"
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| format!("查询打印次数失败: {e}"))?;
    let rows = stmt
        .query_map(params_from_iter(voucher_ids.iter()), |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as u32))
        })
        .map_err(|e| format!("查询打印次数失败: {e}"))?;
    let mut counts = HashMap::new();
    for row in rows {
        let (id, count) = row.map_err(|e| format!("读取打印次数失败: {e}"))?;
        counts.insert(id, count);
    }
    Ok(counts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_db;

    fn batch(id: &str, batch_no: usize, count: usize, sheets: usize) -> PrintBatch {
        PrintBatch {
            id: id.to_string(),
            batch_no,
            voucher_count: count,
            sheet_count: sheets,
            file_path: format!("/tmp/vouchers-{id}.pdf"),
            operator_id: Some("u-1".to_string()),
            operator_name: Some("财务".to_string()),
            printed_at: "2026-12-14T09:00:00+08:00".to_string(),
        }
    }

    fn printed(id: &str, no: &str) -> PrintedVoucher {
        PrintedVoucher {
            voucher_id: id.to_string(),
            voucher_no: no.to_string(),
        }
    }

    #[test]
    fn load_settings_returns_defaults_without_writing_a_row() {
        let conn = test_db();
        let loaded = load_settings(&conn).expect("读默认设置失败");
        assert_eq!(loaded, PrintSettings::default());

        let rows: i64 = conn
            .query_row("SELECT COUNT(*) FROM voucher_print_settings", [], |r| {
                r.get(0)
            })
            .expect("统计失败");
        assert_eq!(rows, 0, "读设置不应写库");
    }

    #[test]
    fn save_then_load_round_trip() {
        let conn = test_db();
        let settings = PrintSettings {
            amount_mode: "both".to_string(),
            show_creator: true,
            show_auditor: false,
            show_bookkeeper: true,
            show_cashier: true,
            show_manager: false,
            batch_size: 20,
        };
        save_settings(&conn, &settings).expect("保存失败");
        assert_eq!(load_settings(&conn).expect("读取失败"), settings);

        // 再保存一次是覆盖，不是追加
        let changed = PrintSettings {
            batch_size: 30,
            ..settings
        };
        save_settings(&conn, &changed).expect("二次保存失败");
        assert_eq!(load_settings(&conn).expect("读取失败"), changed);
        let rows: i64 = conn
            .query_row("SELECT COUNT(*) FROM voucher_print_settings", [], |r| {
                r.get(0)
            })
            .expect("统计失败");
        assert_eq!(rows, 1, "设置是单行");
    }

    #[test]
    fn save_rejects_invalid_settings() {
        let conn = test_db();
        let bad = PrintSettings {
            amount_mode: "big".to_string(),
            ..PrintSettings::default()
        };
        assert!(save_settings(&conn, &bad).is_err());
        assert_eq!(
            load_settings(&conn).expect("读取失败"),
            PrintSettings::default(),
            "非法设置不得落库"
        );
    }

    #[test]
    fn record_batch_writes_head_and_every_voucher() {
        let conn = test_db();
        record_batch(
            &conn,
            &batch("b-1", 1, 3, 2),
            &[
                printed("v-1", "记-2026-12-0001"),
                printed("v-2", "记-2026-12-0002"),
                printed("v-3", "记-2026-12-0003"),
            ],
        )
        .expect("记录失败");

        let (count, sheets, path): (i64, i64, String) = conn
            .query_row(
                "SELECT voucher_count, sheet_count, file_path FROM voucher_print_batches WHERE id = 'b-1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .expect("批次头缺失");
        assert_eq!((count, sheets), (3, 2));
        assert!(path.ends_with("b-1.pdf"));

        let logs: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM voucher_print_logs WHERE batch_id = 'b-1'",
                [],
                |r| r.get(0),
            )
            .expect("统计失败");
        assert_eq!(logs, 3);

        let counts =
            print_counts(&conn, &["v-1".to_string(), "v-3".to_string()]).expect("查询失败");
        assert_eq!(counts.get("v-1"), Some(&1));
        assert_eq!(counts.get("v-3"), Some(&1));
    }

    #[test]
    fn print_counts_accumulate_across_batches() {
        let conn = test_db();
        record_batch(&conn, &batch("b-1", 1, 1, 1), &[printed("v-1", "记-0001")])
            .expect("第一次记录失败");
        record_batch(&conn, &batch("b-2", 1, 1, 1), &[printed("v-1", "记-0001")])
            .expect("第二次记录失败");

        let counts = print_counts(&conn, &["v-1".to_string()]).expect("查询失败");
        assert_eq!(counts.get("v-1"), Some(&2));
    }

    #[test]
    fn never_printed_voucher_is_absent_from_counts() {
        let conn = test_db();
        record_batch(&conn, &batch("b-1", 1, 1, 1), &[printed("v-1", "记-0001")])
            .expect("记录失败");
        let counts = print_counts(&conn, &["v-9".to_string()]).expect("查询失败");
        assert!(counts.is_empty(), "没打过的凭证不应出现: {counts:?}");
    }

    #[test]
    fn deleting_batch_removes_its_logs() {
        let conn = test_db();
        record_batch(&conn, &batch("b-1", 1, 1, 1), &[printed("v-1", "记-0001")])
            .expect("记录失败");
        conn.execute("DELETE FROM voucher_print_batches WHERE id = 'b-1'", [])
            .expect("删除失败");
        let logs: i64 = conn
            .query_row("SELECT COUNT(*) FROM voucher_print_logs", [], |r| r.get(0))
            .expect("统计失败");
        assert_eq!(logs, 0, "批次删除应级联删除记录");
    }

    fn add_voucher(conn: &Connection, no: &str, date: &str, status: &str, amount_cents: &str) {
        for (code, name) in [("560201", "管理费用-办公费"), ("1002", "银行存款")] {
            conn.execute(
                "INSERT OR IGNORE INTO accounts
                 (id, code, name, parent_id, account_type, balance_direction, is_leaf, is_active,
                  created_at, updated_at)
                 VALUES (?1, ?2, ?3, NULL, 'profit_loss', 'auto', 1, 1, '2026-12-01', '2026-12-01')",
                rusqlite::params![format!("a-{code}"), code, name],
            )
            .expect("插入科目失败");
        }
        conn.execute(
            "INSERT INTO vouchers
             (id, voucher_no, voucher_date, voucher_type, summary, attachments, status,
              debit_total, credit_total, created_at, updated_at)
             VALUES (?1, ?2, ?3, '记账', '办公费', 0, ?4, ?5, ?5, '2026-12-01', '2026-12-01')",
            rusqlite::params![format!("v-{no}"), no, date, status, amount_cents],
        )
        .expect("插入凭证失败");
        for (line_no, (code, name, debit, credit)) in [
            ("560201", "管理费用-办公费", amount_cents, "0"),
            ("1002", "银行存款", "0", amount_cents),
        ]
        .into_iter()
        .enumerate()
        {
            conn.execute(
                "INSERT INTO voucher_entries
                 (id, voucher_id, line_no, account_id, account_code, account_name,
                  summary, debit, credit, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, '办公费', ?7, ?8, '2026-12-01')",
                rusqlite::params![
                    format!("e-{no}-{line_no}"),
                    format!("v-{no}"),
                    line_no as i64,
                    format!("a-{code}"),
                    code,
                    name,
                    debit,
                    credit
                ],
            )
            .expect("插入分录失败");
        }
    }

    fn selection(from: &str, to: &str, batch_index: usize, batch_size: usize) -> PrintSelection {
        PrintSelection {
            date_from: from.to_string(),
            date_to: to.to_string(),
            status: None,
            batch_index,
            batch_size,
        }
    }

    #[test]
    fn load_print_batch_orders_by_date_then_voucher_no() {
        let conn = test_db();
        add_voucher(&conn, "记-2026-12-0002", "2026-12-02", "draft", "1000");
        add_voucher(&conn, "记-2026-12-0001", "2026-12-01", "draft", "2000");
        add_voucher(&conn, "记-2026-11-0009", "2026-11-30", "draft", "3000");

        let plan = load_print_batch(&conn, &selection("2026-12-01", "2026-12-31", 0, 40))
            .expect("取数失败");
        let nos: Vec<&str> = plan.vouchers.iter().map(|v| v.no.as_str()).collect();
        assert_eq!(
            nos,
            vec!["记-2026-12-0001", "记-2026-12-0002"],
            "按日期升序，同日按凭证号"
        );
        assert_eq!(plan.total_vouchers, 2);
        assert_eq!(plan.batch_total, 1);
        assert_eq!(plan.sheet_count, 1);
        assert_eq!(plan.vouchers[0].lines.len(), 2);
        assert_eq!(plan.vouchers[0].lines[0].debit_cents, 2000);
        assert_eq!(plan.vouchers[0].lines[1].credit_cents, 2000);
    }

    #[test]
    fn load_print_batch_splits_into_batches() {
        let conn = test_db();
        for i in 1..=41 {
            add_voucher(
                &conn,
                &format!("记-2026-12-{i:04}"),
                &format!("2026-12-{:02}", (i % 28) + 1),
                "draft",
                "1000",
            );
        }
        let first = load_print_batch(&conn, &selection("2026-12-01", "2026-12-31", 0, 40))
            .expect("取数失败");
        assert_eq!(first.total_vouchers, 41);
        assert_eq!(first.batch_total, 2);
        assert_eq!(first.vouchers.len(), 40);
        assert_eq!(first.sheet_count, 20);

        let second = load_print_batch(&conn, &selection("2026-12-01", "2026-12-31", 1, 40))
            .expect("取数失败");
        assert_eq!(second.vouchers.len(), 1);
        assert_eq!(second.sheet_count, 1);

        let too_far = load_print_batch(&conn, &selection("2026-12-01", "2026-12-31", 2, 40))
            .expect_err("越界批次应报错");
        assert!(too_far.contains("批次"), "{too_far}");
    }

    #[test]
    fn load_print_batch_filters_by_status() {
        let conn = test_db();
        add_voucher(&conn, "记-2026-12-0001", "2026-12-01", "audited", "1000");
        add_voucher(&conn, "记-2026-12-0002", "2026-12-02", "draft", "1000");

        let mut only_audited = selection("2026-12-01", "2026-12-31", 0, 40);
        only_audited.status = Some("audited".to_string());
        let plan = load_print_batch(&conn, &only_audited).expect("取数失败");
        assert_eq!(plan.vouchers.len(), 1);
        assert_eq!(plan.vouchers[0].no, "记-2026-12-0001");
    }

    #[test]
    fn empty_period_yields_empty_plan() {
        let conn = test_db();
        let plan = load_print_batch(&conn, &selection("2026-12-01", "2026-12-31", 0, 40))
            .expect("取数失败");
        assert!(plan.vouchers.is_empty());
        assert_eq!(plan.total_vouchers, 0);
        assert_eq!(plan.batch_total, 0);
        assert_eq!(plan.sheet_count, 0);
    }

    #[test]
    fn load_print_batch_lists_reprinted_vouchers() {
        let conn = test_db();
        add_voucher(&conn, "记-2026-12-0001", "2026-12-01", "draft", "1000");
        add_voucher(&conn, "记-2026-12-0002", "2026-12-02", "draft", "1000");
        record_batch(
            &conn,
            &batch("b-old", 1, 1, 1),
            &[printed("v-记-2026-12-0001", "记-2026-12-0001")],
        )
        .expect("记录失败");

        let plan = load_print_batch(&conn, &selection("2026-12-01", "2026-12-31", 0, 40))
            .expect("取数失败");
        assert_eq!(plan.reprinted, vec![("记-2026-12-0001".to_string(), 1)]);
    }
}
