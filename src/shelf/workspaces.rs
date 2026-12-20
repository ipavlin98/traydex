use super::settings::{Popup, Trigger};
use super::{Filter, Page, Screen, Shelf};
use crate::i18n::{fill, tr};
use crate::input::{Changed, Submitted, TextInput};
use crate::store::{WorkspaceId, WorkspaceRemoval};
use gpui::*;

const PIXELS_PER_STEP: f32 = 80.;

pub(crate) enum WorkspacePanel {
    List { scroll: ScrollHandle, chosen: Option<WorkspaceId> },
    Name { target: Option<WorkspaceId>, input: Entity<TextInput>, _subscriptions: Vec<Subscription> },
    Delete { id: WorkspaceId, contents: WorkspaceRemoval },
}

impl Shelf {
    pub(crate) fn workspace_panel(&self) -> Option<&WorkspacePanel> {
        match &self.menu.popup {
            Some(Popup::Workspaces(panel)) => Some(panel),
            Some(Popup::Options(_)) | None => None,
        }
    }

    pub(super) fn close_workspaces(&mut self, cx: &mut Context<Self>) {
        if self.workspace_panel().is_some() {
            self.menu.close();
            cx.notify();
        }
    }

    pub(crate) fn toggle_workspaces(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu.dismissed.take() == Some(Trigger::Workspaces) || self.session.picking() {
            return;
        }
        if self.workspace_panel().is_some() {
            return self.close_workspaces(cx);
        }
        self.session.end();
        self.stop_recording(cx);
        self.themes.close();
        self.confirming = None;
        self.workspace_list(self.store.workspace(), None, window, cx);
    }

    fn workspace_list(
        &mut self,
        reveal: WorkspaceId,
        chosen: Option<WorkspaceId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let scroll = ScrollHandle::new();
        if let Some(index) = self.store.workspaces().iter().position(|space| space.id() == reveal) {
            scroll.scroll_to_item(index);
        }
        self.menu.popup = Some(Popup::Workspaces(WorkspacePanel::List { scroll, chosen }));
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub(crate) fn cancel_workspace_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let reveal = match self.workspace_panel() {
            Some(WorkspacePanel::Name { target: Some(id), .. } | WorkspacePanel::Delete { id, .. }) => *id,
            _ => self.store.workspace(),
        };
        self.workspace_list(reveal, None, window, cx);
    }

    pub(crate) fn name_workspace(&mut self, target: Option<WorkspaceId>, window: &mut Window, cx: &mut Context<Self>) {
        let name = match target {
            Some(id) => {
                let Some(name) = self.store.workspace_name(id) else { return };
                name.to_owned()
            }
            None => self.store.suggested_workspace(),
        };
        let input = cx.new(|cx| TextInput::new(name, tr().workspace_name, false, cx));
        let subscriptions = vec![
            cx.subscribe(&input, |_, _, _: &Changed, cx| cx.notify()),
            cx.subscribe_in(&input, window, |shelf, _, _: &Submitted, window, cx| {
                shelf.guarded(cx, |shelf, cx| shelf.submit_workspace(window, cx));
            }),
        ];
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(cx);
        });
        self.menu.popup =
            Some(Popup::Workspaces(WorkspacePanel::Name { target, input, _subscriptions: subscriptions }));
        cx.notify();
    }

    pub(crate) fn submit_workspace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(WorkspacePanel::Name { target, input, .. }) = self.workspace_panel() else { return };
        let name = input.read(cx).text().to_owned();
        if let Some(id) = *target {
            if self.store.rename_workspace(id, &name) {
                self.workspace_list(id, None, window, cx);
            }
        } else if let Some(id) = self.store.create_workspace(&name) {
            self.tiles.add_workspace(id, None);
            self.save_workspace_tiles(cx);
            self.switch_workspace(id, window, cx);
        }
    }

    pub(crate) fn ask_delete_workspace(&mut self, id: WorkspaceId, cx: &mut Context<Self>) {
        if !id.is_main() && self.store.workspace_name(id).is_some() {
            self.menu.popup =
                Some(Popup::Workspaces(WorkspacePanel::Delete { id, contents: WorkspaceRemoval::default() }));
            cx.notify();
        }
    }

    pub(crate) fn set_workspace_removal(&mut self, removal: WorkspaceRemoval, cx: &mut Context<Self>) {
        if let Some(Popup::Workspaces(WorkspacePanel::Delete { contents, .. })) = &mut self.menu.popup
            && *contents != removal
        {
            *contents = removal;
            cx.notify();
        }
    }

    pub(crate) fn delete_workspace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(&WorkspacePanel::Delete { id, contents }) = self.workspace_panel() else { return };
        let leaving = self.store.workspace() == id;
        if !self.store.delete_workspace(id, contents) {
            return;
        }
        self.tiles.delete_workspace(id);
        self.save_workspace_tiles(cx);
        self.schedule_scans(cx);
        if leaving {
            self.workspace_changed(window, cx);
        } else {
            self.items_changed(cx);
            self.close_workspaces(cx);
        }
    }

    pub(super) fn save_workspace_tiles(&mut self, cx: &mut Context<Self>) {
        if let Err(error) = self.tiles.save_workspaces(&mut self.store) {
            self.fail(fill(tr().actions_save_failed, error), cx);
        }
    }

    pub(crate) fn switch_workspace(&mut self, id: WorkspaceId, window: &mut Window, cx: &mut Context<Self>) {
        if self.session.picking() {
            return;
        }
        self.close_workspaces(cx);
        if id == self.store.workspace() || self.store.workspace_name(id).is_none() {
            return;
        }
        if !matches!(self.page(), Page::Shelf | Page::Actions | Page::Edit) {
            self.navigate(Screen::Shelf, cx);
        }
        self.store.select_workspace(id);
        self.tiles.switch_workspace(id);
        self.workspace_changed(window, cx);
    }

    fn workspace_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu.close();
        self.themes.close();
        self.stop_recording(cx);
        self.confirming = None;
        self.leave_editor(cx);
        self.session.release();
        self.selection = Default::default();
        self.hover.clear();
        self.clear_search(cx);
        self.clear_page_search(cx);
        self.tabs.pick(Filter::All);
        for scroll in [self.scroll(Page::Shelf), self.scroll(Page::Actions), &self.tab_strip, &self.tile_strip] {
            scroll.set_offset(Point::default());
        }
        self.notices.update(cx, |notices, cx| notices.clear(cx));
        self.items_changed(cx);
        self.fit(cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn adjacent_workspace(&self, id: WorkspaceId, next: bool) -> Option<(usize, WorkspaceId)> {
        let spaces = self.store.workspaces();
        let at = spaces.iter().position(|space| space.id() == id)?;
        let target = if next { (at + 1) % spaces.len() } else { at.checked_sub(1).unwrap_or(spaces.len() - 1) };
        Some((target, spaces.get(target)?.id()))
    }

    pub(crate) fn scroll_workspace(&mut self, event: &ScrollWheelEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if self.store.workspaces().len() < 2
            || matches!(self.workspace_panel(), Some(WorkspacePanel::Name { .. } | WorkspacePanel::Delete { .. }))
        {
            return;
        }
        let delta = match event.delta {
            ScrollDelta::Lines(lines) => {
                self.menu.wheel_pixels = 0.;
                lines.y
            }
            ScrollDelta::Pixels(pixels) => {
                let delta = f32::from(pixels.y);
                let sum = &mut self.menu.wheel_pixels;
                if event.touch_phase != TouchPhase::Moved || *sum * delta < 0. {
                    *sum = 0.;
                }
                *sum += delta;
                if sum.abs() < PIXELS_PER_STEP {
                    return;
                }
                std::mem::take(sum)
            }
        };
        if delta != 0.
            && let Some((_, id)) = self.adjacent_workspace(self.store.workspace(), delta < 0.)
        {
            self.switch_workspace(id, window, cx);
        }
    }

    pub(crate) fn workspace_pointer_moved(&mut self, cx: &mut Context<Self>) {
        if let Some(Popup::Workspaces(WorkspacePanel::List { chosen, .. })) = &mut self.menu.popup
            && chosen.take().is_some()
        {
            cx.notify();
        }
    }

    pub(crate) fn workspace_has_contents(&self, id: WorkspaceId) -> bool {
        !self.store.items_in(id).is_empty() || self.store.all_watched().iter().any(|folder| folder.workspace() == id)
    }

    pub(super) fn workspace_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(panel) = self.workspace_panel() else { return false };
        match (panel, key) {
            (WorkspacePanel::List { .. }, "escape") => self.close_workspaces(cx),
            (_, "escape") => self.cancel_workspace_edit(window, cx),
            (WorkspacePanel::List { chosen, .. }, "enter") => {
                let target = chosen.unwrap_or_else(|| self.store.workspace());
                self.switch_workspace(target, window, cx);
            }
            (WorkspacePanel::List { chosen, .. }, "f2") => {
                let target = chosen.unwrap_or_else(|| self.store.workspace());
                self.name_workspace(Some(target), window, cx);
            }
            (WorkspacePanel::List { chosen, .. }, "delete") => {
                let target = chosen.unwrap_or_else(|| self.store.workspace());
                self.ask_delete_workspace(target, cx);
            }
            (WorkspacePanel::List { chosen, .. }, "up" | "down") => {
                let base = chosen.unwrap_or_else(|| self.store.workspace());
                if let Some((index, id)) = self.adjacent_workspace(base, key == "down")
                    && let Some(Popup::Workspaces(WorkspacePanel::List { scroll, chosen, .. })) = &mut self.menu.popup
                {
                    *chosen = Some(id);
                    scroll.scroll_to_item(index);
                    cx.notify();
                }
            }
            (WorkspacePanel::Delete { id, contents }, "up" | "down" | "space") if self.workspace_has_contents(*id) => {
                let next = match contents {
                    WorkspaceRemoval::Move => WorkspaceRemoval::Delete,
                    WorkspaceRemoval::Delete => WorkspaceRemoval::Move,
                };
                self.set_workspace_removal(next, cx);
            }
            (WorkspacePanel::Delete { .. }, "enter") => self.delete_workspace(window, cx),
            (WorkspacePanel::Name { .. }, _) => return false,
            _ => {}
        }
        true
    }
}
