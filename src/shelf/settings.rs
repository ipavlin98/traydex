use super::{Page, Paint, Picking, Screen, Shelf, WorkspacePanel};
use crate::i18n::{self, Language, fill, tr};
use crate::keys::{Command, Scope, Shortcut};
use crate::store::{self, Filter, Preference, Settings};
use crate::theme::ThemeColors;
use gpui::*;
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dropdown {
    Transparency,
    Scale,
    Language,
    TileInput,
    TileOutput,
    Destination,
    Brand,
    Theme,
}

pub(super) enum Popup {
    Options(Dropdown),
    Workspaces(WorkspacePanel),
    Color(Picking),
    Tab(Filter),
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Trigger {
    Options(Dropdown),
    Workspaces,
    Color(Paint),
    Tab(Filter),
}

#[derive(Default)]
pub struct Menu {
    pub(super) popup: Option<Popup>,
    pub(super) dismissed: Option<Trigger>,
    pub(super) wheel_pixels: f32,
}

impl Menu {
    pub fn open(&self) -> Option<Dropdown> {
        match self.popup {
            Some(Popup::Options(menu)) => Some(menu),
            Some(Popup::Workspaces(_) | Popup::Color(_) | Popup::Tab(_)) | None => None,
        }
    }

    pub fn tab(&self) -> Option<Filter> {
        match self.popup {
            Some(Popup::Tab(tab)) => Some(tab),
            Some(Popup::Options(_) | Popup::Workspaces(_) | Popup::Color(_)) | None => None,
        }
    }

    pub fn picking(&self) -> Option<Picking> {
        match self.popup {
            Some(Popup::Color(picking)) => Some(picking),
            Some(Popup::Options(_) | Popup::Workspaces(_) | Popup::Tab(_)) | None => None,
        }
    }

    pub(super) fn picking_mut(&mut self) -> Option<&mut Picking> {
        match &mut self.popup {
            Some(Popup::Color(picking)) => Some(picking),
            Some(Popup::Options(_) | Popup::Workspaces(_) | Popup::Tab(_)) | None => None,
        }
    }

    pub(super) fn close(&mut self) -> bool {
        self.popup.take().is_some()
    }
}

#[derive(Default)]
pub struct Recorder {
    command: Option<Command>,
    held: Shortcut,
}

impl Recorder {
    pub fn command(&self) -> Option<Command> {
        self.command
    }

    pub fn held(&self) -> Shortcut {
        self.held
    }
}

fn differs<T: PartialEq>(old: Option<&Settings>, new: &Settings, field: impl Fn(&Settings) -> T) -> bool {
    old.is_none_or(|old| field(old) != field(new))
}

impl Shelf {
    pub(crate) fn menu(&self) -> &Menu {
        &self.menu
    }

    pub(crate) fn recorder(&self) -> &Recorder {
        &self.recorder
    }

    pub(crate) fn update_settings(&mut self, change: impl FnOnce(&mut Settings), cx: &mut Context<Self>) {
        if !matches!(self.menu.popup, Some(Popup::Color(_))) {
            self.menu.close();
        }
        let old = self.store.settings().clone();
        change(self.store.settings_mut());
        self.sync_settings(Some(&old), cx);
        cx.notify();
    }

    pub(super) fn sync_settings(&mut self, old: Option<&Settings>, cx: &mut Context<Self>) {
        let new = self.store.settings().clone();
        if differs(old, &new, |s| s.automatic) {
            self.desktop.set_automatic(new.automatic);
        }
        if differs(old, &new, |s| s.shake) {
            self.desktop.set_shake(new.shake);
        }
        if differs(old, &new, |s| s.corner) {
            self.desktop.set_corner(new.corner);
        }
        if differs(old, &new, Settings::corner_drag_on) {
            self.desktop.set_corner_drag(new.corner_drag_on());
        }
        if differs(old, &new, |s| s.tray_icon) {
            self.desktop.set_tray(new.tray_icon);
        }
        if differs(old, &new, |s| s.check_updates) {
            self.updates.update(cx, |updates, cx| updates.schedule(new.check_updates, cx));
        }
        if differs(old, &new, |s| (s.theme.clone(), s.theme_colors.clone())) {
            self.apply_theme(cx);
        }
        if differs(old, &new, |s| s.scale) {
            self.fit(cx);
        }
        if differs(old, &new, |s| (s.separate_notes, s.private_attachments)) {
            self.selection.reset();
        }
        if differs(old, &new, |s| s.private_attachments) && new.private_attachments {
            let loose = self.store.loose_attachments(&HashSet::new());
            self.store.put_on_shelf(&loose);
        }
        if !self.window_motion() && differs(old, &new, |s| s.window_animations) {
            self.stop_fade(cx);
        }
        let relabel = old.is_some_and(|old| old.language != new.language);
        if relabel {
            i18n::set(new.language.unwrap_or_else(Language::system));
            self.translate(cx);
            self.refresh(cx);
        }
        if differs(old, &new, |s| s.autostart)
            && let Err(error) = self.desktop.set_autostart(new.autostart)
        {
            if old.is_some() {
                self.store.settings_mut().autostart = !new.autostart;
                self.fail(fill(tr().autostart_change_failed, &error), cx);
            } else {
                self.fail(fill(tr().autostart_setup_failed, &error), cx);
            }
        }
        let switched = differs(old, &new, |s| s.context_menu) && (old.is_some() || new.context_menu);
        if (switched || relabel && new.context_menu) && !self.register_menu(new.context_menu, cx) && switched {
            self.store.settings_mut().context_menu = !new.context_menu;
        }
    }

    pub fn reset_settings(&mut self, cx: &mut Context<Self>) {
        log::info!("Resetting all settings");
        self.confirming = None;
        self.menu.close();
        self.stop_recording(cx);
        self.leave_editor(cx);
        self.store.reset_settings();
        i18n::set(Language::system());
        self.translate(cx);
        self.sync_settings(None, cx);
        for (command, shortcut) in self.store.settings().shortcuts.system() {
            if !self.bind(command, shortcut) {
                self.fail(fill(tr().hotkey_busy, shortcut.text()), cx);
            }
        }
        self.reset_tiles(cx);
        let (width, height) = store::DEFAULT_SIZE;
        self.after_update(
            move |desktop| {
                desktop.resize(width, height);
                desktop.place(None);
            },
            cx,
        );
        self.refresh(cx);
    }

    pub(crate) fn setting_changed(&self, preference: Preference) -> bool {
        if preference == Preference::Theme {
            return !self.current_colors().is_empty();
        }
        let settings = self.store.settings();
        settings.unlocked(preference) && !settings.is_default(preference)
    }

    pub fn restore_setting(&mut self, preference: Preference, cx: &mut Context<Self>) {
        self.menu.close();
        if preference == Preference::Theme {
            return self.recolor(|colors| *colors = ThemeColors::default(), cx);
        }
        self.update_settings(|settings| settings.restore(preference), cx);
    }

    pub(crate) fn animation_effects(&self) -> bool {
        self.animation_effects
    }

    pub(super) fn window_motion(&self) -> bool {
        self.store.settings().window_animations && self.animation_effects
    }

    fn stop_fade(&mut self, cx: &mut Context<Self>) {
        let hiding = self.fade.read(cx).hiding();
        self.fade.update(cx, |fade, cx| fade.reset(cx));
        if hiding {
            self.hidden(cx);
        }
    }

    pub(super) fn animation_effects_changed(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.animation_effects == enabled {
            return;
        }
        self.animation_effects = enabled;
        if !self.window_motion() {
            self.stop_fade(cx);
        }
        cx.notify();
    }

    fn register_menu(&mut self, enabled: bool, cx: &mut Context<Self>) -> bool {
        match self.desktop.set_context_menu(enabled, tr().context_menu_verb) {
            Ok(()) => true,
            Err(error) => {
                self.fail(fill(tr().context_menu_failed, &error), cx);
                false
            }
        }
    }

    pub fn toggle_pinned(&mut self, cx: &mut Context<Self>) {
        self.session.end();
        self.update_settings(|settings| settings.pinned = !settings.pinned, cx);
    }

    pub fn open_link(&self, url: impl Into<String>) {
        let url = url.into();
        let services = self.services.clone();
        self.services.spawn(Box::new(move || services.shell_open(&url)));
    }

    pub fn open_logs(&self) {
        let folder = crate::logging::folder(self.store.storage()).to_string_lossy().into_owned();
        self.open_link(folder);
    }

    pub fn open_storage(&self) {
        let folder = self.store.storage().content().to_string_lossy().into_owned();
        self.open_link(folder);
    }

    pub fn reset_position(&mut self, cx: &mut Context<Self>) {
        self.store.settings_mut().position = None;
        self.after_update(|desktop| desktop.place(None), cx);
    }

    pub fn reset_size(&mut self, cx: &mut Context<Self>) {
        self.store.settings_mut().size = None;
        let (width, height) = store::DEFAULT_SIZE;
        self.after_update(move |desktop| desktop.resize(width, height), cx);
    }

    pub fn fit_size(&mut self, cx: &mut Context<Self>) {
        let width = self.fitting_width.get();
        let (default_width, height) = store::DEFAULT_SIZE;
        let shown = self.page() == Page::Shelf && !self.tiles.is_empty();
        if !shown || width <= default_width {
            return self.reset_size(cx);
        }
        self.store.settings_mut().size = Some((width, height));
        self.after_update(move |desktop| desktop.resize(width, height), cx);
    }

    pub fn toggle_menu(&mut self, menu: Dropdown, cx: &mut Context<Self>) {
        if self.menu.dismissed.take() == Some(Trigger::Options(menu)) {
            return;
        }
        self.menu.popup = (self.menu.open() != Some(menu)).then_some(Popup::Options(menu));
        cx.notify();
    }

    pub fn dismiss_menu(&mut self, cx: &mut Context<Self>) {
        self.menu.dismissed = self.menu.popup.as_ref().map(|popup| match popup {
            Popup::Options(menu) => Trigger::Options(*menu),
            Popup::Workspaces(_) => Trigger::Workspaces,
            Popup::Color(picking) => Trigger::Color(picking.paint),
            Popup::Tab(tab) => Trigger::Tab(*tab),
        });
        if self.menu.close() {
            self.sweep_expired(cx);
            cx.notify();
        }
    }

    pub fn pointer_pressed(&mut self, cx: &mut Context<Self>) {
        self.menu.dismissed = None;
        self.reclaim_focus(cx);
    }

    pub fn record(&mut self, command: Command, cx: &mut Context<Self>) {
        if self.recorder.command == Some(command) {
            return self.stop_recording(cx);
        }
        if self.recorder.command.is_none() {
            self.desktop.capture(true);
        }
        self.recorder = Recorder { command: Some(command), held: Shortcut::default() };
        cx.notify();
    }

    pub(super) fn holding(&mut self, held: Shortcut, cx: &mut Context<Self>) {
        if self.recorder.command.is_some() {
            self.recorder.held = held;
            cx.notify();
        }
    }

    pub fn stop_recording(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.recorder).command.is_some() {
            self.desktop.capture(false);
            cx.notify();
        }
    }

    pub(super) fn recorded(&mut self, shortcut: Shortcut, cx: &mut Context<Self>) {
        let Some(command) = self.recorder.command else {
            return;
        };
        if shortcut.is_cancel() {
            return self.stop_recording(cx);
        }
        if !shortcut.fits(command.scope()) {
            return self.fail(tr().shortcut_needs_modifier, cx);
        }
        if let Some(owner) = self.store.settings().shortcuts.owner(shortcut).filter(|owner| *owner != command) {
            return self.fail(fill(tr().shortcut_taken, owner.label()), cx);
        }
        self.stop_recording(cx);
        self.assign(command, shortcut, cx);
    }

    pub fn reset_shortcut(&mut self, command: Command, cx: &mut Context<Self>) {
        self.stop_recording(cx);
        let off = !self.store.settings().hotkey_on(command);
        if off {
            self.store.settings_mut().switch_hotkey(command);
        }
        if !self.assign(command, command.default_shortcut(), cx) && off {
            self.store.settings_mut().switch_hotkey(command);
        }
    }

    fn bind(&self, command: Command, shortcut: Shortcut) -> bool {
        let on = self.store.settings().hotkey_on(command);
        self.desktop.bind(command, if on { shortcut } else { Shortcut::NONE })
    }

    pub fn switch_hotkey(&mut self, command: Command, cx: &mut Context<Self>) {
        self.stop_recording(cx);
        self.store.settings_mut().switch_hotkey(command);
        let shortcut = self.store.settings().shortcuts.get(command);
        if !self.bind(command, shortcut) {
            self.store.settings_mut().switch_hotkey(command);
            self.fail(fill(tr().hotkey_busy, shortcut.text()), cx);
        }
        cx.notify();
    }

    fn assign(&mut self, command: Command, shortcut: Shortcut, cx: &mut Context<Self>) -> bool {
        if command.scope() == Scope::System && !self.bind(command, shortcut) {
            self.fail(fill(tr().hotkey_busy, shortcut.text()), cx);
            return false;
        }
        log::info!("{command:?} is now {}", shortcut.text());
        self.store.settings_mut().shortcuts.set(command, shortcut);
        cx.notify();
        true
    }

    fn translate(&mut self, cx: &mut Context<Self>) {
        for input in [&self.search, self.find.input()] {
            input.update(cx, |input, cx| input.set_placeholder(tr().search_placeholder, cx));
        }
    }

    pub fn toggle_page(&mut self, page: Page, cx: &mut Context<Self>) {
        self.session.end();
        self.stop_recording(cx);
        let screen = match page {
            _ if self.page() == page => Screen::Shelf,
            Page::Actions => Screen::Actions,
            Page::Settings => Screen::Settings,
            _ => Screen::Shelf,
        };
        if matches!(screen, Screen::Settings) {
            self.load_themes(cx);
        }
        self.menu.close();
        self.show(screen, cx);
    }
}
