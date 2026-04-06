use leptos::prelude::*;
use crate::components::common::icon::Icon;
use crate::services::storage;
use crate::state::app_state::{ActiveView, AppState, SavedTemplate};

#[component]
pub fn ConversationList() -> impl IntoView {
    let state = expect_context::<AppState>();
    let conversations = state.conversations;
    let current_id = state.current_conversation_id;
    let active_view = state.active_view;
    let templates = state.templates;

    // Load saved templates from IndexedDB on sidebar mount
    leptos::task::spawn_local(async move {
        if let Ok(schemas) = storage::load_schemas().await {
            let loaded: Vec<SavedTemplate> = schemas
                .into_iter()
                .filter_map(|v| {
                    Some(SavedTemplate {
                        id: v.get("schema_id")?.as_str()?.to_string(),
                        title: v.get("title")?.as_str()?.to_string(),
                        url: v.get("url").and_then(|u| u.as_str()).unwrap_or("").to_string(),
                        content: v.get("schema_json")?.as_str()?.to_string(),
                        saved_at: v.get("saved_at").and_then(|s| s.as_str()).unwrap_or("").to_string(),
                    })
                })
                .collect();
            templates.set(loaded);
        }
    });

    let new_chat = move |_| {
        state.current_conversation_id.set(None);
        state.messages.set(Vec::new());
        state.active_view.set(ActiveView::Chat);
        state.sidebar_open.set(false);
    };

    let go_to_chat = move |_| {
        state.active_view.set(ActiveView::Chat);
        state.sidebar_open.set(false);
    };

    let open_settings = move |_| {
        state.active_view.set(ActiveView::Settings);
        state.sidebar_open.set(false);
    };

    let open_yaml = move |_| {
        state.active_view.set(ActiveView::YamlValidator);
        state.sidebar_open.set(false);
    };

    view! {
        <div class="w-56 h-full bg-base-200 border-r border-base-300 flex flex-col overflow-hidden">
            // Header
            <div class="flex items-center justify-between px-3 py-2 border-b border-base-300">
                <span class="font-bold text-sm">"SRE Assistant"</span>
                <button class="btn btn-ghost btn-xs btn-square" on:click=new_chat title="New chat">
                    <Icon name="square-pen" size=14 />
                </button>
            </div>

            // Navigation
            <div class="flex flex-col gap-1 p-2 border-b border-base-300">
                <button
                    class={move || if matches!(active_view.get(), ActiveView::Chat) {
                        "btn btn-sm btn-primary btn-block justify-start"
                    } else {
                        "btn btn-sm btn-ghost btn-block justify-start"
                    }}
                    on:click=go_to_chat>
                    <Icon name="message-circle" size=14 /> " Chat"
                </button>
                <button
                    class={move || if matches!(active_view.get(), ActiveView::YamlValidator) {
                        "btn btn-sm btn-primary btn-block justify-start"
                    } else {
                        "btn btn-sm btn-ghost btn-block justify-start"
                    }}
                    on:click=open_yaml>
                    <Icon name="file-code-2" size=14 /> " YAML Validator"
                </button>
                <button
                    class={move || if matches!(active_view.get(), ActiveView::Settings) {
                        "btn btn-sm btn-primary btn-block justify-start"
                    } else {
                        "btn btn-sm btn-ghost btn-block justify-start"
                    }}
                    on:click=open_settings>
                    <Icon name="settings-2" size=14 /> " Settings"
                </button>
            </div>

            // Templates section
            <Show when=move || !templates.get().is_empty()>
                <div class="p-2 border-b border-base-300">
                    <div class="text-xs font-bold uppercase tracking-widest text-base-content/50 px-2 py-1">
                        "Templates"
                    </div>
                    <div class="flex flex-col gap-0.5">
                        <For
                            each=move || templates.get()
                            key=|t| t.id.clone()
                            children=move |tmpl| {
                                let tmpl_content = tmpl.content.clone();
                                let tmpl_title = tmpl.title.clone();
                                let tmpl_id_del = tmpl.id.clone();
                                let tmpl_id = tmpl.id.clone();

                                let load_template = move |_| {
                                    state.yaml_import.set(Some(tmpl_content.clone()));
                                    state.active_view.set(ActiveView::YamlValidator);
                                    state.sidebar_open.set(false);
                                };

                                let delete_template = move |_| {
                                    let id = tmpl_id_del.clone();
                                    leptos::task::spawn_local(async move {
                                        let _ = storage::delete_schema(&id).await;
                                    });
                                    state.templates.update(|ts| ts.retain(|t| t.id != tmpl_id_del));
                                };

                                view! {
                                    <div class="flex items-center gap-1 rounded hover:bg-base-300">
                                        <button
                                            class="flex-1 text-left btn btn-ghost btn-xs justify-start font-mono text-success truncate"
                                            title=tmpl_id
                                            on:click=load_template>
                                            {tmpl_title}
                                        </button>
                                        <button
                                            class="btn btn-ghost btn-xs text-error hover:bg-error/10"
                                            title="Delete"
                                            on:click=delete_template>
                                            <Icon name="x" size=12 />
                                        </button>
                                    </div>
                                }
                            }
                        />
                    </div>
                </div>
            </Show>

            // Theme toggle
            {
                let settings = state.settings;
                view! {
                    <div class="p-2 border-t border-base-300 mt-auto">
                        <button
                            class="btn btn-ghost btn-xs btn-block justify-start gap-2"
                            title="Toggle light/dark theme"
                            on:click=move |_| {
                                let current = settings.get().theme;
                                let new_theme = if current == "dark" { "light" } else { "dark" };
                                settings.update(|s| s.theme = new_theme.to_string());
                                let theme_str = new_theme.to_string();
                                leptos::task::spawn_local(async move {
                                    let _ = storage::save_theme(&theme_str).await;
                                });
                            }
                        >
                            {move || if settings.get().theme == "dark" {
                                view! { <Icon name="sun" size=14 /> <span>"Light mode"</span> }.into_any()
                            } else {
                                view! { <Icon name="moon" size=14 /> <span>"Dark mode"</span> }.into_any()
                            }}
                        </button>
                    </div>
                }
            }

            // Conversation history
            <div class="flex-1 overflow-y-auto p-2">
                <For
                    each=move || conversations.get()
                    key=|conv| conv.conversation_id.clone()
                    children=move |conv| {
                        let id = conv.conversation_id.clone();
                        let id_click = id.clone();
                        let title = conv.title.clone();
                        let is_active = move || current_id.get().as_deref() == Some(id.as_str());

                        view! {
                            <div
                                class={move || if is_active() {
                                    "px-2 py-1.5 rounded text-sm cursor-pointer mb-1 bg-primary/20 font-semibold truncate"
                                } else {
                                    "px-2 py-1.5 rounded text-sm cursor-pointer mb-1 hover:bg-base-300 truncate"
                                }}
                                on:click=move |_| {
                                    state.current_conversation_id.set(Some(id_click.clone()));
                                    state.active_view.set(ActiveView::Chat);
                                }
                            >
                                {title}
                            </div>
                        }
                    }
                />
            </div>
        </div>
    }
}
