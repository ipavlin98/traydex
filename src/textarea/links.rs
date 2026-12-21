use super::chips::{self, AreaEvent, Chip, Display, Peek, is_chip};
use super::layout::{Layout, Placed};
use super::{Edit, TextArea};
use crate::design::{glyph, radius, space};
use crate::input::pixel_bounds;
use crate::store::ItemId;
use crate::theme::Theme;
use gpui::*;
use std::collections::HashMap;
use std::ops::Range;

const ICON: f32 = glyph::XS;
const ICON_PAD: f32 = space::XS;
const CLICK_SLOP: f32 = 4.;

pub(super) struct Painted {
    bounds: Bounds<Pixels>,
    icon: Bounds<Pixels>,
    name: &'static str,
    missing: bool,
    hovered: bool,
    radius: Pixels,
}

pub(super) struct Marks<'a> {
    pub(super) marked: Option<Range<usize>>,
    pub(super) misspelled: &'a [Range<usize>],
    pub(super) urls: &'a [Range<usize>],
    pub(super) tasks: &'a [super::rich::Task],
}

pub(super) fn runs(
    display: &Display,
    marks: Marks<'_>,
    style: &TextStyle,
    t: Theme,
    looks: &HashMap<ItemId, Chip>,
) -> Vec<TextRun> {
    let len = display.text.len();
    let mut cuts = vec![0, len];
    for span in &display.spans {
        cuts.extend([span.label.start, span.label.end]);
    }
    if let Some(marked) = &marks.marked {
        cuts.extend([marked.start, marked.end]);
    }
    for range in marks.misspelled {
        cuts.extend([range.start, range.end]);
    }
    for range in marks.urls {
        cuts.extend([range.start, range.end]);
    }
    for task in marks.tasks {
        cuts.extend([task.display_box.start, task.display_box.end]);
    }
    cuts.retain(|cut| *cut <= len);
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2)
        .filter_map(|pair| {
            let (from, to) = (*pair.first()?, *pair.get(1)?);
            let label = display.spans.iter().find(|span| span.label.contains(&from));
            let in_chip = display.spans.iter().any(|span| span.display.contains(&from));
            let in_url = !in_chip && marks.urls.iter().any(|range| range.contains(&from));
            let in_task = !in_chip && marks.tasks.iter().any(|task| task.display_box.contains(&from));
            let color: Hsla = match label {
                Some(span) if looks.get(&span.id).is_none_or(|chip| chip.missing) => t.faint.into(),
                _ if in_task => t.bg.into(),
                _ if in_url => t.accent_text.into(),
                _ => style.color,
            };
            let mut run = run(to - from, style, color);
            if marks.marked.as_ref().is_some_and(|marked| marked.contains(&from)) {
                run.underline = Some(UnderlineStyle { thickness: px(1.), color: Some(color), wavy: false });
            } else if in_url {
                run.underline =
                    Some(UnderlineStyle { thickness: px(1.), color: Some(t.accent_text.into()), wavy: false });
            } else if !in_chip && !in_task && marks.misspelled.iter().any(|range| range.contains(&from)) {
                run.underline = Some(UnderlineStyle { thickness: px(1.), color: Some(t.danger.into()), wavy: true });
            }
            Some(run)
        })
        .collect()
}

pub(super) fn run(len: usize, style: &TextStyle, color: Hsla) -> TextRun {
    TextRun { len, font: style.font(), color, background_color: None, underline: None, strikethrough: None }
}

pub(super) fn place(
    layout: &mut Layout,
    origin: Point<Pixels>,
    looks: &HashMap<ItemId, Chip>,
    hovered: Option<&ItemId>,
) -> Vec<Painted> {
    let line_height = layout.line_height();
    let icon = layout.scaled(ICON);
    let pad = layout.scaled(ICON_PAD);
    let mut painted = Vec::new();
    let mut placed = Vec::new();
    for span in &layout.display.spans {
        let Some(row) = layout.row(span.display.start) else {
            continue;
        };
        let local = span.display.start - row.start;
        let visual = row.visual(local);
        let end = (span.display.end - row.start).min(row.edge(visual + 1));
        let (left, right) = (row.x_in(visual, local), row.x_in(visual, end));
        let top = origin.y + row.top + line_height * visual as f32;
        let bounds = pixel_bounds(
            Bounds::from_corners(point(origin.x + left, top), point(origin.x + right, top + line_height)),
            layout.scale,
        );
        let look = looks.get(&span.id);
        painted.push(Painted {
            bounds,
            icon: Bounds::new(point(bounds.left() + pad, top + (line_height - icon) / 2.), size(icon, icon)),
            name: look.map_or("file", |chip| chip.icon),
            missing: look.is_none_or(|chip| chip.missing),
            hovered: hovered == Some(&span.id),
            radius: layout.scaled(radius::SMALL),
        });
        placed.push(Placed { id: span.id.clone(), bounds });
    }
    layout.chips = placed;
    painted
}

pub(super) fn paint_backs(chips: &[Painted], t: Theme, window: &mut Window) {
    for chip in chips {
        let back = if chip.missing { t.hover } else { t.accent_tint };
        let border = if chip.hovered && !chip.missing { t.accent } else { back };
        window.paint_quad(quad(chip.bounds, chip.radius, back, px(1.), border, BorderStyle::Solid));
    }
}

pub(super) fn paint_icons(chips: &[Painted], t: Theme, window: &mut Window, cx: &App) {
    for chip in chips {
        let color = if chip.missing { t.faint } else { t.accent_text };
        let painted =
            window.paint_svg(chip.icon, chip.name.into(), None, TransformationMatrix::unit(), color.into(), cx);
        if let Err(error) = painted {
            log::warn!("Couldn't paint the {} icon of a mention: {error:#}", chip.name);
        }
    }
}

impl TextArea {
    pub fn set_looks(&mut self, looks: HashMap<ItemId, Chip>, cx: &mut Context<Self>) {
        if self.looks == looks {
            return;
        }
        self.looks = looks;
        self.version += 1;
        self.refresh_find_hits();
        cx.notify();
    }

    pub fn referenced(&self) -> Vec<ItemId> {
        self.refs.ids().cloned().collect()
    }

    pub fn anchor(&self) -> Option<Bounds<Pixels>> {
        self.anchor
    }

    pub fn set_suggesting(&mut self, suggesting: bool) {
        self.suggesting = suggesting;
    }

    pub fn place_cursor(&mut self, offset: usize, cx: &mut Context<Self>) {
        let offset = offset.min(self.raw().len());
        if self.raw().is_char_boundary(offset) {
            self.move_to(offset, cx);
        }
    }

    pub fn reveal_mention(&mut self, id: &ItemId, cx: &mut Context<Self>) {
        let found = self.raw().char_indices().find(|(_, c)| self.refs.id(*c) == Some(id));
        if let Some((at, c)) = found {
            self.move_to(at + c.len_utf8(), cx);
        }
    }

    pub fn choose(&mut self, id: &ItemId, name: &str, cx: &mut Context<Self>) {
        let Some((at, _)) = self.asked.clone() else {
            return;
        };
        let Some(chip) = self.refs.add(id, name) else {
            return;
        };
        let range = at..self.cursor().max(at);
        self.write(range, &format!("{chip} "), Edit::Other, cx);
    }

    pub fn insert(&mut self, picks: &[(ItemId, String)], cx: &mut Context<Self>) {
        let chips: Vec<String> =
            picks.iter().filter_map(|(id, name)| self.refs.add(id, name)).map(String::from).collect();
        if chips.is_empty() {
            return;
        }
        let range = self.edit.selected();
        let glued = super::head(self.raw(), range.start).chars().next_back().is_some_and(|c| !c.is_whitespace());
        let text = format!("{}{} ", if glued { " " } else { "" }, chips.join(" "));
        self.write(range, &text, Edit::Other, cx);
    }

    pub fn insert_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.replace(self.edit.selected(), text, Edit::Other, cx);
    }

    pub fn dismiss(&mut self, cx: &mut Context<Self>) {
        let Some((at, _)) = self.asked.take() else {
            return;
        };
        self.dismissed = Some(at);
        cx.emit(AreaEvent::Suggest(None));
        cx.notify();
    }

    pub(super) fn suggestion_key(&mut self, keys: &Keystroke, cx: &mut Context<Self>) -> bool {
        let alt = keys.modifiers.alt && !keys.modifiers.control && !keys.modifiers.shift;
        let key = keys.key.as_str();
        match key {
            "up" => cx.emit(AreaEvent::Step(-1)),
            "down" => cx.emit(AreaEvent::Step(1)),
            _ if alt && crate::keys::matches_letter(key, 'k') => cx.emit(AreaEvent::Step(-1)),
            _ if alt && crate::keys::matches_letter(key, 'j') => cx.emit(AreaEvent::Step(1)),
            "enter" | "tab" => cx.emit(AreaEvent::Choose),
            "escape" => self.dismiss(cx),
            _ => return false,
        }
        true
    }

    pub(super) fn ask(&mut self, cx: &mut Context<Self>) {
        let found = if self.edit.selected().is_empty() { chips::query(self.raw(), self.cursor()) } else { None };
        let found = found.map(|(at, query)| (at, query.to_owned()));
        if found.as_ref().map(|(at, _)| *at) != self.dismissed {
            self.dismissed = None;
        }
        let asked = found.filter(|(at, _)| self.dismissed != Some(*at));
        if asked != self.asked {
            self.asked = asked;
            cx.emit(AreaEvent::Suggest(self.asked.as_ref().map(|(_, query)| query.clone())));
        }
    }

    pub(super) fn copy(&mut self, selected: Range<usize>, cx: &mut Context<Self>) {
        let Some(raw) = self.raw().get(selected) else {
            return;
        };
        let plain = self.refs.plain(raw);
        let item = if raw.chars().any(is_chip) {
            ClipboardItem::new_string_with_metadata(plain, self.refs.decode(raw))
        } else {
            ClipboardItem::new_string(plain)
        };
        cx.write_to_clipboard(item);
    }

    pub(super) fn paste(&mut self, selected: Range<usize>, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else {
            return cx.emit(AreaEvent::Paste);
        };
        let has_media = item
            .entries()
            .iter()
            .any(|entry| matches!(entry, ClipboardEntry::ExternalPaths(_) | ClipboardEntry::Image(_)));
        if has_media {
            return cx.emit(AreaEvent::Paste);
        }
        let text: String = item
            .entries()
            .iter()
            .filter_map(|entry| match entry {
                ClipboardEntry::String(string) => Some(string.text.as_str()),
                _ => None,
            })
            .collect();
        if text.is_empty() {
            return cx.emit(AreaEvent::Paste);
        }
        let stored = item.metadata().filter(|stored| crate::store::mention::plain(stored) == text);
        match stored {
            Some(stored) => {
                let encoded = self.refs.encode(&super::clean(stored));
                self.write(selected, &encoded, Edit::Other, cx);
            }
            None => self.replace(selected, &text, Edit::Other, cx),
        }
    }

    pub(super) fn press_selection(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) -> bool {
        let selected = self.edit.selected();
        if selected.is_empty() || !self.current().is_some_and(|layout| layout.in_selection(position)) {
            return false;
        }
        let Some(raw) = self.raw().get(selected) else {
            return false;
        };
        let mut ids = Vec::new();
        for ch in raw.chars() {
            if let Some(id) = self.refs.id(ch)
                && !ids.contains(id)
            {
                ids.push(id.clone());
            }
        }
        let only_chips = !ids.is_empty() && raw.chars().all(|c| is_chip(c) || c.is_whitespace());
        let text = self.refs.plain(raw);
        self.pressed_selection = Some((self.index_at(position), position));
        cx.emit(AreaEvent::PressSelection { text, ids, only_chips, position });
        true
    }

    pub(super) fn press_chip(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.current().and_then(|layout| layout.chip_at(position)).map(|chip| chip.id.clone()) else {
            return false;
        };
        self.pressed = Some((id.clone(), position));
        cx.emit(AreaEvent::Press { id, position });
        true
    }

    pub(super) fn release(&mut self, event: &MouseUpEvent, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.selecting) {
            cx.notify();
        }
        let slop = self.current().map_or(px(CLICK_SLOP), |layout| layout.scaled(CLICK_SLOP));
        if let Some((index, from)) = self.pressed_selection.take() {
            let still = (event.position.x - from.x).abs() <= slop && (event.position.y - from.y).abs() <= slop;
            if still {
                self.move_to(index, cx);
            }
            return;
        }
        let Some((id, from)) = self.pressed.take() else {
            return;
        };
        let still = (event.position.x - from.x).abs() <= slop && (event.position.y - from.y).abs() <= slop;
        let same = self.current().and_then(|layout| layout.chip_at(event.position)).is_some_and(|chip| chip.id == id);
        if still && same {
            cx.emit(AreaEvent::Open { id, reveal: event.modifiers.control });
        }
    }

    pub(super) fn hover_at(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        if self.selecting {
            return;
        }
        let found = self
            .current()
            .and_then(|layout| layout.chip_at(position))
            .map(|chip| Peek { id: chip.id.clone(), bounds: chip.bounds });
        if found.as_ref().map(|peek| &peek.id) == self.hovered.as_ref() {
            return;
        }
        self.hovered = found.as_ref().map(|peek| peek.id.clone());
        cx.emit(AreaEvent::Hover(found));
        cx.notify();
    }

    pub(super) fn unhover(&mut self, cx: &mut Context<Self>) {
        if self.hovered.take().is_some() {
            cx.emit(AreaEvent::Hover(None));
            cx.notify();
        }
    }
}
