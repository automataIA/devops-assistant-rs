use leptos::prelude::*;
use crate::components::common::icon::Icon;

#[derive(Clone, PartialEq)]
pub enum DiffLine {
    Unchanged(String),
    Removed(String),
    Added(String),
}

/// Compute a line-level diff between `original` and `repaired` using LCS.
/// Falls back to a simple remove-all / add-all view for files > 500 lines.
pub fn compute_diff(original: &str, repaired: &str) -> Vec<DiffLine> {
    let orig: Vec<&str> = original.lines().collect();
    let rep: Vec<&str> = repaired.lines().collect();
    lcs_diff(&orig, &rep)
}

fn lcs_diff(orig: &[&str], rep: &[&str]) -> Vec<DiffLine> {
    let m = orig.len();
    let n = rep.len();

    if m > 500 || n > 500 {
        // Avoid O(n²) on huge files; just show all-removed then all-added
        let mut result: Vec<DiffLine> =
            orig.iter().map(|l| DiffLine::Removed((*l).to_string())).collect();
        result.extend(rep.iter().map(|l| DiffLine::Added((*l).to_string())));
        return result;
    }

    // DP LCS table
    let mut dp = vec![vec![0usize; n + 1]; m + 1];
    for i in 1..=m {
        for j in 1..=n {
            dp[i][j] = if orig[i - 1] == rep[j - 1] {
                dp[i - 1][j - 1] + 1
            } else {
                dp[i - 1][j].max(dp[i][j - 1])
            };
        }
    }

    // Traceback
    let mut result = Vec::new();
    let (mut i, mut j) = (m, n);
    while i > 0 || j > 0 {
        if i > 0 && j > 0 && orig[i - 1] == rep[j - 1] {
            result.push(DiffLine::Unchanged(orig[i - 1].to_string()));
            i -= 1;
            j -= 1;
        } else if j > 0 && (i == 0 || dp[i][j - 1] >= dp[i - 1][j]) {
            result.push(DiffLine::Added(rep[j - 1].to_string()));
            j -= 1;
        } else {
            result.push(DiffLine::Removed(orig[i - 1].to_string()));
            i -= 1;
        }
    }
    result.reverse();
    result
}

/// Inline diff panel shown between validation results and the textarea.
/// Displays line-level changes; `on_apply` replaces editor content, `on_discard` closes it.
#[component]
pub fn DiffView(
    original: String,
    repaired: String,
    on_apply: impl Fn() + 'static,
    on_discard: impl Fn() + 'static,
) -> impl IntoView {
    let diff = compute_diff(&original, &repaired);
    let changed_count = diff
        .iter()
        .filter(|l| !matches!(l, DiffLine::Unchanged(_)))
        .count();
    let diff_stored = StoredValue::new(diff);

    view! {
        <div class="border-b border-base-300 bg-base-100 shrink-0 max-h-52 flex flex-col">
            // Header row
            <div class="flex items-center justify-between px-3 py-1.5 border-b border-base-300 bg-base-200 shrink-0">
                <span class="text-xs font-semibold flex items-center gap-1">
                    <Icon name="git-diff" size=12 />
                    {format!("AI Repair — {changed_count} change(s)")}
                </span>
                <div class="flex items-center gap-1">
                    <button class="btn btn-success btn-xs gap-1" on:click=move |_| on_apply()>
                        <Icon name="check" size=12 />
                        "Apply"
                    </button>
                    <button class="btn btn-ghost btn-xs gap-1" on:click=move |_| on_discard()>
                        <Icon name="x" size=12 />
                        "Discard"
                    </button>
                </div>
            </div>
            // Scrollable diff body
            <div class="overflow-y-auto flex-1 font-mono text-xs">
                {diff_stored.with_value(|diff| {
                    diff.iter()
                        .map(|line| match line {
                            DiffLine::Unchanged(l) => view! {
                                <div class="px-3 py-0.5 leading-5 text-base-content/50 whitespace-pre">
                                    {format!("  {l}")}
                                </div>
                            }
                            .into_any(),
                            DiffLine::Removed(l) => view! {
                                <div class="px-3 py-0.5 leading-5 bg-error/15 text-error whitespace-pre">
                                    {format!("− {l}")}
                                </div>
                            }
                            .into_any(),
                            DiffLine::Added(l) => view! {
                                <div class="px-3 py-0.5 leading-5 bg-success/15 text-success whitespace-pre">
                                    {format!("+ {l}")}
                                </div>
                            }
                            .into_any(),
                        })
                        .collect_view()
                })}
            </div>
        </div>
    }
}
