use crate::design::{self, line, rem, space};
use crate::input::{Changed, caret_bounds, pixel_bounds};
use crate::store::ItemId;
use crate::theme::Theme;
use gpui::{prelude::*, *};
use std::cell::Cell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

const LINE_HEIGHT: f32 = line::TITLE;
const PADDING_X: f32 = space::PAGE;
const PADDING_Y: f32 = space::M;
const CARET_INSET: f32 = 2.;
const NEWLINE_WIDTH: f32 = 4.;

mod buffer;
mod chips;
mod handler;
mod history;
mod layout;
mod links;
mod rich;
mod words;

pub(crate) use buffer::EditBuffer;
pub(crate) use chips::{AreaEvent, Chip, Peek};
use chips::{Display, Refs};
pub(crate) use history::{Edit, History};
use layout::{Layout, stack};
use links::Painted;
use words::{clean, previous};
pub(crate) use words::{head, step, tail, word_around};

pub struct TextArea {
    focus: FocusHandle,
    edit: EditBuffer,
    placeholder: SharedString,
    version: usize,
    text_version: usize,
    goal: Option<Pixels>,
    history: History,
    layout: Option<Layout>,
    scroll: Pixels,
    reveal: bool,
    selecting: bool,
    extent: Rc<Cell<(Pixels, Pixels)>>,
    refs: Refs,
    looks: HashMap<ItemId, Chip>,
    misspelled: Vec<Range<usize>>,
    hovered: Option<ItemId>,
    pressed: Option<(ItemId, Point<Pixels>)>,
    pressed_selection: Option<(usize, Point<Pixels>)>,
    asked: Option<(usize, String)>,
    dismissed: Option<usize>,
    suggesting: bool,
    anchor: Option<Bounds<Pixels>>,
    find_query: String,
    find_hits: Vec<Range<usize>>,
    find_current: Option<usize>,
    reveal_display: Option<usize>,
    ctrl_held: bool,
}

impl EventEmitter<Changed> for TextArea {}
impl EventEmitter<AreaEvent> for TextArea {}

struct Frame {
    layout: Layout,
    find_rects: Vec<(Bounds<Pixels>, bool)>,
    selections: Vec<Bounds<Pixels>>,
    cursor: Option<Bounds<Pixels>>,
    placeholder: Option<ShapedLine>,
    chips: Vec<Painted>,
    tasks: Vec<rich::PlacedTask>,
    anchor: Option<Bounds<Pixels>>,
}

impl TextArea {
    pub fn new(text: &str, placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let mut refs = Refs::default();
        let edit = refs.encode(&clean(text));
        Self {
            focus: cx.focus_handle(),
            edit: EditBuffer::new(edit, 0),
            placeholder: placeholder.into(),
            version: 0,
            text_version: 0,
            goal: None,
            history: History::default(),
            layout: None,
            scroll: px(0.),
            reveal: false,
            selecting: false,
            extent: Rc::default(),
            refs,
            looks: HashMap::new(),
            misspelled: Vec::new(),
            hovered: None,
            pressed: None,
            pressed_selection: None,
            asked: None,
            dismissed: None,
            suggesting: false,
            anchor: None,
            find_query: String::new(),
            find_hits: Vec::new(),
            find_current: None,
            reveal_display: None,
            ctrl_held: false,
        }
    }

    pub fn matches_word(&self, version: usize, range: &Range<usize>, expected: &str) -> bool {
        self.text_version == version
            && range.start <= range.end
            && range.end <= self.raw().len()
            && self.raw().get(range.clone()) == Some(expected)
    }

    pub fn replace_word(
        &mut self,
        version: usize,
        range: Range<usize>,
        expected: &str,
        text: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.matches_word(version, &range, expected) {
            return false;
        }
        self.replace(range, text, Edit::Other, cx);
        true
    }

    pub fn text(&self) -> String {
        self.refs.decode(self.raw())
    }

    fn raw(&self) -> &str {
        self.edit.text()
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus, cx);
    }

    pub fn focus_end(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let end = self.raw().len();
        self.move_to(end, cx);
        window.focus(&self.focus, cx);
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus
    }

    pub fn focused(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
    }

    pub fn extent(&self) -> Rc<Cell<(Pixels, Pixels)>> {
        self.extent.clone()
    }

    fn current(&self) -> Option<&Layout> {
        self.layout.as_ref().filter(|layout| layout.version == self.version)
    }

    pub fn cursor(&self) -> usize {
        self.edit.cursor()
    }

    fn move_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        self.edit.move_to(offset);
        self.settle(cx);
    }

    fn select_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        self.edit.select_to(offset);
        self.settle(cx);
    }

    fn select(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        self.edit.select(range);
        self.settle(cx);
    }

    fn settle(&mut self, cx: &mut Context<Self>) {
        self.history.interrupt();
        self.goal = None;
        self.reveal = true;
        self.ask(cx);
        cx.notify();
    }

    fn travel(&mut self, offset: usize, extend: bool, cx: &mut Context<Self>) {
        if extend {
            self.select_to(offset, cx);
        } else {
            self.move_to(offset, cx);
        }
    }

    fn remember(&mut self, edit: Edit) {
        self.history.remember(edit, &self.edit);
    }

    pub fn spell_snapshot(&self) -> (usize, String) {
        let mut text = String::with_capacity(self.raw().len());
        for c in self.raw().chars() {
            if chips::is_chip(c) {
                for _ in 0..c.len_utf8() {
                    text.push(' ');
                }
            } else {
                text.push(c);
            }
        }
        (self.text_version, text)
    }

    pub fn set_misspelled(&mut self, version: usize, ranges: Vec<Range<usize>>, cx: &mut Context<Self>) {
        if version != self.text_version {
            return;
        }
        let raw = self.raw();
        let clean: Vec<Range<usize>> = ranges
            .into_iter()
            .filter(|range| {
                range.start < range.end
                    && range.end <= raw.len()
                    && raw.is_char_boundary(range.start)
                    && raw.is_char_boundary(range.end)
            })
            .collect();
        if clean != self.misspelled {
            self.misspelled = clean;
            cx.notify();
        }
    }

    #[cfg(test)]
    pub(crate) fn misspelled(&self) -> &[Range<usize>] {
        &self.misspelled
    }

    pub(super) fn shift_misspelled(&mut self, edited: &Range<usize>, inserted: usize) {
        let delta = inserted as isize - edited.len() as isize;
        self.misspelled.retain_mut(|range| {
            if range.end < edited.start {
                return true;
            }
            if range.start > edited.end {
                range.start = range.start.saturating_add_signed(delta);
                range.end = range.end.saturating_add_signed(delta);
                return range.start < range.end;
            }
            false
        });
    }

    pub(super) fn changed(&mut self, cx: &mut Context<Self>) {
        self.version += 1;
        self.text_version += 1;
        self.goal = None;
        self.reveal = true;
        self.refresh_find_hits();
        self.ask(cx);
        cx.emit(Changed);
        cx.notify();
    }

    fn restore(&mut self, redo: bool, cx: &mut Context<Self>) {
        if self.history.restore(redo, &mut self.edit) {
            self.misspelled.clear();
            self.changed(cx);
        }
    }

    fn replace(&mut self, range: Range<usize>, text: &str, edit: Edit, cx: &mut Context<Self>) {
        let text = chips::strip(&clean(text));
        self.write(range, &text, edit, cx);
    }

    fn write(&mut self, range: Range<usize>, text: &str, edit: Edit, cx: &mut Context<Self>) {
        if range.is_empty() && text.is_empty() {
            return;
        }
        self.remember(edit);
        self.shift_misspelled(&range, text.len());
        self.edit.replace(range, text);
        self.changed(cx);
    }

    fn erase(&mut self, forward: bool, words: bool, cx: &mut Context<Self>) {
        let mut range = self.edit.selected();
        let cursor = self.cursor();
        let before = head(self.raw(), cursor).chars().next_back();
        if range.is_empty() && !forward && !words && before.is_some_and(chips::is_chip) {
            let chip = cursor - before.map_or(0, char::len_utf8)..cursor;
            return self.write(chip, &chips::TRIGGER.to_string(), Edit::Other, cx);
        }
        if range.is_empty() {
            let cursor = self.cursor();
            let text = self.raw();
            let edge = step(text, cursor, forward, words);
            range = cursor.min(edge)..cursor.max(edge);
        }
        self.replace(range, "", Edit::Erasing, cx);
    }

    fn vertical(&mut self, rows: isize, extend: bool, cx: &mut Context<Self>) {
        let Some(layout) = self.current() else {
            return;
        };
        let at = layout.point(self.cursor());
        let x = self.goal.unwrap_or(at.x);
        let y = at.y + layout.line_height() * (rows as f32 + 0.5);
        let target = if y < px(0.) {
            0
        } else if y >= layout.height {
            self.raw().len()
        } else {
            layout.index(point(x, y))
        };
        self.travel(target, extend, cx);
        self.goal = Some(x);
    }

    fn page(&self) -> isize {
        self.layout.as_ref().map_or(1, |layout| ((layout.view() / layout.line_height()) as isize - 1).max(1))
    }

    fn row_edge(&self, end: bool) -> usize {
        let cursor = self.cursor();
        let Some(layout) = self.current() else {
            return if end { self.raw().len() } else { 0 };
        };
        let shown = layout.display.to_display(cursor);
        let Some(row) = layout.row(shown) else {
            return if end { self.raw().len() } else { 0 };
        };
        let local = shown - row.start;
        let visual = row.visual(local);
        let edge = if !end {
            row.start + row.edge(visual)
        } else if visual + 1 == row.rows() {
            row.start + row.edge(visual + 1)
        } else {
            row.start + previous(tail(&layout.display.text, row.start), row.edge(visual + 1))
        };
        layout.display.to_edit(edge)
    }

    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        let (control, shift) = (keys.modifiers.control, keys.modifiers.shift);
        if self.suggesting && self.suggestion_key(keys, cx) {
            return cx.stop_propagation();
        }
        let cursor = self.cursor();
        let selected = self.edit.selected();
        let collapsed = selected.is_empty();
        let end = self.raw().len();
        let key = keys.key.as_str();
        let letter = |ch| crate::keys::matches_letter(key, ch);
        match key {
            "backspace" => self.erase(false, control, cx),
            "delete" => self.erase(true, control, cx),
            "left" if control || shift || collapsed => self.travel(step(self.raw(), cursor, false, control), shift, cx),
            "left" => self.move_to(selected.start, cx),
            "right" if control || shift || collapsed => self.travel(step(self.raw(), cursor, true, control), shift, cx),
            "right" => self.move_to(selected.end, cx),
            "up" => self.vertical(-1, shift, cx),
            "down" => self.vertical(1, shift, cx),
            "pageup" => self.vertical(-self.page(), shift, cx),
            "pagedown" => self.vertical(self.page(), shift, cx),
            "home" if control => self.travel(0, shift, cx),
            "end" if control => self.travel(end, shift, cx),
            "home" => self.travel(self.row_edge(false), shift, cx),
            "end" => self.travel(self.row_edge(true), shift, cx),
            "enter" if self.edit.marked().is_none() => {
                if collapsed && let Some((range, text)) = rich::enter_list(self.raw(), cursor) {
                    self.write(range, &text, Edit::Other, cx);
                } else {
                    self.replace(selected, "\n", Edit::Other, cx);
                }
            }
            _ if control && !shift && !keys.modifiers.alt && letter('f') => cx.emit(AreaEvent::Find),
            _ if control && letter('a') => self.select(0..end, cx),
            _ if control && (letter('c') || letter('x')) => {
                if collapsed {
                    return;
                }
                self.copy(selected.clone(), cx);
                if letter('x') {
                    self.replace(selected, "", Edit::Other, cx);
                }
            }
            _ if control && letter('v') => self.paste(selected, cx),
            _ if control && shift && letter('z') => self.restore(true, cx),
            _ if control && letter('z') => self.restore(false, cx),
            _ if control && letter('y') => self.restore(true, cx),
            "enter" => {}
            _ => return,
        }
        cx.stop_propagation();
    }

    fn index_at(&self, position: Point<Pixels>) -> usize {
        let Some(layout) = self.current() else {
            return self.cursor();
        };
        layout.index(position - layout.origin())
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.pressed_selection = None;
        if let Some((range, checked)) = self
            .current()
            .and_then(|layout| layout.task_at(event.position))
            .map(|task| (task.edit_box.clone(), task.checked))
        {
            let replacement = if checked { "[ ]" } else { "[x]" };
            self.write(range, replacement, Edit::Other, cx);
            return cx.stop_propagation();
        }
        if event.modifiers.control
            && let Some(url) =
                self.current().and_then(|layout| layout.url_at(event.position)).map(|u| u.url.to_string())
        {
            cx.emit(AreaEvent::Url(url));
            return cx.stop_propagation();
        }
        if event.click_count == 1 && !event.modifiers.shift && self.press_selection(event.position, cx) {
            return cx.stop_propagation();
        }
        if self.press_chip(event.position, cx) {
            return cx.stop_propagation();
        }
        self.selecting = true;
        let index = self.index_at(event.position);
        match event.click_count {
            2 => self.select(word_around(self.raw(), index), cx),
            count if count > 2 => {
                let start = head(self.raw(), index).rfind('\n').map_or(0, |at| at + 1);
                let end = tail(self.raw(), index).find('\n').map_or(self.raw().len(), |at| index + at);
                self.select(start..end, cx);
            }
            _ if event.modifiers.shift => self.select_to(index, cx),
            _ => self.move_to(index, cx),
        }
        cx.stop_propagation();
    }

    fn drag_to(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        if self.selecting {
            self.select_to(self.index_at(position), cx);
        }
    }

    fn scroll_by(&mut self, event: &ScrollWheelEvent, window: &mut Window, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(design::scaled(LINE_HEIGHT, window));
        self.scroll -= delta.y;
        self.unhover(cx);
        cx.notify();
        cx.stop_propagation();
    }

    fn text_runs(
        &self,
        display: &Display,
        urls: &[Range<usize>],
        tasks: &[rich::Task],
        style: &TextStyle,
        t: Theme,
    ) -> Vec<TextRun> {
        let marked = self.edit.marked().map(|m| display.to_display(m.start)..display.to_display(m.end));
        let asked = self.asked.as_ref().map(|(at, _)| *at..self.cursor().max(*at));
        let misspelled: Vec<Range<usize>> = self
            .misspelled
            .iter()
            .filter(|range| asked.as_ref().is_none_or(|query| range.end <= query.start || range.start >= query.end))
            .map(|range| display.to_display(range.start)..display.to_display(range.end))
            .filter(|range| range.start < range.end)
            .collect();
        links::runs(display, links::Marks { marked, misspelled: &misspelled, urls, tasks }, style, t, &self.looks)
    }

    fn frame(&self, bounds: Bounds<Pixels>, focused: bool, t: Theme, window: &mut Window) -> Frame {
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line_height = design::scaled(LINE_HEIGHT, window);
        let width = (bounds.size.width - design::scaled(PADDING_X * 2., window)).max(px(10.));
        let display = Display::build(self.raw(), &self.refs, &self.looks);
        let url_spans = rich::urls(display.text.as_ref(), &display.spans);
        let task_list = rich::tasks(&display);
        let runs = self.text_runs(&display, &url_spans, &task_list, &style, t);
        let shaped = rich::shape_text(&display, &task_list);
        let lines = window.text_system().shape_text(shaped, font_size, &runs, Some(width), None).unwrap_or_default();
        let (rows, height) = stack(lines, line_height);
        let view = (bounds.size.height - design::scaled(PADDING_Y * 2., window)).max(line_height);
        let scale = window.scale_factor();
        let rem_size = window.rem_size();
        let mut layout = Layout {
            version: self.version,
            display,
            rows,
            chips: Vec::new(),
            tasks: Vec::new(),
            urls: Vec::new(),
            selections: Vec::new(),
            bounds,
            scroll: self.scroll,
            height,
            scale,
            rem: rem_size,
        };
        let mut scroll = self.scroll;
        if let Some(shown) = self.reveal_display {
            let at = layout.shown_point(shown);
            if at.y < scroll {
                scroll = at.y;
            }
            if at.y + line_height > scroll + view {
                scroll = at.y + line_height - view;
            }
        } else if self.reveal {
            let caret = layout.point(self.cursor());
            if caret.y < scroll {
                scroll = caret.y;
            }
            if caret.y + line_height > scroll + view {
                scroll = caret.y + line_height - view;
            }
        }
        layout.scroll = scroll.min((height - view).max(px(0.))).max(px(0.));
        let origin = layout.origin();
        let chips = links::place(&mut layout, origin, &self.looks, self.hovered.as_ref());
        let tasks = rich::place_tasks(&layout, origin, &task_list);
        layout.tasks = tasks.clone();
        layout.urls = rich::place_urls(&layout, origin, &url_spans);
        let mut find_rects = Vec::new();
        for (index, range) in self.find_hits.iter().enumerate() {
            let current = self.find_current == Some(index);
            for rect in rich::range_bounds(&layout, origin, range) {
                find_rects.push((rect, current));
            }
        }
        let collapsed = self.edit.selected().is_empty();
        let selections = if focused && !collapsed { self.selection_bounds(&layout, origin) } else { Vec::new() };
        layout.selections = selections.clone();
        let cursor = (focused && collapsed).then(|| {
            let at = layout.point(self.cursor());
            caret_bounds(
                point(origin.x + at.x, origin.y + at.y + layout.scaled(CARET_INSET)),
                line_height - layout.scaled(CARET_INSET * 2.),
                scale,
            )
        });
        let placeholder = self.raw().is_empty().then(|| {
            let text = self.placeholder.clone();
            let run = links::run(text.len(), &style, t.faint.into());
            window.text_system().shape_line(text.clone(), font_size, &[run], None)
        });
        let anchor =
            self.asked.as_ref().map(|(at, _)| Bounds::new(origin + layout.point(*at), size(px(1.), line_height)));
        Frame { layout, find_rects, selections, cursor, placeholder, chips, tasks, anchor }
    }

    fn selection_bounds(&self, layout: &Layout, origin: Point<Pixels>) -> Vec<Bounds<Pixels>> {
        let line_height = layout.line_height();
        let Range { start, end } = self.edit.selected();
        let (from, to) = (layout.display.to_display(start), layout.display.to_display(end));
        let mut rects = Vec::new();
        for row in &layout.rows {
            for visual in 0..row.rows() {
                let (a, b) = (row.start + row.edge(visual), row.start + row.edge(visual + 1));
                let last = visual + 1 == row.rows();
                let beyond = to > b;
                if from > b || to < a || (from == b && !last) {
                    continue;
                }
                let (left, right) = (from.max(a), to.min(b));
                if left == right && !beyond {
                    continue;
                }
                let x1 = row.x_in(visual, left - row.start);
                let x2 = match (beyond, last) {
                    (true, false) => row.x_in(visual, b - row.start),
                    (true, true) => row.x_in(visual, b - row.start) + layout.scaled(NEWLINE_WIDTH),
                    (false, _) => row.x_in(visual, right - row.start),
                };
                let y = origin.y + row.top + line_height * visual as f32;
                let corners = Bounds::from_corners(point(origin.x + x1, y), point(origin.x + x2, y + line_height));
                rects.push(pixel_bounds(corners, layout.scale));
            }
        }
        rects
    }
}

impl Render for TextArea {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.try_global::<Theme>().copied().unwrap_or_else(|| Theme::system(window.appearance()));
        let focused = self.focus.is_focused(window);
        let selecting = self.selecting;
        let link_cursor = self.ctrl_held || window.modifiers().control;
        let entity = cx.entity();
        let painter = entity.clone();
        div()
            .id("note-text")
            .track_focus(&self.focus)
            .size_full()
            .cursor(CursorStyle::IBeam)
            .line_height(rem(LINE_HEIGHT))
            .on_key_down(cx.listener(Self::key))
            .on_modifiers_changed(cx.listener(|area, event: &ModifiersChangedEvent, _, cx| {
                if area.ctrl_held != event.modifiers.control {
                    area.ctrl_held = event.modifiers.control;
                    cx.notify();
                }
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::right_mouse_down))
            .on_mouse_move(cx.listener(|area, event: &MouseMoveEvent, _, cx| {
                if area.ctrl_held != event.modifiers.control {
                    area.ctrl_held = event.modifiers.control;
                    cx.notify();
                }
                area.hover_at(event.position, cx);
            }))
            .on_hover(cx.listener(|area, hovered: &bool, _, cx| {
                if !*hovered {
                    area.ctrl_held = false;
                    area.unhover(cx);
                    cx.notify();
                }
            }))
            .on_scroll_wheel(cx.listener(Self::scroll_by))
            .child(
                canvas(
                    move |bounds, window, cx| {
                        let frame = entity.read(cx).frame(bounds, focused, t, window);
                        let hitboxes: Vec<(Hitbox, CursorStyle)> = if selecting {
                            Vec::new()
                        } else {
                            let urls = if link_cursor { frame.layout.urls.as_slice() } else { &[] };
                            frame
                                .layout
                                .chips
                                .iter()
                                .map(|chip| (chip.bounds, CursorStyle::PointingHand))
                                .chain(frame.layout.tasks.iter().map(|task| (task.bounds, CursorStyle::PointingHand)))
                                .chain(frame.selections.iter().map(|rect| (*rect, CursorStyle::OpenHand)))
                                .chain(urls.iter().map(|url| (url.bounds, CursorStyle::PointingHand)))
                                .map(|(rect, style)| (window.insert_hitbox(rect, HitboxBehavior::Normal), style))
                                .collect()
                        };
                        (frame, hitboxes)
                    },
                    move |bounds, (frame, hitboxes), window, cx| {
                        paint(frame, &hitboxes, bounds, &painter, t, window, cx)
                    },
                )
                .size_full(),
            )
    }
}

fn paint(
    frame: Frame,
    hitboxes: &[(Hitbox, CursorStyle)],
    bounds: Bounds<Pixels>,
    painter: &Entity<TextArea>,
    t: Theme,
    window: &mut Window,
    cx: &mut App,
) {
    let focus = painter.read(cx).focus.clone();
    window.handle_input(&focus, ElementInputHandler::new(bounds, painter.clone()), cx);
    let line_height = frame.layout.line_height();
    let origin = frame.layout.origin();
    for (hitbox, style) in hitboxes {
        window.set_cursor_style(*style, hitbox);
    }
    window.with_content_mask(Some(ContentMask::new(bounds)), |window| {
        links::paint_backs(&frame.chips, t, window);
        for &(rect, current) in &frame.find_rects {
            window.paint_quad(fill(rect, if current { t.selection } else { t.selection_faint }));
        }
        for selection in &frame.selections {
            window.paint_quad(fill(*selection, t.selection));
        }
        if let Some(placeholder) = &frame.placeholder {
            let _ = placeholder.paint(origin, line_height, TextAlign::Left, None, window, cx);
        }
        for row in &frame.layout.rows {
            let top = origin.y + row.top;
            let bottom = top + line_height * row.rows() as f32;
            if bottom < bounds.top() || top > bounds.bottom() {
                continue;
            }
            let _ = row.line.paint(point(origin.x, top), line_height, TextAlign::Left, None, window, cx);
        }
        rich::paint_tasks(&frame.tasks, t, window, cx);
        links::paint_icons(&frame.chips, t, window, cx);
        if let Some(cursor) = frame.cursor {
            window.paint_quad(fill(cursor, t.accent));
        }
    });
    let dragged = painter.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
        if phase == DispatchPhase::Bubble && event.pressed_button == Some(MouseButton::Left) {
            dragged.update(cx, |area, cx| area.drag_to(event.position, cx));
        }
    });
    let released = painter.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
            released.update(cx, |area, cx| area.release(event, cx));
        }
    });
    let max = (frame.layout.height - frame.layout.view()).max(px(0.));
    painter.update(cx, |area, cx| {
        area.extent.set((frame.layout.scroll, max));
        area.scroll = frame.layout.scroll;
        area.reveal = false;
        area.reveal_display = None;
        area.layout = Some(frame.layout);
        if area.anchor != frame.anchor {
            area.anchor = frame.anchor;
            cx.emit(AreaEvent::Anchored);
        }
    });
}

#[cfg(test)]
mod tests;
