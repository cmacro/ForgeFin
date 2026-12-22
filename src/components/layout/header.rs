use leptos::prelude::*;
use lucide_leptos::{LogOut, Menu, Moon, Sun};

use crate::auth::Session;
use crate::nav::NavState;
use crate::theme;

#[component]
pub fn Header(nav: NavState) -> impl IntoView {
    let title = move || nav.active.get().title();
    let group = move || nav.active.get().group();
    let user = Session::user();
    let company_id = Session::company_id();
    let available = Session::available_companies();
    let company_name = move || {
        let cid = company_id.get();
        available
            .get()
            .iter()
            .find(|c| Some(c.id.clone()) == cid)
            .map(|c| c.name.clone())
            .unwrap_or_default()
    };
    let display_name = move || {
        user.get()
            .map(|u| u.display_name)
            .unwrap_or_else(|| "未登录".to_string())
    };
    let dept = move || {
        user.get()
            .and_then(|u| u.department)
            .unwrap_or_else(|| "".to_string())
    };

    let (dark, set_dark) = signal(theme::is_dark());
    let toggle_theme = move |_| {
        let next = !dark.get_untracked();
        set_dark.set(next);
        theme::set_dark(next);
    };

    view! {
        <header class="app-header">
            <div class="app-header-left">
                <button
                    class="header-action"
                    type="button"
                    on:click=move |_| nav.toggle_collapse()
                    aria-label="折叠菜单"
                    title="折叠菜单"
                >
                    <Menu size=18 />
                </button>
                <div class="flex items-baseline gap-1">
                    <Show when=move || group() != title()>
                        <span class="text-12 text-tertiary">{group}</span>
                        <span class="text-12 text-tertiary">"/"</span>
                    </Show>
                    <div class="page-title" title=move || nav.active.get().subtitle()>{title}</div>
                </div>
            </div>
            <div class="app-header-right">
                <Show when=move || !company_name().is_empty()>
                    <div class="text-13 text-tertiary px-2">{company_name}</div>
                </Show>
                <button
                    class="header-action"
                    type="button"
                    on:click=toggle_theme
                    title=move || if dark.get() { "切换到浅色主题" } else { "切换到深色主题" }
                    aria-label=move || if dark.get() { "切换到浅色主题" } else { "切换到深色主题" }
                >
                    <Show when=move || dark.get() fallback=|| view! { <Moon size=18 /> }>
                        <Sun size=18 />
                    </Show>
                </button>
                <div class="w-px h-6 bg-border"></div>
                <div class="user-profile">
                    <span class="header-avatar">
                        {move || display_name().chars().next().unwrap_or('?').to_string()}
                    </span>
                    <div class="user-profile-info">
                        <div class="name">{display_name}</div>
                        <div class="dept">{dept}</div>
                    </div>
                </div>
                <button
                    class="header-action"
                    type="button"
                    title="退出登录"
                    aria-label="退出登录"
                    on:click=move |_| {
                        leptos::task::spawn_local(async move {
                            let _ = Session::logout().await;
                        });
                    }
                >
                    <LogOut size=18 />
                </button>
            </div>
        </header>
    }
}
