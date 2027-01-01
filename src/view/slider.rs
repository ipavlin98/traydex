use super::colors::fraction;
use super::settings::DROPDOWN_MIN;
use super::widgets::Marked;
use crate::design::{radius, rem, scaled, size, snap, space, text};
use crate::shelf::{SafeListener, Shelf};
use crate::theme::Theme;
use gpui::{prelude::*, *};
use std::cell::Cell;
use std::rc::Rc;

const VALUE_WIDTH: f32 = 40.;
const VALUE_GAP: f32 = space::L;
const TRACK: f32 = 4.;
const KNOB: f32 = 14.;

#[derive(Clone)]
struct Slide(&'static str);

#[derive(Clone, Copy)]
pub(super) struct Slider {
    pub id: &'static str,
    pub current: u8,
    pub max: u8,
    pub label: fn(u8) -> SharedString,
    pub pick: fn(&mut Shelf, u8, &mut Context<Shelf>),
}

fn nearest(share: f32, max: u8) -> u8 {
    (share * f32::from(max)).round() as u8
}

impl Slider {
    fn slide(
        &self,
        shelf: &mut Shelf,
        at: Point<Pixels>,
        bounds: Bounds<Pixels>,
        window: &Window,
        cx: &mut Context<Shelf>,
    ) {
        let (share, _) = fraction(at, bounds, scaled(KNOB / 2., window));
        let value = nearest(share, self.max);
        if value != self.current {
            (self.pick)(shelf, value, cx);
        }
    }

    pub(super) fn render(self, t: Theme, cx: &mut Context<Shelf>) -> Div {
        let measured: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::default();
        let seen = measured.clone();
        let share = f32::from(self.current.min(self.max)) / f32::from(self.max);
        let track = div()
            .id(self.id)
            .marked(format!("slider:{}", self.id))
            .relative()
            .flex_1()
            .min_w_0()
            .h(rem(size::CONTROL))
            .cursor_pointer()
            .child(canvas(move |bounds, _, _| seen.set(Some(bounds)), |_, _, _, _| {}).absolute().inset_0())
            .child(scale(t, share))
            .on_mouse_down(
                MouseButton::Left,
                cx.safe_listener(move |shelf, event: &MouseDownEvent, window, cx| {
                    if let Some(bounds) = measured.get() {
                        self.slide(shelf, event.position, bounds, window, cx);
                    }
                }),
            )
            .on_drag(Slide(self.id), |_, _, _, cx| cx.new(|_| EmptyView))
            .on_drag_move(cx.safe_listener(move |shelf, event: &DragMoveEvent<Slide>, window, cx| {
                if event.drag(cx).0 == self.id {
                    self.slide(shelf, event.event.position, event.bounds, window, cx);
                }
            }));
        let value = div()
            .marked(format!("slider-value:{}", self.id))
            .w(rem(VALUE_WIDTH))
            .h(rem(size::BUTTON))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded(rem(radius::SMALL))
            .bg(t.hover)
            .whitespace_nowrap()
            .text_size(rem(text::SMALL))
            .child((self.label)(self.current));
        div()
            .marked(self.id)
            .w(rem(DROPDOWN_MIN))
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(rem(VALUE_GAP))
            .child(value)
            .child(track)
    }
}

fn scale(t: Theme, share: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let pixel = window.scale_factor();
            let at = |value: Pixels| px(snap(f32::from(value), pixel));
            let rail = at(scaled(TRACK, window));
            let overhang = at((scaled(KNOB, window) - rail) / 2.);
            let side = rail + overhang * 2.;
            let travel = (bounds.size.width - side).max(px(0.));
            let start = at(bounds.left());
            let knob = start + at(travel * share);
            let top = at(bounds.center().y - rail / 2.);
            let end = start + at(travel) + side;
            let round = rail / 2.;
            let bar = |from: Pixels, to: Pixels| Bounds::from_corners(point(from, top), point(to, top + rail));
            let joint = if knob > start { knob + px(1. / pixel) } else { knob };
            if knob > start {
                let radii = Corners { top_left: round, bottom_left: round, ..Default::default() };
                window.paint_quad(fill(bar(start, joint), t.accent).corner_radii(radii));
            }
            if knob + side < end {
                let radii = Corners { top_right: round, bottom_right: round, ..Default::default() };
                window.paint_quad(fill(bar(knob + side, end), t.border_strong).corner_radii(radii));
            }
            let face = Bounds::new(point(knob, top - overhang), gpui::size(side, side));
            let ink = if share > 0. { t.accent } else { t.muted };
            let beside = Bounds::from_corners(point(joint, top), point(face.right(), top + rail));
            let above = Bounds::from_corners(face.origin, point(face.right(), top));
            let below = Bounds::from_corners(point(knob, top + rail), face.bottom_right());
            for part in [above, beside, below] {
                window.with_content_mask(Some(ContentMask::new(part)), |window| {
                    window.paint_quad(fill(face, ink).corner_radii(side / 2.));
                });
            }
        },
    )
    .absolute()
    .inset_0()
}
