use std::sync::Mutex;

use crate::commands::session::SessionState;
use crate::db::account_import::{self, AccountImportReport, ParsedAccountRow};
use crate::db::company::{self, Account, AccountInput};
use crate::db::DbState;

fn require_company(
    db: &tauri::State<'_, Mutex<DbState>>,
    session: &tauri::State<'_, Mutex<SessionState>>,
) -> Result<String, String> {
    let session_guard = session.lock().map_err(|e| format!("会话锁失败: {e}"))?;
    let company_id = session_guard
        .company_id
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .ok_or_else(|| "未选择公司,请先切换账套".to_string())?;
    drop(session_guard);
    // 校验库存在(惰性建库)
    let guard = db.lock().map_err(|e| format!("数据库锁失败: {e}"))?;
    let _guard = guard.company(&company_id)?;
    Ok(company_id)
}

#[tauri::command]
pub fn list_accounts_cmd(
    db: tauri::State<'_, Mutex<DbState>>,
    session: tauri::State<'_, Mutex<SessionState>>,
) -> Result<Vec<Account>, String> {
    let company_id = require_company(&db, &session)?;
    let guard = db.lock().map_err(|e| format!("数据库锁失败: {e}"))?;
    let companies_guard = guard.company(&company_id)?;
    let conn = companies_guard
        .get(&company_id)
        .ok_or_else(|| "公司库未初始化".to_string())?;
    company::list_accounts(conn)
}

#[tauri::command]
pub fn create_account_cmd(
    db: tauri::State<'_, Mutex<DbState>>,
    session: tauri::State<'_, Mutex<SessionState>>,
    input: AccountInput,
) -> Result<Account, String> {
    let company_id = require_company(&db, &session)?;
    let guard = db.lock().map_err(|e| format!("数据库锁失败: {e}"))?;
    let mut companies_guard = guard.company(&company_id)?;
    let conn = companies_guard
        .get_mut(&company_id)
        .ok_or_else(|| "公司库未初始化".to_string())?;
    company::create_account(conn, &input)
}

#[tauri::command]
pub fn update_account_cmd(
    db: tauri::State<'_, Mutex<DbState>>,
    session: tauri::State<'_, Mutex<SessionState>>,
    id: String,
    input: AccountInput,
) -> Result<Account, String> {
    let company_id = require_company(&db, &session)?;
    let guard = db.lock().map_err(|e| format!("数据库锁失败: {e}"))?;
    let mut companies_guard = guard.company(&company_id)?;
    let conn = companies_guard
        .get_mut(&company_id)
        .ok_or_else(|| "公司库未初始化".to_string())?;
    company::update_account(conn, &id, &input)
}

#[tauri::command]
pub fn delete_account_cmd(
    db: tauri::State<'_, Mutex<DbState>>,
    session: tauri::State<'_, Mutex<SessionState>>,
    id: String,
) -> Result<(), String> {
    let company_id = require_company(&db, &session)?;
    let guard = db.lock().map_err(|e| format!("数据库锁失败: {e}"))?;
    let mut companies_guard = guard.company(&company_id)?;
    let conn = companies_guard
        .get_mut(&company_id)
        .ok_or_else(|| "公司库未初始化".to_string())?;
    company::delete_account(conn, &id)
}

// =====================================================================
// 科目批量导入（粘贴金蝶科目表）
// 规格：docs/spec/master-data/account_bulk_import.md
// =====================================================================

/// 只解析、不写库，供界面预览。
#[tauri::command]
pub fn preview_account_import_cmd(text: String) -> Result<Vec<ParsedAccountRow>, String> {
    Ok(account_import::parse_account_lines(&text))
}

/// 粘贴文本 → 解析 → 写入当前公司科目表（只新增、不覆盖）。
#[tauri::command]
pub fn import_accounts_cmd(
    db: tauri::State<'_, Mutex<DbState>>,
    session: tauri::State<'_, Mutex<SessionState>>,
    text: String,
) -> Result<AccountImportReport, String> {
    let company_id = require_company(&db, &session)?;
    let rows = account_import::parse_account_lines(&text);
    let guard = db.lock().map_err(|e| format!("数据库锁失败: {e}"))?;
    let companies_guard = guard.company(&company_id)?;
    let conn = companies_guard
        .get(&company_id)
        .ok_or_else(|| "公司库未初始化".to_string())?;
    account_import::import_accounts(conn, &rows)
}

/// 弹系统文件对话框选一个科目表文本文件（.tsv / .csv / .txt），读成文本返回。
///
/// 读取与编码校验在 `account_import::read_account_text` 里，命令只负责选文件，
/// 这样校验逻辑可以单测，不依赖 GUI。
#[derive(serde::Serialize)]
pub struct AccountFilePayload {
    pub path: String,
    pub text: String,
}

#[tauri::command]
pub async fn pick_account_file_cmd(app: tauri::AppHandle) -> Result<AccountFilePayload, String> {
    use tauri_plugin_dialog::DialogExt;
    let picked = app
        .dialog()
        .file()
        .add_filter("科目表文本", &["tsv", "csv", "txt"])
        .blocking_pick_file()
        .ok_or_else(|| "用户取消了选择".to_string())?;

    let path = std::path::PathBuf::from(picked.to_string());
    let text = account_import::read_account_text(&path)?;
    Ok(AccountFilePayload {
        path: path.display().to_string(),
        text,
    })
}
