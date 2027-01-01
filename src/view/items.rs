use super::*;
use crate::store::{Location, Meta, shorten_path};

fn pulse_background(t: Theme, level: f32) -> Theme {
    if level <= 0. {
        return t;
    }
    let tint = Rgba { a: level, ..t.bg.blend(t.accent_tint) };
    Theme { bg: t.bg.blend(tint), hover: t.hover.blend(tint), ..t }
}

impl Shelf {
    fn card_keys(&self, item: &Item, command: Command) -> Vec<SharedString> {
        if self.page() == Page::Shelf && self.selection().ids().any(|id| *id != item.id) {
            return Vec::new();
        }
        self.keys(command)
    }

    pub(super) fn open_tip(&self, item: &Item) -> Tip {
        let tip = Tip::keys(tr().open, &self.card_keys(item, Command::Open));
        if item.kind == Kind::Link {
            tip
        } else {
            tip.line(Tip::keys(tr().reveal_in_folder, &[tr().ctrl_click]).or(&self.card_keys(item, Command::Reveal)))
        }
    }

    fn remove_tip(&self, item: &Item) -> Tip {
        let tip = Tip::keys(tr().remove, &self.card_keys(item, Command::Remove));
        if item.only_in_storage() && !self.store().settings().recycle {
            tip
        } else {
            tip.line(Tip::keys(tr().key_undo, &self.keys(Command::Undo)))
        }
    }

    pub(super) fn title(&self, t: Theme, item: &Item) -> StyledText {
        highlighted(t, item.title.clone(), self.catalog().hits(&item.id), Highlight::Current)
    }

    fn item_title(&self, t: Theme, item: &Item, width: f32, size: f32, covered: f32, window: &Window) -> Stateful<Div> {
        let pointer = !self.hovered().keyboard();
        let lit = self.hovered().lit(&Hovered::Item(item.id.clone()));
        let title = faded(t, width, self.title(t, item), if lit { t.hover } else { t.bg }, pointer, covered)
            .text_size(rem(size))
            .id(SharedString::from(format!("item-title-{}", item.id)))
            .marked(format!("item-title:{}", item.id));
        if measure(window, &item.title, size) > width - covered {
            title.tooltip(hint(t, item.title.clone()))
        } else {
            title
        }
    }

    fn item_events(&self, element: Stateful<Div>, item: &Item, cx: &mut Context<Self>) -> Stateful<Div> {
        let key = item.id.clone();
        let press_key = key.clone();
        let select_key = key.clone();
        let hover_key = key.clone();
        let point_key = key.clone();
        let reveal_key = key.clone();
        let quick_item = item.clone();
        let quick_id = copy_id(&key);
        element
            .cursor_pointer()
            .on_mouse_move(cx.safe_listener(move |shelf, _: &MouseMoveEvent, _, cx| shelf.point(&point_key, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.safe_listener(move |shelf, event: &MouseDownEvent, window, cx| {
                    window.focus(shelf.focus_handle(), cx);
                    shelf.press(&press_key, event, window, cx);
                    cx.stop_propagation();
                }),
            )
            .on_hover(cx.safe_listener(move |shelf, hovered: &bool, _, _| {
                shelf.hover(Hovered::Item(hover_key.clone()), *hovered)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.safe_listener(move |shelf, _: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    shelf.copy(vec![quick_item.clone()], quick_id.clone(), cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Middle,
                cx.safe_listener(move |shelf, _: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    shelf.open(&reveal_key, true, cx);
                }),
            )
            .on_click(cx.safe_listener(move |shelf, event: &ClickEvent, _, cx| {
                if event.click_count() < 2 {
                    shelf.select(&select_key, event.modifiers(), cx);
                }
            }))
    }

    fn item_buttons(&self, t: Theme, item: &Item, lit: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let key = item.id.clone();
        let open_key = key.clone();
        let remove_key = key.clone();
        let preview_key = key.clone();
        let stick_key = key.clone();
        let copy_item = item.clone();
        let copy_id = copy_id(&key);
        let copied = self.copied(&copy_id, cx);
        let stick_tip = if item.pinned { tr().unpin_item } else { tr().pin_item };
        div()
            .id("item-buttons")
            .marked(format!("item-buttons:{key}"))
            .flex()
            .gap(rem(BUTTON_GAP))
            .child(row_button(t, SharedString::from(format!("remove-{key}")), "close", self.remove_tip(item)).on_click(
                cx.safe_listener(move |shelf, _, _, cx| {
                    cx.stop_propagation();
                    shelf.remove(&remove_key, cx);
                }),
            ))
            .child(
                copy_button(
                    t,
                    copy_id.clone(),
                    copied,
                    Tip::keys(tr().copy, &self.card_keys(item, Command::Copy)).or(&[tr().right_click]),
                    t.bg,
                )
                .on_click(cx.safe_listener(move |shelf, _, _, cx| {
                    cx.stop_propagation();
                    shelf.copy(vec![copy_item.clone()], copy_id.clone(), cx);
                })),
            )
            .child(
                row_button(
                    t,
                    SharedString::from(format!("preview-{key}")),
                    "eye",
                    Tip::keys(tr().preview, &self.keys(Command::Preview)),
                )
                .on_click(cx.safe_listener(move |shelf, _, window, cx| {
                    cx.stop_propagation();
                    shelf.show_preview(preview_key.clone(), window, cx);
                })),
            )
            .child(row_button(t, SharedString::from(format!("open-{key}")), "open", self.open_tip(item)).on_click(
                cx.safe_listener(move |shelf, event: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    shelf.open(&open_key, event.modifiers().control, cx);
                }),
            ))
            .child(
                bare_button(
                    t,
                    SharedString::from(format!("stick-{key}")),
                    icon("pin", if item.pinned { t.accent } else { t.muted }, glyph::M),
                    Tip::keys(stick_tip, &self.card_keys(item, Command::Stick)),
                    false,
                    t.bg,
                )
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.safe_listener(move |shelf, _, _, cx| {
                    cx.stop_propagation();
                    shelf.toggle_stuck(&stick_key, cx);
                })),
            )
            .flex_shrink_0()
            .when(!lit, |d| d.invisible())
            .when(!self.hovered().keyboard(), |d| d.group_hover("row", |s| s.visible()))
    }

    fn pin_mark(&self, t: Theme, item: &Item, lit: bool) -> Option<Stateful<Div>> {
        item.pinned.then(|| {
            div()
                .id(SharedString::from(format!("pin-mark-{}", item.id)))
                .marked(format!("pin-mark:{}", item.id))
                .absolute()
                .top_0()
                .right_0()
                .child(div().size(rem(size::BUTTON)).flex().items_center().justify_center().child(icon(
                    "pin",
                    t.accent,
                    glyph::M,
                )))
                .when(lit, |d| d.invisible())
                .when(!self.hovered().keyboard(), |d| d.group_hover("row", |s| s.invisible()))
        })
    }

    fn item_state(&self, item: &Item) -> (bool, bool) {
        let selected = self.selection().contains(&item.id);
        let exists = self.catalog().meta(&item.id).is_none_or(|m| m.exists);
        (selected, exists)
    }

    fn cited_badge(&self, t: Theme, item: &Item) -> Option<Stateful<Div>> {
        let names: Vec<&str> = self
            .catalog()
            .citing(&item.id)
            .iter()
            .filter_map(|note| self.store().item(note).map(|note| note.title.as_str()))
            .collect();
        if names.is_empty() {
            return None;
        }
        Some(
            div()
                .id(SharedString::from(format!("cited-mark-{}", item.id)))
                .marked(format!("cited-mark:{}", item.id))
                .flex_shrink_0()
                .flex()
                .items_center()
                .child(icon("note", t.faint, glyph::XS))
                .tooltip(hint(t, fill(tr().cited_in, names.join(", ")))),
        )
    }

    fn item_detail(&self, t: Theme, item: &Item, text_width: f32, covered: f32, window: &Window) -> Div {
        let pointer = !self.hovered().keyboard();
        let lit = self.hovered().lit(&Hovered::Item(item.id.clone()));
        let cited = self.cited_badge(t, item);
        let detail_width = if cited.is_some() { (text_width - glyph::XS - space::XS).max(20.) } else { text_width };
        let visible = (detail_width - covered).max(0.);
        let meta = self.catalog().meta(&item.id);
        let exists = meta.is_none_or(|m| m.exists);
        let (text, tip) = match meta {
            Some(m) if !m.exists => {
                let text: SharedString = tr().missing.into();
                let tip = if item.only_in_storage() {
                    (measure(window, &text, text::CAPTION) > visible).then(|| text.clone())
                } else {
                    Some(fill(tr().missing_original, item.path.display()).into())
                };
                (text, tip)
            }
            Some(m) => detail(m, visible, window),
            None => (SharedString::default(), None),
        };
        div().flex().items_center().gap(rem(space::XS)).children(cited).child(
            faded(t, detail_width, text, if lit { t.hover } else { t.bg }, pointer, covered)
                .id(SharedString::from(format!("item-detail-{}", item.id)))
                .marked(format!("item-detail:{}", item.id))
                .flex_1()
                .min_w_0()
                .text_color(if exists { t.muted } else { t.danger })
                .when_some(tip, |d, tip| d.tooltip(hint(t, tip))),
        )
    }

    pub(super) fn row(
        &self,
        t: Theme,
        item: &Item,
        text_width: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let key = item.id.clone();
        let (selected, _) = self.item_state(item);
        let preview = if selected {
            badge_icon(t, "check", ICON_SIZE, true)
        } else {
            picture_badge(t, self.item_picture(item, cx), item.icon(), ICON_SIZE)
        };
        let pointer = !self.hovered().keyboard();
        let lit = self.hovered().lit(&Hovered::Item(key.clone()));
        let level = self.pulse_level(&key, cx);
        let row_theme = pulse_background(t, level);
        let row = div()
            .id(SharedString::from(format!("row-{key}")))
            .marked(format!("item:{key}"))
            .group("row")
            .h(rem(ROW_HEIGHT))
            .flex_shrink_0()
            .px(rem(space::PAGE))
            .flex()
            .items_center()
            .gap(rem(space::L))
            .when(level > 0., |d| d.bg(row_theme.bg))
            .when(pointer, |d| d.hover(move |s| s.bg(row_theme.hover)))
            .when(lit, |d| d.bg(row_theme.hover));
        self.item_events(row, item, cx)
            .child(preview)
            .child(
                subtitled(
                    subtitle_lift(cx),
                    self.item_title(row_theme, item, text_width, TEXT_SIZE, 0., window),
                    self.item_detail(row_theme, item, text_width, 0., window),
                )
                .flex_1()
                .min_w_0()
                .overflow_hidden(),
            )
            .child(
                div()
                    .relative()
                    .flex_shrink_0()
                    .child(self.item_buttons(t, item, lit, cx))
                    .children(self.pin_mark(t, item, lit)),
            )
    }

    pub(super) fn item_picture(&self, item: &Item, cx: &App) -> Option<ImageSource> {
        (item.kind == Kind::Image && self.catalog().exists(&item.id))
            .then(|| self.image_source(&item.path, cx))
            .flatten()
    }

    fn cover_text(&self, t: Theme, item: &Item) -> StyledText {
        match self.catalog().excerpt(&item.id) {
            Some(excerpt) => highlighted(t, excerpt.text.clone(), &excerpt.hits, Highlight::Current),
            None => {
                let text = item.shown_text().unwrap_or_default();
                StyledText::new(text.trim().chars().take(TILE_TEXT).collect::<String>())
            }
        }
    }

    pub(super) fn cover(&self, t: Theme, item: &Item, exists: bool, width: f32, height: f32, cx: &App) -> Div {
        let frame = div()
            .relative()
            .w_full()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .bg(t.surface)
            .border_b_1()
            .border_color(t.border);
        if !exists {
            return frame.flex().items_center().justify_center().child(icon(item.icon(), t.danger, TILE_FALLBACK));
        }
        match item.kind {
            Kind::Image => match self.image_source(&item.path, cx) {
                Some(source) => frame.child(img(source).size_full().object_fit(ObjectFit::Cover)),
                None => frame.flex().items_center().justify_center().child(icon(item.icon(), t.faint, TILE_FALLBACK)),
            },
            Kind::Text | Kind::Note => frame
                .child(
                    div()
                        .size_full()
                        .p(rem(space::M))
                        .overflow_hidden()
                        .text_size(rem(text::CAPTION))
                        .line_height(rem(line::CAPTION))
                        .text_color(t.muted)
                        .child(self.cover_text(t, item)),
                )
                .child(div().absolute().left_0().right_0().bottom_0().h(rem(TILE_TEXT_FADE)).bg(fade(t.surface, 180.))),
            Kind::Link => frame.child(
                div().size_full().px(rem(TILE_PADDING)).flex().items_center().justify_center().child(
                    div()
                        .max_w_full()
                        .truncate()
                        .text_size(rem(text::SMALL))
                        .text_color(t.muted)
                        .child(store::host(item.text.as_deref().unwrap_or_default()).to_string()),
                ),
            ),
            Kind::File | Kind::Folder => {
                let frame = frame.flex().items_center().justify_center();
                match self.catalog().thumbnail(&item.path) {
                    Some(image) => frame.child(
                        img(image)
                            .w(rem((width - TILE_THUMB_MARGIN * 2.) * TILE_THUMB_SCALE))
                            .h(rem((height - TILE_THUMB_MARGIN * 2.) * TILE_THUMB_SCALE))
                            .object_fit(ObjectFit::Contain),
                    ),
                    None => frame.child(icon(item.icon(), t.faint, TILE_FALLBACK)),
                }
            }
        }
    }

    pub(super) fn card(
        &self,
        t: Theme,
        item: &Item,
        width: f32,
        height: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let key = item.id.clone();
        let pointer = !self.hovered().keyboard();
        let lit = self.hovered().lit(&Hovered::Item(key.clone()));
        let scale = design::scale(window);
        let edge = design::device(size::HAIRLINE, window.scale_factor()) / scale;
        let text_width = (width - (design::snap(TILE_PADDING, scale) + edge) * 2.).max(20.);
        let (selected, exists) = self.item_state(item);
        let level = self.pulse_level(&key, cx);
        let t = if selected { pulse_background(t, level) } else { t };
        let tint = Rgba { a: if selected { 1. } else { level }, ..t.accent };
        let border = t.border.blend(tint);
        let hover_border = t.border_strong.blend(tint);
        let tile = div()
            .id(SharedString::from(format!("tile-{key}")))
            .marked(format!("item:{key}"))
            .group("row")
            .relative()
            .w(rem(width))
            .h(rem(height))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .rounded(rem(TILE_RADIUS))
            .border_1()
            .border_color(border)
            .bg(if lit { t.hover } else { t.bg })
            .overflow_hidden()
            .when(pointer, |d| d.hover(move |s| s.bg(t.hover).border_color(hover_border)));
        let cover = self.cover(t, item, exists, width - 2., height - TILE_FOOTER - 2., cx);
        let mark = selected
            .then(|| badge_icon(t, "check", TILE_BADGE, true).rounded(rem(TILE_OVERLAY_RADIUS - size::HAIRLINE)));
        let covered = if mark.is_some() { TILE_BADGE + TILE_BADGE_GAP } else { 0. };
        self.item_events(tile, item, cx)
            .child(cover)
            .child(
                div()
                    .h(rem(TILE_FOOTER))
                    .flex_shrink_0()
                    .px(rem(TILE_PADDING))
                    .py(rem(space::S))
                    .flex()
                    .flex_col()
                    .gap(rem(space::SUBTITLE))
                    .child(
                        self.item_title(t, item, text_width, CARD_TEXT_SIZE, covered, window)
                            .line_height(rem(line::SMALL)),
                    )
                    .child(
                        self.item_detail(t, item, text_width, covered, window)
                            .text_size(rem(text::CAPTION))
                            .line_height(rem(line::CAPTION)),
                    ),
            )
            .when_some(mark, |d, mark| {
                d.child(
                    mark.absolute()
                        .bottom(rem(TILE_BADGE_MARGIN))
                        .right(rem(TILE_PADDING))
                        .marked(format!("tile-badge:{key}")),
                )
            })
            .child(
                div()
                    .absolute()
                    .top(rem(TILE_INSET))
                    .right(rem(TILE_INSET))
                    .child(overlay(t, self.item_buttons(t, item, lit, cx)))
                    .children(self.pin_mark(t, item, lit).map(|mark| overlay(t, mark))),
            )
    }
}

fn placed(meta: &Meta, place: &str) -> String {
    format!("{} · {place}", meta.detail)
}

fn full_detail(meta: &Meta) -> String {
    match &meta.location {
        _ if !meta.exists => tr().missing.to_string(),
        None => meta.detail.clone(),
        Some(Location::Storage) => placed(meta, tr().only_in_traydex),
        Some(Location::Folder(folder)) => placed(meta, &folder.display().to_string()),
    }
}

pub(super) fn fitted_detail(meta: &Meta, size: f32, room: f32, window: &Window) -> String {
    match &meta.location {
        Some(Location::Folder(folder)) if meta.exists => {
            placed(meta, &shorten_path(folder, |place| measure(window, &placed(meta, place), size) <= room))
        }
        _ => full_detail(meta),
    }
}

fn detail(meta: &Meta, visible: f32, window: &Window) -> (SharedString, Option<SharedString>) {
    let full = full_detail(meta);
    let shown = fitted_detail(meta, text::CAPTION, (visible - FADE).max(0.), window);
    let clipped = shown != full || measure(window, &shown, text::CAPTION) > (visible - FADE * 0.5).max(0.);
    (shown.into(), clipped.then(|| full.into()))
}

fn overlay<E: Styled>(t: Theme, element: E) -> E {
    element
        .p(rem(TILE_OVERLAY_PADDING))
        .rounded(rem(TILE_OVERLAY_RADIUS))
        .bg(t.hover)
        .border_1()
        .border_color(t.border_strong)
}
