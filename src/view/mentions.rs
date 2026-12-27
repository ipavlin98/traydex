use super::preview::{MONO, entry_icon};
use super::widgets::ItemHint;
use super::*;
use crate::preview::{Content, Entry, Line, Loaded};
use crate::shelf::{NoteFind, NotePeek, SpellMenu};
use crate::store::ItemId;
use crate::textarea::label_fits;

const WIDTH: f32 = 300.;
const SPELL_WIDTH: f32 = 200.;
const VISIBLE_ROWS: f32 = 7.;
const ROW: f32 = size::CONTROL;
const LIST_HEIGHT: f32 = ROW * VISIBLE_ROWS;
const MENU_PADDING: f32 = radius::LARGE - size::HAIRLINE - radius::SMALL;
const PICK_BADGE: f32 = glyph::XL;
const DETAIL_WIDTH: f32 = 96.;
const PEEK_IMAGE: f32 = 168.;
const PEEK_ROWS: usize = 6;
const GAP: f32 = space::XS;
const CITE_WIDTH: f32 = 160.;
const ATTACH_MAX_WIDTH: f32 = 148.;

fn floating(t: Theme, width: f32) -> Div {
    div()
        .w(rem(width))
        .flex()
        .flex_col()
        .rounded(rem(radius::LARGE))
        .border_1()
        .border_color(t.border_strong)
        .bg(t.surface)
}

fn peek_picture(source: ImageSource, natural: Option<Size<f32>>) -> (f32, Div) {
    let room = size(WIDTH - size::HAIRLINE * 2., PEEK_IMAGE);
    let fitted = natural.filter(|natural| natural.width > 0. && natural.height > 0.).map_or(room, |natural| {
        let ratio = (room.width / natural.width).min(room.height / natural.height).min(1.);
        natural.map(|side| side * ratio)
    });
    let height = fitted.height.max(glyph::COVER);
    let picture = div()
        .marked("mention-peek-picture")
        .w(rem(fitted.width))
        .h(rem(fitted.height))
        .child(img(source).size_full().object_fit(ObjectFit::Contain));
    (height, div().h(rem(height)).flex().items_center().justify_center().child(picture))
}

fn peek_rows() -> Div {
    div().flex().flex_col().p(rem(space::M))
}

fn peek_entries(t: Theme, entries: &[Entry]) -> (f32, Div) {
    let rows = entries.iter().take(PEEK_ROWS).map(|entry| {
        div()
            .flex()
            .items_center()
            .gap(rem(space::S))
            .child(icon(entry_icon(entry), t.muted, glyph::S))
            .child(div().min_w_0().truncate().child(entry.name.clone()))
    });
    let count = entries.len().min(PEEK_ROWS) as f32;
    let height = line::SMALL * count + space::M * (count - 1.) + space::M + space::L;
    (height, peek_rows().pb(rem(space::L)).gap(rem(space::M)).children(rows))
}

fn peek_text(t: Theme, lines: &[Line], mono: bool) -> (f32, Div) {
    let shown: Vec<_> = lines.iter().filter(|line| !line.text.trim().is_empty()).take(PEEK_ROWS).collect();
    let clamp = PEEK_ROWS / shown.len().max(1);
    let text = peek_rows()
        .text_color(t.text)
        .when(mono, |d| d.font_family(MONO))
        .children(shown.into_iter().map(|line| div().line_clamp(clamp).text_ellipsis().child(line.text.clone())));
    (line::SMALL * PEEK_ROWS as f32 + space::M * 2., text)
}

fn peek_caption(t: Theme, item: &Item, loaded: &Loaded) -> Option<Div> {
    match &loaded.content {
        Content::Missing => return Some(div().text_color(t.danger).child(tr().missing)),
        Content::Entries(entries) if entries.is_empty() => {
            return Some(div().text_color(t.muted).child(tr().empty_category));
        }
        Content::Failed => return Some(div().text_color(t.muted).child(tr().preview_failed)),
        _ => {}
    }
    let name =
        (!item.editable() && !label_fits(&item.title)).then(|| div().text_color(t.text).child(item.title.clone()));
    let detail = (!loaded.detail.is_empty()).then(|| div().truncate().child(loaded.detail.clone()));
    (name.is_some() || detail.is_some()).then(|| div().text_color(t.muted).children(name).children(detail))
}

fn place(around: Bounds<Pixels>, height: f32, window: &Window) -> (Point<Pixels>, gpui::Anchor) {
    let gap = scaled(GAP, window);
    let below = around.bottom() + gap;
    if below + scaled(height + GAP, window) <= window.viewport_size().height {
        (point(around.left(), below), gpui::Anchor::TopLeft)
    } else {
        (point(around.left(), around.top() - gap), gpui::Anchor::BottomLeft)
    }
}

fn horizontal_fades(t: Theme, scroll: ScrollHandle) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (offset, max) = (-scroll.offset().x, scroll.max_offset().x);
            let width = scaled(FADE, window).min(bounds.size.width / 2.);
            if Edge::Start.hidden(offset, max) {
                let left = Bounds::new(bounds.origin, size(width, bounds.size.height));
                window.paint_quad(gpui::fill(left, fade(t.bg, 270.)));
            }
            if Edge::End.hidden(offset, max) {
                let right = Bounds::new(point(bounds.right() - width, bounds.top()), size(width, bounds.size.height));
                window.paint_quad(gpui::fill(right, fade(t.bg, 90.)));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn floated(element: impl IntoElement, at: (Point<Pixels>, gpui::Anchor)) -> Deferred {
    deferred(anchored().position(at.0).anchor(at.1).snap_to_window_with_margin(px(space::XS)).child(element))
        .with_priority(1)
}

impl Shelf {
    pub(super) fn note_overlays(&self, t: Theme, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(note) = self.preview().and_then(|preview| preview.note.as_deref()) else {
            return Vec::new();
        };
        let mut overlays = Vec::new();
        if let (Some(picker), Some(anchor)) = (&note.picker, note.area.read(cx).anchor()) {
            let rows = picker.hits.len().clamp(1, VISIBLE_ROWS as usize) as f32;
            let height = ROW * rows + MENU_PADDING * 2.;
            let menu = self.mention_menu(t, &picker.hits, picker.chosen, &picker.scroll, cx);
            overlays.push(floated(menu, place(anchor, height, window)).into_any_element());
        } else if let Some(spell) = &note.spell {
            overlays.push(self.spell_menu(t, spell, window, cx));
        } else if let Some(peek) = &note.peek {
            overlays.push(self.peek_card(t, peek, window, cx));
        }
        overlays
    }

    fn spell_menu(&self, t: Theme, spell: &SpellMenu, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let rows = spell.suggestions.len() + 1;
        let height = ROW * rows as f32 + MENU_PADDING * 2. + if spell.suggestions.is_empty() { 0. } else { space::S };
        let items: Vec<AnyElement> =
            spell
                .suggestions
                .iter()
                .enumerate()
                .map(|(index, suggestion)| {
                    let replacement = suggestion.clone();
                    div()
                        .id(("spell-pick", index))
                        .marked(format!("spell-pick:{index}"))
                        .h(rem(ROW))
                        .px(rem(space::M))
                        .flex()
                        .items_center()
                        .rounded(rem(radius::SMALL))
                        .cursor_pointer()
                        .text_size(rem(text::SMALL))
                        .text_color(t.text)
                        .hover(move |s| s.bg(t.hover))
                        .child(div().min_w_0().truncate().child(suggestion.clone()))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.safe_listener(move |shelf, _, window, cx| {
                            shelf.apply_spell(replacement.clone(), window, cx)
                        }))
                        .into_any_element()
                })
                .collect();
        let add_row = div()
            .id("spell-add")
            .marked("spell-add")
            .h(rem(ROW))
            .px(rem(space::M))
            .flex()
            .items_center()
            .gap(rem(space::S))
            .rounded(rem(radius::SMALL))
            .cursor_pointer()
            .text_size(rem(text::SMALL))
            .text_color(t.muted)
            .hover(move |s| s.bg(t.hover).text_color(t.text))
            .child(icon("plus", t.muted, glyph::XS))
            .child(div().min_w_0().truncate().child(tr().add_to_dictionary))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.safe_listener(|shelf, _, window, cx| shelf.add_spell_word(window, cx)));
        let divider = (!items.is_empty()).then(|| div().my(rem(space::XS)).h(px(size::HAIRLINE)).bg(t.border));
        let card = floating(t, SPELL_WIDTH)
            .id("spell-menu")
            .marked("spell-menu")
            .p(rem(MENU_PADDING))
            .occlude()
            .on_mouse_down_out(cx.safe_listener(|shelf, _, _, cx| shelf.dismiss_spell_menu(cx)))
            .children(items)
            .children(divider)
            .child(add_row)
            .into_any_element();
        floated(card, place(spell.bounds, height, window)).into_any_element()
    }

    fn attachment_hint(&self, t: Theme, item: &Item, cx: &App) -> ItemHint {
        ItemHint {
            theme: t,
            picture: self.item_picture(item, cx),
            icon: item.icon(),
            title: item.title.clone().into(),
            meta: self.catalog().meta(&item.id).cloned(),
            keys: (!self.private(item)).then(|| Tip::muted(tr().mention_hint)),
        }
    }

    pub(super) fn note_attachments_strip(
        &self,
        t: Theme,
        item: &Item,
        scroll: &ScrollHandle,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let items: Vec<&Item> = item.attachment_ids().into_iter().filter_map(|id| self.store().item(&id)).collect();
        if items.is_empty() {
            return None;
        }
        let existing = items.iter().filter(|each| self.catalog().exists(&each.id)).count();
        let pills: Vec<AnyElement> = items
            .iter()
            .map(|attached| {
                let id = attached.id.clone();
                let press_id = id.clone();
                let exists = self.catalog().exists(&id);
                let tip = self.attachment_hint(t, attached, cx);
                div()
                    .id(SharedString::from(format!("note-attach-{id}")))
                    .marked(format!("note-attach:{id}"))
                    .h(rem(size::BUTTON))
                    .max_w(rem(ATTACH_MAX_WIDTH))
                    .flex_shrink_0()
                    .px(rem(space::S))
                    .flex()
                    .items_center()
                    .gap(rem(space::XS))
                    .rounded(rem(radius::SMALL))
                    .bg(if exists { t.surface } else { t.hover })
                    .border_1()
                    .border_color(t.border)
                    .cursor_pointer()
                    .text_size(rem(text::SMALL))
                    .text_color(if exists { t.text } else { t.faint })
                    .hover(move |s| s.bg(t.hover).border_color(t.border_strong))
                    .child(icon(attached.icon(), if exists { t.accent_text } else { t.faint }, glyph::XS))
                    .child(div().min_w_0().truncate().child(attached.title.clone()))
                    .tooltip(move |_, cx| cx.new(|_| tip.clone()).into())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.safe_listener(move |shelf, event: &MouseDownEvent, _, cx| {
                            shelf.press_attachment(&press_id, event.position);
                            cx.stop_propagation();
                        }),
                    )
                    .on_click(cx.safe_listener(move |shelf, event: &ClickEvent, window, cx| {
                        shelf.open_attachment(&id, event.modifiers().control, window, cx);
                    }))
                    .into_any_element()
            })
            .collect();
        let drag_all = (existing >= 2).then(|| {
            div()
                .id("note-drag-attachments")
                .marked("note-drag-attachments")
                .h(rem(size::BUTTON))
                .flex_shrink_0()
                .px(rem(space::S))
                .flex()
                .items_center()
                .gap(rem(space::XS))
                .rounded(rem(radius::SMALL))
                .bg(t.surface)
                .border_1()
                .border_color(t.border)
                .cursor_grab()
                .text_size(rem(text::SMALL))
                .text_color(t.muted)
                .hover(move |s| s.bg(t.hover).text_color(t.text).border_color(t.border_strong))
                .child(icon("grip", t.muted, glyph::XS))
                .child(format!("{} ({existing})", tr().drag_attachments))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.safe_listener(|shelf, event: &MouseDownEvent, _, cx| {
                        shelf.press_all_attachments(event.position);
                        cx.stop_propagation();
                    }),
                )
        });
        let wheel_scroll = scroll.clone();
        let strip_fades = horizontal_fades(t, scroll.clone());
        Some(
            bottom_bar(t)
                .marked("note-attachments")
                .justify_between()
                .gap(rem(space::S))
                .bg(t.bg)
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .on_scroll_wheel(cx.safe_listener(move |_, event: &ScrollWheelEvent, window, cx| {
                            let max = wheel_scroll.max_offset().x;
                            if max <= px(0.) {
                                return;
                            }
                            let delta = event.delta.pixel_delta(window.line_height());
                            let step = if delta.x != px(0.) { delta.x } else { delta.y };
                            if step != px(0.) {
                                let next = (wheel_scroll.offset().x + step).clamp(-max, px(0.));
                                wheel_scroll.set_offset(point(next, px(0.)));
                                cx.stop_propagation();
                                cx.notify();
                            }
                        }))
                        .child(
                            div()
                                .id("note-attachments-list")
                                .w_full()
                                .flex()
                                .items_center()
                                .gap(rem(space::XS))
                                .overflow_x_scroll()
                                .track_scroll(scroll)
                                .children(pills),
                        )
                        .child(strip_fades),
                )
                .children(drag_all),
        )
    }

    fn mention_menu(
        &self,
        t: Theme,
        hits: &[ItemId],
        chosen: usize,
        scroll: &ScrollHandle,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let rows: Vec<AnyElement> = hits
            .iter()
            .enumerate()
            .filter_map(|(index, id)| Some(self.mention_row(t, self.store().item(id)?, index == chosen, index, cx)))
            .collect();
        let list = if rows.is_empty() {
            div()
                .id("mention-list")
                .h(rem(ROW))
                .px(rem(space::M))
                .flex()
                .items_center()
                .text_size(rem(text::SMALL))
                .text_color(t.faint)
                .child(tr().nothing_found)
        } else {
            div()
                .id("mention-list")
                .marked("mention-list")
                .max_h(rem(LIST_HEIGHT))
                .flex()
                .flex_col()
                .overflow_y_scroll()
                .track_scroll(scroll)
                .children(rows)
        };
        floating(t, WIDTH)
            .id("mention-menu")
            .marked("mention-menu")
            .p(rem(MENU_PADDING))
            .occlude()
            .child(list)
            .into_any_element()
    }

    fn mention_row(&self, t: Theme, item: &Item, chosen: bool, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let id = item.id.clone();
        let detail = self.catalog().meta(&item.id).map(|meta| meta.detail.clone()).unwrap_or_default();
        div()
            .id(("mention-pick", index))
            .marked(format!("mention-pick:{index}"))
            .h(rem(ROW))
            .flex_shrink_0()
            .px(rem(space::XS))
            .flex()
            .items_center()
            .gap(rem(space::M))
            .rounded(rem(radius::SMALL))
            .cursor_pointer()
            .text_size(rem(text::SMALL))
            .text_color(if chosen { t.text } else { t.muted })
            .when(chosen, |d| d.bg(t.hover))
            .child(picture_badge(t, self.item_picture(item, cx), item.icon(), PICK_BADGE))
            .child(div().flex_1().min_w_0().truncate().child(item.title.clone()))
            .child(div().flex_shrink_0().max_w(rem(DETAIL_WIDTH)).truncate().text_color(t.faint).child(detail))
            .on_mouse_move(cx.safe_listener(move |shelf, _: &MouseMoveEvent, _, cx| shelf.point_pick(index, cx)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.safe_listener(move |shelf, _, _, cx| shelf.pick_mention(&id, cx)))
            .into_any_element()
    }

    fn peek_card(&self, t: Theme, peek: &NotePeek, window: &Window, cx: &App) -> AnyElement {
        let item = self.store().item(&peek.id);
        let body = item.zip(peek.loaded.as_ref()).and_then(|(item, loaded)| self.peek_body(t, item, loaded, cx));
        let content = peek.loaded.as_ref().map(|loaded| &loaded.content);
        let listing = matches!(content, Some(Content::Entries(entries)) if !entries.is_empty());
        let pictured = matches!(content, Some(Content::Image(_) | Content::Thumbnail(_)));
        let (caption_left, caption_y) = if listing { (space::L, space::M) } else { (space::M, space::S) };
        let height = body.as_ref().map_or(0., |(height, _)| *height) + line::SMALL + caption_y * 2.;
        let caption = match (item, &peek.loaded) {
            (Some(item), Some(loaded)) => peek_caption(t, item, loaded),
            _ => Some(div().text_color(t.faint).child(tr().mention_gone)),
        };
        let divided = body.is_some() && caption.is_some() && !pictured;
        let card = floating(t, WIDTH)
            .w_auto()
            .max_w(rem(WIDTH))
            .id("mention-peek")
            .marked("mention-peek")
            .overflow_hidden()
            .text_size(rem(text::SMALL))
            .line_height(rem(line::SMALL))
            .children(body.map(|(_, body)| body))
            .children(divided.then(|| div().mx(rem(space::XS)).h(px(size::HAIRLINE)).bg(t.border)))
            .children(caption.map(|caption| {
                caption
                    .marked("mention-peek-caption")
                    .pl(rem(caption_left))
                    .pr(rem(space::M))
                    .py(rem(caption_y))
            }))
            .into_any_element();
        floated(card, place(peek.bounds, height, window)).into_any_element()
    }

    fn peek_body(&self, t: Theme, item: &Item, loaded: &Loaded, cx: &App) -> Option<(f32, Div)> {
        match &loaded.content {
            Content::Image(natural) => Some(peek_picture(self.image_source(&item.path, cx)?, *natural)),
            Content::Thumbnail(Some(image)) => {
                let natural = image.size(0).map(|side| side.0 as f32);
                Some(peek_picture(ImageSource::Render(image.clone()), Some(natural)))
            }
            Content::Entries(entries) if !entries.is_empty() => Some(peek_entries(t, entries)),
            Content::Text { lines, mono } if !lines.is_empty() => Some(peek_text(t, lines, *mono)),
            _ => None,
        }
    }

    pub(super) fn cite_link(&self, t: Theme, item: &Item, cx: &mut Context<Self>) -> Option<AnyElement> {
        let notes: Vec<&Item> =
            self.catalog().citing(&item.id).iter().filter_map(|note| self.store().item(note)).collect();
        let shown = self.preview().map_or(0, |preview| preview.cited).min(notes.len().saturating_sub(1));
        let note = notes.get(shown)?;
        let names: Vec<&str> = notes.iter().map(|note| note.title.as_str()).collect();
        let position = (notes.len() > 1).then(|| format!("{} / {}", shown + 1, notes.len()));
        let key = item.id.clone();
        Some(
            div()
                .id("preview-cited")
                .marked("preview-cited")
                .flex_shrink_0()
                .max_w(rem(CITE_WIDTH))
                .flex()
                .items_center()
                .gap(rem(space::XS))
                .cursor_pointer()
                .text_color(t.muted)
                .hover(move |s| s.text_color(t.text))
                .child(icon("note", t.muted, glyph::S))
                .child(div().min_w_0().truncate().child(note.title.clone()))
                .children(position.map(|position| div().flex_shrink_0().text_color(t.faint).child(position)))
                .tooltip(hint(t, fill(tr().cited_in, names.join(", "))))
                .on_scroll_wheel(cx.safe_listener(|shelf, event: &ScrollWheelEvent, _, cx| {
                    let delta = event.delta.pixel_delta(px(1.)).y;
                    if delta != px(0.) {
                        shelf.turn_cited(if delta < px(0.) { 1 } else { -1 }, cx);
                    }
                    cx.stop_propagation();
                }))
                .on_click(cx.safe_listener(move |shelf, _, window, cx| shelf.open_citing(&key, window, cx)))
                .into_any_element(),
        )
    }

    pub(super) fn note_find_bar(&self, t: Theme, find: &NoteFind, window: &Window, cx: &mut Context<Self>) -> Div {
        let has_query = !find.input.read(cx).text().is_empty();
        let shown = if find.count == 0 { 0 } else { find.current.min(find.count - 1) + 1 };
        bottom_bar(t)
            .marked("note-find-bar")
            .justify_between()
            .gap(rem(BAR_GAP))
            .bg(t.surface)
            .child(self.search_input_field(t, &find.input, window, cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(rem(BUTTON_GAP))
                    .when(has_query, |d| {
                        d.child(
                            div()
                                .id("note-find-count")
                                .marked("note-find-count")
                                .text_size(rem(text::SMALL))
                                .text_color(t.muted)
                                .child(format!("{shown}/{}", find.count)),
                        )
                    })
                    .child(
                        icon_button(
                            t,
                            "note-find-close",
                            "close",
                            Tip::keys(tr().clear_search, &[tr().escape_key]),
                            false,
                        )
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.safe_listener(|shelf, _, window, cx| shelf.close_note_find(window, cx))),
                    ),
            )
    }
}
