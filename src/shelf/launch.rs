use super::{Shelf, Target};
use crate::actions::TileId;
use crate::i18n::tr;
use crate::store::{Payload, TileInput};
use gpui::*;

impl Shelf {
    pub fn launch(&mut self, tile: TileId, cx: &mut Context<Self>) {
        match self.store.settings().tile_input {
            TileInput::Clipboard => self.paste_then(cx, move |shelf, payload, cx| shelf.perform(tile, payload, cx)),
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
        self.end_workspace_drag(cx);
        let target = if on_menu {
            None
        } else {
            match self.dropped_target() {
                Some(Target::Tile(tile)) if !self.refuses(tile) => Some(tile),
                Some(Target::Cancel) => {
                    log::debug!("Shelf drag dropped onto the cancel tile");
                    None
                }
                _ => None,
            }
        };
        let items = self.session.returned();
        if let (Some(tile), Some(payload)) = (target, Payload::of(&items)) {
            self.perform(tile, payload, cx);
        }
        cx.notify();
    }

    pub(super) fn lend_ended(&mut self, cx: &mut Context<Self>) {
        self.end_workspace_drag(cx);
        self.session.lend_ended();
        cx.notify();
    }
}
