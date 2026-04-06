use leptos::prelude::*;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = getLucideIcon)]
    fn get_lucide_icon(name: &str, size: u32, class: &str) -> String;
}

/// Renders a Lucide icon by name (kebab-case, e.g. "arrow-left", "refresh-cw").
/// `size` defaults to 16px. `class` applies CSS classes to the SVG element.
#[component]
pub fn Icon(
    /// Lucide icon name in kebab-case (e.g. "arrow-left", "settings-2")
    name: &'static str,
    #[prop(default = 16u32)] size: u32,
    #[prop(default = "")] class: &'static str,
) -> impl IntoView {
    let svg = get_lucide_icon(name, size, class);
    view! { <span class="inline-flex items-center shrink-0" inner_html=svg /> }
}
