use std::collections::BTreeMap;

use leptos::prelude::*;

use crate::components::source::raw_record_table::{
    default_columns, RawRecordFilterState, RawRecordTableBody, RawRecordToolbar,
};
use crate::components::source::record_detail::RecordDetail;
use crate::components::table::pagination::Pagination;
use crate::ipc::{self, ColumnPrefs, RawRecordFilter, RawRecordPage};

const SOURCE_TYPE: &str = "chat_record";

#[component]
pub fn ChatRecords() -> impl IntoView {
    let (selected_id, set_selected_id) = signal(Option::<i64>::None);
    let (page, set_page) = signal(1i32);

    let initial = LocalResource::new(move || async move {
        let current_page = page.get();
        let records = ipc::list_raw_records(&RawRecordFilter {
            source_type: Some(SOURCE_TYPE.to_string()),
            batch_id: None,
            page: current_page,
            page_size: 50,
        })
        .await;
        let prefs = ipc::get_column_prefs(SOURCE_TYPE.to_string())
            .await
            .unwrap_or_else(|_| ColumnPrefs {
                source_type: SOURCE_TYPE.to_string(),
                columns: default_columns(),
            });
        (records, prefs)
    });

    let detail = LocalResource::new(move || {
        let id = selected_id.get();
        async move {
            match id {
                Some(id) => ipc::get_raw_record(id).await.unwrap_or(None),
                None => None,
            }
        }
    });

    view! {
        <div class="page-content">
            <Suspense fallback=|| view! { <div class="text-tertiary p-4">"加载中…"</div> }>
                {move || Suspend::new(async move {
                    let (records_res, prefs) = initial.await;
                    match records_res {
                        Ok(p) => {
                            let state = build_state(&p, prefs);
                            view! {
                                <div class="page-toolbar">
                                    <RawRecordToolbar state=state.clone() />
                                </div>
                                <div class="page-grid-detail">
                                    <RawRecordTableBody
                                        state=state
                                        selected_id=selected_id
                                        set_selected_id=set_selected_id
                                    />
                                    <div class="detail-panel-responsive">
                                        <RecordDetail detail=detail />
                                    </div>
                                </div>
                                <div class="page-status-bar">
                                    <Pagination
                                        total=p.total
                                        current=p.page
                                        page_size=p.page_size
                                        on_page_change=Callback::new(move |n| set_page.set(n))
                                        on_page_size_change=Callback::new(move |_| set_page.set(1))
                                    />
                                </div>
                            }
                                .into_any()
                        }
                        Err(_e) => view! {
                            <div class="empty-state">
                                <p class="empty-state-desc">"暂无聊天记录数据，请在「原始凭证 > 导入中心」中导入。"</p>
                            </div>
                        }
                            .into_any(),
                    }
                })}
            </Suspense>
        </div>
    }
}

fn build_state(p: &RawRecordPage, prefs: ColumnPrefs) -> RawRecordFilterState {
    let source_type = SOURCE_TYPE.to_string();
    let on_change = Callback::new(move |cols: BTreeMap<String, bool>| {
        let st = source_type.clone();
        leptos::task::spawn_local(async move {
            if let Err(e) = ipc::save_column_prefs(st, cols).await {
                web_sys::console::warn_1(&format!("保存列显示偏好失败: {e}").into());
            }
        });
    });
    RawRecordFilterState::with_columns(&p.items, SOURCE_TYPE, prefs.columns, Some(on_change))
}
