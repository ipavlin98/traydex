use super::settings::{Popup, Trigger};
use super::{Page, Shelf};
use crate::actions::natural;
use crate::i18n::{fill, tr};
use crate::input::TextInput;
use crate::search::Query;
use crate::store::{Expiry, Filter, Item, ItemId, Layout, Sort};
use gpui::*;
use std::cmp::Reverse;

pub(super) struct PageSearch {
    input: Entity<TextInput>,
    current: usize,
    revealing: bool,
}

impl PageSearch {
    pub(super) fn new(input: Entity<TextInput>) -> Self {
        Self { input, current: 0, revealing: false }
    }

    pub(super) fn input(&self) -> &Entity<TextInput> {
        &self.input
    }
}

pub(super) struct Tabs {
    chosen: Filter,
    found: bool,
    line: usize,
}

impl Tabs {
    pub(super) fn opening(pinned: Option<Filter>) -> Self {
        Self { chosen: pinned.unwrap_or_default(), found: false, line: 0 }
    }

    pub(super) fn pick(&mut self, filter: Filter) {
        self.found = filter == Filter::Found;
        if !self.found {
            self.chosen = filter;
        }
    }

    pub(super) fn restart_line(&mut self) {
        self.line = self.line.wrapping_add(1);
    }
}

impl Shelf {
    pub fn filter(&self) -> Filter {
        if self.tabs.found && self.catalog.searching() { Filter::Found } else { self.tabs.chosen }
    }

    pub(crate) fn tab_line(&self) -> usize {
        self.tabs.line
    }

    pub(crate) fn shown_tabs(&self) -> impl Iterator<Item = (usize, Filter)> {
        let found = self.catalog.searching().then_some((Filter::ALL.len(), Filter::Found));
        found.into_iter().chain(Filter::ALL.into_iter().enumerate())
    }

    pub fn toggle_tab_pin(&mut self, filter: Filter, cx: &mut Context<Self>) {
        self.store.toggle_tab_pin(filter);
        cx.notify();
    }

    pub fn layout(&self) -> Layout {
        self.store.tab_layout(self.tabs.chosen)
    }

    pub fn toggle_layout(&mut self, cx: &mut Context<Self>) {
        let next = match self.layout() {
            Layout::List => Layout::Grid,
            Layout::Grid => Layout::List,
        };
        self.store.set_tab_layout(self.tabs.chosen, next);
        self.fit(cx);
        self.load_thumbnails(cx);
        self.sync_animations(cx);
        cx.notify();
    }

    pub fn toggle_tab_menu(&mut self, filter: Filter, cx: &mut Context<Self>) {
        if self.menu.dismissed.take() == Some(Trigger::Tab(filter)) {
            return;
        }
        self.menu.popup = Some(Popup::Tab(filter));
        cx.notify();
    }

    pub fn step_tab_sort(&mut self, filter: Filter, next: bool, cx: &mut Context<Self>) {
        self.sort_tab(filter, self.store.tab_sort(filter).step(next), cx);
    }

    pub fn reset_tab_sort(&mut self, filter: Filter, cx: &mut Context<Self>) {
        self.sort_tab(filter, Sort::default(), cx);
    }

    fn sort_tab(&mut self, filter: Filter, sort: Sort, cx: &mut Context<Self>) {
        self.store.set_tab_sort(filter, sort);
        self.load_thumbnails(cx);
        self.sync_animations(cx);
        cx.notify();
    }

    pub fn step_tab_expiry(&mut self, filter: Filter, next: bool, cx: &mut Context<Self>) {
        if let Some(expiry) = self.store.tab_expiry(filter).step(next) {
            self.store.set_tab_expiry(filter, expiry);
            cx.notify();
        }
    }

    pub fn reset_tab_expiry(&mut self, filter: Filter, cx: &mut Context<Self>) {
        self.store.set_tab_expiry(filter, Expiry::default());
        cx.notify();
    }

    pub(super) fn sweep_expired(&mut self, cx: &mut Context<Self>) {
        if self.page() != Page::Shelf || self.menu.tab().is_some() || self.confirming.is_some() {
            return;
        }
        let expired = self.store.expired();
        if expired.is_empty() {
            return;
        }
        log::info!("Removing {} expired card(s)", expired.len());
        self.drop_items(&expired, cx);
        self.show_toast(fill(tr().expired_removed, expired.len()), cx);
    }

    pub(super) fn return_to_pinned_tab(&mut self, cx: &mut Context<Self>) {
        if let Some(pinned) = self.store.pinned_tab()
            && !self.catalog.searching()
        {
            self.set_filter(pinned, cx);
        }
    }

    pub(super) fn search_started(&mut self) {
        self.tabs.pick(Filter::Found);
        self.reveal_tab();
    }

    pub fn found(&self, item: &Item) -> bool {
        self.catalog.found(&item.id)
    }

    pub fn clear_search(&mut self, cx: &mut Context<Self>) {
        if self.search.read(cx).text().is_empty() {
            return;
        }
        self.search.update(cx, |input, cx| input.set_text(String::new(), cx));
        self.catalog.clear_search();
        self.retain_visible_selection();
        self.hover.clear();
        self.scroll_to_start();
        self.reveal_tab();
        self.load_thumbnails(cx);
        self.sync_animations(cx);
        cx.notify();
    }

    pub(crate) fn clear_current_search(&mut self, cx: &mut Context<Self>) {
        if self.page() == Page::Shelf {
            return self.clear_search(cx);
        }
        self.clear_page_search(cx);
    }

    pub(super) fn clear_page_search(&mut self, cx: &mut Context<Self>) {
        self.find.revealing = false;
        self.find.input.update(cx, |input, cx| input.set_text(String::new(), cx));
        cx.notify();
    }

    pub(super) fn page_searched(&mut self, cx: &mut Context<Self>) {
        self.find.current = 0;
        self.find.revealing = !self.find.input.read(cx).text().trim().is_empty();
        cx.notify();
    }

    pub(crate) fn current_hit(&self) -> usize {
        self.find.current
    }

    pub fn step_hit(&mut self, forward: bool, cx: &mut Context<Self>) {
        let count = self.regions.hit_count();
        if count == 0 {
            return;
        }
        let current = self.find.current.min(count - 1);
        self.find.current = if forward { (current + 1) % count } else { (current + count - 1) % count };
        self.find.revealing = true;
        cx.notify();
    }

    pub(crate) fn reveal_after_frame(&self, window: &Window, cx: &mut Context<Self>) {
        let reveal_item = self.page() == Page::Shelf && !self.dropping() && self.hover.reveal.is_some();
        if !self.find.revealing && !reveal_item {
            return;
        }
        let shelf = cx.entity().downgrade();
        window.defer(cx, move |window, cx| {
            let _ = shelf.update(cx, |shelf, cx| shelf.guarded(cx, |shelf, cx| shelf.reveal_current_hit(window, cx)));
        });
    }

    fn reveal_current_hit(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.page() == Page::Shelf
            && !self.dropping()
            && let Some(key) = self.hover.reveal.take()
            && let Some(index) = self.visible_items().iter().position(|item| item.id == key)
        {
            self.reveal_row(index / self.rows.get().columns.max(1));
            cx.notify();
        }
        if !std::mem::take(&mut self.find.revealing) {
            return;
        }
        let Some(hit) = self.regions.hit(self.find.current) else {
            return;
        };
        let scroll = self.scroll(self.page());
        let view = scroll.bounds();
        if hit.top() >= view.top() && hit.bottom() <= view.bottom() {
            return;
        }
        let offset = scroll.offset();
        let centered = window.pixel_snap(offset.y + view.center().y - hit.center().y);
        let target = centered.clamp(-scroll.max_offset().y, px(0.));
        if target != offset.y {
            scroll.set_offset(point(offset.x, target));
            cx.notify();
        }
    }

    pub fn searchable(&self) -> bool {
        self.confirming.is_none()
            && match self.page() {
                Page::Shelf => !self.store.items().is_empty(),
                Page::Settings | Page::Actions => true,
                Page::Edit
                | Page::Preview
                | Page::Share
                | Page::Hashes
                | Page::Qr
                | Page::Rename
                | Page::Media
                | Page::Password => false,
            }
    }

    pub(crate) fn search_input(&self) -> &Entity<TextInput> {
        if self.page() == Page::Shelf { &self.search } else { &self.find.input }
    }

    pub(crate) fn page_query(&self, cx: &App) -> Option<Query> {
        Query::parse(self.find.input.read(cx).text())
    }

    pub fn shows(&self, filter: Filter, item: &Item) -> bool {
        !self.private(item) && filter.matches(item, self.store.settings().separate_notes)
    }

    pub(super) fn visible(&self, item: &Item) -> bool {
        self.shows(self.filter(), item) && self.found(item)
    }

    pub(super) fn retain_visible_selection(&mut self) {
        if !self.selection.is_empty() {
            let visible = self.visible_ids().into_iter().collect::<std::collections::HashSet<_>>();
            self.selection.retain(|id| visible.contains(id));
        }
    }

    pub fn visible_items(&self) -> Vec<&Item> {
        let mut items: Vec<&Item> = self.store.items().iter().filter(|i| self.visible(i)).collect();
        match self.store.tab_sort(self.tabs.chosen) {
            Sort::New => {}
            Sort::Name => {
                items.sort_by(|a, b| b.pinned.cmp(&a.pinned).then_with(|| natural(&a.title, &b.title)));
            }
            Sort::Size => {
                let bytes = |item: &Item| self.catalog.meta(&item.id).and_then(|meta| meta.bytes);
                items.sort_by_key(|item| (!item.pinned, Reverse(bytes(item))));
            }
        }
        items
    }

    pub(super) fn visible_ids(&self) -> Vec<ItemId> {
        self.visible_items().iter().map(|item| item.id.clone()).collect()
    }

    pub(super) fn reveal_tab(&self) {
        if let Some(index) = self.shown_tabs().position(|(_, filter)| filter == self.filter()) {
            self.tab_strip.scroll.scroll_to_item(index);
        }
    }
}
