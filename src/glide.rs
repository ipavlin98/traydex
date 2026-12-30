use gpui::{Pixels, px};
use std::time::{Duration, Instant};

const SETTLE: Duration = Duration::from_millis(40);
const FIRST_FRAME: Duration = Duration::from_millis(8);
const LONGEST_FRAME: Duration = Duration::from_millis(50);
const SETTLE_EPSILON: f32 = 0.5;

#[derive(Default)]
pub struct Glide {
    target: Option<Pixels>,
    written: Option<Pixels>,
    tick: Option<Instant>,
}

impl Glide {
    pub fn moving(&self) -> bool {
        self.target.is_some()
    }

    pub fn wheel(&mut self, current: Pixels, max: Pixels, delta: Pixels) {
        self.aim(current, (self.destination(current) + delta).clamp(-max, px(0.)));
    }

    pub fn destination(&self, current: Pixels) -> Pixels {
        self.target.filter(|_| self.written == Some(current)).unwrap_or(current)
    }

    pub fn aim(&mut self, current: Pixels, target: Pixels) {
        self.target = Some(target);
        self.written = Some(current);
    }

    pub fn step(&mut self, current: Pixels, now: Instant, speed: f32) -> Option<Pixels> {
        let Some(target) = self.target.filter(|_| self.written == Some(current)) else {
            self.target = None;
            self.tick = None;
            return None;
        };
        let elapsed = self.tick.map_or(FIRST_FRAME, |tick| now.saturating_duration_since(tick)).min(LONGEST_FRAME);
        let share = 1. - (-elapsed.as_secs_f32() / SETTLE.as_secs_f32()).exp();
        let gap = f32::from(target - current);
        let least = (speed * elapsed.as_secs_f32()).max(SETTLE_EPSILON);
        let next =
            if gap.abs() <= least { target } else { current + px(gap.signum() * (gap * share).abs().max(least)) };
        self.written = Some(next);
        if next == target {
            self.target = None;
            self.tick = None;
        } else {
            self.tick = Some(now);
        }
        Some(next)
    }
}

#[cfg(test)]
mod tests;
