use super::{Page, Screen, Shelf};
use crate::guard;
use crate::preview::animation::{self, Frame, Opened, Stream, may_animate};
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

#[derive(Clone)]
pub enum Picture {
    Frame(Arc<RenderImage>),
    Failed,
}

enum State {
    Loading,
    Static,
    Failed,
    Animated { stream: Option<Stream>, delay: Duration },
}

struct Entry {
    picture: Option<Picture>,
    previous: Option<Arc<RenderImage>>,
    state: State,
    task: Option<Task<()>>,
}

impl Entry {
    fn loading() -> Self {
        Self { picture: None, previous: None, state: State::Loading, task: None }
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
}

pub struct Animations {
    services: Arc<dyn Services>,
    entries: HashMap<PathBuf, Entry>,
    playing: HashSet<PathBuf>,
    active: bool,
}

impl Animations {
    pub fn new(services: Arc<dyn Services>) -> Self {
        Self { services, entries: HashMap::new(), playing: HashSet::new(), active: false }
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
                if let State::Animated { stream, .. } = &mut entry.state {
                    *stream = None;
                }
                if let Some(previous) = entry.previous.take() {
                    cx.drop_image(previous, None);
                }
            }
            return;
        }
        let playing: Vec<PathBuf> = self.playing.iter().cloned().collect();
        for path in playing {
            self.drive(path, cx);
        }
    }

    pub fn sync(
        &mut self,
        load: HashSet<PathBuf>,
        play: HashSet<PathBuf>,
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
            if (!self.active || !self.playing.contains(path)) && matches!(entry.state, State::Animated { .. }) {
                entry.task = None;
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
        let playing: Vec<PathBuf> = self.playing.iter().cloned().collect();
        for path in playing {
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
        let action = match self.entries.get(&path) {
            None => Drive::Open,
            Some(entry) if entry.task.is_some() => Drive::None,
            Some(entry) => match &entry.state {
                State::Static | State::Failed => Drive::None,
                State::Loading | State::Animated { stream: None, .. } => Drive::Open,
                State::Animated { stream: Some(_), .. } => Drive::Next,
            },
        };
        match action {
            Drive::None => {}
            Drive::Open => self.open_entry(path, cx),
            Drive::Next => self.schedule_next(path, cx),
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
                entry.replace_frame(first.image, cx);
                entry.state = State::Animated { stream: Some(stream), delay: first.delay };
                if self.active && self.playing.contains(path) {
                    self.schedule_next(path.to_path_buf(), cx);
                }
                cx.notify();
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
        let State::Animated { stream, delay } = &mut entry.state else {
            return;
        };
        let Some(mut stream) = stream.take() else {
            return;
        };
        let delay = *delay;
        let services = self.services.clone();
        let target = path.clone();
        let task = cx.spawn(async move |this, cx| {
            let started = cx.background_executor().now();
            let (tx, decoded) = oneshot::channel();
            services.spawn(Box::new(move || {
                let _ = tx.send(guard::catch(move || {
                    let frame = stream.next()?;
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
            let _ = this.update(cx, |animations, cx| animations.apply_frame(&target, result, cx));
        });
        entry.task = Some(task);
    }

    fn apply_frame(&mut self, path: &Path, result: Result<(Frame, Stream)>, cx: &mut Context<Self>) {
        let Some(entry) = self.entries.get_mut(path) else {
            return;
        };
        entry.task = None;
        match result {
            Ok((frame, stream)) => {
                entry.replace_frame(frame.image, cx);
                entry.state = State::Animated { stream: Some(stream), delay: frame.delay };
                if self.active && self.playing.contains(path) {
                    self.schedule_next(path.to_path_buf(), cx);
                }
                cx.notify();
            }
            Err(error) => {
                log::warn!("Stopping animation {}: {error:#}", path.display());
                entry.state = State::Static;
            }
        }
    }
}

enum Drive {
    None,
    Open,
    Next,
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
        let (mut load, mut play) = (HashSet::new(), HashSet::new());
        if self.animations.read(cx).active() {
            match &self.screen {
                Screen::Shelf => {
                    let items: Vec<PathBuf> = self
                        .visible_items()
                        .into_iter()
                        .filter(|item| self.is_animated_image(item))
                        .map(|item| item.path.clone())
                        .collect();
                    let playing = self.shelf_playing(&items);
                    load.extend(items);
                    play.extend(playing);
                }
                Screen::Preview(preview) => match &preview.note {
                    Some(note) => {
                        if let Some(peek) = &note.peek
                            && let Some(item) = self.store.item(&peek.id)
                            && self.is_animated_image(item)
                        {
                            load.insert(item.path.clone());
                            play.insert(item.path.clone());
                        }
                        if note.picker.is_some() {
                            load.extend(keep.iter().cloned());
                        }
                    }
                    None => {
                        if let Some(item) = self.store.item(&preview.key)
                            && self.is_animated_image(item)
                        {
                            load.insert(item.path.clone());
                            play.insert(item.path.clone());
                        }
                    }
                },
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

    fn shelf_playing(&self, animated: &[PathBuf]) -> Vec<PathBuf> {
        if animated.len() <= MAX_SHELF_PLAYING {
            return animated.to_vec();
        }
        let rows = self.rows.get();
        let visible = self.visible_items();
        if rows.pitch > 0. {
            let scroll = self.scroll(Page::Shelf);
            let scrolled = -f32::from(scroll.offset().y);
            let height = f32::from(scroll.bounds().size.height).max(rows.pitch * 4.);
            let first = ((scrolled - rows.top) / rows.pitch).floor().max(0.) as usize;
            let last = ((scrolled - rows.top + height) / rows.pitch).ceil().max(0.) as usize;
            let start = first * rows.columns.max(1);
            let end = (last * rows.columns.max(1)).min(visible.len());
            let chosen: Vec<PathBuf> = visible
                .get(start..end)
                .unwrap_or_default()
                .iter()
                .filter(|item| self.is_animated_image(item))
                .take(MAX_SHELF_PLAYING)
                .map(|item| item.path.clone())
                .collect();
            if !chosen.is_empty() {
                return chosen;
            }
        }
        animated.iter().take(MAX_SHELF_PLAYING).cloned().collect()
    }
}
