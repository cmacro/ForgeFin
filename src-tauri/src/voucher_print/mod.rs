//! 凭证打印的纯逻辑：分叠顺序、打印批切分、打印设置模型。
//! 规格：`docs/spec/voucher/voucher_printing.md`。
//!
//! 这里不碰数据库、不碰字体，只做能在内存里断言完的排布数学，
//! 因为「第 k 张纸的上半印哪一张凭证」一旦算错，裁开装订就是错账。

use serde::{Deserialize, Serialize};

pub mod pdf;
pub mod store;

/// 签名位的固定顺序（凭证底栏从左到右，不能随配置顺序变化）。
const SIGNATURE_SLOTS: [&str; 5] = ["制单", "审核", "记账", "出纳", "主管"];

/// 凭据打印设置（公司级单行）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrintSettings {
    /// plain | uppercase | both
    pub amount_mode: String,
    pub show_creator: bool,
    pub show_auditor: bool,
    pub show_bookkeeper: bool,
    pub show_cashier: bool,
    pub show_manager: bool,
    /// 一个打印批的凭证上限（= ceil(batch_size/2) 张 A4）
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

impl PrintSettings {
    pub fn validate(&self) -> Result<(), String> {
        if !matches!(self.amount_mode.as_str(), "plain" | "uppercase" | "both") {
            return Err(format!(
                "金额输出方式只能是 plain / uppercase / both: {}",
                self.amount_mode
            ));
        }
        if self.batch_size == 0 || self.batch_size > 200 {
            return Err(format!(
                "一批凭证张数应在 1..=200 之间（80g 纸手工裁切量），当前 {}",
                self.batch_size
            ));
        }
        Ok(())
    }

    /// 要印的签名位，按固定顺序输出（制单 / 审核 / 记账 / 出纳 / 主管）。
    pub fn signature_slots(&self) -> Vec<&'static str> {
        let enabled = [
            self.show_creator,
            self.show_auditor,
            self.show_bookkeeper,
            self.show_cashier,
            self.show_manager,
        ];
        SIGNATURE_SLOTS
            .iter()
            .zip(enabled)
            .filter_map(|(label, on)| on.then_some(*label))
            .collect()
    }

    pub fn prints_plain_amount(&self) -> bool {
        matches!(self.amount_mode.as_str(), "plain" | "both")
    }

    pub fn prints_uppercase_amount(&self) -> bool {
        matches!(self.amount_mode.as_str(), "uppercase" | "both")
    }
}

/// 一张 A4 上要印的两张凭证（下标对应本批的凭证顺序，`None` = 该半张留空）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrintSheet {
    /// 上半张（`y ∈ [148.5, 297]`）
    pub top: Option<usize>,
    /// 下半张（`y ∈ [0, 148.5]`）
    pub bottom: Option<usize>,
}

/// 半区分叠：第 k 张纸上半 = 第 k 张凭证，下半 = 第 k + ceil(N/2) 张。
///
/// 裁开后上叠为 `0..half`、下叠为 `half..N`，各自连续；
/// 下叠整叠垫到上叠下面即得原始顺序，不需要人工洗牌。
pub fn imposition(total: usize) -> Vec<PrintSheet> {
    if total == 0 {
        return Vec::new();
    }
    let half = total.div_ceil(2);
    (0..half)
        .map(|k| {
            let bottom = k + half;
            PrintSheet {
                top: Some(k),
                bottom: if bottom < total { Some(bottom) } else { None },
            }
        })
        .collect()
}

/// 把 N 张凭证切成一叠打印批，返回每批的 `[start, end)` 区间。
///
/// 上限存在的唯一理由是 80g 纸手工裁切量；分叠在批内重新计算。
pub fn batch_ranges(total: usize, batch_size: usize) -> Vec<(usize, usize)> {
    let size = batch_size.max(1);
    (0..total)
        .step_by(size)
        .map(|start| (start, (start + size).min(total)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet(top: Option<usize>, bottom: Option<usize>) -> PrintSheet {
        PrintSheet { top, bottom }
    }

    #[test]
    fn empty_batch_has_no_sheets() {
        assert!(imposition(0).is_empty());
    }

    #[test]
    fn single_voucher_leaves_bottom_half_empty() {
        assert_eq!(imposition(1), vec![sheet(Some(0), None)]);
    }

    #[test]
    fn two_vouchers_fill_both_halves() {
        assert_eq!(imposition(2), vec![sheet(Some(0), Some(1))]);
    }

    #[test]
    fn three_vouchers_start_a_second_sheet() {
        // half = 2 → A4#1: 上半=1 下半=3 ；A4#2: 上半=2 下半=空
        assert_eq!(
            imposition(3),
            vec![sheet(Some(0), Some(2)), sheet(Some(1), None)]
        );
    }

    #[test]
    fn four_vouchers_fill_two_sheets() {
        // half = 2 → A4#1: 1/3 ；A4#2: 2/4
        assert_eq!(
            imposition(4),
            vec![sheet(Some(0), Some(2)), sheet(Some(1), Some(3))]
        );
    }

    #[test]
    fn five_vouchers_match_the_spec_example() {
        // spec 的例子：A4#1: 1/4，A4#2: 2/5，A4#3: 3/空
        assert_eq!(
            imposition(5),
            vec![
                sheet(Some(0), Some(3)),
                sheet(Some(1), Some(4)),
                sheet(Some(2), None),
            ]
        );
    }

    #[test]
    fn forty_vouchers_make_twenty_sheets() {
        let sheets = imposition(40);
        assert_eq!(sheets.len(), 20);
        assert_eq!(sheets[0], sheet(Some(0), Some(20)));
        assert_eq!(sheets[19], sheet(Some(19), Some(39)));
        assert!(sheets.iter().all(|s| s.bottom.is_some()));
    }

    #[test]
    fn forty_one_vouchers_make_twenty_one_sheets_with_last_half_empty() {
        let sheets = imposition(41);
        assert_eq!(sheets.len(), 21);
        assert_eq!(sheets[19], sheet(Some(19), Some(40)));
        assert_eq!(sheets[20], sheet(Some(20), None));
    }

    /// 不变量：两叠各自连续、合起来恰好是 0..N 的一次排列（不重不漏）。
    #[test]
    fn both_stacks_are_contiguous_and_cover_every_voucher_once() {
        for total in 1..=60 {
            let sheets = imposition(total);
            let half = total.div_ceil(2);
            assert_eq!(sheets.len(), half, "N={total} 应有 ceil(N/2) 张纸");

            let tops: Vec<usize> = sheets.iter().filter_map(|s| s.top).collect();
            let bottoms: Vec<usize> = sheets.iter().filter_map(|s| s.bottom).collect();

            assert_eq!(
                tops,
                (0..half).collect::<Vec<_>>(),
                "N={total} 上叠必须是 0..half 连续"
            );
            assert_eq!(
                bottoms,
                (half..total).collect::<Vec<_>>(),
                "N={total} 下叠必须是 half..N 连续"
            );

            let mut all: Vec<usize> = tops.into_iter().chain(bottoms).collect();
            all.sort_unstable();
            assert_eq!(all, (0..total).collect::<Vec<_>>(), "N={total} 不重不漏");
        }
    }

    #[test]
    fn batch_ranges_split_by_size() {
        assert_eq!(batch_ranges(0, 40), vec![]);
        assert_eq!(batch_ranges(1, 40), vec![(0, 1)]);
        assert_eq!(batch_ranges(40, 40), vec![(0, 40)]);
        assert_eq!(batch_ranges(41, 40), vec![(0, 40), (40, 41)]);
        assert_eq!(batch_ranges(95, 40), vec![(0, 40), (40, 80), (80, 95)]);
    }

    #[test]
    fn batch_size_zero_or_one_is_normalised() {
        // 0 会被当成 1，避免除零；1 表示一张一批（不推荐但合法）
        assert_eq!(batch_ranges(3, 0), vec![(0, 1), (1, 2), (2, 3)]);
        assert_eq!(batch_ranges(3, 1), vec![(0, 1), (1, 2), (2, 3)]);
    }

    #[test]
    fn default_settings_match_the_spec() {
        let s = PrintSettings::default();
        assert_eq!(s.amount_mode, "plain");
        assert!(s.show_creator && s.show_auditor && s.show_bookkeeper);
        assert!(!s.show_cashier && !s.show_manager);
        assert_eq!(s.batch_size, 40);
        assert_eq!(s.signature_slots(), vec!["制单", "审核", "记账"]);
        assert!(s.prints_plain_amount());
        assert!(!s.prints_uppercase_amount());
    }

    #[test]
    fn signature_slots_keep_fixed_order_regardless_of_flags() {
        let s = PrintSettings {
            show_manager: true,
            show_cashier: true,
            show_auditor: false,
            ..PrintSettings::default()
        };
        assert_eq!(s.signature_slots(), vec!["制单", "记账", "出纳", "主管"]);
    }

    #[test]
    fn validate_rejects_unknown_amount_mode_and_out_of_range_batch() {
        let bad_mode = PrintSettings {
            amount_mode: "big".to_string(),
            ..PrintSettings::default()
        };
        assert!(bad_mode.validate().unwrap_err().contains("plain"));

        let zero_batch = PrintSettings {
            batch_size: 0,
            ..PrintSettings::default()
        };
        assert!(zero_batch.validate().is_err());

        let big_batch = PrintSettings {
            batch_size: 201,
            ..PrintSettings::default()
        };
        assert!(big_batch.validate().unwrap_err().contains("200"));
    }

    #[test]
    fn amount_mode_decides_which_amounts_are_printed() {
        let both = PrintSettings {
            amount_mode: "both".to_string(),
            ..PrintSettings::default()
        };
        assert!(both.prints_plain_amount() && both.prints_uppercase_amount());

        let upper = PrintSettings {
            amount_mode: "uppercase".to_string(),
            ..PrintSettings::default()
        };
        assert!(!upper.prints_plain_amount() && upper.prints_uppercase_amount());
    }
}
