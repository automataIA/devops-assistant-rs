use std::sync::Arc;
use leptos::prelude::*;
use shared::models::conversation::{Feedback, FeedbackRating, Message, MessageRole};
use shared::llm::types::ChatMessage;
use crate::components::common::icon::Icon;
use crate::components::common::markdown_render::MarkdownContent;
use crate::state::app_state::AppState;
use crate::components::chat::message_bubble::{FeedbackCallback, MessageBubble};
use crate::components::chat::input_bar::InputBar;
use crate::components::chat::typing_indicator::TypingIndicator;
use crate::services::llm_client::LlmClient;
use crate::services::supervisor::{self, AgentRoute};
use crate::services::storage;

#[component]
pub fn ChatContainer() -> impl IntoView {
    let state = expect_context::<AppState>();
    let messages = state.messages;
    let is_loading = state.is_loading;
    let streaming_content = state.streaming_content;
    let textarea_ref = NodeRef::<leptos::html::Textarea>::new();

    let on_send = move |text: String| {
        let user_msg = Message {
            message_id: uuid::Uuid::new_v4().to_string(),
            conversation_id: state
                .current_conversation_id
                .get()
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
            role: MessageRole::User,
            content: text.clone(),
            agent: None,
            sources: vec![],
            is_error: false,
            created_at: js_sys::Date::new_0().to_iso_string().as_string().unwrap_or_default(),
        };
        messages.update(|msgs| msgs.push(user_msg));
        is_loading.set(true);

        let settings = state.settings.get();
        let history: Vec<ChatMessage> = messages
            .get()
            .iter()
            .map(|m| ChatMessage {
                role: match m.role {
                    MessageRole::User => "user".to_string(),
                    MessageRole::Assistant => "assistant".to_string(),
                    MessageRole::System => "system".to_string(),
                },
                content: m.content.clone(),
            })
            .collect();

        let route = supervisor::route_message(&text);

        leptos::task::spawn_local(async move {
            let client = LlmClient::new(settings.llm_config);

            let result: Result<(String, String), String> = match route {
                AgentRoute::General => {
                    // Streaming path: accumulate chunks into streaming_content signal,
                    // then move the full text into messages when done.
                    let llm_messages = supervisor::build_general_messages(&text, &history);
                    let result = client
                        .stream_chat(&llm_messages, move |chunk| {
                            streaming_content.update(|s| s.push_str(&chunk));
                        })
                        .await;
                    match result {
                        Ok(full_text) => {
                            streaming_content.set(String::new());
                            Ok((full_text, "Supervisor".to_string()))
                        }
                        Err(e) => {
                            streaming_content.set(String::new());
                            Err(e)
                        }
                    }
                }
                AgentRoute::ConfigValidator => {
                    // Non-streaming: config validation involves multiple LLM round-trips
                    // for repair, so streaming the individual steps isn't meaningful.
                    supervisor::process_message(&client, &text, &history).await
                }
            };

            match result {
                Ok((response, agent_name)) => {
                    let assistant_msg = Message {
                        message_id: uuid::Uuid::new_v4().to_string(),
                        conversation_id: state.current_conversation_id.get().unwrap_or_default(),
                        role: MessageRole::Assistant,
                        content: response,
                        agent: Some(agent_name),
                        sources: vec![],
                        is_error: false,
                        created_at: js_sys::Date::new_0().to_iso_string().as_string().unwrap_or_default(),
                    };
                    messages.update(|msgs| msgs.push(assistant_msg));
                }
                Err(e) => {
                    let content = if e.contains("HTTP 403") {
                        format!("**Error:** {e}\n\n**Hint (Ollama):** restart with `OLLAMA_ORIGINS=chrome-extension://* ollama serve`")
                    } else {
                        format!("**Error:** {e}")
                    };
                    let error_msg = Message {
                        message_id: uuid::Uuid::new_v4().to_string(),
                        conversation_id: state.current_conversation_id.get().unwrap_or_default(),
                        role: MessageRole::Assistant,
                        content,
                        agent: None,
                        sources: vec![],
                        is_error: true,
                        created_at: js_sys::Date::new_0().to_iso_string().as_string().unwrap_or_default(),
                    };
                    messages.update(|msgs| msgs.push(error_msg));
                }
            }

            is_loading.set(false);
        });
    };

    let on_feedback: FeedbackCallback = Arc::new(move |msg_id: String, is_positive: bool| {
        let user_id = state.user_id.get();
        let fb = Feedback {
            message_id: msg_id,
            user_id,
            rating: if is_positive { FeedbackRating::Up } else { FeedbackRating::Down },
            comment: None,
        };
        leptos::task::spawn_local(async move {
            let _ = storage::save_feedback(&fb).await;
        });
    });

    let textarea_ref_copy = textarea_ref;
    let state_clone = state.clone();

    view! {
        <div
            class="flex flex-col flex-1 overflow-hidden"
            on:keydown=move |ev: leptos::ev::KeyboardEvent| {
                if ev.ctrl_key() && ev.key() == "k" {
                    ev.prevent_default();
                    messages.set(vec![]);
                    state_clone.current_conversation_id.set(None);
                }
                if ev.ctrl_key() && ev.key() == "/" {
                    ev.prevent_default();
                    if let Some(el) = textarea_ref_copy.get() {
                        let _ = el.focus();
                    }
                }
            }
        >
            <div class="flex-1 overflow-y-auto p-3 flex flex-col gap-3">
                <Show when=move || messages.get().is_empty() && !is_loading.get()>
                    <div class="flex flex-col items-center justify-center flex-1 text-center gap-3 py-12 px-4">
                        <Icon name="bot" size=48 class="text-primary opacity-60" />
                        <p class="font-bold text-lg">"SRE DevOps Assistant"</p>
                        <p class="text-base-content/60 text-sm max-w-xs">
                            "Chat with the SRE assistant or use /validate to validate and fix the YAML from the current page."
                        </p>
                        <div class="flex gap-2 flex-wrap justify-center mt-2">
                            <span class="badge badge-primary badge-outline font-mono">"/validate"</span>
                        </div>
                    </div>
                </Show>
                <For
                    each=move || messages.get()
                    key=|msg| msg.message_id.clone()
                    children=move |msg| {
                        view! { <MessageBubble message=msg on_feedback=on_feedback.clone() /> }
                    }
                />
                // Streaming bubble: visible while a General agent response is in flight
                {move || {
                    let text = streaming_content.get();
                    if !text.is_empty() {
                        view! {
                            <div class="chat chat-start">
                                <div class="chat-header">
                                    <span class="badge badge-primary badge-sm font-mono">"Supervisor"</span>
                                </div>
                                <div class="chat-bubble bg-base-200 text-base-content text-sm">
                                    <MarkdownContent content=text />
                                </div>
                            </div>
                        }.into_any()
                    } else {
                        ().into_any()
                    }
                }}
                // Typing indicator: shown while ConfigValidator is working (no streaming)
                <Show when=move || is_loading.get() && streaming_content.get().is_empty()>
                    <TypingIndicator />
                </Show>
            </div>
            <InputBar
                on_send=on_send
                disabled=Signal::derive(move || is_loading.get())
                textarea_ref=textarea_ref
            />
        </div>
    }
}
