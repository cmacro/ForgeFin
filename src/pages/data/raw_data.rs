use leptos::prelude::*;
use lucide_leptos::{Check, CircleCheckBig, ListFilter};

use crate::components::layout::tabs::{TabItem, Tabs};
use crate::components::source::balance_check_banner::BalanceCheckBanner;
use crate::components::source::import_batch_history::ImportBatchHistory;
use crate::components::source::import_file_detail::ImportFileDetail;
use crate::components::source::import_file_list::ImportFileList;
use crate::components::source::import_mapping_panel::ImportMappingPanel;
use crate::components::source::import_stepper::ImportStepper;
use crate::components::source::import_upload_panel::ImportUploadPanel;
use crate::components::source::labels::batch_no_from_id;
use crate::ipc::{self, ImportBatch};

/// 原始凭证页。
///
/// 双 Tab:导入中心(见 DESIGN.md §8.1)/ 原始记录库。
#[component]
pub fn RawData() -> impl IntoView {
    let (active_tab, set_active_tab) = signal("import");

    let tabs = vec![
        TabItem {
            key: "import",
            label: "导入中心",
            closable: false,
        },
        TabItem {
            key: "records",
            label: "原始记录库",
            closable: false,
        },
    ];

    view! {
        <Tabs
            items=tabs
            active_key={move || active_tab.get()}
            on_change=Callback::new(move |key| set_active_tab.set(key))
        />

        <Show when=move || active_tab.get() == "import">
            <ImportCenter />
        </Show>

        <Show when=move || active_tab.get() == "records">
            <RecordsLibrary />
        </Show>
    }
}

/// 导入中心。
///
/// 骨架:步骤条(选择文件 → 列映射 → 校验 → 入库结果)+ 上传面板 + 列映射预览
/// + 余额连续性校验提示 + 批次历史 + 页脚统计。
///
/// 原始文件只读,页面不提供编辑/删除入口;缺列与余额不平只提示不阻断。
#[component]
fn ImportCenter() -> impl IntoView {
    let stored_dir = ipc::get_stored_import_dir().unwrap_or_default();
    let (path, set_path) = signal(stored_dir);
    let (files, set_files) = signal(Vec::<ipc::RawFileInfo>::new());
    let (scanning, set_scanning) = signal(false);
    let (selected_path, set_selected_path) = signal(Option::<String>::None);
    let (preview, set_preview) = signal(Option::<ipc::RawFilePreview>::None);
    let (preview_loading, set_preview_loading) = signal(false);
    let (preview_error, set_preview_error) = signal(Option::<String>::None);
    let (importing, set_importing) = signal(false);
    let (last_import, set_last_import) = signal(Option::<ipc::ImportResult>::None);
    let (action_error, set_action_error) = signal(Option::<String>::None);
    let (notice, set_notice) = signal(Option::<String>::None);
    let (batches, set_batches) = signal(Vec::<ImportBatch>::new());
    let (batches_loading, set_batches_loading) = signal(false);
    let (balance_warning, set_balance_warning) = signal(Option::<String>::None);
    let (warning_batch, set_warning_batch) = signal(Option::<ImportBatch>::None);

    let load_batches = Callback::new(move |_: ()| {
        set_batches_loading.set(true);
        leptos::task::spawn_local(async move {
            match ipc::list_import_batches(None, None).await {
                Ok(list) => set_batches.set(list),
                Err(e) => set_action_error.set(Some(format!("加载批次历史失败: {e}"))),
            }
            set_batches_loading.set(false);
        });
    });

    let load_preview = Callback::new(move |file_path: String| {
        set_preview.set(None);
        set_preview_error.set(None);
        set_preview_loading.set(true);
        leptos::task::spawn_local(async move {
            match ipc::preview_raw_file(file_path).await {
                Ok(p) => set_preview.set(Some(p)),
                Err(e) => set_preview_error.set(Some(format!("无法解析该文件: {e}"))),
            }
            set_preview_loading.set(false);
        });
    });

    let scan = Callback::new(move |_: ()| {
        let p = path.get();
        if p.trim().is_empty() {
            set_action_error.set(Some("请先选择原始数据目录".to_string()));
            return;
        }
        set_scanning.set(true);
        set_action_error.set(None);
        leptos::task::spawn_local(async move {
            match ipc::scan_raw_directory(p).await {
                Ok(list) => set_files.set(list),
                Err(e) => set_action_error.set(Some(format!("扫描失败: {e}"))),
            }
            set_scanning.set(false);
        });
    });

    let pick_dir = Callback::new(move |_: ()| {
        set_scanning.set(true);
        set_action_error.set(None);
        leptos::task::spawn_local(async move {
            match ipc::select_raw_directory().await {
                Ok(p) => {
                    ipc::set_stored_import_dir(&p);
                    set_path.set(p.clone());
                    match ipc::scan_raw_directory(p).await {
                        Ok(list) => set_files.set(list),
                        Err(e) => set_action_error.set(Some(format!("扫描失败: {e}"))),
                    }
                }
                Err(e) => {
                    // 用户取消选择不算错误。
                    if !e.contains("取消") {
                        set_action_error.set(Some(format!("选择目录失败: {e}")));
                    }
                }
            }
            set_scanning.set(false);
        });
    });

    let select_file = Callback::new(move |file: ipc::RawFileInfo| {
        set_selected_path.set(Some(file.file_path.clone()));
        set_last_import.set(None);
        set_notice.set(None);
        set_balance_warning.set(None);
        set_warning_batch.set(None);
        set_action_error.set(None);
        load_preview.run(file.file_path);
    });

    let view_batch = Callback::new(move |batch: ImportBatch| {
        set_selected_path.set(Some(batch.file_path.clone()));
        set_last_import.set(None);
        set_notice.set(None);
        set_balance_warning.set(None);
        set_warning_batch.set(None);
        set_action_error.set(None);
        load_preview.run(batch.file_path);
    });

    let import_selected = Callback::new(move |_: ()| {
        let Some(file_path) = selected_path.get() else {
            set_action_error.set(Some("请先在左侧选择一个原始文件".to_string()));
            return;
        };
        let source_type = files
            .get()
            .into_iter()
            .find(|f| f.file_path == file_path)
            .map(|f| f.source_type);
        let rescan_path = path.get();
        set_importing.set(true);
        set_action_error.set(None);
        set_notice.set(None);
        leptos::task::spawn_local(async move {
            match ipc::import_raw_file(file_path, None, source_type).await {
                Ok(result) => {
                    set_notice.set(Some(format!(
                        "导入完成：{} 写入 {} 行（批次 {}）",
                        result.file_name,
                        result.row_count,
                        batch_no_from_id(result.batch_id)
                    )));
                    set_balance_warning.set(result.balance_check_warning.clone());
                    set_last_import.set(Some(result.clone()));
                    if !rescan_path.trim().is_empty() {
                        if let Ok(list) = ipc::scan_raw_directory(rescan_path).await {
                            set_files.set(list);
                        }
                    }
                    match ipc::list_import_batches(None, None).await {
                        Ok(list) => {
                            if let Some(b) = list.iter().find(|b| b.id == result.batch_id) {
                                set_warning_batch.set(Some(b.clone()));
                            }
                            set_batches.set(list);
                        }
                        Err(e) => set_action_error.set(Some(format!("加载批次历史失败: {e}"))),
                    }
                }
                Err(e) => set_action_error.set(Some(format!("导入失败: {e}"))),
            }
            set_importing.set(false);
        });
    });

    let import_all = Callback::new(move |_: ()| {
        let p = path.get();
        if p.trim().is_empty() {
            set_action_error.set(Some("请先选择原始数据目录".to_string()));
            return;
        }
        set_importing.set(true);
        set_action_error.set(None);
        set_notice.set(None);
        let rescan_path = p.clone();
        leptos::task::spawn_local(async move {
            match ipc::auto_import_raw_directory(p).await {
                Ok(result) => {
                    let imported = result.imported.len();
                    let skipped = result.skipped.len();
                    let failed = result.errors.len();
                    set_notice.set(Some(format!(
                        "批量导入完成：成功 {imported} 个 · 跳过 {skipped} 个 · 失败 {failed} 个"
                    )));
                    if let Some(first) = result
                        .imported
                        .iter()
                        .find(|r| r.balance_check_warning.is_some())
                    {
                        set_balance_warning.set(first.balance_check_warning.clone());
                    }
                    if let Ok(list) = ipc::scan_raw_directory(rescan_path).await {
                        set_files.set(list);
                    }
                    match ipc::list_import_batches(None, None).await {
                        Ok(list) => {
                            if let Some(batch_id) = result.imported.first().map(|r| r.batch_id) {
                                if let Some(b) = list.iter().find(|b| b.id == batch_id) {
                                    set_warning_batch.set(Some(b.clone()));
                                }
                            }
                            set_batches.set(list);
                        }
                        Err(e) => set_action_error.set(Some(format!("加载批次历史失败: {e}"))),
                    }
                }
                Err(e) => set_action_error.set(Some(format!("批量导入失败: {e}"))),
            }
            set_importing.set(false);
        });
    });

    let step = Signal::derive(move || {
        if last_import.get().is_some() {
            4
        } else if importing.get() {
            3
        } else if preview.get().is_some() {
            2
        } else {
            1
        }
    });

    let batch_label = Signal::derive(move || {
        last_import
            .get()
            .map(|r| batch_no_from_id(r.batch_id))
            .unwrap_or_default()
    });
    let file_label = Signal::derive(move || {
        if let Some(result) = last_import.get() {
            return result.file_name;
        }
        let selected = selected_path.get();
        files
            .get()
            .into_iter()
            .find(|f| Some(f.file_path.clone()) == selected)
            .map(|f| f.file_name)
            .unwrap_or_default()
    });
    let total_rows = Signal::derive(move || {
        last_import
            .get()
            .map(|r| r.row_count)
            .or_else(|| preview.get().map(|p| p.total_rows))
            .unwrap_or(0)
    });

    let can_import =
        move || !importing.get() && preview.get().is_some() && last_import.get().is_none();
    let primary_label = move || {
        if importing.get() {
            "导入中…"
        } else {
            "确认映射并导入"
        }
    };

    let footer_totals = Signal::derive(move || {
        let list = batches.get();
        let success: i64 = list.iter().map(|b| b.row_count as i64).sum();
        let failed: i64 = list.iter().map(|b| b.failed_count as i64).sum();
        (list.len(), success, failed)
    });

    let on_scan_click = Callback::new(move |_| scan.run(()));
    let on_pick_dir = Callback::new(move |_| pick_dir.run(()));
    let on_import_all = Callback::new(move |_| import_all.run(()));
    let on_refresh_batches = Callback::new(move |_| load_batches.run(()));
    let on_dismiss_warning = Callback::new(move |_| {
        set_balance_warning.set(None);
        set_warning_batch.set(None);
    });

    // 首屏：加载批次历史,并在已保存目录可读时自动扫描一次。
    Effect::new(move |_| {
        load_batches.run(());
        if !path.get_untracked().trim().is_empty() {
            scan.run(());
        }
    });

    view! {
        <div class="import-page">
            <ImportStepper
                step=step
                batch_no=batch_label
                file_name=file_label
                total_rows=total_rows
            >
                <button
                    class="btn btn-primary"
                    type="button"
                    disabled=move || !can_import()
                    on:click=move |_| import_selected.run(())
                >
                    <Check size=14 />
                    {primary_label}
                </button>
            </ImportStepper>

            <Show when=move || notice.get().is_some()>
                <div class="import-notice">
                    <CircleCheckBig size=14 />
                    <span>{move || notice.get().unwrap_or_default()}</span>
                    <button
                        class="ops-link"
                        type="button"
                        style="margin-left: auto;"
                        on:click=move |_| set_notice.set(None)
                    >
                        "关闭"
                    </button>
                </div>
            </Show>

            <div class="import-work">
                <ImportUploadPanel
                    files=files
                    selected_path=selected_path
                    path=path
                    scanning=scanning
                    error=action_error
                    on_select=select_file
                    on_scan=on_scan_click
                    on_pick_dir=on_pick_dir
                    on_import_all=on_import_all
                />
                <ImportMappingPanel
                    preview=preview
                    loading=preview_loading
                    error=preview_error
                />
            </div>

            <BalanceCheckBanner
                warning=balance_warning
                batch=warning_batch
                on_dismiss=on_dismiss_warning
            />

            <ImportBatchHistory
                batches=batches
                loading=batches_loading
                on_view=view_batch
                on_refresh=on_refresh_batches
            />

            <div class="page-footer">
                <div class="footer-stats">
                    <span class="footer-hint">
                        "选中单元格或拖拽框选区域，页脚显示合计 / 平均 / 数量 / 最大 / 最小"
                    </span>
                </div>
                <div class="footer-right">
                    <span class="footer-total">
                        "共 "<b>{move || footer_totals.get().0}</b>" 个批次 · 成功写入 "
                        <b>{move || footer_totals.get().1}</b>" 行 · 失败 "
                        <b>{move || footer_totals.get().2}</b>" 行"
                    </span>
                </div>
            </div>
        </div>
    }
}

#[component]
fn RecordsLibrary() -> impl IntoView {
    let (source_type_filter, set_source_type_filter) = signal(Option::<String>::None);
    let (selected_batch_id, set_selected_batch_id) = signal(Option::<i64>::None);
    let (batches, set_batches) = signal(Vec::<ImportBatch>::new());
    let (loading_batches, set_loading_batches) = signal(false);
    let (search_text, set_search_text) = signal(String::new());

    let load_batches = move || {
        set_loading_batches.set(true);
        leptos::task::spawn_local(async move {
            match ipc::list_import_batches(source_type_filter.get(), Some(3)).await {
                Ok(list) => set_batches.set(list),
                Err(_e) => {}
            }
            set_loading_batches.set(false);
        });
    };

    let filtered_batches = Signal::derive(move || {
        let query = search_text.get().to_lowercase();
        if query.is_empty() {
            batches.get()
        } else {
            batches
                .get()
                .into_iter()
                .filter(|b| b.file_name.to_lowercase().contains(&query))
                .collect()
        }
    });

    let on_batch_select = move |batch_id: i64| {
        set_selected_batch_id.set(Some(batch_id));
    };

    load_batches();

    view! {
        <div class="page-content flex flex-col flex-1 min-h-0">
            <div class="flex items-center justify-between mb-4">
                <h1 class="text-lg font-semibold text-primary">"原始记录库"</h1>
            </div>

            <div class="card p-4 mb-4">
                <div class="flex items-end gap-3">
                    <div class="form-field flex-1">
                        <label class="form-label">"文件名搜索"</label>
                        <input
                            type="text"
                            class="form-input"
                            placeholder="输入文件名过滤..."
                            prop:value=search_text
                            on:input=move |ev| set_search_text.set(event_target_value(&ev))
                        />
                    </div>
                    <div class="form-field">
                        <label class="form-label">"来源类型"</label>
                        <select
                            class="form-input"
                            on:change=move |ev| {
                                let val = event_target_value(&ev);
                                set_source_type_filter.set(if val.is_empty() { None } else { Some(val) });
                            }
                        >
                            <option value="">"全部"</option>
                            <option value="bank_flow">"银行流水"</option>
                            <option value="order_flow">"订单流水"</option>
                            <option value="pos_flow">"POS流水"</option>
                        </select>
                    </div>
                    <button
                        class="btn btn-primary flex items-center gap-1"
                        on:click=move |_| load_batches()
                        disabled=loading_batches
                    >
                        <ListFilter size=14 />
                        {move || if loading_batches.get() { "加载中…" } else { "过滤" }}
                    </button>
                </div>
            </div>

            <div class="flex-1 min-h-0 grid grid-cols-2 gap-4" style="height: calc(100vh - 280px);">
                <ImportFileList
                    batches=filtered_batches
                    selected_id=selected_batch_id
                    on_select=Callback::new(on_batch_select)
                />
                <ImportFileDetail
                    batches=batches.into()
                    selected_id=selected_batch_id
                />
            </div>
        </div>
    }
}
