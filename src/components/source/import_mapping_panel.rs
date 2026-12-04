use leptos::prelude::*;
use lucide_leptos::TriangleAlert;

use crate::components::source::labels::source_type_label;
use crate::ipc;

/// 导入中心「② 列映射预览」面板。
///
/// 展示原始表头与样本值,以及识别到的目标字段与结果。
/// 缺列只在面板底部提示,**不阻断导入**(DESIGN.md §8.1)。
#[component]
pub fn ImportMappingPanel(
    preview: ReadSignal<Option<ipc::RawFilePreview>>,
    loading: ReadSignal<bool>,
    error: ReadSignal<Option<String>>,
) -> impl IntoView {
    let mapped_count = move || {
        preview
            .get()
            .map(|p| p.columns.iter().filter(|c| c.matched).count())
            .unwrap_or(0)
    };
    let total_columns = move || preview.get().map(|p| p.columns.len()).unwrap_or(0);
    let missing_count = move || {
        preview
            .get()
            .map(|p| p.columns.iter().filter(|c| !c.matched).count())
            .unwrap_or(0)
    };

    view! {
        <section class="import-panel">
            <div class="import-panel-head">
                <div class="import-panel-title">
                    <span class="import-panel-idx">"2"</span>
                    "列映射预览"
                </div>
                <div class="import-panel-meta">
                    {move || {
                        match preview.get() {
                            Some(_) => format!(
                                "{} 列 · {} 已映射 · {} 未匹配",
                                total_columns(),
                                mapped_count(),
                                missing_count()
                            ),
                            None => "选择文件后自动识别".to_string(),
                        }
                    }}
                </div>
            </div>

            <Show
                when=move || preview.get().is_some()
                fallback=move || {
                    view! {
                        <div class="import-map-empty">
                            <Show when=move || loading.get()>
                                <span>"正在解析表头与样本值…"</span>
                            </Show>
                            <Show when=move || error.get().is_some()>
                                <span class="text-12 text-danger">
                                    {move || error.get().unwrap_or_default()}
                                </span>
                            </Show>
                            <span class="text-12">"从左侧选择一个文件，自动识别列映射"</span>
                        </div>
                    }
                }
            >
                {move || {
                    preview
                        .get()
                        .map(|p| {
                            let source_label = source_type_label(&p.source_type);
                            let columns = p.columns.clone();
                            let missing = p.missing_columns.clone();
                            let has_missing = !missing.is_empty();
                            view! {
                                <div class="import-map-scroll">
                                    <table class="map-table">
                                        <thead>
                                            <tr>
                                                <th style="width:116px">"原始表头"</th>
                                                <th>"样本值"</th>
                                                <th style="width:20px"></th>
                                                <th style="width:170px">"识别目标字段"</th>
                                                <th style="width:86px">"识别结果"</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {columns
                                                .into_iter()
                                                .map(|column| {
                                                    let row_class = if column.matched { "" } else { "miss-row" };
                                                    let samples = if column.samples.is_empty() {
                                                        "—".to_string()
                                                    } else {
                                                        column.samples.join(" / ")
                                                    };
                                                    view! {
                                                        <tr class=row_class>
                                                            <td class="map-raw">
                                                                {column.raw_header.clone().unwrap_or_else(|| "—".to_string())}
                                                            </td>
                                                            <td class="map-val" title=samples.clone()>{samples.clone()}</td>
                                                            <td class="map-arrow">"→"</td>
                                                            <td class="map-target">
                                                                {column.target.clone()}
                                                                <em class="map-kind">{column.kind.clone()}</em>
                                                            </td>
                                                            <td>
                                                                {if column.matched {
                                                                    view! { <span class="tag tag-success">"已识别"</span> }.into_any()
                                                                } else {
                                                                    view! { <span class="tag tag-danger">"未识别"</span> }.into_any()
                                                                }}
                                                            </td>
                                                        </tr>
                                                    }
                                                })
                                                .collect::<Vec<_>>()}
                                        </tbody>
                                    </table>
                                </div>

                                <Show when=move || has_missing>
                                    <div class="map-note">
                                        <TriangleAlert size=13 color="var(--color-warning)" />
                                        {format!(
                                            "缺少关键列「{}」：缺列不阻断导入，相关校验将自动跳过，历史数据仍可回溯。来源类型：{}。",
                                            missing.join("」「"),
                                            source_label,
                                        )}
                                        <span class="tag tag-pending">"不阻断导入"</span>
                                    </div>
                                </Show>
                            }
                                .into_any()
                        })
                }}
            </Show>
        </section>
    }
}
