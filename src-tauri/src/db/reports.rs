//! 报表类只读聚合（总账 / 明细账）。
//!
//! 规格：`docs/spec/reporting/general_ledger.md`、`docs/spec/reporting/detail_ledger.md`。
//! 只依赖 `rusqlite::Connection`，不依赖 Tauri，便于直接用 `db::test_db()` 测。
//!
//! 口径（见规格）：
//! - 金额一律以「分」为单位的整数 TEXT 存储，这里用 `i64` 整数聚合，**不碰浮点**；
//! - 期初 = 期间起始日之前全部已入账分录的净发生（借 − 贷），不引入期初余额表；
//! - 默认只统计 `audited` / `posted`，`include_unaudited` 时追加 `draft` / `unaudited`；
//! - 只列末级且启用的科目，按科目编码升序。

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

/// 默认计入账务的凭证状态（未审核的不进账）。
pub const POSTED_STATUSES: [&str; 2] = ["audited", "posted"];
/// 打开「包含未审核」后额外计入的状态。
pub const UNAUDITED_STATUSES: [&str; 2] = ["draft", "unaudited"];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LedgerQuery {
    /// `YYYY-MM-DD`（含端点）
    pub date_from: String,
    pub date_to: String,
    /// 是否把 `draft` / `unaudited` 凭证计入
    #[serde(default)]
    pub include_unaudited: bool,
}

impl LedgerQuery {
    fn statuses(&self) -> Vec<&'static str> {
        let mut list = POSTED_STATUSES.to_vec();
        if self.include_unaudited {
            list.extend(UNAUDITED_STATUSES);
        }
        list
    }
}

/// 期间校验：起止必填且起始不得晚于结束。
pub fn validate_query(query: &LedgerQuery) -> Result<(), String> {
    let from = query.date_from.trim();
    let to = query.date_to.trim();
    if from.is_empty() || to.is_empty() {
        return Err("期间起止不能为空（形如 2026-04-01）".to_string());
    }
    if from > to {
        return Err(format!("期间起始日不能晚于结束日：{from} > {to}"));
    }
    Ok(())
}

/// 余额方向：净额为正走借方、为负走贷方；恰好为零时按科目自身方向（避免出现空方向）。
fn balance_side(net: i64, account_type: &str, direction: &str) -> &'static str {
    if net > 0 {
        return "debit";
    }
    if net < 0 {
        return "credit";
    }
    match direction {
        "debit" => "debit",
        "credit" => "credit",
        // auto：按科目类别推导（资产/成本 → 借，负债/权益/损益 → 贷）
        _ => match account_type {
            "asset" | "cost" => "debit",
            _ => "credit",
        },
    }
}

/// 总账一行（金额单位：分；`*_net` 为借正贷负的净额）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerRow {
    pub account_code: String,
    pub account_name: String,
    pub account_type: String,
    /// 期初净额：期间起始日之前的（借 − 贷）
    pub opening_net_cents: i64,
    pub debit_cents: i64,
    pub credit_cents: i64,
    /// 期末净额 = 期初 + 本期借 − 本期贷
    pub closing_net_cents: i64,
    /// 期末余额方向：debit / credit
    pub closing_side: String,
    /// 期末余额绝对值（显示用，永远不为负）
    pub closing_amount_cents: i64,
    pub has_movement: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerTotals {
    pub debit_cents: i64,
    pub credit_cents: i64,
    /// 借贷合计是否相等（不等是数据完整性信号）
    pub balanced: bool,
    /// 本期有发生额的科目数
    pub accounts_with_movement: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LedgerReport {
    pub date_from: String,
    pub date_to: String,
    pub rows: Vec<LedgerRow>,
    pub totals: LedgerTotals,
}

/// 总账：科目维度的期初 / 本期借 / 本期贷 / 期末。
pub fn general_ledger(conn: &Connection, query: &LedgerQuery) -> Result<LedgerReport, String> {
    validate_query(query)?;
    let statuses = query.statuses();
    let status_placeholders = statuses.iter().map(|_| "?").collect::<Vec<_>>().join(", ");

    // 一次扫描算三个数：期间前净额（期初）、期间借方、期间贷方。
    // 状态过滤放在 JOIN 条件里：被排除的凭证让 v 为空，CASE 返回 NULL，SUM 自动忽略。
    let sql = format!(
        "SELECT a.code, a.name, a.account_type, a.balance_direction,
                COALESCE(SUM(CASE WHEN v.voucher_date < ?1
                                  THEN CAST(e.debit AS INTEGER) - CAST(e.credit AS INTEGER)
                             END), 0),
                COALESCE(SUM(CASE WHEN v.voucher_date >= ?1 AND v.voucher_date <= ?2
                                  THEN CAST(e.debit AS INTEGER) END), 0),
                COALESCE(SUM(CASE WHEN v.voucher_date >= ?1 AND v.voucher_date <= ?2
                                  THEN CAST(e.credit AS INTEGER) END), 0)
         FROM accounts a
         LEFT JOIN voucher_entries e ON e.account_id = a.id
         LEFT JOIN vouchers v ON v.id = e.voucher_id AND v.status IN ({status_placeholders})
         WHERE a.is_leaf = 1 AND a.is_active = 1
         GROUP BY a.id
         ORDER BY a.code"
    );

    let mut bound: Vec<&dyn rusqlite::ToSql> = vec![&query.date_from, &query.date_to];
    for status in &statuses {
        bound.push(status);
    }

    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| format!("查询总账失败: {e}"))?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(bound.iter()), |r| {
            let account_type: String = r.get(2)?;
            let direction: String = r.get(3)?;
            let opening: i64 = r.get(4)?;
            let debit: i64 = r.get(5)?;
            let credit: i64 = r.get(6)?;
            let closing = opening + debit - credit;
            Ok(LedgerRow {
                account_code: r.get(0)?,
                account_name: r.get(1)?,
                account_type: account_type.clone(),
                opening_net_cents: opening,
                debit_cents: debit,
                credit_cents: credit,
                closing_net_cents: closing,
                closing_side: balance_side(closing, &account_type, &direction).to_string(),
                closing_amount_cents: closing.abs(),
                has_movement: debit != 0 || credit != 0,
            })
        })
        .map_err(|e| format!("查询总账失败: {e}"))?;

    let mut ledger_rows = Vec::new();
    for row in rows {
        ledger_rows.push(row.map_err(|e| format!("读取总账失败: {e}"))?);
    }

    let debit_cents: i64 = ledger_rows.iter().map(|r| r.debit_cents).sum();
    let credit_cents: i64 = ledger_rows.iter().map(|r| r.credit_cents).sum();
    let accounts_with_movement = ledger_rows.iter().filter(|r| r.has_movement).count();

    Ok(LedgerReport {
        date_from: query.date_from.clone(),
        date_to: query.date_to.clone(),
        rows: ledger_rows,
        totals: LedgerTotals {
            debit_cents,
            credit_cents,
            balanced: debit_cents == credit_cents,
            accounts_with_movement,
        },
    })
}

// =====================================================================
// 明细账（单科目逐笔流水）
// =====================================================================

/// 明细账一行（一笔分录 + 逐笔余额）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetailLedgerRow {
    pub voucher_no: String,
    pub voucher_date: String,
    pub summary: String,
    pub debit_cents: i64,
    pub credit_cents: i64,
    /// 逐笔余额净额（借正贷负）
    pub balance_net_cents: i64,
    pub balance_side: String,
    pub balance_amount_cents: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DetailLedgerReport {
    pub account_code: String,
    pub account_name: String,
    pub date_from: String,
    pub date_to: String,
    pub opening_net_cents: i64,
    pub opening_side: String,
    pub opening_amount_cents: i64,
    pub rows: Vec<DetailLedgerRow>,
    pub debit_cents: i64,
    pub credit_cents: i64,
    pub closing_net_cents: i64,
    pub closing_side: String,
    pub closing_amount_cents: i64,
}

/// 单个科目的期间明细账。
pub fn detail_ledger(
    conn: &Connection,
    query: &LedgerQuery,
    account_code: &str,
) -> Result<DetailLedgerReport, String> {
    validate_query(query)?;

    // 科目必须存在、末级、启用——查上级科目会与下级重复计数。
    let account: Option<(String, String, String, String, i64, i64)> = conn
        .query_row(
            "SELECT id, code, name, account_type, is_leaf, is_active
             FROM accounts WHERE code = ?1",
            params![account_code],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, i64>(5)?,
                ))
            },
        )
        .optional()
        .map_err(|e| format!("查询科目失败: {e}"))?;
    let Some((account_id, code, name, account_type, is_leaf, is_active)) = account else {
        return Err(format!("科目不存在: {account_code}"));
    };
    if is_leaf == 0 {
        return Err(format!(
            "科目 {code} {name} 不是末级科目，明细账只列末级科目"
        ));
    }
    if is_active == 0 {
        return Err(format!("科目 {code} {name} 已停用，不能查看明细账"));
    }
    let direction: String = conn
        .query_row(
            "SELECT balance_direction FROM accounts WHERE code = ?1",
            params![account_code],
            |r| r.get(0),
        )
        .map_err(|e| format!("查询科目方向失败: {e}"))?;

    let statuses = query.statuses();
    let status_placeholders = statuses.iter().map(|_| "?").collect::<Vec<_>>().join(", ");

    // 期初：期间起始日之前的净发生
    let mut opening_params: Vec<&dyn rusqlite::ToSql> = vec![&account_id, &query.date_from];
    for status in &statuses {
        opening_params.push(status);
    }
    let opening_sql = format!(
        "SELECT COALESCE(SUM(CAST(e.debit AS INTEGER) - CAST(e.credit AS INTEGER)), 0)
         FROM voucher_entries e
         JOIN vouchers v ON v.id = e.voucher_id
         WHERE e.account_id = ?1 AND v.voucher_date < ?2 AND v.status IN ({status_placeholders})"
    );
    let opening: i64 = conn
        .query_row(
            &opening_sql,
            rusqlite::params_from_iter(opening_params.iter()),
            |r| r.get(0),
        )
        .map_err(|e| format!("计算期初余额失败: {e}"))?;

    // 本期逐笔：日期 → 凭证号 → 行号
    let mut list_params: Vec<&dyn rusqlite::ToSql> =
        vec![&account_id, &query.date_from, &query.date_to];
    for status in &statuses {
        list_params.push(status);
    }
    let list_sql = format!(
        "SELECT v.voucher_no, v.voucher_date, COALESCE(NULLIF(TRIM(e.summary), ''), v.summary),
                CAST(e.debit AS INTEGER), CAST(e.credit AS INTEGER)
         FROM voucher_entries e
         JOIN vouchers v ON v.id = e.voucher_id
         WHERE e.account_id = ?1 AND v.voucher_date >= ?2 AND v.voucher_date <= ?3
               AND v.status IN ({status_placeholders})
         ORDER BY v.voucher_date, v.voucher_no, e.line_no"
    );
    let mut stmt = conn
        .prepare(&list_sql)
        .map_err(|e| format!("查询明细账失败: {e}"))?;
    let raw_rows = stmt
        .query_map(rusqlite::params_from_iter(list_params.iter()), |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
            ))
        })
        .map_err(|e| format!("查询明细账失败: {e}"))?;

    let mut rows = Vec::new();
    let mut running = opening;
    let mut debit_cents = 0i64;
    let mut credit_cents = 0i64;
    for row in raw_rows {
        let (voucher_no, voucher_date, summary, debit, credit) =
            row.map_err(|e| format!("读取明细账失败: {e}"))?;
        running += debit - credit;
        debit_cents += debit;
        credit_cents += credit;
        rows.push(DetailLedgerRow {
            voucher_no,
            voucher_date,
            summary,
            debit_cents: debit,
            credit_cents: credit,
            balance_net_cents: running,
            balance_side: balance_side(running, &account_type, &direction).to_string(),
            balance_amount_cents: running.abs(),
        });
    }

    Ok(DetailLedgerReport {
        account_code: code,
        account_name: name,
        date_from: query.date_from.clone(),
        date_to: query.date_to.clone(),
        opening_net_cents: opening,
        opening_side: balance_side(opening, &account_type, &direction).to_string(),
        opening_amount_cents: opening.abs(),
        rows,
        debit_cents,
        credit_cents,
        closing_net_cents: running,
        closing_side: balance_side(running, &account_type, &direction).to_string(),
        closing_amount_cents: running.abs(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_db;

    fn add_account(
        conn: &Connection,
        code: &str,
        name: &str,
        account_type: &str,
        direction: &str,
        is_leaf: i64,
        is_active: i64,
    ) {
        conn.execute(
            "INSERT INTO accounts
             (id, code, name, parent_id, account_type, balance_direction, is_leaf, is_active,
              created_at, updated_at)
             VALUES (?1, ?2, ?3, NULL, ?4, ?5, ?6, ?7, '2026-01-01', '2026-01-01')",
            params![
                format!("acc-{code}"),
                code,
                name,
                account_type,
                direction,
                is_leaf,
                is_active
            ],
        )
        .expect("插入科目失败");
    }

    fn add_voucher(conn: &Connection, no: &str, date: &str, status: &str) {
        conn.execute(
            "INSERT INTO vouchers
             (id, voucher_no, voucher_date, voucher_type, summary, attachments, status,
              debit_total, credit_total, created_at, updated_at)
             VALUES (?1, ?2, ?3, '记账', '测试', 0, ?4, '0', '0', '2026-01-01', '2026-01-01')",
            params![format!("v-{no}"), no, date, status],
        )
        .expect("插入凭证失败");
    }

    fn add_entry(
        conn: &Connection,
        voucher_no: &str,
        line_no: i64,
        account_code: &str,
        debit: i64,
        credit: i64,
    ) {
        let name: String = conn
            .query_row(
                "SELECT name FROM accounts WHERE code = ?1",
                params![account_code],
                |r| r.get(0),
            )
            .expect("科目不存在");
        conn.execute(
            "INSERT INTO voucher_entries
             (id, voucher_id, line_no, account_id, account_code, account_name, summary,
              debit, credit, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, '测试', ?7, ?8, '2026-01-01')",
            params![
                format!("e-{voucher_no}-{line_no}"),
                format!("v-{voucher_no}"),
                line_no,
                format!("acc-{account_code}"),
                account_code,
                name,
                debit.to_string(),
                credit.to_string()
            ],
        )
        .expect("插入分录失败");
    }

    fn query(from: &str, to: &str) -> LedgerQuery {
        LedgerQuery {
            date_from: from.to_string(),
            date_to: to.to_string(),
            include_unaudited: false,
        }
    }

    fn single_row(conn: &Connection, code: &str, q: &LedgerQuery) -> LedgerRow {
        general_ledger(conn, q)
            .expect("取总账失败")
            .rows
            .into_iter()
            .find(|r| r.account_code == code)
            .unwrap_or_else(|| panic!("科目 {code} 未出现在总账里"))
    }

    #[test]
    fn period_debit_rolls_into_closing_balance() {
        let conn = test_db();
        add_account(&conn, "1001", "库存现金", "asset", "debit", 1, 1);
        add_voucher(&conn, "记-0001", "2026-04-10", "audited");
        add_entry(&conn, "记-0001", 1, "1001", 123_456, 0);

        let row = single_row(&conn, "1001", &query("2026-04-01", "2026-04-30"));
        assert_eq!(row.opening_net_cents, 0);
        assert_eq!(row.debit_cents, 123_456);
        assert_eq!(row.credit_cents, 0);
        assert_eq!(row.closing_net_cents, 123_456, "期末 = 期初 + 借 − 贷");
        assert_eq!(row.closing_side, "debit");
        assert_eq!(row.closing_amount_cents, 123_456);
        assert!(row.has_movement);
    }

    #[test]
    fn entries_before_period_affect_only_opening() {
        let conn = test_db();
        add_account(&conn, "1002", "银行存款", "asset", "debit", 1, 1);
        add_voucher(&conn, "记-0001", "2026-03-05", "audited");
        add_entry(&conn, "记-0001", 1, "1002", 50_000, 0);
        add_voucher(&conn, "记-0002", "2026-04-02", "audited");
        add_entry(&conn, "记-0002", 1, "1002", 10_000, 0);

        let row = single_row(&conn, "1002", &query("2026-04-01", "2026-04-30"));
        assert_eq!(row.opening_net_cents, 50_000, "期间前只进期初");
        assert_eq!(row.debit_cents, 10_000);
        assert_eq!(row.closing_net_cents, 60_000);
    }

    #[test]
    fn auto_direction_uses_account_type() {
        let conn = test_db();
        add_account(&conn, "1001", "库存现金", "asset", "auto", 1, 1);
        add_account(&conn, "2001", "应付账款", "liability", "auto", 1, 1);
        add_voucher(&conn, "记-0001", "2026-04-01", "audited");
        add_entry(&conn, "记-0001", 1, "1001", 80_000, 0);
        add_entry(&conn, "记-0001", 2, "2001", 0, 80_000);

        let q = query("2026-04-01", "2026-04-30");
        let asset = single_row(&conn, "1001", &q);
        let liability = single_row(&conn, "2001", &q);
        assert_eq!(asset.closing_side, "debit");
        assert_eq!(asset.closing_amount_cents, 80_000);
        assert_eq!(liability.closing_side, "credit", "负债类余额应在贷方");
        assert_eq!(liability.closing_amount_cents, 80_000, "贷方余额显示为正数");
    }

    #[test]
    fn reversed_balance_flips_side_and_stays_positive() {
        let conn = test_db();
        add_account(&conn, "1001", "库存现金", "asset", "debit", 1, 1);
        add_voucher(&conn, "记-0001", "2026-04-03", "audited");
        add_entry(&conn, "记-0001", 1, "1001", 0, 30_000);

        let row = single_row(&conn, "1001", &query("2026-04-01", "2026-04-30"));
        assert_eq!(row.closing_net_cents, -30_000);
        assert_eq!(row.closing_side, "credit", "反方向余额方向标签要翻转");
        assert_eq!(row.closing_amount_cents, 30_000, "金额仍显示为正数");
    }

    #[test]
    fn draft_vouchers_are_excluded_until_toggled() {
        let conn = test_db();
        add_account(&conn, "1001", "库存现金", "asset", "debit", 1, 1);
        add_voucher(&conn, "记-0001", "2026-04-01", "audited");
        add_entry(&conn, "记-0001", 1, "1001", 100, 0);
        add_voucher(&conn, "记-0002", "2026-04-02", "draft");
        add_entry(&conn, "记-0002", 1, "1001", 999, 0);

        let posted = single_row(&conn, "1001", &query("2026-04-01", "2026-04-30"));
        assert_eq!(posted.debit_cents, 100, "草稿默认不计入");

        let mut with_drafts = query("2026-04-01", "2026-04-30");
        with_drafts.include_unaudited = true;
        let all = single_row(&conn, "1001", &with_drafts);
        assert_eq!(all.debit_cents, 1_099, "打开开关后草稿计入");
    }

    #[test]
    fn accounts_without_movement_are_still_listed() {
        let conn = test_db();
        add_account(&conn, "1001", "库存现金", "asset", "debit", 1, 1);
        add_account(&conn, "6602", "财务费用", "profit_loss", "debit", 1, 1);

        let report = general_ledger(&conn, &query("2026-04-01", "2026-04-30")).expect("取总账失败");
        assert_eq!(report.rows.len(), 2, "无发生额的科目也要成行: {report:?}");
        let row = &report.rows[0];
        assert_eq!(row.debit_cents, 0);
        assert_eq!(row.credit_cents, 0);
        assert_eq!(row.closing_amount_cents, 0);
        assert!(!row.has_movement);
        assert_eq!(report.totals.accounts_with_movement, 0);
    }

    #[test]
    fn totals_report_whether_debits_equal_credits() {
        let conn = test_db();
        add_account(&conn, "1001", "库存现金", "asset", "debit", 1, 1);
        add_account(&conn, "6001", "主营业务收入", "profit_loss", "credit", 1, 1);

        // 只有借方 → 不平衡
        add_voucher(&conn, "记-0001", "2026-04-01", "audited");
        add_entry(&conn, "记-0001", 1, "1001", 100_000, 0);
        let unbalanced = general_ledger(&conn, &query("2026-04-01", "2026-04-30")).expect("失败");
        assert_eq!(unbalanced.totals.debit_cents, 100_000);
        assert_eq!(unbalanced.totals.credit_cents, 0);
        assert!(!unbalanced.totals.balanced);

        // 补上贷方 → 平衡
        add_voucher(&conn, "记-0002", "2026-04-02", "audited");
        add_entry(&conn, "记-0002", 1, "6001", 0, 100_000);
        let balanced = general_ledger(&conn, &query("2026-04-01", "2026-04-30")).expect("失败");
        assert_eq!(balanced.totals.debit_cents, 100_000);
        assert_eq!(balanced.totals.credit_cents, 100_000);
        assert!(balanced.totals.balanced);
    }

    #[test]
    fn only_leaf_active_accounts_are_listed_in_code_order() {
        let conn = test_db();
        add_account(&conn, "1000", "资产类上级", "asset", "debit", 0, 1);
        add_account(&conn, "1002", "银行存款", "asset", "debit", 1, 1);
        add_account(&conn, "1001", "库存现金", "asset", "debit", 1, 1);
        add_account(&conn, "1003", "停用科目", "asset", "debit", 1, 0);

        let report = general_ledger(&conn, &query("2026-04-01", "2026-04-30")).expect("取总账失败");
        let codes: Vec<&str> = report
            .rows
            .iter()
            .map(|r| r.account_code.as_str())
            .collect();
        assert_eq!(codes, vec!["1001", "1002"], "只列末级启用科目，按编码升序");
    }

    #[test]
    fn invalid_period_is_rejected_with_readable_message() {
        let conn = test_db();
        let err = general_ledger(&conn, &query("2026-04-30", "2026-04-01")).expect_err("应拒绝");
        assert!(err.contains("期间"), "{err}");

        let err = general_ledger(&conn, &query("", "2026-04-01")).expect_err("应拒绝");
        assert!(err.contains("期间"), "{err}");
    }

    // ================= 明细账 =================

    fn add_named_voucher(conn: &Connection, no: &str, date: &str, status: &str, summary: &str) {
        conn.execute(
            "INSERT INTO vouchers
             (id, voucher_no, voucher_date, voucher_type, summary, attachments, status,
              debit_total, credit_total, created_at, updated_at)
             VALUES (?1, ?2, ?3, '记账', ?4, 0, ?5, '0', '0', '2026-01-01', '2026-01-01')",
            params![format!("v-{no}"), no, date, summary, status],
        )
        .expect("插入凭证失败");
    }

    fn add_detailed_entry(
        conn: &Connection,
        voucher_no: &str,
        line_no: i64,
        account_code: &str,
        summary: &str,
        debit: i64,
        credit: i64,
    ) {
        let name: String = conn
            .query_row(
                "SELECT name FROM accounts WHERE code = ?1",
                params![account_code],
                |r| r.get(0),
            )
            .expect("科目不存在");
        conn.execute(
            "INSERT INTO voucher_entries
             (id, voucher_id, line_no, account_id, account_code, account_name, summary,
              debit, credit, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, '2026-01-01')",
            params![
                format!("e-{voucher_no}-{line_no}"),
                format!("v-{voucher_no}"),
                line_no,
                format!("acc-{account_code}"),
                account_code,
                name,
                summary,
                debit.to_string(),
                credit.to_string()
            ],
        )
        .expect("插入分录失败");
    }

    #[test]
    fn detail_ledger_starts_from_opening_then_accumulates() {
        let conn = test_db();
        add_account(&conn, "1002", "银行存款", "asset", "debit", 1, 1);
        add_named_voucher(&conn, "记-0001", "2026-03-05", "audited", "期初前");
        add_detailed_entry(&conn, "记-0001", 1, "1002", "收款", 100_000, 0);
        add_named_voucher(&conn, "记-0002", "2026-04-02", "audited", "四月");
        add_detailed_entry(&conn, "记-0002", 1, "1002", "付款A", 0, 30_000);
        add_detailed_entry(&conn, "记-0002", 2, "1002", "收款B", 5_000, 0);

        let report =
            detail_ledger(&conn, &query("2026-04-01", "2026-04-30"), "1002").expect("取明细账失败");
        assert_eq!(report.account_code, "1002");
        assert_eq!(report.opening_net_cents, 100_000, "期间前只进期初");
        assert_eq!(report.opening_side, "debit");
        assert_eq!(report.rows.len(), 2);
        assert_eq!(report.rows[0].summary, "付款A");
        assert_eq!(
            report.rows[0].balance_net_cents, 70_000,
            "首笔余额 = 期初 − 30,000"
        );
        assert_eq!(report.rows[1].balance_net_cents, 75_000);
        assert_eq!(report.debit_cents, 5_000);
        assert_eq!(report.credit_cents, 30_000);
        assert_eq!(report.closing_net_cents, 75_000);
        assert_eq!(report.closing_net_cents, report.rows[1].balance_net_cents);
        assert_eq!(report.closing_amount_cents, 75_000);
    }

    #[test]
    fn detail_ledger_excludes_draft_until_toggled() {
        let conn = test_db();
        add_account(&conn, "1002", "银行存款", "asset", "debit", 1, 1);
        add_named_voucher(&conn, "记-0001", "2026-04-01", "audited", "已审");
        add_detailed_entry(&conn, "记-0001", 1, "1002", "已审", 10_000, 0);
        add_named_voucher(&conn, "记-0002", "2026-04-02", "draft", "草稿");
        add_detailed_entry(&conn, "记-0002", 1, "1002", "草稿", 5_000, 0);

        let posted =
            detail_ledger(&conn, &query("2026-04-01", "2026-04-30"), "1002").expect("取明细账失败");
        assert_eq!(posted.rows.len(), 1, "草稿默认不进明细账");

        let mut with_drafts = query("2026-04-01", "2026-04-30");
        with_drafts.include_unaudited = true;
        let all = detail_ledger(&conn, &with_drafts, "1002").expect("取明细账失败");
        assert_eq!(all.rows.len(), 2);
        assert_eq!(all.closing_net_cents, 15_000);
    }

    #[test]
    fn detail_ledger_sorts_by_date_then_voucher_no_then_line() {
        let conn = test_db();
        add_account(&conn, "1002", "银行存款", "asset", "debit", 1, 1);
        add_named_voucher(&conn, "记-2026-04-0002", "2026-04-02", "audited", "A");
        add_detailed_entry(&conn, "记-2026-04-0002", 1, "1002", "第二张", 2_000, 0);
        add_named_voucher(&conn, "记-2026-04-0001", "2026-04-02", "audited", "B");
        add_detailed_entry(&conn, "记-2026-04-0001", 2, "1002", "同日后半", 3_000, 0);
        add_detailed_entry(&conn, "记-2026-04-0001", 1, "1002", "同日前半", 1_000, 0);

        let report =
            detail_ledger(&conn, &query("2026-04-01", "2026-04-30"), "1002").expect("取明细账失败");
        let summaries: Vec<&str> = report.rows.iter().map(|r| r.summary.as_str()).collect();
        assert_eq!(
            summaries,
            vec!["同日前半", "同日后半", "第二张"],
            "日期 → 凭证号 → 行号"
        );
    }

    #[test]
    fn detail_ledger_falls_back_to_voucher_summary() {
        let conn = test_db();
        add_account(&conn, "1002", "银行存款", "asset", "debit", 1, 1);
        add_named_voucher(&conn, "记-0001", "2026-04-01", "audited", "凭证级摘要");
        add_detailed_entry(&conn, "记-0001", 1, "1002", "", 1_000, 0);

        let report =
            detail_ledger(&conn, &query("2026-04-01", "2026-04-30"), "1002").expect("取明细账失败");
        assert_eq!(report.rows[0].summary, "凭证级摘要");
    }

    #[test]
    fn detail_ledger_empty_period_has_no_rows_and_keeps_opening() {
        let conn = test_db();
        add_account(&conn, "1002", "银行存款", "asset", "debit", 1, 1);
        add_named_voucher(&conn, "记-0001", "2026-03-01", "audited", "三月");
        add_detailed_entry(&conn, "记-0001", 1, "1002", "三月收款", 40_000, 0);

        let report =
            detail_ledger(&conn, &query("2026-04-01", "2026-04-30"), "1002").expect("取明细账失败");
        assert!(report.rows.is_empty());
        assert_eq!(report.opening_net_cents, 40_000);
        assert_eq!(report.closing_net_cents, 40_000);
        assert_eq!(report.debit_cents, 0);
        assert_eq!(report.credit_cents, 0);
    }

    #[test]
    fn detail_ledger_rejects_non_leaf_disabled_or_unknown_accounts() {
        let conn = test_db();
        add_account(&conn, "1000", "资产类上级", "asset", "debit", 0, 1);
        add_account(&conn, "1003", "停用科目", "asset", "debit", 1, 0);

        let err = detail_ledger(&conn, &query("2026-04-01", "2026-04-30"), "1000")
            .expect_err("非末级应被拒绝");
        assert!(err.contains("末级"), "{err}");

        let err = detail_ledger(&conn, &query("2026-04-01", "2026-04-30"), "1003")
            .expect_err("停用科目应被拒绝");
        assert!(err.contains("停用"), "{err}");

        let err = detail_ledger(&conn, &query("2026-04-01", "2026-04-30"), "9999")
            .expect_err("不存在的科目应被拒绝");
        assert!(err.contains("不存在"), "{err}");
    }
}
