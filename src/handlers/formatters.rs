//! Terminal-style text rendering for structured content.
//!
//! Everything the site returns to the simulated web terminal is plain
//! text with a light two-space gutter convention. [`format_section`]
//! walks any slice of [`TerminalRenderable`] items and produces the
//! final ASCII layout; no escaping, no markup — the frontend prints
//! output verbatim in a `<pre>`-like shell.
//!
//! The special title `"@RAW"` (see [`crate::handlers::structs::SectionContent`]) opts a block out
//! of indentation entirely, preserving author-controlled spacing — used
//! for pre-formatted project listings.

use crate::handlers::structs::TerminalRenderable;

/// Renders one titled block with consistent indentation.
///
/// Indentation varies by block shape: titled blocks sit one level deeper
/// than untitled ones, mirroring how the terminal help output visually
/// nests details under a section. The magic title `"@RAW"` indents by a
/// fixed two spaces regardless of nesting and ignores the empty-content
/// short-circuit (it still renders whitespace-only bodies verbatim).
///
/// Returns an empty string for empty content so callers can skip
/// separator lines entirely.
fn format_block(title: &str, content: &str) -> String {
    if content.trim().is_empty() {
        return String::new();
    }

    if title == "@RAW" {
        return content.lines()
            .map(|line| format!("  {}", line))
            .collect::<Vec<_>>().join("\n");
    }

    // Titled blocks nest one level deeper than bare content blocks.
    let indent = if title.trim().is_empty() { "    " } else { "      " };

    let body = content.lines()
        .map(|line| format!("{}{}", indent, line))
        .collect::<Vec<_>>()
        .join("\n");

    if title.trim().is_empty() {
        body
    } else {
        format!("    {}:\n{}", title, body)
    }
}

/// Renders a full section from a list of renderable items.
///
/// Each item contributes `header:` followed by its non-empty blocks;
/// items are joined with a blank line. Empty blocks are skipped so
/// optional fields (e.g. a `Project` without a description) never leave
/// dangling separators.
pub fn format_section<T: TerminalRenderable>(items: &[T]) -> String {
    items.iter()
        .map(|item| {
            let mut block = format!("{}:\n", item.header());

            for (title, content) in item.sections() {
                let formated = format_block(&title, &content);
                if !formated.is_empty() {
                    block.push_str(&formated);
                    block.push('\n');
                }
            }
            block
        })
        .collect::<Vec<_>>().join("\n")
}