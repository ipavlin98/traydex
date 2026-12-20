use super::{Item, ItemId, Kind, Scratch, Store, Unsaved, WorkspaceId, is_image, kind_of, storage, title_of};
use anyhow::Result;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

impl Store {
    pub fn add_paths(&mut self, paths: Vec<PathBuf>) -> usize {
        self.add_paths_to(self.workspace(), paths)
    }

    pub fn add_paths_to(&mut self, workspace: WorkspaceId, paths: Vec<PathBuf>) -> usize {
        let front = self.front(workspace, false);
        let mut count = 0;
        for path in paths {
            if !path.exists() || self.items_in(workspace).iter().any(|i| i.path == path) {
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
            let item = Item {
                id: ItemId::new(),
                workspace,
                kind,
                title,
                managed,
                path,
                text: None,
                named: false,
                pinned: false,
            };
            self.items.insert(front + count, item);
            count += 1;
        }
        if count > 0 {
            self.touch(Unsaved::Now);
        }
        count
    }

    pub fn add_text(&mut self, text: String) -> Result<usize> {
        if text.trim().is_empty() || self.items().iter().any(|i| i.text.as_ref() == Some(&text)) {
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
        let key = ItemId::new();
        self.items.insert(
            self.front(self.workspace(), false),
            Item {
                id: key.clone(),
                workspace: self.workspace(),
                kind: Kind::Note,
                title: String::new(),
                path: self.storage.note(),
                text: Some(String::new()),
                managed: true,
                named: false,
                pinned: false,
            },
        );
        self.touch(Unsaved::Now);
        key
    }

    pub fn edit_text(&mut self, key: &ItemId, text: &str) {
        let Some(item) = self.items.iter_mut().find(|item| item.id == *key && item.editable()) else {
            return;
        };
        let old = item.text.as_deref().unwrap_or_default();
        if old == text {
            return;
        }
        if !item.named {
            item.title = title_of(text);
        }
        if !item.note() {
            item.kind = kind_of(text);
        }
        item.text = Some(text.to_owned());
        if self.storage.owned(&item.path) && !self.edited.contains(key) {
            self.edited.push(key.clone());
        }
        self.touch(Unsaved::Soon);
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
        self.touch(Unsaved::Soon);
        true
    }

    pub fn add_image(&mut self, workspace: WorkspaceId, path: PathBuf, title: String) -> usize {
        let item = Item {
            id: ItemId::new(),
            workspace,
            kind: Kind::Image,
            title,
            path,
            text: None,
            managed: true,
            named: false,
            pinned: false,
        };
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

    pub fn adopt(&mut self, scratch: Scratch) -> usize {
        let paths = scratch.keep();
        let count = self.add_paths(paths.clone());
        for path in paths.iter().filter(|path| !self.items.iter().any(|i| i.path == **path)) {
            self.storage.release(path);
        }
        count
    }

    pub fn remove(&mut self, keys: &HashSet<ItemId>) {
        let (gone, kept): (Vec<Item>, Vec<Item>) =
            std::mem::take(&mut self.items).into_iter().partition(|item| keys.contains(&item.id));
        self.items = kept;
        if !gone.is_empty() {
            self.touch(Unsaved::Now);
        }
        self.forget(gone);
    }

    fn forget(&mut self, gone: Vec<Item>) {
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
