use super::{Filter, Shelf, Target};
use crate::actions::{Field, TileId};
use crate::i18n::tr;
use crate::store::{ItemId, Payload, TileInput};
use gpui::*;
use std::collections::HashSet;

impl Shelf {
    pub fn launch(&mut self, tile: TileId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(action) = self.tiles.get(tile) else {
            return;
        };
        if !self.ready(action) {
            let focus = action.fields().iter().copied().find(|field| {
                matches!(field, Field::ClientId | Field::Url | Field::File | Field::SearchUrl)
                    && action.text(*field).trim().is_empty()
            });
            return self.open_editor(tile, focus, window, cx);
        }
        let note_tile = matches!(action.kind, crate::actions::Kind::Note);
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
            match self.session.pointer().and_then(|p| self.regions.drop_target(p, moving)) {
                Some(Target::Tile(tile)) if !self.refuses(tile) => Some(Target::Tile(tile)),
                Some(Target::Shelf) if moving => Some(Target::Shelf),
                Some(Target::Cancel) => {
                    log::debug!("Shelf drag dropped onto the cancel tile");
                    None
                }
                _ => None,
            }
        };
        let Some(grab) = self.session.returned() else {
            cx.notify();
            return;
        };
        match target {
            Some(Target::Tile(tile)) => {
                if self.tiles.get(tile).is_some_and(|action| matches!(action.kind, crate::actions::Kind::Note)) {
                    self.note_from_items(grab.items, cx);
                } else if let Some(payload) = Payload::of(&grab.export) {
                    self.perform(tile, payload, cx);
                }
            }
            Some(Target::Shelf) => {
                let only_notes = !grab.items.is_empty() && grab.items.iter().all(crate::store::Item::note);
                let keys: HashSet<ItemId> = grab.items.into_iter().map(|item| item.id).collect();
                let workspace = self.store.workspace();
                if self.store.move_items_to(&keys, workspace) {
                    let filter =
                        if only_notes && self.store.settings().separate_notes { Filter::Notes } else { Filter::All };
                    self.show_added(filter, cx);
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
