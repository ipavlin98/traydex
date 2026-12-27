use super::*;
use crate::system::DragEnd;
use gpui::ScaledPixels;
use std::collections::HashSet;

#[gpui::test]
fn escape_unwinds_one_layer_at_a_time(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["a", "b"]));
    h.act(|shelf, window, cx| {
        let first = shelf.store.items()[0].id.clone();
        shelf.toggle(&first, cx);
        shelf.add_or_edit(Action::new(actions::Kind::Zip), None, window, cx);
        shelf.ask_clear(cx);
        shelf.toggle_menu(Dropdown::Language, cx);
    });
    let page = |h: &mut Harness| {
        h.read(|shelf| (shelf.page(), shelf.confirming.clone(), shelf.menu.open() == Some(Dropdown::Language)))
    };
    assert!(matches!(page(&mut h), (Page::Edit, Some(Confirm::Clear(_)), true)));
    h.keys("escape");
    assert!(matches!(page(&mut h), (Page::Edit, Some(Confirm::Clear(_)), false)));
    h.keys("escape");
    assert!(page(&mut h) == (Page::Edit, None, false));
    h.keys("escape");
    assert!(page(&mut h) == (Page::Actions, None, false));
    h.keys("escape");
    assert!(page(&mut h) == (Page::Shelf, None, false));
    assert_eq!(h.selected(), ["a"]);
    h.keys("escape");
    assert!(h.selected().is_empty());
    assert!(h.fake.state().visible);
    h.keys("escape");
    assert!(!h.fake.state().visible);
    assert_eq!(h.titles(), ["a", "b"]);
}

#[gpui::test]
fn clearing_needs_confirmation(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["a", "b"]));
    h.keys("ctrl-delete");
    assert!(h.read(|shelf| matches!(&shelf.confirming, Some(Confirm::Clear(keys)) if keys.len() == 2)));
    assert_eq!(h.titles().len(), 2);
    h.keys("enter");
    assert!(h.titles().is_empty());
    assert!(h.saved().items().is_empty());
    assert!(h.read(|shelf| shelf.confirming.is_none()));
    h.keys("ctrl-delete");
    assert!(h.read(|shelf| shelf.confirming.is_none()));
}

#[gpui::test]
fn clear_prompt_shows_a_tooltip_only_when_truncated(cx: &mut TestAppContext) {
    let _language = language(Language::Russian);
    let mut h = open_with(cx, true, |sandbox, store, _| {
        store.add_paths(vec![sandbox.file("report.pdf", "x")]);
    });
    let window = h.read(|shelf| shelf.window);
    h.keys("ctrl-delete");
    for (width, clipped) in [(900., false), (NARROW_SIZE.0, true)] {
        h.cx.simulate_window_resize(window, size(px(width), px(540.)));
        h.refresh();
        let center = h.center("confirm-question");
        h.cx.simulate_mouse_move(center, None, Modifiers::default());
        h.elapse(Duration::from_millis(600));
        h.refresh();
        assert_eq!(h.cx.debug_bounds("hint").is_some(), clipped, "window width {width}");
    }
}

#[gpui::test]
fn p_pins_the_hovered_item_on_top_and_clearing_keeps_it(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["a", "b", "c"]));
    h.keys("down down down p");
    assert_eq!(h.titles(), ["c", "a", "b"]);
    assert!(h.saved().items()[0].pinned);
    h.keys("ctrl-delete enter");
    assert_eq!(h.titles(), ["c"]);
    assert_eq!(h.saved().items().len(), 1);
    h.keys("down p");
    assert!(!h.saved().items()[0].pinned);
}

#[gpui::test]
fn grid_cards_keep_their_size_when_items_are_removed(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |_, store, _| {
        store.settings_mut().layout = Layout::Grid;
        for text in ["a", "b", "c", "d"] {
            store.add_text(text.into()).expect("text");
        }
    });
    let (width, height) = store::DEFAULT_SIZE;
    h.cx.simulate_resize(size(px(width), px(height)));
    h.render();
    assert_eq!(h.read(|shelf| shelf.rows.get().columns), 3);
    h.cx.simulate_resize(size(px(660.), px(height)));
    h.render();
    assert_eq!(h.read(|shelf| shelf.rows.get().columns), 3);
    let ids = h.ids();
    let mark = interned(&format!("item:{}", ids[0]));
    let full = h.cx.debug_bounds(mark).expect("card bounds");
    let pitch = h.read(|shelf| shelf.rows.get().pitch);

    h.act(|shelf, _, cx| shelf.remove(&ids[3], cx));
    h.act(|shelf, _, cx| shelf.remove(&ids[2], cx));
    h.render();
    assert_eq!(h.cx.debug_bounds(mark), Some(full), "removing cards keeps the remaining ones the same size and place");
    assert_eq!(h.read(|shelf| shelf.rows.get().pitch), pitch);

    h.act(|shelf, _, cx| shelf.remove(&ids[1], cx));
    h.render();
    assert_eq!(h.cx.debug_bounds(mark), Some(full), "removing down to one card keeps its size and place");
}

#[gpui::test]
fn selection_supports_toggle_ranges_and_select_all(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["a", "b", "c", "d"]));
    let ids = h.ids();
    let shift = Modifiers { shift: true, ..Default::default() };
    h.act(|shelf, _, cx| shelf.select(&ids[1], shift, cx));
    assert_eq!(h.selected(), ["b"]);
    h.act(|shelf, _, cx| shelf.select(&ids[3], shift, cx));
    assert_eq!(h.selected(), ["b", "c", "d"]);
    h.act(|shelf, _, cx| shelf.select(&ids[0], shift, cx));
    assert_eq!(h.selected(), ["a", "b", "c", "d"]);
    h.act(|shelf, _, cx| shelf.select(&ids[2], Modifiers::default(), cx));
    assert_eq!(h.selected(), ["a", "b", "d"]);
    h.act(|shelf, _, _| shelf.selection.clear());
    h.keys("ctrl-a");
    assert_eq!(h.selected(), ["a", "b", "c", "d"]);
}

#[gpui::test]
fn ctrl_click_and_middle_click_reveal_an_item_instead_of_selecting(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["a", "b"]));
    let ids = h.ids();
    h.fake.take_calls();
    let control = Modifiers { control: true, ..Default::default() };
    h.act(|shelf, _, cx| shelf.select(&ids[1], control, cx));
    assert_eq!(h.fake.take_calls(), [Call::Reveal(ids[1].clone())]);
    assert!(h.selected().is_empty());
    let position = h.center(&format!("item:{}", ids[1]));
    h.cx.simulate_mouse_down(position, MouseButton::Middle, Modifiers::default());
    h.cx.simulate_mouse_up(position, MouseButton::Middle, Modifiers::default());
    h.settle();
    assert_eq!(h.fake.take_calls(), [Call::Reveal(ids[1].clone())]);
    assert!(h.selected().is_empty());
}

#[gpui::test]
fn filters_limit_visible_items_and_reset_selection(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        store.add_paths(vec![sandbox.file("doc.txt", "x"), sandbox.file("pic.png", png(2, 2)), sandbox.folder("dir")]);
        store.add_text("https://example.com".into()).expect("link");
        store.add_text("note".into()).expect("note");
    });
    h.keys("ctrl-a");
    assert_eq!(h.selected().len(), 5);
    h.act(|shelf, _, cx| shelf.set_filter(Filter::Files, cx));
    assert!(h.selected().is_empty());
    assert_eq!(h.titles(), ["doc.txt", "dir"]);
    h.act(|shelf, _, cx| shelf.set_filter(Filter::Images, cx));
    assert_eq!(h.titles(), ["pic.png"]);
    h.act(|shelf, _, cx| shelf.set_filter(Filter::Text, cx));
    assert_eq!(h.titles(), ["note", "https://example.com"]);
    h.keys("ctrl-a");
    assert_eq!(h.selected(), ["https://example.com", "note"]);
    h.act(|shelf, _, cx| shelf.set_filter(Filter::Text, cx));
    assert_eq!(h.selected().len(), 2);
    let ids = h.ids();
    let shift = Modifiers { shift: true, ..Default::default() };
    h.act(|shelf, _, cx| {
        shelf.selection.clear();
        shelf.select(&ids[0], Modifiers::default(), cx);
        shelf.select(&ids[0], Modifiers::default(), cx);
        shelf.select(&ids[1], shift, cx);
    });
    assert_eq!(h.selected(), ["https://example.com", "note"]);
}

#[gpui::test]
fn search_filters_items_by_word_fragment_and_typo(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["hello world", "Договор аренды", "В пути"]));
    h.keys("ctrl-a");
    h.keys("/");
    assert!(h.searching());
    h.cx.simulate_input("в");
    h.settle();
    assert_eq!(h.titles(), ["В пути"]);
    assert!(h.selected().is_empty());
    h.keys("escape");
    assert_eq!(h.titles().len(), 3);
    h.cx.simulate_input("овор");
    h.settle();
    assert_eq!(h.titles(), ["Договор аренды"]);
    h.keys("escape");
    h.cx.simulate_input("helo");
    h.settle();
    assert_eq!(h.titles(), ["hello world"]);
    h.keys("escape escape");
    assert!(!h.searching());
    assert!(h.fake.state().visible);
}

fn every_kind(sandbox: &Sandbox, store: &mut Store, _: &Fake) {
    store.add_paths(vec![sandbox.file("бюджет.txt", "x"), sandbox.file("схема.png", png(2, 2))]);
    store.add_text("список дел".into()).expect("text");
    let key = store.add_note();
    store.edit_text(&key, "бюджет на год");
}

fn search_tab_shown(h: &mut Harness) -> bool {
    h.read(|shelf| shelf.shown_tabs().any(|(_, filter)| filter == Filter::Found))
}

#[gpui::test]
fn search_opens_a_search_tab_with_every_match_and_closes_it_when_cleared(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, every_kind);
    h.act(|shelf, _, cx| shelf.set_filter(Filter::Images, cx));
    assert!(!search_tab_shown(&mut h));
    h.keys("/");
    h.cx.simulate_input("бюджет");
    h.settle();
    assert!(search_tab_shown(&mut h));
    assert!(h.read(|shelf| shelf.filter()) == Filter::Found);
    assert_eq!(h.sorted_titles(), ["бюджет на год", "бюджет.txt"]);
    h.keys("escape");
    assert!(!search_tab_shown(&mut h));
    assert!(h.read(|shelf| shelf.filter()) == Filter::Images);
    assert_eq!(h.titles(), ["схема.png"]);
}

#[gpui::test]
fn a_tab_picked_during_search_stays_until_the_next_search(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, every_kind);
    h.keys("/");
    h.cx.simulate_input("бюджет");
    h.settle();
    h.act(|shelf, _, cx| shelf.set_filter(Filter::Notes, cx));
    h.cx.simulate_input(" на");
    h.settle();
    assert!(h.read(|shelf| shelf.filter()) == Filter::Notes);
    assert_eq!(h.titles(), ["бюджет на год"]);
    h.keys("escape");
    assert!(h.read(|shelf| shelf.filter()) == Filter::Notes);
    h.cx.simulate_input("список");
    h.settle();
    assert!(h.read(|shelf| shelf.filter()) == Filter::Found);
    assert_eq!(h.titles(), ["список дел"]);
}

fn tab_buttons(h: &mut Harness) -> (bool, bool) {
    (h.cx.debug_bounds("tabs-start").is_some(), h.cx.debug_bounds("tabs-end").is_some())
}

fn page_tabs(h: &mut Harness, button: &'static str) {
    let mut clicks = 0;
    while h.cx.debug_bounds(button).is_some() {
        clicks += 1;
        assert!(clicks <= Filter::ALL.len(), "{button} keeps the tabs moving");
        click(h, button);
        h.render();
    }
}

fn underline(h: &mut Harness) -> (ScaledPixels, ScaledPixels) {
    let theme = h.read(|shelf| shelf.theme());
    h.refresh();
    let tabs = h.cx.debug_bounds("tabs").expect("tab strip");
    h.cx.update(|window, _| {
        let quads = window.painted_quads();
        let rail = quads
            .iter()
            .find(|q| {
                q.background == theme.border.into() && q.bounds.bottom() == tabs.bottom().scale(window.scale_factor())
            })
            .expect("rule below the tabs");
        let line = quads
            .iter()
            .find(|q| q.background == theme.text.into() && q.bounds.top() == rail.bounds.top())
            .expect("active tab underline on the rule");
        assert_eq!(line.bounds.bottom(), rail.bounds.bottom());
        (line.bounds.left(), line.bounds.right())
    })
}

fn tab_edges(h: &mut Harness, mark: &'static str) -> (ScaledPixels, ScaledPixels) {
    let tab = h.cx.debug_bounds(mark).expect(mark);
    let scale = h.cx.update(|window, _| window.scale_factor());
    (tab.left().scale(scale), tab.right().scale(scale))
}

#[gpui::test]
fn tab_underline_stands_at_the_opening_tab_when_the_window_is_shown_again(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, every_kind);
    h.cx.simulate_resize(size(px(1200.), px(NARROW_SIZE.1)));
    h.act(|shelf, _, cx| shelf.toggle_tab_pin(Filter::Text, cx));
    let first = tab_edges(&mut h, "tab-0");
    let text = tab_edges(&mut h, "tab-3");
    assert_eq!(underline(&mut h), first);
    h.act(|shelf, _, cx| shelf.hide("test", cx));
    h.send(Event::Toggle);
    assert!(h.fake.state().visible);
    assert_eq!(underline(&mut h), text);
}

#[gpui::test]
fn tab_underline_glides_on_the_rule_until_windows_disables_motion(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, every_kind);
    h.cx.simulate_resize(size(px(1200.), px(NARROW_SIZE.1)));
    h.refresh();
    let start = tab_edges(&mut h, "tab-0");
    let end = tab_edges(&mut h, "tab-3");
    assert_eq!(underline(&mut h), start);
    h.act(|shelf, _, cx| shelf.set_filter(Filter::Text, cx));
    h.refresh();
    h.elapse(Duration::from_millis(80));
    let middle = underline(&mut h);
    assert!(start.0 < middle.0 && middle.0 < end.0);
    h.elapse(Duration::from_secs(1));
    assert_eq!(underline(&mut h), end);
    h.act(|shelf, _, cx| shelf.set_filter(Filter::All, cx));
    h.refresh();
    h.elapse(Duration::from_millis(80));
    let back = underline(&mut h);
    assert!(start.0 < back.0 && back.0 < end.0);
    h.send(Event::AnimationEffects(false));
    assert_eq!(underline(&mut h), start);
}

#[gpui::test]
fn tabs_that_do_not_fit_get_scroll_buttons_on_the_hidden_sides(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["a"]));
    h.cx.simulate_resize(size(px(1200.), px(NARROW_SIZE.1)));
    h.render();
    assert_eq!(tab_buttons(&mut h), (false, false), "tabs that fit have no scroll buttons");
    h.cx.simulate_resize(size(px(NARROW_SIZE.0), px(NARROW_SIZE.1)));
    h.render();
    assert_eq!(tab_buttons(&mut h), (false, true), "tabs hidden on the right get a button");
    page_tabs(&mut h, "tabs-end");
    assert_eq!(tab_buttons(&mut h), (true, false), "the end of the row brings back the left button");
    let (area, last) = (h.cx.debug_bounds("tab-area").expect("tab area"), h.cx.debug_bounds("tab-4").expect("tab"));
    assert!(last.right() <= area.right(), "the last tab is shown whole: {last:?} in {area:?}");
    page_tabs(&mut h, "tabs-start");
    assert_eq!(tab_buttons(&mut h), (false, true));
    assert!(h.read(|shelf| shelf.filter()) == Filter::All, "a scroll button does not pick the tab under it");
}

#[gpui::test]
fn search_finds_files_by_content_and_follows_their_changes(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        store.add_paths(vec![sandbox.file("report.txt", "Квартальная выручка"), sandbox.file("plan.txt", "Расходы")]);
    });
    h.keys("/");
    h.cx.simulate_input("выручка");
    h.settle();
    assert_eq!(h.titles(), ["report.txt"]);
    h.sandbox.file("report.txt", "Только расходы");
    h.act(|shelf, _, cx| shelf.refresh(cx));
    assert!(h.titles().is_empty());
}

#[gpui::test]
fn search_is_unavailable_on_empty_shelf_and_other_pages_search_their_own_field(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    h.keys("/");
    assert!(!h.searching());
    drop(h);
    let mut h = open_with(cx, true, notes(&["a"]));
    h.keys("ctrl-k");
    h.keys("/");
    assert!(!h.searching());
    let shelf = h.shelf.clone();
    assert!(h.cx.update(|window, cx| shelf.read(cx).find.input().read(cx).focused(window)));
}

#[gpui::test]
fn arrows_move_keyboard_hover_and_x_marks(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["a", "b", "c"]));
    let ids = h.ids();
    let hovered = |h: &mut Harness| h.read(|shelf| shelf.hovered_item());
    h.keys("down");
    assert_eq!(hovered(&mut h), Some(ids[0].clone()));
    assert!(h.read(|shelf| shelf.hover.keyboard()));
    h.keys("down down down");
    assert_eq!(hovered(&mut h), Some(ids[2].clone()));
    h.keys("up x");
    assert_eq!(hovered(&mut h), Some(ids[1].clone()));
    assert_eq!(h.selected(), ["b"]);
    h.keys("x");
    assert!(h.selected().is_empty());
    h.act(|shelf, _, _| shelf.hover(Hovered::Item(ids[1].clone()), false));
    h.keys("up");
    assert_eq!(hovered(&mut h), Some(ids[2].clone()));
    h.keys("left");
    assert_eq!(hovered(&mut h), Some(ids[2].clone()));
}

#[gpui::test]
fn grid_steps_by_rows_and_columns(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["a", "b", "c", "d", "e"]));
    let ids = h.ids();
    h.keys("ctrl-g");
    assert!(h.saved().tab_layout(Filter::All) == Layout::Grid);
    let (width, _) = h.min_size();
    assert_eq!(width, crate::geometry::required_width(Layout::Grid));
    let columns = h.read(|shelf| shelf.rows.get().columns.max(1));
    h.keys("right right down");
    let below = (1 + columns).min(4);
    assert_eq!(h.read(|shelf| shelf.hovered_item()), Some(ids[below].clone()));
    h.keys("left up");
    assert_eq!(h.read(|shelf| shelf.hovered_item()), Some(ids[(below - 1).saturating_sub(columns)].clone()));
    h.keys("ctrl-g");
    assert!(h.saved().tab_layout(Filter::All) == Layout::List);
}

#[gpui::test]
fn hover_moves_with_mouse_after_keyboard_navigation(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["a", "b"]));
    let ids = h.ids();
    h.keys("down");
    h.act(|shelf, _, cx| shelf.track(&mouse_move(point(px(1.), px(1.)), None), cx));
    assert!(h.read(|shelf| shelf.hover.target().is_none() && !shelf.hover.keyboard()));
    h.act(|shelf, _, cx| shelf.point(&ids[1], cx));
    assert_eq!(h.read(|shelf| shelf.hovered_item()), Some(ids[1].clone()));
}

#[gpui::test]
fn selection_takes_priority_over_hover_until_removed(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["a", "b", "c", "d"]));
    let ids = h.ids();
    h.act(|shelf, _, cx| {
        shelf.toggle(&ids[0], cx);
        shelf.toggle(&ids[1], cx);
        shelf.hover(Hovered::Item(ids[3].clone()), true);
    });
    h.keys("ctrl-c");
    assert_eq!(h.cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some("a\r\nb"));
    h.keys("delete");
    assert_eq!(h.titles(), ["c", "d"]);
    assert!(h.selected().is_empty());
    h.act(|shelf, _, _| shelf.hover(Hovered::Item(ids[3].clone()), true));
    h.keys("backspace");
    assert_eq!(h.titles(), ["c"]);
    assert!(h.selected().is_empty());
    assert_eq!(h.saved().items().len(), 1);
    h.keys("delete");
    assert_eq!(h.titles(), ["c"]);
}

#[gpui::test]
fn removed_notes_are_deleted_from_storage_after_save(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["a"]));
    let path = h.read(|shelf| shelf.store.items()[0].path.clone());
    assert!(path.exists());
    let id = h.ids().remove(0);
    h.act(|shelf, _, cx| shelf.remove(&id, cx));
    assert!(!path.exists());
}

fn kept(store: &mut Store, name: &str) -> PathBuf {
    store.settings_mut().recycle = false;
    let path = store.storage().content().join(name);
    std::fs::create_dir_all(store.storage().content()).expect("content folder");
    std::fs::write(&path, "x").expect("kept file");
    path
}

#[gpui::test]
fn card_buttons_show_only_the_keys_that_act_on_that_card(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        store.add_paths(["a.txt", "b.txt"].map(|name| sandbox.file(name, "x")).into());
    });
    h.cx.simulate_resize(size(px(900.), px(540.)));
    h.refresh();
    let ids = h.ids();
    let hints = |h: &mut Harness| {
        let row = h.center(&format!("item:{}", ids[1]));
        let buttons = h.cx.debug_bounds(interned(&format!("item-buttons:{}", ids[1]))).expect("card buttons");
        [0.1, 0.3, 0.5, 0.7, 0.9].map(|part| {
            h.cx.simulate_mouse_move(row, None, Modifiers::default());
            h.elapse(Duration::from_secs(1));
            let button = point(buttons.left() + buttons.size.width * part, buttons.center().y);
            h.cx.simulate_mouse_move(button, None, Modifiers::default());
            h.elapse(Duration::from_secs(1));
            h.refresh();
            h.cx.debug_bounds("hint").expect("button tooltip").size.width
        })
    };
    let own = hints(&mut h);
    h.act(|shelf, _, cx| shelf.toggle(&ids[1], cx));
    assert_eq!(hints(&mut h), own, "the only selected card is what the keys act on");
    h.act(|shelf, _, cx| {
        shelf.clear_selection(cx);
        shelf.toggle(&ids[0], cx);
    });
    let other = hints(&mut h);
    for (button, name) in ["remove", "copy", "preview", "open", "pin"].into_iter().enumerate() {
        assert_eq!(
            other[button] < own[button],
            name != "preview",
            "{name}: {:?} then {:?}",
            own[button],
            other[button]
        );
    }
}

#[gpui::test]
fn clearing_only_promises_to_keep_originals_for_external_files(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        let screenshot = kept(store, "screenshot.png");
        store.settings_mut().recycle = true;
        store.add_paths(vec![sandbox.file("report.pdf", "x"), screenshot]);
    });
    let prompt = |h: &mut Harness| {
        h.keys("ctrl-delete");
        let prompt = h.read(|shelf| match shelf.confirming.as_ref() {
            Some(Confirm::Clear(keys)) => shelf.clear_prompt(keys),
            _ => panic!("expected a clear prompt"),
        });
        h.keys("escape");
        prompt
    };
    assert_eq!(prompt(&mut h), fill(tr().clear_confirm_basic, 2));
    h.act(|shelf, _, cx| shelf.set_filter(Filter::Images, cx));
    assert_eq!(prompt(&mut h), fill(tr().clear_confirm_basic, 1));
    h.act(|shelf, _, cx| shelf.set_filter(Filter::Files, cx));
    assert_eq!(prompt(&mut h), fill(tr().clear_confirm, 1));
}

fn clear_question(h: &mut Harness) -> String {
    h.act(|shelf, _, cx| shelf.ask_clear(cx));
    h.read(|shelf| match shelf.confirming.as_ref() {
        Some(Confirm::Clear(keys)) => shelf.clear_prompt(keys),
        _ => panic!("expected a clear prompt"),
    })
}

#[gpui::test]
fn clearing_counts_only_the_files_that_are_lost_for_good(cx: &mut TestAppContext) {
    let _language = language(Language::English);
    let mut h = open_with(cx, true, |sandbox, store, _| {
        let paths = vec![sandbox.file("a.txt", "x"), kept(store, "b.png"), sandbox.file("c.txt", "x")];
        store.add_paths(paths);
    });
    assert_eq!(clear_question(&mut h), "Files deleted for good: 1. Clear cards (3)?");
}

#[gpui::test]
fn removing_a_file_kept_only_in_traydex_asks_before_deleting_it(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        let paths = vec![sandbox.file("отчёт 1.pdf", "x"), kept(store, "снимок экрана.png")];
        store.add_paths(paths);
    });
    let ids = h.ids();
    let (outside, inside) = h.read(|shelf| (shelf.store.items()[0].path.clone(), shelf.store.items()[1].path.clone()));
    assert!(h.read(|shelf| shelf.clear_loses_files()), "clearing warns about the stored file too");
    h.act(|shelf, _, cx| shelf.toggle_stuck(&ids[1], cx));
    assert!(!h.read(|shelf| shelf.clear_loses_files()), "a pinned card survives clearing");
    h.act(|shelf, _, cx| shelf.toggle_stuck(&ids[1], cx));
    h.act(|shelf, _, cx| shelf.remove(&ids[0], cx));
    assert_eq!(h.titles(), ["снимок экрана.png"], "a file that lives elsewhere goes at once");
    assert!(outside.exists());
    assert!(h.read(|shelf| shelf.confirming.is_none()));
    h.act(|shelf, _, cx| shelf.remove(&ids[1], cx));
    assert!(h.read(|shelf| matches!(&shelf.confirming, Some(Confirm::Remove(keys)) if keys.contains(&ids[1]))));
    h.keys("escape");
    assert_eq!(h.titles(), ["снимок экрана.png"]);
    assert!(inside.exists());
    h.act(|shelf, _, cx| shelf.remove(&ids[1], cx));
    h.keys("enter");
    assert!(h.titles().is_empty());
    assert!(h.saved().items().is_empty());
    assert!(!inside.exists());
}

#[gpui::test]
fn removing_a_selection_with_a_kept_file_asks_once_for_all(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        let paths = vec![sandbox.file("a.txt", "x"), kept(store, "b.png"), sandbox.file("c.txt", "x")];
        store.add_paths(paths);
    });
    let ids = h.ids();
    h.act(|shelf, _, cx| {
        shelf.toggle(&ids[0], cx);
        shelf.toggle(&ids[1], cx);
        shelf.remove_selected(cx);
    });
    assert_eq!(h.titles(), ["a.txt", "b.png", "c.txt"]);
    h.keys("enter");
    assert_eq!(h.titles(), ["c.txt"]);
    assert!(h.selected().is_empty());
}

#[gpui::test]
fn deleting_a_previewed_kept_file_moves_to_the_next_after_confirmation(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |_, store, _| {
        let paths = vec![kept(store, "a.png"), kept(store, "b.png")];
        store.add_paths(paths);
    });
    let ids = h.ids();
    h.act(|shelf, window, cx| shelf.show_preview(ids[0].clone(), window, cx));
    h.keys("delete");
    assert_eq!(h.previewed(), Some(ids[0].clone()), "stays on the file until the deletion is confirmed");
    assert_eq!(h.titles().len(), 2);
    h.keys("enter");
    assert_eq!(h.titles(), ["b.png"]);
    assert_eq!(h.previewed(), Some(ids[1].clone()));
}

#[gpui::test]
fn with_the_recycle_bin_a_stored_file_goes_there_without_asking_and_comes_back(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |_, store, _| {
        let path = kept(store, "снимок экрана.png");
        store.settings_mut().recycle = true;
        store.add_paths(vec![path]);
    });
    let id = h.ids().remove(0);
    let path = h.read(|shelf| shelf.store.items()[0].path.clone());
    h.act(|shelf, _, cx| shelf.remove(&id, cx));
    assert!(h.read(|shelf| shelf.confirming.is_none() && !shelf.clear_loses_files()));
    h.settle();
    assert!(h.titles().is_empty());
    assert_eq!(h.count(&Call::Recycle(vec![path.clone()])), 1);
    assert!(!path.exists());
    std::fs::write(&path, "x").expect("restored from the Recycle Bin");
    h.send(Event::Toggle);
    h.send(Event::Toggle);
    h.settle();
    assert_eq!(h.titles(), ["снимок экрана.png"]);
    assert_eq!(h.saved().items().len(), 1);
}

#[gpui::test]
fn a_file_still_waiting_for_the_recycle_bin_is_not_taken_for_restored(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |_, store, _| {
        let path = kept(store, "a.png");
        store.settings_mut().recycle = true;
        store.add_paths(vec![path]);
    });
    let id = h.ids().remove(0);
    h.act(|shelf, _, cx| {
        shelf.remove(&id, cx);
        shelf.find_recycled(cx);
    });
    h.settle();
    h.act(|shelf, _, cx| shelf.find_recycled(cx));
    h.settle();
    assert!(h.titles().is_empty());
}

#[gpui::test]
fn text_items_are_copied_as_plain_text(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["first", "second"]));
    h.keys("ctrl-c");
    assert_eq!(h.cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some("first\r\nsecond"));
    assert!(!h.fake.calls().iter().any(|call| matches!(call, Call::Copy(_))));
    assert_eq!(h.copied(), Some(super::super::COPY_SELECTED.to_string()));
    h.elapse(Duration::from_millis(1400));
    assert!(h.copied().is_some());
    h.elapse(Duration::from_millis(100));
    assert!(h.copied().is_none());
    let ids = h.ids();
    h.act(|shelf, _, _| shelf.hover(Hovered::Item(ids[1].clone()), true));
    h.keys("ctrl-c");
    assert_eq!(h.cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some("second"));
    assert_eq!(h.copied(), Some(super::super::copy_id(&ids[1]).to_string()));
}

#[gpui::test]
fn files_are_copied_through_the_system(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        store.add_paths(vec![sandbox.file("a.txt", "a")]);
        store.add_text("note".into()).expect("note");
    });
    let ids = h.ids();
    h.keys("ctrl-c");
    assert_eq!(h.fake.calls().last(), Some(&Call::Copy(ids.clone())));
    assert!(h.copied().is_some());
    h.fake.state().copy_error = Some("clipboard busy".into());
    h.elapse(Duration::from_secs(2));
    h.keys("ctrl-c");
    assert_eq!(h.alert().as_deref(), Some("clipboard busy"));
    assert!(h.copied().is_none());
    h.act(|shelf, _, cx| shelf.copy(Vec::new(), "nothing", cx));
    assert_eq!(h.count(&Call::Copy(Vec::new())), 0);
}

#[gpui::test]
fn paste_adds_clipboard_contents_or_reports_errors(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    h.fake.state().pasted.push_back(Ok(Payload::Text("pasted text".into())));
    h.keys("ctrl-v");
    assert_eq!(h.titles(), ["pasted text"]);
    let key = h.id_of("pasted text");
    let highlighted = |h: &mut Harness| h.read_cx(|shelf, cx| shelf.notices(cx).highlighted(&key));
    assert!(!highlighted(&mut h));
    h.keys("ctrl-v");
    assert_eq!(h.alert().as_deref(), Some("empty clipboard"));
    h.send(Event::Drop(Payload::Text("other".into())));
    h.fake.state().pasted.push_back(Ok(Payload::Text("pasted text".into())));
    h.keys("ctrl-v");
    assert_eq!(h.titles(), ["pasted text", "other"]);
    assert!(highlighted(&mut h));
    h.elapse(Duration::from_secs(1));
    assert!(!highlighted(&mut h));
}

#[gpui::test]
fn repeated_item_stays_highlighted_under_the_pointer(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["again"]));
    let key = h.id_of("again");
    h.refresh();
    let cursor = h.center(&format!("item:{key}"));
    h.cx.simulate_mouse_move(cursor, None, Modifiers::default());
    h.send(Event::Drop(Payload::Text("again".into())));
    h.refresh();
    let theme = h.read(|shelf| shelf.theme());
    let tint = theme.bg.blend(theme.accent_tint);
    let painted = |h: &mut Harness, color: gpui::Rgba| {
        h.cx.update(|window, _| {
            let center = cursor.scale(window.scale_factor());
            let quads = window.painted_quads();
            assert!(quads.iter().any(|q| q.bounds.contains(&center) && q.background == color.into()));
            let fade = crate::theme::fade(color, 90.);
            assert!(quads.iter().filter(|q| q.background == fade).count() >= 2, "title and subtitle match the row");
        });
    };
    let half = theme.hover.blend(gpui::Rgba { a: 0.5, ..tint });
    h.elapse(Duration::from_millis(90));
    h.refresh();
    painted(&mut h, half);
    h.elapse(Duration::from_millis(90));
    h.refresh();
    painted(&mut h, tint);
    h.elapse(Duration::from_millis(380));
    h.refresh();
    painted(&mut h, half);
    h.send(Event::Drop(Payload::Text("again".into())));
    h.refresh();
    painted(&mut h, half);
    h.elapse(Duration::from_secs(1));
    h.refresh();
    painted(&mut h, theme.hover);
    h.send(Event::AnimationEffects(false));
    h.send(Event::Drop(Payload::Text("again".into())));
    h.refresh();
    painted(&mut h, tint);
    h.elapse(Duration::from_millis(500));
    h.refresh();
    painted(&mut h, tint);
}

#[gpui::test]
fn clearing_search_drops_selection_outside_the_original_tab(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, every_kind);
    h.act(|shelf, _, cx| shelf.set_filter(Filter::Images, cx));
    h.keys("/");
    h.cx.simulate_input("бюджет");
    h.settle();
    let file = h.id_of("бюджет.txt");
    h.act(|shelf, _, cx| shelf.toggle(&file, cx));
    h.keys("escape");
    assert!(h.selected().is_empty());
    assert_eq!(h.titles(), ["схема.png"]);
}

#[gpui::test]
fn copy_and_clear_use_the_filtered_list(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, every_kind);
    h.act(|shelf, _, cx| shelf.set_filter(Filter::Images, cx));
    let photo = h.id_of("схема.png");
    h.keys("ctrl-c");
    assert_eq!(h.count(&Call::Copy(vec![photo])), 1);
    h.keys("ctrl-delete enter");
    h.act(|shelf, _, cx| shelf.set_filter(Filter::All, cx));
    assert_eq!(h.sorted_titles(), ["бюджет.txt", "список дел"]);
    h.keys("/");
    h.cx.simulate_input("бюджет");
    h.settle();
    h.act(|shelf, _, cx| shelf.ask_clear(cx));
    h.act(|shelf, window, cx| shelf.confirm(window, cx));
    assert_eq!(h.saved().items().len(), 1);
    assert_eq!(h.saved().items()[0].title, "список дел");
}

#[gpui::test]
fn find_replaces_the_previous_query_after_leaving_the_field(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["hello", "world"]));
    h.keys("ctrl-f");
    h.cx.simulate_input("hello");
    h.keys("tab ctrl-f");
    h.cx.simulate_input("world");
    h.settle();
    assert_eq!(h.titles(), ["world"]);
}

#[gpui::test]
fn repeating_a_drop_brings_the_file_back_below_pins(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        store.add_paths(vec![
            sandbox.file("one.txt", "1"),
            sandbox.file("two.txt", "2"),
            sandbox.file("three.txt", "3"),
        ]);
    });
    let ids = h.ids();
    h.act(|shelf, _, cx| shelf.toggle_stuck(&ids[0], cx));
    h.send(Event::Receive(vec![h.sandbox.join("three.txt")]));
    assert_eq!(h.titles(), ["one.txt", "three.txt", "two.txt"]);
    assert_eq!(h.ids()[1], ids[2]);
    assert!(h.read_cx(|shelf, cx| shelf.notices(cx).highlighted(&ids[2])));
    h.send(Event::Drop(Payload::Paths(vec![h.sandbox.join("one.txt")])));
    assert_eq!(h.titles(), ["one.txt", "three.txt", "two.txt"]);
    assert!(h.saved().items()[0].pinned);
    let new = h.sandbox.file("four.txt", "4");
    h.send(Event::Drop(Payload::Paths(vec![new, h.sandbox.join("two.txt")])));
    assert_eq!(h.titles(), ["one.txt", "four.txt", "two.txt", "three.txt"]);
    let added = h.id_of("four.txt");
    assert!(!h.read_cx(|shelf, cx| shelf.notices(cx).highlighted(&added)));
    assert!(h.read_cx(|shelf, cx| shelf.notices(cx).highlighted(&ids[1])));
}

#[gpui::test]
fn pulse_stops_on_tab_change_and_skips_frames_when_hidden(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        store.add_paths(vec![sandbox.file("file.txt", "x")]);
        for i in 0..30 {
            let _ = store.add_text(format!("line {i}"));
        }
    });
    h.send(Event::Drop(Payload::Text("line 29".into())));
    let key = h.id_of("line 29");
    assert!(h.read_cx(|shelf, cx| shelf.notices(cx).highlighted(&key)));
    let _ = h.cx.update(|window, cx| window.simulate_next_frame(cx));
    h.refresh();
    assert!(h.cx.update(|window, cx| window.simulate_next_frame(cx)) > 0, "visible pulse drives animation frames");
    h.act(|shelf, _, cx| {
        let scroll = shelf.scroll(Page::Shelf);
        scroll.set_offset(point(px(0.), -scroll.max_offset().y));
        cx.notify();
    });
    let _ = h.cx.update(|window, cx| window.simulate_next_frame(cx));
    h.refresh();
    assert_eq!(h.cx.update(|window, cx| window.simulate_next_frame(cx)), 0, "off-screen pulse schedules no frames");
    h.act(|shelf, _, cx| shelf.set_filter(Filter::Files, cx));
    assert!(!h.read_cx(|shelf, cx| shelf.notices(cx).pulsing()));
}

#[gpui::test]
fn dropping_only_known_files_highlights_each_match_including_pins(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        store.add_paths(vec![
            sandbox.file("pin.txt", "1"),
            sandbox.file("other.txt", "2"),
            sandbox.file("a.txt", "3"),
            sandbox.file("b.txt", "4"),
        ]);
    });
    let ids = h.ids();
    h.act(|shelf, _, cx| shelf.toggle_stuck(&ids[0], cx));
    let files = ["b.txt", "pin.txt", "a.txt"].map(|file| h.sandbox.join(file));
    h.send(Event::Drop(Payload::Paths(files.into())));
    assert_eq!(h.titles(), ["pin.txt", "a.txt", "b.txt", "other.txt"]);
    let highlighted = |h: &mut Harness| {
        h.read_cx(|shelf, cx| ids.iter().map(|id| shelf.notices(cx).highlighted(id)).collect::<Vec<_>>())
    };
    assert_eq!(highlighted(&mut h), [true, false, true, true]);
    h.elapse(Duration::from_secs(1));
    assert_eq!(highlighted(&mut h), [false; 4]);
}

#[gpui::test]
fn leaving_a_stepped_preview_returns_to_the_last_card(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["one", "two", "three"]));
    let ids = h.ids();
    h.keys("down space right escape");
    assert_eq!(h.read(|shelf| shelf.hovered_item()), Some(ids[1].clone()));
    h.keys("up x space right escape");
    assert_eq!(h.selected(), ["one"]);
    assert!(!h.read(|shelf| shelf.hovered().lit(&Hovered::Item(ids[1].clone()))));
    h.keys("delete");
    assert_eq!(h.titles(), ["two", "three"]);
}

#[gpui::test]
fn pasted_image_is_saved_off_the_main_thread(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    h.fake.state().pasted.push_back(Ok(Payload::Image(ImageData::Png(png(4, 3)))));
    h.cx.simulate_keystrokes("ctrl-v");
    assert!(h.titles().is_empty());
    assert_eq!(h.fake.jobs(), 1);
    h.settle();
    let item = h.read(|shelf| shelf.store.items()[0].clone());
    assert!(item.kind == Kind::Image);
    assert!(item.managed && item.path.starts_with(h.sandbox.storage().content()));
    assert_eq!(image::open(&item.path).expect("image").width(), 4);
    h.fake.state().pasted.push_back(Ok(Payload::Image(ImageData::Dib(vec![1, 2, 3]))));
    h.keys("ctrl-v");
    assert!(h.alert().is_some_and(|alert| alert.starts_with(fill(tr().add_failed, "").trim_end())));
    assert_eq!(h.titles().len(), 1);
}

#[gpui::test]
fn adding_items_resets_filter_search_and_page(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["hello"]));
    h.keys("/");
    h.cx.simulate_input("hel");
    h.settle();
    h.act(|shelf, _, cx| {
        shelf.set_filter(Filter::Images, cx);
        shelf.toggle_page(Page::Settings, cx);
    });
    h.send(Event::Drop(Payload::Text("world".into())));
    h.read(|shelf| {
        assert!(shelf.filter() == Filter::All && shelf.page() == Page::Shelf);
        assert!(!shelf.catalog.searching());
    });
    assert_eq!(h.titles(), ["world", "hello"]);
}

#[gpui::test]
fn preview_ignores_stale_results(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["first", "second", "third"]));
    let ids = h.ids();
    h.pending(|shelf, window, cx| shelf.show_preview(ids[0].clone(), window, cx));
    h.pending(|shelf, window, cx| shelf.step_preview(1, window, cx));
    assert_eq!(h.fake.jobs(), 2);
    h.read(|shelf| {
        let preview = shelf.preview().expect("preview");
        assert!(preview.key == ids[1] && preview.loaded.is_none());
    });
    h.fake.state().jobs.rotate_left(1);
    h.settle();
    h.read(|shelf| {
        let preview = shelf.preview().expect("preview");
        assert_eq!(preview.key, ids[1]);
        let Some(Content::Text { lines, .. }) = preview.loaded.as_ref().map(|loaded| &loaded.content) else {
            panic!("text preview");
        };
        assert_eq!(lines[0].text.as_ref(), "second");
    });
}

#[gpui::test]
fn image_zoom_starts_over_on_the_next_item(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["first", "second"]));
    let ids = h.ids();
    h.pending(|shelf, window, cx| shelf.show_preview(ids[0].clone(), window, cx));
    let stage = crate::preview::Stage::new(size(800., 600.), size(400., 300.), 0.);
    h.act(|shelf, _, cx| {
        shelf.update_zoom(cx, |zoom| {
            zoom.wheel(2., point(100., 100.), stage);
            true
        })
    });
    let zoomed = |h: &mut Harness| h.read(|shelf| shelf.preview().expect("preview").zoom.zoomed());
    assert!(zoomed(&mut h));
    h.pending(|shelf, window, cx| shelf.step_preview(1, window, cx));
    assert!(!zoomed(&mut h));
}

#[gpui::test]
fn preview_steps_within_bounds_and_opens_targets(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["first", "second"]));
    let ids = h.ids();
    h.act(|shelf, _, _| shelf.hover(Hovered::Item(ids[0].clone()), true));
    h.keys("space");
    assert!(h.read(|shelf| shelf.page() == Page::Preview));
    h.keys("left");
    assert_eq!(h.previewed(), Some(ids[0].clone()));
    h.keys("down");
    assert_eq!(h.previewed(), Some(ids[1].clone()));
    h.keys("right");
    assert_eq!(h.previewed(), Some(ids[1].clone()));
    h.fake.take_calls();
    h.keys("enter ctrl-enter");
    assert_eq!(h.fake.take_calls(), [Call::Open(ids[1].clone()), Call::Reveal(ids[1].clone())]);
    h.keys("ctrl-c");
    assert_eq!(h.cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some("second"));
    h.keys("space");
    assert!(h.read(|shelf| shelf.page() == Page::Shelf && shelf.preview().is_none()));
}

#[gpui::test]
fn preview_opens_selected_item_when_nothing_is_hovered(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["first", "second"]));
    let ids = h.ids();
    h.keys("space");
    assert!(h.read(|shelf| shelf.page() == Page::Shelf));
    h.act(|shelf, _, cx| shelf.toggle(&ids[1], cx));
    h.keys("space");
    assert_eq!(h.previewed(), Some(ids[1].clone()));
    h.send(Event::Escape);
    assert!(h.read(|shelf| shelf.page() == Page::Shelf));
    assert_eq!(h.fake.calls().last(), Some(&Call::Focus));
}

#[gpui::test]
fn removing_previewed_item_moves_to_neighbour(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["a", "b", "c"]));
    let ids = h.ids();
    h.act(|shelf, window, cx| shelf.show_preview(ids[1].clone(), window, cx));
    h.keys("delete");
    assert_eq!(h.previewed(), Some(ids[2].clone()));
    h.keys("delete");
    assert_eq!(h.previewed(), Some(ids[0].clone()));
    h.keys("delete");
    assert!(h.read(|shelf| shelf.page() == Page::Shelf && shelf.preview().is_none()));
    assert!(h.saved().items().is_empty());
}

#[gpui::test]
fn shell_preview_attaches_host_or_falls_back(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, fake| {
        store.add_paths(vec![sandbox.file("doc.pdf", "%PDF")]);
        fake.state().handler = Some(Handler(7));
    });
    let id = h.ids().remove(0);
    h.render();
    h.act(|shelf, window, cx| shelf.show_preview(id.clone(), window, cx));
    assert!(h.fake.calls().iter().any(|call| matches!(call, Call::Embed(_))));
    assert!(h.read(|shelf| shelf.preview().is_some_and(|preview| preview.host.is_some())));
    h.fake.take_calls();
    h.act(|shelf, _, cx| shelf.reclaim_focus(cx));
    assert_eq!(h.fake.take_calls(), [Call::Focus]);
    h.act(|shelf, _, cx| shelf.leave_preview(cx));
    h.fake.state().embed_error = Some("handler crashed".into());
    h.act(|shelf, window, cx| shelf.show_preview(id.clone(), window, cx));
    h.read(|shelf| {
        let preview = shelf.preview().expect("preview");
        assert!(preview.host.is_none());
        assert!(matches!(preview.loaded.as_ref().map(|l| &l.content), Some(Content::Thumbnail(None))));
    });
    assert!(h.alert().is_none());
}

#[gpui::test]
fn double_click_previews_or_opens(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["a", "b"]));
    let ids = h.ids();
    let origin = point(px(10.), px(10.));
    h.act(|shelf, window, cx| {
        shelf.press(&ids[0], &mouse_down(origin, 1), window, cx);
        shelf.toggle(&ids[0], cx);
        shelf.press(&ids[0], &mouse_down(origin, 2), window, cx);
    });
    assert!(h.selected().is_empty());
    assert_eq!(h.previewed(), Some(ids[0].clone()));
    h.act(|shelf, _, cx| {
        shelf.leave_preview(cx);
        shelf.update_settings(|s| s.double_click_preview = false, cx);
    });
    assert!(!h.saved().settings().double_click_preview);
    h.fake.take_calls();
    h.act(|shelf, window, cx| shelf.press(&ids[1], &mouse_down(origin, 2), window, cx));
    assert_eq!(h.fake.take_calls(), [Call::Open(ids[1].clone())]);
}

#[gpui::test]
fn dragging_items_out_starts_after_a_small_move(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["a", "b", "c"]));
    let ids = h.ids();
    let origin = point(px(100.), px(100.));
    h.act(|shelf, window, cx| {
        shelf.toggle(&ids[0], cx);
        shelf.toggle(&ids[2], cx);
        shelf.press(&ids[2], &mouse_down(origin, 1), window, cx);
        shelf.track(&mouse_move(point(px(102.), px(102.)), Some(MouseButton::Left)), cx);
    });
    assert!(!h.fake.calls().iter().any(|call| matches!(call, Call::Drag(_))));
    h.act(|shelf, _, cx| shelf.track(&mouse_move(point(px(103.), px(103.)), Some(MouseButton::Left)), cx));
    assert_eq!(h.fake.calls().last(), Some(&Call::Drag(vec![ids[0].clone(), ids[2].clone()])));
    h.act(|shelf, _, cx| shelf.track(&mouse_move(point(px(150.), px(150.)), Some(MouseButton::Left)), cx));
    assert_eq!(h.fake.calls().iter().filter(|call| matches!(call, Call::Drag(_))).count(), 1);
    h.fake.state().drag_error = Some("drag refused".into());
    h.act(|shelf, window, cx| {
        shelf.press(&ids[1], &mouse_down(origin, 1), window, cx);
        shelf.track(&mouse_move(point(px(100.), px(120.)), Some(MouseButton::Left)), cx);
    });
    assert_eq!(h.fake.calls().last(), Some(&Call::Drag(vec![ids[1].clone()])));
    assert_eq!(h.alert().as_deref(), Some("drag refused"));
    h.act(|shelf, window, cx| {
        shelf.press(&ids[1], &mouse_down(origin, 1), window, cx);
        shelf.track(&mouse_move(point(px(100.), px(101.)), None), cx);
        shelf.track(&mouse_move(point(px(100.), px(150.)), Some(MouseButton::Left)), cx);
    });
    assert_eq!(h.fake.calls().iter().filter(|call| matches!(call, Call::Drag(_))).count(), 2);
}

#[gpui::test]
fn drag_all_skips_missing_files(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        store.add_paths(vec![sandbox.file("gone.txt", "x"), sandbox.file("kept.txt", "y")]);
    });
    let ids = h.ids();
    std::fs::remove_file(h.sandbox.join("gone.txt")).expect("remove");
    h.act(|shelf, _, cx| shelf.refresh(cx));
    h.start_drag_all(point(px(0.), px(0.)));
    assert_eq!(h.fake.calls().last(), Some(&Call::Drag(vec![ids[1].clone()])));
}

#[gpui::test]
fn the_wheel_zooms_an_image_right_after_it_opens(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        store.add_paths(vec![sandbox.file("фото.png", png(400, 300))]);
    });
    let photo = h.ids()[0].clone();
    h.pending(|shelf, window, cx| shelf.show_preview(photo, window, cx));
    h.settle();
    h.cx.run_until_parked();
    let center = h.center("preview-image");
    h.read(|shelf| shelf.preview().expect("preview").frame.set(None));
    h.refresh();
    h.cx.simulate_event(gpui::ScrollWheelEvent {
        position: center,
        delta: gpui::ScrollDelta::Lines(point(0., 3.)),
        ..Default::default()
    });
    h.settle();
    assert!(
        h.read(|shelf| shelf.preview().expect("preview").zoom.zoomed()),
        "the frame drawn before the area was measured still zooms, no click is needed first"
    );
}

#[gpui::test]
fn the_wheel_glides_the_list_by_exactly_one_notch(cx: &mut TestAppContext) {
    const NOTCH: f32 = 60.;
    let mut h = open_with(cx, true, many_notes(80));
    let position = h.center("items");
    let offset = |h: &mut Harness| h.read(|shelf| shelf.scroll(Page::Shelf).offset().y);
    h.cx.simulate_event(gpui::ScrollWheelEvent {
        position,
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-NOTCH))),
        ..Default::default()
    });
    h.settle();
    let first = offset(&mut h);
    assert!(first < px(0.) && first > px(-NOTCH), "the first frame moves part of the way, got {first:?}");
    for _ in 0..60 {
        h.cx.executor().advance_clock(Duration::from_millis(16));
        h.cx.update(|window, _| window.refresh());
        h.settle();
    }
    assert_eq!(offset(&mut h), px(-NOTCH), "the list stops one notch down, not two");
}

#[gpui::test]
fn animated_gif_advances_frames_pauses_when_hidden_and_clears_on_remove(cx: &mut TestAppContext) {
    let mut bytes = Vec::new();
    {
        let mut encoder = gif::Encoder::new(&mut bytes, 1, 1, &[]).expect("gif encoder");
        encoder.set_repeat(gif::Repeat::Infinite).expect("repeat");
        let mut first = gif::Frame::from_rgba_speed(1, 1, &mut [255, 0, 0, 255], 1);
        first.delay = 5;
        let mut second = gif::Frame::from_rgba_speed(1, 1, &mut [0, 255, 0, 255], 1);
        second.delay = 5;
        encoder.write_frame(&first).expect("first frame");
        encoder.write_frame(&second).expect("second frame");
    }
    let mut h = open_with(cx, true, |sandbox, store, _| {
        store.add_paths(vec![sandbox.file("clip.gif", bytes)]);
    });
    let path = h.sandbox.join("clip.gif");
    let frame_bytes = |h: &mut Harness| -> Option<Vec<u8>> {
        h.read_cx(|shelf, cx| match shelf.animations(cx).picture(&path) {
            Some(crate::shelf::Picture::Frame(image)) => image.as_bytes(0).map(<[u8]>::to_vec),
            _ => None,
        })
    };
    assert_eq!(frame_bytes(&mut h), Some(vec![0, 0, 255, 255]), "first frame is decoded when the shelf is visible");

    h.elapse(Duration::from_millis(60));
    assert_eq!(frame_bytes(&mut h), Some(vec![0, 255, 0, 255]), "second frame advances after its delay");

    h.act(|shelf, _, cx| shelf.hide("test", cx));
    h.elapse(Duration::from_millis(200));
    assert_eq!(frame_bytes(&mut h), Some(vec![0, 255, 0, 255]), "hidden window pauses animation playback");

    let id = h.ids()[0].clone();
    h.act(|shelf, _, cx| shelf.remove(&id, cx));
    assert_eq!(frame_bytes(&mut h), None, "removing the card clears its animation state");
}

#[gpui::test]
fn search_enter_opens_match_tab_focuses_list_and_ctrl_f_opens_search(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["alpha", "beta", "alphabet"]));
    let ids = h.ids();
    h.keys("ctrl-f");
    assert!(h.searching(), "Ctrl+F focuses the shelf search box");
    h.cx.simulate_input("alph");
    h.settle();
    h.fake.take_calls();
    h.keys("enter");
    assert_eq!(h.fake.take_calls(), [Call::Open(ids[0].clone())], "Enter opens the first match");
    h.keys("ctrl-f down down enter");
    assert_eq!(h.fake.take_calls(), [Call::Open(ids[2].clone())], "Down + Down + Enter opens the second match");
    h.keys("ctrl-f tab");
    assert!(!h.searching(), "Tab moves focus to the filtered list");
    assert_eq!(h.titles(), ["alpha", "alphabet"], "Tab preserves the active search filter");
    h.keys("space");
    assert_eq!(h.previewed(), Some(ids[2].clone()), "Space acts on the focused search result");
}

#[gpui::test]
fn hovered_item_ignores_items_hidden_by_filter_or_search(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, every_kind);
    h.keys("down");
    let hidden = h.read(|shelf| shelf.hovered_item()).expect("hovered on All");
    h.act(|shelf, _, cx| shelf.set_filter(Filter::Images, cx));
    assert_eq!(h.read(|shelf| shelf.hovered_item()), None);
    h.keys("delete");
    assert!(h.read(|shelf| shelf.store.item(&hidden).is_some()), "Delete must not remove a card on another tab");
}

#[gpui::test]
fn up_and_down_scroll_text_preview_while_left_and_right_step_items(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        let body = (1..=80).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n");
        let first = sandbox.file("long.txt", body);
        let second = sandbox.file("next.txt", "second");
        store.add_paths(vec![first, second]);
    });
    let ids = h.ids();
    h.act(|shelf, window, cx| shelf.show_preview(ids[0].clone(), window, cx));
    assert!(h.read(|shelf| shelf.note().is_none()));
    h.render();
    let top =
        |h: &mut Harness| h.read(|shelf| shelf.preview().expect("preview").list.scroll_px_offset_for_scrollbar().y);
    assert_eq!(top(&mut h), px(0.));
    h.keys("down");
    h.render();
    assert_eq!(h.previewed(), Some(ids[0].clone()), "Down scrolls instead of leaving the text file");
    assert!(top(&mut h) < px(0.), "Down scrolled the text preview downward");
    h.keys("home");
    h.render();
    assert_eq!(top(&mut h), px(0.));
    h.keys("right");
    assert_eq!(h.previewed(), Some(ids[1].clone()), "Right still advances to the next card");
}

#[gpui::test]
fn ctrl_z_restores_removed_files_notes_and_cleared_shelf(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        store.add_paths(["a.txt", "b.txt", "c.txt"].map(|name| sandbox.file(name, name)).into());
    });
    let ids = h.ids();
    h.act(|shelf, _, cx| shelf.remove(&ids[1], cx));
    h.settle();
    assert_eq!(h.titles(), ["a.txt", "c.txt"]);
    h.keys("ctrl-z");
    h.settle();
    assert_eq!(h.titles(), ["a.txt", "b.txt", "c.txt"], "Ctrl+Z puts a removed file back in place");

    h.keys("ctrl-delete enter");
    h.settle();
    assert!(h.titles().is_empty());
    h.keys("ctrl-z");
    h.settle();
    assert_eq!(h.titles(), ["a.txt", "b.txt", "c.txt"], "Ctrl+Z restores a cleared shelf");

    h.act(|shelf, window, cx| shelf.new_note(window, cx));
    let note_id = h.previewed().expect("note");
    h.cx.simulate_input("Важная заметка");
    h.keys("escape");
    h.settle();
    let note_path = h.read(|shelf| shelf.store.item(&note_id).expect("note").path.clone());
    h.act(|shelf, _, cx| shelf.remove(&note_id, cx));
    h.settle();
    assert!(h.read(|shelf| shelf.store.item(&note_id).is_none()));
    h.act(|shelf, window, cx| shelf.new_note(window, cx));
    h.keys("escape");
    h.settle();
    h.keys("ctrl-z");
    h.settle();
    assert_eq!(
        h.read(|shelf| shelf.store.item(&note_id).and_then(|i| i.text.clone())).as_deref(),
        Some("Важная заметка"),
        "closing a blank note does not clobber undo, and Ctrl+Z restores the deleted note"
    );
    assert_eq!(std::fs::read_to_string(&note_path).expect("note restored on disk"), "Важная заметка");
}

#[gpui::test]
fn ctrl_z_restores_recycled_managed_file_from_the_recycle_bin(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |_, store, _| {
        let path = kept(store, "скриншот.png");
        store.settings_mut().recycle = true;
        store.add_paths(vec![path]);
    });
    let id = h.ids().remove(0);
    let path = h.read(|shelf| shelf.store.items()[0].path.clone());
    h.act(|shelf, _, cx| shelf.remove(&id, cx));
    h.settle();
    assert!(h.titles().is_empty());
    assert!(!path.exists());
    h.keys("ctrl-z");
    h.settle();
    assert_eq!(h.count(&Call::Unrecycle(vec![path.clone()])), 1);
    assert!(path.exists(), "the recycled file is restored on disk");
    assert_eq!(h.titles(), ["скриншот.png"]);
}

#[gpui::test]
fn ctrl_z_preserves_workspace_and_pin_boundaries_after_changes_elsewhere(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        store.settings_mut().recycle = true;
        let a = kept(store, "a.png");
        store.add_paths(vec![a]);
        let work = store.create_workspace("Work").expect("work");
        store.select_workspace(work);
        store.add_paths(vec![sandbox.file("b.txt", "b")]);
        store.save().expect("save");
    });
    let work = h.read(|shelf| shelf.store.workspace());
    let b_id = h.id_of("b.txt");
    h.act(|shelf, _, cx| shelf.remove(&b_id, cx));
    h.settle();

    let a2 = h.sandbox.file("a2.txt", "a2");
    h.act(|shelf, window, cx| {
        shelf.switch_workspace(crate::store::WorkspaceId::MAIN, window, cx);
        shelf.store.add_paths(vec![a2]);
        shelf.items_changed(cx);
        shelf.switch_workspace(work, window, cx);
    });
    h.keys("ctrl-z");
    h.settle();
    assert_eq!(h.titles(), ["b.txt"], "only the Work card is shown in Work");
    h.keys("ctrl-delete enter");
    h.settle();
    assert!(h.titles().is_empty());
    let main_titles: Vec<String> =
        h.saved().items_in(crate::store::WorkspaceId::MAIN).iter().map(|i| i.title.clone()).collect();
    assert_eq!(main_titles, ["a2.txt", "a.png"], "clearing Work must never touch Main items");

    h.act(|shelf, window, cx| shelf.switch_workspace(crate::store::WorkspaceId::MAIN, window, cx));
    let a2_id = h.id_of("a2.txt");
    let a_id = h.id_of("a.png");
    h.act(|shelf, _, cx| shelf.remove(&a2_id, cx));
    h.settle();
    h.act(|shelf, _, cx| shelf.toggle_stuck(&a_id, cx));
    h.settle();
    h.keys("ctrl-z");
    h.settle();
    assert_eq!(h.titles(), ["a.png", "a2.txt"], "unpinned restored item stays after pinned items");
}

#[gpui::test]
fn queued_ctrl_z_keeps_original_workspace_and_note_file_and_reports_unrecycle_failures(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        store.settings_mut().recycle = true;
        let first = kept(store, "first.png");
        store.add_paths(vec![first, sandbox.file("second.txt", "2")]);
        let work = store.create_workspace("Work").expect("work");
        store.select_workspace(work);
        store.add_paths(vec![sandbox.file("other.txt", "other")]);
        store.save().expect("save");
    });
    let work = h.read(|shelf| shelf.store.workspace());
    let other_id = h.id_of("other.txt");
    h.act(|shelf, _, cx| shelf.remove(&other_id, cx));
    h.settle();

    h.act(|shelf, window, cx| shelf.switch_workspace(crate::store::WorkspaceId::MAIN, window, cx));
    let first_id = h.id_of("first.png");
    let second_id = h.id_of("second.txt");
    h.pending(|shelf, window, cx| {
        shelf.remove(&second_id, cx);
        shelf.remove(&first_id, cx);
        shelf.undo_remove(cx);
        shelf.undo_remove(cx);
        shelf.switch_workspace(work, window, cx);
    });
    h.settle();
    assert!(h.titles().is_empty(), "Work must not undo its own removal when Ctrl+Z was pressed in Main");
    let main_titles: Vec<String> =
        h.saved().items_in(crate::store::WorkspaceId::MAIN).iter().map(|i| i.title.clone()).collect();
    assert_eq!(main_titles, ["first.png", "second.txt"], "both queued Ctrl+Z batches restored in Main");

    h.act(|shelf, window, cx| shelf.new_note(window, cx));
    let note_id = h.previewed().expect("note");
    h.cx.simulate_input("body");
    h.keys("escape");
    h.settle();
    let note_path = h.read(|shelf| shelf.store.item(&note_id).expect("note").path.clone());
    h.configure(|s| s.recycle = false);
    h.pending(|shelf, _, cx| {
        shelf.drop_items(&std::collections::HashSet::from([note_id.clone()]), cx);
        shelf.undo_remove(cx);
    });
    h.settle();
    assert!(note_path.exists(), "rapid delete + Ctrl+Z of a note must not lose its .txt file");
    assert_eq!(std::fs::read_to_string(&note_path).expect("note"), "body");

    h.configure(|s| s.recycle = true);
    h.act(|shelf, window, cx| shelf.switch_workspace(crate::store::WorkspaceId::MAIN, window, cx));
    let first_id = h.id_of("first.png");
    let first_path = h.read(|shelf| shelf.store.item(&first_id).expect("first").path.clone());
    h.act(|shelf, _, cx| shelf.remove(&first_id, cx));
    h.settle();
    let saved_bytes = h.fake.state().recycled_files.remove(&first_path).expect("recycled");
    h.keys("ctrl-z");
    h.settle();
    assert!(h.alert().is_some_and(|alert| alert.contains("first.png")), "missing Recycle Bin file shows alert");
    h.fake.state().recycled_files.insert(first_path.clone(), saved_bytes);
    h.keys("ctrl-z");
    h.settle();
    assert!(first_path.exists(), "retry Ctrl+Z restores the failed batch once the file is available");
}

#[gpui::test]
fn ctrl_z_unrecycle_does_not_auto_hide_an_unpinned_window(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |_, store, _| {
        let path = kept(store, "file.png");
        store.settings_mut().recycle = true;
        store.settings_mut().pinned = false;
        store.add_paths(vec![path]);
    });
    let id = h.ids().remove(0);
    h.act(|shelf, _, cx| shelf.remove(&id, cx));
    h.settle();
    h.pending(|shelf, _, cx| {
        shelf.undo_remove(cx);
        shelf.dismiss(false, cx);
    });
    h.settle();
    assert!(h.read_cx(|shelf, cx| shelf.shown(cx)), "focus loss during unrecycle must not hide Traydex");
    assert_eq!(h.titles(), ["file.png"]);
}

#[gpui::test]
fn clipped_item_detail_shows_tooltip_and_short_detail_does_not(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        let nested = sandbox.folder("very-long-directory-name-one/very-long-directory-name-two/final-folder");
        let deep = nested.join("photo.png");
        std::fs::write(&deep, "x").expect("write");
        let short = kept(store, "short.txt");
        store.add_paths(vec![deep, short]);
        store.add_text("hi".into()).expect("text");
    });
    let window = h.read(|shelf| shelf.window);
    h.cx.simulate_window_resize(window, size(px(540.), px(540.)));
    h.settle();
    h.refresh();
    let deep_id = h.id_of("photo.png");
    let text_id = h.id_of("hi");

    let deep_center = h.center(&format!("item-detail:{deep_id}"));
    h.cx.simulate_mouse_move(deep_center, None, Modifiers::default());
    h.elapse(Duration::from_millis(600));
    h.refresh();
    assert!(h.cx.debug_bounds("hint").is_some(), "shortened folder path shows full-path tooltip on hover");

    let text_center = h.center(&format!("item-detail:{text_id}"));
    h.cx.simulate_mouse_move(text_center, None, Modifiers::default());
    h.elapse(Duration::from_millis(600));
    h.refresh();
    assert!(h.cx.debug_bounds("hint").is_none(), "short detail that fits does not show a tooltip");

    h.act(|shelf, _, cx| shelf.toggle_layout(cx));
    h.refresh();
    let short_id = h.id_of("short.txt");
    let grid_detail = h.center(&format!("item-detail:{short_id}"));
    h.cx.simulate_mouse_move(grid_detail, None, Modifiers::default());
    h.elapse(Duration::from_millis(600));
    h.refresh();
    assert!(h.cx.debug_bounds("hint").is_some(), "clipped storage detail in grid card shows tooltip on hover");
}

fn drag_out(h: &mut Harness, key: &ItemId, end: DragEnd) {
    h.fake.state().drag_end = end;
    let origin = point(px(100.), px(100.));
    h.act(|shelf, window, cx| {
        shelf.press(key, &mouse_down(origin, 1), window, cx);
        shelf.track(&mouse_move(point(px(100.), px(140.)), Some(MouseButton::Left)), cx);
    });
    h.settle();
}

#[gpui::test]
fn cards_leave_after_a_drop_elsewhere_as_the_setting_and_ctrl_say(cx: &mut TestAppContext) {
    for (setting, end, leaves) in [
        (false, DragEnd::Left { ctrl: false }, false),
        (false, DragEnd::Left { ctrl: true }, true),
        (true, DragEnd::Left { ctrl: false }, true),
        (true, DragEnd::Left { ctrl: true }, false),
        (true, DragEnd::Stayed, false),
    ] {
        let mut h = open_with(cx, true, notes(&["a", "b"]));
        h.configure(|s| s.drag_removes = setting);
        let ids = h.ids();
        drag_out(&mut h, &ids[0], end);
        assert_eq!(!h.ids().contains(&ids[0]), leaves, "{setting}, {end:?}");
        assert!(h.ids().contains(&ids[1]));
        if leaves {
            h.act(|shelf, _, cx| shelf.undo_remove(cx));
            assert_eq!(h.ids(), ids, "Ctrl+Z puts the card back in its place");
        }
    }
}

#[gpui::test]
fn pinned_cards_and_notes_stay_after_dragging_out(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        store.add_paths(vec![sandbox.file("a.txt", "x"), sandbox.file("b.txt", "x")]);
        let (pinned, cited) = (store.items()[0].id.clone(), store.items()[1].id.clone());
        store.set_pinned(&HashSet::from([pinned]), true);
        let note = store.add_note();
        store.edit_text(&note, &store::mention::token(&cited, "b.txt"));
        store.settings_mut().drag_removes = true;
    });
    let ids = h.ids();
    for key in &ids {
        drag_out(&mut h, key, DragEnd::Left { ctrl: false });
    }
    assert_eq!(h.ids(), ids);
}

#[gpui::test]
fn a_stored_file_outlives_its_dragged_card_for_a_while(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |_, store, _| {
        let path = store.storage().unique("image", "png");
        std::fs::create_dir_all(path.parent().expect("content")).expect("folder");
        std::fs::write(&path, png(2, 2)).expect("picture");
        store.add_image(store.workspace(), path, "shot".into(), store::Origin::Shelf);
        store.settings_mut().drag_removes = true;
        store.settings_mut().recycle = false;
    });
    let id = h.ids().remove(0);
    let path = h.read(|shelf| shelf.store.item(&id).expect("card").path.clone());
    drag_out(&mut h, &id, DragEnd::Left { ctrl: false });
    assert!(h.ids().is_empty());
    h.elapse(Duration::from_secs(60));
    assert!(path.exists(), "the other app may still be reading it");
    h.elapse(Duration::from_secs(600));
    assert!(!path.exists(), "the storage doesn't grow");
}
