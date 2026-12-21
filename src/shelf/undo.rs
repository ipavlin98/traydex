use super::{Filter, Shelf};
use crate::store::{Item, ItemId, WorkspaceId};
use gpui::*;
use std::collections::HashSet;
use std::path::PathBuf;

const UNDO_LIMIT: usize = 20;

struct RemovedBatch {
    workspace: WorkspaceId,
    entries: Vec<(usize, Item)>,
}

#[derive(Default)]
pub(super) struct Deleted {
    batches: Vec<RemovedBatch>,
    queued_undo: bool,
}

impl Deleted {
    fn push(&mut self, workspace: WorkspaceId, entries: Vec<(usize, Item)>) {
        if entries.is_empty() {
            return;
        }
        self.batches.push(RemovedBatch { workspace, entries });
        let excess = self.batches.len().saturating_sub(UNDO_LIMIT);
        self.batches.drain(..excess);
    }

    fn peek_needs_unrecycle(&self, workspace: WorkspaceId) -> bool {
        self.batches
            .iter()
            .rev()
            .find(|batch| batch.workspace == workspace)
            .is_some_and(|batch| batch.entries.iter().any(|(_, item)| item.managed && item.text.is_none()))
    }

    fn pop(&mut self, workspace: WorkspaceId) -> Option<Vec<(usize, Item)>> {
        let index = self.batches.iter().rposition(|batch| batch.workspace == workspace)?;
        Some(self.batches.remove(index).entries)
    }

    fn queue_undo(&mut self) {
        self.queued_undo = true;
    }

    pub(super) fn take_queued_undo(&mut self) -> bool {
        std::mem::take(&mut self.queued_undo)
    }

    pub(super) fn clear(&mut self) {
        self.batches.clear();
        self.queued_undo = false;
    }
}

impl Shelf {
    pub(super) fn record_removed(&mut self, removed: Vec<(usize, Item)>) {
        let recycle = self.store.settings().recycle;
        let restorable: Vec<_> =
            removed.into_iter().filter(|(_, item)| !item.managed || item.text.is_some() || recycle).collect();
        self.deleted.push(self.store.workspace(), restorable);
    }

    pub fn undo_remove(&mut self, cx: &mut Context<Self>) {
        let workspace = self.store.workspace();
        if self.deleted.peek_needs_unrecycle(workspace) && self.saving.busy() {
            self.deleted.queue_undo();
            return;
        }
        while let Some(entries) = self.deleted.pop(workspace) {
            let paths: Vec<PathBuf> = entries
                .iter()
                .filter(|(_, item)| item.managed && item.text.is_none())
                .map(|(_, item)| item.path.clone())
                .collect();
            if paths.is_empty() {
                if self.apply_undo(entries, cx) {
                    return;
                }
                continue;
            }
            let services = self.services.clone();
            self.background(
                cx,
                move || services.unrecycle(&paths),
                move |shelf, result, cx| {
                    let restored: HashSet<PathBuf> = match result {
                        Ok(paths) => paths.into_iter().collect(),
                        Err(error) => {
                            log::warn!("Couldn't restore removed files from the Recycle Bin: {error:#}");
                            HashSet::new()
                        }
                    };
                    let entries: Vec<_> = entries
                        .into_iter()
                        .filter(|(_, item)| !item.managed || item.text.is_some() || restored.contains(&item.path))
                        .collect();
                    shelf.apply_undo(entries, cx);
                },
            );
            return;
        }
    }

    fn apply_undo(&mut self, entries: Vec<(usize, Item)>, cx: &mut Context<Self>) -> bool {
        let ids: Vec<ItemId> = entries.iter().map(|(_, item)| item.id.clone()).collect();
        let all_notes = !entries.is_empty() && entries.iter().all(|(_, item)| item.note());
        if self.store.restore_items(entries) == 0 {
            return false;
        }
        let visible = ids.iter().filter_map(|id| self.store.item(id)).any(|item| self.shows(self.filter(), item));
        if !visible {
            self.set_filter(if all_notes { Filter::Notes } else { Filter::All }, cx);
        }
        self.items_changed(cx);
        true
    }
}
