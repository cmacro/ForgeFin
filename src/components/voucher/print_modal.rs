use leptos::prelude::*;

use crate::components::layout::modal::Modal;
use crate::ipc::{self, PrintOutcome, PrintPreview, PrintSelection, PrintSettings};

fn this_month() -> (String, String) {
    let now = js_sys::Date::new_0();
    let year = now.get_full_year();
    let month = now.get_month() + 1;
    let day = now.get_date();
    (
        format!("{year}-{month:02}-01"),
        format!("{year}-{month:02}-{day:02}"),
    )
}

/// 「批量打印」对话框：期间 + 状态 → 预检（本批几张 / 重打提示）→ 生成 PDF → 记录打印次数。
///
/// 规格：`docs/spec/voucher/voucher_printing.md`（票 MVP-3.6）。
/// 版面是 A4 两张一页 + 半区分叠：第 k 张纸上半 = 第 k 张凭证、下半 = 第 k + ceil(N/2) 张，
/// 裁开后下叠垫到上叠下面就是完整顺序。
#[component]
pub fn VoucherPrintModal(open: ReadSignal<bool>, set_open: WriteSignal<bool>) -> impl IntoView {
    let (date_from, set_date_from) = signal(String::new());
    let (date_to, set_date_to) = signal(String::new());
    // "" = 不限状态
    let (status, set_status) = signal(String::new());
    let (batch_index, set_batch_index) = signal(0_usize);
    let (settings, set_settings) = signal(PrintSettings::default());
    let (settings_saved, set_settings_saved) = signal(false);
    let (preview, set_preview) = signal(Option::<PrintPreview>::None);
    let (outcome, set_outcome) = signal(Option::<PrintOutcome>::None);
    let (rerun_ok, set_rerun_ok) = signal(false);
    let (error, set_error) = signal(Option::<String>::None);
    let (busy, set_busy) = signal(false);

    Effect::new(move |_| {
        if !open.get() {
            return;
        }
        if date_from.get().is_empty() {
            let (from, to) = this_month();
            set_date_from.set(from);
            set_date_to.set(to);
        }
        if preview.get().is_none() && !busy.get() {
            leptos::task::spawn_local(async move {
                if let Ok(loaded) = ipc::load_print_settings().await {
                    set_settings.set(loaded);
                }
            });
        }
    });

    let close = move |_| {
        set_open.set(false);
        set_error.set(None);
        set_preview.set(None);
        set_outcome.set(None);
    };

    let selection = move || PrintSelection {
        date_from: date_from.get(),
        date_to: date_to.get(),
        status: {
            let s = status.get();
            if s.is_empty() {
                None
            } else {
                Some(s)
            }
        },
        batch_index: batch_index.get(),
        batch_size: settings.get().batch_size,
    };

    let run_preview = move || {
        let request = selection();
        if request.date_from.is_empty() || request.date_to.is_empty() {
            set_error.set(Some("请先选择期间".to_string()));
            return;
        }
        set_busy.set(true);
        set_error.set(None);
        set_outcome.set(None);
        set_rerun_ok.set(false);
        leptos::task::spawn_local(async move {
            match ipc::preview_print_batch(&request).await {
                Ok(p) => set_preview.set(Some(p)),
                Err(e) => set_error.set(Some(e)),
            }
            set_busy.set(false);
        });
    };

    let on_generate = move |_| {
        let request = selection();
        if request.date_from.is_empty() || request.date_to.is_empty() {
            set_error.set(Some("请先选择期间".to_string()));
            return;
        }
        let reprinted = preview.get().map(|p| p.reprinted.len()).unwrap_or(0);
        if reprinted > 0 && !rerun_ok.get() {
            set_error.set(Some(format!(
                "本批有 {reprinted} 张凭证已打印过，请勾选「确认重打」后再生成"
            )));
            return;
        }
        let default_name = format!(
            "凭证_{}_{}_第{}批.pdf",
            request.date_from,
            request.date_to,
            request.batch_index + 1
        );
        set_busy.set(true);
        set_error.set(None);
        leptos::task::spawn_local(async move {
            let path = match ipc::pick_print_pdf_path(default_name).await {
                Ok(Some(path)) => path,
                Ok(None) => {
                    set_busy.set(false);
                    return;
                }
                Err(e) => {
                    set_error.set(Some(e));
                    set_busy.set(false);
                    return;
                }
            };
            match ipc::print_vouchers_pdf(&request, path).await {
                Ok(result) => set_outcome.set(Some(result)),
                Err(e) => set_error.set(Some(e)),
            }
            set_busy.set(false);
        });
    };

    let on_save_settings = move |_| {
        let current = settings.get();
        set_busy.set(true);
        set_error.set(None);
        set_settings_saved.set(false);
        leptos::task::spawn_local(async move {
            match ipc::save_print_settings(&current).await {
                Ok(saved) => {
                    set_settings.set(saved);
                    set_settings_saved.set(true);
                }
                Err(e) => set_error.set(Some(e)),
            }
            set_busy.set(false);
        });
    };

    let on_open_pdf = move |_| {
        if let Some(o) = outcome.get() {
            leptos::task::spawn_local(async move {
                if let Err(e) = ipc::open_pdf(o.file_path).await {
                    set_error.set(Some(e));
                }
            });
        }
    };

    let step_batch = move |delta: i32| {
        let max = preview.get().map(|p| p.batch_total).unwrap_or(0) as i32;
        let next = (batch_index.get() as i32 + delta).clamp(0, (max - 1).max(0));
        set_batch_index.set(next as usize);
        set_outcome.set(None);
        set_rerun_ok.set(false);
        run_preview();
    };

    let reprinted_rows = move || {
        preview
            .get()
            .map(|p| {
                p.reprinted
                    .iter()
                    .map(|r| format!("{} × {}", r.voucher_no, r.times))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };

    view! {
        <Modal
            open=open
            title="批量打印凭证（PDF）"
            size=Some("lg")
            on_close=Callback::new(close)
        >
            <div class="modal-form">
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
                        <label class="form-label">"凭证状态"</label>
                        <select
                            class="form-select"
                            on:change=move |ev| set_status.set(event_target_value(&ev))
                        >
                            <option value="">"全部"</option>
                            <option value="draft">"草稿"</option>
                            <option value="unaudited">"未审核"</option>
                            <option value="audited">"已审核"</option>
                        </select>
                    </div>
                </div>

                <div class="card p-3">
                    <div class="text-12 text-secondary" style="margin-bottom:8px">
                        "打印设置：A4 一页印两张，中线裁开后下叠垫到上叠下面即为顺序"
                    </div>
                    <div class="modal-form-row">
                        <div class="form-field">
                            <label class="form-label">"金额输出"</label>
                            <select
                                class="form-select"
                                on:change=move |ev| {
                                    let value = event_target_value(&ev);
                                    set_settings.update(|s| s.amount_mode = value);
                                }
                            >
                                <option
                                    value="plain"
                                    selected=move || settings.get().amount_mode == "plain"
                                >
                                    "只印阿拉伯数字"
                                </option>
                                <option
                                    value="uppercase"
                                    selected=move || settings.get().amount_mode == "uppercase"
                                >
                                    "只印大写"
                                </option>
                                <option
                                    value="both"
                                    selected=move || settings.get().amount_mode == "both"
                                >
                                    "数字 + 大写"
                                </option>
                            </select>
                        </div>
                        <div class="form-field">
                            <label class="form-label">"每批凭证张数"</label>
                            <input
                                class="form-input"
                                type="number"
                                min="1"
                                max="200"
                                prop:value=move || settings.get().batch_size.to_string()
                                on:input=move |ev| {
                                    if let Ok(n) = event_target_value(&ev).parse::<usize>() {
                                        set_settings.update(|s| s.batch_size = n);
                                    }
                                }
                            />
                        </div>
                        <div class="form-field">
                            <label class="form-label">"签名位"</label>
                            <div class="flex items-center gap-3 text-12" style="flex-wrap:wrap">
                                <label class="flex items-center gap-1">
                                    <input
                                        type="checkbox"
                                        prop:checked=move || settings.get().show_creator
                                        on:change=move |ev| {
                                            let on = event_target_checked(&ev);
                                            set_settings.update(|s| s.show_creator = on);
                                        }
                                    />
                                    "制单"
                                </label>
                                <label class="flex items-center gap-1">
                                    <input
                                        type="checkbox"
                                        prop:checked=move || settings.get().show_auditor
                                        on:change=move |ev| {
                                            let on = event_target_checked(&ev);
                                            set_settings.update(|s| s.show_auditor = on);
                                        }
                                    />
                                    "审核"
                                </label>
                                <label class="flex items-center gap-1">
                                    <input
                                        type="checkbox"
                                        prop:checked=move || settings.get().show_bookkeeper
                                        on:change=move |ev| {
                                            let on = event_target_checked(&ev);
                                            set_settings.update(|s| s.show_bookkeeper = on);
                                        }
                                    />
                                    "记账"
                                </label>
                                <label class="flex items-center gap-1">
                                    <input
                                        type="checkbox"
                                        prop:checked=move || settings.get().show_cashier
                                        on:change=move |ev| {
                                            let on = event_target_checked(&ev);
                                            set_settings.update(|s| s.show_cashier = on);
                                        }
                                    />
                                    "出纳"
                                </label>
                                <label class="flex items-center gap-1">
                                    <input
                                        type="checkbox"
                                        prop:checked=move || settings.get().show_manager
                                        on:change=move |ev| {
                                            let on = event_target_checked(&ev);
                                            set_settings.update(|s| s.show_manager = on);
                                        }
                                    />
                                    "主管"
                                </label>
                            </div>
                        </div>
                        <div class="form-field">
                            <label class="form-label">" "</label>
                            <button
                                class="btn btn-outline"
                                type="button"
                                disabled=busy
                                on:click=on_save_settings
                            >
                                "保存设置"
                            </button>
                        </div>
                    </div>
                    <Show when=move || settings_saved.get()>
                        <div class="text-12 text-success">"设置已保存"</div>
                    </Show>
                </div>

                <Show when=move || error.get().is_some()>
                    <div class="login-error">{move || error.get().unwrap_or_default()}</div>
                </Show>

                <Show when=move || preview.get().is_some()>
                    {move || {
                        let p = preview.get().unwrap_or_default();
                        let head = format!(
                            "本批 {} 张凭证 = {} 张 A4（第 {} / {} 批，期间内共 {} 张）",
                            p.voucher_count,
                            p.sheet_count,
                            p.batch_index + 1,
                            p.batch_total.max(1),
                            p.total_vouchers
                        );
                        view! {
                            <div class="card p-3">
                                <div class="text-13">{head}</div>
                                <Show when=move || !reprinted_rows().is_empty()>
                                    <div class="text-12 text-danger" style="margin-top:6px">
                                        "其中已打印过：" {move || reprinted_rows().join("；")}
                                    </div>
                                    <label class="flex items-center gap-2 text-12" style="margin-top:6px">
                                        <input
                                            type="checkbox"
                                            style="width:16px;height:16px"
                                            prop:checked=rerun_ok
                                            on:change=move |ev| {
                                                set_rerun_ok.set(event_target_checked(&ev))
                                            }
                                        />
                                        "确认重打（重打是允许的，这里只是提醒）"
                                    </label>
                                </Show>
                            </div>
                        }
                    }}
                </Show>

                <Show when=move || outcome.get().is_some()>
                    {move || {
                        let o = outcome.get().unwrap_or_default();
                        let summary = format!(
                            "已生成 {} 张凭证 / {} 张 A4 → {}",
                            o.voucher_count, o.sheet_count, o.file_path
                        );
                        let reprinted_times = o
                            .reprinted
                            .iter()
                            .map(|r| r.times)
                            .max()
                            .unwrap_or(0);
                        let has_reprinted = !o.reprinted.is_empty();
                        let reprinted_note = format!(
                            "其中 {} 张为重打（最多已打 {} 次）",
                            o.reprinted.len(),
                            reprinted_times
                        );
                        let errors = o
                            .errors
                            .iter()
                            .map(|e| format!("{} {}", e.voucher_no, e.message))
                            .collect::<Vec<_>>();
                        let has_errors = !errors.is_empty();
                        view! {
                            <div class="card p-3">
                                <div class="text-13 text-success">{summary}</div>
                                <Show when=move || has_reprinted>
                                    <div class="text-12 text-danger" style="margin-top:4px">
                                        {reprinted_note.clone()}
                                    </div>
                                </Show>
                                <Show when=move || has_errors>
                                    <div class="text-12 text-danger" style="margin-top:6px">
                                        "未能打印（未计入打印次数）："
                                    </div>
                                    <ul class="text-12 text-danger">
                                        {errors
                                            .iter()
                                            .map(|e| view! { <li>{e.clone()}</li> })
                                            .collect_view()}
                                    </ul>
                                </Show>
                                <div class="text-12 text-secondary" style="margin-top:6px">
                                    "打印时请选 A4、缩放 100%、页边距「无」；裁开中线后把下叠垫到上叠下面。"
                                </div>
                            </div>
                        }
                    }}
                </Show>
            </div>

            <div class="modal-footer">
                <button class="btn btn-outline" type="button" on:click=move |_| close(())>
                    "关闭"
                </button>
                <button
                    class="btn btn-outline"
                    type="button"
                    disabled=move || busy.get() || preview.get().is_none()
                    on:click=move |_| step_batch(-1)
                >
                    "上一批"
                </button>
                <button
                    class="btn btn-outline"
                    type="button"
                    disabled=move || busy.get() || preview.get().is_none()
                    on:click=move |_| step_batch(1)
                >
                    "下一批"
                </button>
                <button class="btn btn-outline" type="button" disabled=busy on:click=move |_| run_preview()>
                    "预检"
                </button>
                <button
                    class="btn btn-outline"
                    type="button"
                    disabled=move || outcome.get().is_none()
                    on:click=on_open_pdf
                >
                    "打开 PDF"
                </button>
                <button class="btn btn-primary" type="button" disabled=busy on:click=on_generate>
                    {move || if busy.get() { "处理中…" } else { "生成 PDF" }}
                </button>
            </div>
        </Modal>
    }
}
