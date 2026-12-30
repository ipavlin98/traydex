use super::settings::{Popup, Trigger};
use super::{Page, Screen, Shelf, WorkspaceHover};
use crate::i18n::tr;
use crate::input::{Changed, Submitted, TextInput};
use crate::store::{WorkspaceId, WorkspaceRemoval};
use gpui::*;
use std::time::Duration;

const PIXELS_PER_STEP: f32 = 80.;
const WORKSPACE_DWELL: Duration = Duration::from_millis(350);
const CREATE_DWELL: Duration = Duration::from_millis(600);

pub(crate) enum WorkspacePanel {
    List { scroll: ScrollHandle, chosen: Option<WorkspaceId>, drag_anchor: Option<Pixels> },
    Name { target: Option<WorkspaceId>, input: Entity<TextInput>, _subscriptions: Vec<Subscription> },
    Delete { id: WorkspaceId, contents: WorkspaceRemoval },
}

impl Shelf {
    pub(crate) fn workspace_panel(&self) -> Option<&WorkspacePanel> {
        match &self.menu.popup {
            Some(Popup::Workspaces(panel)) => Some(panel),
            Some(Popup::Options(_) | Popup::Color(_) | Popup::Tab(_)) | None => None,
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
        self.confirming = None;
        self.workspace_list(self.store.workspace(), window, cx);
    }

    fn open_workspace_list(&mut self, reveal: WorkspaceId, drag_anchor: Option<Pixels>, cx: &mut Context<Self>) {
        let scroll = ScrollHandle::new();
        if let Some(index) = self.store.workspaces().iter().position(|space| space.id() == reveal) {
            scroll.scroll_to_item(index);
        }
        self.menu.popup = Some(Popup::Workspaces(WorkspacePanel::List { scroll, chosen: None, drag_anchor }));
        cx.notify();
    }

    fn workspace_list(&mut self, reveal: WorkspaceId, window: &mut Window, cx: &mut Context<Self>) {
        self.open_workspace_list(reveal, None, cx);
        window.focus(&self.focus, cx);
    }

    pub(crate) fn cancel_workspace_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let reveal = match self.workspace_panel() {
            Some(WorkspacePanel::Name { target: Some(id), .. } | WorkspacePanel::Delete { id, .. }) => *id,
            _ => self.store.workspace(),
        };
        self.workspace_list(reveal, window, cx);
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
                self.workspace_list(id, window, cx);
            }
        } else if let Some(id) = self.add_workspace(&name, cx) {
            self.switch_workspace(id, window, cx);
        }
    }

    fn add_workspace(&mut self, name: &str, cx: &mut Context<Self>) -> Option<WorkspaceId> {
        let id = self.store.create_workspace(name)?;
        self.tiles.add_workspace(id, None);
        self.save_tiles_in(id, cx);
        Some(id)
    }

    fn create_workspace_in_drag(&mut self, cx: &mut Context<Self>) {
        let name = self.store.suggested_workspace();
        let Some(id) = self.add_workspace(&name, cx) else { return };
        self.select_workspace(id, None, cx);
        self.session.dwell_mut().mark_created();
        if let Some(WorkspacePanel::List { scroll, .. }) = self.workspace_panel() {
            scroll.scroll_to_item(self.store.workspaces().len().saturating_sub(1));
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
        self.save_tiles_in(id, cx);
        self.schedule_scans(cx);
        if leaving {
            self.workspace_changed(window, cx);
        } else {
            self.items_changed(cx);
            self.close_workspaces(cx);
        }
    }

    pub(crate) fn switch_workspace(&mut self, id: WorkspaceId, window: &mut Window, cx: &mut Context<Self>) {
        if self.session.picking() {
            return;
        }
        self.close_workspaces(cx);
        self.select_workspace(id, Some(window), cx);
    }

    fn workspace_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.apply_workspace_change(false, cx);
        window.focus(&self.focus, cx);
    }

    fn select_workspace(&mut self, id: WorkspaceId, window: Option<&mut Window>, cx: &mut Context<Self>) {
        if self.session.picking() || id == self.store.workspace() || self.store.workspace_name(id).is_none() {
            return;
        }
        if window.is_some() && !matches!(self.page(), Page::Shelf | Page::Actions | Page::Edit) {
            self.navigate(Screen::Shelf, cx);
        }
        self.store.select_workspace(id);
        self.tiles.switch_workspace(id);
        self.apply_workspace_change(window.is_none(), cx);
        if let Some(window) = window {
            self.sweep_expired(cx);
            window.focus(&self.focus, cx);
        }
    }

    fn apply_workspace_change(&mut self, keep_menu: bool, cx: &mut Context<Self>) {
        if !keep_menu {
            self.menu.close();
        }
        self.stop_recording(cx);
        self.confirming = None;
        self.leave_editor(cx);
        self.session.release();
        self.session.clear_over();
        self.selection = Default::default();
        self.hover.clear();
        self.clear_search(cx);
        self.clear_page_search(cx);
        self.tabs.pick(self.store.pinned_tab().unwrap_or_default());
        for scroll in
            [self.scroll(Page::Shelf), self.scroll(Page::Actions), &self.tab_strip.scroll, &self.tile_strip.scroll]
        {
            scroll.set_offset(Point::default());
        }
        self.reveal_tab();
        self.notices.update(cx, |notices, cx| notices.clear(cx));
        self.items_changed(cx);
        self.fit(cx);
        cx.notify();
    }

    pub(super) fn pointer_on_workspace_menu(&self) -> bool {
        self.workspace_panel().is_some()
            && self.session.pointer().is_some_and(|position| self.regions.in_workspace_menu(position))
    }

    pub(super) fn end_workspace_drag(&mut self, cx: &mut Context<Self>) {
        let cleared = self.session.dwell_mut().clear();
        if matches!(self.workspace_panel(), Some(WorkspacePanel::List { drag_anchor: Some(_), .. })) {
            self.close_workspaces(cx);
        } else if cleared {
            cx.notify();
        }
    }

    pub(super) fn drag_workspace_pointer(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) -> bool {
        if matches!(self.workspace_panel(), Some(WorkspacePanel::List { .. })) {
            let (hover, reject) = if self.regions.in_workspace_menu(position) {
                let create = self.regions.in_workspace_new(position).then_some(WorkspaceHover::New);
                let hover = create.or_else(|| self.regions.workspace_row_at(position).map(WorkspaceHover::Row));
                let idle = match hover {
                    Some(WorkspaceHover::Row(id)) => id == self.store.workspace(),
                    Some(WorkspaceHover::New) => self.session.dwell_mut().created(),
                    Some(WorkspaceHover::Trigger) | None => true,
                };
                match hover {
                    Some(target) if !idle => self.arm_workspace_dwell(target, cx),
                    _ => self.session.dwell_mut().disarm(),
                }
                (hover, true)
            } else if self.regions.in_workspace_trigger(position) {
                self.session.dwell_mut().disarm();
                (Some(WorkspaceHover::Trigger), self.desktop.exporting() || self.regions.zone().is_some())
            } else if self.regions.in_drop_area(position) {
                self.session.dwell_mut().clear();
                self.close_workspaces(cx);
                return false;
            } else {
                self.session.dwell_mut().disarm();
                (None, self.desktop.exporting() || self.regions.zone().is_some())
            };
            let changed = self.session.dwell_mut().set_hover(hover) | self.session.clear_over();
            self.desktop.set_reject(reject);
            if changed {
                cx.notify();
            }
            return true;
        }
        if self.regions.in_workspace_trigger(position) {
            let changed = self.session.dwell_mut().set_hover(Some(WorkspaceHover::Trigger));
            self.arm_workspace_dwell(WorkspaceHover::Trigger, cx);
            if changed {
                cx.notify();
            }
        } else if self.session.dwell_mut().clear() {
            cx.notify();
        }
        false
    }

    fn arm_workspace_dwell(&mut self, target: WorkspaceHover, cx: &mut Context<Self>) {
        if self.session.dwell_mut().armed() == Some(target) {
            return;
        }
        let dwell = match target {
            WorkspaceHover::Trigger | WorkspaceHover::Row(_) => WORKSPACE_DWELL,
            WorkspaceHover::New => CREATE_DWELL,
        };
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(dwell).await;
            let _ = this.update(cx, |shelf, cx| {
                shelf.guarded(cx, |shelf, cx| shelf.workspace_dwell_fired(target, cx));
            });
        });
        self.session.dwell_mut().arm(target, task);
    }

    fn workspace_dwell_fired(&mut self, target: WorkspaceHover, cx: &mut Context<Self>) {
        if self.session.dwell_mut().armed() != Some(target) || self.session.pointer().is_none() {
            return;
        }
        self.session.dwell_mut().disarm();
        match target {
            WorkspaceHover::Trigger => {
                if self.workspace_panel().is_none() && self.page() == Page::Shelf {
                    let anchor = self.regions.workspace_trigger().map(|bounds| bounds.size.width);
                    self.open_workspace_list(self.store.workspace(), anchor, cx);
                }
            }
            WorkspaceHover::Row(id) => {
                if matches!(self.workspace_panel(), Some(WorkspacePanel::List { .. })) {
                    self.select_workspace(id, None, cx);
                }
            }
            WorkspaceHover::New => {
                if matches!(self.workspace_panel(), Some(WorkspacePanel::List { .. })) {
                    self.create_workspace_in_drag(cx);
                }
            }
        }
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
        if let Some(next) = self.wheel_step(event)
            && let Some((_, id)) = self.adjacent_workspace(self.store.workspace(), next)
        {
            self.switch_workspace(id, window, cx);
        }
    }

    pub(crate) fn wheel_step(&mut self, event: &ScrollWheelEvent) -> Option<bool> {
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
                    return None;
                }
                std::mem::take(sum)
            }
        };
        (delta != 0.).then_some(delta < 0.)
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
        let selected = match panel {
            WorkspacePanel::List { chosen, .. } => chosen.unwrap_or_else(|| self.store.workspace()),
            _ => self.store.workspace(),
        };
        match (panel, key) {
            (WorkspacePanel::List { .. }, "escape") => self.close_workspaces(cx),
            (_, "escape") => self.cancel_workspace_edit(window, cx),
            (WorkspacePanel::List { .. }, "enter") => self.switch_workspace(selected, window, cx),
            (WorkspacePanel::List { .. }, "f2") => self.name_workspace(Some(selected), window, cx),
            (WorkspacePanel::List { .. }, "delete") => self.ask_delete_workspace(selected, cx),
            (WorkspacePanel::List { .. }, "up" | "down") => {
                if let Some((index, id)) = self.adjacent_workspace(selected, key == "down")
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
