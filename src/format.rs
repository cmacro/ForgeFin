//! 展示层格式化：金额一律按「分 → 2 位小数 + 千分位」，不出现浮点尾差。

/// 分 → `1,234,567.89`（负数保留符号）。
pub fn format_cents(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let abs = cents.abs();
    let int_part = abs / 100;
    let frac = abs % 100;

    let mut grouped = String::new();
    for (idx, ch) in int_part.to_string().chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let grouped: String = grouped.chars().rev().collect();
    format!("{sign}{grouped}.{frac:02}")
}

/// 字符串金额 → 千分位 + 两位小数（用于后端已按元返回的字符串；非法文本原样返回）。
pub fn format_amount_str(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed == "—" {
        return trimmed.to_string();
    }
    let (sign, body) = match trimmed.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", trimmed.strip_prefix('+').unwrap_or(trimmed)),
    };
    let mut parts = body.split('.');
    let int_raw = parts.next().unwrap_or("");
    let frac_raw = parts.next().unwrap_or("");
    if int_raw.is_empty()
        || !int_raw.chars().all(|c| c.is_ascii_digit())
        || !frac_raw.chars().all(|c| c.is_ascii_digit())
        || parts.next().is_some()
    {
        return trimmed.to_string();
    }
    let mut grouped = String::new();
    for (idx, ch) in int_raw.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let grouped: String = grouped.chars().rev().collect();
    let frac: String = format!("{frac_raw:0<2}").chars().take(2).collect();
    format!("{sign}{grouped}.{frac}")
}

/// 方向标签：debit/credit → 借/贷。
pub fn side_label(side: &str) -> &'static str {
    match side {
        "debit" => "借",
        "credit" => "贷",
        _ => "—",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_two_decimals_with_thousand_separators() {
        assert_eq!(format_cents(0), "0.00");
        assert_eq!(format_cents(5), "0.05");
        assert_eq!(format_cents(123_456), "1,234.56");
        assert_eq!(format_cents(100_000_000), "1,000,000.00");
        assert_eq!(format_cents(-30_000), "-300.00");
    }

    #[test]
    fn maps_side_labels() {
        assert_eq!(side_label("debit"), "借");
        assert_eq!(side_label("credit"), "贷");
        assert_eq!(side_label(""), "—");
    }
}
