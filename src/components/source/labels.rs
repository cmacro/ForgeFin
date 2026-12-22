//! 原始凭证模块共用的展示辅助函数。
//!
//! 只做「编码 → 中文标签 / 文件大小 / 批次号」的格式化，
//! 不含业务计算，业务规则始终留在 `src-tauri`。

use crate::ipc::ImportBatch;

/// 来源类型中文标签(与 `src-tauri/src/commands/raw.rs` 的 code 一一对应)。
pub fn source_type_label(source_type: &str) -> &'static str {
    match source_type {
        "bank_flow" => "银行流水",
        "order_flow" => "订单流水",
        "pos_flow" => "POS流水",
        "summary_flow" => "数据汇总",
        "chat_record" => "聊天记录",
        "store_collection" => "店面收款",
        _ => "未识别",
    }
}

/// 文件类型徽标:TSV / CSV / XLSX,其他统一显示 FILE。
pub fn file_extension_label(file_name: &str) -> String {
    let ext = file_name
        .rsplit('.')
        .next()
        .map(|e| e.to_uppercase())
        .unwrap_or_default();
    match ext.as_str() {
        "TSV" | "CSV" | "XLSX" => ext,
        _ => "FILE".to_string(),
    }
}

/// 文件大小(仅用于列表展示,不参与任何金额计算)。
pub fn format_file_size(bytes: i64) -> String {
    if bytes <= 0 {
        return "—".to_string();
    }
    let kb = bytes as f64 / 1024.0;
    if kb < 1024.0 {
        format!("{kb:.1} KB")
    } else {
        format!("{:.1} MB", kb / 1024.0)
    }
}

/// 批次号:固定 `BT-` 前缀 + 6 位批次 id。
pub fn batch_no_from_id(id: i64) -> String {
    format!("BT-{id:06}")
}

/// 批次号(见 [`batch_no_from_id`])。
pub fn batch_no(batch: &ImportBatch) -> String {
    batch_no_from_id(batch.id)
}

/// 文件状态对应的圆点语气(ok / warn / danger)。
pub fn file_status_tone(status: &str) -> &'static str {
    match status {
        "imported" => "ok",
        "pending" => "warn",
        _ => "danger",
    }
}

/// 文件状态中文标签。
pub fn file_status_label(status: &str) -> &'static str {
    match status {
        "imported" => "已导入",
        "pending" => "待扫描",
        "unsupported" => "不支持的文件类型",
        _ => "未知",
    }
}
