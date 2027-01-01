use super::{Screen, Shelf, Target};
use crate::actions::TileId;
use crate::design;
use crate::letter::Letter;
use crate::store::{Item, WorkspaceId};
use crate::system::{Caption, Offer};
use gpui::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_millis(30);
const DISMISS_GRACE: Duration = Duration::from_millis(500);
const DRAG_THRESHOLD: Pixels = px(5.);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Launch {
    Active,
    Inactive,
    Hidden,
}

#[derive(Clone, Copy)]
pub struct Look {
    pub active: bool,
    pub hovering: bool,
    pub over: Option<Target>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum WorkspaceHover {
    Trigger,
    Row(WorkspaceId),
    New,
}

#[derive(Default)]
pub(super) struct WorkspaceDwell {
    hover: Option<WorkspaceHover>,
    armed: Option<(WorkspaceHover, Task<()>)>,
    created: bool,
}

impl WorkspaceDwell {
    pub(super) fn set_hover(&mut self, hover: Option<WorkspaceHover>) -> bool {
        let changed = self.hover != hover;
        self.hover = hover;
        self.created &= hover == Some(WorkspaceHover::New);
        changed
    }

    pub(super) fn armed(&self) -> Option<WorkspaceHover> {
        self.armed.as_ref().map(|(target, _)| *target)
    }

    pub(super) fn arm(&mut self, target: WorkspaceHover, task: Task<()>) {
        self.armed = Some((target, task));
    }

    pub(super) fn disarm(&mut self) {
        self.armed = None;
    }

    pub(super) fn created(&self) -> bool {
        self.created
    }

    pub(super) fn mark_created(&mut self) {
        self.created = true;
    }

    pub(super) fn clear(&mut self) -> bool {
        self.armed = None;
        self.created = false;
        self.hover.take().is_some()
    }
}

pub(super) struct Grab {
    pub(super) items: Vec<Item>,
    pub(super) export: Vec<Item>,
    pub(super) letter: Option<Letter>,
}

#[derive(Default)]
pub struct Session {
    dragging: bool,
    hovering: bool,
    lingering: bool,
    pointer: Option<Point<Pixels>>,
    over: Option<Target>,
    offer: Option<Offer>,
    pressed: Option<(Grab, Point<Pixels>)>,
    lent: Option<Grab>,
    automatic: bool,
    picking: bool,
    dismissed: Option<Instant>,
    displaced: bool,
    frozen: Option<Look>,
    task: Option<Task<()>>,
    workspace_dwell: WorkspaceDwell,
}

impl Session {
    pub fn end(&mut self) {
        if self.automatic {
            log::debug!("Automatic session ended");
        }
        self.automatic = false;
        self.task = None;
    }

    fn reset(&mut self) {
        self.end();
        self.dragging = false;
        self.hovering = false;
        self.lingering = false;
        self.pointer = None;
        self.over = None;
        self.pressed = None;
        self.workspace_dwell.clear();
    }

    pub fn automatic(&self) -> bool {
        self.automatic
    }

    pub fn offer(&self) -> Option<&Offer> {
        self.offer.as_ref()
    }

    pub(super) fn press(&mut self, items: Vec<Item>, at: Point<Pixels>) {
        self.pressed = Some((Grab { export: items.clone(), items, letter: None }, at));
    }

    pub(super) fn press_grab(&mut self, grab: Grab, at: Point<Pixels>) {
        self.pressed = Some((grab, at));
    }

    pub(super) fn release(&mut self) {
        self.pressed = None;
    }

    pub(super) fn pull(&mut self, event: &MouseMoveEvent) -> Option<Grab> {
        let (_, origin) = self.pressed.as_ref()?;
        if event.pressed_button != Some(MouseButton::Left) {
            self.pressed = None;
            return None;
        }
        let delta = event.position - *origin;
        if delta.x.abs() + delta.y.abs() < DRAG_THRESHOLD {
            return None;
        }
        self.pressed.take().map(|(grab, _)| grab)
    }

    pub(super) fn lend(&mut self, grab: Grab) {
        self.offer = Some(Offer::of(&grab.export));
        self.lent = Some(grab);
    }

    pub(super) fn returned(&mut self) -> Option<Grab> {
        self.offer = None;
        self.lent.take()
    }

    pub(super) fn lend_ended(&mut self) {
        self.lent = None;
        self.offer = None;
        self.over = None;
        self.workspace_dwell.clear();
    }

    pub(crate) fn workspace_hover(&self) -> Option<WorkspaceHover> {
        self.workspace_dwell.hover
    }

    pub(super) fn pointer(&self) -> Option<Point<Pixels>> {
        self.pointer
    }

    pub(super) fn clear_over(&mut self) -> bool {
        self.over.take().is_some()
    }

    pub(super) fn dwell_mut(&mut self) -> &mut WorkspaceDwell {
        &mut self.workspace_dwell
    }

    pub fn look(&self) -> Look {
        self.frozen.unwrap_or(Look {
            active: self.dragging || self.hovering || self.lingering,
            hovering: self.hovering,
            over: self.over,
        })
    }

    fn freeze(&mut self) {
        self.frozen = Some(self.look());
    }

    fn thaw(&mut self) {
        self.frozen = None;
    }

    #[cfg(test)]
    pub(super) fn watching(&self) -> bool {
        self.task.is_some()
    }

    #[cfg(test)]
    pub fn dragging(&self) -> bool {
        self.dragging
    }

    #[cfg(test)]
    pub(super) fn lingering(&self) -> bool {
        self.lingering
    }

    pub(super) fn picking(&self) -> bool {
        self.picking
    }

    #[cfg(test)]
    pub(super) fn set_picking(&mut self, picking: bool) {
        self.picking = picking;
    }

    pub fn lending(&self) -> bool {
        self.lent.is_some()
    }

    pub(super) fn lent_workspace(&self) -> Option<WorkspaceId> {
        self.lent.as_ref()?.items.first().map(|item| item.workspace)
    }

    pub(super) fn lent_only_notes(&self) -> bool {
        self.lent.as_ref().is_some_and(|grab| !grab.items.is_empty() && grab.items.iter().all(Item::note))
    }

    pub(super) fn just_dismissed(&self, now: Instant) -> bool {
        self.dismissed.is_some_and(|at| now.saturating_duration_since(at) < DISMISS_GRACE)
    }
}

#[derive(Default)]
struct RegionData {
    tiles: Vec<(Bounds<Pixels>, TileId)>,
    zone: Option<Bounds<Pixels>>,
    shelf_area: Option<Bounds<Pixels>>,
    cancel: Option<Bounds<Pixels>>,
    workspace_trigger: Option<Bounds<Pixels>>,
    workspace_menu: Option<Bounds<Pixels>>,
    workspace_rows: Vec<(Bounds<Pixels>, WorkspaceId)>,
    workspace_new: Option<Bounds<Pixels>>,
    hits: Vec<(usize, Bounds<Pixels>)>,
    found: usize,
}

#[derive(Clone, Default)]
pub struct Regions(Rc<RefCell<RegionData>>);

impl Regions {
    pub fn clear(&self) {
        *self.0.borrow_mut() = RegionData::default();
    }

    pub fn count_hit(&self) -> usize {
        let mut data = self.0.borrow_mut();
        let index = data.found;
        data.found += 1;
        index
    }

    pub fn hit_count(&self) -> usize {
        self.0.borrow().found
    }

    pub fn add_hit(&self, index: usize, bounds: Bounds<Pixels>) {
        self.0.borrow_mut().hits.push((index, bounds));
    }

    pub(super) fn hit(&self, index: usize) -> Option<Bounds<Pixels>> {
        self.0.borrow().hits.iter().find(|(hit, _)| *hit == index).map(|(_, bounds)| *bounds)
    }

    pub fn set_cancel(&self, bounds: Bounds<Pixels>) {
        self.0.borrow_mut().cancel = Some(bounds);
    }

    pub fn add_tile(&self, bounds: Bounds<Pixels>, id: TileId) {
        self.0.borrow_mut().tiles.push((bounds, id));
    }

    pub fn set_zone(&self, bounds: Bounds<Pixels>) {
        self.0.borrow_mut().zone = Some(bounds);
    }

    pub fn set_shelf_area(&self, bounds: Bounds<Pixels>) {
        self.0.borrow_mut().shelf_area = Some(bounds);
    }

    pub fn set_workspace_trigger(&self, bounds: Bounds<Pixels>) {
        if !bounds.is_empty() {
            self.0.borrow_mut().workspace_trigger = Some(bounds);
        }
    }

    pub fn set_workspace_menu(&self, bounds: Bounds<Pixels>) {
        if !bounds.is_empty() {
            self.0.borrow_mut().workspace_menu = Some(bounds);
        }
    }

    pub fn add_workspace_row(&self, bounds: Bounds<Pixels>, id: WorkspaceId) {
        if !bounds.is_empty() {
            self.0.borrow_mut().workspace_rows.push((bounds, id));
        }
    }

    pub fn set_workspace_new(&self, bounds: Bounds<Pixels>) {
        if !bounds.is_empty() {
            self.0.borrow_mut().workspace_new = Some(bounds);
        }
    }

    pub fn zone(&self) -> Option<Bounds<Pixels>> {
        self.0.borrow().zone
    }

    pub(super) fn workspace_trigger(&self) -> Option<Bounds<Pixels>> {
        self.0.borrow().workspace_trigger
    }

    pub(super) fn in_workspace_trigger(&self, position: Point<Pixels>) -> bool {
        self.0.borrow().workspace_trigger.is_some_and(|bounds| bounds.contains(&position))
    }

    pub(super) fn in_workspace_menu(&self, position: Point<Pixels>) -> bool {
        self.0.borrow().workspace_menu.is_some_and(|bounds| bounds.contains(&position))
    }

    pub(super) fn workspace_row_at(&self, position: Point<Pixels>) -> Option<WorkspaceId> {
        self.0.borrow().workspace_rows.iter().find(|(bounds, _)| bounds.contains(&position)).map(|(_, id)| *id)
    }

    pub(super) fn in_workspace_new(&self, position: Point<Pixels>) -> bool {
        self.0.borrow().workspace_new.is_some_and(|bounds| bounds.contains(&position))
    }

    pub(super) fn in_drop_area(&self, position: Point<Pixels>) -> bool {
        self.target_at(position).is_some()
            || (self.0.borrow().zone.is_none()
                && self.0.borrow().shelf_area.is_some_and(|bounds| bounds.contains(&position)))
    }

    pub(super) fn drop_target(&self, position: Point<Pixels>, moving: bool) -> Option<Target> {
        self.target_at(position).or_else(|| (moving && self.in_drop_area(position)).then_some(Target::Shelf))
    }

    #[cfg(test)]
    pub fn tile(&self, id: TileId) -> Option<Bounds<Pixels>> {
        self.0.borrow().tiles.iter().find(|(_, tile)| *tile == id).map(|(bounds, _)| *bounds)
    }

    pub fn tiles(&self) -> Vec<(Bounds<Pixels>, TileId)> {
        self.0.borrow().tiles.clone()
    }

    pub(super) fn target_at(&self, position: Point<Pixels>) -> Option<Target> {
        let data = self.0.borrow();
        if data.cancel.is_some_and(|bounds| bounds.contains(&position)) {
            return Some(Target::Cancel);
        }
        let tile = data.tiles.iter().find(|(bounds, _)| bounds.contains(&position)).map(|(_, id)| Target::Tile(*id));
        tile.or_else(|| data.zone.filter(|bounds| bounds.contains(&position)).map(|_| Target::Shelf))
    }
}

impl Shelf {
    pub(crate) fn session(&self) -> &Session {
        &self.session
    }

    pub(crate) fn regions(&self) -> &Regions {
        &self.regions
    }

    pub(crate) fn caption_sink(&self) -> impl Fn(Caption) + 'static {
        let desktop = self.desktop.clone();
        move |caption| desktop.set_caption(caption)
    }

    pub(crate) fn zoom(&self) -> f32 {
        design::zoom(self.store.settings().scale)
    }

    pub(crate) fn sync_window(&mut self, window: &mut Window, cx: &App) {
        let fade = self.fade.read(cx);
        if !fade.animating() {
            self.desktop.set_alpha(fade.level(cx.background_executor().now()));
        }
        window.set_opacity(self.store.settings().opacity());
        window.set_rem_size(px(design::BASE * self.zoom()));
        let backdrop = self.store.settings().backdrop();
        if self.backdrop != backdrop {
            self.backdrop = backdrop;
            window.set_background_appearance(backdrop);
        }
    }

    pub(super) fn dialog<T: Send + 'static>(
        &mut self,
        cx: &mut Context<Self>,
        job: impl FnOnce() -> anyhow::Result<Option<T>> + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        self.session.end();
        self.session.picking = true;
        self.background(cx, job, move |shelf, result, cx| {
            shelf.session.picking = false;
            match result {
                Ok(Some(value)) => done(shelf, value, cx),
                Ok(None) => {}
                Err(error) => shelf.fail(error.to_string(), cx),
            }
        });
    }

    pub(super) fn reveal(&mut self, cx: &mut Context<Self>) {
        self.session.lingering = false;
        self.return_home(cx);
        self.refresh(cx);
        self.appear(true, cx);
    }

    fn near_cursor(&self) -> bool {
        self.store.settings().automatic && self.store.settings().near_cursor
    }

    fn return_home(&mut self, cx: &mut Context<Self>) {
        if !self.session.displaced || self.desktop.visible() {
            return;
        }
        self.session.displaced = false;
        let position = self.store.settings().position;
        self.after_update(move |desktop| desktop.place(position), cx);
    }

    pub(super) fn shown(&self, cx: &App) -> bool {
        self.desktop.visible() && !self.fade.read(cx).hiding()
    }

    pub(super) fn follow_fade(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let fade = self.fade.read(cx);
        self.desktop.set_alpha(fade.level(cx.background_executor().now()));
        if fade.animating() {
            let this = cx.entity().downgrade();
            window.on_next_frame(move |window, cx| {
                let _ = this.update(cx, |shelf, cx| shelf.guarded(cx, |shelf, cx| shelf.follow_fade(window, cx)));
            });
        }
    }

    fn fades(&self) -> bool {
        self.window_motion() && self.preview().is_none_or(|preview| preview.host.is_none())
    }

    pub(super) fn appear(&mut self, activate: bool, cx: &mut Context<Self>) {
        log::debug!("Showing the window, activate: {activate}");
        self.session.thaw();
        self.find_recycled(cx);
        if !self.desktop.visible() {
            self.tabs.restart_line();
            self.sweep_expired(cx);
        }
        if self.fades() {
            let from_zero = !self.desktop.visible();
            self.fade.update(cx, |fade, cx| fade.fade_in(from_zero, cx));
        } else {
            self.fade.update(cx, |fade, cx| fade.reset(cx));
        }
        self.after_update(move |desktop| desktop.show(activate), cx);
        self.animations.update(cx, |animations, cx| animations.set_active(true, cx));
        self.sync_animations(cx);
    }

    fn begin_drag(&mut self, cx: &mut Context<Self>) {
        self.session.offer = None;
        self.session.dragging = true;
        self.session.lingering = false;
        if self.note().is_some() {
            self.adopt_outside_edits(cx);
        }
    }

    pub(super) fn drag_started(&mut self, cx: &mut Context<Self>) {
        self.begin_drag(cx);
        if !self.store.settings().automatic {
            log::debug!("Drag started, auto-show is off");
            return;
        }
        self.show_drop_targets(cx);
    }

    pub(super) fn drag_reached_corner(&mut self, cx: &mut Context<Self>) {
        log::debug!("Drag reached the hot corner");
        self.begin_drag(cx);
        self.show_drop_targets(cx);
    }

    fn show_drop_targets(&mut self, cx: &mut Context<Self>) {
        if self.share().is_some() {
            return;
        }
        if self.shown(cx) && self.note().is_some() {
            log::debug!("Drag started while a note is open, keeping the note for attachments");
            self.confirming = None;
            self.menu.close();
            cx.notify();
            return;
        }
        if !matches!(self.screen, Screen::Shelf) {
            log::debug!("Drag started, leaving the open page for the drop targets");
        }
        self.navigate(Screen::Shelf, cx);
        self.confirming = None;
        self.menu.close();
        if self.shown(cx) {
            log::debug!("Drag started, the window is already visible");
        } else {
            log::debug!("Drag started, showing the window without focus");
            self.session.automatic = true;
            self.refresh(cx);
            if self.near_cursor() && !self.desktop.visible() {
                self.session.displaced = true;
                self.after_update(|desktop| desktop.place_near_cursor(), cx);
            }
            self.appear(false, cx);
        }
        if self.session.automatic {
            self.watch_session(cx);
        }
        cx.notify();
    }

    pub(super) fn drag_ended(&mut self, cx: &mut Context<Self>) {
        let inside = self.desktop.pointer_inside();
        log::debug!("Drag ended, pointer inside the window: {inside}");
        self.session.dragging = false;
        self.session.hovering = false;
        self.session.lingering = self.session.automatic && !inside;
        self.end_workspace_drag(cx);
        cx.notify();
        if self.session.automatic {
            self.watch_session(cx);
        }
    }

    pub(super) fn hover_changed(&mut self, hovering: bool, cx: &mut Context<Self>) {
        if hovering && self.share().is_some() {
            self.desktop.set_reject(true);
            return;
        }
        self.session.hovering = hovering;
        if hovering {
            self.menu.close();
            if self.note().is_none() {
                self.navigate(Screen::Shelf, cx);
            }
            self.confirming = None;
        } else {
            self.session.pointer = None;
            self.session.over = None;
            self.end_workspace_drag(cx);
            self.desktop.set_reject(false);
        }
        cx.notify();
    }

    pub(crate) fn moving_workspace(&self) -> bool {
        self.session.lent_workspace().is_some_and(|source| source != self.store.workspace())
    }

    pub(super) fn pointer_moved(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        if self.share().is_some() {
            self.desktop.set_reject(true);
            return;
        }
        self.session.pointer = Some(position);
        if self.drag_workspace_pointer(position, cx) {
            return;
        }
        let exporting = self.desktop.exporting();
        let moving = self.moving_workspace();
        let over = self.regions.drop_target(position, moving);
        let lands = match over {
            Some(Target::Tile(tile)) => !self.refuses(tile),
            Some(Target::Shelf) => !exporting || moving,
            Some(Target::Cancel) => exporting,
            None => false,
        };
        self.desktop.set_reject((exporting || self.regions.zone().is_some()) && !lands);
        if over != self.session.over {
            self.session.over = over;
            cx.notify();
        }
    }

    pub(super) fn offered(&mut self, offer: Offer, cx: &mut Context<Self>) {
        self.session.offer = Some(offer);
        cx.notify();
    }

    pub(super) fn dropped_target(&self) -> Option<Target> {
        self.session.pointer.and_then(|position| self.regions.target_at(position))
    }

    pub(super) fn dismiss(&mut self, pressed: bool, cx: &mut Context<Self>) {
        if !self.shown(cx)
            || self.store.settings().pinned
            || self.session.picking
            || self.deleted.restoring()
            || self.desktop.exporting()
            || self.share().is_some()
        {
            return;
        }
        if pressed || self.desktop.buttons_down() {
            log::debug!("Clicked outside or lost focus while a button is held, deciding after release");
            self.session.automatic = true;
            self.watch_session(cx);
            return;
        }
        self.auto_hide("clicked outside or focus moved to another window", cx);
    }

    fn auto_hide(&mut self, reason: &'static str, cx: &mut Context<Self>) {
        self.hide_and_mark(reason, cx);
    }

    fn hide_and_mark(&mut self, reason: &'static str, cx: &mut Context<Self>) {
        self.hide(reason, cx);
        self.session.dismissed = Some(cx.background_executor().now());
    }

    pub(super) fn hide_during_drag(&mut self, cx: &mut Context<Self>) {
        self.hide_and_mark("right button pressed during a drag", cx);
    }

    pub(super) fn recently_dismissed(&self, cx: &App) -> bool {
        self.session.just_dismissed(cx.background_executor().now())
    }

    fn should_stay(&self) -> bool {
        self.session.picking
            || self.deleted.restoring()
            || self.session.dragging
            || self.desktop.exporting()
            || self.desktop.buttons_down()
            || self.desktop.pointer_inside()
            || self.share().is_some()
    }

    fn settle(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.session.lingering) {
            cx.notify();
        }
    }

    fn watch_session(&mut self, cx: &mut Context<Self>) {
        if self.session.task.is_some() {
            return;
        }
        self.session.task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(POLL).await;
                let done = this
                    .update(cx, |shelf, cx| {
                        if !shelf.session.automatic || shelf.store.settings().pinned {
                            shelf.session.task = None;
                            shelf.settle(cx);
                            return true;
                        }
                        if shelf.should_stay() {
                            shelf.settle(cx);
                            return false;
                        }
                        shelf.session.task = None;
                        shelf.auto_hide("buttons released and pointer outside the window", cx);
                        true
                    })
                    .unwrap_or(true);
                if done {
                    break;
                }
            }
        }));
    }

    pub fn hide(&mut self, reason: &str, cx: &mut Context<Self>) {
        log::debug!("Hiding the window: {reason}");
        let window = self.window;
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, cx| cx.stop_active_drag(window));
        });
        self.notices.update(cx, |notices, cx| notices.clear(cx));
        let animated = self.fades();
        if animated {
            self.session.freeze();
        }
        self.session.reset();
        self.stop_recording(cx);
        if animated {
            self.fade.update(cx, |fade, cx| fade.fade_out(cx));
        } else {
            self.hidden(cx);
        }
        cx.notify();
    }

    pub(super) fn hidden(&mut self, cx: &mut Context<Self>) {
        self.session.thaw();
        self.confirming = None;
        self.menu.close();
        self.navigate(Screen::Shelf, cx);
        self.return_to_pinned_tab(cx);
        self.animations.update(cx, |animations, cx| animations.set_active(false, cx));
        self.after_update(|desktop| desktop.hide(), cx);
    }
}
