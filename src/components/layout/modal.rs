use leptos::prelude::*;
use lucide_leptos::X;

/// 通用模态对话框。
///
/// 支持 `Esc` 关闭、进入时自动聚焦，并带 `role="dialog"` / `aria-modal` 语义。
#[component]
pub fn Modal(
    open: ReadSignal<bool>,
    title: &'static str,
    #[prop(default = None)] size: Option<&'static str>,
    on_close: Callback<()>,
    children: ChildrenFn,
) -> impl IntoView {
    let size_class = match size {
        Some("sm") => "modal modal-sm",
        Some("lg") => "modal modal-lg",
        _ => "modal",
    };
    let overlay_ref = NodeRef::<leptos::html::Div>::new();

    Effect::new(move |_| {
        if open.get() {
            if let Some(el) = overlay_ref.get() {
                let _ = el.focus();
            }
        }
    });

    let on_keydown = move |ev: leptos::ev::KeyboardEvent| {
        if ev.key() == "Escape" {
            ev.prevent_default();
            on_close.run(());
        }
    };

    view! {
        <Show when=move || open.get()>
            <div
                class="modal-overlay"
                node_ref=overlay_ref
                tabindex="-1"
                role="dialog"
                aria-modal="true"
                aria-label=title
                on:click=move |_| on_close.run(())
                on:keydown=on_keydown
            >
                <div class=size_class on:click=move |ev| ev.stop_propagation()>
                    <div class="modal-header">
                        <span class="modal-title">{title}</span>
                        <button
                            class="modal-close"
                            type="button"
                            on:click=move |_| on_close.run(())
                            aria-label="关闭"
                        >
                            <X size=16 />
                        </button>
                    </div>
                    <div class="modal-body">
                        {children()}
                    </div>
                </div>
            </div>
        </Show>
    }
}
