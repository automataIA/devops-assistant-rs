use leptos::prelude::*;

#[component]
pub fn TypingIndicator() -> impl IntoView {
    view! {
        <div class="chat chat-start">
            <div class="chat-bubble bg-base-200 flex gap-1 items-center py-3">
                <span class="w-2 h-2 rounded-full bg-base-content/40 animate-bounce [animation-delay:0ms]" />
                <span class="w-2 h-2 rounded-full bg-base-content/40 animate-bounce [animation-delay:200ms]" />
                <span class="w-2 h-2 rounded-full bg-base-content/40 animate-bounce [animation-delay:400ms]" />
            </div>
        </div>
    }
}
