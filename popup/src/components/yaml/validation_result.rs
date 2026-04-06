use std::sync::Arc;
use crate::components::common::icon::Icon;
use leptos::prelude::*;
use shared::models::validation::ValidationResult;

pub type FixWithAiCallback = Arc<dyn Fn() + Send + Sync>;

#[component]
pub fn ValidationResultView(result: ValidationResult) -> impl IntoView {
    let valid = result.valid;
    let yaml_type = result.yaml_type;
    let has_errors = !result.errors.is_empty();
    let has_warnings = !result.warnings.is_empty();

    // Store errors and warnings in signals for Fn closure compatibility
    let errors = StoredValue::new(result.errors);
    let warnings = StoredValue::new(result.warnings);

    let status_class = if valid {
        "flex items-center gap-2 px-3 py-2 bg-success/10 border-b border-base-300 shrink-0"
    } else {
        "flex items-center gap-2 px-3 py-2 bg-error/10 border-b border-base-300 shrink-0"
    };

    view! {
        <div class="flex flex-col text-sm shrink-0">
            <div class=status_class>
                <span class=if valid {
                    "badge badge-success badge-sm gap-1"
                } else {
                    "badge badge-error badge-sm gap-1"
                }>
                    <Icon name=if valid { "check" } else { "x" } size=12 />
                    {if valid { "PASSED" } else { "FAILED" }}
                </span>
                {yaml_type
                    .map(|t| {
                        view! {
                            <span class="badge badge-neutral badge-sm font-mono gap-1">
                                <Icon name="file-code-2" size=10 />
                                {format!("{t}")}
                            </span>
                        }
                    })}
            </div>

            <Show when=move || has_errors>
                <div class="px-3 py-2 border-b border-base-300 bg-error/5">
                    <p class="text-xs font-semibold text-error mb-1 flex items-center gap-1">
                        <Icon name="alert-circle" size=12 />
                        "Errors"
                    </p>
                    <ul class="flex flex-col gap-1">
                        {errors
                            .with_value(|errs| {
                                errs.iter()
                                    .map(|e| {
                                        view! {
                                            <li class="text-xs text-error/80 font-mono bg-error/10 px-2 py-1 rounded">
                                                {e.clone()}
                                            </li>
                                        }
                                    })
                                    .collect_view()
                            })}
                    </ul>
                </div>
            </Show>

            <Show when=move || has_warnings>
                <div class="px-3 py-2 border-b border-base-300 bg-warning/5">
                    <p class="text-xs font-semibold text-warning mb-1 flex items-center gap-1">
                        <Icon name="alert-triangle" size=12 />
                        "Warnings"
                    </p>
                    <ul class="flex flex-col gap-1">
                        {warnings
                            .with_value(|warns| {
                                warns
                                    .iter()
                                    .map(|w| {
                                        view! {
                                            <li class="text-xs text-warning/80 font-mono bg-warning/10 px-2 py-1 rounded">
                                                {w.clone()}
                                            </li>
                                        }
                                    })
                                    .collect_view()
                            })}
                    </ul>
                </div>
            </Show>
        </div>
    }
}

/// Display auto-fixes that were applied with badges
#[component]
pub fn AutoFixesView(#[prop(into)] fixes: Vec<String>, used_offline: bool) -> impl IntoView {
    let has_fixes = !fixes.is_empty();
    let fixes_stored = StoredValue::new(fixes);

    view! {
        <Show when=move || has_fixes || used_offline>
            <div class="px-3 py-2 border-b border-base-300 bg-info/5">
                <div class="flex items-center gap-2 mb-1">
                    <span class="badge badge-info badge-sm gap-1">
                        <Icon name="wrench" size=10 />
                        "Auto-fixed"
                    </span>
                    {if used_offline {
                        view! {
                            <span
                                class="badge badge-neutral badge-sm gap-1"
                                title="Used bundled schema (offline mode)"
                            >
                                <Icon name="wifi-off" size=10 />
                                "Offline"
                            </span>
                        }
                            .into_any()
                    } else {
                        ().into_any()
                    }}
                </div>
                <Show when=move || has_fixes>
                    <ul class="flex flex-col gap-1">
                        {fixes_stored
                            .with_value(|fx| {
                                fx.iter()
                                    .map(|f| {
                                        view! {
                                            <li class="text-xs text-info/80 font-mono flex items-start gap-1">
                                                <Icon
                                                    name="check"
                                                    size=10
                                                    class="text-success shrink-0 mt-0.5"
                                                />
                                                <span>{f.clone()}</span>
                                            </li>
                                        }
                                    })
                                    .collect_view()
                            })}
                    </ul>
                </Show>
            </div>
        </Show>
    }
}

/// Display fields that need LLM assistance
#[component]
pub fn LLMFieldsView(
    #[prop(into)] fields: Vec<String>,
    #[prop(optional)] on_fix_with_ai: Option<FixWithAiCallback>,
) -> impl IntoView {
    let has_fields = !fields.is_empty();
    let fields_stored = StoredValue::new(fields);
    let has_callback = on_fix_with_ai.is_some();
    let callback_stored = StoredValue::new(on_fix_with_ai);

    view! {
        <Show when=move || has_fields>
            <div class="px-3 py-2 border-b border-base-300 bg-secondary/5">
                <div class="flex items-center gap-2 mb-1">
                    <span class="badge badge-secondary badge-sm gap-1">
                        <Icon name="bot" size=10 />
                        "Needs LLM Assistance"
                    </span>
                </div>
                <div class="flex flex-wrap gap-1">
                    {fields_stored
                        .with_value(|flds| {
                            flds.iter()
                                .map(|f| {
                                    view! {
                                        <span class="badge badge-outline badge-sm font-mono text-xs">
                                            {f.clone()}
                                        </span>
                                    }
                                })
                                .collect_view()
                        })}
                </div>
                // Fix with AI button
                <Show when=move || has_callback>
                    <button
                        class="btn btn-secondary btn-xs mt-2 gap-1"
                        on:click=move |_| callback_stored.with_value(|cb| {
                            if let Some(cb) = cb { cb(); }
                        })
                    >
                        <Icon name="wand-2" size=12 />
                        "Fix with AI"
                    </button>
                </Show>
            </div>
        </Show>
    }
}

/// Display optimization hints (Info/Hint severity diagnostics)
#[component]
pub fn HintsView(#[prop(into)] hints: Vec<String>) -> impl IntoView {
    let has_hints = !hints.is_empty();
    let hints_stored = StoredValue::new(hints);

    view! {
        <Show when=move || has_hints>
            <div class="px-3 py-2 border-b border-base-300 bg-base-200/50">
                <p class="text-xs font-semibold text-base-content/50 mb-1 flex items-center gap-1">
                    <Icon name="lightbulb" size=12 />
                    "Optimization Hints"
                </p>
                <ul class="flex flex-col gap-1">
                    {hints_stored.with_value(|hs| {
                        hs.iter()
                            .map(|h| view! {
                                <li class="text-xs text-base-content/60 font-mono flex items-start gap-1">
                                    <Icon name="info" size=10 class="shrink-0 mt-0.5 text-info" />
                                    <span>{h.clone()}</span>
                                </li>
                            })
                            .collect_view()
                    })}
                </ul>
            </div>
        </Show>
    }
}

/// Offline mode indicator
#[component]
pub fn OfflineIndicator() -> impl IntoView {
    view! {
        <div class="flex items-center gap-1 px-2 py-1 bg-warning/10 rounded text-xs text-warning">
            <Icon name="wifi-off" size=12 />
            "Offline mode — using bundled schemas"
        </div>
    }
}
