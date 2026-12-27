use super::{Grade, Query, ideograph};
use std::ops::Range;

const SCANNED: usize = 100_000;
const LENGTH: usize = 1200;
const CONTEXT: usize = 24;
const ROW: usize = 24;
const CLEAR_ROWS: usize = 5;

pub struct Excerpt {
    pub text: String,
    pub hits: Vec<Range<usize>>,
}

impl Query {
    pub fn excerpt(&self, text: &str, loosest: Grade) -> Option<Excerpt> {
        let text = prefix(text.trim(), SCANNED);
        let found = self.matches(text, loosest);
        let first = found.first()?;
        let head = text.get(..first.end)?;
        let start = if rows(head) <= CLEAR_ROWS { 0 } else { context(text.get(..first.start)?) };
        let shown = prefix(text.get(start..)?, LENGTH);
        let lead = if start > 0 { "…" } else { "" };
        let end = start + shown.len();
        let hits = found
            .iter()
            .filter(|hit| hit.start >= start && hit.start < end)
            .map(|hit| hit.start - start + lead.len()..hit.end.min(end) - start + lead.len())
            .collect();
        Some(Excerpt { text: format!("{lead}{shown}"), hits })
    }
}

fn prefix(text: &str, limit: usize) -> &str {
    text.char_indices().nth(limit).and_then(|(end, _)| text.get(..end)).unwrap_or(text)
}

fn rows(text: &str) -> usize {
    let width = |line: &str| line.chars().map(|c| if ideograph(c) { 2 } else { 1 }).sum::<usize>();
    text.split('\n').map(|line| width(line) / ROW + 1).sum()
}

fn context(before: &str) -> usize {
    let start = before.char_indices().rev().nth(CONTEXT - 1).map_or(0, |(at, _)| at);
    let near = before.get(start..).unwrap_or_default();
    let line = near.rfind('\n').map(|at| at + 1);
    let word = || near.char_indices().find(|(_, c)| c.is_whitespace()).map(|(at, c)| at + c.len_utf8());
    start + line.or_else(word).unwrap_or_default()
}
