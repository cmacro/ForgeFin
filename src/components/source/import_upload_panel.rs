use leptos::prelude::*;
use lucide_leptos::{FolderOpen, RefreshCw, Upload};

use crate::components::source::labels::{
    file_extension_label, file_status_label, file_status_tone, format_file_size,
};
use crate::ipc;

/// 导入中心「① 上传 / 扫描」面板。
///
/// 原始凭证文件只读：这里只提供「选择目录 / 扫描 / 全部导入」三个动作,
/// 不提供编辑或删除入口(DESIGN.md §9)。
#[component]
pub fn ImportUploadPanel(
    files: ReadSignal<Vec<ipc::RawFileInfo>>,
    selected_path: ReadSignal<Option<String>>,
    path: ReadSignal<String>,
    scanning: ReadSignal<bool>,
    error: ReadSignal<Option<String>>,
    on_select: Callback<ipc::RawFileInfo>,
    on_scan: Callback<()>,
    on_pick_dir: Callback<()>,
    on_import_all: Callback<()>,
) -> impl IntoView {
    view! {
        <section class="import-panel">
            <div class="import-panel-head">
                <div class="import-panel-title">
                    <span class="import-panel-idx">"1"</span>
                    "上传 / 扫描"
                </div>
                <div class="import-panel-meta">"支持 TSV · CSV · XLSX"</div>
            </div>

            <button
                class="import-dropzone"
                type="button"
                aria-label="选择原始数据目录"
                disabled=move || scanning.get()
                on:click=move |_| on_pick_dir.run(())
            >
                <span class="import-dropzone-icon"><Upload size=16 /></span>
                <div>
                    <div class="import-dropzone-title">
                        "点击选择原始数据目录，或 "<u>"扫描已保存目录"</u>
                    </div>
                    <div class="import-dropzone-sub">"单文件 ≤ 20 MB，同名批次自动去重"</div>
                </div>
            </button>

            <Show when=move || error.get().is_some()>
                <div class="text-12 text-danger" style="padding: 6px 14px 0;">
                    {move || error.get().unwrap_or_default()}
                </div>
            </Show>

            <Show
                when=move || !files.get().is_empty()
                fallback=move || {
                    view! {
                        <div class="import-map-empty">
                            <span>"目录中暂无支持的原始文件"</span>
                            <span class="text-12">"点击上方选择目录，或把文件放入已保存目录后扫描"</span>
                        </div>
                    }
                }
            >
                <ul class="import-files">
                    <For each=move || files.get() key=|f| f.file_path.clone() let:file>
                        <FileRow
                            file=file
                            selected_path=selected_path
                            on_select=on_select
                        />
                    </For>
                </ul>
            </Show>

            <div class="import-panel-foot">
                <button
                    class="btn btn-sm"
                    type="button"
                    disabled=move || scanning.get()
                    on:click=move |_| on_scan.run(())
                >
                    <RefreshCw size=13 />
                    {move || if scanning.get() { "扫描中…" } else { "扫描原始数据目录" }}
                </button>
                <button
                    class="btn btn-sm btn-ghost"
                    type="button"
                    title="一键导入目录中所有未导入文件"
                    disabled=move || scanning.get()
                    on:click=move |_| on_import_all.run(())
                >
                    <FolderOpen size=13 />
                    "全部导入"
                </button>
                <span class="end mono" title=move || path.get()>
                    {move || path.get()}
                </span>
            </div>
        </section>
    }
}

#[component]
fn FileRow(
    file: ipc::RawFileInfo,
    selected_path: ReadSignal<Option<String>>,
    on_select: Callback<ipc::RawFileInfo>,
) -> impl IntoView {
    let file_path = file.file_path.clone();
    let is_selected = {
        let file_path = file_path.clone();
        move || selected_path.get().as_deref() == Some(file_path.as_str())
    };
    let title = format!(
        "{} · {} · {}",
        file.file_name,
        file_status_label(&file.status),
        format_file_size(file.file_size)
    );
    let meta = format!(
        "{} 行 · {}",
        file.row_count,
        format_file_size(file.file_size)
    );
    let dot_class = format!("import-file-dot {}", file_status_tone(&file.status));
    let file_for_click = file.clone();

    view! {
        <li>
            <button
                class="import-file"
                class:selected=is_selected
                type="button"
                title=title
                on:click=move |_| on_select.run(file_for_click.clone())
            >
                <span class="import-file-type">{file_extension_label(&file.file_name)}</span>
                <span class="import-file-name">{file.file_name.clone()}</span>
                <span class="import-file-meta">{meta}</span>
                <span class=dot_class title=file_status_label(&file.status)></span>
            </button>
        </li>
    }
}
