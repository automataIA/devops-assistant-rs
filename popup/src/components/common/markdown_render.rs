use leptos::prelude::*;
use pulldown_cmark::{html, Options, Parser};

#[component]
pub fn MarkdownContent(content: String) -> impl IntoView {
    let html_output = render_markdown(&content);
    view! {
        <div class="prose prose-sm max-w-none text-inherit [&_code]:font-mono [&_code]:text-xs [&_pre]:bg-base-300 [&_pre]:rounded [&_pre]:p-2 [&_pre]:overflow-x-auto" inner_html=html_output />
    }
}

fn render_markdown(input: &str) -> String {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);

    let parser = Parser::new_ext(input, options);
    let mut html_output = String::new();
    html::push_html(&mut html_output, parser);
    html_output
}
