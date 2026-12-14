//! 凭证 PDF 排版：A4 纵向、上下两张凭证、中线裁切标记、半区分叠。
//! 规格：`docs/spec/voucher/voucher_printing.md`。
//!
//! 这个模块不碰数据库，也不决定打哪些凭证：它只把「按顺序排好的凭证列表」画成 PDF 字节。
//! 顺序由 `super::imposition` 决定，设置由 `PrintSettings` 决定。

use std::path::{Path, PathBuf};

use printpdf::{
    BuiltinFont, Color, FontId, Line, LineDashPattern, LinePoint, Mm, Op, PaintMode, ParsedFont,
    PdfDocument, PdfFontHandle, PdfPage, PdfSaveOptions, Point, Pt, Rect, Rgb, TextItem,
};

use crate::money::{cents_to_yuan, yuan_to_uppercase};

use super::{imposition, PrintSettings};

/// 单页凭证最多几条分录。超出不截断、不跨页——跨页会把一张凭证撕成两半。
pub const MAX_LINES_PER_VOUCHER: usize = 8;

/// 一行分录（金额单位：分）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrintLine {
    pub summary: String,
    pub account_code: String,
    pub account_name: String,
    pub debit_cents: i64,
    pub credit_cents: i64,
}

/// 一张要打印的凭证。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrintVoucher {
    pub voucher_no: String,
    pub date: String,
    pub lines: Vec<PrintLine>,
}

/// 排版结果。`printed` 是 `vouchers` 里真正进了 PDF 的下标（顺序与 PDF 内一致）。
#[derive(Clone, Debug)]
pub struct RenderedPdf {
    pub bytes: Vec<u8>,
    pub sheet_count: usize,
    pub printed: Vec<usize>,
    /// `(vouchers 下标, 原因)`：分录过多、借贷不平、没有分录。
    pub errors: Vec<(usize, String)>,
}

// A4 纵向与两张一页的几何（单位 mm）。
const PAGE_W: f32 = 210.0;
const PAGE_H: f32 = 297.0;
const HALF_H: f32 = 148.5;
const BOX_X0: f32 = 8.0;
const BOX_X1: f32 = 202.0;
const BOX_TOP: f32 = 289.0;
const BOX_BOTTOM: f32 = 8.0;
const ROW_H: f32 = 7.0;

// 列边界（摘要 / 编码 / 名称 / 借方 / 贷方）
const COL_X: [f32; 6] = [8.0, 68.0, 96.0, 152.0, 177.0, 202.0];

fn black() -> Color {
    Color::Rgb(Rgb::new(0.0, 0.0, 0.0, None))
}

/// 大致的文字宽度（mm）：中日韩字符按 1 em，其余按 0.55 em。
///
/// PDF 里不做真正的字形度量，这个近似只用于右对齐与截断，
/// 目的是让「凭证号」「上半/下半」不越出凭证框。
fn approx_width_mm(text: &str, size_pt: f32) -> f32 {
    let em_mm = size_pt * 25.4 / 72.0;
    text.chars()
        .map(|c| {
            if (c as u32) > 0x2E80 {
                em_mm
            } else {
                em_mm * 0.55
            }
        })
        .sum()
}

fn right_aligned_x(text: &str, size_pt: f32, right_mm: f32) -> f32 {
    (right_mm - approx_width_mm(text, size_pt)).max(BOX_X0)
}

fn truncate_to_mm(text: &str, max_mm: f32, size_pt: f32) -> String {
    if approx_width_mm(text, size_pt) <= max_mm {
        return text.to_string();
    }
    let ellipsis = "…";
    let budget = max_mm - approx_width_mm(ellipsis, size_pt);
    let mut out = String::new();
    let mut width = 0.0;
    for c in text.chars() {
        let w = approx_width_mm(&c.to_string(), size_pt);
        if width + w > budget {
            break;
        }
        width += w;
        out.push(c);
    }
    out.push_str(ellipsis);
    out
}

/// 金额文本：`2005.30` → `2,005.30`（负数保留符号）。
pub fn format_amount(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let plain = cents_to_yuan(cents.abs());
    let (int_part, frac) = plain.split_once('.').unwrap_or((plain.as_str(), "00"));
    let mut grouped = String::new();
    for (idx, ch) in int_part.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let grouped: String = grouped.chars().rev().collect();
    format!("{sign}{grouped}.{frac}")
}

fn line(from: (f32, f32), to: (f32, f32)) -> Op {
    Op::DrawLine {
        line: Line {
            points: vec![
                LinePoint {
                    p: Point::new(Mm(from.0), Mm(from.1)),
                    bezier: false,
                },
                LinePoint {
                    p: Point::new(Mm(to.0), Mm(to.1)),
                    bezier: false,
                },
            ],
            is_closed: false,
        },
    }
}

fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Op {
    Op::DrawRectangle {
        rectangle: Rect {
            x: Mm(x0).into(),
            y: Mm(y0).into(),
            width: Mm(x1 - x0).into(),
            height: Mm(y1 - y0).into(),
            mode: Some(PaintMode::Stroke),
            winding_order: None,
        },
    }
}

/// 写文本时用的字体：嵌入的中文字体 + 它的字形表（用来判断哪些字符它没有）。
struct PdfFont<'a> {
    parsed: &'a ParsedFont,
    id: &'a FontId,
}

/// 把文本切成「嵌入字体能画的」和「只能用内置字体画的」两种连续片段。
///
/// 中文字体未必带 ASCII 字形（`DroidSansFallback` 就没有），
/// 缺字形时回退到 PDF 内置 Helvetica，否则金额会印成一排方框。
fn split_runs(font: &ParsedFont, text: &str) -> Vec<(bool, String)> {
    let mut runs: Vec<(bool, String)> = Vec::new();
    for c in text.chars() {
        let embedded = font.lookup_glyph_index(c as u32).is_some();
        match runs.last_mut() {
            Some((flag, segment)) if *flag == embedded => segment.push(c),
            _ => runs.push((embedded, c.to_string())),
        }
    }
    runs
}

/// 在 `y` 处写一段文本（必要时中英混排）。
fn text_at(ops: &mut Vec<Op>, font: &PdfFont<'_>, x: f32, y: f32, size: f32, content: &str) {
    let mut cursor = x;
    for (embedded, segment) in split_runs(font.parsed, content) {
        // 每段文本自成 BT/ET：绘图指令插在文本对象中间会让后面的文字整段丢失。
        ops.push(Op::StartTextSection);
        ops.push(Op::SetFont {
            font: if embedded {
                PdfFontHandle::External(font.id.clone())
            } else {
                PdfFontHandle::Builtin(BuiltinFont::Helvetica)
            },
            size: Pt(size),
        });
        ops.push(Op::SetTextCursor {
            pos: Point::new(Mm(cursor), Mm(y)),
        });
        ops.push(Op::ShowText {
            items: vec![TextItem::Text(segment.clone())],
        });
        ops.push(Op::EndTextSection);
        cursor += approx_width_mm(&segment, size);
    }
}

/// 校验一张凭证能不能上纸；返回要打印的 `(借方合计, 贷方合计)`。
fn check_voucher(voucher: &PrintVoucher) -> Result<(i64, i64), String> {
    if voucher.lines.is_empty() {
        return Err("凭证没有分录".to_string());
    }
    if voucher.lines.len() > MAX_LINES_PER_VOUCHER {
        return Err(format!(
            "分录 {} 行超过单页上限 {MAX_LINES_PER_VOUCHER} 行",
            voucher.lines.len()
        ));
    }
    let debit: i64 = voucher.lines.iter().map(|l| l.debit_cents).sum();
    let credit: i64 = voucher.lines.iter().map(|l| l.credit_cents).sum();
    if debit != credit {
        return Err(format!(
            "借贷不平衡：借方 {} 贷方 {}",
            format_amount(debit),
            format_amount(credit)
        ));
    }
    Ok((debit, credit))
}

/// 画一张凭证（`is_top` 决定它占哪半张纸）。
fn voucher_ops(
    voucher: &PrintVoucher,
    is_top: bool,
    settings: &PrintSettings,
    font: &PdfFont<'_>,
) -> Vec<Op> {
    let mut ops = Vec::new();
    let (y0, y1) = if is_top {
        (HALF_H + 8.0, BOX_TOP)
    } else {
        (BOX_BOTTOM, HALF_H - 8.0)
    };
    let box_top = y1 - 8.0;
    let box_bottom = y0 + 8.0;

    ops.push(Op::SetOutlineColor { col: black() });
    ops.push(Op::SetOutlineThickness { pt: Pt(0.4) });
    ops.push(rect(BOX_X0, box_bottom, BOX_X1, box_top));

    // 标题与凭证号
    let title = "记账凭证";
    let title_size = 14.0;
    let title_x = BOX_X0 + (BOX_X1 - BOX_X0 - approx_width_mm(title, title_size)) / 2.0;
    text_at(&mut ops, font, title_x, box_top - 9.0, title_size, title);
    let no_size = 8.0;
    text_at(
        &mut ops,
        font,
        right_aligned_x(&voucher.voucher_no, no_size, BOX_X1 - 2.0),
        box_top - 9.0,
        no_size,
        &voucher.voucher_no,
    );

    // 日期 / 附单据张数 / 上半·下半标记
    let small = 7.5;
    text_at(
        &mut ops,
        font,
        BOX_X0 + 2.0,
        box_top - 16.0,
        small,
        &voucher.date,
    );
    text_at(
        &mut ops,
        font,
        BOX_X0 + 55.0,
        box_top - 16.0,
        small,
        "附单据        张",
    );
    let marker = if is_top { "上半" } else { "下半" };
    text_at(
        &mut ops,
        font,
        right_aligned_x(marker, small, BOX_X1 - 2.0),
        box_top - 16.0,
        small,
        marker,
    );

    // 表头与表格
    let table_top = box_top - 20.0;
    let header_y = table_top - 5.0;
    let head_size = 8.0;
    let headers = [
        (COL_X[0] + 2.0, "摘要"),
        (COL_X[1] + 2.0, "科目编码"),
        (COL_X[2] + 2.0, "科目名称"),
        (COL_X[3] + 2.0, "借方"),
        (COL_X[4] + 2.0, "贷方"),
    ];
    for (x, label) in headers {
        text_at(&mut ops, font, x, header_y, head_size, label);
    }
    let header_line_y = table_top - ROW_H;
    ops.push(line((COL_X[0], header_line_y), (COL_X[5], header_line_y)));

    // 分录行
    let body_size = 7.5;
    let mut y = header_line_y;
    for l in &voucher.lines {
        let base = y - ROW_H + 2.2;
        text_at(
            &mut ops,
            font,
            COL_X[0] + 1.5,
            base,
            body_size,
            &truncate_to_mm(&l.summary, COL_X[1] - COL_X[0] - 3.0, body_size),
        );
        text_at(
            &mut ops,
            font,
            COL_X[1] + 1.5,
            base,
            body_size,
            &l.account_code,
        );
        text_at(
            &mut ops,
            font,
            COL_X[2] + 1.5,
            base,
            body_size,
            &truncate_to_mm(&l.account_name, COL_X[3] - COL_X[2] - 3.0, body_size),
        );
        if l.debit_cents != 0 {
            text_at(
                &mut ops,
                font,
                right_aligned_x(&format_amount(l.debit_cents), body_size, COL_X[4] - 1.5),
                base,
                body_size,
                &format_amount(l.debit_cents),
            );
        }
        if l.credit_cents != 0 {
            text_at(
                &mut ops,
                font,
                right_aligned_x(&format_amount(l.credit_cents), body_size, COL_X[5] - 1.5),
                base,
                body_size,
                &format_amount(l.credit_cents),
            );
        }
        y -= ROW_H;
        ops.push(line((COL_X[0], y), (COL_X[5], y)));
    }

    // 合计行
    let (total_debit, total_credit) = voucher
        .lines
        .iter()
        .fold((0, 0), |(d, c), l| (d + l.debit_cents, c + l.credit_cents));
    let total_base = y - ROW_H + 2.2;
    let total_size = 8.0;
    text_at(
        &mut ops,
        font,
        COL_X[0] + 1.5,
        total_base,
        total_size,
        "合计",
    );
    text_at(
        &mut ops,
        font,
        right_aligned_x(&format_amount(total_debit), total_size, COL_X[4] - 1.5),
        total_base,
        total_size,
        &format_amount(total_debit),
    );
    text_at(
        &mut ops,
        font,
        right_aligned_x(&format_amount(total_credit), total_size, COL_X[5] - 1.5),
        total_base,
        total_size,
        &format_amount(total_credit),
    );
    let table_bottom = y - ROW_H;
    ops.push(line((COL_X[0], table_bottom), (COL_X[5], table_bottom)));

    // 列竖线（只在表格区）
    ops.push(Op::SetOutlineThickness { pt: Pt(0.3) });
    for x in COL_X.iter().take(5).skip(1) {
        ops.push(line((*x, table_top), (*x, table_bottom)));
    }

    // 金额区
    let amount_size = 8.0;
    let mut amount_y = table_bottom - 6.0;
    if settings.prints_plain_amount() {
        text_at(
            &mut ops,
            font,
            COL_X[0] + 1.5,
            amount_y,
            amount_size,
            "金额（小写）",
        );
        text_at(
            &mut ops,
            font,
            COL_X[1] + 1.5,
            amount_y,
            amount_size,
            &format_amount(total_debit),
        );
        amount_y -= 6.0;
    }
    if settings.prints_uppercase_amount() {
        text_at(
            &mut ops,
            font,
            COL_X[0] + 1.5,
            amount_y,
            amount_size,
            "金额（大写）",
        );
        text_at(
            &mut ops,
            font,
            COL_X[1] + 1.5,
            amount_y,
            amount_size,
            &yuan_to_uppercase(total_debit),
        );
    }

    // 签名位（顺序固定：制单 / 审核 / 记账 / 出纳 / 主管）
    let slots = settings.signature_slots();
    if !slots.is_empty() {
        let sig_size = 7.5;
        let span = (BOX_X1 - BOX_X0) / slots.len() as f32;
        let sig_y = box_bottom + 4.0;
        for (idx, label) in slots.iter().enumerate() {
            text_at(
                &mut ops,
                font,
                BOX_X0 + idx as f32 * span + 2.0,
                sig_y,
                sig_size,
                &format!("{label}：＿＿＿＿"),
            );
        }
    }

    ops
}

/// 把凭证渲染成 A4 PDF（两张一页 + 中线裁切标记）。
///
/// 不合格的凭证（分录过多 / 借贷不平 / 没有分录）不进 PDF，进 `errors`；
/// 其余凭证照常打印，顺序以「合格凭证」的相对顺序按半区分叠排布。
pub fn render(
    vouchers: &[PrintVoucher],
    settings: &PrintSettings,
    font_bytes: &[u8],
) -> Result<RenderedPdf, String> {
    let (doc, sheets, printed, errors) = build_document(vouchers, settings, font_bytes)?;
    let mut warnings = Vec::new();
    let bytes = doc.save(&PdfSaveOptions::default(), &mut warnings);
    if !bytes.starts_with(b"%PDF") {
        return Err("PDF 生成失败：输出不是合法 PDF".to_string());
    }
    Ok(RenderedPdf {
        bytes,
        sheet_count: sheets,
        printed,
        errors,
    })
}

/// 生成文档对象（不落盘）。测试用它读回每页文本，验证「上半是谁、下半是谁」。
pub fn build_document(
    vouchers: &[PrintVoucher],
    settings: &PrintSettings,
    font_bytes: &[u8],
) -> Result<(PdfDocument, usize, Vec<usize>, Vec<(usize, String)>), String> {
    settings.validate()?;

    let mut errors = Vec::new();
    let mut accepted: Vec<(usize, &PrintVoucher)> = Vec::new();
    for (idx, voucher) in vouchers.iter().enumerate() {
        match check_voucher(voucher) {
            Ok(_) => accepted.push((idx, voucher)),
            Err(message) => errors.push((idx, message)),
        }
    }

    let mut font_warnings = Vec::new();
    let font = ParsedFont::from_bytes(font_bytes, 0, &mut font_warnings).ok_or_else(|| {
        "字体解析失败：需要一个可嵌入的中文字体（.ttf / .otf / .ttc）".to_string()
    })?;
    let mut doc = PdfDocument::new("ForgeFin 记账凭证");
    let font_id = doc.add_font(&font);
    let pdf_font = PdfFont {
        parsed: &font,
        id: &font_id,
    };

    let sheets = imposition(accepted.len());
    let mut pages = Vec::with_capacity(sheets.len());
    for sheet in &sheets {
        let mut ops = vec![Op::SetFillColor { col: black() }];

        // 中线裁切虚线 + 两端刻度（裁刀对位用）
        ops.push(Op::SetOutlineColor { col: black() });
        ops.push(Op::SetOutlineThickness { pt: Pt(0.3) });
        ops.push(Op::SetLineDashPattern {
            dash: LineDashPattern::new(0.0, &[4.0, 3.0]),
        });
        ops.push(line((5.0, HALF_H), (PAGE_W - 5.0, HALF_H)));
        ops.push(Op::SetLineDashPattern {
            dash: LineDashPattern::solid(),
        });
        ops.push(line((5.0, HALF_H - 2.0), (5.0, HALF_H + 2.0)));
        ops.push(line(
            (PAGE_W - 5.0, HALF_H - 2.0),
            (PAGE_W - 5.0, HALF_H + 2.0),
        ));

        for (is_top, position) in [(true, sheet.top), (false, sheet.bottom)] {
            let Some(pos) = position else { continue };
            let (_, voucher) = accepted[pos];
            ops.push(Op::SaveGraphicsState);
            ops.extend(voucher_ops(voucher, is_top, settings, &pdf_font));
            ops.push(Op::RestoreGraphicsState);
        }

        pages.push(PdfPage::new(Mm(PAGE_W), Mm(PAGE_H), ops));
    }

    let sheet_count = sheets.len();
    doc.with_pages(pages);
    let printed = accepted.iter().map(|(idx, _)| *idx).collect();
    Ok((doc, sheet_count, printed, errors))
}

// =====================================================================
// 字体解析：找不到中文字体就报错，绝不生成乱码 PDF
// =====================================================================

/// 从候选路径里挑第一个存在且扩展名像字体的文件。
pub fn select_font_path(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates
        .iter()
        .find(|p| {
            p.is_file()
                && matches!(
                    p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()),
                    Some(e) if e == "ttf" || e == "otf" || e == "ttc"
                )
        })
        .cloned()
}

/// 平台常见的可嵌入中文字体（顺序即优先级）。
pub fn default_font_candidates() -> Vec<PathBuf> {
    let mut list = Vec::new();
    if cfg!(target_os = "windows") {
        list.extend(
            [
                r"C:\Windows\Fonts\simfang.ttf",
                r"C:\Windows\Fonts\simhei.ttf",
                r"C:\Windows\Fonts\simkai.ttf",
                r"C:\Windows\Fonts\msyh.ttc",
            ]
            .iter()
            .map(PathBuf::from),
        );
    }
    if cfg!(target_os = "macos") {
        list.extend(
            [
                "/System/Library/Fonts/Supplemental/Songti.ttc",
                "/System/Library/Fonts/PingFang.ttc",
                "/Library/Fonts/Arial Unicode.ttf",
            ]
            .iter()
            .map(PathBuf::from),
        );
    }
    if cfg!(target_os = "linux") {
        list.extend(
            [
                "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
                "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
            ]
            .iter()
            .map(PathBuf::from),
        );
    }
    list
}

pub const FONT_ENV: &str = "FORGEFIN_PDF_FONT";

pub fn font_error_message() -> String {
    format!(
        "未找到可嵌入的中文字体：请设置环境变量 {FONT_ENV} 指向 .ttf / .otf / .ttc 文件，\
         或把系统中文字体放到默认路径"
    )
}

/// 环境变量优先，其次平台默认路径。
pub fn resolve_font_path() -> Result<PathBuf, String> {
    let mut candidates = Vec::new();
    if let Some(from_env) = std::env::var_os(FONT_ENV) {
        let path = PathBuf::from(from_env);
        if path.is_file() {
            return Ok(path);
        }
        return Err(format!("{FONT_ENV} 指向的文件不存在: {}", path.display()));
    }
    candidates.extend(default_font_candidates());
    select_font_path(&candidates).ok_or_else(font_error_message)
}

pub fn load_font_bytes(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("读取字体文件失败 {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(summary: &str, code: &str, name: &str, debit: i64, credit: i64) -> PrintLine {
        PrintLine {
            summary: summary.to_string(),
            account_code: code.to_string(),
            account_name: name.to_string(),
            debit_cents: debit,
            credit_cents: credit,
        }
    }

    fn voucher(no: &str, lines: Vec<PrintLine>) -> PrintVoucher {
        PrintVoucher {
            voucher_no: no.to_string(),
            date: "2026-12-01".to_string(),
            lines,
        }
    }

    fn simple_voucher(no: &str) -> PrintVoucher {
        voucher(
            no,
            vec![
                line("办公费", "560201", "管理费用-办公费", 38050, 0),
                line("办公费", "1002", "银行存款", 0, 38050),
            ],
        )
    }

    /// 测试环境可能没有中文字体：有就出 PDF，没有就断言错误文案可操作（两条分支都覆盖）。
    fn font_bytes_for_pdf_test() -> Option<Vec<u8>> {
        match resolve_font_path().and_then(|p| load_font_bytes(&p)) {
            Ok(bytes) => Some(bytes),
            Err(message) => {
                assert!(
                    message.contains(FONT_ENV),
                    "缺字体时必须提示 {FONT_ENV}: {message}"
                );
                None
            }
        }
    }

    /// 直接从文档对象读每页文本（不经过保存/解析往返）。
    ///
    /// 走 `/ToUnicode` 的往返读回需要 `text_layout` 特性做字体子集化，
    /// 当前 printpdf 版本该特性依赖不可用（azul-layout 要求未发布的 lru），
    /// 所以版面断言在文档对象上做：它验证的正是我们真正排进去的内容。
    fn page_texts(vouchers: &[PrintVoucher], settings: &PrintSettings, font: &[u8]) -> Vec<String> {
        let (doc, ..) = build_document(vouchers, settings, font).expect("生成文档失败");
        doc.extract_text()
            .into_iter()
            .map(|page| page.join(" "))
            .collect()
    }

    #[test]
    fn amount_formatting_adds_thousands_separators() {
        assert_eq!(format_amount(0), "0.00");
        assert_eq!(format_amount(38050), "380.50");
        assert_eq!(format_amount(200530), "2,005.30");
        assert_eq!(format_amount(123456789), "1,234,567.89");
        assert_eq!(format_amount(-123456), "-1,234.56");
    }

    #[test]
    fn three_vouchers_render_two_pages_with_half_split_order() {
        let Some(font) = font_bytes_for_pdf_test() else {
            return;
        };
        let vouchers = vec![
            simple_voucher("记-2026-12-0001"),
            simple_voucher("记-2026-12-0002"),
            simple_voucher("记-2026-12-0003"),
        ];
        let rendered = render(&vouchers, &PrintSettings::default(), &font).expect("渲染失败");
        assert!(rendered.errors.is_empty(), "{:?}", rendered.errors);
        assert_eq!(rendered.sheet_count, 2);
        assert_eq!(rendered.printed, vec![0, 1, 2]);

        // 落盘的字节本身也要是合法 PDF，且页数与排版一致
        let mut warnings = Vec::new();
        let reparsed = PdfDocument::parse(
            &rendered.bytes,
            &printpdf::PdfParseOptions::default(),
            &mut warnings,
        )
        .expect("生成的 PDF 必须能被解析回来");
        assert_eq!(reparsed.pages.len(), 2, "PDF 里应有 2 页");

        let pages = page_texts(&vouchers, &PrintSettings::default(), &font);
        assert_eq!(pages.len(), 2, "3 张凭证应排成 2 张 A4");
        // 半区分叠：第 1 页 = 0001（上）+ 0003（下）；第 2 页 = 0002（上）
        assert!(
            pages[0].contains("0001"),
            "第 1 页上半应是 0001: {}",
            pages[0]
        );
        assert!(
            pages[0].contains("0003"),
            "第 1 页下半应是 0003: {}",
            pages[0]
        );
        assert!(
            pages[1].contains("0002"),
            "第 2 页上半应是 0002: {}",
            pages[1]
        );
    }

    #[test]
    fn uppercase_amount_appears_only_when_configured() {
        let Some(font) = font_bytes_for_pdf_test() else {
            return;
        };
        let vouchers = vec![voucher(
            "记-2026-12-0009",
            vec![
                line("收款", "1002", "银行存款", 200530, 0),
                line("收款", "6001", "主营业务收入", 0, 200530),
            ],
        )];

        let plain = render(&vouchers, &PrintSettings::default(), &font).expect("渲染失败");
        let plain_pages = page_texts(&vouchers, &PrintSettings::default(), &font);
        assert!(!plain_pages[0].contains("贰仟零伍元叁角整"), "默认不印大写");

        let both = PrintSettings {
            amount_mode: "both".to_string(),
            ..PrintSettings::default()
        };
        render(&vouchers, &both, &font).expect("渲染失败");
        let pages = page_texts(&vouchers, &both, &font);
        assert!(
            pages[0].contains("贰仟零伍元叁角整"),
            "配置 both 时应印大写: {}",
            pages[0]
        );
    }

    #[test]
    fn signature_slots_follow_settings() {
        let Some(font) = font_bytes_for_pdf_test() else {
            return;
        };
        let vouchers = vec![simple_voucher("记-2026-12-0010")];
        render(&vouchers, &PrintSettings::default(), &font).expect("渲染失败");
        let page = page_texts(&vouchers, &PrintSettings::default(), &font).remove(0);
        assert!(page.contains("制单"), "{page}");
        assert!(page.contains("审核"), "{page}");
        assert!(page.contains("记账"), "{page}");
        assert!(!page.contains("出纳"), "默认不印出纳: {page}");
    }

    #[test]
    fn voucher_with_too_many_lines_is_rejected_but_others_print() {
        let Some(font) = font_bytes_for_pdf_test() else {
            return;
        };
        let mut nine = Vec::new();
        for i in 0..9 {
            nine.push(line("分摊", "560201", "管理费用", 100, 0));
            let _ = i;
        }
        nine.push(line("分摊", "1002", "银行存款", 0, 900));
        let vouchers = vec![
            voucher("记-2026-12-0011", nine),
            simple_voucher("记-2026-12-0012"),
        ];

        let rendered = render(&vouchers, &PrintSettings::default(), &font).expect("渲染失败");
        assert_eq!(rendered.printed, vec![1], "只有第二张能打");
        assert_eq!(rendered.errors.len(), 1);
        assert_eq!(rendered.errors[0].0, 0);
        assert!(rendered.errors[0].1.contains("8 行"));
        assert_eq!(rendered.sheet_count, 1);
    }

    #[test]
    fn unbalanced_voucher_is_rejected_with_amounts_in_message() {
        let Some(font) = font_bytes_for_pdf_test() else {
            return;
        };
        let vouchers = vec![voucher(
            "记-2026-12-0013",
            vec![
                line("不平衡", "560201", "管理费用", 100000, 0),
                line("不平衡", "1002", "银行存款", 0, 90000),
            ],
        )];
        let rendered = render(&vouchers, &PrintSettings::default(), &font).expect("渲染失败");
        assert!(rendered.printed.is_empty());
        assert_eq!(rendered.sheet_count, 0);
        assert_eq!(rendered.errors.len(), 1);
        let message = &rendered.errors[0].1;
        assert!(message.contains("不平衡"), "{message}");
        assert!(message.contains("1,000.00"), "{message}");
    }

    #[test]
    fn empty_batch_produces_a_valid_but_empty_pdf() {
        let Some(font) = font_bytes_for_pdf_test() else {
            return;
        };
        let rendered = render(&[], &PrintSettings::default(), &font).expect("渲染失败");
        assert_eq!(rendered.sheet_count, 0);
        assert!(rendered.printed.is_empty());
        assert!(rendered.bytes.starts_with(b"%PDF"));
    }

    #[test]
    fn select_font_path_skips_missing_and_non_font_files() {
        let dir = tempfile::tempdir().expect("临时目录");
        let txt = dir.path().join("readme.txt");
        std::fs::write(&txt, b"x").expect("写文件失败");
        let missing = dir.path().join("missing.ttf");
        assert_eq!(select_font_path(&[missing]), None, "不存在的文件要跳过");
        assert_eq!(select_font_path(&[txt.clone()]), None, "非字体扩展名要跳过");

        let ttf = dir.path().join("font.TTF");
        std::fs::write(&ttf, b"x").expect("写文件失败");
        assert_eq!(select_font_path(&[txt, ttf.clone()]), Some(ttf));
    }

    #[test]
    fn missing_font_gives_actionable_error() {
        let message = font_error_message();
        assert!(message.contains(FONT_ENV), "{message}");
        assert!(message.contains("中文字体"), "{message}");
    }

    /// 手动目检用：`cargo test -p forgefin --lib sample_pdf -- --ignored --nocapture`
    /// 生成 /tmp/forgefin_vouchers_sample.pdf，可直接打印看版式。
    #[test]
    #[ignore = "手动目检：生成样例 PDF 到 /tmp"]
    fn sample_pdf_for_manual_inspection() {
        let font = resolve_font_path()
            .and_then(|p| load_font_bytes(&p))
            .expect("需要中文字体");
        let mut eight = Vec::new();
        for i in 0..7 {
            eight.push(line(
                &format!("分摊费用{i}"),
                "560201",
                "管理费用-办公费",
                1000,
                0,
            ));
        }
        eight.push(line("分摊费用", "1002", "银行存款", 0, 7000));
        let vouchers = vec![
            voucher(
                "记-2026-12-0001",
                vec![
                    line("李娜娜身体SPA", "1002", "银行存款", 200029, 0),
                    line("李娜娜身体SPA", "6602.03", "财务费用-手续费", 501, 0),
                    line("李娜娜身体SPA", "6001", "主营业务收入", 0, 200530),
                ],
            ),
            voucher(
                "记-2026-12-0002",
                vec![
                    line(
                        "办公室水电费（九月份物业代收，含公摊部分）",
                        "560203",
                        "管理费用-水电费",
                        38050,
                        0,
                    ),
                    line("办公室水电费", "1002", "银行存款", 0, 38050),
                ],
            ),
            voucher("记-2026-12-0003", eight),
        ];
        let settings = PrintSettings {
            amount_mode: "both".to_string(),
            ..PrintSettings::default()
        };
        let rendered = render(&vouchers, &settings, &font).expect("渲染失败");
        let path = std::path::PathBuf::from("/tmp/forgefin_vouchers_sample.pdf");
        std::fs::write(&path, &rendered.bytes).expect("写 PDF 失败");
        println!(
            "样例 PDF: {} ({} 字节, {} 张 A4)",
            path.display(),
            rendered.bytes.len(),
            rendered.sheet_count
        );
    }

    /// 中文字体可能没有 ASCII 字形（Linux 的 DroidSansFallback 就没有）：
    /// 这时金额与日期必须回退到内置字体，不能印成方框。
    #[test]
    fn ascii_amounts_and_dates_survive_without_latin_glyphs() {
        let Some(font) = font_bytes_for_pdf_test() else {
            return;
        };
        let vouchers = vec![simple_voucher("记-2026-12-0004")];
        let page = page_texts(&vouchers, &PrintSettings::default(), &font).remove(0);
        assert!(page.contains("380.50"), "金额必须可读出: {page}");
        assert!(page.contains("2026-12-01"), "日期必须可读出: {page}");
        // 中英混排会拆成多段文本，读回时中间可能多出空格：只断言数字部分完整。
        assert!(page.contains("2026-12-0004"), "凭证号必须可读出: {page}");
    }
}
