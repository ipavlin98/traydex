use super::{ItemId, Storage, restore_note};
use crate::system::Services;
use anyhow::Result;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

pub struct Snapshot {
    pub(super) storage: Storage,
    pub(super) shelf: Arc<[u8]>,
    pub(super) workspace_actions: Option<Arc<[u8]>>,
    pub(super) notes: Vec<(ItemId, PathBuf, String)>,
    pub(super) doomed: Vec<PathBuf>,
    pub(super) binned: Vec<PathBuf>,
}

impl Snapshot {
    pub fn write(&self) -> Result<()> {
        let root = self.storage.root();
        let temp = root.join("shelf.tmp");
        fs::write(&temp, &*self.shelf)?;
        if let Some(data) = &self.workspace_actions {
            let path = self.storage.workspace_actions();
            let temp = path.with_extension("tmp");
            fs::write(&temp, data)?;
            fs::rename(temp, path)?;
        }
        fs::rename(temp, root.join("shelf.json"))?;
        for (_, path, text) in &self.notes {
            restore_note(path, text)?;
        }
        for path in &self.doomed {
            self.storage.delete(path);
        }
        Ok(())
    }

    pub fn recycle(&self, services: &dyn Services) {
        let binned: Vec<PathBuf> =
            self.binned.iter().filter(|path| self.storage.owned(path) && path.exists()).cloned().collect();
        if binned.is_empty() {
            return;
        }
        match services.recycle(&binned) {
            Ok(()) => log::debug!("Moved {} item(s) to the Recycle Bin", binned.len()),
            Err(error) => log::warn!("Couldn't move items to the Recycle Bin: {error:#}"),
        }
    }

    pub fn merge(self, newer: Snapshot) -> Snapshot {
        let mut notes: Vec<_> =
            self.notes.into_iter().filter(|(key, ..)| !newer.notes.iter().any(|(fresh, ..)| fresh == key)).collect();
        notes.extend(newer.notes);
        let mut doomed = self.doomed;
        doomed.extend(newer.doomed);
        let mut binned = self.binned;
        binned.extend(newer.binned);
        let workspace_actions = newer.workspace_actions.or(self.workspace_actions);
        Snapshot { storage: newer.storage, shelf: newer.shelf, workspace_actions, notes, doomed, binned }
    }
}
