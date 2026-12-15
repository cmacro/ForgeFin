use leptos::prelude::*;
use lucide_leptos::RefreshCw;

use crate::components::charts::kpi_card::{KpiAccent, KpiCard};
use crate::format::{format_cents, side_label};
use crate::ipc::{self, LedgerQuery};

fn year_start() -> String {
    let now = js_sys::Date::new_0();
    format!("{}-01-01", now.get_full_year())
}

fn today() -> String {
    let now = js_sys::Date::new_0();
    format!(
        "{}-{:02}-{:02}",
        now.get_full_year(),
        now.get_month() + 1,
        now.get_date()
    )
}

/// 总账：科目维度的期初 / 本期借 / 本期贷 / 期末（只读）。
///
/// 规格：`docs/spec/reporting/general_ledger.md`。
/// 期初口径是「期间起始日之前的净发生」，不要求先做年度结转。
#[component]
pub fn GeneralLedger() -> impl IntoView {
    let (date_from, set_date_from) = signal(year_start());
    let (date_to, set_date_to) = signal(today());
    let (include_unaudited, set_include_unaudited) = signal(false);
    let (error, set_error) = signal(Option::<String>::None);
    let (query, set_query) = signal(LedgerQuery {
        date_from: year_start(),
        date_to: today(),
        include_unaudited: false,
    });

    let report = LocalResource::new(move || {
        let current = query.get();
        async move { ipc::general_ledger(&current).await }
    });

    let on_search = move |_| {
        let from = date_from.get();
        let to = date_to.get();
        if from.is_empty() || to.is_empty() {
            set_error.set(Some("请填写期间起止日".to_string()));
            return;
        }
        if from > to {
            set_error.set(Some(format!("期间起始日不能晚于结束日：{from} > {to}")));
            return;
        }
        set_error.set(None);
        set_query.set(LedgerQuery {
            date_from: from,
            date_to: to,
            include_unaudited: include_unaudited.get(),
        });
        report.refetch();
    };

    view! {
        <div class="page-content">
            <div class="flex items-center justify-between mb-4">
                <h1 class="text-lg font-semibold text-primary">"总账"</h1>
                <button class="btn btn-outline btn-sm" on:click=move |_| report.refetch()>
                    <RefreshCw size=14 />
                    "刷新"
                </button>
            </div>

            <div class="card p-3">
                <div class="modal-form-row">
                    <div class="form-field">
                        <label class="form-label">"期间起"</label>
                        <input
                            type="date"
                            class="form-input"
                            prop:value=date_from
                            on:input=move |ev| set_date_from.set(event_target_value(&ev))
                        />
                    </div>
                    <div class="form-field">
                        <label class="form-label">"期间止"</label>
                        <input
                            type="date"
                            class="form-input"
                            prop:value=date_to
                            on:input=move |ev| set_date_to.set(event_target_value(&ev))
                        />
                    </div>
                    <div class="form-field">
                        <label class="form-label">"口径"</label>
                        <label class="flex items-center gap-2 text-13" style="height:32px">
                            <input
                                type="checkbox"
                                style="width:16px;height:16px"
                                prop:checked=include_unaudited
                                on:change=move |ev| {
                                    set_include_unaudited.set(event_target_checked(&ev))
                                }
                            />
                            "包含未审核凭证"
                        </label>
                    </div>
                    <div class="form-field">
                        <label class="form-label">" "</label>
                        <button class="btn btn-primary" on:click=on_search>
                            "查询"
                        </button>
                    </div>
                </div>
                <div class="text-12 text-tertiary">
                    "默认只统计已审核/已记账凭证；期初余额 = 期间起始日之前的净发生（无需先结账）"
                </div>
            </div>

            <Show when=move || error.get().is_some()>
                <div class="login-error">{move || error.get().unwrap_or_default()}</div>
            </Show>

            <Suspense fallback=|| view! { <div class="text-tertiary p-4">"加载中…"</div> }>
                {move || Suspend::new(async move {
                    match report.await {
                        Ok(r) => {
                            let totals = r.totals.clone();
                            let period = if r.date_from.is_empty() {
                                "未查询".to_string()
                            } else {
                                format!("{} → {}", r.date_from, r.date_to)
                            };
                            let rows = r.rows.clone();
                            let movement = totals.accounts_with_movement;
                            let debit_total = totals.debit_cents;
                            let credit_total = totals.credit_cents;
                            let diff = debit_total - credit_total;
                            let balanced = totals.balanced;
                            view! {
                                <>
                                <div class="grid grid-cols-2 md:grid-cols-4 gap-3">
                                    <KpiCard
                                        label="借方合计"
                                        value=format_cents(debit_total)
                                        unit=Some("元")
                                        accent=KpiAccent::Primary
                                    />
                                    <KpiCard
                                        label="贷方合计"
                                        value=format_cents(credit_total)
                                        unit=Some("元")
                                        accent=KpiAccent::Info
                                    />
                                    <KpiCard
                                        label="有发生额科目"
                                        value=movement.to_string()
                                        unit=Some("个")
                                        accent=KpiAccent::Neutral
                                    />
                                    <KpiCard
                                        label="期间"
                                        value=period
                                        unit=None
                                        accent=KpiAccent::Brand
                                    />
                                </div>

                                <Show when=move || !balanced>
                                    <div class="login-error">
                                        {format!(
                                            "借贷不平衡：借方 {} − 贷方 {} = {} 元，请检查凭证",
                                            format_cents(debit_total),
                                            format_cents(credit_total),
                                            format_cents(diff),
                                        )}
                                    </div>
                                </Show>

                                <div class="card">
                                    <table class="data-table" style="border:none">
                                        <thead>
                                            <tr>
                                                <th>"科目编码"</th>
                                                <th>"科目名称"</th>
                                                <th class="data-table-num">"期初余额"</th>
                                                <th class="data-table-num">"本期借方"</th>
                                                <th class="data-table-num">"本期贷方"</th>
                                                <th class="data-table-num">"期末余额"</th>
                                                <th class="text-center">"方向"</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {rows
                                                .iter()
                                                .map(|row| {
                                                    let opening_label = if row.opening_net_cents == 0 {
                                                        String::new()
                                                    } else {
                                                        format!(
                                                            " {}",
                                                            side_label(if row.opening_net_cents > 0 {
                                                                "debit"
                                                            } else {
                                                                "credit"
                                                            })
                                                        )
                                                    };
                                                    let opening_amount = format_cents(row.opening_net_cents.abs());
                                                    let debit = format_cents(row.debit_cents);
                                                    let credit = format_cents(row.credit_cents);
                                                    let closing = format_cents(row.closing_amount_cents);
                                                    let side = side_label(&row.closing_side);
                                                    let code = row.account_code.clone();
                                                    let name = row.account_name.clone();
                                                    view! {
                                                        <tr>
                                                            <td class="data-table-num">{code}</td>
                                                            <td>{name}</td>
                                                            <td class="data-table-num">
                                                                {opening_amount}
                                                                <span class="text-tertiary text-12">
                                                                    {opening_label}
                                                                </span>
                                                            </td>
                                                            <td class="data-table-num">{debit}</td>
                                                            <td class="data-table-num">{credit}</td>
                                                            <td class="data-table-num">{closing}</td>
                                                            <td class="text-center">{side}</td>
                                                        </tr>
                                                    }
                                                })
                                                .collect_view()}
                                        </tbody>
                                        <tfoot>
                                            <tr>
                                                <td>"合计"</td>
                                                <td>{format!("{} 个科目", rows.len())}</td>
                                                <td class="data-table-num">"—"</td>
                                                <td class="data-table-num">
                                                    {format_cents(debit_total)}
                                                </td>
                                                <td class="data-table-num">
                                                    {format_cents(credit_total)}
                                                </td>
                                                <td class="data-table-num">"—"</td>
                                                <td class="text-center">
                                                    {if balanced { "平衡" } else { "不平衡" }}
                                                </td>
                                            </tr>
                                        </tfoot>
                                    </table>
                                </div>
                                </>
                            }
                                .into_any()
                        }
                        Err(e) => view! {
                            <div class="login-error">{format!("加载总账失败: {e}")}</div>
                        }
                            .into_any(),
                    }
                })}
            </Suspense>
        </div>
    }
}
