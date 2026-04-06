use leptos::prelude::*;
use leptos_meta::*;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{window, HtmlElement};

mod components;
pub mod services;
pub mod state;

use crate::components::chat::chat_container::ChatContainer;
use crate::components::common::icon::Icon;
use crate::components::sidebar::conversation_list::ConversationList;
use crate::components::yaml::yaml_editor::YamlEditor;
use crate::components::settings::api_config::ApiConfig;
use crate::services::storage;
use crate::state::app_state::{ActiveView, AppState};

/// Apply DPI scaling as CSS variable --dpi-scale.
/// Replaces js/dpi-scale.js with pure Rust.
fn apply_dpi_scale() {
    let Some(win) = window() else { return };
    let Some(doc) = win.document() else { return };
    let Some(element) = doc.document_element() else { return };
    let Ok(html_element) = element.dyn_into::<HtmlElement>() else { return };

    let dpr = win.device_pixel_ratio().min(4.0);
    html_element.style().set_property("--dpi-scale", &format!("{dpr:.2}")).ok();

    // Watch for DPI changes (e.g., moving window between displays)
    let closure = Closure::<dyn Fn()>::new(move || {
        let Some(win) = window() else { return };
        let Some(doc) = win.document() else { return };
        let Some(element) = doc.document_element() else { return };
        let Ok(html_element) = element.dyn_into::<HtmlElement>() else { return };
        let dpr = win.device_pixel_ratio().min(4.0);
        html_element.style().set_property("--dpi-scale", &format!("{dpr:.2}")).ok();
    });

    // Use matchMedia to listen for resolution changes
    let dpr = win.device_pixel_ratio().min(4.0);
    if let Ok(Some(mq)) = win.match_media(&format!("(resolution: {dpr}dppx)")) {
        mq.set_onchange(Some(closure.as_ref().unchecked_ref()));
        // Leak the closure to keep it alive for the lifetime of the app
        closure.forget();
    }
}

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();

    // Apply DPI scaling on mount (replaces js/dpi-scale.js)
    apply_dpi_scale();

    let app_state = AppState::new();
    provide_context(app_state.clone());

    // Load persisted theme on startup
    let settings_for_theme = app_state.settings;
    leptos::task::spawn_local(async move {
        if let Some(theme) = storage::load_theme().await {
            settings_for_theme.update(|s| s.theme = theme);
        }
    });

    let active_view = app_state.active_view;
    let sidebar_open = app_state.sidebar_open;
    let settings = app_state.settings;

    let toggle_sidebar = move |_| {
        sidebar_open.update(|v| *v = !*v);
    };
    let close_sidebar = move |_| {
        sidebar_open.set(false);
    };

    view! {
        <Html attr:lang="en" attr:dir="ltr" attr:data-theme=move || settings.get().theme />
        <Title text="SRE DevOps Assistant" />
        <Meta charset="UTF-8" />
        <Meta name="viewport" content="width=device-width, initial-scale=1.0" />

        <div class="flex h-screen w-full relative overflow-hidden">
            // Backdrop — closes sidebar when tapping outside
            <Show when=move || sidebar_open.get()>
                <div
                    class="absolute inset-0 z-20 bg-black/30"
                    on:click=close_sidebar
                />
            </Show>

            // Sidebar overlay
            <div class={move || if sidebar_open.get() {
                "absolute top-0 left-0 h-full z-30 transition-all duration-200 w-56"
            } else {
                "absolute top-0 left-0 h-full z-30 transition-all duration-200 w-0 overflow-hidden"
            }}>
                <ConversationList />
            </div>

            // Main content — always full width
            <div class="flex flex-col flex-1 h-full min-w-0">
                <div class="flex items-center gap-2 px-3 h-12 border-b border-base-300 bg-base-100 shrink-0">
                    <button class="btn btn-ghost btn-sm btn-square" on:click=toggle_sidebar>
                        <Icon name="menu" size=16 />
                    </button>
                    <span class="font-semibold text-sm flex-1 truncate">"SRE DevOps Assistant"</span>
                </div>

                {move || match active_view.get() {
                    ActiveView::Chat => view! { <ChatContainer /> }.into_any(),
                    ActiveView::Settings => view! { <ApiConfig /> }.into_any(),
                    ActiveView::YamlValidator => view! { <YamlEditor /> }.into_any(),
                }}
            </div>
        </div>
    }
}
