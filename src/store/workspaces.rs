use super::{Expiry, Filter, Item, ItemId, Layout, Sort, Store, Unsaved, mention, now_secs, squash};
use crate::i18n::{fill, tr};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum WorkspaceRemoval {
    #[default]
    Move,
    Delete,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WorkspaceId(u64);

impl WorkspaceId {
    pub const MAIN: Self = Self(0);

    pub fn is_main(&self) -> bool {
        *self == Self::MAIN
    }
}

impl fmt::Display for WorkspaceId {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Workspace {
    id: WorkspaceId,
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pinned_tab: Option<Filter>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    layouts: BTreeMap<Filter, Layout>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) sorts: BTreeMap<Filter, Sort>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) expiries: BTreeMap<Filter, Expiry>,
}

impl Workspace {
    pub fn id(&self) -> WorkspaceId {
        self.id
    }

    pub fn name(&self) -> &str {
        if self.name.is_empty() { tr().workspace_main } else { &self.name }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Workspaces {
    active: WorkspaceId,
    last: WorkspaceId,
    list: Vec<Workspace>,
}

impl Default for Workspaces {
    fn default() -> Self {
        Self { active: WorkspaceId::MAIN, last: WorkspaceId::MAIN, list: vec![Workspace::default()] }
    }
}

impl Workspaces {
    fn find(&self, id: WorkspaceId) -> Option<&Workspace> {
        self.list.iter().find(|space| space.id == id)
    }

    pub(super) fn active_mut(&mut self) -> Option<&mut Workspace> {
        self.list.iter_mut().find(|space| space.id == self.active)
    }

    fn available(&self, name: &str, except: Option<WorkspaceId>) -> bool {
        let folded = name.to_lowercase();
        !folded.is_empty()
            && self.list.iter().all(|space| Some(space.id) == except || space.name().to_lowercase() != folded)
    }
}

impl Store {
    pub fn workspace_actions(&self) -> Option<&[u8]> {
        self.workspace_actions.as_deref()
    }

    pub fn stage_workspace_actions(&mut self, data: Vec<u8>) {
        self.workspace_actions = Some(data.into());
        self.actions_changed = true;
        self.touch(Unsaved::Now);
    }

    pub(super) fn attach_workspaces(&mut self) {
        let spaces = &mut self.workspaces;
        spaces.list.sort_by_key(Workspace::id);
        spaces.list.dedup_by_key(|space| space.id);
        if spaces.find(WorkspaceId::MAIN).is_none() {
            spaces.list.insert(0, Workspace::default());
        }
        if let Some(last) = spaces.list.last() {
            spaces.last = spaces.last.max(last.id);
        }
        if spaces.find(spaces.active).is_none() {
            spaces.active = WorkspaceId::MAIN;
        }
        for item in self.items.iter_mut().chain(&mut self.recycled) {
            if spaces.find(item.workspace).is_none() {
                item.workspace = WorkspaceId::MAIN;
            }
        }
        self.sort_items();
        self.attach_watched();
    }

    fn sort_items(&mut self) {
        self.items.sort_by_key(|item| (item.workspace, !item.pinned));
    }

    pub(super) fn front(&self, id: WorkspaceId, pinned: bool) -> usize {
        self.items.partition_point(|item| (item.workspace, !item.pinned) < (id, !pinned))
    }

    pub(super) fn group_end(&self, id: WorkspaceId, pinned: bool) -> usize {
        if pinned { self.front(id, false) } else { self.items.partition_point(|item| item.workspace <= id) }
    }

    pub fn items_in(&self, id: WorkspaceId) -> &[Item] {
        let end = self.items.partition_point(|item| item.workspace <= id);
        self.items.get(self.front(id, true)..end).unwrap_or_default()
    }

    pub fn workspaces(&self) -> &[Workspace] {
        &self.workspaces.list
    }

    pub fn workspace(&self) -> WorkspaceId {
        self.workspaces.active
    }

    pub fn workspace_name(&self, id: WorkspaceId) -> Option<&str> {
        self.workspaces.find(id).map(Workspace::name)
    }

    pub fn destination(&self, id: WorkspaceId) -> WorkspaceId {
        self.workspaces.find(id).map_or(WorkspaceId::MAIN, Workspace::id)
    }

    pub fn select_workspace(&mut self, id: WorkspaceId) -> bool {
        if id == self.workspace() || self.workspaces.find(id).is_none() {
            return false;
        }
        self.workspaces.active = id;
        self.touch(Unsaved::Now);
        true
    }

    pub(super) fn active_workspace(&self) -> Option<&Workspace> {
        self.workspaces.find(self.workspace())
    }

    pub fn pinned_tab(&self) -> Option<Filter> {
        self.active_workspace()?.pinned_tab
    }

    pub fn tab_layout(&self, tab: Filter) -> Layout {
        let chosen = self.active_workspace().and_then(|space| space.layouts.get(&tab));
        chosen.copied().unwrap_or(self.settings.layout)
    }

    pub fn set_tab_layout(&mut self, tab: Filter, layout: Layout) {
        if let Some(space) = self.workspaces.active_mut() {
            space.layouts.insert(tab, layout);
            self.touch(Unsaved::Now);
        }
    }

    pub(super) fn reset_tabs(&mut self) {
        for space in &mut self.workspaces.list {
            space.layouts.clear();
            space.sorts.clear();
            space.expiries.clear();
        }
    }

    pub fn toggle_tab_pin(&mut self, tab: Filter) {
        if tab == Filter::Found {
            return;
        }
        if let Some(space) = self.workspaces.active_mut() {
            space.pinned_tab = (space.pinned_tab != Some(tab)).then_some(tab);
            self.touch(Unsaved::Now);
        }
    }

    pub fn suggested_workspace(&self) -> String {
        let mut number = self.workspaces.list.len() + 1;
        loop {
            let name = fill(tr().workspace_number, number);
            if self.workspaces.available(&name, None) {
                return name;
            }
            number += 1;
        }
    }

    pub fn workspace_name_available(&self, name: &str, except: Option<WorkspaceId>) -> bool {
        self.workspaces.available(&squash(name), except)
    }

    pub fn create_workspace(&mut self, name: &str) -> Option<WorkspaceId> {
        let name = squash(name);
        if !self.workspaces.available(&name, None) {
            return None;
        }
        let id = WorkspaceId(self.workspaces.last.0.checked_add(1)?);
        self.workspaces.last = id;
        let main = self.workspaces.find(WorkspaceId::MAIN);
        let (layouts, sorts) = main.map(|main| (main.layouts.clone(), main.sorts.clone())).unwrap_or_default();
        self.workspaces.list.push(Workspace { id, name, layouts, sorts, ..Workspace::default() });
        self.touch(Unsaved::Now);
        Some(id)
    }

    pub fn rename_workspace(&mut self, id: WorkspaceId, name: &str) -> bool {
        let name = squash(name);
        if !self.workspaces.available(&name, Some(id)) {
            return false;
        }
        let Some(space) = self.workspaces.list.iter_mut().find(|space| space.id == id) else {
            return false;
        };
        if space.name() != name {
            space.name = name;
            self.touch(Unsaved::Now);
        }
        true
    }

    pub fn delete_workspace(&mut self, id: WorkspaceId, removal: WorkspaceRemoval) -> bool {
        if id.is_main() || self.workspaces.find(id).is_none() {
            return false;
        }
        let keys: HashSet<ItemId> = self.items_in(id).iter().map(|item| item.id.clone()).collect();
        match removal {
            WorkspaceRemoval::Move => {
                self.move_items_to(&keys, WorkspaceId::MAIN);
                self.workspaces.list.retain(|space| space.id != id);
                self.attach_watched();
            }
            WorkspaceRemoval::Delete => {
                self.remove(&keys);
                self.workspaces.list.retain(|space| space.id != id);
                self.watched.retain(|folder| folder.workspace() != id);
            }
        }
        if self.workspace() == id {
            self.workspaces.active = WorkspaceId::MAIN;
        }
        for item in &mut self.recycled {
            if item.workspace == id {
                item.workspace = WorkspaceId::MAIN;
            }
        }
        self.touch(Unsaved::Now);
        true
    }

    pub fn move_items_to(&mut self, keys: &HashSet<ItemId>, target: WorkspaceId) -> bool {
        if self.workspaces.find(target).is_none()
            || !self.items.iter().any(|item| keys.contains(&item.id) && item.workspace != target)
        {
            return false;
        }
        let mut effective: HashSet<ItemId> = self
            .items
            .iter()
            .filter(|item| keys.contains(&item.id) && item.workspace != target)
            .map(|item| item.id.clone())
            .collect();
        let attached: Vec<(WorkspaceId, ItemId)> = self
            .items
            .iter()
            .filter(|item| effective.contains(&item.id) && item.note())
            .flat_map(|note| note.attachment_ids().into_iter().map(move |id| (note.workspace, id)))
            .collect();
        for (workspace, id) in attached {
            if self.items.iter().any(|item| item.id == id && item.workspace == workspace && !item.note()) {
                effective.insert(id);
            }
        }
        let cited_by_staying: HashSet<ItemId> = self
            .items
            .iter()
            .filter(|item| item.note() && !effective.contains(&item.id))
            .flat_map(Item::attachment_ids)
            .collect();
        let existing: HashMap<_, _> = self
            .items_in(target)
            .iter()
            .filter(|item| !item.editable())
            .map(|item| (item.path.clone(), item.id.clone()))
            .collect();
        let mut aliases = HashMap::<ItemId, ItemId>::new();
        let mut pinned = HashSet::new();
        let mut shown = HashSet::new();
        let mut dropped = HashSet::new();
        let mut cloned = Vec::new();
        let mut keep_source = HashSet::new();
        for item in self.items.iter().filter(|item| effective.contains(&item.id) && !item.editable()) {
            let shared = cited_by_staying.contains(&item.id);
            let direct = keys.contains(&item.id);
            if let Some(kept) = existing.get(&item.path) {
                if direct && item.pinned {
                    pinned.insert(kept.clone());
                }
                if !item.attached {
                    shown.insert(kept.clone());
                }
                aliases.insert(item.id.clone(), kept.clone());
                if shared {
                    keep_source.insert(item.id.clone());
                } else {
                    dropped.insert(item.id.clone());
                }
            } else if shared {
                let fresh = ItemId::new();
                aliases.insert(item.id.clone(), fresh.clone());
                keep_source.insert(item.id.clone());
                cloned.push(Item {
                    id: fresh,
                    workspace: target,
                    pinned: direct && item.pinned,
                    kept_since: now_secs(),
                    ..item.clone()
                });
            }
        }
        self.items.retain(|item| !dropped.contains(&item.id));
        let (mut moved, mut rest): (Vec<_>, Vec<_>) =
            self.items.drain(..).partition(|item| effective.contains(&item.id) && !keep_source.contains(&item.id));
        for item in &mut rest {
            item.pinned |= pinned.contains(&item.id);
            item.attached &= !shown.contains(&item.id);
        }
        for item in &mut moved {
            item.workspace = target;
            item.kept_since = now_secs();
            if !aliases.is_empty() && item.editable() {
                self.rewrite_mentions(item, &aliases);
            }
        }
        moved.extend(cloned);
        moved.extend(rest);
        self.items = moved;
        self.sort_items();
        self.touch(Unsaved::Now);
        true
    }

    fn rewrite_mentions(&mut self, item: &mut Item, aliases: &HashMap<ItemId, ItemId>) {
        let Some(text) = &mut item.text else { return };
        let updates: Vec<_> = mention::mentions(text)
            .into_iter()
            .filter_map(|found| Some((found.range, mention::token(aliases.get(&found.id)?, found.name))))
            .collect();
        if !updates.is_empty() {
            for (range, token) in updates.into_iter().rev() {
                text.replace_range(range, &token);
            }
            super::items::mark_edited(&self.storage, &mut self.edited, &item.id, &item.path);
        }
    }
}
