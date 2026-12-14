//! 凭证打印的命令层：只做「取当前公司库 → 调数据层/排版 → 落盘 → 记记录」。
//! 规格：`docs/spec/voucher/voucher_printing.md`。

use std::sync::Mutex;

use serde::Serialize;
use tauri::State;

use crate::commands::raw::with_company_conn;
use crate::commands::session::SessionState;
use crate::db::DbState;
use crate::voucher_print::{
    pdf,
    store::{self, PrintBatch, PrintSelection, PrintedVoucher},
    PrintSettings,
};

#[derive(Clone, Debug, Serialize)]
pub struct ReprintedVoucher {
    pub voucher_no: String,
    pub times: u32,
}

/// 生成前的预检：本批有多少张、几张已打过、需要几张 A4。
#[derive(Clone, Debug, Serialize)]
pub struct PrintPreview {
    pub batch_index: usize,
    pub batch_total: usize,
    pub total_vouchers: usize,
    pub voucher_count: usize,
    pub sheet_count: usize,
    pub reprinted: Vec<ReprintedVoucher>,
}

/// 生成后的报告。
#[derive(Clone, Debug, Serialize)]
pub struct PrintOutcome {
    pub file_path: String,
    pub batch_index: usize,
    pub batch_total: usize,
    pub voucher_count: usize,
    pub sheet_count: usize,
    pub reprinted: Vec<ReprintedVoucher>,
    pub errors: Vec<PrintErrorItem>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PrintErrorItem {
    pub voucher_no: String,
    pub message: String,
}

fn reprinted_of(plan: &store::BatchPlan) -> Vec<ReprintedVoucher> {
    plan.reprinted
        .iter()
        .map(|(no, times)| ReprintedVoucher {
            voucher_no: no.clone(),
            times: *times,
        })
        .collect()
}

/// 只算不写：给弹窗显示「本批 40 张 = 20 张 A4，其中 12 张已打印过」。
#[tauri::command]
pub fn preview_print_batch_cmd(
    db: State<'_, Mutex<DbState>>,
    session: State<'_, Mutex<SessionState>>,
    selection: PrintSelection,
) -> Result<PrintPreview, String> {
    with_company_conn(&db, &session, |conn| {
        let plan = store::load_print_batch(conn, &selection)?;
        Ok(PrintPreview {
            batch_index: plan.batch_index,
            batch_total: plan.batch_total,
            total_vouchers: plan.total_vouchers,
            voucher_count: plan.vouchers.len(),
            sheet_count: plan.sheet_count,
            reprinted: reprinted_of(&plan),
        })
    })
}

/// 生成 PDF 并落盘，成功后写打印记录。
#[tauri::command]
pub fn print_vouchers_pdf_cmd(
    db: State<'_, Mutex<DbState>>,
    session: State<'_, Mutex<SessionState>>,
    selection: PrintSelection,
    save_path: String,
) -> Result<PrintOutcome, String> {
    if save_path.trim().is_empty() {
        return Err("请先选择 PDF 保存位置".to_string());
    }
    let (operator_id, operator_name) = session_operator(&session);

    with_company_conn(&db, &session, |conn| {
        let settings = store::load_settings(conn)?;
        let plan = store::load_print_batch(conn, &selection)?;
        if plan.vouchers.is_empty() {
            return Err("该期间没有可打印的凭证".to_string());
        }

        let font_path = pdf::resolve_font_path()?;
        let font_bytes = pdf::load_font_bytes(&font_path)?;

        let print_vouchers: Vec<pdf::PrintVoucher> = plan
            .vouchers
            .iter()
            .map(|v| pdf::PrintVoucher {
                voucher_no: v.no.clone(),
                date: v.date.clone(),
                lines: v.lines.clone(),
            })
            .collect();

        let rendered = pdf::render(&print_vouchers, &settings, &font_bytes)?;

        std::fs::write(&save_path, &rendered.bytes)
            .map_err(|e| format!("写入 PDF 失败 {save_path}: {e}"))?;

        // 只有真正进了 PDF 的凭证才记打印次数。
        let printed: Vec<PrintedVoucher> = rendered
            .printed
            .iter()
            .map(|idx| PrintedVoucher {
                voucher_id: plan.vouchers[*idx].id.clone(),
                voucher_no: plan.vouchers[*idx].no.clone(),
            })
            .collect();

        let now = crate::db::system::now_iso();
        let batch = PrintBatch {
            id: uuid::Uuid::new_v4().to_string(),
            batch_no: plan.batch_index + 1,
            voucher_count: printed.len(),
            sheet_count: rendered.sheet_count,
            file_path: save_path.clone(),
            operator_id,
            operator_name,
            printed_at: now,
        };
        store::record_batch(conn, &batch, &printed)?;

        Ok(PrintOutcome {
            file_path: save_path,
            batch_index: plan.batch_index,
            batch_total: plan.batch_total,
            voucher_count: printed.len(),
            sheet_count: rendered.sheet_count,
            reprinted: reprinted_of(&plan),
            errors: rendered
                .errors
                .iter()
                .map(|(idx, message)| PrintErrorItem {
                    voucher_no: plan.vouchers[*idx].no.clone(),
                    message: message.clone(),
                })
                .collect(),
        })
    })
}

/// 读本公司打印设置（默认值）。
#[tauri::command]
pub fn load_print_settings_cmd(
    db: State<'_, Mutex<DbState>>,
    session: State<'_, Mutex<SessionState>>,
) -> Result<PrintSettings, String> {
    with_company_conn(&db, &session, store::load_settings)
}

/// 保存打印设置，返回落库后的值。
#[tauri::command]
pub fn save_print_settings_cmd(
    db: State<'_, Mutex<DbState>>,
    session: State<'_, Mutex<SessionState>>,
    settings: PrintSettings,
) -> Result<PrintSettings, String> {
    with_company_conn(&db, &session, |conn| {
        store::save_settings(conn, &settings)?;
        store::load_settings(conn)
    })
}

fn session_operator(session: &State<'_, Mutex<SessionState>>) -> (Option<String>, Option<String>) {
    let Ok(guard) = session.lock() else {
        return (None, None);
    };
    let Ok(user) = guard.user.lock() else {
        return (None, None);
    };
    match user.as_ref() {
        Some(u) => (Some(u.id.clone()), Some(u.display_name.clone())),
        None => (None, None),
    }
}

/// 弹「另存为」对话框选 PDF 落地位置（取消返回 `None`）。
#[tauri::command]
pub async fn pick_print_pdf_path_cmd(
    app: tauri::AppHandle,
    default_name: String,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let picked = app
        .dialog()
        .file()
        .add_filter("PDF", &["pdf"])
        .set_file_name(default_name)
        .blocking_save_file();
    Ok(picked.map(|p| p.to_string()))
}

/// 用系统默认程序打开刚生成的 PDF（交给系统查看器去打印）。
#[tauri::command]
pub fn open_pdf_cmd(app: tauri::AppHandle, path: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|e| format!("打开 PDF 失败: {e}"))
}
