use super::notes::{NotePeek, Picker};
use super::preview::Back;
use super::session::Grab;
use super::{Filter, Hovered, Screen, Shelf};
use crate::i18n::tr;
use crate::preview::{self, Loaded};
use crate::search::{Grade, Query};
use crate::store::{Item, ItemId, Origin, Payload, mention};
use crate::textarea::{AreaEvent, Chip, CopiedNote, Peek, label_fits};
use gpui::*;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

const COPY_SELECTION: &str = "note-selection";
const PEEK_DELAY: Duration = Duration::from_millis(350);

impl Shelf {
    pub(super) fn area_event(&mut self, event: &AreaEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            AreaEvent::Suggest(query) => self.suggest(query.as_deref(), cx),
            AreaEvent::Anchored => cx.notify(),
            AreaEvent::Step(delta) => self.step_pick(*delta, cx),
            AreaEvent::Choose => self.choose_pick(cx),
            AreaEvent::Hover(peek) => self.peek(peek.clone(), cx),
            AreaEvent::Open { id, reveal } => self.open_attachment(id, *reveal, window, cx),
            AreaEvent::Press { id, position } => self.press_attachment(id, *position),
            AreaEvent::Copy(stored) => self.copy_letter(self.letter(stored.clone()), COPY_SELECTION, cx),
            AreaEvent::PressSelection { stored, position } => self.press_selection(stored.clone(), *position),
            AreaEvent::Paste => {
                let target = self.note_target();
                self.paste_then(cx, move |shelf, payload, cx| shelf.attach_to(target, payload, cx));
            }
            AreaEvent::Url(url) => self.open_link(url.clone()),
            AreaEvent::Spell { version, range, word, bounds } => {
                self.open_spell_menu(*version, range.clone(), word.clone(), *bounds, cx)
            }
            AreaEvent::Find => self.open_note_find(window, cx),
        }
    }

    pub(super) fn chip_looks(&self, ids: &[ItemId]) -> HashMap<ItemId, Chip> {
        ids.iter()
            .filter_map(|id| {
                let item = self.store.item(id)?;
                let chip =
                    Chip { label: item.title.clone().into(), icon: item.icon(), missing: !self.catalog.exists(id) };
                Some((id.clone(), chip))
            })
            .collect()
    }

    pub(super) fn refresh_mentions(&mut self, cx: &mut Context<Self>) {
        let Some(area) = self.note_area() else {
            return;
        };
        let looks = self.chip_looks(&area.read(cx).referenced());
        area.update(cx, |area, cx| area.set_looks(looks, cx));
    }

    fn mention_hits(&self, query: &str) -> Vec<ItemId> {
        let current = self.previewed();
        let offered = |item: &&Item| !item.note() && !self.private(item) && current.as_ref() != Some(&item.id);
        let candidates = self.store.items().iter().filter(offered);
        let Some(query) = Query::parse(query) else {
            return candidates.map(|item| item.id.clone()).collect();
        };
        let mut graded: Vec<(usize, usize, &Item)> = candidates
            .enumerate()
            .filter_map(|(order, item)| {
                let grade = Grade::ALL.into_iter().position(|grade| query.find(&item.title, None, grade).is_some())?;
                Some((grade, order, item))
            })
            .collect();
        graded.sort_by_key(|(grade, order, _)| (*grade, *order));
        graded.into_iter().map(|(_, _, item)| item.id.clone()).collect()
    }

    fn suggest(&mut self, query: Option<&str>, cx: &mut Context<Self>) {
        let picker =
            query.map(|query| Picker { hits: self.mention_hits(query), chosen: 0, scroll: ScrollHandle::new() });
        let Some(note) = self.note_mut() else {
            return;
        };
        let active = picker.as_ref().is_some_and(|picker| !picker.hits.is_empty());
        note.picker = picker;
        note.area.update(cx, |area, _| area.set_suggesting(active));
        self.sync_animations(cx);
        cx.notify();
    }

    fn step_pick(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(picker) = self.note_mut().and_then(|note| note.picker.as_mut()) else {
            return;
        };
        let count = picker.hits.len();
        if count > 0 {
            picker.chosen = (picker.chosen as isize + delta).rem_euclid(count as isize) as usize;
            picker.scroll.scroll_to_item(picker.chosen);
            cx.notify();
        }
    }

    pub fn point_pick(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(picker) = self.note_mut().and_then(|note| note.picker.as_mut()) else {
            return;
        };
        if picker.chosen != index && index < picker.hits.len() {
            picker.chosen = index;
            cx.notify();
        }
    }

    fn choose_pick(&mut self, cx: &mut Context<Self>) {
        let chosen = self.note().and_then(|note| note.picker.as_ref()).and_then(|p| p.hits.get(p.chosen)).cloned();
        match chosen {
            Some(id) => self.pick_mention(&id, cx),
            None => {
                if let Some(area) = self.note_area() {
                    area.update(cx, |area, cx| area.dismiss(cx));
                }
            }
        }
    }

    pub fn pick_mention(&mut self, id: &ItemId, cx: &mut Context<Self>) {
        let (Some(area), Some(item)) = (self.note_area(), self.store.item(id)) else {
            return;
        };
        let title = item.title.clone();
        area.update(cx, |area, cx| area.choose(id, &title, cx));
        self.refresh_mentions(cx);
    }

    fn peek(&mut self, peek: Option<Peek>, cx: &mut Context<Self>) {
        let Some(note) = self.note_mut() else {
            return;
        };
        let hidden = note.hide_peek(cx);
        if let Some(peek) = peek {
            note.peeking = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(PEEK_DELAY).await;
                let _ = this.update(cx, |shelf, cx| shelf.guarded(cx, |shelf, cx| shelf.load_peek(peek, cx)));
            }));
        }
        if hidden {
            self.sync_animations(cx);
            cx.notify();
        }
    }

    fn load_peek(&mut self, peek: Peek, cx: &mut Context<Self>) {
        let Some(item) = self.store.item(&peek.id).cloned() else {
            return self.show_peek(peek, None, cx);
        };
        if item.editable() && label_fits(&item.title) && item.shown_text().is_some_and(|text| text.trim() == item.title)
        {
            return;
        }
        let services = self.services.clone();
        let loading = self.background_task(
            cx,
            move || Ok(preview::glance(&item, &*services)),
            |shelf, result, cx| {
                let loaded = result.unwrap_or_else(|error| {
                    log::warn!("Couldn't load the mention's card: {error:#}");
                    Loaded::failed()
                });
                shelf.show_peek(peek, Some(loaded), cx);
            },
        );
        if let Some(note) = self.note_mut() {
            note.peeking = Some(loading);
        }
    }

    fn show_peek(&mut self, Peek { id, bounds }: Peek, loaded: Option<Loaded>, cx: &mut Context<Self>) {
        if let Some(note) = self.note_mut() {
            note.peek = Some(NotePeek { id, bounds, loaded });
            self.sync_animations(cx);
            cx.notify();
        }
    }

    fn open_mention(&mut self, id: &ItemId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(note) = self.previewed() else {
            return;
        };
        if self.store.item(id).is_none() {
            return self.fail(tr().mention_gone, cx);
        }
        let cursor = self.note().map_or(0, |current| current.area.read(cx).cursor());
        self.show_preview(id.clone(), window, cx);
        if let Some(preview) = self.preview_mut().filter(|preview| preview.key == *id) {
            preview.back = Some(Back { note, cursor });
        }
    }

    pub fn back_to_note(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(back) = self.preview().and_then(|preview| preview.back.clone()) else {
            return false;
        };
        self.show_preview(back.note.clone(), window, cx);
        let Some(area) = self.note_area() else {
            return false;
        };
        area.update(cx, |area, cx| {
            area.place_cursor(back.cursor, cx);
            area.focus(window, cx);
        });
        true
    }

    pub fn turn_cited(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(key) = self.previewed() else {
            return;
        };
        let count = self.catalog.citing(&key).len();
        if let Some(preview) = self.preview_mut().filter(|_| count > 1) {
            preview.cited = (preview.cited as isize + delta).rem_euclid(count as isize) as usize;
            cx.notify();
        }
    }

    pub fn open_citing(&mut self, id: &ItemId, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.preview().filter(|preview| preview.key == *id).map_or(0, |preview| preview.cited);
        let citing = self.catalog.citing(id);
        let Some(note) = citing.get(shown).or(citing.first()).cloned() else {
            return;
        };
        self.show_preview(note, window, cx);
        if let Some(area) = self.note_area() {
            area.update(cx, |area, cx| {
                area.reveal_mention(id, cx);
                area.focus(window, cx);
            });
        }
    }

    fn show_on_shelf(&mut self, id: &ItemId, cx: &mut Context<Self>) {
        let Some(item) = self.store.item(id).cloned() else {
            return self.fail(tr().mention_gone, cx);
        };
        self.navigate(Screen::Shelf, cx);
        self.clear_search(cx);
        if !self.shows(self.filter(), &item) {
            self.set_filter(Filter::All, cx);
        }
        let Some(row) = self.visible_ids().iter().position(|other| *other == item.id) else {
            return;
        };
        self.selection.reset();
        self.selection.toggle(&item.id);
        self.hover.step_to(Hovered::Item(item.id.clone()));
        self.reveal_row(row / self.rows.get().columns.max(1));
        cx.notify();
    }

    pub fn open_attachment(&mut self, id: &ItemId, reveal: bool, window: &mut Window, cx: &mut Context<Self>) {
        if reveal && !self.store.item(id).is_some_and(|item| self.private(item)) {
            self.show_on_shelf(id, cx);
        } else {
            self.open_mention(id, window, cx);
        }
    }

    pub fn press_attachment(&mut self, id: &ItemId, position: Point<Pixels>) {
        if let Some(item) = self.existing_item(id) {
            self.session.press(vec![item], position);
        }
    }

    fn press_selection(&mut self, stored: String, position: Point<Pixels>) {
        let letter = self.letter(stored);
        if letter.only_files() {
            return self.session.press(letter.files(), position);
        }
        let items = vec![Item::snippet(self.store.storage(), letter.text())];
        let export = items.iter().cloned().chain(letter.files()).collect();
        self.session.press_grab(Grab { items, export, letter: Some(letter) }, position);
    }

    pub fn press_all_attachments(&mut self, position: Point<Pixels>) {
        let Some(key) = self.previewed() else {
            return;
        };
        let Some(note) = self.store.item(&key) else {
            return;
        };
        let items: Vec<Item> = note.attachment_ids().into_iter().filter_map(|id| self.existing_item(&id)).collect();
        if !items.is_empty() {
            self.session.press(items, position);
        }
    }

    fn note_target(&self) -> Option<(ItemId, Entity<crate::textarea::TextArea>)> {
        Some((self.previewed()?, self.note_area()?))
    }

    fn live_note_area(
        &self,
        target: Option<(ItemId, Entity<crate::textarea::TextArea>)>,
    ) -> Option<Entity<crate::textarea::TextArea>> {
        let (key, area) = target?;
        (self.previewed().as_ref() == Some(&key) && self.is_note_area(&area)).then_some(area)
    }

    pub fn attach_files(&mut self, cx: &mut Context<Self>) {
        let target = self.note_target();
        let services = self.services.clone();
        let title = tr().pick_files;
        self.dialog(
            cx,
            move || services.pick_files(title).map(|paths| (!paths.is_empty()).then_some(paths)),
            move |shelf, paths, cx| shelf.attach_to(target, Payload::Paths(paths), cx),
        );
    }

    pub(super) fn take_drop(&mut self, payload: Payload, cx: &mut Context<Self>) {
        if let Some(target) = self.note_target() {
            return self.attach_to(Some(target), payload, cx);
        }
        log::debug!("Drop goes to the shelf: {}", payload.describe());
        self.ingest(payload, cx);
    }

    fn attach_to(
        &mut self,
        target: Option<(ItemId, Entity<crate::textarea::TextArea>)>,
        payload: Payload,
        cx: &mut Context<Self>,
    ) {
        log::debug!("Attaching to the note: {}", payload.describe());
        match payload {
            Payload::Paths(paths) => {
                let paths = self.take_bundles(paths, cx);
                if !paths.is_empty() {
                    self.store.attach_paths(paths.clone());
                    self.mention_paths(target, &paths, cx);
                }
            }
            Payload::Stored(stored) => {
                let paths = stored.paths().to_vec();
                self.store.adopt(stored, Origin::Note);
                self.mention_paths(target, &paths, cx);
            }
            Payload::Text(text) => {
                if let Some(area) = self.live_note_area(target) {
                    area.update(cx, |area, cx| area.insert_text(&text, cx));
                }
            }
            Payload::Image(data) => {
                let mention =
                    move |shelf: &mut Self, path, cx: &mut Context<Self>| shelf.mention_paths(target, &[path], cx);
                self.save_image(data, Origin::Note, cx, mention)
            }
        }
    }

    fn mention_paths(
        &mut self,
        target: Option<(ItemId, Entity<crate::textarea::TextArea>)>,
        paths: &[PathBuf],
        cx: &mut Context<Self>,
    ) {
        let picks: Vec<(ItemId, String)> = paths
            .iter()
            .filter_map(|path| self.store.items().iter().find(|item| item.path == *path && !item.note()))
            .map(|item| (item.id.clone(), item.title.clone()))
            .collect();
        match self.live_note_area(target) {
            Some(area) if !picks.is_empty() => area.update(cx, |area, cx| area.insert(&picks, cx)),
            Some(_) => {}
            None => {
                let loose = self.store.loose_attachments(&HashSet::new());
                let left = picks.into_iter().map(|(id, _)| id).filter(|id| loose.contains(id)).collect();
                self.store.put_on_shelf(&left);
            }
        }
        self.items_changed(cx);
    }

    pub(crate) fn private(&self, item: &Item) -> bool {
        self.store.settings().private_attachments && item.attached
    }

    pub(super) fn with_attachments(&self, keys: &HashSet<ItemId>) -> HashSet<ItemId> {
        if !self.store.settings().private_attachments {
            return keys.clone();
        }
        let loose = self.store.loose_attachments(&HashSet::new());
        let freed = self.store.loose_attachments(keys).into_iter().filter(|id| !loose.contains(id));
        keys.iter().cloned().chain(freed).collect()
    }

    pub(super) fn drop_loose_attachments(&mut self, cx: &mut Context<Self>) {
        if !self.store.settings().private_attachments {
            return;
        }
        let mut loose = self.store.loose_attachments(&HashSet::new());
        if let Some(copied) = cx.try_global::<CopiedNote>() {
            for mention in mention::mentions(copied.stored()) {
                loose.remove(&mention.id);
            }
        }
        if !loose.is_empty() {
            self.store.remove(&loose);
            self.items_changed(cx);
        }
    }
}
