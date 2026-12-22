use leptos::prelude::*;
use lucide_leptos::TriangleAlert;

use crate::components::layout::modal::Modal;

/// 统一二次确认弹窗：破坏性 / 状态变更操作必须经此确认。
/// `require_reason=true` 时强制填写原因（作废、忽略差异等场景）。
#[component]
pub fn ConfirmModal(
    open: ReadSignal<bool>,
    title: &'static str,
    message: Signal<String>,
    #[prop(default = false)] require_reason: bool,
    #[prop(default = "确认")] confirm_label: &'static str,
    #[prop(default = true)] danger: bool,
    on_cancel: Callback<()>,
    on_confirm: Callback<Option<String>>,
) -> impl IntoView {
    let (reason, set_reason) = signal(String::new());

    Effect::new(move |_| {
        if open.get() {
            set_reason.set(String::new());
        }
    });

    let reason_missing = move || require_reason && reason.get().trim().is_empty();
    let close = move |_| on_cancel.run(());

    view! {
        <Modal open=open title=title size=Some("sm") on_close=Callback::new(close)>
            <div class="modal-form">
                <div class="flex items-start gap-3">
                    <span class=if danger { "text-danger" } else { "text-warning" }>
                        <TriangleAlert size=18 />
                    </span>
                    <p class="text-13 text-primary" style="margin:0;line-height:1.6;">
                        {move || message.get()}
                    </p>
                </div>
                <Show when=move || require_reason>
                    <div class="form-field">
                        <label class="form-label required">"操作原因"</label>
                        <textarea
                            class="form-textarea"
                            rows="2"
                            placeholder="请填写原因（将写入审计日志）"
                            prop:value=reason
                            on:input=move |ev| set_reason.set(event_target_value(&ev))
                        ></textarea>
                    </div>
                </Show>
            </div>
            <div class="modal-footer">
                <button class="btn btn-outline" type="button" on:click=move |_| on_cancel.run(())>
                    "取消"
                </button>
                <button
                    class=if danger { "btn btn-primary" } else { "btn btn-primary" }
                    type="button"
                    disabled=reason_missing
                    on:click=move |_| {
                        let value = reason.get().trim().to_string();
                        on_confirm.run(if value.is_empty() { None } else { Some(value) });
                    }
                >
                    {confirm_label}
                </button>
            </div>
        </Modal>
    }
}
