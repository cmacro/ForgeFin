//! 金额换算：数据库一律以「分」为单位的整数存储，展示与聚合需要 2 位小数。
//!
//! 全流程禁止浮点：`f64` 会引入 `0.30000000000000004` 这类尾差，
//! 金额一律经 `rust_decimal` 走精确十进制。

use std::str::FromStr;

use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;

/// 分 → `Decimal`（保留 2 位小数刻度）。
///
/// 供报表/账务聚合使用：聚合运算在 `Decimal` 上做，输出前不再二次换算。
pub fn cents_to_decimal(cents: i64) -> Decimal {
    Decimal::new(cents, 2)
}

/// 分 → 固定 2 位小数的文本（如 `1234.56`）。
///
/// 前端负责右对齐与千分位，数据层只保证「精度 2 位、无浮点尾差」。
pub fn cents_to_yuan(cents: i64) -> String {
    format!("{:.2}", cents_to_decimal(cents))
}

/// 元文本 → 分（整数）。
///
/// - 空串按 0 处理（数据汇总里的金额列缺省就是空/`0`）；
/// - 容忍千分位逗号；
/// - **超过 2 位小数直接报错，不四舍五入**——静默改金额比报错危险得多。
pub fn yuan_text_to_cents(yuan: &str) -> Result<i64, String> {
    let cleaned: String = yuan.chars().filter(|c| *c != ',' && *c != '，').collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return Ok(0);
    }
    let value = Decimal::from_str(trimmed).map_err(|_| format!("金额格式非法: {yuan}"))?;
    if value.scale() > 2 {
        return Err(format!("金额超过 2 位小数: {yuan}"));
    }
    let cents = value * Decimal::from(100);
    cents
        .to_i64()
        .ok_or_else(|| format!("金额超出可表示范围: {yuan}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case(0, "0.00")]
    #[case(1, "0.01")]
    #[case(-5, "-0.05")]
    #[case(123456, "1234.56")]
    #[case(100_000_000, "1000000.00")]
    fn cents_to_yuan_formats_to_two_decimals(#[case] cents: i64, #[case] expected: &str) {
        assert_eq!(cents_to_yuan(cents), expected);
    }

    #[rstest]
    #[case(0, "0.00")]
    #[case(123456, "1234.56")]
    fn cents_to_decimal_has_no_float_drift(#[case] cents: i64, #[case] expected: &str) {
        assert_eq!(cents_to_decimal(cents).to_string(), expected);
    }

    #[rstest]
    #[case("0", 0)]
    #[case("", 0)]
    #[case("2000.29", 200029)]
    #[case("2,005.30", 200530)]
    #[case("2432.51", 243251)]
    #[case("0.01", 1)]
    fn yuan_text_converts_to_exact_cents(#[case] yuan: &str, #[case] expected: i64) {
        assert_eq!(
            yuan_text_to_cents(yuan).unwrap_or_else(|e| panic!("{yuan}: {e}")),
            expected
        );
    }

    #[rstest]
    #[case("0.005")]
    #[case("1.234")]
    #[case("abc")]
    fn yuan_text_rejects_more_than_two_decimals(#[case] yuan: &str) {
        let err = yuan_text_to_cents(yuan).expect_err("应拒绝");
        assert!(!err.is_empty(), "错误信息不能为空: {yuan}");
    }
}
