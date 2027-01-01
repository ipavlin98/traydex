use super::{Editor, Ended, Job, JobKind, Notice, Page, Screen, Shelf, Waiting};
use crate::actions::{self, Action, Field, Presence, Slot, TileId, Tiles, Tool};
use crate::geometry;
use crate::glide::Glide;
use crate::i18n::{fill, tr};
use crate::input::{Changed, Submitted, TextInput};
use crate::store::Payload;
use crate::system::PathPicker;
use gpui::*;
use std::path::PathBuf;

const STRIP_SLACK: f32 = 0.5;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Edge {
    Start,
    End,
}

#[derive(Clone, Copy)]
pub enum Lane {
    Tiles,
    Tabs,
}

impl Edge {
    pub const BOTH: [Edge; 2] = [Edge::Start, Edge::End];

    pub fn hidden(self, offset: Pixels, max: Pixels) -> bool {
        let offset = offset.min(max).max(px(0.));
        let hidden = match self {
            Edge::Start => offset,
            Edge::End => max - offset,
        };
        hidden > px(1.)
    }

    pub fn target(self, strip: &ScrollHandle, from: Pixels, cover: Pixels) -> Pixels {
        let view = strip.bounds();
        let tiles: Vec<(f32, f32)> = (0..)
            .map_while(|index| strip.bounds_for_item(index))
            .map(|tile| ((tile.left() - view.left()).into(), (tile.right() - view.left()).into()))
            .collect();
        let target = px(self.page(f32::from(-from), view.size.width.into(), &tiles, cover.into()));
        -target.min(strip.max_offset().x).max(px(0.))
    }

    fn page(self, offset: f32, width: f32, tiles: &[(f32, f32)], cover: f32) -> f32 {
        let clear = width - cover * 2.;
        match self {
            Edge::End => {
                let limit = offset + width - cover + STRIP_SLACK;
                let Some((start, _)) = tiles.iter().find(|(_, end)| *end > limit) else {
                    return f32::MAX;
                };
                if start - cover > offset { start - cover } else { offset + clear }
            }
            Edge::Start => {
                let limit = offset + cover - STRIP_SLACK;
                let Some((_, end)) = tiles.iter().rev().find(|(start, _)| *start < limit) else {
                    return 0.;
                };
                if end - width + cover < offset { end - width + cover } else { offset - clear }
            }
        }
    }
}

pub(super) struct Strip {
    pub(super) scroll: ScrollHandle,
    glide: Entity<Glide>,
}

impl Strip {
    pub(super) fn new(cx: &mut App) -> Self {
        Self { scroll: ScrollHandle::new(), glide: cx.new(|_| Glide::default()) }
    }
}

impl Shelf {
    pub(super) fn perform(&mut self, tile: TileId, payload: Payload, cx: &mut Context<Self>) {
        let Some(mut action) = self.tiles.get(tile).cloned() else {
            return self.ingest(payload, cx);
        };
        if action.cancels() {
            return log::debug!("The cancel tile does nothing");
        }
        if matches!(action.kind, actions::Kind::Note) {
            return self.note_from_payload(payload, cx);
        }
        action.use_default(self.store.settings().tile_output);
        let title = action.title();
        let label = action.job_label();
        let timeout = action.timeout();
        let pending = actions::pending(&action, &payload);
        let waited = pending.is_some();
        log::info!("Action \"{title}\" started with {}", payload.describe());
        let searches = matches!(action.kind, actions::Kind::Search { .. });
        let subject = payload.subject();
        let storage = self.store.storage().clone();
        let services = self.services.clone();
        self.dismiss_notice(Notice::Toast, cx);
        let id = self.run_job(
            cx,
            JobKind::Action { tile, timeout },
            label,
            subject,
            move |progress| actions::run(&action, payload, progress, &storage, &*services),
            move |shelf, id, ended, cx| {
                let Ended::Finished(result) = ended else {
                    return log::info!("Action \"{title}\" stopped");
                };
                shelf.finish(title, id, waited, result, cx);
            },
        );
        if searches && !self.store.settings().pinned {
            self.hide("web search", cx);
        }
        if let Some(pending) = pending {
            self.show(Screen::Waiting(Waiting { job: id, pending }), cx);
        }
    }

    pub fn presence(&self, tool: Tool) -> Presence {
        self.tiles.presence(tool)
    }

    pub(super) fn detect_tools(&mut self, cx: &mut Context<Self>) {
        let storage = self.store.storage().clone();
        let services = self.services.clone();
        let scan = self.tiles.begin_scan();
        self.background(
            cx,
            move || Ok((Tiles::detect_tools(&storage, &*services), actions::scan_plugins(&storage))),
            move |shelf, found, cx| {
                if let Ok((tools, plugins)) = found
                    && shelf.tiles.finish_scan(scan, tools, plugins)
                {
                    cx.notify();
                }
            },
        );
    }

    pub fn tool_job<'a>(&self, tool: Tool, cx: &'a App) -> Option<&'a Job> {
        self.jobs.read(cx).for_tool(tool)
    }

    pub fn ready(&self, action: &Action) -> bool {
        self.tiles.ready(action)
    }

    pub fn refuses(&self, tile: TileId) -> bool {
        if self.session.lent_only_notes()
            && self.tiles.get(tile).is_some_and(|action| matches!(action.kind, actions::Kind::Note))
        {
            return true;
        }
        let Some(offer) = self.session.offer() else {
            return false;
        };
        self.tiles.get(tile).is_some_and(|action| !action.accepts(offer))
    }

    pub fn install(&mut self, tool: Tool, place: Slot, cx: &mut Context<Self>) {
        if self.tool_job(tool, cx).is_some() {
            return;
        }
        let name = tool.name();
        let label = format!("{}…", tool.download_label());
        log::info!("Installing {name}");
        let storage = self.store.storage().clone();
        let services = self.services.clone();
        self.run_job(
            cx,
            JobKind::Install { tool, place },
            label,
            None,
            move |progress| tool.install(&storage, &*services, progress),
            move |shelf, _, ended, cx| {
                shelf.detect_tools(cx);
                match ended {
                    Ended::Finished(Ok(path)) => log::info!("{name} installed: {}", path.display()),
                    Ended::Finished(Err(error)) => shelf.fail(format!("{error:#}"), cx),
                    Ended::Stopped => log::info!("{name} installation cancelled"),
                }
                cx.notify();
            },
        );
    }

    pub fn cancel_install(&mut self, tool: Tool, cx: &mut Context<Self>) {
        if let Some(job) = self.tool_job(tool, cx) {
            job.progress.cancel();
            cx.notify();
        }
    }

    pub fn remove_tool(&mut self, tool: Tool, cx: &mut Context<Self>) {
        if let Err(error) = tool.remove(self.store.storage()) {
            return self.fail(error.to_string(), cx);
        }
        log::info!("{} removed", tool.name());
        self.detect_tools(cx);
        cx.notify();
    }

    pub fn stop_jobs(&mut self, cx: &mut Context<Self>) {
        self.jobs.update(cx, |jobs, cx| jobs.stop_all(cx));
        if matches!(self.screen, Screen::Waiting(_)) {
            self.navigate(Screen::Shelf, cx);
        }
    }

    pub fn open_job(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = self
            .jobs
            .read(cx)
            .iter()
            .rev()
            .find_map(|job| Some((job.workspace(), self.tiles.find_in(job.workspace(), job.place()?)?)));
        let Some((workspace, tile)) = target else {
            return;
        };
        self.switch_workspace(workspace, window, cx);
        if workspace == self.store.workspace() {
            self.open_editor(tile, None, window, cx);
        }
    }

    pub(super) fn fit(&self, cx: &mut Context<Self>) {
        let zoom = self.zoom();
        let (width, height) = geometry::least_size(self.layout(), self.tiles.len());
        let (width, height) = (width * zoom, height * zoom);
        self.after_update(move |desktop| desktop.set_min_size(width, height), cx);
    }

    pub(super) fn save_tiles(&mut self, cx: &mut Context<Self>) {
        self.save_tiles_in(self.store.workspace(), cx);
        self.fit(cx);
        cx.notify();
    }

    pub(super) fn save_tiles_in(&mut self, workspace: crate::store::WorkspaceId, cx: &mut Context<Self>) {
        let result = if workspace.is_main() { self.tiles.save() } else { self.tiles.save_workspaces(&mut self.store) };
        if let Err(error) = result {
            self.fail(fill(tr().actions_save_failed, &error), cx);
        }
    }

    pub(super) fn leave_editor(&mut self, cx: &mut Context<Self>) {
        if self.page() == Page::Edit {
            self.navigate(Screen::Actions, cx);
        }
    }

    pub(crate) fn tiles(&self) -> &Tiles {
        &self.tiles
    }

    pub(crate) fn record_fitting_width(&self, width: f32) {
        self.fitting_width.set(width);
    }

    fn strip(&self, lane: Lane) -> &Strip {
        match lane {
            Lane::Tiles => &self.tile_strip,
            Lane::Tabs => &self.tab_strip,
        }
    }

    pub(crate) fn lane(&self, lane: Lane) -> &ScrollHandle {
        &self.strip(lane).scroll
    }

    pub(crate) fn lane_glide(&self, lane: Lane) -> &Entity<Glide> {
        &self.strip(lane).glide
    }

    pub fn scroll_lane(&mut self, lane: Lane, edge: Edge, cover: Pixels, cx: &mut Context<Self>) {
        let Strip { scroll, glide } = self.strip(lane);
        let current = scroll.offset().x;
        let target = edge.target(scroll, glide.read(cx).destination(current), cover);
        glide.update(cx, |glide, _| glide.aim(current, target));
        cx.notify();
    }

    pub fn has_action(&self, slot: &Slot) -> bool {
        self.tiles.find(slot).is_some()
    }

    pub(super) fn add_action(&mut self, action: Action, cx: &mut Context<Self>) -> Option<TileId> {
        if self.refuse_when_full(cx) {
            return None;
        }
        let tile = self.tiles.add(action)?;
        self.save_tiles(cx);
        Some(tile)
    }

    fn refuse_when_full(&mut self, cx: &mut Context<Self>) -> bool {
        let full = self.tiles.full();
        if full {
            self.fail(fill(tr().tiles_full, actions::MAX_TILES), cx);
        }
        full
    }

    pub fn move_tile(&mut self, tile: TileId, target: TileId, cx: &mut Context<Self>) {
        if self.tiles.move_to(tile, target) {
            self.save_tiles(cx);
        }
    }

    pub fn add_or_edit(&mut self, action: Action, focus: Option<Field>, window: &mut Window, cx: &mut Context<Self>) {
        let tile = match self.tiles.find(&action.slot()) {
            Some(tile) => Some(tile),
            None => self.add_action(action, cx),
        };
        if let Some(tile) = tile {
            self.open_editor(tile, focus, window, cx);
        }
    }

    pub fn add_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let search = |url: &str| Action::new(actions::Kind::Search { url: url.into() });
        let action = actions::ENGINES
            .into_iter()
            .map(search)
            .find(|action| !self.has_action(&action.slot()))
            .unwrap_or_else(|| search(""));
        let focus = (!action.ready()).then_some(Field::SearchUrl);
        self.add_or_edit(action, focus, window, cx);
    }

    pub fn set_engine(&mut self, tile: TileId, engine: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(actions::Kind::Search { url }) = self.tiles.get_mut(tile).map(|a| &mut a.kind) else {
            return;
        };
        *url = engine.into();
        self.save_tiles(cx);
        self.open_editor(tile, engine.is_empty().then_some(Field::SearchUrl), window, cx);
    }

    pub fn toggle_action(&mut self, action: Action, focus: Option<Field>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tile) = self.tiles.existing(&action) {
            return self.remove_action(tile, cx);
        }
        let Some(tile) = self.add_action(action, cx) else {
            return;
        };
        if focus.is_some() || self.tiles.get(tile).is_some_and(|action| !self.ready(action) || matches!(&action.kind, actions::Kind::Custom(custom) if custom.plugin().is_some_and(actions::Plugin::multiple_instances))) {
            self.open_editor(tile, focus, window, cx);
        }
    }

    pub fn open_editor(&mut self, tile: TileId, focus: Option<Field>, window: &mut Window, cx: &mut Context<Self>) {
        self.edit(tile, cx);
        if let Some(input) = focus.and_then(|field| self.editor()?.input(field)) {
            input.update(cx, |input, cx| input.focus(window, cx));
        }
    }

    pub(super) fn editor_input(
        &self,
        value: String,
        placeholder: String,
        secret: bool,
        subscriptions: &mut Vec<Subscription>,
        cx: &mut Context<Self>,
        on_change: impl Fn(&mut Self, String, &mut Context<Self>) + 'static,
    ) -> Entity<TextInput> {
        let input = cx.new(|cx| TextInput::new(value, placeholder, secret, cx));
        subscriptions.push(cx.subscribe(&input, move |shelf, input, _: &Changed, cx| {
            let text = input.read(cx).text().to_string();
            on_change(shelf, text, cx);
        }));
        subscriptions.push(cx.subscribe(&input, |shelf, _, _: &Submitted, cx| shelf.leave_editor(cx)));
        input
    }

    pub(super) fn edit(&mut self, tile: TileId, cx: &mut Context<Self>) {
        let Some(action) = self.tiles.get(tile) else {
            return;
        };
        let languages = match action.kind {
            actions::Kind::Ocr { .. } => self.services.ocr_languages(),
            _ => Vec::new(),
        };
        let (settings, mut subscriptions) = self.setting_inputs(tile, action, cx);
        let mut inputs = Vec::new();
        for &field in action.fields() {
            let placeholder = match field {
                Field::Name => action.default_title(),
                Field::Description => action.verb().to_string(),
                _ => field.placeholder().to_string(),
            };
            let input = self.editor_input(
                action.text(field),
                placeholder,
                field.secret(),
                &mut subscriptions,
                cx,
                move |shelf, text, cx| {
                    shelf.set_text(tile, field, text, cx);
                },
            );
            inputs.push((field, input));
        }
        self.navigate(Screen::Edit(Editor { tile, inputs, settings, languages, _subscriptions: subscriptions }), cx);
    }

    pub(super) fn edit_tile(&mut self, tile: TileId, cx: &mut Context<Self>, change: impl FnOnce(&mut Action) -> bool) {
        if self.tiles.get_mut(tile).is_some_and(change) {
            self.save_tiles(cx);
        }
    }

    fn set_text(&mut self, tile: TileId, field: Field, text: String, cx: &mut Context<Self>) {
        self.edit_tile(tile, cx, |action| {
            let Some(slot) = action.text_mut(field) else {
                return false;
            };
            *slot = text;
            true
        });
    }

    pub fn set_copy(&mut self, tile: TileId, copy: bool, cx: &mut Context<Self>) {
        self.edit_tile(tile, cx, |action| {
            let (actions::Kind::Move { folder } | actions::Kind::Copy { folder }) = &action.kind else {
                return false;
            };
            let folder = folder.clone();
            action.kind = if copy { actions::Kind::Copy { folder } } else { actions::Kind::Move { folder } };
            true
        });
    }

    pub fn set_icon_only(&mut self, tile: TileId, on: bool, cx: &mut Context<Self>) {
        self.edit_tile(tile, cx, |action| {
            action.icon_only = on;
            true
        });
    }

    pub fn set_destination(&mut self, tile: TileId, destination: actions::Destination, cx: &mut Context<Self>) {
        self.menu.close();
        self.edit_tile(tile, cx, |action| {
            action.destination = destination;
            true
        });
    }

    pub fn set_hash_copy(&mut self, tile: TileId, choice: Option<actions::Algorithm>, cx: &mut Context<Self>) {
        self.edit_tile(tile, cx, |action| {
            let actions::Kind::Hash { algorithm, .. } = &mut action.kind else {
                return false;
            };
            action.skip_clipboard = choice.is_none();
            if let Some(choice) = choice {
                *algorithm = choice;
            }
            true
        });
    }

    pub fn edit_kind(&mut self, tile: TileId, cx: &mut Context<Self>, change: impl FnOnce(&mut actions::Kind)) {
        self.edit_tile(tile, cx, |action| {
            change(&mut action.kind);
            true
        });
    }

    pub fn change_path(&mut self, tile: TileId, cx: &mut Context<Self>) {
        let Some(action) = self.tiles.get(tile) else {
            return;
        };
        let Some(current) = action.path().map(PathBuf::from) else {
            return;
        };
        let (title, picker) = if matches!(action.kind, actions::Kind::Run { .. }) {
            (tr().pick_program, PathPicker::Program)
        } else {
            (tr().pick_folder, PathPicker::Folder)
        };
        let services = self.services.clone();
        self.dialog(
            cx,
            move || {
                services.pick(title, picker).map(|picked| {
                    picked.map(|path| {
                        let names = (services.display_name(&current), services.display_name(&path));
                        (path, names)
                    })
                })
            },
            move |shelf, (path, (old, new)), cx| shelf.set_path(tile, path, &old, new, cx),
        );
    }

    fn set_path(&mut self, tile: TileId, path: PathBuf, old: &str, new: String, cx: &mut Context<Self>) {
        let Some(action) = self.tiles.get_mut(tile) else {
            return;
        };
        if let Some(slot) = action.path_mut() {
            *slot = path;
        }
        if action.name.is_empty() || action.name == old {
            action.name = new.clone();
            if let Some(input) = self.editor().filter(|editor| editor.tile == tile).and_then(|e| e.input(Field::Name)) {
                input.update(cx, |input, cx| input.set_text(new, cx));
            }
        }
        self.save_tiles(cx);
    }

    pub fn pick_action(
        &mut self,
        title: &'static str,
        picker: PathPicker,
        kind: fn(PathBuf) -> actions::Kind,
        cx: &mut Context<Self>,
    ) {
        if self.refuse_when_full(cx) {
            return;
        }
        let services = self.services.clone();
        self.dialog(
            cx,
            move || {
                services.pick(title, picker).map(|picked| {
                    picked.map(|path| Action { name: services.display_name(&path), ..Action::new(kind(path)) })
                })
            },
            |shelf, action, cx| {
                shelf.add_action(action, cx);
            },
        );
    }

    pub fn remove_action(&mut self, tile: TileId, cx: &mut Context<Self>) {
        let Some(slot) = self.tiles.remove(tile) else {
            return;
        };
        self.jobs.read(cx).cancel_installs(self.store.workspace(), &slot);
        self.leave_editor(cx);
        self.save_tiles(cx);
    }

    pub fn restore_action(&mut self, id: TileId, window: &mut Window, cx: &mut Context<Self>) {
        if self.refuse_when_full(cx) {
            return;
        }
        if let Some(tile) = self.tiles.restore(id) {
            self.save_tiles(cx);
            self.open_editor(tile, None, window, cx);
        } else {
            self.fail(tr().tile_already_active, cx);
        }
    }

    pub fn ask_forget(&mut self, id: TileId, cx: &mut Context<Self>) {
        self.confirming = Some(super::Confirm::Forget(id));
        cx.notify();
    }

    pub(super) fn forget_action(&mut self, id: TileId, cx: &mut Context<Self>) {
        if self.tiles.forget(id) {
            self.save_tiles(cx);
        }
    }

    pub(super) fn reset_tiles(&mut self, cx: &mut Context<Self>) {
        if let Err(error) = self.tiles.reset(&*self.services) {
            self.fail(fill(tr().actions_save_failed, &error), cx);
        } else if !self.store.workspace().is_main() {
            self.save_tiles_in(self.store.workspace(), cx);
        }
        self.detect_tools(cx);
        self.fit(cx);
    }
}
