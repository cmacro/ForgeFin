use leptos::prelude::*;
use lucide_leptos::RefreshCw;

use crate::components::source::labels::{batch_no, source_type_label};
use crate::ipc::ImportBatch;

/// 导入中心「批次历史」面板。
///
/// 批次历史**一次性完整展示、不分页**(DESIGN.md §6「分页」)。
/// 原始批次只读:行内只提供「查看列映射」,不提供删除或改写入口。
#[component]
pub fn ImportBatchHistory(
    batches: ReadSignal<Vec<ImportBatch>>,
    loading: ReadSignal<bool>,
    on_view: Callback<ImportBatch>,
    on_refresh: Callback<()>,
) -> impl IntoView {
    let (source_filter, set_source_filter) = signal(String::new());

    let filtered = Signal::derive(move || {
        let filter = source_filter.get();
        batches
            .get()
            .into_iter()
            .filter(|b| filter.is_empty() || b.source_type == filter)
            .collect::<Vec<_>>()
    });

    let totals = Signal::derive(move || {
        let list = filtered.get();
        let success: i64 = list.iter().map(|b| b.row_count as i64).sum();
        let failed: i64 = list.iter().map(|b| b.failed_count as i64).sum();
        let latest = list
            .first()
            .map(|b| b.imported_at.clone())
            .unwrap_or_default();
        (list.len(), success, failed, latest)
    });

    view! {
        <section class="import-panel import-hist">
            <div class="import-panel-head">
                <div class="import-panel-title">
                    "导入批次历史"
                    <span class="tag tag-draft">{move || format!("{} 个批次", filtered.get().len())}</span>
                </div>
                <div class="import-panel-meta">
                    <span>"按导入时间倒序"</span>
                    <select
                        class="mini-select"
                        aria-label="按来源类型筛选"
                        on:change=move |ev| set_source_filter.set(event_target_value(&ev))
                    >
                        <option value="">"全部来源"</option>
                        <option value="bank_flow">"银行流水"</option>
                        <option value="order_flow">"订单流水"</option>
                        <option value="pos_flow">"POS流水"</option>
                    </select>
                    <button
                        class="btn btn-sm btn-ghost"
                        type="button"
                        title="刷新批次历史"
                        aria-label="刷新批次历史"
                        disabled=move || loading.get()
                        on:click=move |_| on_refresh.run(())
                    >
                        <RefreshCw size=13 />
                    </button>
                </div>
            </div>

            <div class="import-hist-scroll scrollbar-thin">
                <Show
                    when=move || !filtered.get().is_empty()
                    fallback=move || {
                        view! {
                            <div class="import-map-empty">
                                <span>
                                    {move || {
                                        if loading.get() {
                                            "正在加载批次历史…".to_string()
                                        } else {
                                            "暂无导入批次".to_string()
                                        }
                                    }}
                                </span>
                                <span class="text-12">"导入第一个原始文件后，这里显示批次、行数与失败条数"</span>
                            </div>
                        }
                    }
                >
                    <div class="data-table data-table-flush">
                        <table>
                            <thead>
                                <tr>
                                    <th style="width:214px">"批次号"</th>
                                    <th style="width:92px">"来源类型"</th>
                                    <th>"文件名"</th>
                                    <th class="data-table-num" style="width:78px">"总行数"</th>
                                    <th class="data-table-num" style="width:66px">"成功"</th>
                                    <th class="data-table-num" style="width:66px">"失败"</th>
                                    <th style="width:172px">"导入时间"</th>
                                    <th style="width:132px">"操作"</th>
                                </tr>
                            </thead>
                            <tbody>
                                <For each=move || filtered.get() key=|b| b.id let:batch>
                                    <BatchRow batch=batch on_view=on_view />
                                </For>
                            </tbody>
                        </table>
                    </div>
                </Show>
            </div>

            <div class="import-panel-foot">
                <span class="footer-total">
                    "共 "
                    <b>{move || totals.get().0}</b>
                    " 个批次 · 成功写入 "
                    <b>{move || totals.get().1}</b>
                    " 行 · 失败 "
                    <b>{move || totals.get().2}</b>
                    " 行 · 最近导入 "
                    {move || {
                        let latest = totals.get().3;
                        if latest.is_empty() { "—".to_string() } else { latest }
                    }}
                </span>
                <span class="end">"一次性完整展示 · 不分页"</span>
            </div>
        </section>
    }
}

#[component]
fn BatchRow(batch: ImportBatch, on_view: Callback<ImportBatch>) -> impl IntoView {
    let failed = batch.failed_count;
    let row_class = if failed > 0 { "row-danger" } else { "" };
    let status_tag = if failed > 0 {
        view! { <span class="tag tag-danger">"导入失败"</span> }.into_any()
    } else {
        view! { <span class="tag tag-success">"已导入"</span> }.into_any()
    };
    let file_for_click = batch.clone();

    view! {
        <tr class=row_class>
            <td>
                <span class="batch-no">{batch_no(&batch)}</span>
                " "
                {status_tag}
            </td>
            <td class="hist-src">{source_type_label(&batch.source_type)}</td>
            <td class="hist-file" title=batch.file_name.clone()>{batch.file_name.clone()}</td>
            <td class="data-table-num">{batch.row_count}</td>
            <td class="data-table-num">{batch.row_count - failed}</td>
            <td class="data-table-num" class:text-danger=move || { failed > 0 }>
                {failed}
            </td>
            <td class="mono text-tertiary hist-time">{batch.imported_at.clone()}</td>
            <td>
                <div class="ops">
                    <button
                        class="ops-link"
                        type="button"
                        on:click=move |_| on_view.run(file_for_click.clone())
                    >
                        "查看列映射"
                    </button>
                </div>
            </td>
        </tr>
    }
}
