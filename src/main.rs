#![recursion_limit = "512"]

mod app;
mod auth;
mod components;
mod format;
mod ipc;
mod nav;
mod pages;
mod theme;

use crate::app::App;
use leptos::prelude::*;

fn main() {
    console_error_panic_hook::set_once();
    theme::init();
    mount_to_body(|| {
        view! {
            <App/>
        }
    })
}
