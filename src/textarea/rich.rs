use super::TextArea;
use super::chips::{AreaEvent, Display, Span};
use super::layout::Layout;
use crate::design::{glyph, radius};
use crate::input::pixel_bounds;
use crate::theme::Theme;
use gpui::*;
use std::ops::Range;

const CHECKBOX_SIZE: f32 = glyph::S;
const CHECK_MARK: f32 = glyph::XS;
const URL_TRIM: [char; 10] = ['.', ',', ';', ':', '!', '?', '>', '"', '\'', '»'];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Task {
    pub(super) display_box: Range<usize>,
    pub(super) edit_box: Range<usize>,
    pub(super) checked: bool,
}

#[derive(Clone)]
pub(super) struct PlacedTask {
    pub(super) bounds: Bounds<Pixels>,
    pub(super) edit_box: Range<usize>,
    pub(super) checked: bool,
    pub(super) box_rect: Bounds<Pixels>,
    pub(super) check_rect: Bounds<Pixels>,
    pub(super) radius: Pixels,
}

#[derive(Clone)]
pub(super) struct PlacedUrl {
    pub(super) bounds: Bounds<Pixels>,
    pub(super) url: SharedString,
}

fn unbalanced_closer(text: &str, closer: char) -> bool {
    let opener = match closer {
        ')' => '(',
        ']' => '[',
        '}' => '{',
        _ => return false,
    };
    let opens = text.chars().filter(|&c| c == opener).count();
    let closes = text.chars().filter(|&c| c == closer).count();
    closes > opens
}

pub(super) fn urls(text: &str, spans: &[Span]) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut cursor = 0;
    while cursor < text.len() {
        let rest = &text[cursor..];
        let next = [rest.find("https://"), rest.find("http://")].into_iter().flatten().min();
        let Some(offset) = next else {
            break;
        };
        let start = cursor + offset;
        let scheme = if text[start..].starts_with("https://") { 8 } else { 7 };
        let tail = &text[start..];
        let mut end = start + tail.find(char::is_whitespace).unwrap_or(tail.len());
        if let Some(chip) = spans.iter().find(|span| span.display.start >= start && span.display.start < end) {
            end = chip.display.start;
        }
        while end > start + scheme {
            let slice = &text[start..end];
            let Some(ch) = slice.chars().next_back() else {
                break;
            };
            if URL_TRIM.contains(&ch) || unbalanced_closer(slice, ch) {
                end -= ch.len_utf8();
            } else {
                break;
            }
        }
        let in_chip = spans.iter().any(|span| span.display.start < end && start < span.display.end);
        if !in_chip && end > start + scheme {
            found.push(start..end);
        }
        cursor = end.max(start + 1);
    }
    found
}

pub(super) fn shape_text(display: &Display, tasks: &[Task]) -> SharedString {
    if tasks.is_empty() {
        return display.text.clone();
    }
    let mut text = display.text.to_string();
    for task in tasks {
        if task.display_box.len() == 3 && text.get(task.display_box.clone()).is_some() {
            text.replace_range(task.display_box.clone(), "[x]");
        }
    }
    text.into()
}

pub(super) fn tasks(display: &Display) -> Vec<Task> {
    let text = display.text.as_ref();
    let mut found = Vec::new();
    let mut line_start = 0;
    for line in text.split('\n') {
        let trimmed_start = line.bytes().take_while(|b| *b == b' ' || *b == b'\t').count();
        let after_indent = line.get(trimmed_start..).unwrap_or_default();
        let bullet = if after_indent.starts_with("- ") || after_indent.starts_with("* ") { 2 } else { 0 };
        let body = after_indent.get(bullet..).unwrap_or_default();
        let box_offset = line_start + trimmed_start + bullet;
        let checked = if body.starts_with("[ ]") {
            Some(false)
        } else if body.starts_with("[x]") || body.starts_with("[X]") {
            Some(true)
        } else {
            None
        };
        if let Some(checked) = checked {
            let after = body.get(3..).unwrap_or_default();
            let valid_tail = after.is_empty() || after.starts_with(' ') || after.starts_with('\t');
            let display_box = box_offset..box_offset + 3;
            let in_chip = display
                .spans
                .iter()
                .any(|span| span.display.start < display_box.end && display_box.start < span.display.end);
            if valid_tail && !in_chip {
                let edit_start = display.to_edit(display_box.start);
                let edit_end = display.to_edit(display_box.end);
                if edit_end > edit_start {
                    found.push(Task { display_box, edit_box: edit_start..edit_end, checked });
                }
            }
        }
        line_start += line.len() + 1;
    }
    found
}

pub(super) fn enter_list(raw: &str, cursor: usize) -> Option<(Range<usize>, String)> {
    let before = raw.get(..cursor)?;
    let line_start = before.rfind('\n').map_or(0, |at| at + 1);
    let line_end = raw.get(cursor..)?.find('\n').map_or(raw.len(), |at| cursor + at);
    let line = raw.get(line_start..line_end)?;
    let indent_len = line.bytes().take_while(|b| *b == b' ' || *b == b'\t').count();
    let indent = line.get(..indent_len)?;
    let rest = line.get(indent_len..)?;
    let (prefix_len, next_prefix) = list_prefix(rest)?;
    let content_start = line_start + indent_len + prefix_len;
    if cursor < content_start {
        return None;
    }
    let content = raw.get(content_start..line_end)?;
    if content.trim().is_empty() {
        Some((line_start..line_end, String::new()))
    } else {
        Some((cursor..cursor, format!("\n{indent}{next_prefix}")))
    }
}

fn list_prefix(rest: &str) -> Option<(usize, String)> {
    for (prefix, next) in [
        ("- [ ] ", "- [ ] "),
        ("- [x] ", "- [ ] "),
        ("- [X] ", "- [ ] "),
        ("* [ ] ", "* [ ] "),
        ("* [x] ", "* [ ] "),
        ("* [X] ", "* [ ] "),
        ("[ ] ", "[ ] "),
        ("[x] ", "[ ] "),
        ("[X] ", "[ ] "),
        ("- ", "- "),
        ("* ", "* "),
    ] {
        if rest.starts_with(prefix) {
            return Some((prefix.len(), next.into()));
        }
    }
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0 && digits <= 6 && rest.get(digits..).is_some_and(|tail| tail.starts_with(". ")) {
        let number: u32 = rest.get(..digits)?.parse().ok()?;
        let next = number.checked_add(1)?;
        return Some((digits + 2, format!("{next}. ")));
    }
    None
}

fn fold_find_char(ch: char) -> char {
    match ch {
        '\u{00A0}' => ' ',
        '\u{2011}' => '-',
        other => other,
    }
}

pub(super) fn find_matches(display: &Display, query: &str) -> Vec<Range<usize>> {
    let needle: String = query.trim().chars().map(fold_find_char).flat_map(char::to_lowercase).collect();
    if needle.is_empty() {
        return Vec::new();
    }
    let text = display.text.as_ref();
    let mut lowered = String::with_capacity(text.len());
    let mut map = Vec::with_capacity(text.len() + 1);
    for (byte, ch) in text.char_indices() {
        for lower in fold_find_char(ch).to_lowercase() {
            let start = lowered.len();
            lowered.push(lower);
            for _ in start..lowered.len() {
                map.push(byte);
            }
        }
    }
    map.push(text.len());
    let mut hits = Vec::new();
    let mut pos = 0;
    while let Some(found) = lowered.get(pos..).and_then(|slice| slice.find(&needle)) {
        let start_low = pos + found;
        let end_low = start_low + needle.len();
        if let (Some(&start), Some(&end)) = (map.get(start_low), map.get(end_low))
            && start < end
            && !display.spans.iter().any(|span| {
                span.display.start < end
                    && start < span.display.end
                    && (start < span.label.start || end > span.label.end)
            })
        {
            hits.push(start..end);
        }
        pos = end_low.max(start_low + 1);
    }
    hits
}

pub(super) fn range_bounds(
    layout: &Layout,
    origin: Point<Pixels>,
    range: &Range<usize>,
    newline: Pixels,
) -> Vec<Bounds<Pixels>> {
    let line_height = layout.line_height();
    let (from, to) = (range.start, range.end);
    if from >= to {
        return Vec::new();
    }
    let first = layout.rows.partition_point(|row| row.start <= from).saturating_sub(1);
    let mut rects = Vec::new();
    for row in layout.rows.get(first..).unwrap_or_default() {
        if row.start >= to {
            break;
        }
        let row_top = origin.y + row.top;
        let row_bottom = row_top + line_height * row.rows() as f32;
        if row_bottom < layout.bounds.top() || row_top > layout.bounds.bottom() {
            continue;
        }
        for visual in 0..row.rows() {
            let (a, b) = (row.start + row.edge(visual), row.start + row.edge(visual + 1));
            let last = visual + 1 == row.rows();
            let beyond = to > b;
            if from > b || to < a || (from == b && (!last || newline <= px(0.))) {
                continue;
            }
            let y = row_top + line_height * visual as f32;
            if y + line_height < layout.bounds.top() || y > layout.bounds.bottom() {
                continue;
            }
            let (left, right) = (from.max(a), to.min(b));
            if left == right && !(beyond && last && newline > px(0.)) {
                continue;
            }
            let x1 = row.x_in(visual, left - row.start);
            let x2 = match (beyond, last) {
                (true, false) => row.x_in(visual, b - row.start),
                (true, true) => row.x_in(visual, b - row.start) + newline,
                (false, _) => row.x_in(visual, right - row.start),
            };
            let corners = Bounds::from_corners(point(origin.x + x1, y), point(origin.x + x2, y + line_height));
            rects.push(pixel_bounds(corners, layout.scale));
        }
    }
    rects
}

pub(super) fn place_urls(layout: &Layout, origin: Point<Pixels>, spans: &[Range<usize>]) -> Vec<PlacedUrl> {
    let text = layout.display.text.as_ref();
    let mut placed = Vec::new();
    for range in spans {
        let Some(raw) = text.get(range.clone()) else {
            continue;
        };
        let rects = range_bounds(layout, origin, range, px(0.));
        if rects.is_empty() {
            continue;
        }
        let url: SharedString = raw.to_owned().into();
        for bounds in rects {
            placed.push(PlacedUrl { bounds, url: url.clone() });
        }
    }
    placed
}

pub(super) fn place_tasks(layout: &Layout, origin: Point<Pixels>, list: &[Task]) -> Vec<PlacedTask> {
    let line_height = layout.line_height();
    let side = layout.scaled(CHECKBOX_SIZE);
    let check = layout.scaled(CHECK_MARK);
    let r = layout.scaled(radius::SMALL);
    let mut placed = Vec::new();
    for task in list {
        let Some(bounds) = range_bounds(layout, origin, &task.display_box, px(0.)).into_iter().next() else {
            continue;
        };
        let box_x = bounds.left() + (bounds.size.width - side).max(px(0.)) / 2.;
        let box_y = bounds.top() + (line_height - side) / 2.;
        let box_rect = pixel_bounds(Bounds::new(point(box_x, box_y), size(side, side)), layout.scale);
        let check_x = box_rect.left() + (box_rect.size.width - check) / 2.;
        let check_y = box_rect.top() + (box_rect.size.height - check) / 2.;
        let check_rect = Bounds::new(point(check_x, check_y), size(check, check));
        placed.push(PlacedTask {
            bounds,
            edit_box: task.edit_box.clone(),
            checked: task.checked,
            box_rect,
            check_rect,
            radius: r,
        });
    }
    placed
}

pub(super) fn paint_tasks(tasks: &[PlacedTask], t: Theme, window: &mut Window, cx: &App) {
    for task in tasks {
        window.paint_quad(fill(task.bounds, t.bg));
        let (bg, border) = if task.checked { (t.accent, t.accent) } else { (t.surface, t.border_strong) };
        window.paint_quad(quad(task.box_rect, task.radius, bg, px(1.), border, BorderStyle::Solid));
        if task.checked {
            let painted = window.paint_svg(
                task.check_rect,
                "check".into(),
                None,
                TransformationMatrix::unit(),
                t.on_accent.into(),
                cx,
            );
            if let Err(error) = painted {
                log::warn!("Couldn't paint task checkmark: {error:#}");
            }
        }
    }
}

impl TextArea {
    pub(super) fn refresh_find_hits(&mut self) {
        if self.find_query.is_empty() {
            self.find_hits.clear();
            self.find_current = None;
            return;
        }
        let display = Display::build(self.raw(), &self.refs, &self.looks);
        self.find_hits = find_matches(&display, &self.find_query);
        self.find_current = self.find_current.and_then(|current| {
            let count = self.find_hits.len();
            (count > 0).then(|| current.min(count - 1))
        });
    }

    pub fn set_find(&mut self, query: &str, current: usize, scroll: bool, cx: &mut Context<Self>) -> usize {
        self.find_query = query.to_owned();
        self.refresh_find_hits();
        let count = self.find_hits.len();
        self.find_current = (count > 0).then(|| current.min(count - 1));
        self.reveal_display =
            scroll.then(|| self.find_current.and_then(|i| self.find_hits.get(i)).map(|r| r.start)).flatten();
        cx.notify();
        count
    }

    pub fn clear_find(&mut self, cx: &mut Context<Self>) {
        if self.find_query.is_empty() && self.find_current.is_none() {
            return;
        }
        if let Some(hit) = self.find_current.and_then(|current| self.find_hits.get(current)) {
            let display = Display::build(self.raw(), &self.refs, &self.looks);
            self.edit.move_to(display.to_edit(hit.start));
        }
        self.find_query.clear();
        self.find_hits.clear();
        self.find_current = None;
        self.reveal_display = None;
        cx.notify();
    }

    pub fn reveal_text(&mut self, query: &str, cx: &mut Context<Self>) {
        let display = Display::build(self.raw(), &self.refs, &self.looks);
        let hits = find_matches(&display, query);
        if let Some(hit) = hits.first() {
            let at = display.to_edit(hit.start);
            self.edit.move_to(at);
            self.reveal = true;
            cx.notify();
        }
    }

    pub(super) fn right_mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let Some(layout) = self.current() else {
            return;
        };
        if layout.url_at(event.position).is_some() || layout.task_at(event.position).is_some() {
            return;
        }
        let at = layout.index(event.position - layout.origin());
        let Some(range) = self.misspelled.iter().find(|r| r.start <= at && at <= r.end).cloned() else {
            return;
        };
        let Some(word) = self.raw().get(range.clone()).map(str::to_owned) else {
            return;
        };
        let origin = layout.origin();
        let bounds = Bounds::new(origin + layout.point(range.start), size(px(1.), layout.line_height()));
        cx.emit(AreaEvent::Spell { version: self.text_version, range, word, bounds });
        cx.stop_propagation();
    }
}
