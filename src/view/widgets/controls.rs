use super::{Marked, Tip, badge_icon, hint, icon, measure_weighted};
use crate::design::{glyph, line, opacity, radius, rem, scaled, size, snap, space, text, units};
use crate::i18n::tr;
use crate::theme::Theme;
use crate::view::motion::{FLIP, stretched, tinted};
use gpui::{prelude::*, *};

const BUTTON_PADDING: f32 = space::L;
const BUTTON_TEXT: f32 = text::SMALL;
const SAFE_ZONE: &str = "safe-zone";
const SEGMENT: &str = "segment";
const GLYPH_BUTTON: &str = "glyph-button";
const SWITCH_WIDTH: f32 = 30.;
const SWITCH_HEIGHT: f32 = 18.;
const HEADING_WEIGHT: FontWeight = FontWeight::SEMIBOLD;

#[derive(Clone, Copy)]
enum Lit {
    Own,
    Zone,
}

pub(in crate::view) fn icon_button(
    t: Theme,
    id: impl Into<ElementId>,
    name: &'static str,
    tip: impl Into<Tip>,
    active: bool,
) -> Stateful<Div> {
    bare_button(t, id, icon(name, if active { t.text } else { t.muted }, glyph::M), tip, active, t.hover)
}

pub(in crate::view) fn bare_button(
    t: Theme,
    id: impl Into<ElementId>,
    glyph: impl IntoElement,
    tip: impl Into<Tip>,
    active: bool,
    hover: Rgba,
) -> Stateful<Div> {
    button_face(t, id, glyph, active, hover, Lit::Own).cursor_pointer().tooltip(hint(t, tip))
}

pub(in crate::view) fn glyph_button(
    t: Theme,
    id: impl Into<ElementId>,
    name: &'static str,
    tip: impl Into<Tip>,
) -> Stateful<Div> {
    let glyph = icon(name, t.muted, glyph::M).group_hover(GLYPH_BUTTON, move |s| s.text_color(t.text));
    button_shell(id, glyph).group(GLYPH_BUTTON).cursor_pointer().tooltip(hint(t, tip))
}

pub(in crate::view) fn reset_button(t: Theme, id: impl Into<ElementId>, tip: impl Into<Tip>) -> Stateful<Div> {
    glyph_button(t, id, "reset", tip)
}

fn button_shell(id: impl Into<ElementId>, glyph: impl IntoElement) -> Stateful<Div> {
    div()
        .id(id)
        .size(rem(size::BUTTON))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(rem(radius::SMALL))
        .child(glyph)
}

fn button_face(
    t: Theme,
    id: impl Into<ElementId>,
    glyph: impl IntoElement,
    active: bool,
    hover: Rgba,
    lit: Lit,
) -> Stateful<Div> {
    let face = button_shell(id, glyph).when(active, |d| d.bg(t.active));
    match lit {
        Lit::Own => face.hover(move |s| s.bg(hover)),
        Lit::Zone => face.group_hover(SAFE_ZONE, move |s| s.bg(hover)),
    }
}

pub(in crate::view) const fn edge_reach(height: f32, start: f32, end: f32) -> Edges<f32> {
    let vertical = (height - size::BUTTON) / 2.;
    Edges { top: vertical, right: end + size::HAIRLINE, bottom: vertical, left: start }
}

pub(in crate::view) fn zone_button(
    t: Theme,
    id: impl Into<ElementId>,
    name: &'static str,
    tip: impl Into<Tip>,
) -> Stateful<Div> {
    div()
        .id(id)
        .group(SAFE_ZONE)
        .flex()
        .flex_shrink_0()
        .cursor_pointer()
        .tooltip(hint(t, tip))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(button_face(t, "face", icon(name, t.muted, glyph::M), false, t.bg, Lit::Zone))
}

pub(in crate::view) fn zoned_row_button(
    t: Theme,
    id: impl Into<ElementId>,
    name: &'static str,
    tip: impl Into<Tip>,
    reach: Edges<f32>,
) -> Stateful<Div> {
    zone_button(t, id, name, tip)
        .mt(rem(-reach.top))
        .pt(rem(reach.top))
        .mr(rem(-reach.right))
        .pr(rem(reach.right))
        .mb(rem(-reach.bottom))
        .pb(rem(reach.bottom))
        .ml(rem(-reach.left))
        .pl(rem(reach.left))
}

pub(in crate::view) fn disabled_button(t: Theme, id: impl Into<ElementId>, name: &'static str) -> Stateful<Div> {
    button_shell(id, icon(name, t.border_strong, glyph::M)).cursor(CursorStyle::OperationNotAllowed)
}

pub(in crate::view) fn external_link(t: Theme, id: impl Into<ElementId>, text: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(rem(space::XS))
        .text_size(rem(text::SMALL))
        .text_color(t.accent_text)
        .cursor_pointer()
        .hover(|s| s.underline())
        .child(text)
        .child(icon("open", t.accent_text, glyph::XS))
}

pub(in crate::view) fn copy_button(
    t: Theme,
    id: impl Into<ElementId>,
    copied: bool,
    tip: Tip,
    hover: Rgba,
) -> Stateful<Div> {
    let (glyph, tip) = if copied {
        (icon("check", t.success, glyph::M), Tip::from(tr().copied))
    } else {
        (icon("copy", t.muted, glyph::M), tip)
    };
    bare_button(t, id, glyph, tip, false, hover).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

pub(in crate::view) fn row_button(
    t: Theme,
    id: impl Into<ElementId>,
    name: &'static str,
    tip: impl Into<Tip>,
) -> Stateful<Div> {
    bare_button(t, id, icon(name, t.muted, glyph::M), tip, false, t.bg)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

#[derive(Clone, Copy, PartialEq)]
pub(in crate::view) enum Look {
    Plain,
    Primary,
    Danger,
    Disabled,
}

impl Look {
    pub(in crate::view) fn primary_when(ready: bool) -> Self {
        if ready { Look::Primary } else { Look::Disabled }
    }

    pub(in crate::view) fn plain_when(ready: bool) -> Self {
        if ready { Look::Plain } else { Look::Disabled }
    }
}

pub(in crate::view) fn text_button(
    t: Theme,
    id: impl Into<ElementId>,
    label: &'static str,
    look: Look,
) -> Stateful<Div> {
    let (border, color) = match look {
        Look::Plain => (t.border_strong, t.text),
        Look::Primary => (t.accent, t.accent_text),
        Look::Danger => (t.danger, t.danger),
        Look::Disabled => (t.border_strong, t.faint),
    };
    div()
        .id(id)
        .h(rem(size::CONTROL))
        .px(rem(BUTTON_PADDING))
        .flex_shrink_0()
        .flex()
        .items_center()
        .rounded(rem(radius::SMALL))
        .border_1()
        .border_color(border)
        .text_color(color)
        .text_size(rem(BUTTON_TEXT))
        .map(
            |d| {
                if look == Look::Disabled {
                    d.cursor_default()
                } else {
                    d.cursor_pointer().hover(move |s| s.bg(t.hover))
                }
            },
        )
        .child(label)
}

pub(in crate::view) fn picked<E: Styled>(element: E, t: Theme) -> E {
    element.border_color(t.accent).bg(t.accent_tint)
}

pub(in crate::view) fn choice(
    t: Theme,
    id: impl Into<ElementId>,
    label: impl IntoElement,
    active: bool,
    enabled: bool,
) -> Stateful<Div> {
    let cell = div()
        .id(id)
        .flex_1()
        .min_w_0()
        .h(rem(size::CONTROL))
        .px(rem(space::M))
        .flex()
        .items_center()
        .justify_center()
        .rounded(rem(radius::CONTROL))
        .border_1()
        .text_size(rem(text::SMALL))
        .child(div().truncate().child(label));
    if active {
        return picked(cell, t).text_color(t.text);
    }
    cell.border_color(t.border)
        .text_color(if enabled { t.muted } else { t.faint })
        .when(enabled, |d| d.cursor_pointer().hover(move |s| s.bg(t.hover).text_color(t.text)))
}

pub(in crate::view) fn switch(t: Theme, id: impl Into<SharedString>, on: bool, animated: bool) -> Stateful<Div> {
    let id: SharedString = id.into();
    div()
        .id(id.clone())
        .marked(format!("switch:{id}"))
        .relative()
        .w(rem(SWITCH_WIDTH))
        .h(rem(SWITCH_HEIGHT))
        .flex_shrink_0()
        .cursor_pointer()
        .child(switch_face(t, on, animated))
}

fn switch_face(t: Theme, on: bool, animated: bool) -> impl IntoElement {
    let (track, knob) = if on { (t.accent, t.bg) } else { (t.border_strong, t.knob) };
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let scale = window.scale_factor();
            let whole = |value: Pixels| px(snap(f32::from(value), scale));
            let face = gpui::size(whole(scaled(SWITCH_WIDTH, window)), whole(scaled(SWITCH_HEIGHT, window)));
            let origin = point(whole(bounds.right() - face.width), whole(bounds.center().y - face.height / 2.));
            let bounds = Bounds::new(origin, face);
            let inset = whole(scaled(space::X2S, window));
            let side = bounds.size.height - inset * 2.;
            let start = if on { bounds.size.width - inset - side } else { inset };
            let span = (f32::from(start), f32::from(start + side));
            let (left, right) = stretched("knob", span, FLIP, animated, window, cx);
            let track = tinted("track-tint", track, FLIP.tint, animated, window, cx);
            let knob = tinted("knob-tint", knob, FLIP.tint, animated, window, cx);
            let shape = Bounds::from_corners(
                point(bounds.left() + px(left), bounds.top() + inset),
                point(bounds.left() + px(right.max(left)), bounds.bottom() - inset),
            );
            window.paint_quad(fill(bounds, track).corner_radii(bounds.size.height / 2.));
            window.paint_smooth_quad(fill(shape, knob).corner_radii(side / 2.));
        },
    )
    .absolute()
    .inset_0()
}

pub(in crate::view) fn segments(t: Theme) -> Div {
    div()
        .flex()
        .py(rem(space::X2S))
        .pr(rem(space::X2S))
        .rounded(rem(radius::CONTROL))
        .border_1()
        .border_color(t.border_strong)
}

pub(in crate::view) fn segment_base(t: Theme, id: impl Into<ElementId>, active: bool, face: Div) -> Stateful<Div> {
    let face = face
        .h(rem(size::BUTTON))
        .flex()
        .items_center()
        .rounded(rem(radius::CONTROL - space::X2S))
        .text_size(rem(text::SMALL))
        .text_color(if active { t.text } else { t.muted })
        .when(active, |d| d.bg(t.active))
        .when(!active, |d| d.group_hover(SEGMENT, move |s| s.bg(t.hover)));
    div().id(id).group(SEGMENT).flex().pl(rem(space::X2S)).cursor_pointer().child(face)
}

pub(in crate::view) fn dimmed<E: Styled>(element: E) -> E {
    element.opacity(opacity::DISABLED).cursor(CursorStyle::OperationNotAllowed)
}

pub(in crate::view) fn unmatched<E: Styled>(element: E) -> E {
    element.opacity(opacity::UNMATCHED)
}

pub(in crate::view) fn heading(
    t: Theme,
    mark: &'static str,
    icon: impl Into<SharedString>,
    title: impl IntoElement,
    subtitle: impl IntoElement,
) -> Div {
    let line = |height: f32| div().h(rem(height)).min_w_0().flex().items_center();
    div()
        .marked(format!("{mark}-header"))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(rem(space::XL))
        .child(badge_icon(t, icon, size::PAGE_BADGE, false))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(rem(space::SUBTITLE))
                .child(
                    line(line::TITLE)
                        .marked(format!("{mark}-title"))
                        .text_size(rem(text::TITLE))
                        .font_weight(HEADING_WEIGHT)
                        .child(title),
                )
                .child(
                    line(line::SMALL)
                        .marked(format!("{mark}-info"))
                        .text_size(rem(text::SMALL))
                        .text_color(t.muted)
                        .child(subtitle),
                ),
        )
}

pub(in crate::view) fn page(id: &'static str) -> Stateful<Div> {
    div()
        .id(SharedString::from(format!("{id}-page")))
        .px(rem(space::PAGE))
        .py(rem(space::XL))
        .flex()
        .flex_col()
        .gap(rem(space::BLOCK))
}

pub(in crate::view) fn popup_surface(t: Theme, id: impl Into<SharedString>, r: f32) -> Stateful<Div> {
    let id: SharedString = id.into();
    div()
        .id(id.clone())
        .marked(id)
        .flex()
        .flex_col()
        .rounded(rem(r))
        .border_1()
        .border_color(t.border_strong)
        .bg(t.surface)
}

pub(in crate::view) fn anchored_popup(anchor: gpui::Anchor, child: impl IntoElement) -> Deferred {
    deferred(anchored().anchor(anchor).snap_to_window_with_margin(px(space::XS)).child(child)).with_priority(1)
}

pub(in crate::view) fn heading_room(window: &Window) -> f32 {
    units(window.viewport_size().width, window) - (space::PAGE * 2. + size::PAGE_BADGE + space::XL)
}

pub(in crate::view) fn heading_title(
    t: Theme,
    id: &'static str,
    text: String,
    room: f32,
    window: &Window,
) -> Stateful<Div> {
    let clipped = measure_weighted(window, &text, text::TITLE, HEADING_WEIGHT) > room;
    div()
        .id(id)
        .child(crate::view::faded(t, room, text.clone(), t.bg, false, 0.))
        .when(clipped, |d| d.tooltip(hint(t, text)))
}
