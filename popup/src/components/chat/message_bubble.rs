use std::sync::Arc;
use leptos::prelude::*;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use shared::models::conversation::{Message, MessageRole};
use crate::components::common::icon::Icon;
use crate::components::common::markdown_render::MarkdownContent;
use crate::services::chrome_bridge;

pub type FeedbackCallback = Arc<dyn Fn(String, bool) + Send + Sync>;

#[component]
pub fn MessageBubble(
    message: Message,
    #[prop(optional)] on_feedback: Option<FeedbackCallback>,
) -> impl IntoView {
    let is_user = message.role == MessageRole::User;
    let content = message.content.clone();
    let agent = message.agent.clone();
    let is_error = message.is_error;
    let msg_id = message.message_id.clone();
    let copy_content = message.content.clone();

    let (copied, set_copied) = signal(false);

    let bubble_class = if is_user { "chat chat-end" } else { "chat chat-start" };

    let bubble_content_class = if is_user {
        "chat-bubble chat-bubble-primary text-sm"
    } else if is_error {
        "chat-bubble chat-bubble-error text-sm"
    } else {
        "chat-bubble bg-base-200 text-base-content text-sm"
    };

    let on_copy = move |_| {
        let text = copy_content.clone();
        leptos::task::spawn_local(async move {
            if chrome_bridge::copy_to_clipboard(&text).await.is_ok() {
                set_copied.set(true);
                let cb = Closure::once(move || set_copied.set(false));
                if let Some(window) = web_sys::window() {
                    let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(
                        cb.as_ref().unchecked_ref(),
                        2000,
                    );
                }
                cb.forget();
            }
        });
    };

    view! {
        <div class=bubble_class>
            {agent.map(|a| view! {
                <div class="chat-header">
                    <span class="badge badge-primary badge-sm font-mono">{a}</span>
                </div>
            })}
            <div class=bubble_content_class>
                {if is_user {
                    view! { <p>{content}</p> }.into_any()
                } else {
                    view! { <MarkdownContent content=content /> }.into_any()
                }}
            </div>
            // Bottom row: copy + feedback buttons for assistant messages
            {if !is_user {
                let callback_up = on_feedback.clone();
                let callback_down = on_feedback.clone();
                let msg_id_up = msg_id.clone();
                let msg_id_down = msg_id.clone();
                view! {
                    <div class="flex items-center gap-1 mt-1 opacity-40 hover:opacity-100 transition-opacity">
                        // Copy button
                        <button
                            class="btn btn-ghost btn-xs px-1 min-h-0 h-5 gap-1"
                            on:click=on_copy
                            title="Copy to clipboard"
                        >
                            {move || if copied.get() {
                                view! {
                                    <Icon name="check" size=12 class="text-success" />
                                    <span class="text-success text-xs">"Copied!"</span>
                                }.into_any()
                            } else {
                                view! { <Icon name="copy" size=12 /> }.into_any()
                            }}
                        </button>
                        // Feedback buttons (only for non-error messages)
                        {if !is_error && on_feedback.is_some() {
                            view! {
                                <div class="w-px h-3 bg-base-content/20" />
                                <button
                                    class="btn btn-ghost btn-xs px-1 min-h-0 h-5"
                                    on:click=move |_| callback_up.as_ref().unwrap()(msg_id_up.clone(), true)
                                    title="Good response"
                                >
                                    <Icon name="thumbs-up" size=12 />
                                </button>
                                <button
                                    class="btn btn-ghost btn-xs px-1 min-h-0 h-5"
                                    on:click=move |_| callback_down.as_ref().unwrap()(msg_id_down.clone(), false)
                                    title="Bad response"
                                >
                                    <Icon name="thumbs-down" size=12 />
                                </button>
                            }.into_any()
                        } else {
                            ().into_any()
                        }}
                    </div>
                }.into_any()
            } else {
                ().into_any()
            }}
        </div>
    }
}
