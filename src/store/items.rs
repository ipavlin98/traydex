use super::{
    Item, ItemId, Kind, Scratch, Storage, Store, Unsaved, WorkspaceId, is_image, kind_of, now_secs, storage, title_of,
};
use anyhow::Result;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Shelf,
    Note,
}

pub struct SavedText {
    pub id: ItemId,
    pub path: PathBuf,
    pub text: String,
}

impl Store {
    pub fn resurface(&mut self, matches: impl Fn(&Item) -> bool) -> Vec<ItemId> {
        let workspace = self.workspace();
        let first = self.front(workspace, false);
        let end = self.group_end(workspace, false);
        let mut keys = Vec::new();
        if let Some(items) = self.items.get_mut(first..end) {
            keys.extend(items.iter().filter(|item| matches(item)).map(|item| item.id.clone()));
            if !keys.is_empty() {
                items.sort_by_key(|item| !matches(item));
                for item in items.iter_mut().take(keys.len()) {
                    item.kept_since = now_secs();
                }
                self.touch(Unsaved::Now);
            }
        }
        keys.extend(
            self.items().iter().take_while(|item| item.pinned).filter(|item| matches(item)).map(|item| item.id.clone()),
        );
        keys
    }

    pub fn add_paths(&mut self, paths: Vec<PathBuf>) -> usize {
        self.add_paths_to(self.workspace(), paths)
    }

    pub fn add_paths_to(&mut self, workspace: WorkspaceId, paths: Vec<PathBuf>) -> usize {
        self.insert_paths(workspace, paths, Origin::Shelf)
    }

    pub fn attach_paths(&mut self, paths: Vec<PathBuf>) -> usize {
        self.insert_paths(self.workspace(), paths, Origin::Note)
    }

    fn insert_paths(&mut self, workspace: WorkspaceId, paths: Vec<PathBuf>, origin: Origin) -> usize {
        let front = self.front(workspace, false);
        let mut count = 0;
        for path in paths {
            if !path.exists() {
                continue;
            }
            if let Some(at) = self.items.iter().position(|item| item.workspace == workspace && item.path == path) {
                if origin == Origin::Shelf && self.items.get(at).is_some_and(|item| item.attached) {
                    let item = Item { attached: false, kept_since: now_secs(), ..self.items.remove(at) };
                    self.items.insert(front + count, item);
                    count += 1;
                }
                continue;
            }
            let kind = if path.is_dir() {
                Kind::Folder
            } else if is_image(&path) {
                Kind::Image
            } else {
                Kind::File
            };
            let title = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
            let managed = self.storage.owned(&path);
            let attached = origin == Origin::Note;
            let item = Item { managed, attached, ..Item::new(workspace, kind, title, path) };
            self.items.insert(front + count, item);
            count += 1;
        }
        if count > 0 {
            self.touch(Unsaved::Now);
        }
        count
    }

    pub fn add_text(&mut self, text: String) -> Result<usize> {
        if text.trim().is_empty() || self.items().iter().any(|i| !i.note() && i.text.as_ref() == Some(&text)) {
            return Ok(0);
        }
        let item = Item::saved_text(&self.storage, text)?;
        self.insert_text(self.workspace(), item);
        Ok(1)
    }

    pub fn insert_text(&mut self, workspace: WorkspaceId, mut item: Item) {
        item.workspace = workspace;
        self.items.insert(self.front(workspace, false), item);
        self.touch(Unsaved::Now);
    }

    pub fn add_note(&mut self) -> ItemId {
        let item = Item {
            text: Some(String::new()),
            managed: true,
            updated: Some(now_secs()),
            ..Item::new(self.workspace(), Kind::Note, String::new(), self.storage.note())
        };
        let key = item.id.clone();
        self.items.insert(self.front(self.workspace(), false), item);
        self.touch(Unsaved::Now);
        key
    }

    pub fn edit_text(&mut self, key: &ItemId, text: &str) {
        if self.set_text(key, text)
            && let Some(item) = self.items.iter().find(|item| item.id == *key)
        {
            mark_edited(&self.storage, &mut self.edited, key, &item.path);
        }
    }

    pub fn saved_texts(&self) -> Vec<SavedText> {
        self.items
            .iter()
            .filter(|item| item.editable() && self.storage.owned(&item.path) && !self.edited.contains(&item.id))
            .filter_map(|item| {
                Some(SavedText { id: item.id.clone(), path: item.path.clone(), text: item.text.clone()? })
            })
            .collect()
    }

    pub fn adopt_text(&mut self, saved: &SavedText, text: &str) -> bool {
        let current = self.items.iter().any(|item| {
            item.id == saved.id && item.path == saved.path && item.text.as_deref() == Some(saved.text.as_str())
        });
        current && !self.edited.contains(&saved.id) && self.set_text(&saved.id, text)
    }

    fn set_text(&mut self, key: &ItemId, text: &str) -> bool {
        let Some(pos) = self.items.iter().position(|item| item.id == *key && item.editable()) else {
            return false;
        };
        let mut bump = None;
        if let Some(item) = self.items.get_mut(pos) {
            let old = item.text.as_deref().unwrap_or_default();
            if old == text {
                return false;
            }
            if !item.named {
                item.title = title_of(text);
            }
            if !item.note() {
                item.kind = kind_of(text);
            } else {
                item.updated = Some(now_secs());
                bump = Some((item.workspace, item.pinned));
            }
            item.text = Some(text.to_owned());
            item.kept_since = now_secs();
        }
        if let Some((workspace, pinned)) = bump {
            let target = self.front(workspace, pinned);
            if pos > target {
                let item = self.items.remove(pos);
                self.items.insert(target, item);
            }
        }
        self.touch(Unsaved::Soon);
        true
    }

    pub fn rename(&mut self, key: &ItemId, title: &str) -> bool {
        let Some(item) = self.items.iter_mut().find(|item| item.id == *key && item.editable()) else {
            return false;
        };
        let custom = title_of(title);
        let named = !custom.is_empty();
        let title = if named { custom } else { title_of(item.text.as_deref().unwrap_or_default()) };
        if item.title == title && item.named == named {
            return false;
        }
        item.title = title;
        item.named = named;
        if named {
            mark_edited(&self.storage, &mut self.edited, key, &item.path);
        }
        self.touch(Unsaved::Soon);
        true
    }

    pub fn add_image(&mut self, workspace: WorkspaceId, path: PathBuf, title: String, origin: Origin) -> usize {
        let attached = origin == Origin::Note;
        let item = Item { managed: true, attached, ..Item::new(workspace, Kind::Image, title, path) };
        self.items.insert(self.front(workspace, false), item);
        self.touch(Unsaved::Now);
        1
    }

    pub fn set_pinned(&mut self, keys: &HashSet<ItemId>, pinned: bool) -> bool {
        let workspace = self.workspace();
        let (mut moved, kept): (Vec<Item>, Vec<Item>) = std::mem::take(&mut self.items)
            .into_iter()
            .partition(|item| item.workspace == workspace && keys.contains(&item.id) && item.pinned != pinned);
        self.items = kept;
        if moved.is_empty() {
            return false;
        }
        for item in &mut moved {
            item.pinned = pinned;
            item.attached = false;
            item.kept_since = now_secs();
        }
        let at = self.front(workspace, pinned);
        self.items.splice(at..at, moved);
        self.touch(Unsaved::Now);
        true
    }

    pub fn relocate(&mut self, moves: &[(PathBuf, PathBuf)]) {
        for item in &mut self.items {
            for (from, to) in moves {
                if item.path == *from {
                    item.title = to.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
                    item.path = to.clone();
                    break;
                }
                if let Ok(rest) = item.path.strip_prefix(from) {
                    item.path = to.join(rest);
                    break;
                }
            }
        }
        self.touch(Unsaved::Now);
    }

    pub fn adopt(&mut self, scratch: Scratch, origin: Origin) -> usize {
        let paths = scratch.keep();
        let count = self.insert_paths(self.workspace(), paths.clone(), origin);
        for path in paths.iter().filter(|path| !self.items.iter().any(|i| i.path == **path)) {
            self.storage.release(path);
        }
        count
    }

    pub fn holds(&self, id: &ItemId) -> bool {
        self.items.iter().any(|item| item.id == *id)
    }

    pub(super) fn cited_attachments(&self, without: Option<&HashSet<ItemId>>) -> HashSet<ItemId> {
        self.items
            .iter()
            .filter(|item| item.note() && without.is_none_or(|skip| !skip.contains(&item.id)))
            .flat_map(Item::attachment_ids)
            .collect()
    }

    pub fn loose_attachments(&self, without: &HashSet<ItemId>) -> HashSet<ItemId> {
        let cited = self.cited_attachments(Some(without));
        let loose = self.items.iter().filter(|item| item.attached && !cited.contains(&item.id));
        loose.map(|item| item.id.clone()).collect()
    }

    pub fn put_on_shelf(&mut self, keys: &HashSet<ItemId>) {
        let mut changed = false;
        for item in self.items.iter_mut().filter(|item| item.attached && keys.contains(&item.id)) {
            item.attached = false;
            changed = true;
        }
        if changed {
            self.touch(Unsaved::Now);
        }
    }

    pub fn remove(&mut self, keys: &HashSet<ItemId>) -> Vec<(usize, Item)> {
        let gone = self.take(keys);
        self.forget(gone.iter().map(|(_, item)| item.clone()).collect());
        gone
    }

    pub fn take(&mut self, keys: &HashSet<ItemId>) -> Vec<(usize, Item)> {
        let mut gone = Vec::new();
        let mut kept = Vec::with_capacity(self.items.len());
        let mut group = None;
        let mut slot = 0;
        for item in std::mem::take(&mut self.items) {
            let key = (item.workspace, item.pinned);
            if group != Some(key) {
                group = Some(key);
                slot = 0;
            }
            if keys.contains(&item.id) {
                gone.push((slot, item));
            } else {
                kept.push(item);
            }
            slot += 1;
        }
        self.items = kept;
        if !gone.is_empty() {
            self.touch(Unsaved::Now);
        }
        gone
    }

    pub fn restore_items(&mut self, mut entries: Vec<(usize, Item)>) -> usize {
        entries.sort_by_key(|(slot, item)| (item.workspace, !item.pinned, *slot));
        let mut restored = HashSet::new();
        for (slot, mut item) in entries {
            if !self.workspaces().iter().any(|workspace| workspace.id() == item.workspace) {
                continue;
            }
            if self
                .items
                .iter()
                .any(|other| other.id == item.id || (other.workspace == item.workspace && other.path == item.path))
            {
                continue;
            }
            self.recycled.retain(|other| other.path != item.path);
            self.binned.retain(|path| *path != item.path);
            self.doomed.retain(|path| !storage::related(&item.path, path));
            item.managed = self.storage.owned(&item.path);
            if item.text.is_some() {
                mark_edited(&self.storage, &mut self.edited, &item.id, &item.path);
            }
            let start = self.front(item.workspace, item.pinned);
            let end = self.group_end(item.workspace, item.pinned);
            let at = (start + slot).min(end);
            item.kept_since = now_secs();
            restored.insert(item.id.clone());
            self.items.insert(at, item);
        }
        if !restored.is_empty() {
            let loose = self.loose_attachments(&HashSet::new());
            self.put_on_shelf(&restored.intersection(&loose).cloned().collect());
            self.touch(Unsaved::Now);
        }
        restored.len()
    }

    pub fn forget(&mut self, gone: Vec<Item>) {
        if gone.iter().any(|item| item.managed) {
            self.touch(Unsaved::Now);
        }
        for item in gone.into_iter().filter(|item| item.managed) {
            let Some(slot) = self.storage.slot(&item.path) else {
                continue;
            };
            let others: Vec<&Path> =
                self.items.iter().filter(|other| other.managed).map(|other| other.path.as_path()).collect();
            let unshared = !others.iter().any(|other| storage::related(other, &slot));
            if !unshared && others.iter().any(|other| storage::related(other, &item.path)) {
                continue;
            }
            if self.settings.recycle {
                self.remember_recycled(item);
            } else if unshared {
                self.doomed.push(slot);
            } else {
                self.doomed.push(item.path);
            }
        }
    }
}

pub(super) fn mark_edited(storage: &Storage, edited: &mut Vec<ItemId>, id: &ItemId, path: &Path) {
    if storage.owned(path) && !edited.contains(id) {
        edited.push(id.clone());
    }
}
