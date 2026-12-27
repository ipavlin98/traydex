use super::*;
use std::time::Instant;

const LEAD: f32 = 28.;
const TRAIL: f32 = 22.;
const REST: f32 = 0.12;

struct Spring {
    position: f32,
    velocity: f32,
    target: f32,
    frequency: f32,
}

impl Spring {
    fn new(position: f32) -> Self {
        Self { position, velocity: 0., target: position, frequency: LEAD }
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

struct Line {
    left: Spring,
    right: Spring,
    last: Instant,
}

impl Line {
    fn follow(&mut self, left: f32, right: f32, now: Instant) -> bool {
        let dt = now.saturating_duration_since(self.last).as_secs_f32();
        self.last = now;
        self.left.advance(dt);
        self.right.advance(dt);
        if (left, right) != (self.left.target, self.right.target) {
            let forward = left + right >= self.left.position + self.right.position;
            self.left.frequency = if forward { TRAIL } else { LEAD };
            self.right.frequency = if forward { LEAD } else { TRAIL };
            self.left.target = left;
            self.right.target = right;
        }
        self.left.moving() || self.right.moving()
    }
}

pub(super) fn guide(
    t: Theme,
    scroll: ScrollHandle,
    active: Option<usize>,
    line: usize,
    animated: bool,
) -> impl IntoElement {
    let buttons = lane_edges(&scroll);
    canvas(
        move |rail, window, cx| {
            let tab = scroll.bounds_for_item(active?)?;
            let area = scroll.bounds();
            let left = f32::from(tab.left() - area.left());
            let right = f32::from(tab.right() - area.left());
            let (left, right) = if animated {
                let now = cx.background_executor().now();
                let state = window.use_keyed_state(("tab-line", line), cx, |_, _| Line {
                    left: Spring::new(left),
                    right: Spring::new(right),
                    last: now,
                });
                state.update(cx, |line, _| {
                    if line.follow(left, right, now) {
                        window.request_animation_frame();
                    }
                    (line.left.position, line.right.position)
                })
            } else {
                (left, right)
            };
            let origin = area.left() + scroll.offset().x;
            let start = (origin + px(left)).max(area.left());
            let end = (origin + px(right)).min(area.right());
            let line = Bounds::from_corners(point(start, rail.top()), point(end, rail.bottom()));
            (end > start).then_some((line, area, lane_edges(&scroll)))
        },
        move |rail, indicator, window, _| {
            window.paint_quad(gpui::fill(rail, t.border));
            let Some((line, area, hidden)) = indicator else {
                return;
            };
            window.paint_quad(gpui::fill(line, t.text));
            window.with_content_mask(Some(ContentMask::new(line)), |window| {
                for ((edge, button), hidden) in Edge::BOTH.into_iter().zip(buttons).zip(hidden) {
                    if button || hidden {
                        let [solid, shade] = cover(window, area, edge, button, (rail.top(), rail.size.height));
                        window.paint_quad(gpui::fill(solid, t.border));
                        window.paint_quad(gpui::fill(shade, fade(t.border, fade_angle(edge))));
                    }
                }
            });
        },
    )
    .absolute()
    .left_0()
    .right_0()
    .bottom_0()
    .h(px(size::HAIRLINE))
}
