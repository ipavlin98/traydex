use super::colors::snapped;
use super::widgets::icon;
use crate::design::{scaled, snap};
use crate::icons::motion;
use gpui::{prelude::*, *};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

const DRAW: Duration = Duration::from_millis(320);
const TURN: Duration = Duration::from_millis(160);
const APPEAR_DELAY: Duration = Duration::from_millis(200);
const APPEAR: Duration = Duration::from_millis(180);
const SHOWN_AT_LEAST: Duration = Duration::from_millis(400);
const VANISH: Duration = Duration::from_millis(160);
const HALF_TURN: f32 = 0.5;
const REST: f32 = 0.02;
const LONGEST_FRAME: Duration = Duration::from_millis(24);
const CHANNEL: f32 = 255.;
pub(super) const GLIDE: Pace = Pace { lead: 28., trail: 22., tint: 20. };
pub(super) const FLIP: Pace = Pace { lead: 32., trail: 32., tint: 42. };

#[derive(Clone, Copy)]
pub(super) struct Pace {
    lead: f32,
    trail: f32,
    pub(super) tint: f32,
}

struct Spring {
    position: f32,
    velocity: f32,
    target: f32,
    frequency: f32,
}

impl Spring {
    fn new(position: f32, frequency: f32) -> Self {
        Self { position, velocity: 0., target: position, frequency }
    }

    fn moving(&self) -> bool {
        self.position != self.target || self.velocity != 0.
    }

    fn advance(&mut self, dt: f32) {
        if !self.moving() {
            return;
        }
        let offset = self.position - self.target;
        let slope = self.velocity + self.frequency * offset;
        let decay = (-self.frequency * dt).exp();
        self.position = self.target + decay * (offset + slope * dt);
        self.velocity = decay * (self.velocity - self.frequency * slope * dt);
        if (self.position - self.target).abs() <= REST && self.velocity.abs() <= REST * self.frequency * 0.5 {
            self.position = self.target;
            self.velocity = 0.;
        }
    }
}

fn step(last: &mut Instant, now: Instant) -> f32 {
    now.saturating_duration_since(std::mem::replace(last, now)).min(LONGEST_FRAME).as_secs_f32()
}

struct Stretch {
    left: Spring,
    right: Spring,
    last: Instant,
}

impl Stretch {
    fn follow(&mut self, (left, right): (f32, f32), pace: Pace, now: Instant) -> bool {
        let dt = step(&mut self.last, now);
        self.left.advance(dt);
        self.right.advance(dt);
        if (left, right) != (self.left.target, self.right.target) {
            let forward = left + right >= self.left.position + self.right.position;
            self.left.frequency = if forward { pace.trail } else { pace.lead };
            self.right.frequency = if forward { pace.lead } else { pace.trail };
            self.left.target = left;
            self.right.target = right;
        }
        self.left.moving() || self.right.moving()
    }
}

struct Tint {
    channels: [Spring; 4],
    last: Instant,
}

fn channels(color: Rgba) -> [f32; 4] {
    [color.r, color.g, color.b, color.a].map(|channel| channel * CHANNEL)
}

impl Tint {
    fn follow(&mut self, color: Rgba, now: Instant) -> bool {
        let dt = step(&mut self.last, now);
        let mut moving = false;
        for (channel, target) in self.channels.iter_mut().zip(channels(color)) {
            channel.advance(dt);
            channel.target = target;
            moving |= channel.moving();
        }
        moving
    }

    fn color(&self) -> Rgba {
        let [r, g, b, a] = self.channels.each_ref().map(|channel| (channel.position / CHANNEL).clamp(0., 1.));
        Rgba { r, g, b, a }
    }
}

pub(super) fn stretched(
    key: impl Into<ElementId>,
    span: (f32, f32),
    pace: Pace,
    animated: bool,
    window: &mut Window,
    cx: &mut App,
) -> (f32, f32) {
    if !animated {
        return span;
    }
    let now = cx.background_executor().now();
    let state = window.use_keyed_state(key, cx, |_, _| Stretch {
        left: Spring::new(span.0, pace.lead),
        right: Spring::new(span.1, pace.lead),
        last: now,
    });
    state.update(cx, |stretch, _| {
        if stretch.follow(span, pace, now) {
            window.request_animation_frame();
        }
        (stretch.left.position, stretch.right.position)
    })
}

pub(super) fn tinted(
    key: impl Into<ElementId>,
    color: Rgba,
    speed: f32,
    animated: bool,
    window: &mut Window,
    cx: &mut App,
) -> Rgba {
    if !animated {
        return color;
    }
    let now = cx.background_executor().now();
    let state = window.use_keyed_state(key, cx, |_, _| Tint {
        channels: channels(color).map(|channel| Spring::new(channel, speed)),
        last: now,
    });
    state.update(cx, |tint, _| {
        if tint.follow(color, now) {
            window.request_animation_frame();
        }
        tint.color()
    })
}

pub(super) struct Veil {
    shown: bool,
    from: f32,
    since: Instant,
    delay: Duration,
}

impl Veil {
    pub(super) fn hidden(now: Instant) -> Self {
        Self { shown: false, from: 0., since: now, delay: Duration::ZERO }
    }

    pub(super) fn follow(&mut self, shown: bool, animated: bool, now: Instant) -> (f32, bool) {
        let shown = shown || self.holding(now);
        if shown != self.shown {
            let (level, _) = self.level(animated, now);
            let delay = if shown && level == 0. { APPEAR_DELAY } else { Duration::ZERO };
            *self = Self { shown, from: level, since: now, delay };
        }
        self.level(animated, now)
    }

    fn holding(&self, now: Instant) -> bool {
        let elapsed = now.saturating_duration_since(self.since);
        self.shown && elapsed > self.delay && elapsed < self.delay + SHOWN_AT_LEAST
    }

    fn level(&self, animated: bool, now: Instant) -> (f32, bool) {
        let (target, full) = if self.shown { (1., APPEAR) } else { (0., VANISH) };
        let elapsed = now.saturating_duration_since(self.since);
        if elapsed < self.delay {
            return (self.from, true);
        }
        let progress = if animated { (elapsed - self.delay).div_duration_f32(full).min(1.) } else { 1. };
        let level = self.from + (target - self.from) * ease_in_out(progress);
        (level, level != target || self.holding(now))
    }
}

#[derive(Clone, Copy)]
struct Spot {
    bounds: Bounds<Pixels>,
    radius: Pixels,
    color: Rgba,
}

#[derive(Clone)]
pub(super) struct Marker {
    id: SharedString,
    spot: Rc<Cell<Option<Spot>>>,
    animated: bool,
}

impl Marker {
    pub(super) fn new(id: impl Into<SharedString>, animated: bool) -> Self {
        Self { id: id.into(), spot: Rc::default(), animated }
    }

    pub(super) fn spot(&self, outset: f32, radius: f32, color: Rgba) -> impl IntoElement + use<> {
        let spot = self.spot.clone();
        canvas(
            move |bounds, window, _| {
                let outset = px(snap(f32::from(scaled(outset, window)), window.scale_factor()));
                let bounds = snapped(bounds, window).dilate(outset);
                spot.set(Some(Spot { bounds, radius: scaled(radius, window), color }));
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    pub(super) fn layer(&self) -> impl IntoElement + use<> {
        let Self { id, spot, animated } = self.clone();
        canvas(
            |_, _, _| {},
            move |area, _, window, cx| {
                let Some(Spot { bounds, radius, color }) = spot.get() else {
                    return;
                };
                let edge = area.right();
                let span = (f32::from(bounds.left() - edge), f32::from(bounds.right() - edge));
                let ((left, right), color) = window.with_id(id, |window| {
                    (
                        stretched("span", span, GLIDE, animated, window, cx),
                        tinted("tint", color, GLIDE.tint, animated, window, cx),
                    )
                });
                let shape = Bounds::from_corners(
                    point(edge + px(left), bounds.top()),
                    point(edge + px(right.max(left)), bounds.bottom()),
                );
                window.paint_smooth_quad(fill(shape, color).corner_radii(radius));
            },
        )
        .absolute()
        .inset_0()
    }
}

pub(super) fn drawn(glyph: Svg, id: impl Into<ElementId>, name: &'static str, animated: bool) -> AnyElement {
    if !animated {
        return glyph.into_any_element();
    }
    glyph
        .with_animation(id, Animation::new(DRAW), move |glyph, progress| glyph.path(motion::path(name, progress)))
        .into_any_element()
}

pub(super) fn chevron(id: &'static str, open: bool, color: Rgba, size: f32, animated: bool) -> AnyElement {
    let glyph = icon("chevron", color, size);
    if !open {
        return glyph.into_any_element();
    }
    let turned =
        |glyph: Svg, progress: f32| glyph.with_transformation(Transformation::rotate(percentage(HALF_TURN * progress)));
    if !animated {
        return turned(glyph, 1.).into_any_element();
    }
    glyph.with_animation(id, Animation::new(TURN).with_easing(ease_out_quint()), turned).into_any_element()
}

#[cfg(test)]
mod tests;
