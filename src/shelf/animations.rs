use super::{Screen, Shelf};
use crate::guard;
use crate::preview::animation::{self, FULL_SIZE, Frame, Opened, Stream, may_animate};
use crate::store::{Item, Kind};
use crate::system::Services;
use anyhow::Result;
use futures::channel::oneshot;
use gpui::*;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

const MAX_SHELF_PLAYING: usize = 16;
const MAX_REELS_BYTES: u64 = 128 << 20;
const SIDE_STEP: u32 = 32;

#[derive(Clone)]
pub enum Picture {
    Frame(Arc<RenderImage>),
    Failed,
}

enum State {
    Loading,
    Static,
    Failed,
    Paused,
    Streaming { stream: Option<Stream>, delay: Duration, reel: Option<Reel> },
    Looping { reel: Reel, at: usize },
}

struct Reel {
    frames: Vec<Frame>,
    total: usize,
    bytes: u64,
}

impl Reel {
    fn fitting(stream: &Stream, side: u32, room: u64) -> Option<Self> {
        let total = stream.frames()?;
        let bytes = stream.frame_bytes(side).checked_mul(total as u64)?;
        (bytes <= room).then(|| Self { frames: Vec::with_capacity(total), total, bytes })
    }
}

struct Entry {
    picture: Option<Picture>,
    previous: Option<Arc<RenderImage>>,
    still: Option<Arc<RenderImage>>,
    side: u32,
    state: State,
    task: Option<Task<()>>,
}

impl Entry {
    fn loading() -> Self {
        Self { picture: None, previous: None, still: None, side: 0, state: State::Loading, task: None }
    }

    fn drop_images(&mut self, cx: &mut App) {
        if let Some(Picture::Frame(image)) = self.picture.take() {
            cx.drop_image(image, None);
        }
        if let Some(previous) = self.previous.take() {
            cx.drop_image(previous, None);
        }
    }

    fn replace_frame(&mut self, image: Arc<RenderImage>, cx: &mut App) {
        let old = match self.picture.replace(Picture::Frame(image)) {
            Some(Picture::Frame(old)) => Some(old),
            _ => None,
        };
        if let Some(old) = old
            && let Some(stale) = self.previous.replace(old)
        {
            cx.drop_image(stale, None);
        }
    }

    fn reel_bytes(&self) -> u64 {
        match &self.state {
            State::Streaming { reel: Some(reel), .. } | State::Looping { reel, .. } => reel.bytes,
            State::Streaming { reel: None, .. } | State::Loading | State::Static | State::Failed | State::Paused => 0,
        }
    }

    fn halt(&mut self) {
        match self.state {
            State::Streaming { .. } => {
                self.task = None;
                self.state = State::Paused;
            }
            State::Paused | State::Looping { .. } => self.task = None,
            State::Loading | State::Static | State::Failed => {}
        }
    }

    fn resize(&mut self, side: u32, cx: &mut App) {
        let suits = match &self.state {
            State::Looping { .. } => side <= self.side,
            State::Streaming { reel: None, .. } => side >= self.side,
            State::Streaming { .. } | State::Loading | State::Static | State::Failed | State::Paused => {
                side == self.side
            }
        };
        if suits {
            return;
        }
        if side > self.side
            && let Some(still) = self.still.clone()
        {
            self.replace_frame(still, cx);
        }
        self.side = side;
        if matches!(self.state, State::Streaming { .. } | State::Looping { .. }) {
            self.task = None;
            self.state = State::Paused;
        }
    }
}

pub struct Animations {
    services: Arc<dyn Services>,
    entries: HashMap<PathBuf, Entry>,
    playing: HashMap<PathBuf, u32>,
    active: bool,
}

impl Animations {
    pub fn new(services: Arc<dyn Services>) -> Self {
        Self { services, entries: HashMap::new(), playing: HashMap::new(), active: false }
    }

    pub fn active(&self) -> bool {
        self.active
    }

    pub fn picture(&self, path: &Path) -> Option<Picture> {
        self.entries.get(path).and_then(|entry| entry.picture.clone())
    }

    pub fn set_active(&mut self, active: bool, cx: &mut Context<Self>) {
        if self.active == active {
            return;
        }
        self.active = active;
        if !active {
            for entry in self.entries.values_mut() {
                entry.task = None;
                if matches!(entry.state, State::Streaming { .. } | State::Looping { .. }) {
                    entry.state = State::Paused;
                }
                if let Some(previous) = entry.previous.take() {
                    cx.drop_image(previous, None);
                }
            }
            return;
        }
        self.drive_playing(cx);
    }

    pub fn sync(
        &mut self,
        load: HashSet<PathBuf>,
        play: HashMap<PathBuf, u32>,
        keep: HashSet<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        let dropped: Vec<PathBuf> = self.entries.keys().filter(|path| !keep.contains(*path)).cloned().collect();
        for path in dropped {
            if let Some(mut entry) = self.entries.remove(&path) {
                entry.task = None;
                entry.drop_images(cx);
            }
        }
        self.playing = play;
        for (path, entry) in &mut self.entries {
            if !self.active || !self.playing.contains_key(path) {
                entry.halt();
            }
        }
        if !self.active {
            return;
        }
        for path in load {
            let needs_load = match self.entries.get(&path) {
                None => true,
                Some(entry) => matches!(entry.state, State::Loading) && entry.task.is_none(),
            };
            if needs_load {
                self.open_entry(path, cx);
            }
        }
        self.drive_playing(cx);
    }

    fn drive_playing(&mut self, cx: &mut Context<Self>) {
        let playing: Vec<(PathBuf, u32)> = self.playing.iter().map(|(path, side)| (path.clone(), *side)).collect();
        for (path, side) in playing {
            if let Some(entry) = self.entries.get_mut(&path) {
                entry.resize(side, cx);
            }
            self.drive(path, cx);
        }
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.playing.clear();
        for (_, mut entry) in self.entries.drain() {
            entry.task = None;
            entry.drop_images(cx);
        }
        cx.notify();
    }

    fn drive(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if !self.active {
            return;
        }
        match self.entries.get(&path) {
            None => self.open_entry(path, cx),
            Some(entry) if entry.task.is_some() => {}
            Some(entry) => match &entry.state {
                State::Static | State::Failed => {}
                State::Loading | State::Paused => self.open_entry(path, cx),
                State::Streaming { .. } | State::Looping { .. } => self.schedule_next(path, cx),
            },
        }
    }

    fn open_entry(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let (tx, loaded) = oneshot::channel();
        let source = path.clone();
        self.services.spawn(Box::new(move || {
            let _ = tx.send(guard::catch(move || animation::open(&source)));
        }));
        let target = path.clone();
        let task = cx.spawn(async move |this, cx| {
            let result = loaded.await.unwrap_or_else(|_| Err(guard::failure()));
            let _ = this.update(cx, |animations, cx| animations.finish_open(&target, result, cx));
        });
        let entry = self.entries.entry(path).or_insert_with(Entry::loading);
        entry.task = Some(task);
    }

    fn finish_open(&mut self, path: &Path, result: Result<Opened>, cx: &mut Context<Self>) {
        let room = MAX_REELS_BYTES.saturating_sub(self.entries.values().map(Entry::reel_bytes).sum());
        let side = self.playing.get(path).copied().filter(|_| self.active);
        let Some(entry) = self.entries.get_mut(path) else {
            return;
        };
        entry.task = None;
        match result {
            Ok(Opened::Static(image)) => {
                entry.replace_frame(image, cx);
                entry.state = State::Static;
                cx.notify();
            }
            Ok(Opened::Animated { first, stream }) => {
                entry.still = None;
                entry.replace_frame(first.image.clone(), cx);
                entry.state = match side {
                    Some(side) => {
                        entry.side = side;
                        let reel = Reel::fitting(&stream, side, room);
                        entry.still = reel.is_some().then_some(first.image);
                        State::Streaming { stream: Some(stream), delay: first.delay, reel }
                    }
                    None => State::Paused,
                };
                cx.notify();
                if side.is_some() {
                    self.schedule_next(path.to_path_buf(), cx);
                }
            }
            Err(error) => {
                log::warn!("Couldn't decode image {}: {error:#}", path.display());
                if entry.picture.is_none() {
                    entry.picture = Some(Picture::Failed);
                    entry.state = State::Failed;
                    cx.notify();
                } else {
                    entry.state = State::Static;
                }
            }
        }
    }

    fn schedule_next(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let Some(entry) = self.entries.get_mut(&path) else {
            return;
        };
        match &mut entry.state {
            State::Streaming { stream, delay, reel } => {
                let Some(stream) = stream.take() else {
                    return;
                };
                let (delay, side) = (*delay, if reel.is_some() { entry.side } else { FULL_SIZE });
                entry.task = Some(Self::decode_next(self.services.clone(), path, stream, delay, side, cx));
            }
            State::Looping { reel, at } => {
                let Some(delay) = reel.frames.get(*at).map(|frame| frame.delay) else {
                    return;
                };
                entry.task = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(delay).await;
                    let _ = this.update(cx, |animations, cx| animations.turn(&path, cx));
                }));
            }
            State::Loading | State::Static | State::Failed | State::Paused => {}
        }
    }

    fn decode_next(
        services: Arc<dyn Services>,
        path: PathBuf,
        mut stream: Stream,
        delay: Duration,
        side: u32,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        cx.spawn(async move |this, cx| {
            let started = cx.background_executor().now();
            let (tx, decoded) = oneshot::channel();
            services.spawn(Box::new(move || {
                let _ = tx.send(guard::catch(move || {
                    let frame = stream.next(side)?;
                    Ok((frame, stream))
                }));
            }));
            let result = decoded.await.unwrap_or_else(|_| Err(guard::failure()));
            let elapsed = cx.background_executor().now().saturating_duration_since(started);
            if let Some(wait) = delay.checked_sub(elapsed)
                && !wait.is_zero()
            {
                cx.background_executor().timer(wait).await;
            }
            let _ = this.update(cx, |animations, cx| animations.apply_frame(&path, result, cx));
        })
    }

    fn turn(&mut self, path: &Path, cx: &mut Context<Self>) {
        let Some(entry) = self.entries.get_mut(path) else {
            return;
        };
        entry.task = None;
        let State::Looping { reel, at } = &mut entry.state else {
            return;
        };
        *at = (*at + 1) % reel.frames.len().max(1);
        let Some(image) = reel.frames.get(*at).map(|frame| frame.image.clone()) else {
            return;
        };
        entry.replace_frame(image, cx);
        self.schedule_next(path.to_path_buf(), cx);
        cx.notify();
    }

    fn apply_frame(&mut self, path: &Path, result: Result<(Frame, Stream)>, cx: &mut Context<Self>) {
        let Some(entry) = self.entries.get_mut(path) else {
            return;
        };
        entry.task = None;
        let (frame, stream) = match result {
            Ok(decoded) => decoded,
            Err(error) => {
                log::warn!("Stopping animation {}: {error:#}", path.display());
                entry.state = State::Static;
                return;
            }
        };
        let reel = match std::mem::replace(&mut entry.state, State::Paused) {
            State::Streaming { reel, .. } => reel,
            State::Loading | State::Static | State::Failed | State::Paused | State::Looping { .. } => None,
        };
        let (image, delay) = (frame.image.clone(), frame.delay);
        entry.state = match reel {
            Some(mut reel) => {
                reel.frames.push(frame);
                if reel.frames.len() == reel.total {
                    State::Looping { at: reel.total - 1, reel }
                } else {
                    State::Streaming { stream: Some(stream), delay, reel: Some(reel) }
                }
            }
            None => State::Streaming { stream: Some(stream), delay, reel: None },
        };
        entry.replace_frame(image, cx);
        self.schedule_next(path.to_path_buf(), cx);
        cx.notify();
    }
}

impl Shelf {
    pub(crate) fn animations<'a>(&self, cx: &'a App) -> &'a Animations {
        self.animations.read(cx)
    }

    fn is_animated_image(&self, item: &Item) -> bool {
        item.kind == Kind::Image && may_animate(&item.path) && self.catalog.exists(&item.id)
    }

    pub(super) fn sync_animations(&mut self, cx: &mut Context<Self>) {
        let keep: HashSet<PathBuf> = self
            .store
            .items()
            .iter()
            .filter(|item| self.is_animated_image(item))
            .map(|item| item.path.clone())
            .collect();
        let (mut load, mut play) = (HashSet::new(), HashMap::new());
        if self.animations.read(cx).active() {
            match &self.screen {
                Screen::Shelf => {
                    let animated = |item: &&&Item| self.is_animated_image(item);
                    let items = self.visible_items();
                    load.extend(items.iter().filter(animated).map(|item| item.path.clone()));
                    let rows = self.rows.get();
                    let side = rows.side.max(1).next_multiple_of(SIDE_STEP);
                    let shown = rows.first * rows.columns..(rows.last * rows.columns).min(items.len());
                    let shown = items.get(shown).unwrap_or_default().iter().filter(animated);
                    play.extend(shown.take(MAX_SHELF_PLAYING).map(|item| (item.path.clone(), side)));
                }
                Screen::Preview(preview) => {
                    let shown = match &preview.note {
                        Some(note) => {
                            if note.picker.is_some() {
                                load.extend(keep.iter().cloned());
                            }
                            let attached = self.store.item(&preview.key).map(Item::attachment_ids).unwrap_or_default();
                            let attached = attached.iter().filter_map(|id| self.store.item(id));
                            load.extend(attached.filter(|i| self.is_animated_image(i)).map(|item| item.path.clone()));
                            note.peek.as_ref().map(|peek| &peek.id)
                        }
                        None => Some(&preview.key),
                    };
                    if let Some(item) = shown.and_then(|id| self.store.item(id)).filter(|i| self.is_animated_image(i)) {
                        load.insert(item.path.clone());
                        play.insert(item.path.clone(), FULL_SIZE);
                    }
                }
                Screen::Actions
                | Screen::Settings
                | Screen::Edit(_)
                | Screen::Share(_)
                | Screen::Hashes(_)
                | Screen::Qr(_)
                | Screen::Rename(_)
                | Screen::Media(_)
                | Screen::Password(_)
                | Screen::Waiting(_) => {}
            }
        }
        self.animations.update(cx, |animations, cx| animations.sync(load, play, keep, cx));
    }
}
