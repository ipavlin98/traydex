use super::session::Grab;
use super::{COPY_SELECTED, Confirm, Filter, Hovered, Page, Screen, Selection, Shelf, copy_id, plugins};
use crate::design::snap;
use crate::i18n::{fill, tr};
use crate::letter::{Letter, Parcel};
use crate::store::{self, Item, ItemId, Layout, Origin, Payload, Store};
use crate::system::DragEnd;
use crate::textarea::CopiedNote;
use gpui::*;
use std::collections::HashSet;
use std::ops::Range;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Rows {
    pub columns: usize,
    pub first: usize,
    pub last: usize,
    pub side: u32,
    pub top: f32,
    pub pitch: f32,
    pub gap: f32,
}

impl Rows {
    pub fn snapped(columns: usize, top: f32, height: f32, gap: f32, scale: f32) -> Self {
        let (height, gap) = (snap(height, scale), snap(gap, scale));
        let side = (height * scale).ceil() as u32;
        Self { columns, first: 0, last: 0, side, top: snap(top, scale), pitch: height + gap, gap }
    }

    pub fn showing(self, rows: Range<usize>) -> Self {
        Self { first: rows.start, last: rows.end, ..self }
    }
}

impl Default for Rows {
    fn default() -> Self {
        Self { columns: 1, first: 0, last: 0, side: 0, top: 0., pitch: 0., gap: 0. }
    }
}

impl Shelf {
    pub(crate) fn store(&self) -> &Store {
        &self.store
    }

    pub(crate) fn selection(&self) -> &Selection {
        &self.selection
    }

    pub(crate) fn record_rows(&self, rows: Rows, cx: &mut Context<Self>) {
        if self.rows.replace(rows) == rows {
            return;
        }
        let shelf = cx.entity().downgrade();
        cx.defer(move |cx| {
            let _ = shelf.update(cx, |shelf, cx| shelf.guarded(cx, |shelf, cx| shelf.sync_animations(cx)));
        });
    }

    pub(super) fn reveal_row(&self, row: usize) {
        let rows = self.rows.get();
        let scroll = self.scroll(Page::Shelf);
        let view = f32::from(scroll.bounds().size.height);
        let top = if row == 0 { 0. } else { rows.top + row as f32 * rows.pitch };
        let bottom = rows.top + row as f32 * rows.pitch + rows.pitch - rows.gap;
        let scrolled = -f32::from(scroll.offset().y);
        let target = if top < scrolled {
            top
        } else if bottom > scrolled + view {
            bottom - view
        } else {
            return;
        };
        let target = target.clamp(0., f32::from(scroll.max_offset().y).max(0.));
        scroll.set_offset(point(px(0.), px(-target)));
    }

    pub(super) fn show_added(&mut self, filter: Filter, cx: &mut Context<Self>) {
        self.clear_search(cx);
        self.tabs.pick(filter);
        self.reveal_tab();
        self.navigate(Screen::Shelf, cx);
        self.items_changed(cx);
    }

    pub(super) fn added(&mut self, count: usize, cx: &mut Context<Self>) {
        self.show_added(Filter::All, cx);
        log::debug!("Added {count} item(s)");
    }

    pub(super) fn take_bundles(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) -> Vec<PathBuf> {
        let (bundles, paths): (Vec<_>, Vec<_>) = paths.into_iter().partition(|path| plugins::is_bundle(path));
        if !bundles.is_empty() {
            self.install_plugins(bundles, cx);
        }
        paths
    }

    pub(super) fn save_image(
        &self,
        data: store::ImageData,
        origin: Origin,
        cx: &mut Context<Self>,
        done: impl FnOnce(&mut Self, PathBuf, &mut Context<Self>) + 'static,
    ) {
        let storage = self.store.storage().clone();
        let workspace = self.store.workspace();
        self.background(
            cx,
            move || store::save_image(&storage, data),
            move |shelf, result, cx| match result {
                Ok((path, title)) => {
                    let workspace = shelf.store.destination(workspace);
                    shelf.store.add_image(workspace, path.clone(), title, origin);
                    if workspace == shelf.store.workspace() {
                        done(shelf, path, cx);
                    } else {
                        shelf.commit(cx);
                        cx.notify();
                    }
                }
                Err(error) => shelf.fail(fill(tr().add_failed, &error), cx),
            },
        );
    }

    pub(super) fn paste_then(
        &self,
        cx: &mut Context<Self>,
        done: impl FnOnce(&mut Self, Payload, &mut Context<Self>) + 'static,
    ) {
        let storage = self.store.storage().clone();
        self.after_update_then(
            move |desktop| desktop.paste(&storage),
            move |shelf, result, cx| match result {
                Ok(payload) => done(shelf, payload, cx),
                Err(error) => shelf.fail(error.to_string(), cx),
            },
            cx,
        );
    }

    pub(super) fn ingest(&mut self, payload: Payload, cx: &mut Context<Self>) {
        match payload {
            Payload::Paths(paths) => {
                let paths = self.take_bundles(paths, cx);
                if !paths.is_empty() {
                    let count = self.store.add_paths(paths);
                    self.added(count, cx);
                }
            }
            Payload::Stored(stored) => {
                let count = self.store.adopt(stored, Origin::Shelf);
                self.added(count, cx);
            }
            Payload::Text(text) => match self.store.add_text(text) {
                Ok(count) => self.added(count, cx),
                Err(error) => self.fail(fill(tr().add_failed, &error), cx),
            },
            Payload::Image(data) => self.save_image(data, Origin::Shelf, cx, |shelf, _, cx| shelf.added(1, cx)),
        }
    }

    pub fn paste(&mut self, cx: &mut Context<Self>) {
        self.paste_then(cx, |shelf, payload, cx| {
            log::debug!("Pasted {}", payload.describe());
            shelf.ingest(payload, cx);
        });
    }

    pub(super) fn selected_items(&self) -> Vec<Item> {
        self.store.items().iter().filter(|i| self.selection.contains(&i.id)).cloned().collect()
    }

    fn target_items(&self) -> Vec<Item> {
        if self.selection.is_empty() {
            self.visible_items().into_iter().cloned().collect()
        } else {
            self.selected_items()
        }
    }

    pub fn copy(&mut self, items: Vec<Item>, origin: impl Into<SharedString>, cx: &mut Context<Self>) {
        if items.is_empty() {
            return;
        }
        let texts: Option<Vec<_>> = items.iter().map(|item| item.text.as_deref()).collect();
        match texts {
            Some(texts) => self.copy_letter(self.letter(texts.join("\r\n")), origin, cx),
            None => self.copy_parcel(items.into(), origin, cx),
        }
    }

    pub(super) fn letter(&self, stored: String) -> Letter {
        Letter::new(stored, |id| self.existing_item(id))
    }

    pub(super) fn copy_letter(&mut self, letter: Letter, origin: impl Into<SharedString>, cx: &mut Context<Self>) {
        cx.set_global(CopiedNote::new(letter.text(), letter.stored()));
        if letter.only_files() {
            return self.copy_parcel(letter.files().into(), origin, cx);
        }
        if letter.pictured() {
            return self.copy_parcel(letter.into(), origin, cx);
        }
        self.copy_text(letter.text(), origin.into(), cx);
    }

    fn copy_parcel(&mut self, parcel: Parcel, origin: impl Into<SharedString>, cx: &mut Context<Self>) {
        let origin = origin.into();
        self.after_update_then(
            move |desktop| desktop.copy(parcel),
            move |shelf, result, cx| match result {
                Ok(()) => {
                    log::debug!("Copied from the shelf");
                    shelf.flash_copied(origin, cx);
                }
                Err(error) => shelf.fail(error.to_string(), cx),
            },
            cx,
        );
    }

    pub(super) fn hovered_item(&self) -> Option<ItemId> {
        match self.hover.target() {
            Some(Hovered::Item(key))
                if self.page() == Page::Shelf
                    && self.confirming.is_none()
                    && self.visible_items().iter().any(|item| item.id == *key) =>
            {
                Some(key.clone())
            }
            _ => None,
        }
    }

    pub(super) fn targets(&self) -> Vec<ItemId> {
        if self.selection.is_empty() {
            self.hovered_item().into_iter().collect()
        } else {
            self.selection.ids().cloned().collect()
        }
    }

    pub(super) fn copy_targets(&mut self, cx: &mut Context<Self>) {
        let hovered = self.hovered_item().filter(|_| self.selection.is_empty());
        match hovered.and_then(|key| self.store.item(&key).cloned()) {
            Some(item) => {
                let origin = copy_id(&item.id);
                self.copy(vec![item], origin, cx);
            }
            None => self.copy_selection(cx),
        }
    }

    pub(super) fn remove_targets(&mut self, cx: &mut Context<Self>) {
        self.discard(self.targets().into_iter().collect(), cx);
    }

    pub fn copy_selection(&mut self, cx: &mut Context<Self>) {
        let items = self.target_items();
        self.copy(items, COPY_SELECTED, cx);
    }

    pub fn open(&mut self, key: &ItemId, reveal: bool, cx: &mut Context<Self>) {
        if let Some(item) = self.store.item(key).cloned() {
            if item.editable() && self.saving.busy() {
                let key = key.clone();
                return self.when_saved(cx, move |shelf, cx| shelf.open(&key, reveal, cx));
            }
            self.after_update(move |desktop| if reveal { desktop.reveal(&item) } else { desktop.open(&item) }, cx);
        }
    }

    pub fn toggle_stuck(&mut self, key: &ItemId, cx: &mut Context<Self>) {
        self.stick_keys(HashSet::from([key.clone()]), cx);
    }

    pub(super) fn stick_targets(&mut self, cx: &mut Context<Self>) {
        self.stick_keys(self.targets().into_iter().collect(), cx);
    }

    fn stick_keys(&mut self, keys: HashSet<ItemId>, cx: &mut Context<Self>) {
        let pinned = self.store.items().iter().any(|item| keys.contains(&item.id) && !item.pinned);
        if self.store.set_pinned(&keys, pinned) {
            self.items_changed(cx);
        }
    }

    pub fn remove(&mut self, key: &ItemId, cx: &mut Context<Self>) {
        self.discard(HashSet::from([key.clone()]), cx);
    }

    pub fn remove_selected(&mut self, cx: &mut Context<Self>) {
        self.discard(self.selection.ids().cloned().collect(), cx);
    }

    fn discard(&mut self, keys: HashSet<ItemId>, cx: &mut Context<Self>) {
        if !keys.is_empty() && !self.ask_remove(&keys, cx) {
            self.drop_items(&keys, cx);
        }
    }

    pub(super) fn ask_remove(&mut self, keys: &HashSet<ItemId>, cx: &mut Context<Self>) -> bool {
        let ask = self.removal_loses_files(keys) || self.cited_elsewhere(keys);
        if ask {
            self.confirming = Some(Confirm::Remove(keys.clone()));
            cx.notify();
        }
        ask
    }

    pub(crate) fn removal_loses_files(&self, keys: &HashSet<ItemId>) -> bool {
        self.lost_files(keys) > 0
    }

    fn lost_files(&self, keys: &HashSet<ItemId>) -> usize {
        if self.store.settings().recycle {
            return 0;
        }
        let keys = self.with_attachments(keys);
        self.store.items().iter().filter(|item| keys.contains(&item.id) && item.only_in_storage()).count()
    }

    fn cited_elsewhere(&self, keys: &HashSet<ItemId>) -> bool {
        keys.iter().any(|key| self.catalog.citing(key).iter().any(|note| !keys.contains(note)))
    }

    pub(super) fn drop_items(&mut self, keys: &HashSet<ItemId>, cx: &mut Context<Self>) {
        let keys = self.with_attachments(keys);
        let removed = self.store.remove(&keys);
        self.record_removed(removed);
        self.selection.retain(|key| !keys.contains(key));
        self.items_changed(cx);
    }

    fn protects_linked(&self, item: &Item) -> bool {
        let citing = self.catalog.citing(&item.id);
        if citing.is_empty() {
            return false;
        }
        citing.iter().any(|note_id| self.store.item(note_id).is_some_and(|note| note.pinned || !self.visible(note)))
    }

    fn clears(&self, item: &Item) -> bool {
        !item.pinned && self.visible(item) && !self.protects_linked(item)
    }

    #[cfg(test)]
    pub(super) fn clear_loses_files(&self) -> bool {
        self.removal_loses_files(&self.clearing())
    }

    fn clearing(&self) -> HashSet<ItemId> {
        self.store.items().iter().filter(|item| self.clears(item)).map(|item| item.id.clone()).collect()
    }

    pub(super) fn keeps_linked(&self) -> bool {
        self.store.items().iter().any(|item| !item.pinned && self.visible(item) && self.protects_linked(item))
    }

    pub(super) fn find_recycled(&mut self, cx: &mut Context<Self>) {
        let recycled = self.store.recycled();
        if recycled.is_empty() || self.saving.busy() || self.store.recycling() {
            return;
        }
        self.background(
            cx,
            move || Ok(recycled.into_iter().filter(|path| path.exists()).collect::<Vec<_>>()),
            |shelf, found, cx| match found {
                Ok(found) if !found.is_empty() => {
                    if shelf.store.bring_back(&found) > 0 {
                        shelf.items_changed(cx);
                    } else {
                        shelf.commit(cx);
                    }
                }
                Ok(_) => {}
                Err(error) => log::warn!("Couldn't look for cards back from the Recycle Bin: {error:#}"),
            },
        );
    }

    pub(crate) fn clear_prompt(&self, keys: &HashSet<ItemId>) -> String {
        let lost = self.lost_files(keys);
        if lost > 0 {
            return fill(&fill(tr().clear_confirm_lost, lost), keys.len());
        }
        let pinned = self.store.items().iter().any(|item| item.pinned && self.visible(item));
        let question = match (pinned, self.keeps_linked()) {
            (true, true) => tr().clear_confirm_pinned_linked,
            (false, true) => tr().clear_confirm_linked,
            (true, false) => tr().clear_confirm_pinned,
            (false, false) if self.store.items().iter().any(|item| item.managed && keys.contains(&item.id)) => {
                tr().clear_confirm_basic
            }
            (false, false) => tr().clear_confirm,
        };
        fill(question, keys.len())
    }

    pub fn ask_clear(&mut self, cx: &mut Context<Self>) {
        let keys = self.clearing();
        if !keys.is_empty() {
            self.confirming = Some(Confirm::Clear(keys));
            cx.notify();
        }
    }

    pub(super) fn clear(&mut self, keys: HashSet<ItemId>, cx: &mut Context<Self>) {
        if keys != self.clearing() {
            self.ask_clear(cx);
            return cx.notify();
        }
        self.selection.reset();
        self.drop_items(&keys, cx);
    }

    pub fn select(&mut self, key: &ItemId, modifiers: Modifiers, cx: &mut Context<Self>) {
        if modifiers.control {
            return self.open(key, true, cx);
        }
        let range = modifiers.shift.then(|| self.selection.anchor().cloned()).flatten().and_then(|anchor| {
            let order = self.visible_ids();
            let a = order.iter().position(|i| *i == anchor)?;
            let b = order.iter().position(|i| i == key)?;
            Some(order.get(a.min(b)..=a.max(b))?.to_vec())
        });
        if let Some(range) = range {
            self.selection.extend(range);
        } else {
            self.toggle(key, cx);
        }
        cx.notify();
    }

    pub fn toggle(&mut self, key: &ItemId, cx: &mut Context<Self>) {
        self.selection.toggle(key);
        cx.notify();
    }

    pub fn set_filter(&mut self, filter: Filter, cx: &mut Context<Self>) {
        let shown = self.filter();
        self.tabs.pick(filter);
        if self.filter() != shown {
            if matches!(self.confirming, Some(Confirm::Clear(_))) {
                self.confirming = None;
            }
            self.reveal_tab();
            self.selection.reset();
            self.hover.clear();
            self.load_thumbnails(cx);
            self.sync_animations(cx);
        }
        cx.notify();
    }

    pub fn clear_selection(&mut self, cx: &mut Context<Self>) {
        self.selection.clear();
        cx.notify();
    }

    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        let all = self.visible_ids().into_iter().collect();
        self.selection.set(all);
        cx.notify();
    }

    fn expand_attachments(&self, items: Vec<Item>) -> Vec<Item> {
        let mut result = Vec::with_capacity(items.len());
        let mut seen = HashSet::new();
        for item in items {
            let extra = if item.note() { item.attachment_ids() } else { Vec::new() };
            if seen.insert(item.id.clone()) {
                result.push(item);
            }
            for id in extra {
                if seen.insert(id.clone())
                    && let Some(attached) = self.existing_item(&id)
                {
                    result.push(attached);
                }
            }
        }
        result
    }

    pub(super) fn existing_item(&self, id: &ItemId) -> Option<Item> {
        self.store.item(id).filter(|_| self.catalog.exists(id)).cloned()
    }

    fn start_grab(&mut self, items: Vec<Item>, position: Point<Pixels>) {
        let export = self.expand_attachments(items.clone());
        let letter = match items.as_slice() {
            [item] if !item.attachment_ids().is_empty() => item.text.clone().map(|text| self.letter(text)),
            _ => None,
        };
        self.session.press_grab(Grab { items, export, letter }, position);
    }

    pub fn press(&mut self, key: &ItemId, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.click_count == 2 {
            self.session.release();
            self.selection.restore_pressed();
            if self.store.settings().double_click_preview {
                return self.show_preview(key.clone(), window, cx);
            }
            return self.open(key, false, cx);
        }
        self.selection.press();
        let items = if self.selection.contains(key) {
            self.selected_items()
        } else {
            self.store.items().iter().filter(|i| i.id == *key).cloned().collect()
        };
        self.start_grab(items, event.position);
    }

    pub fn press_all(&mut self, event: &MouseDownEvent) {
        let items: Vec<Item> =
            self.visible_items().into_iter().filter(|item| self.catalog.exists(&item.id)).cloned().collect();
        self.start_grab(items, event.position);
    }

    pub(super) fn step_hover(&mut self, delta: isize, cx: &mut Context<Self>) {
        let order = self.visible_ids();
        let Some(last) = order.len().checked_sub(1) else {
            return;
        };
        let current = self.hovered_item().and_then(|key| order.iter().position(|id| *id == key));
        let next = match current {
            Some(index) => index.saturating_add_signed(delta).min(last),
            None if delta > 0 => 0,
            None => last,
        };
        let Some(key) = order.get(next) else {
            return;
        };
        self.hover.step_to(Hovered::Item(key.clone()));
        self.reveal_row(next / self.rows.get().columns.max(1));
        cx.notify();
    }

    pub(super) fn row_step(&self) -> isize {
        self.rows.get().columns.max(1) as isize
    }

    pub fn toggle_layout(&mut self, cx: &mut Context<Self>) {
        self.update_settings(
            |settings| {
                settings.layout = match settings.layout {
                    Layout::List => Layout::Grid,
                    Layout::Grid => Layout::List,
                }
            },
            cx,
        );
        self.fit(cx);
        self.load_thumbnails(cx);
        self.sync_animations(cx);
    }

    pub fn point(&mut self, key: &ItemId, cx: &mut Context<Self>) {
        if self.hover.point(Hovered::Item(key.clone())) {
            cx.notify();
        }
    }

    pub fn track(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if self.hover.moved() {
            cx.notify();
        }
        let Some(grab) = self.session.pull(event) else {
            return;
        };
        if grab.export.is_empty() {
            return;
        }
        if grab.export.iter().any(Item::editable) {
            self.flush_typing(cx);
        }
        let parcel = Parcel { items: grab.export.clone(), letter: grab.letter.clone() };
        let movable = self.movable(&grab.items);
        self.session.lend(grab);
        cx.notify();
        self.after_update_then(
            move |desktop| desktop.drag(parcel),
            move |shelf, result, cx| match result {
                Ok(DragEnd::Left { ctrl }) if ctrl != shelf.store.settings().drag_removes => {
                    shelf.hand_over(movable, cx)
                }
                Ok(_) => {}
                Err(error) => shelf.fail(error.to_string(), cx),
            },
            cx,
        );
    }
}
