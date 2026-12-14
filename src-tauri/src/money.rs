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

/// 分 → 人民币大写（凭证打印用）。
///
/// 规则（与财务习惯一致）：
/// - `0` → 「零元整」；有角无分 → 「…角整」；有分 → 「…角…分」；
/// - 元位为 0 但有分 → 「零元零伍分」（不写成「伍分」）；
/// - 负数加前缀「负」；
/// - 全过程整数运算，不碰浮点。
pub fn yuan_to_uppercase(cents: i64) -> String {
    const DIGITS: [&str; 10] = ["零", "壹", "贰", "叁", "肆", "伍", "陆", "柒", "捌", "玖"];
    const SMALL: [&str; 4] = ["", "拾", "佰", "仟"];
    const BIG: [&str; 4] = ["", "万", "亿", "万亿"];

    let negative = cents < 0;
    let abs = cents.unsigned_abs();
    let yuan = abs / 100;
    let jiao = ((abs / 10) % 10) as usize;
    let fen = (abs % 10) as usize;

    // 先算金额本身，最后再补「负」，否则「负」会被当成已输出内容而多补一个零。
    let mut out = String::new();

    if yuan == 0 {
        out.push_str("零元");
    } else {
        // 按 4 位一组切开（个 / 万 / 亿）
        let mut groups: Vec<u64> = Vec::new();
        let mut rest = yuan;
        while rest > 0 {
            groups.push(rest % 10_000);
            rest /= 10_000;
        }

        let mut need_zero = false;
        for idx in (0..groups.len()).rev() {
            let group = groups[idx];
            if group == 0 {
                // 整组为零：不输出组单位，只在后面有非零组时补一个零
                need_zero = !out.is_empty();
                continue;
            }
            // 高位组之后、本组不足千位 → 补零（如 壹佰万零壹佰元）
            if !out.is_empty() && (need_zero || group < 1000) {
                out.push('零');
            }
            need_zero = false;

            let mut zero_pending = false;
            let mut started = false;
            for pos in (0..4).rev() {
                let d = ((group / 10u64.pow(pos)) % 10) as usize;
                if d == 0 {
                    if started {
                        zero_pending = true;
                    }
                } else {
                    if zero_pending {
                        out.push('零');
                        zero_pending = false;
                    }
                    out.push_str(DIGITS[d]);
                    out.push_str(SMALL[pos as usize]);
                    started = true;
                }
            }
            out.push_str(BIG[idx]);
        }
        out.push('元');
    }

    if negative {
        out.insert(0, '负');
    }

    match (jiao, fen) {
        (0, 0) => out.push('整'),
        (j, 0) => {
            out.push_str(DIGITS[j]);
            out.push_str("角整");
        }
        (0, f) => {
            out.push('零');
            out.push_str(DIGITS[f]);
            out.push('分');
        }
        (j, f) => {
            out.push_str(DIGITS[j]);
            out.push('角');
            out.push_str(DIGITS[f]);
            out.push('分');
        }
    }
    out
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

    #[rstest]
    #[case(0, "零元整")]
    #[case(100, "壹元整")]
    #[case(1000, "壹拾元整")]
    #[case(10000, "壹佰元整")]
    #[case(100500, "壹仟零伍元整")]
    #[case(200530, "贰仟零伍元叁角整")]
    #[case(5, "零元零伍分")]
    #[case(50, "零元伍角整")]
    #[case(123456789, "壹佰贰拾叁万肆仟伍佰陆拾柒元捌角玖分")]
    #[case(1_000_000, "壹万元整")]
    #[case(100_000_000, "壹佰万元整")]
    #[case(100_010_000, "壹佰万零壹佰元整")]
    #[case(10_000_000_000, "壹亿元整")]
    #[case(11_000_000_000, "壹亿壹仟万元整")]
    #[case(10_100_000_000, "壹亿零壹佰万元整")]
    #[case(100_000_001, "壹佰万元零壹分")]
    #[case(-100, "负壹元整")]
    fn yuan_to_uppercase_covers_zero_and_carry_cases(#[case] cents: i64, #[case] expected: &str) {
        assert_eq!(yuan_to_uppercase(cents), expected);
    }
}
