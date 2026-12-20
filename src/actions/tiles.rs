use super::{Action, Custom, ENGINES, Kind, Plugin, Presence, Slot, Tool, plugin};
use crate::store::{Storage, Store, WorkspaceId, set_aside};
use crate::system::Services;
use anyhow::Result;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
use std::{fs, io};

pub const MAX_TILES: usize = 36;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TileId(u32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Scan(u64);

pub struct Tile {
    pub id: TileId,
    pub action: Action,
}

#[derive(Default)]
struct TileSet {
    list: Vec<Tile>,
    disabled: Vec<Tile>,
}

impl TileSet {
    fn saved(&self) -> impl Iterator<Item = &Action> {
        self.list.iter().chain(&self.disabled).map(|tile| &tile.action)
    }

    fn remove_plugin(&mut self, id: &str) -> bool {
        let before = self.list.len() + self.disabled.len();
        for tiles in [&mut self.list, &mut self.disabled] {
            tiles.retain(|tile| !matches!(&tile.action.kind, Kind::Custom(custom) if custom.id == id));
        }
        before != self.list.len() + self.disabled.len()
    }
}

pub struct Tiles {
    storage: Storage,
    workspace: WorkspaceId,
    current: TileSet,
    others: BTreeMap<WorkspaceId, TileSet>,
    desktop: Option<(PathBuf, String)>,
    next: u32,
    tools: HashMap<Tool, Presence>,
    plugins: Vec<Arc<Plugin>>,
    scan: u64,
}

impl Tiles {
    pub fn new(storage: Storage) -> Self {
        Self {
            storage,
            workspace: WorkspaceId::MAIN,
            current: TileSet::default(),
            others: BTreeMap::new(),
            desktop: None,
            next: 0,
            tools: HashMap::new(),
            plugins: Vec::new(),
            scan: 0,
        }
    }

    pub fn load(&mut self, services: &dyn Services) -> Result<()> {
        self.workspace = WorkspaceId::MAIN;
        self.current = TileSet::default();
        self.others.clear();
        self.plugins = plugin::scan(&self.storage);
        let actions = load(&self.storage, services)?;
        self.replace(actions, services);
        Ok(())
    }

    pub fn reset(&mut self, services: &dyn Services) -> Result<()> {
        let actions = if self.workspace.is_main() { reset(&self.storage, services)? } else { defaults(services) };
        self.replace(actions, services);
        Ok(())
    }

    pub fn save(&self) -> Result<()> {
        let actions: Vec<Action> = self.main().saved().cloned().collect();
        save(&self.storage, &actions)
    }

    fn main(&self) -> &TileSet {
        self.others.get(&WorkspaceId::MAIN).unwrap_or(&self.current)
    }

    fn read_workspaces(&self, store: &Store) -> Result<BTreeMap<WorkspaceId, Vec<Action>>> {
        let Some(data) = store.workspace_actions() else {
            return Ok(BTreeMap::new());
        };
        serde_json::from_slice(data).map_err(|error| {
            let path = self.storage.workspace_actions();
            if let Err(backup) = set_aside(&path) {
                log::error!("Couldn't set the workspace tiles aside: {backup:#}");
            }
            anyhow::anyhow!("{} · {error}", path.display())
        })
    }

    pub fn load_workspaces(&mut self, store: &Store, services: &dyn Services) -> Result<()> {
        let main = self.load(services);
        if store.workspaces().len() == 1 {
            return main;
        }
        let mut saved = self.read_workspaces(store);
        for space in store.workspaces().iter().filter(|space| !space.id().is_main()) {
            let actions = saved.as_mut().ok().and_then(|sets| sets.remove(&space.id()));
            self.add_workspace(space.id(), actions);
        }
        self.switch_workspace(store.workspace());
        main.and(saved.map(|_| ()))
    }

    pub fn save_workspaces(&self, store: &mut Store) -> Result<()> {
        let sets: BTreeMap<_, _> = self
            .others
            .iter()
            .chain([(&self.workspace, &self.current)])
            .filter(|(id, _)| !id.is_main())
            .map(|(id, set)| (*id, set.saved().collect::<Vec<_>>()))
            .collect();
        store.stage_workspace_actions(serde_json::to_vec_pretty(&sets)?);
        Ok(())
    }

    pub fn add_workspace(&mut self, id: WorkspaceId, actions: Option<Vec<Action>>) {
        let mut actions = actions.unwrap_or_else(|| self.main().list.iter().map(|tile| tile.action.clone()).collect());
        if !actions.iter().any(Action::cancels) {
            actions.push(Action::new(Kind::Cancel));
        }
        let set = self.build_set(actions);
        self.others.insert(id, set);
    }

    pub fn switch_workspace(&mut self, id: WorkspaceId) {
        if let Some(next) = self.others.remove(&id) {
            self.others.insert(self.workspace, std::mem::replace(&mut self.current, next));
            self.workspace = id;
        }
    }

    pub fn delete_workspace(&mut self, id: WorkspaceId) {
        if id == self.workspace {
            self.switch_workspace(WorkspaceId::MAIN);
        }
        self.others.remove(&id);
    }

    fn replace(&mut self, actions: Vec<Action>, services: &dyn Services) {
        self.desktop = services.desktop_folder().map(|path| {
            let name = services.display_name(&path);
            (path, name)
        });
        self.current = self.build_set(actions);
    }

    fn build_set(&mut self, actions: Vec<Action>) -> TileSet {
        let mut set = TileSet::default();
        for action in actions {
            let tile = self.tile(action);
            if tile.action.disabled && !tile.action.cancels() {
                if tile.action.customized(self.desktop.as_ref()) {
                    set.disabled.push(tile);
                }
            } else {
                set.list.push(tile);
            }
        }
        set
    }

    fn tile(&mut self, mut action: Action) -> Tile {
        if let Kind::Custom(custom) = &mut action.kind {
            custom.attach(&self.plugins);
        }
        action.migrate_output();
        let id = TileId(self.next);
        self.next += 1;
        Tile { id, action }
    }

    pub fn iter(&self) -> impl Iterator<Item = &Tile> {
        self.current.list.iter()
    }

    pub fn disabled(&self) -> &[Tile] {
        &self.current.disabled
    }

    pub fn actions(&self) -> impl Iterator<Item = &Tile> {
        self.current.list.iter().filter(|tile| !tile.action.cancels())
    }

    pub fn len(&self) -> usize {
        self.actions().count()
    }

    pub fn is_empty(&self) -> bool {
        self.actions().next().is_none()
    }

    pub fn get(&self, id: TileId) -> Option<&Action> {
        self.current.list.iter().find(|tile| tile.id == id).map(|tile| &tile.action)
    }

    pub fn get_mut(&mut self, id: TileId) -> Option<&mut Action> {
        self.current.list.iter_mut().find(|tile| tile.id == id).map(|tile| &mut tile.action)
    }

    pub fn position(&self, id: TileId) -> Option<usize> {
        self.current.list.iter().position(|tile| tile.id == id)
    }

    pub fn find(&self, slot: &Slot) -> Option<TileId> {
        self.find_in(self.workspace, slot)
    }

    pub fn find_in(&self, workspace: WorkspaceId, slot: &Slot) -> Option<TileId> {
        let set = if workspace == self.workspace { &self.current } else { self.others.get(&workspace)? };
        set.list.iter().find(|tile| tile.action.slot() == *slot).map(|tile| tile.id)
    }

    pub fn taken(&self, slot: &Slot, except: Option<TileId>) -> bool {
        self.current.list.iter().any(|tile| Some(tile.id) != except && tile.action.slot() == *slot)
    }

    pub fn full(&self) -> bool {
        self.len() >= MAX_TILES
    }

    pub fn plugin_tiles<'a>(&'a self, id: &'a str) -> impl Iterator<Item = (TileId, &'a Custom)> {
        self.current.list.iter().filter_map(move |tile| {
            let Kind::Custom(custom) = &tile.action.kind else { return None };
            (custom.id == id).then_some((tile.id, custom))
        })
    }

    pub fn existing(&self, action: &Action) -> Option<TileId> {
        if let Kind::Custom(custom) = &action.kind {
            if custom.plugin().is_some_and(Plugin::multiple_instances) {
                return None;
            }
            return self.plugin_tiles(&custom.id).next().map(|(id, _)| id);
        }
        self.find(&action.slot())
    }

    pub fn remove_plugin_tiles(&mut self, id: &str) -> bool {
        let mut removed = self.current.remove_plugin(id);
        for set in self.others.values_mut() {
            removed |= set.remove_plugin(id);
        }
        removed
    }

    pub fn add_plugin_tiles(&mut self, workspace: WorkspaceId, plugins: &[Arc<Plugin>]) -> bool {
        if !self.others.contains_key(&workspace) {
            return false;
        }
        let current = self.workspace;
        self.switch_workspace(workspace);
        let before = self.len();
        for plugin in plugins.iter().filter(|plugin| plugins.len() == 1 || plugin.multiple_instances()) {
            self.add(Action::new(Kind::Custom(Custom::new(plugin.clone()))));
        }
        let changed = self.len() != before;
        self.switch_workspace(current);
        changed
    }

    pub fn add(&mut self, mut action: Action) -> Option<TileId> {
        if self.full() || self.existing(&action).is_some() {
            return None;
        }
        if let Kind::Custom(custom) = &mut action.kind {
            if !custom.plugin().is_some_and(Plugin::multiple_instances)
                && let Some(index) = self
                    .current
                    .disabled
                    .iter()
                    .rposition(|tile| matches!(&tile.action.kind, Kind::Custom(other) if other.id == custom.id))
            {
                return Some(self.enable(index));
            }
            let used: Vec<_> = self
                .current
                .list
                .iter()
                .chain(&self.current.disabled)
                .filter_map(|tile| {
                    let Kind::Custom(other) = &tile.action.kind else { return None };
                    (other.id == custom.id).then_some(other.instance)
                })
                .collect();
            custom.instance =
                if used.contains(&None) { Some((2..).find(|n| !used.contains(&Some(*n)))?) } else { None };
        }
        let slot = action.slot();
        if !matches!(slot, Slot::Upload(_))
            && let Some(index) = self.current.disabled.iter().rposition(|tile| tile.action.slot() == slot)
        {
            return Some(self.enable(index));
        }
        Some(self.append(action))
    }

    pub fn restore(&mut self, id: TileId) -> Option<TileId> {
        let index = self.current.disabled.iter().position(|tile| tile.id == id)?;
        if self.full() || self.taken(&self.current.disabled.get(index)?.action.slot(), None) {
            return None;
        }
        Some(self.enable(index))
    }

    fn enable(&mut self, index: usize) -> TileId {
        let mut action = self.current.disabled.remove(index).action;
        action.disabled = false;
        self.append(action)
    }

    fn append(&mut self, action: Action) -> TileId {
        let cancel_last = self.current.list.last().is_some_and(|tile| tile.action.cancels());
        let tile = self.tile(action);
        let id = tile.id;
        self.current.list.push(tile);
        if cancel_last && let Some(before) = self.current.list.len().checked_sub(2) {
            self.current.list.swap(before, before + 1);
        }
        id
    }

    pub fn move_to(&mut self, id: TileId, target: TileId) -> bool {
        let (Some(from), Some(to)) = (self.position(id), self.position(target)) else {
            return false;
        };
        if from == to {
            return false;
        }
        let tile = self.current.list.remove(from);
        self.current.list.insert(to, tile);
        true
    }

    pub fn remove(&mut self, id: TileId) -> Option<Slot> {
        let index = self.current.list.iter().position(|tile| tile.id == id && !tile.action.cancels())?;
        let mut tile = self.current.list.remove(index);
        let slot = tile.action.slot();
        if tile.action.customized(self.desktop.as_ref()) {
            tile.action.disabled = true;
            self.current.disabled.push(tile);
        }
        Some(slot)
    }

    pub fn forget(&mut self, id: TileId) -> bool {
        let Some(index) = self.current.disabled.iter().position(|tile| tile.id == id) else {
            return false;
        };
        self.current.disabled.remove(index);
        true
    }

    pub fn detect_tools(storage: &Storage, services: &dyn Services) -> HashMap<Tool, Presence> {
        Tool::ALL.into_iter().map(|tool| (tool, tool.presence(storage, services))).collect()
    }

    pub fn begin_scan(&mut self) -> Scan {
        self.scan += 1;
        Scan(self.scan)
    }

    pub fn finish_scan(&mut self, scan: Scan, tools: HashMap<Tool, Presence>, plugins: Vec<Arc<Plugin>>) -> bool {
        if scan != Scan(self.scan) {
            return false;
        }
        self.tools = tools;
        self.set_plugins(plugins);
        true
    }

    pub fn plugins(&self) -> &[Arc<Plugin>] {
        &self.plugins
    }

    pub fn set_plugins(&mut self, plugins: Vec<Arc<Plugin>>) {
        self.scan += 1;
        self.plugins = plugins;
        for set in self.others.values_mut().chain([&mut self.current]) {
            for tile in set.list.iter_mut().chain(&mut set.disabled) {
                if let Kind::Custom(custom) = &mut tile.action.kind {
                    custom.attach(&self.plugins);
                }
            }
        }
    }

    pub fn presence(&self, tool: Tool) -> Presence {
        self.tools.get(&tool).copied().unwrap_or(Presence::Missing)
    }

    pub fn ready(&self, action: &Action) -> bool {
        action.ready() && action.tools().iter().all(|tool| self.presence(*tool).ready())
    }
}

fn location(storage: &Storage) -> PathBuf {
    storage.root().join("actions.json")
}

pub(super) fn load(storage: &Storage, system: &dyn Services) -> Result<Vec<Action>> {
    let path = location(storage);
    let data = match fs::read(&path) {
        Ok(data) => data,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let actions = defaults(system);
            if let Err(error) = save(storage, &actions) {
                log::warn!("Couldn't save the default tiles: {error:#}");
            }
            return Ok(actions);
        }
        Err(error) => return Err(error.into()),
    };
    let mut actions: Vec<Action> = serde_json::from_slice(&data).map_err(|error| {
        if let Err(backup) = fs::copy(&path, storage.root().join("actions.broken.json")) {
            log::error!("Couldn't back up the broken tiles: {backup}");
        }
        anyhow::Error::from(error)
    })?;
    let count = actions.len();
    let mut seen = Vec::new();
    actions.retain(|action| {
        if action.disabled {
            return true;
        }
        let slot = action.slot();
        let fresh = !seen.contains(&slot);
        seen.push(slot);
        fresh
    });
    if actions.len() < count {
        log::info!("Removed {} duplicate tiles", count - actions.len());
        save(storage, &actions)?;
    }
    if !actions.iter().any(Action::cancels) {
        actions.push(Action::new(Kind::Cancel));
    }
    Ok(actions)
}

pub(super) fn save(storage: &Storage, actions: &[Action]) -> Result<()> {
    let temp = storage.root().join("actions.tmp");
    fs::write(&temp, serde_json::to_vec_pretty(actions)?)?;
    fs::rename(temp, location(storage))?;
    Ok(())
}

fn defaults(system: &dyn Services) -> Vec<Action> {
    let desktop = system
        .desktop_folder()
        .map(|folder| Action { name: system.display_name(&folder), ..Action::new(Kind::Copy { folder }) });
    desktop
        .into_iter()
        .chain([
            Action::new(Kind::Zip),
            Action::new(Kind::Png),
            Action::new(Kind::Search { url: ENGINES[0].into() }),
            Action::new(Kind::Cancel),
        ])
        .collect()
}

pub(super) fn reset(storage: &Storage, system: &dyn Services) -> Result<Vec<Action>> {
    let actions = defaults(system);
    save(storage, &actions)?;
    Ok(actions)
}
