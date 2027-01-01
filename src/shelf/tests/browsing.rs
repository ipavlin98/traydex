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

#[gpui::test]
fn folder_and_archive_previews_show_cut_names_and_inner_paths(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        let folder = sandbox.folder("docs");
        for name in ["a.txt", "Договор_аренды_2026_подписан_обеими_сторонами.pdf"] {
            std::fs::write(folder.join(name), "x").expect("write");
        }
        let archive = sandbox.join("site.zip");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&archive).expect("archive"));
        for name in ["index.js", "admin/index.js"] {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).expect("entry");
            zip.write_all(b"x").expect("contents");
        }
        zip.finish().expect("zip");
        store.add_paths(vec![folder, archive]);
    });
    narrow(&mut h);
    for (title, reason) in [("docs", "a cut name"), ("site.zip", "a file inside a folder of the archive")] {
        let id = h.id_of(title);
        h.act(|shelf, window, cx| shelf.show_preview(id, window, cx));
        h.refresh();
        let (plain, told) = (h.center("entry:0"), h.center("entry:1"));
        assert!(hint_at(&mut h, plain).is_none(), "{title}: a name shown in full has no tooltip");
        assert!(hint_at(&mut h, told).is_some(), "{title}: {reason} has a tooltip");
    }
}

#[gpui::test]
fn home_end_and_page_keys_move_the_highlight_and_the_list(cx: &mut TestAppContext) {
    for layout in [Layout::List, Layout::Grid] {
        let mut h = open_with(cx, true, move |sandbox, store, fake| {
            store.settings_mut().layout = layout;
            many_notes(80)(sandbox, store, fake);
        });
        narrow(&mut h);
        if h.read(|shelf| shelf.layout()) != layout {
            h.act(|shelf, _, cx| shelf.toggle_layout(cx));
            h.refresh();
        }
        let ids = h.ids();
        let place = |h: &mut Harness| {
            let hovered = h.read(|shelf| shelf.hovered_item()).expect("a highlighted card");
            ids.iter().position(|id| *id == hovered).expect("a card of the list")
        };
        h.keys("end");
        h.refresh();
        assert_eq!(place(&mut h), 79);
        let max = h.read(|shelf| shelf.scroll(Page::Shelf).max_offset().y);
        assert!(offset(&mut h) < px(-300.) && offset(&mut h) >= -max, "the list follows to the last card");
        h.keys("pagedown");
        assert_eq!(place(&mut h), 79, "nothing below the last card");
        h.keys("home");
        h.refresh();
        assert_eq!((place(&mut h), offset(&mut h)), (0, px(0.)));
        h.keys("pagedown");
        h.refresh();
        let paged = place(&mut h);
        let shown = h.cx.debug_bounds("items").expect("list");
        let card = h.center(&format!("item:{}", ids[paged]));
        assert!(paged > 1 && shown.contains(&card), "a page down goes to card {paged}, still in view");
        h.keys("pageup");
        assert_eq!(place(&mut h), 0);
        h.keys("/ pagedown");
        assert_eq!(place(&mut h), paged, "the page keys work from the search box");
    }
}

#[gpui::test]
fn the_open_tab_has_no_hint_over_the_cards(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["a"]));
    let (open, other) = (h.center("tab-0"), h.center("tab-3"));
    assert!(hint_at(&mut h, open).is_none());
    assert!(hint_at(&mut h, other).is_some(), "other tabs still tell about their menu");
    click(&mut h, "tab-3");
    assert!(hint_at(&mut h, other).is_none(), "the hint is gone once the tab is open");
}

#[gpui::test]
fn the_remove_button_mentions_undo_only_when_it_works(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        let kept = store.storage().content().join("kept.txt");
        std::fs::create_dir_all(store.storage().content()).expect("content folder");
        std::fs::write(&kept, "x").expect("kept file");
        store.add_paths(vec![sandbox.file("linked.txt", "x"), kept]);
    });
    let (linked, kept) = (h.id_of("linked.txt"), h.id_of("kept.txt"));
    let height = |h: &mut Harness, id: &ItemId| {
        let row = h.center(&format!("item:{id}"));
        hint_at(h, row);
        let buttons = h.cx.debug_bounds(interned(&format!("item-buttons:{id}"))).expect("buttons");
        hint_at(h, buttons.origin + point(px(12.), px(12.))).expect("tooltip").size.height
    };
    let both = height(&mut h, &linked);
    assert_eq!(height(&mut h, &kept), both, "the Recycle Bin makes removal undoable");
    h.configure(|settings| settings.recycle = false);
    assert_eq!(height(&mut h, &linked), both);
    assert!(height(&mut h, &kept) < both, "a file deleted for good can't be brought back");
}

#[gpui::test]
fn the_last_card_is_reached_with_the_list_scrolled_to_its_very_end(cx: &mut TestAppContext) {
    for layout in [Layout::List, Layout::Grid] {
        let mut h = open_with(cx, true, many_notes(40));
        narrow(&mut h);
        if h.read(|shelf| shelf.layout()) != layout {
            h.act(|shelf, _, cx| shelf.toggle_layout(cx));
            h.refresh();
        }
        for (keys, times) in [("end", 1), ("pagedown", 40), ("down", 40)] {
            h.keys("home");
            h.refresh();
            for _ in 0..times {
                h.keys(keys);
                h.refresh();
            }
            let end = -h.read(|shelf| shelf.scroll(Page::Shelf).max_offset().y);
            assert!(end < px(0.), "the list is long enough to scroll");
            assert_eq!(offset(&mut h), end, "{keys}: nothing is left below the last card to fade it");
        }
    }
}
