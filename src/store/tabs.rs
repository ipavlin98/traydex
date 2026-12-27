use super::{Filter, Item, ItemId, Store, Unsaved, now_secs};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

const DAY: u64 = 86_400;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Serialize, Deserialize)]
pub enum Sort {
    #[default]
    New,
    Name,
    Size,
}

impl Sort {
    pub const ALL: [Sort; 3] = [Sort::New, Sort::Name, Sort::Size];

    pub fn step(self, next: bool) -> Self {
        match (self, next) {
            (Sort::New, true) | (Sort::Size, false) => Sort::Name,
            (Sort::Name, true) | (Sort::New, false) => Sort::Size,
            (Sort::Size, true) | (Sort::Name, false) => Sort::New,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Serialize, Deserialize)]
pub enum Expiry {
    #[default]
    Never,
    Day,
    Week,
    Month,
}

impl Expiry {
    pub const ALL: [Expiry; 4] = [Expiry::Never, Expiry::Day, Expiry::Week, Expiry::Month];

    pub fn step(self, next: bool) -> Option<Self> {
        match (self, next) {
            (Expiry::Never, true) | (Expiry::Week, false) => Some(Expiry::Day),
            (Expiry::Day, true) | (Expiry::Month, false) => Some(Expiry::Week),
            (Expiry::Week, true) => Some(Expiry::Month),
            (Expiry::Day, false) => Some(Expiry::Never),
            (Expiry::Never, false) | (Expiry::Month, true) => None,
        }
    }

    fn seconds(self) -> Option<u64> {
        match self {
            Expiry::Never => None,
            Expiry::Day => Some(DAY),
            Expiry::Week => Some(7 * DAY),
            Expiry::Month => Some(30 * DAY),
        }
    }
}

impl Store {
    pub fn tab_sort(&self, tab: Filter) -> Sort {
        self.active_workspace().and_then(|space| space.sorts.get(&tab)).copied().unwrap_or_default()
    }

    pub fn set_tab_sort(&mut self, tab: Filter, sort: Sort) {
        if let Some(space) = self.workspaces.active_mut() {
            space.sorts.insert(tab, sort);
            self.touch(Unsaved::Now);
        }
    }

    pub fn tab_expiry(&self, tab: Filter) -> Expiry {
        self.active_workspace().and_then(|space| space.expiries.get(&tab)).copied().unwrap_or_default()
    }

    pub fn set_tab_expiry(&mut self, tab: Filter, expiry: Expiry) {
        if tab == Filter::Notes || tab == Filter::Found {
            return;
        }
        if let Some(space) = self.workspaces.active_mut() {
            space.expiries.insert(tab, expiry);
            self.touch(Unsaved::Now);
        }
    }

    pub fn expired(&self) -> HashSet<ItemId> {
        let limits: Vec<(Filter, u64)> = Filter::ALL
            .into_iter()
            .filter_map(|tab| Some((tab, self.tab_expiry(tab).seconds()?)))
            .collect();
        if limits.is_empty() {
            return HashSet::new();
        }
        let now = now_secs();
        let cited: HashSet<ItemId> =
            self.items.iter().filter(|item| item.note()).flat_map(Item::attachment_ids).collect();
        self.items()
            .iter()
            .filter(|item| !item.pinned && !item.note() && !item.attached && !cited.contains(&item.id))
            .filter(|item| self.settings.recycle || !item.only_in_storage())
            .filter(|item| {
                let age = now.saturating_sub(item.kept_since);
                limits.iter().any(|(tab, limit)| tab.matches(item, true) && age >= *limit)
            })
            .map(|item| item.id.clone())
            .collect()
    }

    #[cfg(test)]
    pub fn age(&mut self, key: &ItemId, seconds: u64) {
        for item in self.items.iter_mut().filter(|item| item.id == *key) {
            item.kept_since = now_secs() - seconds;
        }
    }
}
