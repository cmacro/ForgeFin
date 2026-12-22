use std::collections::BTreeMap;

use leptos::prelude::*;
use lucide_leptos::{Calendar, ChevronDown, ChevronUp};

#[derive(Clone)]
pub struct SearchField {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: FieldKind,
    pub width: Option<&'static str>,
}

#[derive(Clone)]
pub enum FieldKind {
    Text {
        placeholder: Option<&'static str>,
    },
    DateRange,
    Select {
        options: Vec<SelectOption>,
        placeholder: Option<&'static str>,
    },
}

#[derive(Clone)]
pub struct SelectOption {
    pub value: &'static str,
    pub label: &'static str,
}

#[component]
pub fn SearchForm(
    fields: Vec<SearchField>,
    #[prop(default = Callback::new(|_| {}))] on_search: Callback<BTreeMap<String, String>>,
    #[prop(default = Callback::new(|_| {}))] on_reset: Callback<()>,
    #[prop(default = false)] expandable: bool,
) -> impl IntoView {
    let (expanded, set_expanded) = signal(false);
    let (values, set_values) = signal(BTreeMap::<String, String>::new());

    let set_value = move |key: &'static str, value: String| {
        set_values.update(|map| {
            if value.is_empty() {
                map.remove(key);
            } else {
                map.insert(key.to_string(), value);
            }
        });
    };

    let visible_fields = move || {
        if !expandable || expanded.get() {
            fields.clone()
        } else {
            fields.iter().take(5).cloned().collect::<Vec<_>>()
        }
    };

    let on_search_click = move |_| on_search.run(values.get());
    let on_reset_click = move |_| {
        set_values.set(BTreeMap::new());
        on_reset.run(());
    };

    view! {
        <div class="card p-4 shadow-xs">
            <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-5 gap-3">
                <For each=move || visible_fields() key=|f| f.key let:field>
                    <div class="form-field" style=field.width.map(|w| format!("width: {w}"))>
                        <span class="form-label">{field.label}</span>
                        {match field.kind.clone() {
                            FieldKind::Text { placeholder } => {
                                let key = field.key;
                                view! {
                                    <input
                                        type="text"
                                        class="form-input"
                                        placeholder=placeholder.unwrap_or("")
                                        prop:value=move || values.get().get(key).cloned().unwrap_or_default()
                                        on:input=move |ev| set_value(key, event_target_value(&ev))
                                    />
                                }.into_any()
                            }
                            FieldKind::DateRange => {
                                let key_from = field.key;
                                let key_to = field.key;
                                view! {
                                    <div class="flex items-center gap-1">
                                        <input
                                            type="date"
                                            class="form-input flex-1"
                                            prop:value=move || values.get().get(format!("{key_from}_from").as_str()).cloned().unwrap_or_default()
                                            on:input=move |ev| set_value_static(&set_values, key_from, "from", event_target_value(&ev))
                                        />
                                        <span class="text-disabled">"~"</span>
                                        <input
                                            type="date"
                                            class="form-input flex-1"
                                            prop:value=move || values.get().get(format!("{key_to}_to").as_str()).cloned().unwrap_or_default()
                                            on:input=move |ev| set_value_static(&set_values, key_to, "to", event_target_value(&ev))
                                        />
                                        <span class="text-tertiary inline-flex items-center flex-shrink-0">
                                            <Calendar size=16 />
                                        </span>
                                    </div>
                                }.into_any()
                            }
                            FieldKind::Select { options, placeholder } => {
                                let key = field.key;
                                view! {
                                    <div class="relative">
                                        <select
                                            class="form-select w-full"
                                            on:change=move |ev| set_value(key, event_target_value(&ev))
                                        >
                                            <option value="">{placeholder.unwrap_or("")}</option>
                                            <For each=move || options.clone() key=|o| o.value let:opt>
                                                <option value=opt.value>{opt.label}</option>
                                            </For>
                                        </select>
                                    </div>
                                }.into_any()
                            }
                        }}
                    </div>
                </For>
            </div>
            <div class="search-form-actions">
                <Show when=move || expandable>
                    <button
                        class="search-form-toggle"
                        type="button"
                        on:click=move |_| set_expanded.update(|v| *v = !*v)
                    >
                        <span class="chevron" class=("rotated", expanded)>
                            <Show when=move || expanded.get() fallback=|| view! { <ChevronDown size=12 /> }>
                                <ChevronUp size=12 />
                            </Show>
                        </span>
                        {move || if expanded.get() { "收起" } else { "更多条件" }}
                    </button>
                </Show>
                <div class="search-form-btn-group">
                    <button class="btn btn-outline" type="button" on:click=on_reset_click>
                        "重置"
                    </button>
                    <button class="btn btn-primary" type="button" on:click=on_search_click>
                        "查询"
                    </button>
                </div>
            </div>
        </div>
    }
}

fn set_value_static(
    set_values: &WriteSignal<BTreeMap<String, String>>,
    key: &'static str,
    suffix: &'static str,
    value: String,
) {
    set_values.update(|map| {
        let composite = format!("{key}_{suffix}");
        if value.is_empty() {
            map.remove(&composite);
        } else {
            map.insert(composite, value);
        }
    });
}
