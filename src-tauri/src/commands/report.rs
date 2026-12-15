//! 报表命令层：只做「取当前公司库 → 调只读聚合 → 包装返回」。
//! 规格：`docs/spec/reporting/general_ledger.md`、`docs/spec/reporting/detail_ledger.md`。

use std::sync::Mutex;

use tauri::State;

use crate::commands::raw::with_company_conn;
use crate::commands::session::SessionState;
use crate::db::reports::{self, DetailLedgerReport, LedgerQuery, LedgerReport};
use crate::db::DbState;

#[tauri::command]
pub fn general_ledger_cmd(
    db: State<'_, Mutex<DbState>>,
    session: State<'_, Mutex<SessionState>>,
    query: LedgerQuery,
) -> Result<LedgerReport, String> {
    with_company_conn(&db, &session, |conn| reports::general_ledger(conn, &query))
}

#[tauri::command]
pub fn detail_ledger_cmd(
    db: State<'_, Mutex<DbState>>,
    session: State<'_, Mutex<SessionState>>,
    query: LedgerQuery,
    account_code: String,
) -> Result<DetailLedgerReport, String> {
    with_company_conn(&db, &session, |conn| {
        reports::detail_ledger(conn, &query, &account_code)
    })
}
