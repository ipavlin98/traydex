use super::Layout;
use crate::i18n::Language;
use crate::keys::{Command, Shortcut, Shortcuts};
use crate::theme::{ThemeChoice, ThemeColors, colors_by_theme};
use gpui::WindowBackgroundAppearance;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;

pub const DEFAULT_SIZE: (f32, f32) = (540., 540.);
pub const MIN_SIZE: (f32, f32) = DEFAULT_SIZE;
pub const MAX_TRANSPARENCY: u8 = 40;
pub const SCALES: [u16; 5] = [90, 100, 110, 125, 150];
const DEFAULT_SCALE: u16 = 100;
const LEGACY_FONT_SIZES: std::ops::RangeInclusive<u8> = 12..=16;
const LEGACY_BASE_FONT_SIZE: f32 = 13.;
const MAX_SIZE: f32 = 2000.;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    pub const ALL: [Corner; 4] = [Corner::TopLeft, Corner::TopRight, Corner::BottomLeft, Corner::BottomRight];
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize)]
pub struct ShakeLevel(u8);

impl ShakeLevel {
    pub const OFF: Self = Self(0);
    pub const LOW: Self = Self(3);
    pub const HIGH: Self = Self(7);
    pub const MAX: Self = Self(10);

    pub fn new(level: u8) -> Self {
        Self(level.min(Self::MAX.0))
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TileOutput {
    #[default]
    Shelf,
    Clipboard,
    Both,
}

impl TileOutput {
    pub const ALL: [Self; 3] = [Self::Shelf, Self::Clipboard, Self::Both];

    pub fn shelf(self) -> bool {
        self != Self::Clipboard
    }

    pub fn clipboard(self) -> bool {
        self != Self::Shelf
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
pub enum TileInput {
    #[default]
    Clipboard,
    Selection,
    Picker,
}

impl TileInput {
    pub const ALL: [TileInput; 3] = [TileInput::Clipboard, TileInput::Selection, TileInput::Picker];
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
pub enum Brand {
    #[default]
    LogoAndName,
    Logo,
    Name,
    Hidden,
}

impl Brand {
    pub const ALL: [Brand; 4] = [Brand::LogoAndName, Brand::Logo, Brand::Name, Brand::Hidden];

    pub fn logo(self) -> bool {
        matches!(self, Brand::LogoAndName | Brand::Logo)
    }

    pub fn name(self) -> bool {
        matches!(self, Brand::LogoAndName | Brand::Name)
    }
}

macro_rules! preferences {
    ($($preference:ident => $field:ident),* $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Preference {
            $($preference),*
        }

        impl Settings {
            pub fn is_default(&self, preference: Preference) -> bool {
                let defaults = defaults();
                match preference {
                    $(Preference::$preference => self.$field == defaults.$field),*
                }
            }

            pub fn restore(&mut self, preference: Preference) {
                let defaults = defaults();
                match preference {
                    $(Preference::$preference => self.$field = defaults.$field.clone()),*
                }
            }
        }
    };
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lock {
    Opaque,
    AutoShowOff,
    NoCorner,
    ShowsAtOnce,
}

fn defaults() -> &'static Settings {
    static DEFAULTS: std::sync::OnceLock<Settings> = std::sync::OnceLock::new();
    DEFAULTS.get_or_init(Settings::default)
}

preferences! {
    Theme => theme,
    Transparency => transparency,
    Scale => scale,
    Blur => blur,
    WindowAnimations => window_animations,
    Language => language,
    Automatic => automatic,
    Shake => shake,
    HotCorner => corner,
    CornerDrag => corner_drag,
    NearCursor => near_cursor,
    TileInput => tile_input,
    TileOutput => tile_output,
    Autostart => autostart,
    TrayIcon => tray_icon,
    ContextMenu => context_menu,
    DoubleClickPreview => double_click_preview,
    SeparateNotes => separate_notes,
    PrivateAttachments => private_attachments,
    DragRemoves => drag_removes,
    Recycle => recycle,
    CheckUpdates => check_updates,
    Brand => brand,
}

#[derive(Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(Debug, PartialEq))]
#[serde(default)]
pub struct Settings {
    pub automatic: bool,
    pub autostart: bool,
    pub context_menu: bool,
    pub double_click_preview: bool,
    pub separate_notes: bool,
    pub private_attachments: bool,
    pub drag_removes: bool,
    pub tray_icon: bool,
    pub check_updates: bool,
    pub recycle: bool,
    pub theme: ThemeChoice,
    #[serde(deserialize_with = "colors_by_theme", skip_serializing_if = "BTreeMap::is_empty")]
    pub theme_colors: BTreeMap<String, ThemeColors>,
    pub layout: Layout,
    pub transparency: u8,
    #[serde(deserialize_with = "scale")]
    pub scale: u16,
    #[serde(default, skip_serializing, deserialize_with = "legacy_font_size")]
    font_size: Option<u8>,
    #[serde(deserialize_with = "blur")]
    pub blur: bool,
    pub window_animations: bool,
    pub language: Option<Language>,
    pub pinned: bool,
    #[serde(deserialize_with = "shake")]
    pub shake: ShakeLevel,
    pub corner: Option<Corner>,
    pub corner_drag: bool,
    pub near_cursor: bool,
    pub tile_input: TileInput,
    pub tile_output: TileOutput,
    pub brand: Brand,
    pub position: Option<(i32, i32)>,
    pub size: Option<(f32, f32)>,
    pub shortcuts: Shortcuts,
    pub toggle_hotkey: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            automatic: true,
            autostart: !crate::profile::current().portable(),
            context_menu: !crate::profile::current().portable(),
            double_click_preview: true,
            separate_notes: true,
            private_attachments: false,
            drag_removes: false,
            tray_icon: true,
            check_updates: !crate::profile::current().testing(),
            recycle: true,
            theme: ThemeChoice::default(),
            theme_colors: BTreeMap::new(),
            layout: Layout::default(),
            transparency: 0,
            scale: DEFAULT_SCALE,
            font_size: None,
            blur: false,
            window_animations: false,
            language: None,
            pinned: false,
            shake: ShakeLevel::OFF,
            corner: None,
            corner_drag: false,
            near_cursor: false,
            tile_input: TileInput::default(),
            tile_output: TileOutput::default(),
            brand: Brand::default(),
            position: None,
            size: None,
            shortcuts: Shortcuts::default(),
            toggle_hotkey: true,
        }
    }
}

impl Settings {
    pub fn opacity(&self) -> f32 {
        1. - self.transparency.min(MAX_TRANSPARENCY) as f32 / 100.
    }

    pub fn backdrop(&self) -> WindowBackgroundAppearance {
        if self.blur && self.unlocked(Preference::Blur) {
            WindowBackgroundAppearance::LightBlurred
        } else {
            WindowBackgroundAppearance::Opaque
        }
    }

    pub fn hotkey_on(&self, command: Command) -> bool {
        command == Command::Toggle && self.toggle_hotkey
    }

    pub fn switch_hotkey(&mut self, command: Command) {
        if command == Command::Toggle {
            self.toggle_hotkey = !self.toggle_hotkey;
        }
    }

    pub fn hotkeys(&self) -> Vec<(Command, Shortcut)> {
        self.shortcuts.system().into_iter().filter(|(command, _)| self.hotkey_on(*command)).collect()
    }

    pub fn shows_at_once(&self) -> bool {
        self.automatic && self.shake == ShakeLevel::OFF
    }

    pub fn corner_drag_on(&self) -> bool {
        self.corner_drag && !self.shows_at_once()
    }

    pub fn lock(&self, preference: Preference) -> Option<Lock> {
        match preference {
            Preference::Blur => (self.opacity() >= 1.).then_some(Lock::Opaque),
            Preference::Shake | Preference::NearCursor => (!self.automatic).then_some(Lock::AutoShowOff),
            Preference::CornerDrag if self.corner.is_none() => Some(Lock::NoCorner),
            Preference::CornerDrag => self.shows_at_once().then_some(Lock::ShowsAtOnce),
            Preference::Theme
            | Preference::WindowAnimations
            | Preference::Transparency
            | Preference::Scale
            | Preference::Language
            | Preference::Automatic
            | Preference::HotCorner
            | Preference::TileInput
            | Preference::TileOutput
            | Preference::Autostart
            | Preference::TrayIcon
            | Preference::ContextMenu
            | Preference::DoubleClickPreview
            | Preference::SeparateNotes
            | Preference::PrivateAttachments
            | Preference::DragRemoves
            | Preference::Recycle
            | Preference::CheckUpdates
            | Preference::Brand => None,
        }
    }

    pub fn unlocked(&self, preference: Preference) -> bool {
        self.lock(preference).is_none()
    }

    pub fn set_shake(&mut self, level: ShakeLevel) {
        if self.unlocked(Preference::Shake) {
            self.shake = level;
        }
    }

    pub fn toggle_corner_drag(&mut self) {
        if self.unlocked(Preference::CornerDrag) {
            self.corner_drag = !self.corner_drag;
        }
    }

    pub fn toggle_blur(&mut self) {
        if self.unlocked(Preference::Blur) {
            self.blur = !self.blur;
        }
    }

    pub fn toggle_near_cursor(&mut self) {
        if self.unlocked(Preference::NearCursor) {
            self.near_cursor = !self.near_cursor;
        }
    }

    pub(super) fn adopt_font_size(&mut self) {
        if let Some(font_size) = self.font_size.take() {
            self.scale = nearest_scale(font_size);
        }
    }

    pub fn theme_colors(&self, id: &str) -> ThemeColors {
        self.theme_colors.get(id).copied().unwrap_or_default()
    }

    pub fn set_theme_colors(&mut self, id: &str, colors: ThemeColors) {
        if colors.is_empty() {
            self.theme_colors.remove(id);
        } else {
            self.theme_colors.insert(id.to_owned(), colors);
        }
    }

    pub fn window_size(&self) -> (f32, f32) {
        let (width, height) = self.size.unwrap_or(DEFAULT_SIZE);
        (width.clamp(MIN_SIZE.0, MAX_SIZE), height.clamp(MIN_SIZE.1, MAX_SIZE))
    }
}

fn blur<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    Ok(match serde_json::Value::deserialize(deserializer)? {
        serde_json::Value::Bool(blur) => blur,
        serde_json::Value::String(level) => level != "Off",
        _ => false,
    })
}

fn scale<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u16, D::Error> {
    let scale = serde_json::from_value(serde_json::Value::deserialize(deserializer)?).unwrap_or(DEFAULT_SCALE);
    Ok(if SCALES.contains(&scale) { scale } else { DEFAULT_SCALE })
}

fn legacy_font_size<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<u8>, D::Error> {
    let size: Option<u8> = serde_json::from_value(serde_json::Value::deserialize(deserializer)?).ok();
    Ok(size.filter(|size| LEGACY_FONT_SIZES.contains(size)))
}

fn nearest_scale(font_size: u8) -> u16 {
    let percent = f32::from(font_size) / LEGACY_BASE_FONT_SIZE * 100.;
    SCALES
        .into_iter()
        .min_by(|a, b| (f32::from(*a) - percent).abs().total_cmp(&(f32::from(*b) - percent).abs()))
        .unwrap_or(DEFAULT_SCALE)
}

fn shake<'de, D: Deserializer<'de>>(deserializer: D) -> Result<ShakeLevel, D::Error> {
    Ok(match serde_json::Value::deserialize(deserializer)? {
        serde_json::Value::Bool(true) => ShakeLevel::LOW,
        serde_json::Value::String(level) if level == "Low" => ShakeLevel::LOW,
        serde_json::Value::String(level) if level == "High" => ShakeLevel::HIGH,
        value => serde_json::from_value(value).map(ShakeLevel::new).unwrap_or_default(),
    })
}
