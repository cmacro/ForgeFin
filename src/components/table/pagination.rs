use leptos::prelude::*;

#[component]
pub fn Pagination(
    total: i32,
    current: i32,
    page_size: i32,
    #[prop(default = Callback::new(|_| {}))] on_page_change: Callback<i32>,
    #[prop(default = Callback::new(|_| {}))] on_page_size_change: Callback<i32>,
) -> impl IntoView {
    let pages = ((total.max(0) + page_size.max(1) - 1) / page_size.max(1)).max(1);
    let visible: Vec<i32> = if pages <= 7 {
        (1..=pages).collect()
    } else {
        let mut v = vec![1, 2, 3, 4, 5];
        if current > 3 && current < pages - 2 {
            v = vec![current - 1, current, current + 1];
        }
        let mut result = v.clone();
        if result.last().copied().unwrap_or(0) < pages - 1 {
            result.push(-1);
        }
        result.push(pages);
        result.dedup();
        result
    };

    let size_change = move |ev: leptos::ev::Event| {
        if let Ok(size) = event_target_value(&ev).parse::<i32>() {
            on_page_size_change.run(size);
        }
    };

    view! {
        <div class="pagination">
            <span>{format!("共 {} 条", total)}</span>
            <div class="pagination-controls">
                <select class="pagination-select" on:change=size_change>
                    {[20, 50, 100].into_iter().map(|size| {
                        let label = format!("{size}条/页");
                        view! {
                            <option value=size.to_string() selected=move || page_size == size>
                                {label}
                            </option>
                        }
                    }).collect::<Vec<_>>()}
                </select>
                <button
                    class="pagination-btn"
                    type="button"
                    disabled=current <= 1
                    on:click=move |_| {
                        if current > 1 {
                            on_page_change.run(current - 1);
                        }
                    }
                >
                    <span class="block leading-none">"‹"</span>
                </button>
                <For each=move || visible.clone() key=|p| *p let:p>
                    {if p == -1 {
                        view! { <span class="pagination-ellipsis">"..."</span> }.into_any()
                    } else if p == current {
                        view! {
                            <button class="pagination-btn pagination-btn-active" type="button">
                                {p}
                            </button>
                        }.into_any()
                    } else {
                        view! {
                            <button
                                class="pagination-btn"
                                type="button"
                                on:click=move |_| on_page_change.run(p)
                            >
                                {p}
                            </button>
                        }.into_any()
                    }}
                </For>
                <button
                    class="pagination-btn"
                    type="button"
                    disabled=current >= pages
                    on:click=move |_| {
                        if current < pages {
                            on_page_change.run(current + 1);
                        }
                    }
                >
                    <span class="block leading-none">"›"</span>
                </button>
                <span class="pagination-jump">
                    {format!("第 {} / {} 页", current, pages)}
                </span>
            </div>
        </div>
    }
}
