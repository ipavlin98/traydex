use super::*;
use crate::store::{Expiry, Sort, WorkspaceId};

fn right_click(h: &mut Harness, mark: &str) {
    let at = h.center(mark);
    h.cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    h.cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
    h.settle();
}

fn shown(h: &mut Harness) -> Filter {
    h.read(|shelf| shelf.filter())
}

fn workspace(h: &mut Harness, name: &'static str) -> WorkspaceId {
    h.act(|shelf, window, cx| shelf.name_workspace(None, window, cx));
    h.cx.simulate_input(name);
    h.keys("enter");
    h.read(|shelf| shelf.store.workspace())
}

fn switch(h: &mut Harness, id: WorkspaceId) {
    h.act(|shelf, window, cx| shelf.switch_workspace(id, window, cx));
}

#[gpui::test]
fn the_tab_menu_picks_one_tab_to_open_first(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["a"]));
    right_click(&mut h, "tab-3");
    click(&mut h, "switch:tab-first");
    assert_eq!(h.saved().pinned_tab(), Some(Filter::Text));
    assert_eq!(shown(&mut h), Filter::All, "choosing a tab doesn't open it");
    h.keys("escape");
    assert!(h.cx.debug_bounds("tab-menu").is_none(), "Esc closes the menu only");
    right_click(&mut h, "tab-1");
    click(&mut h, "switch:tab-first");
    assert_eq!(h.saved().pinned_tab(), Some(Filter::Files), "the choice moves to the other tab");
    click(&mut h, "switch:tab-first");
    assert_eq!(h.saved().pinned_tab(), None);
}

#[gpui::test]
fn the_chosen_tab_opens_first_in_its_own_workspace(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["a"]));
    h.act(|shelf, _, cx| shelf.toggle_tab_pin(Filter::Text, cx));
    let work = workspace(&mut h, "Работа");
    assert_eq!(shown(&mut h), Filter::All, "a new workspace has no chosen tab");
    switch(&mut h, WorkspaceId::MAIN);
    assert_eq!(shown(&mut h), Filter::Text);
    switch(&mut h, work);
    assert_eq!(shown(&mut h), Filter::All);
}

#[gpui::test]
fn the_chosen_tab_opens_again_after_the_window_was_hidden(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["a"]));
    h.act(|shelf, _, cx| shelf.set_filter(Filter::Images, cx));
    h.act(|shelf, _, cx| shelf.hide("test", cx));
    h.elapse(Duration::from_secs(1));
    assert_eq!(shown(&mut h), Filter::Images, "without a choice the last tab stays");
    h.act(|shelf, _, cx| shelf.toggle_tab_pin(Filter::Text, cx));
    h.act(|shelf, _, cx| shelf.hide("test", cx));
    h.elapse(Duration::from_secs(1));
    assert_eq!(shown(&mut h), Filter::Text);
}

#[gpui::test]
fn each_tab_keeps_its_own_view_and_new_workspaces_copy_it_from_main(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["a"]));
    let layouts = |h: &Harness| {
        let saved = h.saved();
        [Filter::All, Filter::Images].map(|tab| saved.tab_layout(tab) == Layout::Grid)
    };
    h.act(|shelf, _, cx| shelf.set_filter(Filter::Images, cx));
    h.act(|shelf, _, cx| shelf.toggle_layout(cx));
    assert_eq!(layouts(&h), [false, true]);
    let work = workspace(&mut h, "Работа");
    assert_eq!(layouts(&h), [false, true], "copied from the main workspace");
    h.act(|shelf, _, cx| shelf.toggle_layout(cx));
    assert_eq!(layouts(&h), [true, true]);
    workspace(&mut h, "Дом");
    assert_eq!(layouts(&h), [false, true], "copied from the main workspace, not from the open one");
    switch(&mut h, work);
    assert_eq!(layouts(&h), [true, true]);
}

#[gpui::test]
fn sorting_a_tab_reorders_only_its_cards_and_keeps_pinned_ones_first(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["файл 10", "файл 2 и длинный хвост", "ящик"]));
    let pinned = h.ids().remove(2);
    h.act(|shelf, _, cx| shelf.toggle_stuck(&pinned, cx));
    right_click(&mut h, "tab-0");
    click(&mut h, "tab-sort-next");
    assert_eq!(h.titles(), ["ящик", "файл 2 и длинный хвост", "файл 10"]);
    click(&mut h, "tab-sort-next");
    assert_eq!(h.saved().tab_sort(Filter::All), Sort::Size);
    assert_eq!(h.titles(), ["ящик", "файл 2 и длинный хвост", "файл 10"]);
    h.act(|shelf, _, cx| shelf.set_filter(Filter::Text, cx));
    assert_eq!(h.titles(), ["ящик", "файл 10", "файл 2 и длинный хвост"], "another tab keeps its own order");
}

#[gpui::test]
fn expired_cards_leave_only_after_the_menu_closes_and_undo_keeps_them(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["старая", "свежая"]));
    let old = h.ids().remove(0);
    h.act(|shelf, _, _| shelf.store.age(&old, 2 * 86_400));
    right_click(&mut h, "tab-3");
    click(&mut h, "tab-expiry-next");
    assert_eq!(h.saved().tab_expiry(Filter::Text), Expiry::Day);
    assert!(h.cx.debug_bounds("tab-expiry-due").is_some());
    assert_eq!(h.titles().len(), 2, "nothing is removed while the term is being chosen");
    h.keys("escape");
    assert_eq!(h.titles(), ["свежая"]);
    h.act(|shelf, _, cx| shelf.undo_remove(cx));
    h.act(|shelf, _, cx| shelf.sweep_expired(cx));
    assert_eq!(h.titles().len(), 2, "a card brought back starts a new term");
}

#[gpui::test]
fn stepping_past_a_short_term_removes_nothing(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["старая"]));
    let old = h.ids().remove(0);
    h.act(|shelf, _, _| shelf.store.age(&old, 2 * 86_400));
    right_click(&mut h, "tab-3");
    click(&mut h, "tab-expiry-next");
    click(&mut h, "tab-expiry-next");
    h.keys("escape");
    assert_eq!(h.titles(), ["старая"]);
    right_click(&mut h, "tab-3");
    click(&mut h, "tab-expiry-reset");
    assert_eq!(h.saved().tab_expiry(Filter::Text), Expiry::Never);
    assert!(h.cx.debug_bounds("tab-expiry-reset").is_none(), "nothing to reset at the default");
}
