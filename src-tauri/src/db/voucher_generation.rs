//! 数据汇总 → 凭证草稿（出凭证）。规格：`docs/spec/voucher/summary_to_voucher.md`。
//!
//! 分两层：`preview_summary_vouchers` 只读（给界面看要生成什么），
//! `generate_summary_vouchers` 落库（`draft` 凭证 + 回填 `data_summaries.voucher_id`）。

use std::collections::HashMap;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::company::{self, VoucherEntryInput, VoucherInput};
use super::system::now_iso;
use crate::money::yuan_text_to_cents;

/// 生成范围。`date_from` / `date_to` 均为 `YYYY-MM-DD`（含端点）。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SummaryVoucherRequest {
    pub date_from: String,
    pub date_to: String,
    /// 已生成过的行是否重生成：只允许删掉 `draft` 凭证，已审核/已记账一律拒绝。
    #[serde(default)]
    pub force_regenerate: bool,
}

/// 制单人（来自当前会话）。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Operator {
    pub id: Option<String>,
    pub name: Option<String>,
}

/// 一条分录（金额单位：分）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoucherLine {
    pub account_code: String,
    pub account_name: String,
    pub debit: String,
    pub credit: String,
    pub summary: String,
}

impl VoucherLine {
    pub fn debit(code: &str, name: &str, cents: &str, summary: &str) -> Self {
        Self {
            account_code: code.to_string(),
            account_name: name.to_string(),
            debit: cents.to_string(),
            credit: "0".to_string(),
            summary: summary.to_string(),
        }
    }

    pub fn credit(code: &str, name: &str, cents: &str, summary: &str) -> Self {
        Self {
            account_code: code.to_string(),
            account_name: name.to_string(),
            debit: "0".to_string(),
            credit: cents.to_string(),
            summary: summary.to_string(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PreviewVoucher {
    pub summary_id: i64,
    pub summary_date: String,
    pub summary_text: String,
    pub project: String,
    /// income | expense
    pub direction: String,
    pub lines: Vec<VoucherLine>,
    pub balanced: bool,
    pub unmapped: bool,
    pub already_generated: bool,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnmappedProject {
    pub project: String,
    pub direction: String,
    pub count: usize,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PreviewReport {
    pub vouchers: Vec<PreviewVoucher>,
    pub unmapped: Vec<UnmappedProject>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GeneratedVoucher {
    pub summary_id: i64,
    pub voucher_id: String,
    pub voucher_no: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SkippedSummary {
    pub summary_id: i64,
    pub reason: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WarningItem {
    pub summary_id: i64,
    pub message: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ErrorItem {
    pub summary_id: i64,
    pub message: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct GenerateReport {
    pub generated: Vec<GeneratedVoucher>,
    pub skipped: Vec<SkippedSummary>,
    pub unmapped: Vec<UnmappedProject>,
    pub warnings: Vec<WarningItem>,
    pub errors: Vec<ErrorItem>,
}

// =====================================================================
// 出凭证设置 / 项目 → 科目映射
// =====================================================================

#[derive(Clone, Debug)]
struct GenerationSettings {
    cash_code: String,
    cash_name: String,
    fee_code: String,
    fee_name: String,
}

#[derive(Clone, Debug)]
struct MapEntry {
    account_code: String,
    account_name: String,
}

#[derive(Clone, Debug)]
struct SummaryRow {
    id: i64,
    date: String,
    category: String,
    project: String,
    reason: String,
    payment_amount: String,
    fee: String,
    actual_income: String,
    expense: String,
    voucher_id: Option<String>,
}

/// 查一个可用作记账的科目：必须存在、末级、启用。
fn require_leaf_account(conn: &Connection, code: &str) -> Result<(String, String, String), String> {
    let row: Option<(String, String, String, i64, i64)> = conn
        .query_row(
            "SELECT id, code, name, is_leaf, is_active FROM accounts WHERE code = ?1",
            params![code],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()
        .map_err(|e| format!("查询科目失败: {e}"))?;
    let (id, code, name, is_leaf, is_active) = row.ok_or_else(|| format!("科目不存在: {code}"))?;
    if is_leaf == 0 {
        return Err(format!("科目 {code} {name} 不是末级科目，不能用于记账"));
    }
    if is_active == 0 {
        return Err(format!("科目 {code} {name} 已停用"));
    }
    Ok((id, code, name))
}

/// 保存本公司的收付款科目与手续费科目（单行设置，整体覆盖）。
pub fn save_generation_settings(
    conn: &Connection,
    cash_account_code: &str,
    fee_account_code: &str,
) -> Result<(), String> {
    let (cash_id, cash_code, cash_name) = require_leaf_account(conn, cash_account_code)?;
    let (fee_id, fee_code, fee_name) = require_leaf_account(conn, fee_account_code)?;
    let now = now_iso();
    conn.execute(
        "INSERT INTO voucher_generation_settings
         (id, cash_account_id, cash_account_code, cash_account_name,
          fee_account_id, fee_account_code, fee_account_name, updated_at)
         VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(id) DO UPDATE SET
             cash_account_id = excluded.cash_account_id,
             cash_account_code = excluded.cash_account_code,
             cash_account_name = excluded.cash_account_name,
             fee_account_id = excluded.fee_account_id,
             fee_account_code = excluded.fee_account_code,
             fee_account_name = excluded.fee_account_name,
             updated_at = excluded.updated_at",
        params![cash_id, cash_code, cash_name, fee_id, fee_code, fee_name, now],
    )
    .map_err(|e| format!("保存出凭证设置失败: {e}"))?;
    Ok(())
}

/// 记住一条「项目 → 科目」映射（同方向同项目覆盖）。
pub fn upsert_project_account_map(
    conn: &Connection,
    direction: &str,
    project: &str,
    account_code: &str,
) -> Result<(), String> {
    if direction != "income" && direction != "expense" {
        return Err(format!("方向只能是 income 或 expense: {direction}"));
    }
    if project.trim().is_empty() {
        return Err("项目不能为空".to_string());
    }
    let (id, code, name) = require_leaf_account(conn, account_code)?;
    let now = now_iso();
    conn.execute(
        "INSERT INTO project_account_maps
         (direction, project, account_id, account_code, account_name, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(direction, project) DO UPDATE SET
             account_id = excluded.account_id,
             account_code = excluded.account_code,
             account_name = excluded.account_name,
             updated_at = excluded.updated_at",
        params![direction, project.trim(), id, code, name, now],
    )
    .map_err(|e| format!("保存项目映射失败: {e}"))?;
    Ok(())
}

fn load_settings(conn: &Connection) -> Result<Option<GenerationSettings>, String> {
    conn.query_row(
        "SELECT cash_account_code, cash_account_name, fee_account_code, fee_account_name
         FROM voucher_generation_settings WHERE id = 1",
        [],
        |r| {
            Ok(GenerationSettings {
                cash_code: r.get(0)?,
                cash_name: r.get(1)?,
                fee_code: r.get(2)?,
                fee_name: r.get(3)?,
            })
        },
    )
    .optional()
    .map_err(|e| format!("读取出凭证设置失败: {e}"))
}

fn load_maps(conn: &Connection) -> Result<HashMap<(String, String), MapEntry>, String> {
    let mut stmt = conn
        .prepare("SELECT direction, project, account_code, account_name FROM project_account_maps")
        .map_err(|e| format!("读取项目映射失败: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                MapEntry {
                    account_code: r.get(2)?,
                    account_name: r.get(3)?,
                },
            ))
        })
        .map_err(|e| format!("读取项目映射失败: {e}"))?;
    let mut maps = HashMap::new();
    for item in rows {
        let (direction, project, entry) = item.map_err(|e| format!("读取项目映射失败: {e}"))?;
        maps.insert((direction, project), entry);
    }
    Ok(maps)
}

fn load_summaries(
    conn: &Connection,
    date_from: &str,
    date_to: &str,
) -> Result<Vec<SummaryRow>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, summary_date, category, project, COALESCE(reason, ''),
                    COALESCE(payment_amount, ''), COALESCE(fee, ''),
                    COALESCE(actual_income, ''), COALESCE(expense, ''), voucher_id
             FROM data_summaries
             WHERE summary_date >= ?1 AND summary_date <= ?2
             ORDER BY summary_date, id",
        )
        .map_err(|e| format!("查询数据汇总失败: {e}"))?;
    let rows = stmt
        .query_map(params![date_from, date_to], |r| {
            Ok(SummaryRow {
                id: r.get(0)?,
                date: r.get(1)?,
                category: r.get(2)?,
                project: r.get(3)?,
                reason: r.get(4)?,
                payment_amount: r.get(5)?,
                fee: r.get(6)?,
                actual_income: r.get(7)?,
                expense: r.get(8)?,
                voucher_id: r.get(9)?,
            })
        })
        .map_err(|e| format!("查询数据汇总失败: {e}"))?;
    let mut out = Vec::new();
    for item in rows {
        out.push(item.map_err(|e| format!("查询数据汇总失败: {e}"))?);
    }
    Ok(out)
}

// =====================================================================
// 组装分录
// =====================================================================

struct Built {
    lines: Vec<VoucherLine>,
    warnings: Vec<String>,
}

enum BuildOutcome {
    Built(Built),
    Unmapped,
    Invalid(String),
}

fn summary_text(row: &SummaryRow) -> String {
    let reason = row.reason.trim();
    if reason.is_empty() {
        format!("{} {}", row.project, row.date)
    } else {
        reason.to_string()
    }
}

fn build_lines(
    settings: &GenerationSettings,
    maps: &HashMap<(String, String), MapEntry>,
    row: &SummaryRow,
) -> BuildOutcome {
    let direction = match row.category.trim() {
        "收入" => "income",
        "支出" => "expense",
        other => return BuildOutcome::Invalid(format!("一级分类无法识别: {other}")),
    };
    let Some(target) = maps.get(&(direction.to_string(), row.project.trim().to_string())) else {
        return BuildOutcome::Unmapped;
    };

    let text = summary_text(row);
    let to_cents = |label: &str, value: &str| -> Result<i64, String> {
        yuan_text_to_cents(value).map_err(|e| format!("{label}: {e}"))
    };
    let (actual_income, expense, fee, payment) = match (
        to_cents("实际收入", &row.actual_income),
        to_cents("支出", &row.expense),
        to_cents("手续费", &row.fee),
        to_cents("支付金额", &row.payment_amount),
    ) {
        (Ok(a), Ok(e), Ok(f), Ok(p)) => (a, e, f, p),
        (Err(e), _, _, _) | (_, Err(e), _, _) | (_, _, Err(e), _) | (_, _, _, Err(e)) => {
            return BuildOutcome::Invalid(e)
        }
    };

    let mut lines = Vec::new();
    let mut warnings = Vec::new();
    if direction == "income" {
        if actual_income > 0 {
            lines.push(VoucherLine::debit(
                &settings.cash_code,
                &settings.cash_name,
                &actual_income.to_string(),
                &text,
            ));
        }
        if fee > 0 {
            lines.push(VoucherLine::debit(
                &settings.fee_code,
                &settings.fee_name,
                &fee.to_string(),
                &text,
            ));
        }
        let income_total = actual_income + fee;
        if income_total > 0 {
            lines.push(VoucherLine::credit(
                &target.account_code,
                &target.account_name,
                &income_total.to_string(),
                &text,
            ));
        }
        if payment > 0 && payment != income_total {
            warnings.push(format!(
                "支付金额 {:.2} 与「实收 + 手续费」{:.2} 不一致，凭证按实收+手续费生成，请人工核对",
                payment as f64 / 100.0,
                income_total as f64 / 100.0
            ));
        }
    } else {
        if expense > 0 {
            lines.push(VoucherLine::debit(
                &target.account_code,
                &target.account_name,
                &expense.to_string(),
                &text,
            ));
            lines.push(VoucherLine::credit(
                &settings.cash_code,
                &settings.cash_name,
                &expense.to_string(),
                &text,
            ));
        }
        if fee > 0 {
            lines.push(VoucherLine::debit(
                &settings.fee_code,
                &settings.fee_name,
                &fee.to_string(),
                &text,
            ));
            lines.push(VoucherLine::credit(
                &settings.cash_code,
                &settings.cash_name,
                &fee.to_string(),
                &text,
            ));
        }
    }

    if lines.is_empty() {
        return BuildOutcome::Invalid("金额全为 0，无法生成凭证".to_string());
    }
    let debit: i64 = lines
        .iter()
        .map(|l| l.debit.parse::<i64>().unwrap_or(0))
        .sum();
    let credit: i64 = lines
        .iter()
        .map(|l| l.credit.parse::<i64>().unwrap_or(0))
        .sum();
    if debit != credit {
        return BuildOutcome::Invalid(format!("借贷不平衡: 借 {debit} ≠ 贷 {credit}（单位: 分）"));
    }
    BuildOutcome::Built(Built { lines, warnings })
}

fn push_unmapped(
    unmapped: &mut Vec<UnmappedProject>,
    project: &str,
    direction: &str,
    count: usize,
) {
    if let Some(item) = unmapped
        .iter_mut()
        .find(|u| u.project == project && u.direction == direction)
    {
        item.count += count;
        return;
    }
    unmapped.push(UnmappedProject {
        project: project.to_string(),
        direction: direction.to_string(),
        count,
    });
}

// =====================================================================
// 预览 / 生成
// =====================================================================

/// 只读预览：不写任何表。
pub fn preview_summary_vouchers(
    conn: &Connection,
    request: &SummaryVoucherRequest,
) -> Result<PreviewReport, String> {
    if request.date_from.trim().is_empty() || request.date_to.trim().is_empty() {
        return Err("期间不能为空".to_string());
    }
    if request.date_from > request.date_to {
        return Err(format!(
            "起始日期 {} 晚于结束日期 {}",
            request.date_from, request.date_to
        ));
    }
    let settings = load_settings(conn)?
        .ok_or_else(|| "尚未配置出凭证设置，请先选择收付款科目与手续费科目".to_string())?;
    let maps = load_maps(conn)?;
    let rows = load_summaries(conn, &request.date_from, &request.date_to)?;

    let mut report = PreviewReport::default();
    for row in rows {
        let direction = if row.category.trim() == "收入" {
            "income".to_string()
        } else {
            "expense".to_string()
        };
        let text = summary_text(&row);
        let already_generated = row.voucher_id.is_some();
        match build_lines(&settings, &maps, &row) {
            BuildOutcome::Built(built) => {
                let debit: i64 = built
                    .lines
                    .iter()
                    .map(|l| l.debit.parse::<i64>().unwrap_or(0))
                    .sum();
                let credit: i64 = built
                    .lines
                    .iter()
                    .map(|l| l.credit.parse::<i64>().unwrap_or(0))
                    .sum();
                report.vouchers.push(PreviewVoucher {
                    summary_id: row.id,
                    summary_date: row.date.clone(),
                    summary_text: text,
                    project: row.project.clone(),
                    direction,
                    lines: built.lines,
                    balanced: debit == credit,
                    unmapped: false,
                    already_generated,
                    warnings: built.warnings,
                });
            }
            BuildOutcome::Unmapped => {
                push_unmapped(&mut report.unmapped, &row.project, &direction, 1);
                report.vouchers.push(PreviewVoucher {
                    summary_id: row.id,
                    summary_date: row.date.clone(),
                    summary_text: text,
                    project: row.project.clone(),
                    direction,
                    lines: Vec::new(),
                    balanced: false,
                    unmapped: true,
                    already_generated,
                    warnings: vec![format!("项目「{}」还没有对应科目", row.project)],
                });
            }
            BuildOutcome::Invalid(message) => {
                report.vouchers.push(PreviewVoucher {
                    summary_id: row.id,
                    summary_date: row.date.clone(),
                    summary_text: text,
                    project: row.project.clone(),
                    direction,
                    lines: Vec::new(),
                    balanced: false,
                    unmapped: false,
                    already_generated,
                    warnings: vec![message],
                });
            }
        }
    }
    Ok(report)
}

/// 生成凭证草稿：逐行独立处理，单行失败不影响整批；已生成的行默认跳过。
pub fn generate_summary_vouchers(
    conn: &Connection,
    request: &SummaryVoucherRequest,
    operator: &Operator,
) -> Result<GenerateReport, String> {
    let preview = preview_summary_vouchers(conn, request)?;
    // 提前确认设置存在，否则每行都会报同一个错。
    load_settings(conn)?
        .ok_or_else(|| "尚未配置出凭证设置，请先选择收付款科目与手续费科目".to_string())?;
    let rows = load_summaries(conn, &request.date_from, &request.date_to)?;
    let account_index = load_account_index(conn)?;
    let mut report = GenerateReport {
        unmapped: preview.unmapped.clone(),
        ..GenerateReport::default()
    };

    for row in rows {
        let Some(item) = preview
            .vouchers
            .iter()
            .find(|v| v.summary_id == row.id)
            .cloned()
        else {
            continue;
        };
        if item.unmapped {
            continue;
        }

        // 已生成过：默认跳过；`force_regenerate` 只在旧凭证是草稿时才允许替换。
        let mut existing_to_delete: Option<String> = None;
        if let Some(existing_id) = row.voucher_id.clone() {
            if !request.force_regenerate {
                report.skipped.push(SkippedSummary {
                    summary_id: row.id,
                    reason: "已生成过凭证".to_string(),
                });
                continue;
            }
            match voucher_status(conn, &existing_id) {
                Ok(Some((_, status))) if status == "draft" => {
                    existing_to_delete = Some(existing_id);
                }
                Ok(Some((no, status))) => {
                    report.errors.push(ErrorItem {
                        summary_id: row.id,
                        message: format!("凭证 {no} 状态为「{status}」，已审核/已记账不可重新生成"),
                    });
                    continue;
                }
                // 悬空引用：凭证已不存在，按未生成处理。
                Ok(None) => {}
                Err(e) => {
                    report.errors.push(ErrorItem {
                        summary_id: row.id,
                        message: e,
                    });
                    continue;
                }
            }
        }

        if item.lines.is_empty() || !item.balanced {
            report.errors.push(ErrorItem {
                summary_id: row.id,
                message: item
                    .warnings
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "无法生成凭证".to_string()),
            });
            continue;
        }

        let mut entries = Vec::new();
        let mut missing_accounts = Vec::new();
        for line in &item.lines {
            let Some((account_id, _, _)) = account_index.get(&line.account_code) else {
                missing_accounts.push(line.account_code.clone());
                continue;
            };
            entries.push(VoucherEntryInput {
                account_id: account_id.clone(),
                account_code: line.account_code.clone(),
                account_name: line.account_name.clone(),
                summary: Some(line.summary.clone()),
                debit: line.debit.clone(),
                credit: line.credit.clone(),
                contact_id: None,
                contact_name: None,
            });
        }
        if !missing_accounts.is_empty() {
            report.errors.push(ErrorItem {
                summary_id: row.id,
                message: format!("科目不存在: {}", missing_accounts.join(", ")),
            });
            continue;
        }

        // 单行一个事务：删旧草稿 + 建新凭证 + 回填汇总，要么全成要么全不成。
        let tx = match conn.unchecked_transaction() {
            Ok(tx) => tx,
            Err(e) => {
                report.errors.push(ErrorItem {
                    summary_id: row.id,
                    message: format!("开启事务失败: {e}"),
                });
                continue;
            }
        };
        if let Some(old_id) = &existing_to_delete {
            if let Err(e) = tx.execute("DELETE FROM vouchers WHERE id = ?1", params![old_id]) {
                report.errors.push(ErrorItem {
                    summary_id: row.id,
                    message: format!("删除旧草稿失败: {e}"),
                });
                continue;
            }
        }
        let voucher_no = match company::next_voucher_no(&tx, "记账", &row.date) {
            Ok(no) => no,
            Err(e) => {
                report.errors.push(ErrorItem {
                    summary_id: row.id,
                    message: format!("生成凭证号失败: {e}"),
                });
                continue;
            }
        };
        let input = VoucherInput {
            voucher_no,
            voucher_date: row.date.clone(),
            voucher_type: "记账".to_string(),
            summary: item.summary_text.clone(),
            attachments: None,
            operator_id: operator.id.clone(),
            operator_name: operator.name.clone(),
            entries,
        };
        let voucher = match company::create_voucher(&tx, &input) {
            Ok(v) => v,
            Err(e) => {
                report.errors.push(ErrorItem {
                    summary_id: row.id,
                    message: format!("写入凭证失败: {e}"),
                });
                continue;
            }
        };
        if let Err(e) = tx.execute(
            "UPDATE data_summaries SET voucher_id = ?1, updated_at = ?2 WHERE id = ?3",
            params![voucher.id, now_iso(), row.id],
        ) {
            report.errors.push(ErrorItem {
                summary_id: row.id,
                message: format!("回填汇总失败（已回滚）: {e}"),
            });
            continue;
        }
        if let Err(e) = tx.commit() {
            report.errors.push(ErrorItem {
                summary_id: row.id,
                message: format!("提交事务失败: {e}"),
            });
            continue;
        }

        for message in &item.warnings {
            report.warnings.push(WarningItem {
                summary_id: row.id,
                message: message.clone(),
            });
        }
        report.generated.push(GeneratedVoucher {
            summary_id: row.id,
            voucher_id: voucher.id,
            voucher_no: voucher.voucher_no,
        });
    }
    Ok(report)
}

/// 查凭证的（字号, 状态）。
fn voucher_status(conn: &Connection, voucher_id: &str) -> Result<Option<(String, String)>, String> {
    conn.query_row(
        "SELECT voucher_no, status FROM vouchers WHERE id = ?1",
        params![voucher_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
    .map_err(|e| format!("查询凭证状态失败: {e}"))
}

type AccountIndex = HashMap<String, (String, String, String)>;

fn load_account_index(conn: &Connection) -> Result<AccountIndex, String> {
    let mut stmt = conn
        .prepare("SELECT code, id, name, account_type FROM accounts")
        .map_err(|e| format!("读取科目失败: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })
        .map_err(|e| format!("读取科目失败: {e}"))?;
    let mut index = HashMap::new();
    for item in rows {
        let (code, id, name, account_type) = item.map_err(|e| format!("读取科目失败: {e}"))?;
        index.insert(code, (id, name, account_type));
    }
    Ok(index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_db;
    use rusqlite::{params, Connection};

    fn add_account(conn: &Connection, code: &str, name: &str, account_type: &str, is_leaf: i64) {
        conn.execute(
            "INSERT INTO accounts
             (id, code, name, parent_id, account_type, balance_direction, is_leaf, is_active, created_at, updated_at)
             VALUES (?1, ?2, ?3, NULL, ?4, 'auto', ?5, 1, '2026-01-01', '2026-01-01')",
            params![format!("acc-{code}"), code, name, account_type, is_leaf],
        )
        .expect("插入科目失败");
    }

    fn setup(conn: &Connection) {
        add_account(conn, "1002", "银行存款", "asset", 1);
        add_account(conn, "6001", "主营业务收入", "profit_loss", 1);
        add_account(conn, "6401", "主营业务成本", "cost", 1);
        add_account(conn, "6602.03", "财务费用-手续费", "profit_loss", 1);
        add_account(conn, "6602", "财务费用", "profit_loss", 0);

        save_generation_settings(conn, "1002", "6602.03").expect("保存设置失败");
        upsert_project_account_map(conn, "income", "营业收入", "6001").expect("映射失败");
        upsert_project_account_map(conn, "expense", "护理成本", "6401").expect("映射失败");
        upsert_project_account_map(conn, "expense", "手续费", "6602.03").expect("映射失败");
    }

    #[allow(clippy::too_many_arguments)]
    fn add_summary(
        conn: &Connection,
        date: &str,
        category: &str,
        project: &str,
        reason: &str,
        payment_amount: &str,
        fee: &str,
        actual_income: &str,
        expense: &str,
    ) -> i64 {
        conn.execute(
            "INSERT INTO data_summaries
             (summary_date, receipt_no, category, project, reason, payment_method,
              payment_amount, fee, actual_income, expense, created_at, updated_at)
             VALUES (?1, NULL, ?2, ?3, ?4, NULL, ?5, ?6, ?7, ?8, '2026-05-01', '2026-05-01')",
            params![
                date,
                category,
                project,
                reason,
                payment_amount,
                fee,
                actual_income,
                expense
            ],
        )
        .expect("插入数据汇总失败");
        conn.last_insert_rowid()
    }

    fn request(date_from: &str, date_to: &str) -> SummaryVoucherRequest {
        SummaryVoucherRequest {
            date_from: date_from.to_string(),
            date_to: date_to.to_string(),
            force_regenerate: false,
        }
    }

    fn operator() -> Operator {
        Operator {
            id: Some("u-1".to_string()),
            name: Some("财务".to_string()),
        }
    }

    fn entry_lines(conn: &Connection, voucher_id: &str) -> Vec<(String, String, String)> {
        let mut stmt = conn
            .prepare(
                "SELECT account_code, debit, credit FROM voucher_entries
                 WHERE voucher_id = ?1 ORDER BY line_no",
            )
            .expect("prepare 失败");
        let rows = stmt
            .query_map(params![voucher_id], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .expect("query 失败");
        rows.map(|r| r.expect("读取分录失败")).collect()
    }

    #[test]
    fn income_with_fee_previews_three_balanced_lines() {
        let conn = test_db();
        setup(&conn);
        add_summary(
            &conn,
            "2026-05-01",
            "收入",
            "营业收入",
            "李娜娜身体SPA",
            "2005.30",
            "5.01",
            "2000.29",
            "0",
        );

        let report = preview_summary_vouchers(&conn, &request("2026-05-01", "2026-05-31"))
            .expect("预览失败");
        assert_eq!(report.vouchers.len(), 1, "{report:?}");
        let v = &report.vouchers[0];
        assert!(!v.unmapped);
        assert!(v.balanced, "预览必须自平衡: {v:?}");
        assert_eq!(v.lines.len(), 3, "收入含手续费应有 3 条分录: {:?}", v.lines);

        assert_eq!(
            v.lines[0],
            VoucherLine::debit("1002", "银行存款", "200029", "李娜娜身体SPA")
        );
        assert_eq!(
            v.lines[1],
            VoucherLine::debit("6602.03", "财务费用-手续费", "501", "李娜娜身体SPA")
        );
        assert_eq!(
            v.lines[2],
            VoucherLine::credit("6001", "主营业务收入", "200530", "李娜娜身体SPA")
        );
    }

    #[test]
    fn income_without_fee_previews_two_lines() {
        let conn = test_db();
        setup(&conn);
        add_summary(
            &conn,
            "2026-05-02",
            "收入",
            "营业收入",
            "无手续费",
            "",
            "0",
            "100.00",
            "0",
        );
        let report = preview_summary_vouchers(&conn, &request("2026-05-01", "2026-05-31"))
            .expect("预览失败");
        let v = &report.vouchers[0];
        assert_eq!(v.lines.len(), 2, "{:?}", v.lines);
        assert_eq!(
            v.lines[0],
            VoucherLine::debit("1002", "银行存款", "10000", "无手续费")
        );
        assert_eq!(
            v.lines[1],
            VoucherLine::credit("6001", "主营业务收入", "10000", "无手续费")
        );
    }

    #[test]
    fn expense_previews_two_lines() {
        let conn = test_db();
        setup(&conn);
        add_summary(
            &conn,
            "2026-05-03",
            "支出",
            "护理成本",
            "耗材采购",
            "",
            "0",
            "0",
            "2432.51",
        );
        let report = preview_summary_vouchers(&conn, &request("2026-05-01", "2026-05-31"))
            .expect("预览失败");
        let v = &report.vouchers[0];
        assert_eq!(v.lines.len(), 2, "{:?}", v.lines);
        assert_eq!(
            v.lines[0],
            VoucherLine::debit("6401", "主营业务成本", "243251", "耗材采购")
        );
        assert_eq!(
            v.lines[1],
            VoucherLine::credit("1002", "银行存款", "243251", "耗材采购")
        );
    }

    #[test]
    fn expense_with_fee_previews_four_lines() {
        let conn = test_db();
        setup(&conn);
        add_summary(
            &conn,
            "2026-05-04",
            "支出",
            "护理成本",
            "带手续费支出",
            "",
            "2.00",
            "0",
            "100.00",
        );
        let report = preview_summary_vouchers(&conn, &request("2026-05-01", "2026-05-31"))
            .expect("预览失败");
        let v = &report.vouchers[0];
        assert_eq!(v.lines.len(), 4, "{:?}", v.lines);
        assert!(v.balanced);
    }

    #[test]
    fn unmapped_project_is_skipped_but_others_generate() {
        let conn = test_db();
        setup(&conn);
        add_summary(
            &conn,
            "2026-05-05",
            "支出",
            "房租",
            "未映射项目",
            "",
            "0",
            "0",
            "5000.00",
        );
        add_summary(
            &conn,
            "2026-05-06",
            "支出",
            "护理成本",
            "已映射项目",
            "",
            "0",
            "0",
            "100.00",
        );

        let report =
            generate_summary_vouchers(&conn, &request("2026-05-01", "2026-05-31"), &operator())
                .expect("生成失败");
        assert_eq!(report.generated.len(), 1, "{report:?}");
        assert_eq!(report.unmapped.len(), 1, "{report:?}");
        assert_eq!(report.unmapped[0].project, "房租");
        assert_eq!(report.unmapped[0].count, 1);

        let voucher_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM vouchers", [], |row| row.get(0))
            .expect("计数失败");
        assert_eq!(voucher_count, 1, "未映射行不应产生凭证");
    }

    #[test]
    fn three_decimal_amount_is_rejected_for_that_row_only() {
        let conn = test_db();
        setup(&conn);
        add_summary(
            &conn,
            "2026-05-07",
            "支出",
            "护理成本",
            "三位小数",
            "",
            "0",
            "0",
            "100.005",
        );
        add_summary(
            &conn,
            "2026-05-08",
            "支出",
            "护理成本",
            "正常行",
            "",
            "0",
            "0",
            "100.00",
        );

        let report =
            generate_summary_vouchers(&conn, &request("2026-05-01", "2026-05-31"), &operator())
                .expect("生成失败");
        assert_eq!(report.errors.len(), 1, "{report:?}");
        assert!(report.errors[0].message.contains("2 位小数"), "{report:?}");
        assert_eq!(report.generated.len(), 1, "{report:?}");
    }

    #[test]
    fn payment_amount_mismatch_warns_and_keeps_voucher_balanced() {
        let conn = test_db();
        setup(&conn);
        add_summary(
            &conn,
            "2026-05-09",
            "收入",
            "营业收入",
            "金额对不上",
            "2005.30",
            "5.01",
            "2000.00",
            "0",
        );
        let report =
            generate_summary_vouchers(&conn, &request("2026-05-01", "2026-05-31"), &operator())
                .expect("生成失败");
        assert_eq!(report.warnings.len(), 1, "应对不上金额给出警告: {report:?}");
        let voucher_id = &report.generated[0].voucher_id;
        let lines = entry_lines(&conn, voucher_id);
        let debit: i64 = lines.iter().map(|l| l.1.parse::<i64>().unwrap_or(0)).sum();
        let credit: i64 = lines.iter().map(|l| l.2.parse::<i64>().unwrap_or(0)).sum();
        assert_eq!(debit, credit, "凭证必须平衡: {lines:?}");
    }

    #[test]
    fn rejects_non_leaf_account_when_saving_map() {
        let conn = test_db();
        setup(&conn);
        let err = upsert_project_account_map(&conn, "expense", "水电费", "6602")
            .expect_err("非末级科目应被拒绝");
        assert!(err.contains("末级"), "错误应说明末级要求: {err}");
    }

    /// 界面里「新增科目」走的就是 `company::create_account`：新建的科目必须立刻可映射、可生成，
    /// 不需要刷新页面或重启（票 MVP-2.5）。
    #[test]
    fn newly_created_account_is_usable_as_mapping_immediately() {
        let conn = test_db();
        add_account(&conn, "1002", "银行存款", "asset", 1);
        add_account(&conn, "6602.03", "财务费用-手续费", "profit_loss", 1);
        save_generation_settings(&conn, "1002", "6602.03").expect("保存设置失败");
        add_summary(
            &conn,
            "2026-05-20",
            "支出",
            "水电费",
            "办公室水电",
            "0",
            "0",
            "0",
            "380.50",
        );

        let before = preview_summary_vouchers(&conn, &request("2026-05-01", "2026-05-31"))
            .expect("预览失败");
        assert_eq!(before.unmapped.len(), 1, "先应该有未映射项目: {before:?}");
        assert!(before.vouchers[0].unmapped);

        let created = company::create_account(
            &conn,
            &company::AccountInput {
                code: "560203".to_string(),
                name: "管理费用-水电费".to_string(),
                parent_id: None,
                account_type: "profit_loss".to_string(),
                balance_direction: Some("debit".to_string()),
                is_active: None,
                description: None,
            },
        )
        .expect("就地新增科目失败");
        assert!(
            created.is_leaf && created.is_active,
            "新增科目必须可直接记账"
        );

        upsert_project_account_map(&conn, "expense", "水电费", &created.code)
            .expect("新增后映射应立即可用");

        let after = preview_summary_vouchers(&conn, &request("2026-05-01", "2026-05-31"))
            .expect("重新预览失败");
        assert!(after.unmapped.is_empty(), "映射后不应再报未映射: {after:?}");
        let v = &after.vouchers[0];
        assert_eq!(v.lines.len(), 2, "支出应有 2 条分录: {:?}", v.lines);
        assert!(v.balanced);
        assert_eq!(
            v.lines[0],
            VoucherLine::debit("560203", "管理费用-水电费", "38050", "办公室水电")
        );
        assert_eq!(
            v.lines[1],
            VoucherLine::credit("1002", "银行存款", "38050", "办公室水电")
        );
    }

    #[test]
    fn missing_settings_returns_actionable_error() {
        let conn = test_db();
        add_account(&conn, "1002", "银行存款", "asset", 1);
        add_account(&conn, "6001", "主营业务收入", "profit_loss", 1);
        add_summary(
            &conn,
            "2026-05-10",
            "收入",
            "营业收入",
            "无设置",
            "",
            "0",
            "10.00",
            "0",
        );
        let err = preview_summary_vouchers(&conn, &request("2026-05-01", "2026-05-31"))
            .expect_err("缺设置应报错");
        assert!(err.contains("设置"), "错误应指向出凭证设置: {err}");
    }

    fn request_force(date_from: &str, date_to: &str, force: bool) -> SummaryVoucherRequest {
        SummaryVoucherRequest {
            date_from: date_from.to_string(),
            date_to: date_to.to_string(),
            force_regenerate: force,
        }
    }

    fn voucher_count(conn: &Connection) -> i64 {
        conn.query_row("SELECT COUNT(*) FROM vouchers", [], |r| r.get(0))
            .expect("计数失败")
    }

    fn summary_voucher_id(conn: &Connection, id: i64) -> Option<String> {
        conn.query_row(
            "SELECT voucher_id FROM data_summaries WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )
        .expect("查询汇总 voucher_id 失败")
    }

    #[test]
    fn force_regenerate_replaces_existing_draft() {
        let conn = test_db();
        setup(&conn);
        let summary_id = add_summary(
            &conn,
            "2026-05-11",
            "支出",
            "护理成本",
            "重生成",
            "",
            "0",
            "0",
            "100.00",
        );

        let first =
            generate_summary_vouchers(&conn, &request("2026-05-01", "2026-05-31"), &operator())
                .expect("首次生成失败");
        assert_eq!(first.generated.len(), 1, "{first:?}");
        let old_voucher_id = first.generated[0].voucher_id.clone();

        let second = generate_summary_vouchers(
            &conn,
            &request_force("2026-05-01", "2026-05-31", true),
            &operator(),
        )
        .expect("重生成失败");
        assert_eq!(second.generated.len(), 1, "{second:?}");
        assert_eq!(voucher_count(&conn), 1, "旧草稿应被删掉，只剩一张");
        let old_still_there: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM vouchers WHERE id = ?1",
                params![old_voucher_id],
                |r| r.get(0),
            )
            .expect("查询旧凭证失败");
        assert_eq!(old_still_there, 0, "旧草稿应已删除");
        assert_eq!(
            summary_voucher_id(&conn, summary_id).as_deref(),
            Some(second.generated[0].voucher_id.as_str()),
            "汇总应回填新凭证"
        );
    }

    #[test]
    fn force_regenerate_refuses_audited_voucher() {
        let conn = test_db();
        setup(&conn);
        let summary_id = add_summary(
            &conn,
            "2026-05-12",
            "支出",
            "护理成本",
            "已审核",
            "",
            "0",
            "0",
            "100.00",
        );
        let first =
            generate_summary_vouchers(&conn, &request("2026-05-01", "2026-05-31"), &operator())
                .expect("首次生成失败");
        let voucher_id = first.generated[0].voucher_id.clone();
        conn.execute(
            "UPDATE vouchers SET status = 'audited' WHERE id = ?1",
            params![voucher_id],
        )
        .expect("置为已审核失败");

        let second = generate_summary_vouchers(
            &conn,
            &request_force("2026-05-01", "2026-05-31", true),
            &operator(),
        )
        .expect("重生成应返回报告而不是整批失败");
        assert!(second.generated.is_empty(), "{second:?}");
        assert_eq!(second.errors.len(), 1, "{second:?}");
        assert!(
            second.errors[0].message.contains("审核"),
            "错误应说明已审核不可覆盖: {second:?}"
        );
        assert_eq!(voucher_count(&conn), 1, "已审核凭证必须保留");
        assert_eq!(
            summary_voucher_id(&conn, summary_id).as_deref(),
            Some(voucher_id.as_str()),
            "汇总仍指向原凭证"
        );
    }

    #[test]
    fn hundred_rows_generate_with_continuous_numbers_within_a_second() {
        let conn = test_db();
        setup(&conn);
        for i in 0..100 {
            let date = format!("2026-05-{:02}", (i % 28) + 1);
            add_summary(
                &conn,
                &date,
                "支出",
                "护理成本",
                "批量",
                "",
                "0",
                "0",
                "1.00",
            );
        }

        let started = std::time::Instant::now();
        let report =
            generate_summary_vouchers(&conn, &request("2026-05-01", "2026-05-31"), &operator())
                .expect("批量生成失败");
        let elapsed = started.elapsed();

        assert_eq!(report.generated.len(), 100, "{:?}", report.errors);
        assert!(report.errors.is_empty(), "{:?}", report.errors);

        let mut numbers: Vec<String> = report
            .generated
            .iter()
            .map(|g| g.voucher_no.clone())
            .collect();
        numbers.sort();
        let mut unique = numbers.clone();
        unique.dedup();
        assert_eq!(unique.len(), 100, "凭证号不得重复");
        assert_eq!(numbers[0], "记-2026-05-0001");
        assert_eq!(numbers[99], "记-2026-05-0100");
        assert!(
            elapsed < std::time::Duration::from_secs(1),
            "100 行生成耗时 {elapsed:?}，超过 1 秒"
        );
    }
}
