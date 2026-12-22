use leptos::prelude::*;
use lucide_leptos::{ChevronRight, Trash, Upload};

use crate::components::layout::confirm_modal::ConfirmModal;
use crate::components::layout::modal::Modal;
use crate::ipc::{self, Account, AccountInput};

/// 会计科目管理页(树形列表 + CRUD)。
#[component]
pub fn Accounts() -> impl IntoView {
    let accounts = LocalResource::new(move || async { ipc::list_accounts().await });
    let (selected, set_selected) = signal(Option::<String>::None);
    let (edit_open, set_edit_open) = signal(false);
    let (import_open, set_import_open) = signal(false);
    let (editing, set_editing) = signal(Option::<Account>::None);
    let (error, set_error) = signal(Option::<String>::None);
    let (confirm_open, set_confirm_open) = signal(false);
    let (confirm_id, set_confirm_id) = signal(Option::<String>::None);

    let refresh = move || accounts.refetch();

    let open_new = move || {
        set_editing.set(None);
        set_error.set(None);
        set_edit_open.set(true);
    };

    let open_edit = move |acc: Account| {
        set_editing.set(Some(acc));
        set_error.set(None);
        set_edit_open.set(true);
    };

    let on_delete = move |id: String| {
        set_confirm_id.set(Some(id));
        set_confirm_open.set(true);
    };

    let do_delete = move |_reason: Option<String>| {
        let Some(id) = confirm_id.get() else {
            set_confirm_open.set(false);
            return;
        };
        leptos::task::spawn_local(async move {
            match ipc::delete_account(id).await {
                Ok(_) => {
                    set_confirm_open.set(false);
                    refresh();
                }
                Err(e) => {
                    set_confirm_open.set(false);
                    set_error.set(Some(e));
                }
            }
        });
    };

    view! {
        <div class="page-content">
            <div class="action-bar">
                <div class="action-bar-group">
                    <button class="btn btn-primary" on:click=move |_| open_new()>
                        <lucide_leptos::Plus size=14 />
                        "新增科目"
                    </button>
                    <button
                        class="btn btn-outline"
                        on:click=move |_| {
                            set_error.set(None);
                            set_import_open.set(true);
                        }
                    >
                        <Upload size=14 />
                        "批量导入"
                    </button>
                </div>
            </div>
            <Show when=move || error.get().is_some()>
                <div class="login-error">{move || error.get().unwrap_or_default()}</div>
            </Show>
            <Suspense fallback=|| view! { <div class="text-tertiary p-4">"加载中…"</div> }>
                {move || Suspend::new(async move {
                    match accounts.await {
                        Ok(list) => {
                            let tree = build_tree(&list);
                            view! {
                                <div class="card">
                                    <table class="data-table" style="border:none">
                                        <thead>
                                            <tr>
                                                <th class="text-center" style="width:48px">"序号"</th>
                                                <th>"科目编码"</th>
                                                <th>"科目名称"</th>
                                                <th>"科目类别"</th>
                                                <th>"余额方向"</th>
                                                <th class="text-center">"状态"</th>
                                                <th class="text-center border-l border-border">"操作"</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            <For each=move || tree.clone() key=|n| n.account.id.clone() let:node>
                                                <AccountRow
                                                    node=node
                                                    depth=0
                                                    selected=selected
                                                    set_selected=set_selected
                                                    on_edit=Callback::new(open_edit)
                                                    on_delete=Callback::new(on_delete)
                                                />
                                            </For>
                                        </tbody>
                                    </table>
                                    <Show when=move || list.is_empty()>
                                        <div class="empty-state">
                                            <p class="empty-state-desc">"尚未创建任何科目,点击「新增科目」开始。"</p>
                                        </div>
                                    </Show>
                                </div>
                            }.into_any()
                        }
                        Err(e) => view! {
                            <div class="login-error">{format!("加载科目失败: {e}")}</div>
                        }.into_any(),
                    }
                })}
            </Suspense>
        </div>
        <AccountEditModal
            open=edit_open
            editing=editing
            accounts=accounts.into()
            set_open=set_edit_open
            on_saved=Callback::new(move |_| refresh())
        />
        <AccountImportModal
            open=import_open
            set_open=set_import_open
            on_imported=Callback::new(move |_| refresh())
        />
        <ConfirmModal
            open=confirm_open
            title="删除会计科目"
            message=Signal::derive(move || "删除后不可恢复；有下级科目或已有发生额的科目不允许删除。请确认是否继续？".to_string())
            require_reason=true
            confirm_label="删除"
            on_cancel=Callback::new(move |_| set_confirm_open.set(false))
            on_confirm=Callback::new(do_delete)
        />
    }
}

#[derive(Clone)]
struct AccountNode {
    account: Account,
    children: Vec<AccountNode>,
}

fn build_tree(accounts: &[Account]) -> Vec<AccountNode> {
    let mut by_parent: std::collections::HashMap<Option<String>, Vec<Account>> =
        std::collections::HashMap::new();
    for a in accounts {
        by_parent
            .entry(a.parent_id.clone())
            .or_default()
            .push(a.clone());
    }
    fn build(
        parent: Option<&str>,
        by_parent: &std::collections::HashMap<Option<String>, Vec<Account>>,
    ) -> Vec<AccountNode> {
        let mut list = by_parent
            .get(&parent.map(|s| s.to_string()))
            .cloned()
            .unwrap_or_default();
        list.sort_by(|a, b| a.code.cmp(&b.code));
        list.into_iter()
            .map(|a| {
                let children = build(Some(&a.id), by_parent);
                AccountNode {
                    account: a,
                    children,
                }
            })
            .collect()
    }
    build(None, &by_parent)
}

#[component]
fn AccountRow(
    node: AccountNode,
    depth: usize,
    selected: ReadSignal<Option<String>>,
    set_selected: WriteSignal<Option<String>>,
    on_edit: Callback<Account>,
    on_delete: Callback<String>,
) -> impl IntoView {
    let acc = node.account.clone();
    let children = node.children.clone();
    let id = acc.id.clone();
    let id_for_click = id.clone();
    let has_children = !children.is_empty();
    let (expanded, set_expanded) = signal(true);
    let edit_acc = acc.clone();
    let del_id = acc.id.clone();
    let row_acc = acc.clone();
    let indent = depth * 20;
    let children_clone = children.clone();
    let (children_signal, _) = signal(children_clone);
    view! {
        <tr
            class=("selected", move || selected.get() == Some(id.clone()))
            on:click=move |_| set_selected.set(Some(id_for_click.clone()))
        >
            <td class="data-table-num text-tertiary">"—"</td>
            <td class="data-table-num">
                <span style=format!("display:inline-flex;align-items:center;width:{}px", 18 + indent)></span>
                <Show when=move || has_children>
                    <span
                        class="inline-flex cursor-pointer"
                        style="margin-right:4px"
                        on:click=move |ev| {
                            ev.stop_propagation();
                            set_expanded.update(|v| *v = !*v);
                        }
                    >
                        <ChevronRight size=14 />
                    </span>
                </Show>
                {acc.code.clone()}
            </td>
            <td>{acc.name.clone()}</td>
            <td>{type_label(&acc.account_type)}</td>
            <td>{direction_label(&acc.balance_direction)}</td>
            <td class="text-center">
                <span class=format!("tag {}", if row_acc.is_active { "tag-success" } else { "tag-draft" })>
                    {if row_acc.is_active { "启用" } else { "停用" }}
                </span>
            </td>
            <td class="text-center border-l border-border" on:click=move |ev| ev.stop_propagation()>
                <div class="flex items-center justify-center gap-4">
                    <button class="text-xs text-brand" on:click=move |_| on_edit.run(edit_acc.clone())>"编辑"</button>
                    <button
                        class="text-xs text-danger inline-flex"
                        title="删除科目"
                        aria-label="删除科目"
                        on:click=move |_| on_delete.run(del_id.clone())
                    >
                        <Trash size=12 />
                    </button>
                </div>
            </td>
        </tr>
        <Show when=move || expanded.get()>
            <For each=move || children_signal.get() key=|n| n.account.id.clone() let:child>
                {view! {
                    <AccountRow
                        node=child
                        depth=depth + 1
                        selected=selected
                        set_selected=set_selected
                        on_edit=on_edit
                        on_delete=on_delete
                    />
                }.into_any()}
            </For>
        </Show>
    }
}

fn type_label(t: &str) -> &'static str {
    match t {
        "asset" => "资产",
        "liability" => "负债",
        "equity" => "权益",
        "cost" => "成本",
        "profit_loss" | "income" => "损益",
        _ => "—",
    }
}

fn direction_label(d: &str) -> &'static str {
    match d {
        "debit" => "借",
        "credit" => "贷",
        _ => "自动",
    }
}

#[component]
fn AccountEditModal(
    open: ReadSignal<bool>,
    editing: ReadSignal<Option<Account>>,
    accounts: ArcLocalResource<Result<Vec<Account>, String>>,
    set_open: WriteSignal<bool>,
    on_saved: Callback<()>,
) -> impl IntoView {
    let (code, set_code) = signal(String::new());
    let (name, set_name) = signal(String::new());
    let (parent_id, set_parent_id) = signal(Option::<String>::None);
    let (account_type, set_account_type) = signal("asset".to_string());
    let (balance_direction, set_balance_direction) = signal("auto".to_string());
    let (is_active, set_is_active) = signal(true);
    let (description, set_description) = signal(String::new());
    let (error, set_error) = signal(Option::<String>::None);
    let (saving, set_saving) = signal(false);

    Effect::new(move |_| {
        if let Some(acc) = editing.get() {
            set_code.set(acc.code);
            set_name.set(acc.name);
            set_parent_id.set(acc.parent_id);
            set_account_type.set(acc.account_type);
            set_balance_direction.set(acc.balance_direction);
            set_is_active.set(acc.is_active);
            set_description.set(acc.description.unwrap_or_default());
        } else if open.get() {
            set_code.set(String::new());
            set_name.set(String::new());
            set_parent_id.set(None);
            set_account_type.set("asset".to_string());
            set_balance_direction.set("auto".to_string());
            set_is_active.set(true);
            set_description.set(String::new());
        }
    });

    let close = move |_| set_open.set(false);

    let on_submit = Callback::new(move |_| {
        let editing_id = editing.get().map(|a| a.id);
        let input = AccountInput {
            code: code.get(),
            name: name.get(),
            parent_id: parent_id.get(),
            account_type: account_type.get(),
            balance_direction: Some(balance_direction.get()),
            is_active: Some(is_active.get()),
            description: if description.get().is_empty() {
                None
            } else {
                Some(description.get())
            },
        };
        set_saving.set(true);
        set_error.set(None);
        leptos::task::spawn_local(async move {
            let res = if let Some(id) = editing_id {
                ipc::update_account(id, &input).await
            } else {
                ipc::create_account(&input).await
            };
            set_saving.set(false);
            match res {
                Ok(_) => {
                    set_open.set(false);
                    on_saved.run(());
                }
                Err(e) => set_error.set(Some(e)),
            }
        });
    });
    let title_static: &'static str = "科目编辑";
    view! {
        <Modal open=open title=title_static on_close=Callback::new(close)>
            <div class="modal-form">
                <div class="modal-form-row">
                    <div class="form-field">
                        <label class="form-label">"科目编码"</label>
                        <input
                            class="form-input"
                            type="text"
                            placeholder="如 1001"
                            prop:value=code
                            on:input=move |ev| set_code.set(event_target_value(&ev))
                        />
                    </div>
                    <div class="form-field">
                        <label class="form-label">"科目名称"</label>
                        <input
                            class="form-input"
                            type="text"
                            placeholder="如 库存现金"
                            prop:value=name
                            on:input=move |ev| set_name.set(event_target_value(&ev))
                        />
                    </div>
                </div>
                <div class="modal-form-row">
                    <div class="form-field">
                        <label class="form-label">"科目类别"</label>
                        <select
                            class="form-select"
                            on:change=move |ev| set_account_type.set(event_target_value(&ev))
                        >
                            <option value="asset" selected=move || account_type.get() == "asset">"资产"</option>
                            <option value="liability" selected=move || account_type.get() == "liability">"负债"</option>
                            <option value="equity" selected=move || account_type.get() == "equity">"权益"</option>
                            <option value="cost" selected=move || account_type.get() == "cost">"成本"</option>
                            <option value="profit_loss" selected=move || account_type.get() == "profit_loss">"损益"</option>
                        </select>
                    </div>
                    <div class="form-field">
                        <label class="form-label">"余额方向"</label>
                        <select
                            class="form-select"
                            on:change=move |ev| set_balance_direction.set(event_target_value(&ev))
                        >
                            <option value="auto" selected=move || balance_direction.get() == "auto">"自动"</option>
                            <option value="debit" selected=move || balance_direction.get() == "debit">"借"</option>
                            <option value="credit" selected=move || balance_direction.get() == "credit">"贷"</option>
                        </select>
                    </div>
                </div>
                <div class="form-field">
                    <label class="form-label">"上级科目"</label>
                    <select
                        class="form-select"
                        on:change=move |ev| {
                            let v = event_target_value(&ev);
                            set_parent_id.set(if v.is_empty() { None } else { Some(v) });
                        }
                    >
                        <option value="">"(无,作为一级科目)"</option>
                        {let accounts = accounts.clone();
                        move || {
                            match accounts.get() {
                                Some(Ok(list)) => list
                                    .iter()
                                    .map(|a| {
                                        let id = a.id.clone();
                                        let label = format!("{} · {}", a.code, a.name);
                                        view! {
                                            <option value=id>{label}</option>
                                        }
                                    })
                                    .collect::<Vec<_>>(),
                                _ => Vec::new(),
                            }
                        }}
                    </select>
                </div>
                <div class="form-field">
                    <label class="form-label">"备注"</label>
                    <textarea
                        class="form-textarea"
                        rows="2"
                        prop:value=description
                        on:input=move |ev| set_description.set(event_target_value(&ev))
                    ></textarea>
                </div>
                <label class="flex items-center gap-2 text-13">
                    <input
                        type="checkbox"
                        style="width:16px;height:16px"
                        prop:checked=is_active
                        on:change=move |ev| set_is_active.set(event_target_checked(&ev))
                    />
                    "启用该科目"
                </label>
                <Show when=move || error.get().is_some()>
                    <div class="login-error">{move || error.get().unwrap_or_default()}</div>
                </Show>
            </div>
            <div class="modal-footer">
                <button class="btn btn-outline" type="button" on:click=move |_| close(())>"取消"</button>
                <button class="btn btn-primary" type="button" disabled=saving on:click=move |_| on_submit.run(())>
                    {move || if saving.get() { "保存中…" } else { "保存" }}
                </button>
            </div>
        </Modal>
    }
}

/// 批量导入科目：粘贴 → 预览（新增/跳过/失败）→ 确认写入。
/// 规格：`docs/spec/master-data/account_bulk_import.md`。
#[component]
fn AccountImportModal(
    open: ReadSignal<bool>,
    set_open: WriteSignal<bool>,
    on_imported: Callback<()>,
) -> impl IntoView {
    let (text, set_text) = signal(String::new());
    let (file_name, set_file_name) = signal(Option::<String>::None);
    let (rows, set_rows) = signal(Vec::<ipc::AccountImportRow>::new());
    let (report, set_report) = signal(Option::<ipc::AccountImportReport>::None);
    let (error, set_error) = signal(Option::<String>::None);
    let (busy, set_busy) = signal(false);

    let close = move |_| {
        set_open.set(false);
        set_error.set(None);
        set_report.set(None);
    };

    let on_preview = move |_| {
        let content = text.get();
        set_error.set(None);
        set_report.set(None);
        set_busy.set(true);
        leptos::task::spawn_local(async move {
            let res = ipc::preview_account_import(content).await;
            set_busy.set(false);
            match res {
                Ok(list) => set_rows.set(list),
                Err(e) => set_error.set(Some(e)),
            }
        });
    };

    // 选文件 → 读文本 → 直接预览（少点一次按钮）
    let on_pick_file = move |_| {
        set_error.set(None);
        set_report.set(None);
        set_busy.set(true);
        leptos::task::spawn_local(async move {
            match ipc::pick_account_file().await {
                Ok(payload) => {
                    let name = payload
                        .path
                        .rsplit(['/', '\\'])
                        .next()
                        .unwrap_or(&payload.path)
                        .to_string();
                    set_text.set(payload.text.clone());
                    set_file_name.set(Some(name));
                    match ipc::preview_account_import(payload.text).await {
                        Ok(list) => set_rows.set(list),
                        Err(e) => set_error.set(Some(e)),
                    }
                }
                Err(e) if e.contains("取消") => {}
                Err(e) => set_error.set(Some(e)),
            }
            set_busy.set(false);
        });
    };

    let on_confirm = move |_| {
        let content = text.get();
        set_error.set(None);
        set_busy.set(true);
        leptos::task::spawn_local(async move {
            let res = ipc::import_accounts(content).await;
            set_busy.set(false);
            match res {
                Ok(r) => {
                    set_rows.set(Vec::new());
                    set_report.set(Some(r));
                    on_imported.run(());
                }
                Err(e) => set_error.set(Some(e)),
            }
        });
    };

    let ready_count = move || rows.get().iter().filter(|r| r.error.is_none()).count();
    let bad_count = move || rows.get().iter().filter(|r| r.error.is_some()).count();

    view! {
        <Modal
            open=open
            title="批量导入科目"
            size=Some("lg")
            on_close=Callback::new(close)
        >
            <div class="modal-form">
                <div class="flex items-center gap-2">
                    <button
                        class="btn btn-secondary"
                        type="button"
                        prop:disabled=move || busy.get()
                        on:click=on_pick_file
                    >
                        "从文件导入 (.tsv / .csv)"
                    </button>
                    <Show when=move || file_name.get().is_some()>
                        <span class="text-12 text-secondary">
                            {move || format!("已载入：{}", file_name.get().unwrap_or_default())}
                        </span>
                    </Show>
                </div>

                <div class="form-field">
                    <label class="form-label">
                        "从金蝶「科目余额表」整行粘贴即可：表头与合计行自动跳过，金额列自动忽略；只需「科目代码 + 科目名称」两列也支持"
                    </label>
                    <textarea
                        class="form-textarea"
                        rows="8"
                        placeholder="期间\t科目代码\t科目名称\n9\t1001\t库存现金\n9\t1002\t银行存款\n9\t100201\t民生银行某支行"
                        prop:value=text
                        on:input=move |ev| set_text.set(event_target_value(&ev))
                    ></textarea>
                </div>

                <Show when=move || error.get().is_some()>
                    <div class="login-error">{move || error.get().unwrap_or_default()}</div>
                </Show>

                <Show when=move || !rows.get().is_empty()>
                    <div class="text-12 text-secondary">
                        {move || format!(
                            "可导入 {} 条 · 非法 {} 条（库内已存在或批内重复的编码在确认后计为跳过）",
                            ready_count(),
                            bad_count(),
                        )}
                    </div>
                    <div class="card" style="max-height:240px;overflow:auto">
                        <table class="data-table" style="border:none">
                            <thead>
                                <tr>
                                    <th>"行"</th>
                                    <th>"编码"</th>
                                    <th>"名称"</th>
                                    <th>"类别"</th>
                                    <th>"方向"</th>
                                    <th>"校验"</th>
                                </tr>
                            </thead>
                            <tbody>
                                {move || {
                                    rows.get()
                                        .into_iter()
                                        .map(|row| {
                                            let bad = row.error.is_some();
                                            let status = row
                                                .error
                                                .clone()
                                                .unwrap_or_else(|| "可导入".to_string());
                                            view! {
                                                <tr>
                                                    <td>{row.line_no}</td>
                                                    <td class="text-num">{row.code}</td>
                                                    <td>{row.name}</td>
                                                    <td>{type_label(&row.account_type)}</td>
                                                    <td>{direction_label(&row.balance_direction)}</td>
                                                    <td class=if bad {
                                                        "text-danger"
                                                    } else {
                                                        "text-tertiary"
                                                    }>{status}</td>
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
                            "已新增 {} 条 · 跳过 {} 条（编码已存在）· 失败 {} 条",
                            r.added.len(),
                            r.skipped.len(),
                            r.failed.len(),
                        );
                        let lines: Vec<String> = r
                            .failed
                            .iter()
                            .map(|f| format!("第 {} 行：{}（{}）", f.line_no, f.reason, f.raw))
                            .collect();
                        let has_failed = !lines.is_empty();
                        view! {
                            <div class="card p-3">
                                <div class="text-13">{summary}</div>
                                <Show when=move || has_failed>
                                    <ul class="text-12 text-danger">
                                        {lines
                                            .iter()
                                            .map(|line| {
                                                let line = line.clone();
                                                view! { <li>{line}</li> }
                                            })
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
                <button
                    class="btn btn-outline"
                    type="button"
                    disabled=busy
                    on:click=on_preview
                >
                    "预览"
                </button>
                <button
                    class="btn btn-primary"
                    type="button"
                    disabled=move || busy.get() || rows.get().iter().all(|r| r.error.is_some())
                    on:click=on_confirm
                >
                    {move || if busy.get() { "处理中…" } else { "确认导入" }}
                </button>
            </div>
        </Modal>
    }
}
