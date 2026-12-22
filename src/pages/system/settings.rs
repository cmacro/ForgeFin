use leptos::prelude::*;
use lucide_leptos::{Moon, Plus, RotateCcw, ShieldPlus, Sun, Trash};

use crate::auth::Session;
use crate::components::layout::company_edit_modal::CompanyEditModal;
use crate::components::layout::confirm_modal::ConfirmModal;
use crate::components::layout::modal::Modal;
use crate::ipc::{self, BackupEntry, Company};
use crate::theme;

/// 系统设置页: 公司管理 + 备份恢复 + 用户管理(入口)。
///
/// 分三个区块卡片。每个公司一个操作行,支持新建/编辑/删除/切换/备份。
#[component]
pub fn Settings() -> impl IntoView {
    let companies = LocalResource::new(move || async { ipc::list_companies().await });
    let backups = LocalResource::new(move || async { ipc::list_backups().await });

    let (edit_open, set_edit_open) = signal(false);
    let (editing, set_editing) = signal(Option::<Company>::None);
    let (error, set_error) = signal(Option::<String>::None);
    let (info, set_info) = signal(Option::<String>::None);
    let (confirm_open, set_confirm_open) = signal(false);
    let (pending_action, set_pending_action) = signal("delete");
    let (pending_id, set_pending_id) = signal(String::new());
    let (pending_name, set_pending_name) = signal(String::new());
    let (dark, set_dark) = signal(theme::is_dark());

    let toggle_theme = move |_| {
        let next = !dark.get_untracked();
        set_dark.set(next);
        theme::set_dark(next);
    };

    let refresh = move || {
        companies.refetch();
        backups.refetch();
    };

    let open_new = move || {
        set_editing.set(None);
        set_error.set(None);
        set_edit_open.set(true);
    };

    let open_edit = move |c: Company| {
        set_editing.set(Some(c));
        set_error.set(None);
        set_edit_open.set(true);
    };

    let on_switch = move |c: Company| {
        set_pending_action.set("switch");
        set_pending_id.set(c.id);
        set_pending_name.set(c.name);
        set_confirm_open.set(true);
    };

    let on_delete = move |c: Company| {
        set_pending_action.set("delete");
        set_pending_id.set(c.id);
        set_pending_name.set(c.name);
        set_confirm_open.set(true);
    };

    let do_confirm = move |_reason: Option<String>| {
        let action = pending_action.get_untracked();
        let id = pending_id.get_untracked();
        let name = pending_name.get_untracked();
        set_confirm_open.set(false);
        if id.is_empty() {
            return;
        }
        leptos::task::spawn_local(async move {
            if action == "switch" {
                match Session::switch_company(id).await {
                    Ok(_) => set_info.set(Some(format!("已切换到账套「{name}」"))),
                    Err(e) => set_error.set(Some(e)),
                }
            } else {
                match ipc::delete_company(id).await {
                    Ok(_) => {
                        set_info.set(Some(format!("已删除账套「{name}」")));
                        refresh();
                    }
                    Err(e) => set_error.set(Some(e)),
                }
            }
        });
    };

    let on_backup = move |id: String| {
        leptos::task::spawn_local(async move {
            match ipc::backup_company(id).await {
                Ok(p) => {
                    set_info.set(Some(format!("已备份至: {p}")));
                    backups.refetch();
                }
                Err(e) => set_error.set(Some(e)),
            }
        });
    };

    let on_backup_system = move || {
        leptos::task::spawn_local(async move {
            match ipc::backup_system().await {
                Ok(p) => {
                    set_info.set(Some(format!("已备份系统库至: {p}")));
                    backups.refetch();
                }
                Err(e) => set_error.set(Some(e)),
            }
        });
    };

    let current_company = Session::company_id();

    view! {
        <div class="page-content">
            <Show when=move || error.get().is_some()>
                <div class="login-error">{move || error.get().unwrap_or_default()}</div>
            </Show>
            <Show when=move || info.get().is_some()>
                <div class="tag tag-success">{move || info.get().unwrap_or_default()}</div>
            </Show>

            <div class="card">
                <div class="card-header">
                    <span class="card-title">"账套管理"</span>
                    <button class="btn btn-primary btn-sm" on:click=move |_| open_new()>
                        <Plus size=14 />
                        "新建账套"
                    </button>
                </div>
                <div class="card-body dense">
                    <Suspense fallback=|| view! { <div class="text-tertiary p-4">"加载中…"</div> }>
                        {move || Suspend::new(async move {
                             match companies.await {
                                 Ok(list) => {
                                     let list_empty = list.clone();
                                     view! {
                                         <>
                                             <table class="data-table" style="border:none">
                                                 <thead>
                                                     <tr>
                                                         <th>"名称"</th>
                                                         <th>"税号"</th>
                                                         <th>"法人"</th>
                                                         <th>"币种"</th>
                                                         <th>"状态"</th>
                                                         <th class="text-center border-l border-border">"操作"</th>
                                                     </tr>
                                                 </thead>
                                                 <tbody>
                                                     <For each=move || list.clone() key=|c| c.id.clone() let:c>
                                                         <tr>
                                                             <td>
                                                                 <Show when={
                                                                     let c = c.clone();
                                                                     move || current_company.get() == Some(c.id.clone())
                                                                 }>
                                                                     <span class="tag tag-brand">"当前"</span>
                                                                 </Show>
                                                                 {c.name.clone()}
                                                             </td>
                                                             <td>{c.tax_id.clone().unwrap_or("—".to_string())}</td>
                                                             <td>{c.legal_person.clone().unwrap_or("—".to_string())}</td>
                                                             <td>{c.currency.clone()}</td>
                                                             <td>
                                                                 <span class=format!("tag {}", if c.is_active { "tag-success" } else { "tag-draft" })>
                                                                     {if c.is_active { "启用" } else { "停用" }}
                                                                 </span>
                                                             </td>
                                                             <td class="text-center border-l border-border">
                                                                 <div class="flex items-center justify-center gap-4">
                                                                     <button
                                                                         class="text-xs text-brand"
                                                                         on:click={
                                                                             let c = c.clone();
                                                                             move |_| on_switch(c.clone())
                                                                         }
                                                                     >"切换"</button>
                                                                     <button
                                                                         class="text-xs text-secondary"
                                                                         on:click={
                                                                             let c = c.clone();
                                                                             move |_| open_edit(c.clone())
                                                                         }
                                                                     >"编辑"</button>
                                                                     <button
                                                                         class="text-xs text-info"
                                                                         on:click={
                                                                             let c = c.clone();
                                                                             move |_| on_backup(c.id.clone())
                                                                         }
                                                                     >"备份"</button>
                                                                     <button
                                                                         class="text-xs text-danger inline-flex"
                                                                         on:click={
                                                                             let c = c.clone();
                                                                             move |_| on_delete(c.clone())
                                                                         }
                                                                     >
                                                                         <Trash size=12 />
                                                                     </button>
                                                                 </div>
                                                             </td>
                                                         </tr>
                                                     </For>
                                                 </tbody>
                                             </table>
                                             <Show when=move || list_empty.is_empty()>
                                                 <div class="empty-state">
                                                     <p class="empty-state-desc">"尚无账套,点击「新建账套」开始。"</p>
                                                 </div>
                                             </Show>
                                         </>
                                     }.into_any()
                                 }
                                 Err(e) => view! { <div class="login-error">{format!("加载账套失败: {e}")}</div> }.into_any(),
                             }
                        })}
                    </Suspense>
                </div>
            </div>

            <div class="card mt-4">
                <div class="card-header">
                    <span class="card-title">"备份与恢复"</span>
                    <button class="btn btn-outline btn-sm" on:click=move |_| on_backup_system()>
                        <ShieldPlus size=14 />
                        "备份系统库"
                    </button>
                </div>
                <div class="card-body dense">
                    <Suspense fallback=|| view! { <div class="text-tertiary p-4">"加载中…"</div> }>
                        {move || Suspend::new(async move {
                            match backups.await {
                                Ok(list) => {
                                    let list_empty = list.clone();
                                    view! {
                                        <table class="data-table" style="border:none">
                                            <thead>
                                                <tr>
                                                    <th>"备份文件"</th>
                                                    <th class="data-table-num">"大小(KB)"</th>
                                                    <th class="text-center">"操作"</th>
                                                </tr>
                                            </thead>
                                            <tbody>
                                                <For each=move || list.clone() key=|b| b.name.clone() let:b>
                                                    <tr>
                                                        <td>{b.name.clone()}</td>
                                                        <td class="data-table-num">{format!("{}", b.size / 1024)}</td>
                                                        <td class="text-center">
                                                            <RestoreButton backup=b on_restore_ok=Callback::new(move |_| refresh()) />
                                                        </td>
                                                    </tr>
                                                </For>
                                            </tbody>
                                        </table>
                                        <Show when=move || list_empty.is_empty()>
                                            <div class="empty-state">
                                                <p class="empty-state-desc">"尚无备份文件。点击「备份系统库」或某账套的「备份」生成备份。"</p>
                                            </div>
                                        </Show>
                                    }.into_any()
                                }
                                Err(e) => view! { <div class="login-error">{format!("加载备份失败: {e}")}</div> }.into_any(),
                            }
                        })}
                    </Suspense>
                </div>
            </div>

            <div class="card mt-4">
                <div class="card-header">
                    <span class="card-title">"用户管理"</span>
                </div>
                <div class="card-body dense">
                    <p class="empty-state-desc">
                        "用户与权限的完整管理(创建用户、授予权限、停用)将在后续迭代完善。当前登录用户信息见顶栏右侧。"
                    </p>
                </div>
            </div>

            <div class="card mt-4">
                <div class="card-header">
                    <span class="card-title">"偏好设置"</span>
                </div>
                <div class="card-body dense">
                    <div class="flex items-center justify-between">
                        <div>
                            <div class="text-13 text-primary">"主题"</div>
                            <div class="text-12 text-tertiary">"切换浅色 / 深色主题，偏好保存在本机。"</div>
                        </div>
                        <button class="btn btn-outline btn-sm" type="button" on:click=toggle_theme>
                            <Show when=move || dark.get() fallback=|| view! { <Moon size=14 /> }>
                                <Sun size=14 />
                            </Show>
                            {move || if dark.get() { "切换到浅色" } else { "切换到深色" }}
                        </button>
                    </div>
                </div>
            </div>
        </div>
        <CompanyEditModal
            open=edit_open
            editing=editing
            set_open=set_edit_open
            on_saved=Callback::new(move |_| refresh())
        />
        <ConfirmModal
            open=confirm_open
            title="账套操作确认"
            message=Signal::derive(move || {
                if pending_action.get() == "switch" {
                    format!(
                        "将切换到账套「{}」。切换后当前未保存内容会丢失，所有业务数据按账套隔离。请确认。",
                        pending_name.get()
                    )
                } else {
                    format!(
                        "将删除账套「{}」及其数据库文件，删除后不可恢复。请确认并填写原因。",
                        pending_name.get()
                    )
                }
            })
            require_reason=true
            confirm_label="确认"
            on_cancel=Callback::new(move |_| set_confirm_open.set(false))
            on_confirm=Callback::new(do_confirm)
        />
    }
}

#[component]
fn RestoreButton(backup: BackupEntry, on_restore_ok: Callback<()>) -> impl IntoView {
    let (open, set_open) = signal(false);
    let company_id = Session::company_id();
    let (target, set_target) = signal(String::new());
    let (err, set_err) = signal(Option::<String>::None);
    let (busy, set_busy) = signal(false);
    let (reason, set_reason) = signal(String::new());
    let backup_path = backup.path.clone();

    let on_submit = Callback::new(move |_| {
        let cid = target.get();
        if cid.is_empty() {
            set_err.set(Some("请输入目标账套 ID".to_string()));
            return;
        }
        if reason.get().trim().is_empty() {
            set_err.set(Some("请填写恢复原因".to_string()));
            return;
        }
        set_busy.set(true);
        set_err.set(None);
        let backup_path = backup_path.clone();
        leptos::task::spawn_local(async move {
            match ipc::restore_company(cid, backup_path, true).await {
                Ok(_) => {
                    set_open.set(false);
                    on_restore_ok.run(());
                }
                Err(e) => set_err.set(Some(e)),
            }
            set_busy.set(false);
        });
    });

    let close = move |_| set_open.set(false);
    view! {
        <button
            class="text-xs text-warning inline-flex items-center"
            type="button"
            title="恢复备份"
            aria-label="恢复备份"
            on:click=move |_| set_open.set(true)
        >
            <RotateCcw size=12 />
            "恢复"
        </button>
        <Modal open=open title="恢复账套" size=Some("sm") on_close=Callback::new(close)>
            <div class="modal-form">
                <p class="empty-state-desc">
                    "此操作将用备份覆盖目标账套的全部数据（含凭证、科目等业务数据），且不可撤销。建议先做一次备份再执行恢复。"
                </p>
                <div class="form-field">
                    <label class="form-label">"目标账套 ID"</label>
                    <input
                        class="form-input"
                        placeholder="公司/账套的 UUID"
                        prop:value=target
                        on:input=move |ev| set_target.set(event_target_value(&ev))
                    />
                    <Show when=move || company_id.get().is_some()>
                        <span class="form-helper">
                            "当前账套: " {move || company_id.get().unwrap_or_default()}
                        </span>
                    </Show>
                </div>
                <div class="form-field">
                    <label class="form-label required">"恢复原因"</label>
                    <textarea
                        class="form-textarea"
                        rows="2"
                        placeholder="请填写恢复原因（将写入审计日志）"
                        prop:value=reason
                        on:input=move |ev| set_reason.set(event_target_value(&ev))
                    ></textarea>
                </div>
                <Show when=move || err.get().is_some()>
                    <div class="login-error">{move || err.get().unwrap_or_default()}</div>
                </Show>
            </div>
            <div class="modal-footer">
                <button class="btn btn-outline" on:click=move |_| close(())> "取消"</button>
                <button class="btn btn-primary" disabled=busy on:click=move |_| on_submit.run(())>
                    {move || if busy.get() { "恢复中…" } else { "确认恢复" }}
                </button>
            </div>
        </Modal>
    }
}
