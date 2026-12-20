use super::*;
use crate::store::WorkspaceId;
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
