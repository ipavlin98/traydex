use super::{Filter, Screen, Shelf, Target};
use crate::actions::TileId;
use crate::i18n::tr;
use crate::store::{ItemId, Payload, TileInput};
use gpui::*;
use std::collections::HashSet;

impl Shelf {
    pub fn launch(&mut self, tile: TileId, cx: &mut Context<Self>) {
        let note_tile = self.tiles.get(tile).is_some_and(|action| matches!(action.kind, crate::actions::Kind::Note));
        match self.store.settings().tile_input {
            TileInput::Clipboard => self.paste_then(cx, move |shelf, payload, cx| shelf.perform(tile, payload, cx)),
            TileInput::Selection if note_tile => {
                let ids = self.attachable_selection();
                if ids.is_empty() {
                    self.fail(tr().select_first, cx);
                } else {
                    self.create_note_with(ids, None, cx);
                }
            }
            TileInput::Selection => match Payload::of(&self.selected_items()) {
                Some(payload) => self.perform(tile, payload, cx),
                None => self.fail(tr().select_first, cx),
            },
            TileInput::Picker => {
                let services = self.services.clone();
                let title = tr().pick_files;
                self.dialog(
                    cx,
                    move || services.pick_files(title).map(|paths| (!paths.is_empty()).then_some(paths)),
                    move |shelf, paths, cx| shelf.perform(tile, Payload::Paths(paths), cx),
                );
            }
        }
    }

    pub(super) fn dropped_back(&mut self, cx: &mut Context<Self>) {
        let on_menu = self.pointer_on_workspace_menu();
        let moving = self.moving_workspace();
        self.end_workspace_drag(cx);
        let target = if on_menu {
            None
        } else {
            match self.dropped_target() {
                Some(Target::Tile(tile)) if !self.refuses(tile) => Some(Target::Tile(tile)),
                Some(Target::Shelf) if moving => Some(Target::Shelf),
                None if moving
                    && self.regions.zone().is_none()
                    && self.session.pointer_position().is_some_and(|p| self.regions.in_drop_area(p)) =>
                {
                    Some(Target::Shelf)
                }
                Some(Target::Cancel) => {
                    log::debug!("Shelf drag dropped onto the cancel tile");
                    None
                }
                _ => None,
            }
        };
        let items = self.session.returned();
        match target {
            Some(Target::Tile(tile)) => {
                if self.tiles.get(tile).is_some_and(|action| matches!(action.kind, crate::actions::Kind::Note)) {
                    let ids: Vec<ItemId> = items.into_iter().filter(|item| !item.note()).map(|item| item.id).collect();
                    if !ids.is_empty() {
                        self.create_note_with(ids, None, cx);
                    }
                } else if let Some(payload) = Payload::of(&items) {
                    self.perform(tile, payload, cx);
                }
            }
            Some(Target::Shelf) => {
                let keys: HashSet<ItemId> = items.into_iter().map(|item| item.id).collect();
                let workspace = self.store.workspace();
                if self.store.move_items_to(&keys, workspace) {
                    self.clear_search(cx);
                    let only_notes = self.store.items().iter().filter(|item| keys.contains(&item.id)).all(|i| i.note());
                    let filter =
                        if only_notes && self.store.settings().separate_notes { Filter::Notes } else { Filter::All };
                    self.tabs.pick(filter);
                    self.reveal_tab();
                    self.navigate(Screen::Shelf, cx);
                    self.items_changed(cx);
                }
            }
            Some(Target::Cancel) | None => {}
        }
        cx.notify();
    }

    pub(super) fn lend_ended(&mut self, cx: &mut Context<Self>) {
        self.end_workspace_drag(cx);
        self.session.lend_ended();
        cx.notify();
    }
}
