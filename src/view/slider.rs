use super::colors::{along, fraction, snapped};
use super::widgets::Marked;
use crate::design::{radius, rem, scaled, size, snap, space, text};
use crate::shelf::{SafeListener, Shelf};
use crate::theme::Theme;
use gpui::{prelude::*, *};
use std::cell::Cell;
use std::rc::Rc;

const LABEL_WIDTH: f32 = 36.;
const TRACK_WIDTH: f32 = 128.;
const TRACK: f32 = 4.;
const CUT: f32 = 2.;
const KNOB: f32 = 14.;
const KNOB_GAP: f32 = 2.;

#[derive(Clone)]
struct Slide(&'static str);

#[derive(Clone, Copy)]
pub(super) struct Slider<T: 'static> {
    pub id: &'static str,
    pub current: T,
    pub stops: &'static [T],
    pub label: fn(T) -> SharedString,
    pub pick: fn(&mut Shelf, T, &mut Context<Shelf>),
}

fn nearest(share: f32, stops: usize) -> usize {
    (share * stops.saturating_sub(1) as f32).round() as usize
}

impl<T: Copy + PartialEq> Slider<T> {
    fn slide(
        &self,
        shelf: &mut Shelf,
        at: Point<Pixels>,
        bounds: Bounds<Pixels>,
        window: &Window,
        cx: &mut Context<Shelf>,
    ) {
        let (share, _) = fraction(at, bounds, scaled(KNOB / 2., window));
        if let Some(&value) = self.stops.get(nearest(share, self.stops.len()))
            && value != self.current
        {
            (self.pick)(shelf, value, cx);
        }
    }

    pub(super) fn render(self, t: Theme, cx: &mut Context<Shelf>) -> Div {
        let measured: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::default();
        let seen = measured.clone();
        let chosen = self.stops.iter().position(|stop| *stop == self.current).unwrap_or_default();
        let track = div()
            .id(self.id)
            .marked(format!("slider:{}", self.id))
            .relative()
            .w(rem(TRACK_WIDTH))
            .h(rem(size::CONTROL))
            .flex_shrink_0()
            .cursor_pointer()
            .child(canvas(move |bounds, _, _| seen.set(Some(bounds)), |_, _, _, _| {}).absolute().inset_0())
            .child(scale(t, chosen, self.stops.len()))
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
        div()
            .marked(self.id)
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(rem(space::M))
            .child(
                div()
                    .w(rem(LABEL_WIDTH))
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .text_right()
                    .text_size(rem(text::SMALL))
                    .text_color(t.muted)
                    .child((self.label)(self.current)),
            )
            .child(track)
    }
}

fn scale(t: Theme, chosen: usize, stops: usize) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let inset = scaled(KNOB / 2., window);
            let middle = bounds.center().y;
            let at = |stop: usize| {
                let share = stop as f32 / stops.saturating_sub(1).max(1) as f32;
                along(bounds.left(), bounds.size.width, inset, share)
            };
            let half = scaled(TRACK / 2., window);
            let round = scaled(radius::SMALL / 2., window);
            let bar = |from: Pixels, to: Pixels, window: &Window| {
                snapped(Bounds::from_corners(point(from, middle - half), point(to, middle + half)), window)
            };
            let knob = at(chosen);
            let rail = bar(bounds.left(), bounds.right(), window);
            window.paint_quad(fill(rail, t.border_strong).corner_radii(round));
            if chosen > 0 {
                let lit = bar(bounds.left(), knob, window);
                window.paint_quad(fill(lit, t.accent).corner_radii(round));
            }
            let pixel = window.scale_factor();
            let cut = px(snap(f32::from(scaled(CUT, window)), pixel));
            for stop in 1..stops.saturating_sub(1) {
                let left = px(snap(f32::from(at(stop) - cut / 2.), pixel));
                let gap = Bounds::new(point(left, rail.top()), gpui::size(cut, rail.size.height));
                window.paint_quad(fill(gap, t.bg));
            }
            let side = scaled(KNOB, window);
            let face = snapped(Bounds::centered_at(point(knob, middle), gpui::size(side, side)), window);
            let gap = scaled(KNOB_GAP, window);
            window.paint_quad(fill(face.dilate(gap), t.bg).corner_radii(side / 2. + gap));
            let ink = if chosen > 0 { t.accent } else { t.muted };
            window.paint_quad(fill(face, ink).corner_radii(side / 2.));
        },
    )
    .absolute()
    .inset_0()
}
