//! 出凭证的命令层：只做「取当前公司库 → 调数据层 → 包装返回」。
//! 规格：`docs/spec/voucher/summary_to_voucher.md`。

use std::sync::Mutex;

use tauri::State;

use crate::commands::raw::with_company_conn;
use crate::commands::session::SessionState;
use crate::db::voucher_generation::{
    self, GenerateReport, Operator, PreviewReport, SummaryVoucherRequest,
};
use crate::db::DbState;

fn operator_of(session: &State<'_, Mutex<SessionState>>) -> Operator {
    let guard = match session.lock() {
        Ok(g) => g,
        Err(_) => return Operator::default(),
    };
    let id = guard
        .user
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|u| u.id.clone()));
    let name = guard
        .user
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|u| u.display_name.clone()));
    Operator { id, name }
}

/// 只读预览：这段时间会生成哪些凭证、哪些项目没映射。
#[tauri::command]
pub fn preview_summary_vouchers_cmd(
    db: State<'_, Mutex<DbState>>,
    session: State<'_, Mutex<SessionState>>,
    request: SummaryVoucherRequest,
) -> Result<PreviewReport, String> {
    with_company_conn(&db, &session, |conn| {
        voucher_generation::preview_summary_vouchers(conn, &request)
    })
}

/// 批量生成凭证草稿（已生成过的行默认跳过）。
#[tauri::command]
pub fn generate_summary_vouchers_cmd(
    db: State<'_, Mutex<DbState>>,
    session: State<'_, Mutex<SessionState>>,
    request: SummaryVoucherRequest,
) -> Result<GenerateReport, String> {
    let operator = operator_of(&session);
    with_company_conn(&db, &session, |conn| {
        voucher_generation::generate_summary_vouchers(conn, &request, &operator)
    })
}

/// 保存公司的收付款科目与手续费科目。
#[tauri::command]
pub fn save_voucher_generation_settings_cmd(
    db: State<'_, Mutex<DbState>>,
    session: State<'_, Mutex<SessionState>>,
    cash_account_code: String,
    fee_account_code: String,
) -> Result<(), String> {
    with_company_conn(&db, &session, |conn| {
        voucher_generation::save_generation_settings(conn, &cash_account_code, &fee_account_code)
    })
}

/// 记住一条「项目 → 科目」映射。
#[tauri::command]
pub fn upsert_project_account_map_cmd(
    db: State<'_, Mutex<DbState>>,
    session: State<'_, Mutex<SessionState>>,
    direction: String,
    project: String,
    account_code: String,
) -> Result<(), String> {
    with_company_conn(&db, &session, |conn| {
        voucher_generation::upsert_project_account_map(conn, &direction, &project, &account_code)
    })
}
