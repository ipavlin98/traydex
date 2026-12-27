use super::colors::fraction;
use super::widgets::Marked;
use crate::design::{rem, scaled, size, snap, space, text};
use crate::shelf::{SafeListener, Shelf};
use crate::theme::Theme;
use gpui::{prelude::*, *};
use std::cell::Cell;
use std::rc::Rc;

const LABEL_WIDTH: f32 = 36.;
const PITCH: f32 = 16.;
const TRACK: f32 = 4.;
const TICK_WIDTH: f32 = size::MARKER;
const TICK_HEIGHT: f32 = 4.;
const TICK_GAP: f32 = 2.;
const KNOB: f32 = 14.;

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
            .w(rem(PITCH * self.stops.len().saturating_sub(1) as f32 + KNOB))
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
            let pixel = window.scale_factor();
            let at = |value: Pixels| px(snap(f32::from(value), pixel));
            let sized = |design: f32, window: &Window| at(scaled(design, window));
            let (tick, rail) = (sized(TICK_WIDTH, window), sized(TRACK, window));
            let half = at((scaled(KNOB, window) - tick) / 2.);
            let side = half * 2. + tick;
            let first = at(bounds.left()) + half;
            let pitch = scaled(PITCH, window);
            let mark = |stop: usize| first + at(pitch * stop as f32);
            let top = at(bounds.center().y - rail / 2.);
            let knob_top = top + (rail - side) / 2.;
            let start = first - half;
            let end = mark(stops.saturating_sub(1)) + tick + half;
            let round = rail / 2.;
            let bar = |to: Pixels| Bounds::from_corners(point(start, top), point(to, top + rail));
            let ticks_top = at(knob_top + side + scaled(TICK_GAP, window));
            let tick_size = gpui::size(tick, sized(TICK_HEIGHT, window));
            window.paint_quad(fill(bar(end), t.border_strong).corner_radii(round));
            if chosen > 0 {
                window.paint_quad(fill(bar(mark(chosen) + tick), t.accent).corner_radii(round));
            }
            for stop in 0..stops {
                let color = if stop == chosen { t.muted } else { t.border_strong };
                window.paint_quad(fill(Bounds::new(point(mark(stop), ticks_top), tick_size), color));
            }
            let face = Bounds::new(point(mark(chosen) - half, knob_top), gpui::size(side, side));
            let ink = if chosen > 0 { t.accent } else { t.muted };
            window.paint_quad(fill(face, ink).corner_radii(side / 2.));
        },
    )
    .absolute()
    .inset_0()
}
