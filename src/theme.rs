//! 主题偏好：持久化到 localStorage 并切换 `html.dark`，token 覆盖见 app.css。

const KEY: &str = "forgefin_theme";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

pub fn is_dark() -> bool {
    storage()
        .and_then(|s| s.get_item(KEY).ok().flatten())
        .as_deref()
        == Some("dark")
}

pub fn apply() {
    if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
        if let Some(root) = doc.document_element() {
            let class_list = root.class_list();
            let _ = if is_dark() {
                class_list.add_1("dark")
            } else {
                class_list.remove_1("dark")
            };
        }
    }
}

pub fn init() {
    apply();
}

pub fn set_dark(dark: bool) {
    if let Some(storage) = storage() {
        let _ = storage.set_item(KEY, if dark { "dark" } else { "light" });
    }
    apply();
}
