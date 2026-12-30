use super::*;
use crate::store::WorkspaceId;
use crate::system::Offer;
use gpui::{ScrollDelta, ScrollWheelEvent};

fn create(h: &mut Harness, name: &str) -> WorkspaceId {
    click(h, "workspace");
    click(h, "workspace-new");
    h.cx.simulate_input(name);
    h.keys("enter");
    h.read(|shelf| {
        let id = shelf.store.workspace();
        assert_eq!(shelf.store.workspace_name(id), Some(name));
        id
    })
}

fn scroll(h: &mut Harness, mark: &str, lines: f32) {
    let position = h.center(mark);
    h.cx.simulate_event(ScrollWheelEvent {
        position,
        delta: ScrollDelta::Lines(point(0., lines)),
        ..Default::default()
    });
    h.settle();
}

#[gpui::test]
fn workspace_wheel_wraps_only_over_the_name_and_remembers_the_choice(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["main"]));
    h.configure(|settings| settings.brand = Brand::Hidden);
    scroll(&mut h, "workspace", -3.);
    assert_eq!(h.titles(), ["main"]);
    let first = create(&mut h, "Личное");
    h.act(|shelf, _, cx| shelf.ingest(Payload::Text("one".into()), cx));
    let second = create(&mut h, "Проект 2");
    assert!(h.titles().is_empty());
    scroll(&mut h, "caption", 3.);
    assert_eq!(h.read(|shelf| shelf.store.workspace()), second);
    scroll(&mut h, "workspace", -3.);
    assert_eq!(h.titles(), ["main"]);
    h.keys("ctrl-a");
    scroll(&mut h, "workspace", 3.);
    assert!(h.selected().is_empty());
    assert_eq!(h.read(|shelf| shelf.store.workspace()), second);
    scroll(&mut h, "workspace", 3.);
    assert_eq!(h.saved().workspace(), first);
    assert_eq!(h.titles(), ["one"]);
    click(&mut h, "workspace");
    click(&mut h, interned(&format!("workspace-pick:{second}")));
    assert_eq!(h.saved().workspace(), second);
}

#[gpui::test]
fn workspace_names_are_editable_and_deletion_moves_cards_only_after_confirmation(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["original"]));
    let id = create(&mut h, "Inbox");
    h.act(|shelf, _, cx| shelf.ingest(Payload::Text("keep".into()), cx));
    click(&mut h, "workspace");
    h.keys("f2");
    h.cx.simulate_input("Research");
    h.keys("enter");
    assert_eq!(h.saved().workspace_name(id), Some("Research"));
    click(&mut h, "workspace-new");
    h.cx.simulate_input("research");
    h.keys("enter");
    assert_eq!(h.saved().workspaces().len(), 2);
    h.keys("escape delete");
    assert!(h.cx.debug_bounds("workspace-confirm").is_some());
    click(&mut h, "workspace-cancel");
    assert_eq!(h.saved().workspace(), id);
    h.keys("delete");
    click(&mut h, "workspace-confirm");
    assert_eq!(h.sorted_titles(), ["keep", "original"]);
    assert_eq!(h.saved().workspace(), WorkspaceId::MAIN);
    assert_eq!(h.saved().workspaces().len(), 1);
    click(&mut h, "workspace");
    h.keys("delete");
    assert!(h.cx.debug_bounds("workspace-confirm").is_none());
}

#[gpui::test]
fn deleting_a_workspace_can_also_remove_all_of_its_contents(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["main"]));
    let id = create(&mut h, "Scratch");
    let folder = h.sandbox.folder("temp-watch");
    h.act(|shelf, _, cx| {
        shelf.ingest(Payload::Text("discard".into()), cx);
        shelf.store.watch(folder);
        shelf.schedule_scans(cx);
    });
    click(&mut h, "workspace");
    h.keys("delete");
    assert!(h.cx.debug_bounds("workspace-removal").is_some());
    assert!(h.cx.debug_bounds("switch:workspace-delete-contents").is_some());
    click(&mut h, "workspace-removal");
    click(&mut h, "workspace-confirm");
    assert_eq!(h.titles(), ["main"]);
    let saved = h.saved();
    assert_eq!(saved.workspace(), WorkspaceId::MAIN);
    assert!(saved.all_watched().is_empty());
    assert!(saved.workspace_name(id).is_none());
}

#[gpui::test]
fn new_workspaces_copy_main_tiles_even_when_created_from_a_customized_workspace(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    let first = h.tile(0);
    let extra = add_tile(&mut h, actions::Kind::CopyPath);
    h.act(|shelf, _, cx| {
        shelf.set_icon_only(extra, true, cx);
        shelf.move_tile(extra, first, cx);
    });
    let work = create(&mut h, "Work");
    assert!(h.read(|shelf| {
        shelf
            .tiles
            .iter()
            .next()
            .is_some_and(|tile| matches!(tile.action.kind, actions::Kind::CopyPath) && tile.action.icon_only)
    }));
    let local = h.tile(0);
    h.act(|shelf, _, cx| {
        shelf.remove_action(local, cx);
        shelf.toggle_page(Page::Actions, cx);
    });
    let other = create(&mut h, "Personal");
    assert!(h.read(|shelf| shelf.page() == Page::Actions));
    let saved = h.saved();
    assert_eq!(saved.workspace(), other);
    let mut tiles = actions::Tiles::new(h.sandbox.storage());
    tiles.load_workspaces(&saved, &*h.fake).expect("reload workspace tiles");
    let slot = Action::new(actions::Kind::CopyPath).slot();
    assert!(tiles.find(&slot).is_some());
    assert!(tiles.disabled().is_empty());
    tiles.switch_workspace(work);
    assert!(tiles.find(&slot).is_none());
    assert_eq!(tiles.disabled().len(), 1);
    tiles.switch_workspace(WorkspaceId::MAIN);
    assert!(tiles.find(&slot).is_some());
}

#[gpui::test]
fn corrupt_workspace_tiles_are_set_aside_without_losing_the_shelf(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        let other = store.create_workspace("Work").expect("workspace");
        store.select_workspace(other);
        store.add_text("kept".into()).expect("text");
        store.save().expect("save");
        sandbox.file("root/workspace-actions.json", "{ broken");
        *store = sandbox.store();
    });
    assert!(h.alert().is_some_and(|alert| alert.contains("workspace-actions.json")));
    assert_eq!(h.titles(), ["kept"]);
    assert_eq!(
        std::fs::read_to_string(h.sandbox.join("root/workspace-actions.broken.json")).expect("backup"),
        "{ broken"
    );
    assert!(!h.read(|shelf| shelf.tiles.is_empty()));
}

#[gpui::test]
fn results_arrive_in_the_workspace_that_started_the_action(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    let tile = add_tile(&mut h, actions::Kind::CopyPath);
    let id = create(&mut h, "Other");
    let file = h.sandbox.file("docs/name.txt", "contents");
    h.pending(|shelf, window, cx| {
        shelf.switch_workspace(WorkspaceId::MAIN, window, cx);
        shelf.perform(tile, Payload::Paths(vec![file.clone()]), cx);
        shelf.switch_workspace(id, window, cx);
        shelf.ingest(Payload::Text("still here".into()), cx);
    });
    h.settle();
    assert_eq!(h.titles(), ["still here"]);
    let saved = h.saved();
    assert_eq!(saved.workspace(), id);
    let original = saved.items_in(WorkspaceId::MAIN);
    assert_eq!(original.len(), 1);
    assert_eq!(original[0].text.as_deref(), file.to_str());
}

fn drag_to(h: &mut Harness, point: Point<Pixels>) {
    h.send(Event::Pointer(f32::from(point.x), f32::from(point.y)));
}

fn drag_over(h: &mut Harness, mark: &str) {
    let target = h.center(mark);
    drag_to(h, target);
}

#[gpui::test]
fn drag_dwell_on_workspace_trigger_opens_menu(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    h.send(Event::Hover(true));
    let trigger = h.center("workspace");
    drag_to(&mut h, trigger);
    h.elapse(Duration::from_millis(200));
    assert!(h.cx.debug_bounds("workspace-menu").is_none(), "menu waits for dwell before opening");
    drag_over(&mut h, "caption");
    h.elapse(Duration::from_millis(300));
    assert!(h.cx.debug_bounds("workspace-menu").is_none(), "leaving trigger cancels dwell");

    drag_to(&mut h, trigger);
    h.elapse(Duration::from_millis(200));
    drag_to(&mut h, point(trigger.x + px(1.), trigger.y));
    h.elapse(Duration::from_millis(200));
    assert!(h.cx.debug_bounds("workspace-menu").is_some(), "small jitter inside trigger does not reset dwell");
}

#[gpui::test]
fn holding_a_drag_over_new_workspace_creates_one_and_drops_go_there(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    let expected = h.read(|shelf| shelf.store.suggested_workspace());
    h.send(Event::Hover(true));
    h.send(Event::Offer(Offer::Text));
    drag_over(&mut h, "workspace");
    h.elapse(Duration::from_millis(400));
    drag_over(&mut h, "workspace-new");
    h.elapse(Duration::from_millis(500));
    assert_eq!(h.saved().workspaces().len(), 1, "creating takes a longer hold than switching");
    drag_over(&mut h, "workspace");
    h.elapse(Duration::from_millis(500));
    assert_eq!(h.saved().workspaces().len(), 1, "leaving the button cancels it");
    drag_over(&mut h, "workspace-new");
    h.elapse(Duration::from_millis(650));
    let id = h.saved().workspace();
    assert!(!id.is_main());
    assert_eq!(h.saved().workspace_name(id), Some(expected.as_str()));
    let zone = h.cx.debug_bounds("drop-zone").expect("drop zone");
    drag_to(&mut h, point(zone.right() - px(8.), zone.bottom() - px(8.)));
    h.send(Event::Drop(Payload::Text("delivered".into())));
    assert_eq!(h.saved().items_in(id).len(), 1);
}

#[gpui::test]
fn staying_on_new_workspace_creates_only_one_until_the_cursor_leaves(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    for index in 0..12 {
        create(&mut h, &format!("Work {index}"));
    }
    let count = h.saved().workspaces().len();
    h.send(Event::Hover(true));
    drag_over(&mut h, "workspace");
    h.elapse(Duration::from_millis(400));
    let button = h.center("workspace-new");
    for _ in 0..4 {
        drag_to(&mut h, button);
        h.elapse(Duration::from_millis(650));
    }
    assert_eq!(h.saved().workspaces().len(), count + 1);
    drag_over(&mut h, "workspace");
    drag_to(&mut h, button);
    h.elapse(Duration::from_millis(650));
    assert_eq!(h.saved().workspaces().len(), count + 2, "coming back creates another");
}

#[gpui::test]
fn drag_dwell_switches_workspaces_keeps_menu_anchored_and_closes_on_drop_target(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    let short = create(&mut h, "A");
    let long = create(&mut h, "Очень длинная рабочая область");
    h.act(|shelf, window, cx| shelf.switch_workspace(short, window, cx));

    h.send(Event::Hover(true));
    h.send(Event::Offer(Offer::Text));
    drag_over(&mut h, "workspace");
    h.elapse(Duration::from_millis(400));
    let initial_left = h.cx.debug_bounds("workspace-menu").expect("menu opened").left();

    drag_over(&mut h, interned(&format!("workspace-pick:{long}")));
    assert!(h.read(|shelf| shelf.session().look().over.is_none()), "targets behind menu stay inactive");
    h.elapse(Duration::from_millis(400));
    assert_eq!(h.saved().workspace(), long);
    let menu = h.cx.debug_bounds("workspace-menu").expect("menu stays open after switching");
    assert_eq!(menu.left(), initial_left, "menu does not jump horizontally when workspace name length changes");

    drag_over(&mut h, interned(&format!("workspace-pick:{short}")));
    h.elapse(Duration::from_millis(400));
    assert_eq!(h.saved().workspace(), short);
    assert!(h.cx.debug_bounds("workspace-menu").is_some());

    let zone = h.cx.debug_bounds("drop-zone").expect("drop zone");
    let drop_point = point(zone.right() - px(8.), zone.bottom() - px(8.));
    assert!(!menu.contains(&drop_point), "pick a point on the drop zone outside the menu");
    drag_to(&mut h, drop_point);
    assert!(h.cx.debug_bounds("workspace-menu").is_none(), "moving onto drop zone closes menu immediately");
    assert_eq!(h.read(|shelf| shelf.session().look().over), Some(Target::Shelf));

    h.send(Event::Drop(Payload::Text("delivered".into())));
    assert_eq!(h.saved().items_in(short).len(), 1);
    assert_eq!(h.saved().items_in(long).len(), 0);
}

#[gpui::test]
fn dropping_on_workspace_menu_or_leaving_window_closes_menu_without_dropping(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    let other = create(&mut h, "Work");
    h.send(Event::Hover(true));
    drag_over(&mut h, "workspace");
    h.elapse(Duration::from_millis(400));
    drag_over(&mut h, interned(&format!("workspace-pick:{other}")));
    h.send(Event::Drop(Payload::Text("ignored".into())));
    assert!(h.cx.debug_bounds("workspace-menu").is_none());
    assert!(h.titles().is_empty(), "dropping on the menu itself must not add to the shelf");

    h.send(Event::Hover(true));
    drag_over(&mut h, "workspace");
    h.elapse(Duration::from_millis(400));
    assert!(h.cx.debug_bounds("workspace-menu").is_some());
    h.send(Event::Hover(false));
    assert!(h.cx.debug_bounds("workspace-menu").is_none(), "leaving the window closes the drag menu");
}

#[gpui::test]
fn drag_workspace_menu_closes_on_shelf_area_without_action_tiles(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    let ids: Vec<_> = h.read(|shelf| shelf.tiles.iter().map(|tile| tile.id).collect());
    for id in ids {
        h.act(|shelf, _, cx| shelf.remove_action(id, cx));
    }
    let work = create(&mut h, "Work");
    h.act(|shelf, window, cx| shelf.switch_workspace(WorkspaceId::MAIN, window, cx));

    h.send(Event::Hover(true));
    drag_over(&mut h, "workspace");
    h.elapse(Duration::from_millis(400));
    let menu = h.cx.debug_bounds("workspace-menu").expect("menu opened");

    drag_over(&mut h, interned(&format!("workspace-pick:{work}")));
    h.elapse(Duration::from_millis(400));
    assert_eq!(h.saved().workspace(), work);
    assert!(h.cx.debug_bounds("workspace-menu").is_some());

    let area = h.cx.debug_bounds("drop-area").expect("drop area");
    let drop_point = point(area.right() - px(10.), area.bottom() - px(10.));
    assert!(!menu.contains(&drop_point));
    drag_to(&mut h, drop_point);
    assert!(h.cx.debug_bounds("workspace-menu").is_none(), "moving onto tile-less shelf closes menu");
    h.send(Event::Drop(Payload::Text("in work".into())));
    assert_eq!(h.saved().items_in(work).len(), 1);
    assert_eq!(h.saved().items_in(WorkspaceId::MAIN).len(), 0);
}

#[gpui::test]
fn dragging_shelf_cards_onto_another_workspace_moves_them_and_deduplicates_files(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    let shared = h.sandbox.file("shared.txt", "same");
    let unique = h.sandbox.file("unique.txt", "only");
    let work = create(&mut h, "Work");
    h.act(|shelf, _, cx| {
        shelf.store.add_paths(vec![shared.clone()]);
        shelf.items_changed(cx);
    });
    h.act(|shelf, window, cx| shelf.switch_workspace(WorkspaceId::MAIN, window, cx));
    h.act(|shelf, _, cx| {
        shelf.store.add_paths(vec![shared.clone(), unique.clone()]);
        let ids: Vec<_> = shelf.store.items().iter().map(|i| i.id.clone()).collect();
        shelf.toggle_stuck(&ids[0], cx);
        shelf.items_changed(cx);
    });
    let list = h.center("items");
    h.act(|shelf, _, cx| {
        shelf.press_all(&mouse_down(list, 1));
        shelf.track(&mouse_move(point(list.x, list.y + px(40.)), Some(MouseButton::Left)), cx);
    });
    h.fake.state().exporting = true;
    h.fake.state().inside = true;
    assert!(h.cx.debug_bounds("drop-zone").is_none(), "same workspace has no shelf drop zone");

    dwell_workspace(&mut h, work);
    assert_eq!(h.saved().workspace(), work);

    let zone = h.cx.debug_bounds("drop-zone").expect("drop zone appears for another workspace");
    let drop_point = point(zone.right() - px(8.), zone.bottom() - px(8.));
    drag_to(&mut h, drop_point);
    assert_eq!(h.fake.calls().last(), Some(&Call::Reject(false)));
    finish_export_drop(&mut h);

    let saved = h.saved();
    assert!(saved.items_in(WorkspaceId::MAIN).is_empty(), "moved cards left the source workspace");
    let moved = saved.items_in(work);
    assert_eq!(moved.len(), 2, "duplicate file merged while unique file moved");
    assert!(moved.iter().any(|item| item.path == shared && item.pinned), "pin state preserved on merge");
    assert!(moved.iter().any(|item| item.path == unique));
}

fn dwell_workspace(h: &mut Harness, work: WorkspaceId) {
    drag_over(h, "workspace");
    h.elapse(Duration::from_millis(400));
    drag_over(h, interned(&format!("workspace-pick:{work}")));
    h.elapse(Duration::from_millis(400));
}

fn finish_export_drop(h: &mut Harness) {
    h.send(Event::DropBack);
    h.fake.state().exporting = false;
    h.send(Event::ExportEnd);
}

fn drag_card_to_workspace(h: &mut Harness, id: &ItemId, work: WorkspaceId, tile: Option<TileId>) {
    let card = h.center(interned(&format!("item:{id}")));
    h.act(|shelf, window, cx| {
        shelf.press(id, &mouse_down(card, 1), window, cx);
        shelf.track(&mouse_move(point(card.x, card.y + px(40.)), Some(MouseButton::Left)), cx);
    });
    h.fake.state().exporting = true;
    h.fake.state().inside = true;
    dwell_workspace(h, work);
    match tile {
        Some(tile) => {
            let index = h.read(|shelf| shelf.tiles.iter().position(|each| each.id == tile)).expect("listed");
            drag_over(h, interned(&format!("drop-tile:{index}")));
        }
        None => {
            let zone = h.cx.debug_bounds("drop-zone").expect("drop zone");
            drag_to(h, point(zone.right() - px(8.), zone.bottom() - px(8.)));
        }
    }
    finish_export_drop(h);
}

#[gpui::test]
fn right_clicking_workspace_returns_to_shelf_along_breadcrumbs(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    h.act(|shelf, _, cx| shelf.toggle_page(Page::Actions, cx));
    assert_eq!(h.read(|shelf| shelf.page()), Page::Actions);
    let trigger = h.center("workspace");
    h.cx.simulate_mouse_down(trigger, MouseButton::Right, Modifiers::none());
    assert_eq!(h.read(|shelf| shelf.page()), Page::Shelf);

    let tile = h.tile(0);
    h.act(|shelf, window, cx| shelf.open_editor(tile, None, window, cx));
    assert_eq!(h.read(|shelf| shelf.page()), Page::Edit);
    let trigger = h.center("workspace");
    h.cx.simulate_mouse_down(trigger, MouseButton::Right, Modifiers::none());
    assert_eq!(h.read(|shelf| shelf.page()), Page::Shelf);

    click(&mut h, "workspace");
    assert!(h.cx.debug_bounds("workspace-menu").is_some());
    let trigger = h.center("workspace");
    h.cx.simulate_mouse_down(trigger, MouseButton::Right, Modifiers::none());
    assert!(h.cx.debug_bounds("workspace-menu").is_none());

    h.act(|shelf, _, cx| shelf.toggle_page(Page::Settings, cx));
    assert_eq!(h.read(|shelf| shelf.page()), Page::Settings);
    let home = h.center("home");
    h.cx.simulate_mouse_down(home, MouseButton::Right, Modifiers::none());
    assert_eq!(h.read(|shelf| shelf.page()), Page::Shelf);
}

#[gpui::test]
fn moving_a_note_preserves_shared_attachments_in_source_and_rewrites_moved_links(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    let report = h.sandbox.file("report.txt", "shared");
    let work = create(&mut h, "Work");
    h.act(|shelf, window, cx| shelf.switch_workspace(WorkspaceId::MAIN, window, cx));
    h.act(|shelf, _, cx| {
        shelf.store.add_paths(vec![report.clone()]);
        shelf.items_changed(cx);
    });
    let report_id = h.id_of("report.txt");
    let token = store::mention::token(&report_id, "report.txt");
    let (note_a, note_b) = h.act(|shelf, _, cx| {
        let a = shelf.store.add_note();
        shelf.store.edit_text(&a, &format!("first {token}"));
        let b = shelf.store.add_note();
        shelf.store.edit_text(&b, &format!("second {token}"));
        shelf.items_changed(cx);
        (a, b)
    });

    h.act(|shelf, _, cx| shelf.set_filter(Filter::Notes, cx));
    drag_card_to_workspace(&mut h, &note_a, work, None);

    let saved = h.saved();
    let main_items = saved.items_in(WorkspaceId::MAIN);
    assert!(main_items.iter().any(|i| i.id == note_b), "second note stays in Main");
    assert!(main_items.iter().any(|i| i.id == report_id), "shared attachment stays in Main for remaining note");

    let work_items = saved.items_in(work);
    let moved_note = work_items.iter().find(|i| i.id == note_a).expect("first note moved to Work");
    let work_report = work_items.iter().find(|i| i.path == report).expect("attachment available in Work");
    assert_eq!(moved_note.attachment_ids(), vec![work_report.id.clone()], "moved note links to Work's card");
}

#[gpui::test]
fn moving_a_single_duplicate_stays_on_all_tab_and_cross_workspace_to_note_attaches_file(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    let dup = h.sandbox.file("dup.txt", "same");
    let other = h.sandbox.file("other.txt", "extra");
    let work = create(&mut h, "Work");
    let note_tile = add_tile(&mut h, actions::Kind::Note);
    h.act(|shelf, _, cx| {
        shelf.store.add_paths(vec![dup.clone()]);
        shelf.items_changed(cx);
    });
    h.act(|shelf, window, cx| shelf.switch_workspace(WorkspaceId::MAIN, window, cx));
    h.act(|shelf, _, cx| {
        shelf.store.add_paths(vec![dup.clone(), other.clone()]);
        shelf.items_changed(cx);
    });
    let dup_id = h.id_of("dup.txt");
    drag_card_to_workspace(&mut h, &dup_id, work, None);
    assert!(h.read(|shelf| shelf.filter() == Filter::All), "moving a single duplicate file must stay on All tab");

    h.act(|shelf, window, cx| shelf.switch_workspace(WorkspaceId::MAIN, window, cx));
    let other_id = h.id_of("other.txt");
    drag_card_to_workspace(&mut h, &other_id, work, Some(note_tile));
    let opened = h.previewed().expect("note opened in Work");
    let work_other = h
        .read(|shelf| shelf.store.items().iter().find(|i| i.path == other).map(|i| i.id.clone()))
        .expect("file added to Work");
    let text = h.read(|shelf| shelf.store.item(&opened).and_then(|i| i.text.clone())).unwrap_or_default();
    assert!(text.contains(&store::mention::token(&work_other, "other.txt")));
}
