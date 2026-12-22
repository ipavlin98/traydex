use super::{Filter, Shelf};
use crate::i18n::{fill, tr};
use crate::store::{Item, ItemId, WorkspaceId};
use gpui::*;
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::time::Duration;

const UNDO_LIMIT: usize = 20;
const HAND_OVER_TIME: Duration = Duration::from_secs(600);

struct RemovedBatch {
    workspace: WorkspaceId,
    entries: Vec<(usize, Item)>,
}

#[derive(Default)]
pub(super) struct Deleted {
    batches: Vec<RemovedBatch>,
    pending: VecDeque<RemovedBatch>,
    restoring: bool,
    handed_over: Vec<Item>,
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

    fn pop(&mut self, workspace: WorkspaceId) -> Option<RemovedBatch> {
        let index = self.batches.iter().rposition(|batch| batch.workspace == workspace)?;
        Some(self.batches.remove(index))
    }

    fn requeue_next(&mut self, workspace: WorkspaceId) {
        if self.pending.is_empty()
            && let Some(next) = self.pop(workspace)
        {
            self.pending.push_back(next);
        }
    }

    pub(super) fn restoring(&self) -> bool {
        self.restoring
    }

    pub(super) fn clear(&mut self) {
        self.batches.clear();
        self.pending.clear();
        self.restoring = false;
        self.handed_over.clear();
    }

    fn drop_entries(&mut self, keys: &HashSet<ItemId>) {
        for batch in &mut self.batches {
            batch.entries.retain(|(_, item)| !keys.contains(&item.id));
        }
        self.batches.retain(|batch| !batch.entries.is_empty());
    }
}

impl Shelf {
    pub(super) fn record_removed(&mut self, removed: Vec<(usize, Item)>) {
        let recycle = self.store.settings().recycle;
        let restorable: Vec<_> =
            removed.into_iter().filter(|(_, item)| !item.managed || item.text.is_some() || recycle).collect();
        self.deleted.push(self.store.workspace(), restorable);
    }

    pub(super) fn movable(&self, items: &[Item]) -> HashSet<ItemId> {
        items
            .iter()
            .filter(|item| !item.pinned && !item.note() && self.store.item(&item.id).is_some())
            .filter(|item| self.catalog.citing(&item.id).is_empty())
            .map(|item| item.id.clone())
            .collect()
    }

    pub(super) fn hand_over(&mut self, keys: HashSet<ItemId>, cx: &mut Context<Self>) {
        let taken = self.store.take(&keys);
        if taken.is_empty() {
            return;
        }
        log::debug!("{} card(s) left the shelf after dragging", taken.len());
        self.deleted.handed_over.extend(taken.iter().map(|(_, item)| item.clone()).filter(|item| item.managed));
        self.deleted.push(self.store.workspace(), taken);
        self.selection.retain(|key| !keys.contains(key));
        self.items_changed(cx);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HAND_OVER_TIME).await;
            let _ = this.update(cx, |shelf, cx| {
                shelf.guarded(cx, |shelf, cx| {
                    if shelf.forget_handed_over(|item| keys.contains(&item.id)) {
                        shelf.commit(cx);
                    }
                })
            });
        })
        .detach();
    }

    pub(super) fn forget_handed_over(&mut self, due: impl Fn(&Item) -> bool) -> bool {
        let (due, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.deleted.handed_over).into_iter().partition(due);
        self.deleted.handed_over = kept;
        let gone: Vec<Item> = due.into_iter().filter(|item| !self.store.holds(&item.id)).collect();
        if gone.is_empty() {
            return false;
        }
        if !self.store.settings().recycle {
            let lost = gone.iter().filter(|item| item.text.is_none()).map(|item| item.id.clone()).collect();
            self.deleted.drop_entries(&lost);
        }
        self.store.forget(gone);
        true
    }

    pub fn undo_remove(&mut self, cx: &mut Context<Self>) {
        let workspace = self.store.workspace();
        let Some(batch) = self.deleted.pop(workspace) else {
            return;
        };
        self.deleted.pending.push_back(batch);
        self.flush_typing(cx);
        self.drain_undo(cx);
    }

    pub(super) fn drain_undo(&mut self, cx: &mut Context<Self>) {
        if self.deleted.restoring || self.saving.busy() {
            return;
        }
        while let Some(batch) = self.deleted.pending.pop_front() {
            let paths: Vec<PathBuf> = batch
                .entries
                .iter()
                .filter(|(_, item)| item.managed && item.text.is_none())
                .map(|(_, item)| item.path.clone())
                .collect();
            if paths.is_empty() {
                if self.apply_undo(batch.workspace, batch.entries, cx) {
                    if !self.saving.busy() && !self.deleted.pending.is_empty() {
                        continue;
                    }
                    return;
                }
                self.deleted.requeue_next(batch.workspace);
                continue;
            }
            self.deleted.restoring = true;
            let services = self.services.clone();
            let workspace = batch.workspace;
            let entries = batch.entries;
            self.background(
                cx,
                move || services.unrecycle(&paths),
                move |shelf, result, cx| {
                    shelf.deleted.restoring = false;
                    let (restored, error): (HashSet<PathBuf>, Option<anyhow::Error>) = match result {
                        Ok(paths) => (paths.into_iter().collect(), None),
                        Err(error) => {
                            log::warn!("Couldn't restore removed files from the Recycle Bin: {error:#}");
                            (HashSet::new(), Some(error))
                        }
                    };
                    let (ok, failed): (Vec<_>, Vec<_>) = entries
                        .into_iter()
                        .partition(|(_, item)| !item.managed || item.text.is_some() || restored.contains(&item.path));
                    let applied = shelf.apply_undo(workspace, ok, cx);
                    if !failed.is_empty() {
                        let names = failed.iter().map(|(_, item)| item.title.as_str()).collect::<Vec<_>>().join(", ");
                        let detail = match error {
                            Some(error) => format!("{names} ({error})"),
                            None => names,
                        };
                        shelf.fail(fill(tr().undo_recycle_failed, detail), cx);
                        shelf.deleted.push(workspace, failed);
                    } else if !applied {
                        shelf.deleted.requeue_next(workspace);
                    }
                    if !shelf.saving.busy() {
                        shelf.drain_undo(cx);
                    }
                },
            );
            return;
        }
    }

    fn apply_undo(&mut self, workspace: WorkspaceId, entries: Vec<(usize, Item)>, cx: &mut Context<Self>) -> bool {
        let ids: Vec<ItemId> = entries.iter().map(|(_, item)| item.id.clone()).collect();
        let all_notes = !entries.is_empty() && entries.iter().all(|(_, item)| item.note());
        if self.store.restore_items(entries) == 0 {
            return false;
        }
        if self.store.workspace() == workspace {
            let visible = ids.iter().filter_map(|id| self.store.item(id)).any(|item| self.shows(self.filter(), item));
            if !visible {
                self.set_filter(if all_notes { Filter::Notes } else { Filter::All }, cx);
            }
            self.items_changed(cx);
        } else {
            self.commit(cx);
            cx.notify();
        }
        true
    }
}
