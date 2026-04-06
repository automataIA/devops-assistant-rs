use leptos::prelude::*;
use shared::llm::provider::{LlmConfig, LlmProvider};
use crate::components::common::icon::Icon;
use crate::state::app_state::{ActiveView, AppState};
use wasm_bindgen::JsCast;

#[component]
pub fn ApiConfig() -> impl IntoView {
    let state = expect_context::<AppState>();
    let settings = state.settings;

    let (provider, set_provider) = signal(settings.get().llm_config.provider);
    let (api_key, set_api_key) = signal(settings.get().llm_config.api_key);
    let (model, set_model) = signal(settings.get().llm_config.model);
    let (base_url, set_base_url) = signal(
        settings.get().llm_config.base_url.unwrap_or_default(),
    );

    let handle_save = move |_| {
        let config = LlmConfig {
            provider: provider.get(),
            api_key: api_key.get(),
            model: model.get(),
            base_url: {
                let url = base_url.get();
                (!url.is_empty()).then_some(url)
            },
        };
        settings.update(|s| {
            s.llm_config = config;
        });
        state.active_view.set(ActiveView::Chat);
    };

    let handle_back = move |_| {
        state.active_view.set(ActiveView::Chat);
    };

    view! {
        <div class="flex flex-col flex-1 overflow-y-auto">
            <div class="flex items-center gap-2 px-3 py-2 border-b border-base-300">
                <button class="btn btn-ghost btn-sm" on:click=handle_back>
                    <Icon name="arrow-left" size=14 /> "Back"
                </button>
                <h2 class="font-bold text-base">"Settings"</h2>
            </div>

            <div class="grid items-center gap-x-4 gap-y-4 p-4" style="grid-template-columns: max-content 1fr;">
                <label class="label py-0 justify-end"><span class="label-text font-semibold text-right whitespace-nowrap">"LLM Provider"</span></label>
                <select class="select select-bordered select-sm w-full" on:change=move |ev| {
                    if let Some(target) = ev.target()
                        && let Ok(val) = target.dyn_into::<web_sys::HtmlSelectElement>()
                    {
                        let p = match val.value().as_str() {
                            "anthropic" => LlmProvider::Anthropic,
                            "openai" => LlmProvider::OpenAI,
                            _ => LlmProvider::Ollama,
                        };
                        set_provider.set(p.clone());
                        let default_model = LlmConfig { provider: p, api_key: String::new(), model: String::new(), base_url: None }.default_model().to_string();
                        set_model.set(default_model);
                    }
                }>
                    <option value="ollama" selected=move || provider.get() == LlmProvider::Ollama>"Ollama (local)"</option>
                    <option value="anthropic" selected=move || provider.get() == LlmProvider::Anthropic>"Anthropic"</option>
                    <option value="openai" selected=move || provider.get() == LlmProvider::OpenAI>"OpenAI"</option>
                </select>

                <label class="label py-0 justify-end"><span class="label-text font-semibold text-right whitespace-nowrap">"API Key"</span></label>
                <input
                    type="password"
                    class="input input-bordered input-sm w-full"
                    placeholder="sk-... (leave empty for Ollama)"
                    prop:value=api_key
                    on:input=move |ev| {
                        if let Some(target) = ev.target()
                            && let Ok(input) = target.dyn_into::<web_sys::HtmlInputElement>()
                        {
                            set_api_key.set(input.value());
                        }
                    }
                />

                <label class="label py-0 justify-end"><span class="label-text font-semibold text-right whitespace-nowrap">"Model"</span></label>
                <input
                    type="text"
                    class="input input-bordered input-sm font-mono w-full"
                    placeholder="e.g. claude-sonnet-4-6, gpt-4o, qwen3:8b"
                    prop:value=model
                    on:input=move |ev| {
                        if let Some(target) = ev.target()
                            && let Ok(input) = target.dyn_into::<web_sys::HtmlInputElement>()
                        {
                            set_model.set(input.value());
                        }
                    }
                />

                <label class="label py-0 justify-end"><span class="label-text font-semibold text-right whitespace-nowrap">"Base URL (optional)"</span></label>
                <input
                    type="text"
                    class="input input-bordered input-sm font-mono w-full"
                    placeholder="Default: http://localhost:11434/v1/chat/completions"
                    prop:value=base_url
                    on:input=move |ev| {
                        if let Some(target) = ev.target()
                            && let Ok(input) = target.dyn_into::<web_sys::HtmlInputElement>()
                        {
                            set_base_url.set(input.value());
                        }
                    }
                />

                <button class="btn btn-primary btn-sm justify-self-start col-start-2" on:click=handle_save>"Save"</button>

                <Show when=move || provider.get() == LlmProvider::Ollama>
                    <div class="col-span-2 alert alert-warning text-sm flex flex-col items-start gap-2 mt-2">
                        <span class="font-bold flex items-center gap-1"><Icon name="triangle-alert" size=14 /> "Ollama — configuration required"</span>
                        <p>"Start Ollama with:"</p>
                        <code class="bg-base-300 px-2 py-1 rounded font-mono text-xs block w-full">
                            "OLLAMA_ORIGINS=chrome-extension://* ollama serve"
                        </code>
                        <p>"Windows (PowerShell):"</p>
                        <code class="bg-base-300 px-2 py-1 rounded font-mono text-xs block w-full">
                            "$env:OLLAMA_ORIGINS=\"chrome-extension://*\"; ollama serve"
                        </code>
                    </div>
                </Show>
            </div>
        </div>
    }
}
