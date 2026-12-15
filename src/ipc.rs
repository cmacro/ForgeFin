use serde::{Deserialize, Serialize};

// =====================================================================
// IPC 类型定义: 前后端共享的数据结构,镜像 src-tauri 命令签名。
// =====================================================================

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UserInfo {
    pub id: String,
    pub username: String,
    pub display_name: String,
    pub department: Option<String>,
    pub is_admin: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CompanyBrief {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuthResult {
    pub user: UserInfo,
    pub companies: Vec<CompanyBrief>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CurrentUser {
    pub user: Option<UserInfo>,
    pub company_id: Option<String>,
    pub available_companies: Vec<CompanyBrief>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Company {
    pub id: String,
    pub name: String,
    pub tax_id: Option<String>,
    pub legal_person: Option<String>,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub currency: String,
    pub is_active: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CompanyInput {
    pub name: String,
    pub tax_id: Option<String>,
    pub legal_person: Option<String>,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub currency: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub code: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub account_type: String,
    pub balance_direction: String,
    pub is_leaf: bool,
    pub is_active: bool,
    pub description: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AccountInput {
    pub code: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub account_type: String,
    pub balance_direction: Option<String>,
    pub is_active: Option<bool>,
    pub description: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Contact {
    pub id: String,
    pub code: String,
    pub name: String,
    pub contact_type: String,
    pub tax_id: Option<String>,
    pub bank_account: Option<String>,
    pub bank_name: Option<String>,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub remark: Option<String>,
    pub is_active: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ContactInput {
    pub code: String,
    pub name: String,
    pub contact_type: String,
    pub tax_id: Option<String>,
    pub bank_account: Option<String>,
    pub bank_name: Option<String>,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub remark: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Voucher {
    pub id: String,
    pub voucher_no: String,
    pub voucher_date: String,
    pub voucher_type: String,
    pub summary: String,
    pub attachments: i32,
    pub status: String,
    pub debit_total: String,
    pub credit_total: String,
    pub operator_id: Option<String>,
    pub operator_name: Option<String>,
    pub auditor_id: Option<String>,
    pub auditor_name: Option<String>,
    pub audited_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VoucherEntry {
    pub id: String,
    pub voucher_id: String,
    pub line_no: i32,
    pub account_id: String,
    pub account_code: String,
    pub account_name: String,
    pub summary: Option<String>,
    pub debit: String,
    pub credit: String,
    pub contact_id: Option<String>,
    pub contact_name: Option<String>,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VoucherEntryInput {
    pub account_id: String,
    pub account_code: String,
    pub account_name: String,
    pub summary: Option<String>,
    pub debit: String,
    pub credit: String,
    pub contact_id: Option<String>,
    pub contact_name: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VoucherInput {
    pub voucher_no: String,
    pub voucher_date: String,
    pub voucher_type: String,
    pub summary: String,
    pub attachments: Option<i32>,
    pub operator_id: Option<String>,
    pub operator_name: Option<String>,
    pub entries: Vec<VoucherEntryInput>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct VoucherFilter {
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub voucher_no: Option<String>,
    pub voucher_type: Option<String>,
    pub status: Option<String>,
    pub page: Option<i32>,
    pub page_size: Option<i32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VoucherPage {
    pub items: Vec<Voucher>,
    pub total: i32,
    pub page: i32,
    pub page_size: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VoucherDetail {
    pub voucher: Voucher,
    pub entries: Vec<VoucherEntry>,
    pub audit_logs: Vec<AuditLog>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuditLog {
    pub id: String,
    pub voucher_id: String,
    pub action: String,
    pub operator_id: Option<String>,
    pub operator_name: Option<String>,
    pub comment: Option<String>,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BackupEntry {
    pub path: String,
    pub name: String,
    pub size: i64,
    pub modified: i64,
}

// =====================================================================
// 原始凭证 IPC 类型
// =====================================================================

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RawFileInfo {
    pub file_path: String,
    pub file_name: String,
    pub source_type: String,
    pub status: String,
    pub row_count: i32,
    /// 文件字节数(导入中心列表展示「行数 · 大小」)。
    #[serde(default)]
    pub file_size: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ImportResult {
    pub file_name: String,
    pub batch_id: i64,
    pub source_type: String,
    pub row_count: i32,
    pub file_hash: String,
    #[serde(default)]
    pub skipped_count: i32,
    #[serde(default)]
    pub balance_check_warning: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ImportDirResult {
    pub imported: Vec<ImportResult>,
    pub skipped: Vec<String>,
    pub errors: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ImportBatch {
    pub id: i64,
    pub file_path: String,
    pub file_name: String,
    pub source_type: String,
    pub row_count: i32,
    pub imported_at: String,
    pub created_by: Option<String>,
    /// 该批次写入失败(重复行被跳过)的条数。
    #[serde(default)]
    pub failed_count: i32,
}

/// 单一原始列 → 目标字段的识别结果。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ColumnMapping {
    /// 原始表头;`None` 表示原始文件缺少该列。
    pub raw_header: Option<String>,
    /// 预览样本值(最多两条)。
    pub samples: Vec<String>,
    /// 识别到的目标字段。
    pub target: String,
    /// 目标字段类型:date / text / enum / decimal / masked。
    pub kind: String,
    /// 是否在原始文件中找到对应列。
    pub matched: bool,
}

/// 原始文件预览(列映射面板的唯一数据来源)。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RawFilePreview {
    pub file_name: String,
    pub source_type: String,
    pub total_rows: i32,
    pub columns: Vec<ColumnMapping>,
    /// 缺失的关键目标字段(缺列不阻断导入)。
    pub missing_columns: Vec<String>,
}

// =====================================================================
// invoke 封装。统一错误为 String。
//
// 通过 `window.__TAURI__.core.invoke` 调用 Rust 命令(tauri.conf.json
// 已开启 withGlobalTauri)。避免在前端 crate 引入 tauri 重依赖。
// =====================================================================

use js_sys::Reflect;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;

fn tauri_invoke(
    cmd: String,
    args: JsValue,
) -> impl std::future::Future<Output = Result<JsValue, String>> {
    async move {
        let global = js_sys::global();
        let tauri = Reflect::get(&global, &JsValue::from_str("__TAURI__"))
            .map_err(|e| format!("TAURI 未注入: {e:?}"))?;
        let core = Reflect::get(&tauri, &JsValue::from_str("core"))
            .map_err(|e| format!("TAURI.core 未注入: {e:?}"))?;
        let invoke_fn = Reflect::get(&core, &JsValue::from_str("invoke"))
            .map_err(|e| format!("TAURI.core.invoke 未注入: {e:?}"))?;
        let invoke_fn = invoke_fn
            .dyn_into::<js_sys::Function>()
            .map_err(|e| format!("invoke 不是 Function: {e:?}"))?;
        let cmd_val = JsValue::from_str(&cmd);
        let args_arr = js_sys::Array::new();
        args_arr.push(&cmd_val);
        args_arr.push(&args);
        let promise = Reflect::apply(&invoke_fn, &JsValue::undefined(), &args_arr)
            .map_err(|e| format!("invoke 调用失败: {e:?}"))?;
        let promise = wasm_bindgen::JsCast::dyn_into::<js_sys::Promise>(promise)
            .map_err(|e| format!("invoke 返回非 Promise: {e:?}"))?;
        JsFuture::from(promise)
            .await
            .map_err(|e| format!("命令 {cmd} 执行失败: {e:?}"))
    }
}

pub async fn invoke<T: serde::de::DeserializeOwned>(
    cmd: &str,
    args: &impl Serialize,
) -> Result<T, String> {
    let args_val = serde_wasm_bindgen::to_value(args).map_err(|e| e.to_string())?;
    let res = tauri_invoke(cmd.to_string(), args_val).await?;
    serde_wasm_bindgen::from_value(res).map_err(|e| e.to_string())
}

pub async fn login(username: String, password: String) -> Result<AuthResult, String> {
    invoke(
        "login_cmd",
        &serde_json::json!({"username": username, "password": password}),
    )
    .await
}

pub async fn logout() -> Result<(), String> {
    invoke("logout_cmd", &()).await
}

pub async fn current_user() -> Result<CurrentUser, String> {
    invoke("current_user_cmd", &()).await
}

pub async fn set_current_company(company_id: String) -> Result<(), String> {
    invoke(
        "set_current_company_cmd",
        &serde_json::json!({"companyId": company_id}),
    )
    .await
}

pub async fn list_companies() -> Result<Vec<Company>, String> {
    invoke("list_companies_cmd", &()).await
}

pub async fn create_company(input: &CompanyInput) -> Result<Company, String> {
    invoke("create_company_cmd", &serde_json::json!({"input": input})).await
}

pub async fn update_company(id: String, input: &CompanyInput) -> Result<Company, String> {
    invoke(
        "update_company_cmd",
        &serde_json::json!({"id": id, "input": input}),
    )
    .await
}

pub async fn delete_company(id: String) -> Result<(), String> {
    invoke("delete_company_cmd", &serde_json::json!({"id": id})).await
}

pub async fn list_accounts() -> Result<Vec<Account>, String> {
    invoke("list_accounts_cmd", &()).await
}

// ---------------------------------------------------------------------
// 科目批量导入（docs/spec/master-data/account_bulk_import.md）
// ---------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AccountImportRow {
    pub line_no: usize,
    pub raw: String,
    pub code: String,
    pub name: String,
    pub account_type: String,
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

pub async fn preview_account_import(text: String) -> Result<Vec<AccountImportRow>, String> {
    invoke(
        "preview_account_import_cmd",
        &serde_json::json!({ "text": text }),
    )
    .await
}

pub async fn import_accounts(text: String) -> Result<AccountImportReport, String> {
    invoke("import_accounts_cmd", &serde_json::json!({ "text": text })).await
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AccountFilePayload {
    pub path: String,
    pub text: String,
}

/// 弹系统文件对话框选科目表文本文件（.tsv / .csv / .txt，仅 UTF-8）。
pub async fn pick_account_file() -> Result<AccountFilePayload, String> {
    invoke("pick_account_file_cmd", &()).await
}

// ---------------------------------------------------------------------
// 出凭证（docs/spec/voucher/summary_to_voucher.md）
// ---------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SummaryVoucherRequest {
    pub date_from: String,
    pub date_to: String,
    pub force_regenerate: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoucherLine {
    pub account_code: String,
    pub account_name: String,
    /// 分（整数文本）
    pub debit: String,
    pub credit: String,
    pub summary: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PreviewVoucher {
    pub summary_id: i64,
    pub summary_date: String,
    pub summary_text: String,
    pub project: String,
    pub direction: String,
    pub lines: Vec<VoucherLine>,
    pub balanced: bool,
    pub unmapped: bool,
    pub already_generated: bool,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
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

pub async fn preview_summary_vouchers(
    request: &SummaryVoucherRequest,
) -> Result<PreviewReport, String> {
    invoke(
        "preview_summary_vouchers_cmd",
        &serde_json::json!({ "request": request }),
    )
    .await
}

pub async fn generate_summary_vouchers(
    request: &SummaryVoucherRequest,
) -> Result<GenerateReport, String> {
    invoke(
        "generate_summary_vouchers_cmd",
        &serde_json::json!({ "request": request }),
    )
    .await
}

pub async fn save_voucher_generation_settings(
    cash_account_code: String,
    fee_account_code: String,
) -> Result<(), String> {
    invoke(
        "save_voucher_generation_settings_cmd",
        &serde_json::json!({
            "cashAccountCode": cash_account_code,
            "feeAccountCode": fee_account_code,
        }),
    )
    .await
}

pub async fn upsert_project_account_map(
    direction: String,
    project: String,
    account_code: String,
) -> Result<(), String> {
    invoke(
        "upsert_project_account_map_cmd",
        &serde_json::json!({
            "direction": direction,
            "project": project,
            "accountCode": account_code,
        }),
    )
    .await
}

/// 分（整数文本）→ 元（两位小数文本）。界面统一走这里，避免各页面各写一套。
pub fn cents_to_yuan(cents: &str) -> String {
    let Ok(value) = cents.trim().parse::<i64>() else {
        return cents.to_string();
    };
    let sign = if value < 0 { "-" } else { "" };
    let abs = value.abs();
    format!("{sign}{}.{:02}", abs / 100, abs % 100)
}

pub async fn create_account(input: &AccountInput) -> Result<Account, String> {
    invoke("create_account_cmd", &serde_json::json!({"input": input})).await
}

pub async fn update_account(id: String, input: &AccountInput) -> Result<Account, String> {
    invoke(
        "update_account_cmd",
        &serde_json::json!({"id": id, "input": input}),
    )
    .await
}

pub async fn delete_account(id: String) -> Result<(), String> {
    invoke("delete_account_cmd", &serde_json::json!({"id": id})).await
}

pub async fn list_contacts(contact_type: Option<String>) -> Result<Vec<Contact>, String> {
    invoke(
        "list_contacts_cmd",
        &serde_json::json!({"contact_type": contact_type}),
    )
    .await
}

pub async fn create_contact(input: &ContactInput) -> Result<Contact, String> {
    invoke("create_contact_cmd", &serde_json::json!({"input": input})).await
}

pub async fn update_contact(id: String, input: &ContactInput) -> Result<Contact, String> {
    invoke(
        "update_contact_cmd",
        &serde_json::json!({"id": id, "input": input}),
    )
    .await
}

pub async fn delete_contact(id: String) -> Result<(), String> {
    invoke("delete_contact_cmd", &serde_json::json!({"id": id})).await
}

pub async fn create_voucher(input: &VoucherInput) -> Result<Voucher, String> {
    invoke("create_voucher_cmd", &serde_json::json!({"input": input})).await
}

pub async fn list_vouchers(filter: &VoucherFilter) -> Result<VoucherPage, String> {
    invoke("list_vouchers_cmd", &serde_json::json!({"filter": filter})).await
}

pub async fn get_voucher(id: String) -> Result<VoucherDetail, String> {
    invoke("get_voucher_cmd", &serde_json::json!({"id": id})).await
}

pub async fn delete_voucher(id: String) -> Result<(), String> {
    invoke("delete_voucher_cmd", &serde_json::json!({"id": id})).await
}

pub async fn audit_voucher(id: String, comment: Option<String>) -> Result<Voucher, String> {
    invoke(
        "audit_voucher_cmd",
        &serde_json::json!({"id": id, "comment": comment}),
    )
    .await
}

pub async fn next_voucher_no(voucher_type: String, voucher_date: String) -> Result<String, String> {
    invoke(
        "next_voucher_no_cmd",
        &serde_json::json!({"voucher_type": voucher_type, "voucher_date": voucher_date}),
    )
    .await
}

pub async fn backup_company(company_id: String) -> Result<String, String> {
    invoke(
        "backup_company_cmd",
        &serde_json::json!({"company_id": company_id}),
    )
    .await
}

pub async fn backup_system() -> Result<String, String> {
    invoke("backup_system_cmd", &()).await
}

pub async fn list_backups() -> Result<Vec<BackupEntry>, String> {
    invoke("list_backups_cmd", &()).await
}

pub async fn restore_company(
    company_id: String,
    backup_path: String,
    confirm: bool,
) -> Result<(), String> {
    invoke(
        "restore_company_cmd",
        &serde_json::json!({"company_id": company_id, "backup_path": backup_path, "confirm": confirm}),
    )
    .await
}

pub async fn scan_raw_directory(path: String) -> Result<Vec<RawFileInfo>, String> {
    invoke("scan_raw_directory_cmd", &serde_json::json!({"path": path})).await
}

pub async fn select_raw_directory() -> Result<String, String> {
    invoke("select_raw_directory_cmd", &()).await
}

pub async fn read_source_file(file_path: String) -> Result<String, String> {
    invoke(
        "read_source_file_cmd",
        &serde_json::json!({"filePath": file_path}),
    )
    .await
}

pub async fn preview_raw_file(file_path: String) -> Result<RawFilePreview, String> {
    invoke(
        "preview_raw_file_cmd",
        &serde_json::json!({"filePath": file_path}),
    )
    .await
}

pub async fn auto_import_raw_directory(path: String) -> Result<ImportDirResult, String> {
    invoke(
        "auto_import_raw_directory_cmd",
        &serde_json::json!({"path": path}),
    )
    .await
}

pub async fn import_raw_file(
    file_path: String,
    batch_id: Option<String>,
    source_type: Option<String>,
) -> Result<ImportResult, String> {
    invoke(
        "import_raw_file_cmd",
        &serde_json::json!({"filePath": file_path, "batchId": batch_id, "sourceType": source_type}),
    )
    .await
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct RawRecordFilter {
    pub source_type: Option<String>,
    pub batch_id: Option<i64>,
    pub page: i32,
    pub page_size: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RawRecord {
    pub id: i64,
    pub source_type: String,
    pub source_type_name: String,
    pub import_batch_id: i64,
    pub source_file_name: String,
    pub source_row_no: i32,
    pub record_no: Option<String>,
    pub record_date: Option<String>,
    pub amount_total: Option<String>,
    pub balance: Option<String>,
    pub currency: String,
    pub counterpart_info: Option<String>,
    pub summary: Option<String>,
    pub status: String,
    pub created_at: String,
    pub file_path: String,
    /// 余额连续性校验结果:
    /// - `"ok"`:本行余额与(上一行余额 + 转入 - 转出)严格相等
    /// - `"mismatch"`:不一致
    /// - `"skip"`:无法计算(余额缺失/无上一行等)
    /// - `None`:不适用(非 bank_flow)
    #[serde(default)]
    pub balance_check_status: Option<String>,
    /// 余额连续性财务确认时间(ISO8601 字符串)。非 NULL 时表示该行已被财务人员确认,
    /// 即便 `balance_check_status` 为 `mismatch` 也不在 UI 展示红底告警。
    #[serde(default)]
    pub balance_confirmed_at: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AttachmentInfo {
    pub id: i64,
    pub entity_type: String,
    pub entity_id: String,
    pub file_name: String,
    pub file_size: i64,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuditLogEntry {
    pub id: i64,
    pub entity_type: String,
    pub entity_id: Option<String>,
    pub action: String,
    pub operator_name: Option<String>,
    pub comment: Option<String>,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RawRecordPage {
    pub items: Vec<RawRecord>,
    pub total: i32,
    pub page: i32,
    pub page_size: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RawRecordDetail {
    pub record: RawRecord,
    pub raw_data: String,
    pub attachments: Vec<AttachmentInfo>,
    pub audit_logs: Vec<AuditLogEntry>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReconcileResult {
    pub matched_dates: Vec<String>,
    pub diff_dates: Vec<String>,
    pub created_summary_ids: Vec<i64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct GenerateSummaryResult {
    pub date_from: String,
    pub date_to: String,
    pub generated_count: i32,
    pub skipped_count: i32,
    pub errors: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReconciliationItem {
    pub id: i64,
    pub summary_date: String,
    pub source_type: String,
    pub bank_amount: String,
    pub order_amount: String,
    pub diff_amount: String,
    pub review_status: String,
    pub voucher_id: Option<String>,
    pub voucher_no: Option<String>,
    pub comment: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReconciliationPage {
    pub items: Vec<ReconciliationItem>,
    pub total: i32,
    pub page: i32,
    pub page_size: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VoucherSummary {
    pub id: String,
    pub voucher_no: String,
    pub voucher_date: String,
    pub summary: String,
    pub debit_total: String,
    pub credit_total: String,
}

// =====================================================================
// 银行流水 IPC 类型(独立表 bank_flows)
// =====================================================================

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BankFlowRecord {
    pub id: i64,
    pub import_batch_id: i64,
    pub record_no: Option<String>,
    pub record_date: Option<String>,
    pub amount_in: Option<String>,
    pub amount_out: Option<String>,
    pub amount_total: Option<String>,
    pub balance: Option<String>,
    pub currency: String,
    pub counterpart_info: Option<String>,
    pub summary: Option<String>,
    pub status: String,
    pub created_at: String,
    #[serde(default)]
    pub balance_check_status: Option<String>,
    #[serde(default)]
    pub balance_confirmed_at: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BankFlowFilter {
    pub batch_id: Option<i64>,
    pub page: i32,
    pub page_size: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BankFlowPage {
    pub items: Vec<BankFlowRecord>,
    pub total: i32,
    pub page: i32,
    pub page_size: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BankFlowDetail {
    pub record: BankFlowRecord,
    pub raw_data: String,
    pub source_file_name: String,
    pub source_row_no: i32,
    pub file_path: String,
}

impl From<BankFlowRecord> for RawRecord {
    fn from(b: BankFlowRecord) -> Self {
        RawRecord {
            id: b.id,
            source_type: "bank_flow".to_string(),
            source_type_name: "银行流水".to_string(),
            import_batch_id: b.import_batch_id,
            source_file_name: String::new(),
            source_row_no: 0,
            record_no: b.record_no,
            record_date: b.record_date,
            amount_total: b.amount_total,
            balance: b.balance,
            currency: b.currency,
            counterpart_info: b.counterpart_info,
            summary: b.summary,
            status: b.status,
            created_at: b.created_at,
            file_path: String::new(),
            balance_check_status: b.balance_check_status,
            balance_confirmed_at: b.balance_confirmed_at,
        }
    }
}

impl From<BankFlowDetail> for RawRecordDetail {
    fn from(d: BankFlowDetail) -> Self {
        let mut record: RawRecord = d.record.into();
        record.source_file_name = d.source_file_name;
        record.source_row_no = d.source_row_no;
        record.file_path = d.file_path;
        RawRecordDetail {
            record,
            raw_data: d.raw_data,
            attachments: Vec::new(),
            audit_logs: Vec::new(),
        }
    }
}

// =====================================================================
// 订单流水 IPC 类型(独立表 order_flows)
// =====================================================================

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OrderFlowRecord {
    pub id: i64,
    pub import_batch_id: i64,
    pub record_no: Option<String>,
    pub record_date: Option<String>,
    pub amount_total: Option<String>,
    pub currency: String,
    pub counterpart_info: Option<String>,
    pub summary: Option<String>,
    pub status: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct OrderFlowFilter {
    pub batch_id: Option<i64>,
    pub page: i32,
    pub page_size: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OrderFlowPage {
    pub items: Vec<OrderFlowRecord>,
    pub total: i32,
    pub page: i32,
    pub page_size: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OrderFlowDetail {
    pub record: OrderFlowRecord,
    pub raw_data: String,
    pub source_file_name: String,
    pub source_row_no: i32,
    pub file_path: String,
}

impl From<OrderFlowRecord> for RawRecord {
    fn from(o: OrderFlowRecord) -> Self {
        RawRecord {
            id: o.id,
            source_type: "order_flow".to_string(),
            source_type_name: "订单流水".to_string(),
            import_batch_id: o.import_batch_id,
            source_file_name: String::new(),
            source_row_no: 0,
            record_no: o.record_no,
            record_date: o.record_date,
            amount_total: o.amount_total,
            balance: None,
            currency: o.currency,
            counterpart_info: o.counterpart_info,
            summary: o.summary,
            status: o.status,
            created_at: o.created_at,
            file_path: String::new(),
            balance_check_status: None,
            balance_confirmed_at: None,
        }
    }
}

impl From<OrderFlowDetail> for RawRecordDetail {
    fn from(d: OrderFlowDetail) -> Self {
        let mut record: RawRecord = d.record.into();
        record.source_file_name = d.source_file_name;
        record.source_row_no = d.source_row_no;
        record.file_path = d.file_path;
        RawRecordDetail {
            record,
            raw_data: d.raw_data,
            attachments: Vec::new(),
            audit_logs: Vec::new(),
        }
    }
}

pub async fn list_raw_records(filter: &RawRecordFilter) -> Result<RawRecordPage, String> {
    invoke(
        "list_raw_records_cmd",
        &serde_json::json!({"filter": filter}),
    )
    .await
}

pub async fn get_raw_record(id: i64) -> Result<Option<RawRecordDetail>, String> {
    invoke("get_raw_record_cmd", &serde_json::json!({"id": id})).await
}

/// UI 列显示偏好(账套级 × 来源类型)。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ColumnPrefs {
    pub source_type: String,
    pub columns: std::collections::BTreeMap<String, bool>,
}

pub async fn get_column_prefs(source_type: String) -> Result<ColumnPrefs, String> {
    invoke(
        "get_column_prefs_cmd",
        &serde_json::json!({"sourceType": source_type}),
    )
    .await
}

pub async fn save_column_prefs(
    source_type: String,
    columns: std::collections::BTreeMap<String, bool>,
) -> Result<ColumnPrefs, String> {
    invoke(
        "save_column_prefs_cmd",
        &serde_json::json!({"sourceType": source_type, "columns": columns}),
    )
    .await
}

pub async fn reconcile(date: String) -> Result<ReconcileResult, String> {
    invoke("reconcile_cmd", &serde_json::json!({"date": date})).await
}

pub async fn generate_summary(
    date_from: String,
    date_to: String,
) -> Result<GenerateSummaryResult, String> {
    invoke(
        "generate_summary_cmd",
        &serde_json::json!({"dateFrom": date_from, "dateTo": date_to}),
    )
    .await
}

pub async fn list_reconciliation_items(
    date: Option<String>,
    status: Option<String>,
    page: i32,
    page_size: i32,
) -> Result<ReconciliationPage, String> {
    invoke(
        "list_reconciliation_items_cmd",
        &serde_json::json!({"date": date, "status": status, "page": page, "pageSize": page_size}),
    )
    .await
}

pub async fn review_summary(
    summary_id: i64,
    approve: bool,
    comment: Option<String>,
) -> Result<Option<VoucherSummary>, String> {
    invoke(
        "review_summary_cmd",
        &serde_json::json!({"summaryId": summary_id, "approve": approve, "comment": comment}),
    )
    .await
}

pub async fn list_audit_logs(
    entity_type: Option<String>,
    entity_id: Option<String>,
    page: i32,
    page_size: i32,
) -> Result<(Vec<AuditLogEntry>, i32), String> {
    invoke(
        "list_raw_audit_logs_cmd",
        &serde_json::json!({"entityType": entity_type, "entityId": entity_id, "page": page, "pageSize": page_size}),
    )
    .await
}

pub async fn list_import_batches(
    source_type: Option<String>,
    months: Option<i32>,
) -> Result<Vec<ImportBatch>, String> {
    invoke(
        "list_import_batches_cmd",
        &serde_json::json!({"sourceType": source_type, "months": months}),
    )
    .await
}

pub async fn get_import_batch(batch_id: i64) -> Result<Option<ImportBatch>, String> {
    invoke(
        "get_import_batch_cmd",
        &serde_json::json!({"batchId": batch_id}),
    )
    .await
}

// =====================================================================
// 数据汇总 IPC (独立表 data_summaries)
// =====================================================================

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DataSummaryRecord {
    pub id: i64,
    pub summary_date: String,
    pub receipt_no: Option<String>,
    pub category: String,
    pub project: String,
    pub reason: Option<String>,
    pub payment_method: Option<String>,
    pub payment_amount: String,
    pub fee: String,
    pub actual_income: String,
    pub expense: String,
    pub balance: Option<String>,
    pub remarks: Option<String>,
    pub source_info: Option<String>,
    pub voucher_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DataSummaryInput {
    pub summary_date: String,
    pub receipt_no: Option<String>,
    pub category: String,
    pub project: String,
    pub reason: Option<String>,
    pub payment_method: Option<String>,
    pub payment_amount: Option<String>,
    pub fee: Option<String>,
    pub actual_income: Option<String>,
    pub expense: Option<String>,
    pub balance: Option<String>,
    pub remarks: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DataSummaryFilter {
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub category: Option<String>,
    pub project: Option<String>,
    pub page: i32,
    pub page_size: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DataSummaryPage {
    pub items: Vec<DataSummaryRecord>,
    pub total: i32,
    pub page: i32,
    pub page_size: i32,
}

pub async fn list_data_summaries(filter: &DataSummaryFilter) -> Result<DataSummaryPage, String> {
    invoke(
        "list_data_summaries_cmd",
        &serde_json::json!({"filter": filter}),
    )
    .await
}

pub async fn get_data_summary(id: i64) -> Result<Option<DataSummaryRecord>, String> {
    invoke("get_data_summary_cmd", &serde_json::json!({"id": id})).await
}

pub async fn create_data_summary(input: &DataSummaryInput) -> Result<DataSummaryRecord, String> {
    invoke(
        "create_data_summary_cmd",
        &serde_json::json!({"input": input}),
    )
    .await
}

pub async fn update_data_summary(
    id: i64,
    input: &DataSummaryInput,
) -> Result<DataSummaryRecord, String> {
    invoke(
        "update_data_summary_cmd",
        &serde_json::json!({"id": id, "input": input}),
    )
    .await
}

pub async fn delete_data_summary(id: i64) -> Result<(), String> {
    invoke("delete_data_summary_cmd", &serde_json::json!({"id": id})).await
}

// =====================================================================
// 手续费率 IPC
// =====================================================================

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FeeRate {
    pub id: i64,
    pub payment_method: String,
    pub rate: String,
    pub description: Option<String>,
    pub is_active: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FeeRateInput {
    pub payment_method: String,
    pub rate: String,
    pub description: Option<String>,
    pub is_active: Option<bool>,
}

pub async fn list_fee_rates() -> Result<Vec<FeeRate>, String> {
    invoke("list_fee_rates_cmd", &()).await
}

pub async fn update_fee_rate(id: i64, input: &FeeRateInput) -> Result<FeeRate, String> {
    invoke(
        "update_fee_rate_cmd",
        &serde_json::json!({"id": id, "input": input}),
    )
    .await
}

// =====================================================================
// 银行流水 IPC (独立表 bank_flows)
// =====================================================================

pub async fn list_bank_flows(filter: &BankFlowFilter) -> Result<BankFlowPage, String> {
    invoke(
        "list_bank_flows_cmd",
        &serde_json::json!({"filter": filter}),
    )
    .await
}

pub async fn get_bank_flow(id: i64) -> Result<Option<BankFlowDetail>, String> {
    invoke("get_bank_flow_cmd", &serde_json::json!({"id": id})).await
}

pub async fn confirm_bank_balance_batch(batch_id: i64) -> Result<i64, String> {
    invoke(
        "confirm_bank_balance_batch_cmd",
        &serde_json::json!({"batchId": batch_id}),
    )
    .await
}

pub async fn unconfirm_bank_balance_batch(batch_id: i64) -> Result<i64, String> {
    invoke(
        "unconfirm_bank_balance_batch_cmd",
        &serde_json::json!({"batchId": batch_id}),
    )
    .await
}

// =====================================================================
// 订单流水 IPC (独立表 order_flows)
// =====================================================================

pub async fn list_order_flows(filter: &OrderFlowFilter) -> Result<OrderFlowPage, String> {
    invoke(
        "list_order_flows_cmd",
        &serde_json::json!({"filter": filter}),
    )
    .await
}

pub async fn get_order_flow(id: i64) -> Result<Option<OrderFlowDetail>, String> {
    invoke("get_order_flow_cmd", &serde_json::json!({"id": id})).await
}

const IMPORT_DIR_KEY: &str = "forgefin_import_dir";

pub fn get_stored_import_dir() -> Option<String> {
    let window = web_sys::window()?;
    let result = window.local_storage().ok()?;
    let storage = result?;
    storage.get(IMPORT_DIR_KEY).ok().flatten()
}

pub fn set_stored_import_dir(path: &str) {
    let window = web_sys::window().unwrap();
    if let Ok(Some(storage)) = window.local_storage() {
        let _ = storage.set(IMPORT_DIR_KEY, path);
    }
}

// =====================================================================
// 凭证打印（MVP-3）
// 规格：docs/spec/voucher/voucher_printing.md
// =====================================================================

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PrintSelection {
    pub date_from: String,
    pub date_to: String,
    pub status: Option<String>,
    pub batch_index: usize,
    pub batch_size: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PrintSettings {
    /// plain | uppercase | both
    pub amount_mode: String,
    pub show_creator: bool,
    pub show_auditor: bool,
    pub show_bookkeeper: bool,
    pub show_cashier: bool,
    pub show_manager: bool,
    pub batch_size: usize,
}

impl Default for PrintSettings {
    fn default() -> Self {
        Self {
            amount_mode: "plain".to_string(),
            show_creator: true,
            show_auditor: true,
            show_bookkeeper: true,
            show_cashier: false,
            show_manager: false,
            batch_size: 40,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReprintedVoucher {
    pub voucher_no: String,
    pub times: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PrintErrorItem {
    pub voucher_no: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PrintPreview {
    pub batch_index: usize,
    pub batch_total: usize,
    pub total_vouchers: usize,
    pub voucher_count: usize,
    pub sheet_count: usize,
    pub reprinted: Vec<ReprintedVoucher>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PrintOutcome {
    pub file_path: String,
    pub batch_index: usize,
    pub batch_total: usize,
    pub voucher_count: usize,
    pub sheet_count: usize,
    pub reprinted: Vec<ReprintedVoucher>,
    pub errors: Vec<PrintErrorItem>,
}

pub async fn preview_print_batch(selection: &PrintSelection) -> Result<PrintPreview, String> {
    invoke(
        "preview_print_batch_cmd",
        &serde_json::json!({ "selection": selection }),
    )
    .await
}

pub async fn print_vouchers_pdf(
    selection: &PrintSelection,
    save_path: String,
) -> Result<PrintOutcome, String> {
    invoke(
        "print_vouchers_pdf_cmd",
        &serde_json::json!({ "selection": selection, "savePath": save_path }),
    )
    .await
}

pub async fn load_print_settings() -> Result<PrintSettings, String> {
    invoke("load_print_settings_cmd", &()).await
}

pub async fn save_print_settings(settings: &PrintSettings) -> Result<PrintSettings, String> {
    invoke(
        "save_print_settings_cmd",
        &serde_json::json!({ "settings": settings }),
    )
    .await
}

pub async fn pick_print_pdf_path(default_name: String) -> Result<Option<String>, String> {
    invoke(
        "pick_print_pdf_path_cmd",
        &serde_json::json!({ "defaultName": default_name }),
    )
    .await
}

pub async fn open_pdf(path: String) -> Result<(), String> {
    invoke("open_pdf_cmd", &serde_json::json!({ "path": path })).await
}

// =====================================================================
// 报表（MVP-4）：总账 / 明细账
// 规格：docs/spec/reporting/general_ledger.md、docs/spec/reporting/detail_ledger.md
// =====================================================================

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerQuery {
    pub date_from: String,
    pub date_to: String,
    pub include_unaudited: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerRow {
    pub account_code: String,
    pub account_name: String,
    pub account_type: String,
    pub opening_net_cents: i64,
    pub debit_cents: i64,
    pub credit_cents: i64,
    pub closing_net_cents: i64,
    pub closing_side: String,
    pub closing_amount_cents: i64,
    pub has_movement: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerTotals {
    pub debit_cents: i64,
    pub credit_cents: i64,
    pub balanced: bool,
    pub accounts_with_movement: usize,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LedgerReport {
    pub date_from: String,
    pub date_to: String,
    pub rows: Vec<LedgerRow>,
    pub totals: LedgerTotals,
}

impl Default for LedgerTotals {
    fn default() -> Self {
        Self {
            debit_cents: 0,
            credit_cents: 0,
            balanced: true,
            accounts_with_movement: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetailLedgerRow {
    pub voucher_no: String,
    pub voucher_date: String,
    pub summary: String,
    pub debit_cents: i64,
    pub credit_cents: i64,
    pub balance_net_cents: i64,
    pub balance_side: String,
    pub balance_amount_cents: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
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

pub async fn general_ledger(query: &LedgerQuery) -> Result<LedgerReport, String> {
    invoke("general_ledger_cmd", &serde_json::json!({ "query": query })).await
}

pub async fn detail_ledger(
    query: &LedgerQuery,
    account_code: String,
) -> Result<DetailLedgerReport, String> {
    invoke(
        "detail_ledger_cmd",
        &serde_json::json!({ "query": query, "accountCode": account_code }),
    )
    .await
}
