use super::{Filter, Screen, Shelf, plugins};
use crate::i18n::{fill, tr};
use crate::store::{self, ItemId, Origin, Payload};
use gpui::*;
use std::collections::HashSet;
use std::path::PathBuf;

impl Shelf {
    pub(super) fn show_added(&mut self, filter: Filter, cx: &mut Context<Self>) {
        self.clear_search(cx);
        self.tabs.pick(filter);
        self.reveal_tab();
        self.navigate(Screen::Shelf, cx);
        self.items_changed(cx);
        self.fit(cx);
    }

    pub(super) fn received(&mut self, count: usize, cx: &mut Context<Self>) {
        if count == 0 {
            return;
        }
        self.show_added(Filter::All, cx);
        self.hover.clear();
        self.hover.reveal = self.store.items().iter().find(|item| !item.pinned).map(|item| item.id.clone());
        log::debug!("Added {count} item(s)");
    }

    fn repeated(&mut self, keys: Vec<ItemId>, cx: &mut Context<Self>) {
        let Some(first) = keys.first() else { return };
        self.show_added(Filter::All, cx);
        self.hover.clear();
        self.hover.reveal = Some(first.clone());
        self.notices.update(cx, |notices, cx| notices.highlight(keys, cx));
    }

    pub(super) fn receive_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let wanted: HashSet<_> = paths.iter().cloned().collect();
        let repeated = self.store.resurface(|item| !item.attached && wanted.contains(&item.path));
        let count = self.store.add_paths(paths);
        if count > 0 {
            self.received(count, cx);
            if !repeated.is_empty() {
                self.notices.update(cx, |notices, cx| notices.highlight(repeated, cx));
            }
            return;
        }
        self.repeated(repeated, cx);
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
                    self.receive_paths(paths, cx);
                }
            }
            Payload::Stored(stored) => {
                let count = self.store.adopt(stored, Origin::Shelf);
                self.received(count, cx);
            }
            Payload::Text(text) => {
                let repeated = self.store.resurface(|item| !item.note() && item.text.as_ref() == Some(&text));
                if !repeated.is_empty() {
                    return self.repeated(repeated, cx);
                }
                match self.store.add_text(text) {
                    Ok(count) => self.received(count, cx),
                    Err(error) => self.fail(fill(tr().add_failed, &error), cx),
                }
            }
            Payload::Image(data) => self.save_image(data, Origin::Shelf, cx, |shelf, _, cx| shelf.received(1, cx)),
        }
    }

    pub fn paste(&mut self, cx: &mut Context<Self>) {
        self.paste_then(cx, |shelf, payload, cx| {
            log::debug!("Pasted {}", payload.describe());
            shelf.ingest(payload, cx);
        });
    }
}
