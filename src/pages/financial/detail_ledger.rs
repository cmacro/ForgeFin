use leptos::prelude::*;
use lucide_leptos::RefreshCw;

use crate::format::{format_cents, side_label};
use crate::ipc::{self, Account, LedgerQuery};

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

/// 明细账：单个科目的期间逐笔流水 + 逐笔余额（只读）。
///
/// 规格：`docs/spec/reporting/detail_ledger.md`。
/// 用来验算「数据汇总 → 凭证」生成的凭证，以及和银行对账单逐笔勾对。
#[component]
pub fn DetailLedger() -> impl IntoView {
    let (date_from, set_date_from) = signal(year_start());
    let (date_to, set_date_to) = signal(today());
    let (include_unaudited, set_include_unaudited) = signal(false);
    let (account_code, set_account_code) = signal(String::new());
    let (accounts, set_accounts) = signal(Vec::<Account>::new());
    let (error, set_error) = signal(Option::<String>::None);
    let (query, set_query) = signal(Option::<LedgerQuery>::None);

    // 科目下拉只列末级启用科目（上级科目会与下级重复计数）。
    Effect::new(move |_| {
        leptos::task::spawn_local(async move {
            if let Ok(list) = ipc::list_accounts().await {
                let filtered: Vec<Account> = list
                    .into_iter()
                    .filter(|a| a.is_leaf && a.is_active)
                    .collect();
                set_accounts.set(filtered);
            }
        });
    });

    let report = LocalResource::new(move || {
        let current = query.get();
        let code = account_code.get();
        async move {
            match current {
                Some(q) if !code.is_empty() => ipc::detail_ledger(&q, code).await,
                _ => Ok(Default::default()),
            }
        }
    });

    let on_search = move |_| {
        let from = date_from.get();
        let to = date_to.get();
        let code = account_code.get();
        if from.is_empty() || to.is_empty() {
            set_error.set(Some("请填写期间起止日".to_string()));
            return;
        }
        if from > to {
            set_error.set(Some(format!("期间起始日不能晚于结束日：{from} > {to}")));
            return;
        }
        if code.is_empty() {
            set_error.set(Some("请先选择科目".to_string()));
            return;
        }
        set_error.set(None);
        set_query.set(Some(LedgerQuery {
            date_from: from,
            date_to: to,
            include_unaudited: include_unaudited.get(),
        }));
        report.refetch();
    };

    view! {
        <div class="page-content">
            <div class="flex items-center justify-between mb-4">
                <h1 class="text-lg font-semibold text-primary">"明细账"</h1>
                <button class="btn btn-outline btn-sm" on:click=move |_| report.refetch()>
                    <RefreshCw size=14 />
                    "刷新"
                </button>
            </div>

            <div class="card p-3">
                <div class="modal-form-row">
                    <div class="form-field">
                        <label class="form-label">"科目"</label>
                        <select
                            class="form-select"
                            on:change=move |ev| set_account_code.set(event_target_value(&ev))
                        >
                            <option value="">"请选择末级科目"</option>
                            {move || {
                                accounts
                                    .get()
                                    .into_iter()
                                    .map(|a| {
                                        let label = format!("{} {}", a.code, a.name);
                                        view! { <option value=a.code.clone()>{label}</option> }
                                    })
                                    .collect_view()
                            }}
                        </select>
                    </div>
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
            </div>

            <Show when=move || error.get().is_some()>
                <div class="login-error">{move || error.get().unwrap_or_default()}</div>
            </Show>

            <Suspense fallback=|| view! { <div class="text-tertiary p-4">"加载中…"</div> }>
                {move || Suspend::new(async move {
                    let current = query.get();
                    let Some(_) = current else {
                        return view! {
                            <div class="card p-4 text-tertiary text-13">
                                "选择科目与期间后点「查询」查看逐笔流水"
                            </div>
                        }
                            .into_any();
                    };
                    match report.await {
                        Ok(r) => {
                            let title = format!(
                                "{} {}　{} → {}",
                                r.account_code, r.account_name, r.date_from, r.date_to
                            );
                            let opening = format!(
                                "{} {}",
                                side_label(&r.opening_side),
                                format_cents(r.opening_amount_cents)
                            );
                            let rows = r.rows.clone();
                            let debit_total = format_cents(r.debit_cents);
                            let credit_total = format_cents(r.credit_cents);
                            let closing = format!(
                                "{} {}",
                                side_label(&r.closing_side),
                                format_cents(r.closing_amount_cents)
                            );
                            let has_rows = !rows.is_empty();
                            view! {
                                <div class="card">
                                    <div class="card-header">
                                        <span class="card-title">{title}</span>
                                        <span class="text-13 text-secondary">
                                            "期初 " {opening.clone()}
                                        </span>
                                    </div>
                                    <table class="data-table" style="border:none">
                                        <thead>
                                            <tr>
                                                <th>"日期"</th>
                                                <th>"凭证号"</th>
                                                <th>"摘要"</th>
                                                <th class="data-table-num">"借方"</th>
                                                <th class="data-table-num">"贷方"</th>
                                                <th class="data-table-num">"余额"</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            <tr>
                                                <td colspan="5" class="text-secondary">
                                                    "期初余额"
                                                </td>
                                                <td class="data-table-num">{opening.clone()}</td>
                                            </tr>
                                            {rows
                                                .iter()
                                                .map(|row| {
                                                    let date = row.voucher_date.clone();
                                                    let no = row.voucher_no.clone();
                                                    let summary = row.summary.clone();
                                                    let debit = if row.debit_cents == 0 {
                                                        String::new()
                                                    } else {
                                                        format_cents(row.debit_cents)
                                                    };
                                                    let credit = if row.credit_cents == 0 {
                                                        String::new()
                                                    } else {
                                                        format_cents(row.credit_cents)
                                                    };
                                                    let balance = format!(
                                                        "{} {}",
                                                        side_label(&row.balance_side),
                                                        format_cents(row.balance_amount_cents)
                                                    );
                                                    view! {
                                                        <tr>
                                                            <td>{date}</td>
                                                            <td class="data-table-num">{no}</td>
                                                            <td>{summary}</td>
                                                            <td class="data-table-num">{debit}</td>
                                                            <td class="data-table-num">{credit}</td>
                                                            <td class="data-table-num">{balance}</td>
                                                        </tr>
                                                    }
                                                })
                                                .collect_view()}
                                        </tbody>
                                        <tfoot>
                                            <tr>
                                                <td colspan="3">
                                                    "本期合计"
                                                    {if has_rows {
                                                        String::new()
                                                    } else {
                                                        "（无发生额）".to_string()
                                                    }}
                                                </td>
                                                <td class="data-table-num">{debit_total}</td>
                                                <td class="data-table-num">{credit_total}</td>
                                                <td class="data-table-num">{closing.clone()}</td>
                                            </tr>
                                        </tfoot>
                                    </table>
                                </div>
                            }
                                .into_any()
                        }
                        Err(e) => view! {
                            <div class="login-error">{format!("加载明细账失败: {e}")}</div>
                        }
                            .into_any(),
                    }
                })}
            </Suspense>
        </div>
    }
}
