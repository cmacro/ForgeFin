use leptos::prelude::*;
use lucide_leptos::{TriangleAlert, X};

use crate::components::source::labels::batch_no;
use crate::ipc::ImportBatch;

/// 导入中心「③ 余额连续性校验」提示条。
///
/// 余额衔接不上属警告级别:**仅提示,不阻断导入**(DESIGN.md §8.1)。
/// 文案由后端 `balance_check_warning` 提供,这里只补批次与文件上下文。
#[component]
pub fn BalanceCheckBanner(
    warning: ReadSignal<Option<String>>,
    batch: ReadSignal<Option<ImportBatch>>,
    on_dismiss: Callback<()>,
) -> impl IntoView {
    view! {
        <Show when=move || warning.get().is_some()>
            <section class="balance-check">
                <span class="balance-check-icon"><TriangleAlert size=17 /></span>
                <div class="balance-check-body">
                    <div class="balance-check-title">
                        <span class="import-panel-idx">"3"</span>
                        <strong>"余额连续性校验"</strong>
                        <span class="tag tag-pending">"需确认"</span>
                    </div>
                    <p class="balance-check-text">
                        {move || warning.get().unwrap_or_default()}
                        {move || {
                            batch
                                .get()
                                .map(|b| {
                                    view! {
                                        <span>
                                            "　批次 "
                                            <b class="mono">{batch_no(&b)}</b>
                                            " · 文件 "
                                            <b class="mono">{b.file_name}</b>
                                        </span>
                                    }
                                })
                        }}
                    </p>
                </div>
                <div class="balance-check-actions">
                    <span class="hint">"仅提示，不阻断导入"</span>
                    <button
                        class="btn btn-sm"
                        type="button"
                        title="关闭提示"
                        on:click=move |_| on_dismiss.run(())
                    >
                        <X size=13 />
                        "稍后确认"
                    </button>
                </div>
            </section>
        </Show>
    }
}
