use leptos::prelude::*;
use lucide_leptos::Check;

const STEPS: [&str; 4] = ["选择文件", "列映射", "校验", "入库结果"];

/// 导入中心步骤条。
///
/// `step` 为当前进行到第几步(1–4),已完成步骤显示对勾;
/// 右侧依次展示批次号、文件名、总行数,末尾是页面主操作区。
#[component]
pub fn ImportStepper(
    #[prop(into)] step: Signal<u8>,
    #[prop(into, default = Signal::derive(|| String::new()))] batch_no: Signal<String>,
    #[prop(into, default = Signal::derive(|| String::new()))] file_name: Signal<String>,
    #[prop(into, default = Signal::derive(|| 0i32))] total_rows: Signal<i32>,
    children: ChildrenFn,
) -> impl IntoView {
    let mut nodes = Vec::new();
    for (idx, label) in STEPS.iter().enumerate() {
        let no = idx as u8 + 1;
        let done = move || step.get() > no;
        let active = move || step.get() == no;
        nodes.push(
            view! {
                <li class="step" class:done=done class:active=active>
                    <span class="step-no">
                        <Show when=done fallback=move || view! { {no} }>
                            <Check size=10 />
                        </Show>
                    </span>
                    {*label}
                </li>
            }
            .into_any(),
        );
        if idx + 1 < STEPS.len() {
            let line_done = move || step.get() > no;
            nodes.push(
                view! { <li class="step-line" class:done=line_done aria-hidden="true"></li> }
                    .into_any(),
            );
        }
    }

    view! {
        <div class="import-flow">
            <ol class="stepper" aria-label="导入进度">
                {nodes}
            </ol>
            <div class="import-flow-meta">
                <Show when=move || !batch_no.get().is_empty()>
                    <span>"批次 "<b class="mono">{move || batch_no.get()}</b></span>
                    <span class="sep"></span>
                </Show>
                <Show when=move || !file_name.get().is_empty()>
                    <span>"文件 "<b class="mono">{move || file_name.get()}</b></span>
                    <span class="sep"></span>
                </Show>
                <Show when=move || { total_rows.get() > 0 }>
                    <span>"总行数 "<b class="mono">{move || total_rows.get()}</b></span>
                </Show>
            </div>
            <div class="import-flow-actions">{children()}</div>
        </div>
    }
}
