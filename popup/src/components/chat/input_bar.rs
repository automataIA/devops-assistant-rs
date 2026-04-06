use leptos::prelude::*;
use web_sys::HtmlTextAreaElement;
use wasm_bindgen::JsCast;
use crate::components::common::icon::Icon;

#[component]
pub fn InputBar(
    on_send: impl Fn(String) + 'static + Clone,
    #[prop(into)] disabled: Signal<bool>,
    #[prop(optional)] textarea_ref: NodeRef<leptos::html::Textarea>,
) -> impl IntoView {
    let (input_value, set_input_value) = signal(String::new());
    // Use provided ref or create a new one
    let textarea_ref = if textarea_ref.get().is_none() {
        NodeRef::<leptos::html::Textarea>::new()
    } else {
        textarea_ref
    };

    // Shared submit logic extracted to avoid duplication between click and keydown handlers.
    let do_submit = {
        let on_send = on_send.clone();
        move |value: String| {
            let trimmed = value.trim().to_string();
            if !trimmed.is_empty() {
                on_send(trimmed);
                set_input_value.set(String::new());
                if let Some(el) = textarea_ref.get() {
                    let el: &HtmlTextAreaElement = el.as_ref();
                    el.set_attribute("style", "height: auto").ok();
                }
            }
        }
    };

    let do_submit_click = do_submit.clone();
    let handle_click = move |_: web_sys::MouseEvent| {
        do_submit_click(input_value.get());
    };

    let on_keydown = move |ev: web_sys::KeyboardEvent| {
        if ev.key() == "Enter" && !ev.shift_key() {
            ev.prevent_default();
            do_submit(input_value.get());
        }
    };

    let on_input = move |ev: web_sys::Event| {
        if let Some(target) = ev.target()
            && let Ok(textarea) = target.dyn_into::<HtmlTextAreaElement>()
        {
            set_input_value.set(textarea.value());
            textarea.set_attribute("style", "height: auto").ok();
            let scroll_height = textarea.scroll_height();
            textarea
                .set_attribute("style", &format!("height: {}px", scroll_height.min(200)))
                .ok();
        }
    };

    view! {
        <div class="flex gap-2 p-3 border-t border-base-300 bg-base-100 items-end shrink-0">
            <textarea
                node_ref=textarea_ref
                class="textarea textarea-bordered flex-1 min-w-0 resize-none text-sm leading-snug max-h-48"
                placeholder="Type a message... (/validate to validate YAML from the page)"
                prop:value=input_value
                on:input=on_input
                on:keydown=on_keydown
                prop:disabled=move || disabled.get()
                rows="1"
            />
            <button
                class="btn btn-primary btn-sm shrink-0"
                on:click=handle_click
                disabled=move || disabled.get() || input_value.get().trim().is_empty()
            >
                <Icon name="send" size=14 />
            </button>
        </div>
    }
}
