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
