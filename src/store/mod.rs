mod files;
mod filter;
mod images;
mod items;
pub mod mention;
mod recycled;
mod settings;
mod snapshot;
mod storage;
mod tabs;
mod watched;
mod workspaces;

pub use files::{is_archive, is_image, restore_note, save_virtual, set_aside, vacant};
pub use filter::Filter;
pub use images::{decode, dib_bytes, open_image, open_oriented, png_bytes, save_image, title, write_png};
pub use items::{Origin, SavedText};
pub use settings::{
    Brand, Corner, DEFAULT_SIZE, Lock, MIN_SIZE, Preference, SCALES, Settings, ShakeLevel, TRANSPARENCIES, TileInput,
    TileOutput,
};
pub use snapshot::Snapshot;
pub use storage::{Scratch, Storage, id};
pub use tabs::{Expiry, Sort};
pub use watched::{Watched, list_folder};
pub use workspaces::{Workspace, WorkspaceId, WorkspaceRemoval};

use self::files::{copy_path, save_note};
use crate::i18n::{fill, tr};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs;
use std::path::{Component, MAIN_SEPARATOR_STR, Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

const TITLE_LIMIT: usize = 96;
const SNIPPET_LIMIT: usize = 64;

pub(super) fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[derive(Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub enum Layout {
    #[default]
    List,
    Grid,
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum Kind {
    File,
    Folder,
    Image,
    Text,
    Link,
    Note,
}

#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ItemId(String);

impl ItemId {
    pub fn new() -> Self {
        Self(id())
    }
}

impl fmt::Display for ItemId {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(from = "StoredItem")]
pub struct Item {
    pub id: ItemId,
    #[serde(skip_serializing_if = "WorkspaceId::is_main")]
    pub(crate) workspace: WorkspaceId,
    pub kind: Kind,
    pub title: String,
    pub path: PathBuf,
    pub text: Option<String>,
    pub managed: bool,
    pub named: bool,
    pub pinned: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated: Option<u64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) attached: bool,
    pub(crate) kept_since: u64,
    #[serde(skip)]
    pub(crate) ephemeral: bool,
}

#[derive(Deserialize)]
struct StoredItem {
    id: ItemId,
    #[serde(default)]
    workspace: WorkspaceId,
    kind: Kind,
    title: String,
    path: PathBuf,
    text: Option<String>,
    managed: bool,
    #[serde(default)]
    named: Option<bool>,
    #[serde(default)]
    pinned: bool,
    #[serde(default)]
    updated: Option<u64>,
    #[serde(default)]
    attached: bool,
    #[serde(default = "now_secs")]
    kept_since: u64,
}

impl From<StoredItem> for Item {
    fn from(stored: StoredItem) -> Self {
        let StoredItem {
            id,
            workspace,
            kind,
            title,
            path,
            text,
            managed,
            named,
            pinned,
            updated,
            attached,
            kept_since,
        } = stored;
        let mut item = Item {
            id,
            workspace,
            kind,
            title,
            path,
            text,
            managed,
            named: false,
            pinned,
            updated,
            attached,
            kept_since,
            ephemeral: false,
        };
        if item.editable() {
            let text = item.text.as_deref().unwrap_or_default();
            let auto = title_of(text);
            let legacy: String = squash(text).chars().take(TITLE_LIMIT).collect();
            item.named = named.unwrap_or(item.title != auto && item.title != legacy);
            if !item.named {
                item.title = auto;
            }
        }
        item
    }
}

#[derive(Clone)]
pub struct Meta {
    pub exists: bool,
    pub detail: String,
    pub location: Option<Location>,
    pub bytes: Option<u64>,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Location {
    Folder(PathBuf),
    Storage,
}

pub enum Payload {
    Paths(Vec<PathBuf>),
    Stored(Scratch),
    Text(String),
    Image(ImageData),
}

impl Payload {
    pub fn of(items: &[Item]) -> Option<Payload> {
        match items {
            [] => None,
            [item] => match item.text.as_deref().filter(|text| !text.trim().is_empty()) {
                Some(text) => Some(Payload::Text(mention::plain(text).into_owned())),
                None => Some(Payload::Paths(vec![item.path.clone()])),
            },
            items => Some(Payload::Paths(items.iter().map(|item| item.path.clone()).collect())),
        }
    }

    pub fn subject(&self) -> Option<String> {
        let named = |paths: &[PathBuf]| {
            let first = paths.first()?.file_name()?.to_string_lossy().into_owned();
            Some(match paths.len() {
                1 => first,
                count => format!("{first} {}", fill(tr().and_more, count - 1)),
            })
        };
        match self {
            Payload::Paths(paths) => named(paths),
            Payload::Stored(stored) => named(stored.paths()),
            Payload::Text(text) => Some(title_of(text)).filter(|title| !title.is_empty()),
            Payload::Image(_) => None,
        }
    }

    pub fn describe(&self) -> String {
        match self {
            Payload::Paths(paths) => format!("{} path(s)", paths.len()),
            Payload::Stored(stored) => format!("{} stored file(s)", stored.paths().len()),
            Payload::Text(text) => format!("text, {} chars", text.chars().count()),
            Payload::Image(ImageData::Png(bytes)) => format!("PNG image, {} bytes", bytes.len()),
            Payload::Image(ImageData::Dib(bytes)) => format!("DIB image, {} bytes", bytes.len()),
        }
    }
}

pub enum ImageData {
    Png(Vec<u8>),
    Dib(Vec<u8>),
}

impl Item {
    pub(super) fn new(workspace: WorkspaceId, kind: Kind, title: String, path: PathBuf) -> Self {
        Self {
            id: ItemId::new(),
            workspace,
            kind,
            title,
            path,
            text: None,
            managed: false,
            named: false,
            pinned: false,
            updated: None,
            attached: false,
            kept_since: now_secs(),
            ephemeral: false,
        }
    }

    fn text_item(path: PathBuf, text: String, ephemeral: bool) -> Self {
        Self {
            kind: kind_of(&text),
            title: title_of(&text),
            text: Some(text),
            managed: true,
            ephemeral,
            ..Self::new(WorkspaceId::MAIN, Kind::Text, String::new(), path)
        }
    }

    pub fn saved_text(storage: &Storage, text: String) -> Result<Self> {
        let path = save_note(storage, &text)?;
        Ok(Self::text_item(path, text, false))
    }

    pub fn snippet(storage: &Storage, text: String) -> Self {
        Self::text_item(storage.unique("snippet", "txt"), text, true)
    }

    pub fn icon(&self) -> &'static str {
        match self.kind {
            Kind::File if is_archive(&self.path) => "file-archive",
            Kind::File => "file",
            Kind::Folder => "folder",
            Kind::Image => "image",
            Kind::Text => "text",
            Kind::Link => "link",
            Kind::Note => "note",
        }
    }

    pub fn shown_text(&self) -> Option<std::borrow::Cow<'_, str>> {
        self.text.as_deref().map(mention::plain)
    }

    pub fn editable(&self) -> bool {
        matches!(self.kind, Kind::Text | Kind::Link | Kind::Note) && self.text.is_some()
    }

    pub fn note(&self) -> bool {
        self.kind == Kind::Note
    }

    pub fn auto_title(&self) -> bool {
        !self.named
    }

    pub fn only_in_storage(&self) -> bool {
        self.managed && !self.editable()
    }

    fn location(&self) -> Option<Location> {
        if self.only_in_storage() {
            return Some(Location::Storage);
        }
        self.path.parent().map(|folder| Location::Folder(folder.to_path_buf()))
    }

    pub fn attachment_ids(&self) -> Vec<ItemId> {
        let mut ids = Vec::new();
        if let Some(raw) = self.text.as_deref() {
            for found in mention::mentions(raw) {
                if !ids.contains(&found.id) {
                    ids.push(found.id);
                }
            }
        }
        ids
    }

    fn attachments_label(&self) -> Option<String> {
        match self.attachment_ids().len() {
            0 => None,
            1 => Some(tr().note_attachments_one.into()),
            count => Some(fill(tr().note_attachments_many, count)),
        }
    }

    pub fn editor_detail(&self) -> String {
        let chars = self.shown_text().map_or(0, |text| text.chars().count());
        let base = fill(tr().text_detail, chars);
        match self.attachments_label() {
            Some(label) => format!("{base} · {label}"),
            None => base,
        }
    }

    pub fn describe(&self) -> Meta {
        let bytes = self.text.as_ref().map(|text| text.len() as u64);
        let text = |detail| Meta { exists: true, detail, location: None, bytes };
        match self.kind {
            Kind::Text => {
                let count = self.shown_text().map_or(0, |shown| shown.chars().count());
                text(fill(tr().text_detail, count))
            }
            Kind::Note => text(self.note_subtitle()),
            Kind::Link => text(fill(tr().link_detail, host(self.text.as_deref().unwrap_or_default()))),
            Kind::Folder => Meta {
                exists: self.path.is_dir(),
                detail: tr().folder.into(),
                location: self.location(),
                bytes: None,
            },
            Kind::File | Kind::Image => match fs::metadata(&self.path) {
                Ok(metadata) => {
                    let label = self
                        .path
                        .extension()
                        .map(|e| e.to_string_lossy().to_uppercase())
                        .unwrap_or_else(|| tr().file.into());
                    Meta {
                        exists: true,
                        detail: format!("{label} · {}", human_size(metadata.len())),
                        location: self.location(),
                        bytes: Some(metadata.len()),
                    }
                }
                Err(_) => Meta { exists: false, detail: String::new(), location: None, bytes: None },
            },
        }
    }
}

fn kind_of(text: &str) -> Kind {
    let trimmed = text.trim();
    if (trimmed.starts_with("https://") || trimmed.starts_with("http://")) && !trimmed.contains(char::is_whitespace) {
        Kind::Link
    } else {
        Kind::Text
    }
}

fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate(text: &str, limit: usize) -> String {
    let plain = squash(text);
    if plain.chars().count() <= limit {
        return plain;
    }
    let cut: String = plain.chars().take(limit - 1).collect();
    format!("{}…", gpui::cut_before_ellipsis(&cut))
}

fn title_of(text: &str) -> String {
    truncate(&mention::plain(text), TITLE_LIMIT)
}

fn snippet_of(text: &str) -> String {
    truncate(text, SNIPPET_LIMIT)
}

fn relative_time(updated: u64, now: u64) -> String {
    let elapsed = now.saturating_sub(updated);
    if elapsed < 60 {
        tr().just_now.into()
    } else if elapsed < 3600 {
        fill(tr().minutes_ago, elapsed / 60)
    } else if elapsed < 86_400 {
        fill(tr().hours_ago, elapsed / 3600)
    } else {
        fill(tr().days_ago, elapsed / 86_400)
    }
}

impl Item {
    fn note_subtitle(&self) -> String {
        let shown = self.shown_text().unwrap_or_default();
        let mut parts = Vec::new();
        if self.named {
            let snippet = snippet_of(&shown);
            if !snippet.is_empty() {
                parts.push(snippet);
            }
        }
        if let Some(label) = self.attachments_label() {
            parts.push(label);
        }
        if let Some(updated) = self.updated {
            parts.push(relative_time(updated, now_secs()));
        }
        if parts.is_empty() { fill(tr().text_detail, shown.chars().count()) } else { parts.join(" · ") }
    }
}

pub fn host(url: &str) -> &str {
    let rest = url.trim().split("://").nth(1).unwrap_or(url);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    host.trim_start_matches("www.")
}

pub fn human_size(bytes: u64) -> String {
    match bytes {
        b if b >= 1 << 30 => format!("{:.1} {}", b as f64 / (1u64 << 30) as f64, tr().unit_gb),
        b if b >= 1 << 20 => format!("{:.1} {}", b as f64 / (1u64 << 20) as f64, tr().unit_mb),
        b if b >= 1 << 10 => format!("{} {}", b.div_ceil(1 << 10), tr().unit_kb),
        b => format!("{b} {}", tr().unit_b),
    }
}

pub fn shorten_path(path: &Path, fits: impl Fn(&str) -> bool) -> String {
    let full = path.display().to_string();
    let (head, names): (Vec<_>, Vec<_>) =
        path.components().partition(|part| matches!(part, Component::Prefix(_) | Component::RootDir));
    let head: PathBuf = head.iter().collect();
    let names: Vec<_> = names.iter().map(|part| part.as_os_str().to_string_lossy()).collect();
    if fits(&full) || names.len() < 2 {
        return full;
    }
    let shortened = |kept: usize| {
        let tail = names.get(names.len() - kept..).unwrap_or_default().join(MAIN_SEPARATOR_STR);
        format!("{}…{MAIN_SEPARATOR_STR}{tail}", head.display())
    };
    (1..names.len()).rev().map(shortened).find(|text| fits(text)).unwrap_or_else(|| shortened(1))
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Unsaved {
    Soon,
    Now,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Store {
    items: Vec<Item>,
    #[serde(default)]
    workspaces: workspaces::Workspaces,
    #[serde(default)]
    watched: Vec<Watched>,
    #[serde(flatten)]
    settings: Settings,
    #[serde(default)]
    recycled: Vec<Item>,
    #[serde(skip)]
    storage: Storage,
    #[serde(skip)]
    doomed: Vec<PathBuf>,
    #[serde(skip)]
    binned: Vec<PathBuf>,
    #[serde(skip)]
    edited: Vec<ItemId>,
    #[serde(skip)]
    unsaved: Option<Unsaved>,
    #[serde(skip)]
    trouble: Option<String>,
    #[serde(skip)]
    last: Option<Arc<[u8]>>,
    #[serde(skip)]
    workspace_actions: Option<Arc<[u8]>>,
    #[serde(skip)]
    actions_changed: bool,
}

pub fn root() -> PathBuf {
    crate::profile::current().data_root()
}

fn legacy_root() -> PathBuf {
    crate::profile::current().local_data().join("DragonDrop")
}

fn migrate(root: &Path, legacy: &Path) -> Option<PathBuf> {
    if root.exists() || !legacy.join("shelf.json").exists() {
        return None;
    }
    if fs::rename(legacy, root).is_err() {
        copy_path(legacy, root).ok()?;
    }
    Some(legacy.to_path_buf())
}

impl Store {
    pub fn load() -> Self {
        Self::open(Storage::new(root()), &legacy_root())
    }

    pub fn open(storage: Storage, legacy: &Path) -> Self {
        let legacy = migrate(storage.root(), legacy);
        let (mut store, readable) = Self::read(storage, legacy);
        if readable {
            let found: Vec<PathBuf> = store.recycled().into_iter().filter(|path| path.exists()).collect();
            if !found.is_empty() {
                store.bring_back(&found);
                if let Err(error) = store.save() {
                    log::warn!("Couldn't save the cards back from the Recycle Bin: {error:#}");
                }
            }
            store.sweep();
        }
        store
    }

    pub fn reverted(&self) -> Self {
        let Some(last) = self.last.clone() else {
            return Self::read(self.storage.clone(), None).0;
        };
        match serde_json::from_slice::<Self>(&last) {
            Ok(store) => Self {
                last: Some(last),
                workspace_actions: self.workspace_actions.clone(),
                actions_changed: self.actions_changed,
                ..store.attached(self.storage.clone())
            },
            Err(error) => {
                log::error!("Couldn't restore the last snapshot, reading the shelf from disk: {error:#}");
                Self::read(self.storage.clone(), None).0
            }
        }
    }

    fn attached(mut self, storage: Storage) -> Self {
        self.storage = storage;
        self.settings.adopt_font_size();
        for item in &mut self.items {
            item.managed = self.storage.owned(&item.path);
        }
        self.attach_workspaces();
        self
    }

    fn read(storage: Storage, legacy: Option<PathBuf>) -> (Self, bool) {
        let root = storage.root().to_path_buf();
        let _ = fs::create_dir_all(storage.content());
        let path = root.join("shelf.json");
        let loaded = match fs::read(&path) {
            Ok(data) => serde_json::from_slice::<Self>(&data).map_err(anyhow::Error::from),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error.into()),
        };
        let readable = loaded.is_ok();
        let mut store = loaded.unwrap_or_else(|error| {
            log::error!("Couldn't read {}: {error:#}", path.display());
            let trouble = match set_aside(&path) {
                Ok(broken) => fill(tr().shelf_set_aside, broken.display()),
                Err(backup) => {
                    log::error!("Couldn't set the shelf aside: {backup:#}");
                    fill(tr().shelf_unreadable, error)
                }
            };
            Self { trouble: Some(trouble), ..Self::default() }
        });
        if let Some(legacy) = &legacy {
            for item in &mut store.items {
                if let Ok(rest) = item.path.strip_prefix(legacy) {
                    item.path = root.join(rest);
                }
            }
        }
        let mut store = store.attached(storage);
        if store.workspaces().len() > 1 {
            let path = store.storage.workspace_actions();
            match fs::read(&path) {
                Ok(data) => store.workspace_actions = Some(data.into()),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => store.trouble = Some(fill(tr().actions_failed, format!("{} · {error}", path.display()))),
            }
        }
        let gathered = store.gather_notes();
        if (legacy.is_some() || gathered)
            && let Err(error) = store.save()
        {
            log::warn!("Couldn't save the migrated shelf: {error:#}");
        }
        (store, readable)
    }

    fn gather_notes(&mut self) -> bool {
        let content = self.storage.content();
        let notes = self.storage.notes();
        let mut moved = false;
        for item in self.items.iter_mut().filter(|item| item.note() && item.path.parent() == Some(content.as_path())) {
            let Some(name) = item.path.file_name() else {
                continue;
            };
            let target = notes.join(name);
            let relocated = fs::create_dir_all(&notes).and_then(|()| match fs::rename(&item.path, &target) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
                other => other,
            });
            match relocated {
                Ok(()) => {
                    item.path = target;
                    moved = true;
                }
                Err(error) => log::warn!("Couldn't move {} to the notes folder: {error}", item.path.display()),
            }
        }
        moved
    }

    fn sweep(&self) {
        let referenced: Vec<&Path> = self.items.iter().map(|item| item.path.as_path()).collect();
        self.storage.collect(&referenced);
    }

    pub fn items(&self) -> &[Item] {
        self.items_in(self.workspace())
    }

    pub fn item(&self, id: &ItemId) -> Option<&Item> {
        self.items().iter().find(|item| item.id == *id)
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn settings_mut(&mut self) -> &mut Settings {
        self.touch(Unsaved::Now);
        &mut self.settings
    }

    pub fn storage(&self) -> &Storage {
        &self.storage
    }

    pub fn take_trouble(&mut self) -> Option<String> {
        self.trouble.take()
    }

    pub fn reset_settings(&mut self) {
        *self.settings_mut() = Settings::default();
        self.reset_tabs();
    }

    fn touch(&mut self, unsaved: Unsaved) {
        self.unsaved = self.unsaved.max(Some(unsaved));
    }

    pub fn take_unsaved(&mut self) -> Option<Unsaved> {
        self.unsaved.take()
    }

    pub fn snapshot(&mut self) -> Result<Snapshot> {
        let shelf: Arc<[u8]> = serde_json::to_vec_pretty(self)?.into();
        self.last = Some(shelf.clone());
        let edited = std::mem::take(&mut self.edited);
        let notes = edited
            .iter()
            .filter_map(|key| {
                let item = self.items.iter().find(|item| item.id == *key)?;
                Some((key.clone(), item.path.clone(), item.text.clone()?))
            })
            .collect();
        Ok(Snapshot {
            storage: self.storage.clone(),
            shelf,
            workspace_actions: if std::mem::take(&mut self.actions_changed) {
                self.workspace_actions.clone()
            } else {
                None
            },
            notes,
            doomed: std::mem::take(&mut self.doomed),
            binned: std::mem::take(&mut self.binned),
        })
    }

    pub fn restore(&mut self, unsaved: Snapshot) {
        self.actions_changed |= unsaved.workspace_actions.is_some();
        for (key, ..) in unsaved.notes {
            if !self.edited.contains(&key) {
                self.edited.push(key);
            }
        }
        self.doomed.extend(unsaved.doomed);
        self.binned.extend(unsaved.binned);
    }

    pub fn save(&mut self) -> Result<()> {
        let snapshot = self.snapshot()?;
        let written = snapshot.write();
        if written.is_err() {
            self.restore(snapshot);
        }
        written
    }
}

#[cfg(test)]
mod tests;
