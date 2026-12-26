use super::Shelf;
use crate::store::ItemId;
use gpui::*;
use std::collections::HashMap;
use std::time::{Duration, Instant};

const TITLE_TIME: Duration = Duration::from_secs(10);
const BOTTOM_TIME: Duration = Duration::from_secs(5);
const COPIED_TIME: Duration = Duration::from_millis(1500);
const RISE: Duration = Duration::from_millis(180);
const FALL: Duration = Duration::from_millis(760);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Notice {
    Alert,
    Toast,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Title,
    Bottom,
}

impl Place {
    fn time(self) -> Duration {
        match self {
            Place::Title => TITLE_TIME,
            Place::Bottom => BOTTOM_TIME,
        }
    }
}

struct Shown {
    text: SharedString,
    left: Duration,
    since: Instant,
    task: Option<Task<()>>,
}

struct Pulse {
    start: Instant,
    from: HashMap<ItemId, f32>,
    _expiry: Task<()>,
}

impl Pulse {
    fn level(&self, key: &ItemId, now: Instant) -> f32 {
        let Some(&from) = self.from.get(key) else {
            return 0.;
        };
        let elapsed = now.saturating_duration_since(self.start);
        if elapsed < RISE {
            from + (1. - from) * ease_in_out(elapsed.div_duration_f32(RISE))
        } else {
            1. - ease_in_out((elapsed - RISE).div_duration_f32(FALL).min(1.))
        }
    }
}

#[derive(Default)]
pub struct Notices {
    alert: Option<Shown>,
    toast: Option<Shown>,
    held: Option<Notice>,
    copied: Option<SharedString>,
    copied_task: Option<Task<()>>,
    pulse: Option<Pulse>,
}

fn expire(cx: &mut Context<Notices>, notice: Notice, after: Duration) -> Task<()> {
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(after).await;
        let _ = this.update(cx, |notices, cx| notices.dismiss(notice, cx));
    })
}

impl Notices {
    fn slot(&mut self, notice: Notice) -> &mut Option<Shown> {
        match notice {
            Notice::Alert => &mut self.alert,
            Notice::Toast => &mut self.toast,
        }
    }

    pub fn alert(&self) -> Option<&SharedString> {
        self.alert.as_ref().map(|shown| &shown.text)
    }

    pub fn toast(&self) -> Option<&SharedString> {
        self.toast.as_ref().map(|shown| &shown.text)
    }

    pub fn copied(&self) -> Option<&SharedString> {
        self.copied.as_ref()
    }

    pub fn is_copied(&self, origin: &str) -> bool {
        self.copied.as_ref().is_some_and(|copied| copied == origin)
    }

    pub fn show(&mut self, notice: Notice, text: SharedString, place: Place, cx: &mut Context<Self>) {
        let left = place.time();
        let task = (self.held != Some(notice)).then(|| expire(cx, notice, left));
        *self.slot(notice) = Some(Shown { text, left, since: cx.background_executor().now(), task });
        cx.notify();
    }

    pub fn hold(&mut self, notice: Notice, held: bool, cx: &mut Context<Self>) {
        if held == (self.held == Some(notice)) {
            return;
        }
        self.held = held.then_some(notice);
        let now = cx.background_executor().now();
        let Some(shown) = self.slot(notice).as_mut() else {
            return;
        };
        if held {
            shown.left = shown.left.saturating_sub(now.saturating_duration_since(shown.since));
            shown.task = None;
        } else {
            shown.since = now;
            shown.task = Some(expire(cx, notice, shown.left));
        }
    }

    pub(super) fn dismiss(&mut self, notice: Notice, cx: &mut Context<Self>) {
        *self.slot(notice) = None;
        if self.held == Some(notice) {
            self.held = None;
        }
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.pulse = None;
        self.alert = None;
        self.toast = None;
        self.held = None;
        self.copied = None;
        self.copied_task = None;
        cx.notify();
    }

    pub(crate) fn pulsing(&self) -> bool {
        self.pulse.is_some()
    }

    pub(crate) fn highlighted(&self, key: &ItemId) -> bool {
        self.pulse.as_ref().is_some_and(|pulse| pulse.from.contains_key(key))
    }

    pub(super) fn stop_pulse(&mut self, cx: &mut Context<Self>) {
        if self.pulse.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn highlight(&mut self, keys: Vec<ItemId>, cx: &mut Context<Self>) {
        let start = cx.background_executor().now();
        let from = keys
            .into_iter()
            .map(|key| {
                let level = self.pulse.as_ref().map_or(0., |pulse| pulse.level(&key, start));
                (key, level)
            })
            .collect();
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(RISE + FALL).await;
            let _ = this.update(cx, |notices, cx| {
                notices.pulse = None;
                cx.notify();
            });
        });
        self.pulse = Some(Pulse { start, from, _expiry: task });
        cx.notify();
    }

    pub(super) fn flash(&mut self, origin: SharedString, cx: &mut Context<Self>) {
        self.copied = Some(origin);
        self.copied_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED_TIME).await;
            let _ = this.update(cx, |notices, cx| {
                notices.copied = None;
                cx.notify();
            });
        }));
        cx.notify();
    }
}

impl Shelf {
    pub(super) fn stop_pulse(&self, cx: &mut Context<Self>) {
        self.notices.update(cx, Notices::stop_pulse);
    }

    pub(crate) fn pulse_level(&self, key: &ItemId, cx: &Context<Self>) -> f32 {
        let notices = self.notices(cx);
        if !self.animation_effects {
            return if notices.highlighted(key) { 1. } else { 0. };
        }
        notices.pulse.as_ref().map_or(0., |pulse| pulse.level(key, cx.background_executor().now()))
    }
}
