use super::*;
use gpui::Bounds;
use std::io::Write;

fn offset(h: &mut Harness) -> Pixels {
    h.read(|shelf| shelf.scroll(Page::Shelf).offset().y)
}

fn scroll_down(h: &mut Harness) {
    h.act(|shelf, _, _| shelf.scroll(Page::Shelf).set_offset(point(px(0.), px(-900.))));
    h.refresh();
    assert_eq!(offset(h), px(-900.), "the list is long enough to scroll");
}

fn hint_at(h: &mut Harness, at: Point<Pixels>) -> Option<Bounds<Pixels>> {
    h.cx.simulate_mouse_move(at, None, Modifiers::default());
    h.elapse(Duration::from_millis(600));
    h.refresh();
    h.cx.debug_bounds("hint")
}

fn narrow(h: &mut Harness) {
    let window = h.read(|shelf| shelf.window);
    h.cx.simulate_window_resize(window, size(px(540.), px(540.)));
    h.settle();
    h.refresh();
}

#[gpui::test]
fn another_tab_and_another_query_start_from_the_top(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, many_notes(80));
    scroll_down(&mut h);
    click(&mut h, "tab-3");
    assert_eq!(offset(&mut h), px(0.), "another tab");
    scroll_down(&mut h);
    click(&mut h, "tab-3");
    assert_eq!(offset(&mut h), px(-900.), "the open tab keeps its place");
    h.keys("/");
    h.cx.simulate_input("заметка");
    h.settle();
    assert_eq!(offset(&mut h), px(0.), "search results");
    scroll_down(&mut h);
    h.keys("escape");
    assert_eq!(offset(&mut h), px(0.), "the list after the search");
}

#[gpui::test]
fn escape_in_the_found_list_clears_the_search_before_hiding(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["alpha", "beta"]));
    h.keys("/");
    h.cx.simulate_input("alpha");
    h.settle();
    h.keys("tab x");
    assert_eq!(h.selected(), ["alpha"]);
    h.keys("escape");
    assert!(h.selected().is_empty());
    assert_eq!(h.titles(), ["alpha"], "the first Esc clears only the selection");
    h.keys("escape");
    assert_eq!(h.titles(), ["alpha", "beta"]);
    assert!(h.fake.state().visible);
    h.keys("escape");
    assert!(!h.fake.state().visible);
}

#[gpui::test]
fn copying_the_whole_list_skips_missing_files_and_says_it_worked(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        store.add_paths(["a.txt", "b.txt", "gone.txt"].map(|name| sandbox.file(name, name)).into());
        std::fs::remove_file(sandbox.join("gone.txt")).expect("remove");
    });
    let (a, b, gone) = (h.id_of("a.txt"), h.id_of("b.txt"), h.id_of("gone.txt"));
    h.keys("ctrl-c");
    assert_eq!(h.fake.calls().last(), Some(&Call::Copy(vec![a.clone(), b.clone()])));
    assert_eq!(h.toast().as_deref(), Some(tr().copied));
    h.act(|shelf, _, cx| {
        shelf.dismiss_notice(super::super::Notice::Toast, cx);
        shelf.toggle(&a, cx);
        shelf.toggle(&gone, cx);
    });
    h.keys("ctrl-c");
    assert_eq!(h.fake.calls().last(), Some(&Call::Copy(vec![a.clone(), gone.clone()])), "a chosen card is not dropped");
    assert!(h.toast().is_none(), "the button of the selection bar shows the check itself");
    h.act(|shelf, _, cx| {
        shelf.clear_selection(cx);
        shelf.remove(&a, cx);
        shelf.remove(&b, cx);
    });
    h.keys("ctrl-c");
    assert_eq!(h.fake.calls().last(), Some(&Call::Copy(vec![gone])), "with nothing else left the error is shown");
}

#[gpui::test]
fn a_missing_card_tells_where_its_file_was(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        store.add_paths(["gone.txt", "here.txt"].map(|name| sandbox.file(name, name)).into());
        std::fs::remove_file(sandbox.join("gone.txt")).expect("remove");
    });
    h.cx.simulate_resize(size(px(1600.), px(540.)));
    h.refresh();
    let (gone, here) = (h.id_of("gone.txt"), h.id_of("here.txt"));
    let at = h.center(&format!("item-detail:{here}"));
    assert!(hint_at(&mut h, at).is_none(), "the folder of an existing file is already visible");
    let at = h.center(&format!("item-detail:{gone}"));
    assert!(hint_at(&mut h, at).is_some(), "the former path of a missing file is in the tooltip");
}
