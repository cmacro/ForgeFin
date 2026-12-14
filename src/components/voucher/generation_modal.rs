use leptos::prelude::*;

use crate::components::layout::modal::Modal;
use crate::ipc::{self, Account, GenerateReport, PreviewReport, SummaryVoucherRequest};
use crate::nav::{NavKey, NavState};

fn today_iso() -> (String, String) {
    let now = js_sys::Date::new_0();
    let year = now.get_full_year();
    let month = now.get_month() + 1;
    let day = now.get_date();
    (
        format!("{year}-{month:02}-01"),
        format!("{year}-{month:02}-{day:02}"),
    )
}

fn direction_label(direction: &str) -> &'static str {
    match direction {
        "income" => "收入",
        "expense" => "支出",
        _ => "未知",
    }
}

/// 「按期间出凭证」对话框：配置科目 → 预览 → 生成 → 结构化结果。
///
/// 规格：`docs/spec/voucher/summary_to_voucher.md`（票 MVP-2.4）。
#[component]
pub fn SummaryVoucherModal(
    open: ReadSignal<bool>,
    set_open: WriteSignal<bool>,
    /// 生成完成后回调（页面刷新汇总列表，使回填的 voucher_id 立即可见）
    on_generated: Callback<()>,
) -> impl IntoView {
    let (date_from, set_date_from) = signal(String::new());
    let (date_to, set_date_to) = signal(String::new());
    let (force, set_force) = signal(false);
    let (cash_code, set_cash_code) = signal(String::new());
    let (fee_code, set_fee_code) = signal(String::new());
    let (settings_saved, set_settings_saved) = signal(false);
    let (leaf_accounts, set_leaf_accounts) = signal(Vec::<Account>::new());
    let (preview, set_preview) = signal(Option::<PreviewReport>::None);
    let (report, set_report) = signal(Option::<GenerateReport>::None);
    let (error, set_error) = signal(Option::<String>::None);
    let (busy, set_busy) = signal(false);
    // 未映射项目 → 临时选中的科目编码（键 = `direction|project`）
    let (picked, set_picked) = signal(std::collections::HashMap::<String, String>::new());
    let (mapping_saved, set_mapping_saved) = signal(0_usize);
    // 就地新增科目：当前正在为哪个未映射项目建科目（键同上）+ 新建表单字段
    let (adding_key, set_adding_key) = signal(Option::<String>::None);
    let (new_code, set_new_code) = signal(String::new());
    let (new_name, set_new_name) = signal(String::new());
    let (new_type, set_new_type) = signal("profit_loss".to_string());
    let (new_dir, set_new_dir) = signal("debit".to_string());
    let (creating, set_creating) = signal(false);

    // 只保留可记账的科目：末级 + 启用。
    let reload_leaf_accounts = move || {
        leptos::task::spawn_local(async move {
            if let Ok(list) = ipc::list_accounts().await {
                let filtered: Vec<Account> = list
                    .into_iter()
                    .filter(|a| a.is_leaf && a.is_active)
                    .collect();
                set_leaf_accounts.set(filtered);
            }
        });
    };

    // 打开时补默认期间（本月 1 号 → 今天），并加载可用作记账的末级科目。
    Effect::new(move |_| {
        if !open.get() {
            return;
        }
        if date_from.get().is_empty() {
            let (from, to) = today_iso();
            set_date_from.set(from);
            set_date_to.set(to);
        }
        reload_leaf_accounts();
    });

    let close = move |_| {
        set_open.set(false);
        set_error.set(None);
        set_report.set(None);
    };

    let on_save_settings = move |_| {
        let cash = cash_code.get();
        let fee = fee_code.get();
        if cash.is_empty() || fee.is_empty() {
            set_error.set(Some("请先选择收付款科目与手续费科目".to_string()));
            return;
        }
        set_busy.set(true);
        set_error.set(None);
        set_settings_saved.set(false);
        leptos::task::spawn_local(async move {
            match ipc::save_voucher_generation_settings(cash, fee).await {
                Ok(()) => set_settings_saved.set(true),
                Err(e) => set_error.set(Some(e)),
            }
            set_busy.set(false);
        });
    };

    let current_request = move || SummaryVoucherRequest {
        date_from: date_from.get(),
        date_to: date_to.get(),
        force_regenerate: force.get(),
    };

    let on_preview = move |_| {
        let request = current_request();
        if request.date_from.is_empty() || request.date_to.is_empty() {
            set_error.set(Some("请先选择期间".to_string()));
            return;
        }
        set_busy.set(true);
        set_error.set(None);
        set_report.set(None);
        leptos::task::spawn_local(async move {
            match ipc::preview_summary_vouchers(&request).await {
                Ok(p) => set_preview.set(Some(p)),
                Err(e) => set_error.set(Some(e)),
            }
            set_busy.set(false);
        });
    };

    let on_generate = move |_| {
        let request = current_request();
        if request.date_from.is_empty() || request.date_to.is_empty() {
            set_error.set(Some("请先选择期间".to_string()));
            return;
        }
        set_busy.set(true);
        set_error.set(None);
        set_preview.set(None);
        leptos::task::spawn_local(async move {
            match ipc::generate_summary_vouchers(&request).await {
                Ok(r) => {
                    set_report.set(Some(r));
                    on_generated.run(());
                }
                Err(e) => set_error.set(Some(e)),
            }
            set_busy.set(false);
        });
    };

    let on_save_mappings = move |_| {
        let entries: Vec<(String, String)> = picked
            .get()
            .into_iter()
            .filter(|(_, code)| !code.is_empty())
            .collect();
        if entries.is_empty() {
            set_error.set(Some("请先为未映射项目选择科目".to_string()));
            return;
        }
        let request = current_request();
        set_busy.set(true);
        set_error.set(None);
        leptos::task::spawn_local(async move {
            let mut saved = 0_usize;
            for (key, code) in entries {
                let Some((direction, project)) = key.split_once('|') else {
                    continue;
                };
                match ipc::upsert_project_account_map(
                    direction.to_string(),
                    project.to_string(),
                    code,
                )
                .await
                {
                    Ok(()) => saved += 1,
                    Err(e) => {
                        set_error.set(Some(e));
                        set_busy.set(false);
                        return;
                    }
                }
            }
            set_mapping_saved.set(saved);
            match ipc::preview_summary_vouchers(&request).await {
                Ok(p) => set_preview.set(Some(p)),
                Err(e) => set_error.set(Some(e)),
            }
            set_busy.set(false);
        });
    };

    // 就地新建科目：编码/名称/类别/方向 → 建完立即出现在选择器里并自动选中（票 MVP-2.5）。
    let on_create_account = move |_| {
        let Some(key) = adding_key.get() else {
            return;
        };
        let code = new_code.get().trim().to_string();
        let name = new_name.get().trim().to_string();
        if code.is_empty() || name.is_empty() {
            set_error.set(Some("请填写科目编码与名称".to_string()));
            return;
        }
        let input = ipc::AccountInput {
            code,
            name,
            parent_id: None,
            account_type: new_type.get(),
            balance_direction: Some(new_dir.get()),
            is_active: Some(true),
            description: None,
        };
        set_creating.set(true);
        set_error.set(None);
        leptos::task::spawn_local(async move {
            match ipc::create_account(&input).await {
                Ok(acc) => {
                    reload_leaf_accounts();
                    set_picked.update(|map| {
                        map.insert(key, acc.code);
                    });
                    set_adding_key.set(None);
                    set_new_code.set(String::new());
                    set_new_name.set(String::new());
                }
                Err(e) => set_error.set(Some(e)),
            }
            set_creating.set(false);
        });
    };

    let nav = use_context::<NavState>();
    let open_voucher_page = move |_| {
        if let Some(nav) = nav {
            set_open.set(false);
            nav.activate(NavKey::VoucherManagement);
        }
    };

    let preview_rows = move || {
        let Some(p) = preview.get() else {
            return Vec::new();
        };
        p.vouchers
            .into_iter()
            .map(|v| {
                let status = if v.already_generated {
                    ("已生成过", "text-tertiary")
                } else if v.unmapped {
                    ("未映射项目", "text-danger")
                } else if !v.lines.is_empty() && v.balanced {
                    ("可生成", "text-success")
                } else {
                    ("有警告", "text-danger")
                };
                let mut lines = Vec::new();
                for line in &v.lines {
                    let (side, amount) = if line.debit != "0" && !line.debit.is_empty() {
                        ("借", ipc::cents_to_yuan(&line.debit))
                    } else {
                        ("贷", ipc::cents_to_yuan(&line.credit))
                    };
                    lines.push(format!(
                        "{side} {} {} {amount}",
                        line.account_code, line.account_name
                    ));
                }
                let mut notes = v.warnings.clone();
                if v.already_generated {
                    notes.push("已生成过凭证，默认跳过".to_string());
                }
                (
                    format!("#{}", v.summary_id),
                    v.summary_date,
                    v.summary_text,
                    format!("{} · {}", direction_label(&v.direction), v.project),
                    lines,
                    notes,
                    status,
                )
            })
            .collect::<Vec<_>>()
    };

    let unmapped_rows = move || {
        preview
            .get()
            .map(|p| {
                p.unmapped
                    .into_iter()
                    .map(|u| {
                        format!(
                            "{}（{}）× {}",
                            u.project,
                            direction_label(&u.direction),
                            u.count
                        )
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };

    view! {
        <Modal
            open=open
            title="按期间出凭证"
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
                </div>

                <label class="flex items-center gap-2 text-13">
                    <input
                        type="checkbox"
                        style="width:16px;height:16px"
                        prop:checked=force
                        on:change=move |ev| set_force.set(event_target_checked(&ev))
                    />
                    "重生成已存在的草稿凭证（已审核/已记账的不会被覆盖）"
                </label>

                <div class="card p-3">
                    <div class="text-12 text-secondary" style="margin-bottom:8px">
                        "出凭证设置：收付款科目（银行存款/现金）与手续费科目，只能选末级科目"
                    </div>
                    <div class="modal-form-row">
                        <div class="form-field">
                            <label class="form-label">"收付款科目"</label>
                            <select
                                class="form-select"
                                on:change=move |ev| set_cash_code.set(event_target_value(&ev))
                            >
                                <option value="">"请选择"</option>
                                {move || {
                                    leaf_accounts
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
                            <label class="form-label">"手续费科目"</label>
                            <select
                                class="form-select"
                                on:change=move |ev| set_fee_code.set(event_target_value(&ev))
                            >
                                <option value="">"请选择"</option>
                                {move || {
                                    leaf_accounts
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
                    <div class="text-12 text-secondary">
                        {move || {
                            let p = preview.get().unwrap_or_default();
                            format!("预览：{} 条汇总，其中 {} 个项目没有映射", p.vouchers.len(), p.unmapped.len())
                        }}
                    </div>
                    <Show when=move || !unmapped_rows().is_empty()>
                        <div class="card p-3">
                            <div class="text-12 text-danger" style="margin-bottom:6px">
                                "未映射项目：这些行不会被生成，先选好科目再预览/生成"
                            </div>
                            {move || {
                                let projects = preview
                                    .get()
                                    .map(|p| p.unmapped)
                                    .unwrap_or_default();
                                projects
                                    .into_iter()
                                    .map(|u| {
                                        let key = format!("{}|{}", u.direction, u.project);
                                        let label = format!(
                                            "{}（{}）× {}",
                                            u.project,
                                            direction_label(&u.direction),
                                            u.count
                                        );
                                        let key_for_change = key.clone();
                                        let key_for_value = key.clone();
                                        let key_for_button = key.clone();
                                        let key_for_show = key.clone();
                                        let type_for_button = "profit_loss".to_string();
                                        let dir_for_button = if u.direction == "income" {
                                            "credit".to_string()
                                        } else {
                                            "debit".to_string()
                                        };
                                        view! {
                                            <div style="margin-top:6px">
                                                <div class="flex items-center gap-2">
                                                    <span class="text-12" style="min-width:180px">
                                                        {label}
                                                    </span>
                                                    <select
                                                        class="form-select"
                                                        style="max-width:260px"
                                                        prop:value=move || {
                                                            picked
                                                                .get()
                                                                .get(&key_for_value)
                                                                .cloned()
                                                                .unwrap_or_default()
                                                        }
                                                        on:change=move |ev| {
                                                            let value = event_target_value(&ev);
                                                            set_picked.update(|map| {
                                                                map.insert(key_for_change.clone(), value);
                                                            });
                                                        }
                                                    >
                                                        <option value="">"选择科目…"</option>
                                                        {move || {
                                                            leaf_accounts
                                                                .get()
                                                                .into_iter()
                                                                .map(|a| {
                                                                    let text = format!("{} {}", a.code, a.name);
                                                                    view! { <option value=a.code.clone()>{text}</option> }
                                                                })
                                                                .collect_view()
                                                        }}
                                                    </select>
                                                    <button
                                                        class="btn btn-outline"
                                                        type="button"
                                                        disabled=creating
                                                        on:click=move |_| {
                                                            if adding_key.get().as_deref() == Some(key_for_button.as_str()) {
                                                                set_adding_key.set(None);
                                                            } else {
                                                                set_new_type.set(type_for_button.clone());
                                                                set_new_dir.set(dir_for_button.clone());
                                                                set_adding_key.set(Some(key_for_button.clone()));
                                                            }
                                                        }
                                                    >
                                                        "新增科目"
                                                    </button>
                                                </div>
                                                <Show when=move || {
                                                    adding_key.get().as_deref() == Some(key_for_show.as_str())
                                                }>
                                                    <div class="card p-3" style="margin-top:6px">
                                                        <div
                                                            class="text-12 text-secondary"
                                                            style="margin-bottom:6px"
                                                        >
                                                            "新建末级科目：保存后自动选中，映射仍需点「保存映射并重新预览」写入"
                                                        </div>
                                                        <div class="modal-form-row">
                                                            <div class="form-field">
                                                                <label class="form-label">"科目编码"</label>
                                                                <input
                                                                    class="form-input"
                                                                    type="text"
                                                                    placeholder="如 560203"
                                                                    prop:value=new_code
                                                                    on:input=move |ev| {
                                                                        set_new_code.set(event_target_value(&ev))
                                                                    }
                                                                />
                                                            </div>
                                                            <div class="form-field">
                                                                <label class="form-label">"科目名称"</label>
                                                                <input
                                                                    class="form-input"
                                                                    type="text"
                                                                    placeholder="如 管理费用-水电费"
                                                                    prop:value=new_name
                                                                    on:input=move |ev| {
                                                                        set_new_name.set(event_target_value(&ev))
                                                                    }
                                                                />
                                                            </div>
                                                            <div class="form-field">
                                                                <label class="form-label">"科目类别"</label>
                                                                <select
                                                                    class="form-select"
                                                                    on:change=move |ev| {
                                                                        set_new_type.set(event_target_value(&ev))
                                                                    }
                                                                >
                                                                    <option
                                                                        value="asset"
                                                                        selected=move || new_type.get() == "asset"
                                                                    >"资产"</option>
                                                                    <option
                                                                        value="liability"
                                                                        selected=move || new_type.get() == "liability"
                                                                    >"负债"</option>
                                                                    <option
                                                                        value="equity"
                                                                        selected=move || new_type.get() == "equity"
                                                                    >"权益"</option>
                                                                    <option
                                                                        value="cost"
                                                                        selected=move || new_type.get() == "cost"
                                                                    >"成本"</option>
                                                                    <option
                                                                        value="profit_loss"
                                                                        selected=move || new_type.get() == "profit_loss"
                                                                    >"损益"</option>
                                                                </select>
                                                            </div>
                                                            <div class="form-field">
                                                                <label class="form-label">"余额方向"</label>
                                                                <select
                                                                    class="form-select"
                                                                    on:change=move |ev| {
                                                                        set_new_dir.set(event_target_value(&ev))
                                                                    }
                                                                >
                                                                    <option
                                                                        value="auto"
                                                                        selected=move || new_dir.get() == "auto"
                                                                    >"自动"</option>
                                                                    <option
                                                                        value="debit"
                                                                        selected=move || new_dir.get() == "debit"
                                                                    >"借"</option>
                                                                    <option
                                                                        value="credit"
                                                                        selected=move || new_dir.get() == "credit"
                                                                    >"贷"</option>
                                                                </select>
                                                            </div>
                                                        </div>
                                                        <div class="flex items-center gap-2">
                                                            <button
                                                                class="btn btn-primary"
                                                                type="button"
                                                                disabled=creating
                                                                on:click=on_create_account
                                                            >
                                                                {move || {
                                                                    if creating.get() { "创建中…" } else { "创建并选用" }
                                                                }}
                                                            </button>
                                                            <button
                                                                class="btn btn-outline"
                                                                type="button"
                                                                on:click=move |_| {
                                                                    set_adding_key.set(None)
                                                                }
                                                            >
                                                                "取消"
                                                            </button>
                                                        </div>
                                                    </div>
                                                </Show>
                                            </div>
                                        }
                                    })
                                    .collect_view()
                            }}
                            <div class="flex items-center gap-3" style="margin-top:8px">
                                <button
                                    class="btn btn-outline"
                                    type="button"
                                    disabled=busy
                                    on:click=on_save_mappings
                                >
                                    "保存映射并重新预览"
                                </button>
                                <Show when=move || mapping_saved.get() != 0>
                                    <span class="text-12 text-success">
                                        {move || format!("已保存 {} 条映射", mapping_saved.get())}
                                    </span>
                                </Show>
                            </div>
                        </div>
                    </Show>
                    <div class="card" style="max-height:280px;overflow:auto">
                        <table class="data-table" style="border:none">
                            <thead>
                                <tr>
                                    <th>"汇总"</th>
                                    <th>"日期"</th>
                                    <th>"摘要"</th>
                                    <th>"项目"</th>
                                    <th>"分录（借/贷 科目 金额）"</th>
                                    <th>"状态"</th>
                                </tr>
                            </thead>
                            <tbody>
                                {move || {
                                    preview_rows()
                                        .into_iter()
                                        .map(|(id, date, text, project, lines, notes, status)| {
                                            let status_text = status.0;
                                            let status_class = status.1;
                                            view! {
                                                <tr>
                                                    <td class="text-num">{id}</td>
                                                    <td>{date}</td>
                                                    <td>{text}</td>
                                                    <td>{project}</td>
                                                    <td>
                                                        {lines
                                                            .into_iter()
                                                            .map(|l| view! { <div class="text-12 text-num">{l}</div> })
                                                            .collect_view()}
                                                        {notes
                                                            .into_iter()
                                                            .map(|n| view! { <div class="text-12 text-danger">{n}</div> })
                                                            .collect_view()}
                                                    </td>
                                                    <td class=status_class>{status_text}</td>
                                                </tr>
                                            }
                                        })
                                        .collect_view()
                                }}
                            </tbody>
                        </table>
                    </div>
                </Show>

                <Show when=move || report.get().is_some()>
                    {move || {
                        let r = report.get().unwrap_or_default();
                        let summary = format!(
                            "已生成 {} 张 · 跳过 {} 条 · 未映射 {} 个项目 · 警告 {} 条 · 失败 {} 条",
                            r.generated.len(),
                            r.skipped.len(),
                            r.unmapped.len(),
                            r.warnings.len(),
                            r.errors.len(),
                        );
                        let generated = r
                            .generated
                            .iter()
                            .map(|g| format!("#{} → {}", g.summary_id, g.voucher_no))
                            .collect::<Vec<_>>();
                        let unmapped = r
                            .unmapped
                            .iter()
                            .map(|u| format!("{}（{}）× {}", u.project, direction_label(&u.direction), u.count))
                            .collect::<Vec<_>>();
                        let warnings = r
                            .warnings
                            .iter()
                            .map(|w| format!("#{} {}", w.summary_id, w.message))
                            .collect::<Vec<_>>();
                        let errors = r
                            .errors
                            .iter()
                            .map(|e| format!("#{} {}", e.summary_id, e.message))
                            .collect::<Vec<_>>();
                        let has_generated = !generated.is_empty();
                        let has_unmapped = !unmapped.is_empty();
                        let has_warnings = !warnings.is_empty();
                        let has_errors = !errors.is_empty();
                        view! {
                            <div class="card p-3">
                                <div class="text-13">{summary}</div>
                                <Show when=move || has_generated>
                                    <div class="text-12 text-success" style="margin-top:6px">
                                        {generated.join("；")}
                                    </div>
                                </Show>
                                <Show when=move || has_unmapped>
                                    <div class="text-12 text-danger" style="margin-top:6px">
                                        "未映射项目：" {unmapped.join("、")}
                                    </div>
                                </Show>
                                <Show when=move || has_warnings>
                                    <ul class="text-12 text-danger" style="margin-top:6px">
                                        {warnings
                                            .iter()
                                            .map(|w| view! { <li>{w.clone()}</li> })
                                            .collect_view()}
                                    </ul>
                                </Show>
                                <Show when=move || has_errors>
                                    <ul class="text-12 text-danger" style="margin-top:6px">
                                        {errors
                                            .iter()
                                            .map(|e| view! { <li>{e.clone()}</li> })
                                            .collect_view()}
                                    </ul>
                                </Show>
                            </div>
                        }
                    }}
                </Show>
            </div>

            <div class="modal-footer">
                <button class="btn btn-outline" type="button" on:click=move |_| close(())>
                    "关闭"
                </button>
                <button class="btn btn-outline" type="button" on:click=open_voucher_page>
                    "去凭证管理"
                </button>
                <button class="btn btn-outline" type="button" disabled=busy on:click=on_preview>
                    "预览"
                </button>
                <button class="btn btn-primary" type="button" disabled=busy on:click=on_generate>
                    {move || if busy.get() { "处理中…" } else { "生成凭证" }}
                </button>
            </div>
        </Modal>
    }
}
