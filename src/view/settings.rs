use super::motion::{Enter, Motion};
use super::widgets::{
    Finder, Look, Marked, bare_button, dimmed, hint, icon, icon_button, kbd, measure, measure_in, page, searched,
    section, segment_base, segments, setting, spinner, switch, text_button, ui_font, unmatched,
};
use crate::actions::{Action, Destination, OutputKind, TileId};
use crate::design::{glyph, line, radius, rem, size, space, text};
use crate::i18n::{self, Language, tr};
use crate::keys::Command;
use crate::shelf::{Dropdown, Page, SafeListener, Shelf};
use crate::store::{
    Brand, Corner, Lock, Preference, SCALES, Settings, ShakeLevel, TRANSPARENCIES, TileInput, TileOutput,
};
use crate::theme::{Catalog, Origin, Theme, ThemeChoice};
use gpui::{prelude::*, *};
use std::path::Path;

const DROPDOWN_MIN: f32 = 172.;
const DROPDOWN_MAX: f32 = 240.;
const DROPDOWN_GRID: f32 = space::XS;
const MENU_PADDING: f32 = space::XS;
const OPTION_PADDING: f32 = space::M;
const TRIGGER_PADDING: f32 = MENU_PADDING + OPTION_PADDING;
const OPTION_TEXT: f32 = text::SMALL;
const MENU_OFFSET: f32 = size::CONTROL + space::XS;
const SHORTCUT_HEIGHT: f32 = 26.;
const OPTION: &str = "dropdown-option";

struct Picker<T: 'static> {
    menu: Dropdown,
    current: T,
    options: Vec<T>,
    label: fn(&T) -> SharedString,
    font: Option<fn(&T) -> Font>,
    pick: fn(&mut Shelf, T, &mut Context<Shelf>),
}

impl<T: 'static> Picker<T> {
    fn of(
        menu: Dropdown,
        current: T,
        options: Vec<T>,
        label: fn(&T) -> SharedString,
        pick: fn(&mut Shelf, T, &mut Context<Shelf>),
    ) -> Self {
        Self { menu, current, options, label, font: None, pick }
    }

    fn text(&self, value: &T) -> Div {
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .when_some(self.font, |d, font| d.font(font(value)))
            .child((self.label)(value))
    }

    fn widest(&self, window: &Window) -> f32 {
        let measure = |value: &T| {
            let label = (self.label)(value);
            match self.font {
                Some(font) => measure_in(window, &label, OPTION_TEXT, font(value)),
                None => measure(window, &label, OPTION_TEXT),
            }
        };
        self.options.iter().map(measure).fold(0., f32::max)
    }
}

fn dropdown_width(widest: f32) -> (f32, bool) {
    let chrome = 2. * (size::HAIRLINE + TRIGGER_PADDING) + space::M + glyph::XS;
    let width = ((widest + chrome) / DROPDOWN_GRID).ceil() * DROPDOWN_GRID;
    (width.clamp(DROPDOWN_MIN, DROPDOWN_MAX), width <= DROPDOWN_MAX)
}

#[derive(Clone, PartialEq)]
struct ThemePick {
    choice: ThemeChoice,
    name: SharedString,
}

fn theme_picks(catalog: &Catalog) -> Vec<ThemePick> {
    let system = ThemePick { choice: ThemeChoice::System, name: tr().theme_system.into() };
    let entries = catalog.entries().iter().map(|entry| ThemePick {
        choice: ThemeChoice::Named(entry.id().to_owned()),
        name: match entry.origin() {
            Origin::Light => tr().theme_light.into(),
            Origin::Dark => tr().theme_dark.into(),
            Origin::Example | Origin::File => entry.name().to_owned().into(),
        },
    });
    std::iter::once(system).chain(entries).collect()
}

fn dropdown_name(menu: Dropdown) -> &'static str {
    match menu {
        Dropdown::Transparency => "transparency",
        Dropdown::Scale => "scale",
        Dropdown::Language => "language",
        Dropdown::TileInput => "tile-input",
        Dropdown::TileOutput => "tile-output",
        Dropdown::Destination => "tile-destination",
        Dropdown::Brand => "brand",
        Dropdown::Theme => "theme",
    }
}

fn brand_label(brand: Brand) -> &'static str {
    match brand {
        Brand::LogoAndName => tr().brand_logo_and_name,
        Brand::Logo => tr().brand_logo,
        Brand::Name => tr().brand_name,
        Brand::Hidden => tr().brand_hidden,
    }
}

fn lock_reason(lock: Lock) -> &'static str {
    match lock {
        Lock::Opaque => tr().blur_locked,
        Lock::AutoShowOff => tr().auto_show_locked,
        Lock::NoCorner => tr().corner_drag_locked,
        Lock::ShowsAtOnce => tr().corner_drag_at_once,
    }
}

fn output_label(output: TileOutput) -> &'static str {
    match output {
        TileOutput::Shelf => tr().output_shelf,
        TileOutput::Clipboard => tr().input_clipboard,
        TileOutput::Both => tr().output_both,
    }
}

fn tile_input_label(input: TileInput) -> &'static str {
    match input {
        TileInput::Clipboard => tr().input_clipboard,
        TileInput::Selection => tr().input_selection,
        TileInput::Picker => tr().input_picker,
    }
}

impl Shelf {
    fn segmented<T: Copy + PartialEq + 'static>(
        &self,
        t: Theme,
        id: &'static str,
        current: T,
        options: Vec<(T, Option<&'static str>, &'static str, bool)>,
        pick: fn(&mut Self, T, &mut Context<Self>),
        cx: &mut Context<Self>,
    ) -> Div {
        segments(t).marked(format!("segmented:{id}")).flex_shrink_0().children(options.into_iter().enumerate().map(
            |(index, (value, name, label, compact))| {
                let active = current == value;
                let face = div()
                    .px(rem(if compact { space::S } else { space::M }))
                    .gap(rem(space::S))
                    .when_some(name, |d, name| d.child(icon(name, if active { t.text } else { t.muted }, glyph::S)))
                    .when(!compact, |d| d.child(label));
                segment_base(t, (id, index), active, face)
                    .when(compact, |d| d.tooltip(hint(t, label)))
                    .on_click(cx.safe_listener(move |shelf, _, _, cx| pick(shelf, value, cx)))
            },
        ))
    }

    fn theme_picker(&self, t: Theme, window: &Window, cx: &mut Context<Self>) -> Div {
        let options = theme_picks(self.themes().catalog());
        let chosen = &self.store().settings().theme;
        let current = options.iter().find(|pick| &pick.choice == chosen).or(options.first()).cloned();
        let Some(current) = current else { return div() };
        let picker = Picker {
            menu: Dropdown::Theme,
            current,
            options,
            label: |pick| pick.name.clone(),
            font: None,
            pick: |shelf, pick, cx| shelf.set_theme(pick.choice, cx),
        };
        self.dropdown(t, picker, window, cx)
    }

    fn themes_folder(&self, t: Theme, query: Finder, cx: &mut Context<Self>) -> Div {
        let failures = self.themes().catalog().failures();
        setting(t, query, tr().themes_folder, Some(tr().themes_folder_hint))
            .when(!failures.is_empty(), |d| {
                d.child(
                    div()
                        .flex_shrink_0()
                        .child(icon("alert", t.danger, glyph::M))
                        .id("theme-failures")
                        .tooltip(hint(t, failures.join("\n"))),
                )
            })
            .child(
                text_button(t, "themes-folder", tr().open, Look::Plain)
                    .marked("themes-folder")
                    .on_click(cx.safe_listener(|shelf, _, _, _| shelf.open_themes())),
            )
    }

    fn corner_picker(&self, t: Theme, cx: &mut Context<Self>) -> Div {
        let options = vec![
            (None, None, tr().off, false),
            (Some(Corner::TopLeft), Some("corner-top-left"), tr().corner_top_left, true),
            (Some(Corner::TopRight), Some("corner-top-right"), tr().corner_top_right, true),
            (Some(Corner::BottomLeft), Some("corner-bottom-left"), tr().corner_bottom_left, true),
            (Some(Corner::BottomRight), Some("corner-bottom-right"), tr().corner_bottom_right, true),
        ];
        self.segmented(
            t,
            "corner",
            self.store().settings().corner,
            options,
            |shelf, corner, cx| shelf.update_settings(|s| s.corner = corner, cx),
            cx,
        )
    }

    fn shake_picker(&self, t: Theme, cx: &mut Context<Self>) -> Div {
        let options = vec![
            (ShakeLevel::Off, None, tr().off, false),
            (ShakeLevel::Low, None, tr().shake_low, false),
            (ShakeLevel::High, None, tr().shake_high, false),
        ];
        let settings = self.store().settings();
        let current = if settings.unlocked(Preference::Shake) { settings.shake } else { ShakeLevel::Off };
        self.segmented(
            t,
            "shake",
            current,
            options,
            |shelf, level, cx| shelf.update_settings(|s| s.set_shake(level), cx),
            cx,
        )
    }

    fn dropdown<T: Clone + PartialEq + 'static>(
        &self,
        t: Theme,
        picker: Picker<T>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let name = dropdown_name(picker.menu);
        let open = self.menu().open() == Some(picker.menu);
        let menu = picker.menu;
        let (width, fits) = dropdown_width(picker.widest(window));
        let label = (picker.label)(&picker.current);
        div()
            .relative()
            .flex_shrink_0()
            .child(
                div()
                    .id(name)
                    .marked(name)
                    .h(rem(size::CONTROL))
                    .w(rem(width))
                    .px(rem(TRIGGER_PADDING))
                    .flex()
                    .items_center()
                    .gap(rem(space::M))
                    .rounded(rem(radius::CONTROL))
                    .border_1()
                    .border_color(if open { t.accent } else { t.border_strong })
                    .text_size(rem(OPTION_TEXT))
                    .cursor_pointer()
                    .hover(move |s| s.bg(t.hover))
                    .child(picker.text(&picker.current))
                    .child(icon("chevron", t.muted, glyph::XS))
                    .when(!fits && !open, |d| d.tooltip(hint(t, label)))
                    .on_click(cx.safe_listener(move |shelf, _, _, cx| shelf.toggle_menu(menu, cx))),
            )
            .when(open, |d| d.child(self.dropdown_menu(t, name, &picker, (width, fits), cx)))
    }

    fn dropdown_menu<T: Clone + PartialEq + 'static>(
        &self,
        t: Theme,
        name: &'static str,
        picker: &Picker<T>,
        (width, fits): (f32, bool),
        cx: &mut Context<Self>,
    ) -> Div {
        let pick = picker.pick;
        let options = picker.options.iter().enumerate().map(|(index, value)| {
            let active = *value == picker.current;
            let face = div()
                .h(rem(size::CONTROL))
                .px(rem(OPTION_PADDING))
                .flex()
                .items_center()
                .gap(rem(space::M))
                .rounded(rem(radius::SMALL))
                .text_size(rem(OPTION_TEXT))
                .text_color(if active { t.text } else { t.muted })
                .when(active, |d| d.bg(t.active))
                .when(!active, |d| d.group_hover(OPTION, move |s| s.bg(t.hover).text_color(t.text)))
                .child(picker.text(value))
                .child(
                    div()
                        .size(rem(glyph::XS))
                        .flex_shrink_0()
                        .when(active, |d| d.child(icon("check", t.accent_text, glyph::XS))),
                );
            div()
                .id(SharedString::from(format!("{name}-option-{index}")))
                .group(OPTION)
                .when(index > 0, |d| d.pt(rem(space::X2S)))
                .cursor_pointer()
                .child(face)
                .when(!fits, |d| d.tooltip(hint(t, (picker.label)(value))))
                .on_click({
                    let value = value.clone();
                    cx.safe_listener(move |shelf, _, _, cx| pick(shelf, value.clone(), cx))
                })
        });
        let menu = div()
            .id(SharedString::from(format!("{name}-menu")))
            .marked(format!("{name}-menu"))
            .w(rem(width))
            .p(rem(MENU_PADDING))
            .flex()
            .flex_col()
            .rounded(rem(radius::CONTROL))
            .border_1()
            .border_color(t.border_strong)
            .bg(t.surface)
            .occlude()
            .on_mouse_down_out(cx.safe_listener(|shelf, _, _, cx| shelf.dismiss_menu(cx)))
            .children(options)
            .enter(SharedString::from(format!("{name}-menu-enter")), Motion::Drop, self.animated());
        div().absolute().top(rem(MENU_OFFSET)).right_0().child(
            deferred(anchored().anchor(gpui::Anchor::TopRight).snap_to_window_with_margin(px(space::XS)).child(menu))
                .with_priority(1),
        )
    }

    pub(super) fn destination_row(
        &self,
        t: Theme,
        tile: TileId,
        action: &Action,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let kind = action.output_kind();
        if kind == OutputKind::Native {
            return None;
        }
        let mut options = vec![Destination::Default];
        options.extend(TileOutput::ALL.map(Destination::To));
        if kind == OutputKind::Files {
            options.push(Destination::Disk);
        }
        let picker = Picker {
            menu: Dropdown::Destination,
            current: (tile, action.destination),
            options: options.into_iter().map(|value| (tile, value)).collect(),
            label: |(_, choice)| match choice {
                Destination::Default => tr().output_default.into(),
                Destination::Disk => tr().output_disk.into(),
                Destination::To(output) => output_label(*output).into(),
            },
            font: None,
            pick: |shelf, (tile, choice), cx| shelf.set_destination(tile, choice, cx),
        };
        let default = self.store().settings().tile_output;
        let caption = if action.destination == Destination::Default {
            format!("{} · {}", tr().output_result, output_label(default))
        } else {
            tr().output_result.to_string()
        };
        let description = div().flex_1().min_w_0().flex().flex_col().gap(rem(space::XS)).child(caption).when(
            kind == OutputKind::Files,
            |d| {
                d.child(
                    div()
                        .text_size(rem(text::SMALL))
                        .line_height(rem(line::SMALL))
                        .text_color(t.muted)
                        .child(tr().output_files_hint),
                )
            },
        );
        Some(
            div()
                .marked("destination-row")
                .flex()
                .items_center()
                .gap(rem(space::APART))
                .child(description)
                .child(self.dropdown(t, picker, window, cx)),
        )
    }

    fn shortcut(&self, t: Theme, command: Command, cx: &mut Context<Self>) -> Div {
        let keys = self.keys(command);
        if !command.editable() {
            return kbd(t, &keys);
        }
        let recording = self.recorder().command() == Some(command);
        let field = div()
            .id(("shortcut", command as usize))
            .h(rem(SHORTCUT_HEIGHT))
            .px(rem(space::X2S))
            .flex()
            .items_center()
            .gap(rem(space::XS))
            .rounded(rem(radius::SMALL))
            .border_1()
            .cursor_pointer()
            .on_click(cx.safe_listener(move |shelf, _, _, cx| shelf.record(command, cx)));
        let field = if recording {
            let held = self.recorder().held().labels();
            field
                .border_color(t.accent)
                .when(!held.is_empty(), |d| d.child(kbd(t, &held)))
                .child(
                    div()
                        .px(rem(space::XS))
                        .text_size(rem(text::SMALL))
                        .text_color(t.muted)
                        .child(tr().shortcut_prompt),
                )
                .on_mouse_down_out(cx.safe_listener(|shelf, _, _, cx| shelf.stop_recording(cx)))
        } else {
            field
                .border_color(transparent_black())
                .hover(move |s| s.bg(t.hover))
                .child(kbd(t, &keys))
                .tooltip(hint(t, tr().shortcut_edit))
        };
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(rem(space::XS))
            .when(!recording && self.store().settings().shortcuts.customized(command), |d| {
                d.child(
                    icon_button(t, ("shortcut-reset", command as usize), "reset", tr().shortcut_reset, false)
                        .on_click(cx.safe_listener(move |shelf, _, _, cx| shelf.reset_shortcut(command, cx))),
                )
            })
            .child(field)
    }

    fn switch_option(
        &self,
        t: Theme,
        row: Div,
        preference: Preference,
        (id, on): (&'static str, bool),
        change: fn(&mut Settings),
        cx: &mut Context<Self>,
    ) -> Div {
        let on = on && self.store().settings().unlocked(preference);
        let control =
            switch(t, id, on).on_click(cx.safe_listener(move |shelf, _, _, cx| shelf.update_settings(change, cx)));
        self.option(t, row, preference, control, cx)
    }

    fn option(
        &self,
        t: Theme,
        row: Div,
        preference: Preference,
        control: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> Div {
        let changed = self.setting_changed(preference);
        let lock = self.store().settings().lock(preference);
        let control = div().relative().flex_shrink_0().child(control).when_some(lock, |d, lock| {
            dimmed(d).child(
                div()
                    .id(("locked", preference as usize))
                    .absolute()
                    .inset_0()
                    .occlude()
                    .cursor(CursorStyle::OperationNotAllowed)
                    .tooltip(hint(t, lock_reason(lock))),
            )
        });
        row.child(
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(rem(space::XS))
                .when(changed, |d| {
                    d.child(
                        icon_button(t, ("restore", preference as usize), "reset", tr().shortcut_reset, false)
                            .marked(format!("restore:{preference:?}"))
                            .on_click(cx.safe_listener(move |shelf, _, _, cx| shelf.restore_setting(preference, cx))),
                    )
                })
                .child(control),
        )
    }

    fn reset_row(
        &self,
        t: Theme,
        row: Div,
        id: &'static str,
        look: Look,
        reset: fn(&mut Self, &mut Context<Self>),
        cx: &mut Context<Self>,
    ) -> Div {
        row.child(
            text_button(t, id, tr().reset, look).on_click(cx.safe_listener(move |shelf, _, _, cx| reset(shelf, cx))),
        )
    }

    fn appearance_section(&self, t: Theme, query: Finder, window: &Window, cx: &mut Context<Self>) -> Div {
        let s = self.store().settings();
        let transparency = Picker::of(
            Dropdown::Transparency,
            s.transparency,
            TRANSPARENCIES.to_vec(),
            |percent| if *percent == 0 { tr().off.into() } else { format!("{percent}%").into() },
            |shelf, value, cx| shelf.update_settings(|s| s.transparency = value, cx),
        );
        let brand = Picker::of(
            Dropdown::Brand,
            s.brand,
            Brand::ALL.to_vec(),
            |brand| brand_label(*brand).into(),
            |shelf, value, cx| shelf.update_settings(|s| s.brand = value, cx),
        );
        let scale = Picker::of(
            Dropdown::Scale,
            s.scale,
            SCALES.to_vec(),
            |scale| format!("{scale}%").into(),
            |shelf, value, cx| shelf.update_settings(|s| s.scale = value, cx),
        );
        let language = Picker {
            font: Some(|language| ui_font(*language)),
            ..Picker::of(
                Dropdown::Language,
                i18n::current(),
                Language::ALL.to_vec(),
                |language| language.native_name().into(),
                |shelf, value, cx| shelf.update_settings(|s| s.language = Some(value), cx),
            )
        };
        section(t, tr().section_appearance)
            .child(self.option(
                t,
                setting(t, query, tr().theme, None),
                Preference::Theme,
                self.theme_picker(t, window, cx),
                cx,
            ))
            .children(self.color_rows(t, query, cx))
            .child(self.themes_folder(t, query, cx))
            .child(self.option(
                t,
                setting(t, query, tr().transparency, None),
                Preference::Transparency,
                self.dropdown(t, transparency, window, cx),
                cx,
            ))
            .child(self.switch_option(
                t,
                setting(t, query, tr().blur, Some(tr().blur_hint)),
                Preference::Blur,
                ("blur", s.blur),
                Settings::toggle_blur,
                cx,
            ))
            .child(self.switch_option(
                t,
                setting(t, query, tr().window_animations, Some(tr().window_animations_hint)),
                Preference::WindowAnimations,
                ("window-animations", s.window_animations),
                |s| s.window_animations = !s.window_animations,
                cx,
            ))
            .child(self.option(
                t,
                setting(t, query, tr().brand, None),
                Preference::Brand,
                self.dropdown(t, brand, window, cx),
                cx,
            ))
            .child(self.option(
                t,
                setting(t, query, tr().scale, None),
                Preference::Scale,
                self.dropdown(t, scale, window, cx),
                cx,
            ))
            .child(self.option(
                t,
                setting(t, query, tr().language, None),
                Preference::Language,
                self.dropdown(t, language, window, cx),
                cx,
            ))
    }

    fn behavior_section(&self, t: Theme, query: Finder, window: &Window, cx: &mut Context<Self>) -> Div {
        let s = self.store().settings();
        let tile_input = Picker::of(
            Dropdown::TileInput,
            s.tile_input,
            TileInput::ALL.to_vec(),
            |input| tile_input_label(*input).into(),
            |shelf, value, cx| shelf.update_settings(|s| s.tile_input = value, cx),
        );
        let tile_output = Picker::of(
            Dropdown::TileOutput,
            s.tile_output,
            TileOutput::ALL.to_vec(),
            |output| output_label(*output).into(),
            |shelf, value, cx| shelf.update_settings(|s| s.tile_output = value, cx),
        );
        section(t, tr().section_behavior)
            .child(self.switch_option(
                t,
                setting(t, query, tr().auto_show, Some(tr().auto_show_hint)),
                Preference::Automatic,
                ("automatic", s.automatic),
                |s| s.automatic = !s.automatic,
                cx,
            ))
            .child(self.option(
                t,
                setting(t, query, tr().shake_to_show, Some(tr().shake_hint)),
                Preference::Shake,
                self.shake_picker(t, cx),
                cx,
            ))
            .child(self.option(
                t,
                setting(t, query, tr().hot_corner, Some(tr().hot_corner_hint)),
                Preference::HotCorner,
                self.corner_picker(t, cx),
                cx,
            ))
            .child(self.switch_option(
                t,
                setting(t, query, tr().corner_drag, Some(tr().corner_drag_hint)),
                Preference::CornerDrag,
                ("corner-drag", s.corner_drag),
                Settings::toggle_corner_drag,
                cx,
            ))
            .child(self.switch_option(
                t,
                setting(t, query, tr().near_cursor, Some(tr().near_cursor_hint)),
                Preference::NearCursor,
                ("near-cursor", s.near_cursor),
                Settings::toggle_near_cursor,
                cx,
            ))
            .child(self.option(
                t,
                setting(t, query, tr().tile_input, Some(tr().tile_input_hint)),
                Preference::TileInput,
                self.dropdown(t, tile_input, window, cx),
                cx,
            ))
            .child(self.option(
                t,
                setting(t, query, tr().tile_output, Some(tr().tile_output_hint)),
                Preference::TileOutput,
                self.dropdown(t, tile_output, window, cx),
                cx,
            ))
            .child(self.switch_option(
                t,
                setting(t, query, tr().autostart, Some(tr().autostart_hint)),
                Preference::Autostart,
                ("autostart", s.autostart),
                |s| s.autostart = !s.autostart,
                cx,
            ))
            .child(self.switch_option(
                t,
                setting(t, query, tr().tray_icon, Some(tr().tray_icon_hint)),
                Preference::TrayIcon,
                ("tray-icon", s.tray_icon),
                |s| s.tray_icon = !s.tray_icon,
                cx,
            ))
            .child(self.switch_option(
                t,
                setting(t, query, tr().context_menu, Some(tr().context_menu_hint)),
                Preference::ContextMenu,
                ("context-menu", s.context_menu),
                |s| s.context_menu = !s.context_menu,
                cx,
            ))
            .child(self.switch_option(
                t,
                setting(t, query, tr().double_click_preview, Some(tr().double_click_preview_hint)),
                Preference::DoubleClickPreview,
                ("double-click-preview", s.double_click_preview),
                |s| s.double_click_preview = !s.double_click_preview,
                cx,
            ))
            .child(self.switch_option(
                t,
                setting(t, query, tr().separate_notes, Some(tr().separate_notes_hint)),
                Preference::SeparateNotes,
                ("separate-notes", s.separate_notes),
                |s| s.separate_notes = !s.separate_notes,
                cx,
            ))
            .child(self.switch_option(
                t,
                setting(t, query, tr().recycle, Some(tr().recycle_hint)),
                Preference::Recycle,
                ("recycle", s.recycle),
                |s| s.recycle = !s.recycle,
                cx,
            ))
            .child(self.switch_option(
                t,
                setting(t, query, tr().update_auto, Some(tr().update_auto_hint)),
                Preference::CheckUpdates,
                ("check-updates-auto", s.check_updates),
                |s| s.check_updates = !s.check_updates,
                cx,
            ))
    }

    fn folders_section(&self, t: Theme, query: Finder, cx: &mut Context<Self>) -> Div {
        let missed = query.locate(tr().watch_folders, tr().watch_folders_hint).is_none();
        section(t, tr().section_folders)
            .child(
                setting(t, query, tr().watch_folders, Some(tr().watch_folders_hint)).child(
                    text_button(t, "watch-folder", tr().watch_add, Look::Plain)
                        .marked("watch-folder")
                        .on_click(cx.safe_listener(|shelf, _, _, cx| shelf.watch_folder(cx))),
                ),
            )
            .children(
                self.store()
                    .watched()
                    .iter()
                    .enumerate()
                    .map(|(index, watched)| self.watched_row(t, index, watched.path(), missed, cx)),
            )
    }

    fn watched_row(&self, t: Theme, index: usize, folder: &Path, missed: bool, cx: &mut Context<Self>) -> Div {
        let target = folder.to_path_buf();
        div()
            .marked(format!("watched:{index}"))
            .when(missed, unmatched)
            .py(rem(space::S))
            .flex()
            .items_center()
            .gap(rem(space::M))
            .border_b_1()
            .border_color(t.border)
            .text_size(rem(text::SMALL))
            .line_height(rem(line::SMALL))
            .child(icon("folder", t.muted, glyph::S))
            .child(div().flex_1().min_w_0().truncate().child(folder.display().to_string()))
            .child(
                icon_button(t, ("unwatch", index), "close", tr().watch_remove, false)
                    .on_click(cx.safe_listener(move |shelf, _, _, cx| shelf.unwatch_folder(&target, cx))),
            )
    }

    pub(super) fn settings_page(&self, t: Theme, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let query = self.page_query(cx);
        let content = searched(query.as_ref(), self.regions(), self.current_hit(), |finder| {
            self.settings_content(t, finder, window, cx)
        });
        self.scroll_area(t, Page::Settings, "settings-page", content)
    }

    fn settings_content(&self, t: Theme, query: Finder, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        page("settings")
            .gap(rem(space::SECTION))
            .child(self.appearance_section(t, query, window, cx))
            .child(self.behavior_section(t, query, window, cx))
            .child(self.folders_section(t, query, cx))
            .child(
                section(t, tr().section_keys).children(
                    Command::ALL
                        .into_iter()
                        .map(|command| setting(t, query, command.label(), None).child(self.shortcut(t, command, cx))),
                ),
            )
            .child(
                section(t, tr().section_logs).child(
                    setting(t, query, tr().logs, Some(tr().logs_hint)).child(
                        text_button(t, "logs", tr().open, Look::Plain)
                            .on_click(cx.safe_listener(|shelf, _, _, _| shelf.open_logs())),
                    ),
                ),
            )
            .child(
                section(t, tr().section_reset)
                    .child(self.reset_row(
                        t,
                        setting(t, query, tr().position, Some(tr().position_hint)),
                        "reset-position",
                        Look::Plain,
                        Self::reset_position,
                        cx,
                    ))
                    .child(self.reset_row(
                        t,
                        setting(t, query, tr().size, Some(tr().size_hint)),
                        "reset-size",
                        Look::Plain,
                        Self::reset_size,
                        cx,
                    ))
                    .child(self.reset_row(
                        t,
                        setting(t, query, tr().reset_all, Some(tr().reset_all_hint)),
                        "reset-all",
                        Look::Danger,
                        Self::ask_reset,
                        cx,
                    )),
            )
            .child(self.version_footer(t, cx))
    }

    fn version_footer(&self, t: Theme, cx: &mut Context<Self>) -> Div {
        let check = if self.checking_updates(cx) {
            div().size(rem(size::BUTTON)).flex().items_center().justify_center().child(spinner(t.muted, glyph::S))
        } else {
            div().child(
                bare_button(t, "check-updates", icon("refresh", t.muted, glyph::S), tr().update_check, false, t.hover)
                    .on_click(cx.safe_listener(|shelf, _, _, cx| shelf.check_updates(cx))),
            )
        };
        div()
            .flex()
            .items_center()
            .gap(rem(space::XS))
            .text_size(rem(text::CAPTION))
            .text_color(t.faint)
            .child(
                div()
                    .id("releases")
                    .marked("releases")
                    .cursor_pointer()
                    .hover(move |s| s.text_color(t.muted))
                    .child(crate::PRODUCT)
                    .on_click(cx.safe_listener(|shelf, _, _, _| shelf.open_link(crate::update::RELEASES_PAGE))),
            )
            .child(check.marked("check-updates"))
            .marked("version")
    }
}
