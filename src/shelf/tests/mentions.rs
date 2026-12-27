use super::*;
use crate::textarea::AreaEvent;
use std::collections::HashSet;

const REPORT: &str = "отчёт за май.pdf";

fn files(names: &'static [&'static str]) -> impl FnOnce(&Sandbox, &mut Store, &Fake) {
    move |sandbox, store, _| {
        store.add_text("купить хлеб".into()).expect("text");
        let note = store.add_note();
        store.edit_text(&note, "старая заметка");
        store.add_paths(names.iter().map(|name| sandbox.file(name, "x")).collect());
    }
}

fn cursor(h: &mut Harness) -> usize {
    let area = h.note_area();
    h.cx.update(|_, cx| area.read(cx).cursor())
}

fn hits(h: &mut Harness) -> Option<Vec<ItemId>> {
    h.read(|shelf| shelf.note().and_then(|note| note.picker.as_ref()).map(|picker| picker.hits.clone()))
}

fn mention_report(h: &mut Harness) -> (ItemId, ItemId) {
    let report = h.id_of(REPORT);
    h.act(|shelf, window, cx| shelf.new_note(window, cx));
    let note = h.previewed().expect("the new note is open");
    h.cx.simulate_input("см. @отч");
    h.settle();
    h.keys("enter");
    (note, report)
}

fn send_area(h: &mut Harness, event: AreaEvent) {
    h.act(|shelf, window, cx| shelf.area_event(&event, window, cx));
}

#[gpui::test]
fn typing_at_offers_matching_cards_and_enter_saves_a_mention(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, files(&["список.txt", REPORT]));
    let report = h.id_of(REPORT);
    h.act(|shelf, window, cx| shelf.new_note(window, cx));
    h.cx.simulate_input("см. @");
    h.settle();
    let offered = hits(&mut h).expect("the list is open");
    let titles: Vec<String> =
        offered.iter().map(|id| h.read(|shelf| shelf.store.item(id).expect("card").title.clone())).collect();
    assert_eq!(
        titles,
        ["список.txt", REPORT, "купить хлеб"],
        "every card but notes is offered, newest first, texts included"
    );
    h.cx.simulate_input("отч");
    h.settle();
    assert_eq!(hits(&mut h).and_then(|hits| hits.first().cloned()), Some(report.clone()));
    h.keys("enter");
    assert_eq!(hits(&mut h), None);
    assert_eq!(h.read(|shelf| shelf.page()), Page::Preview, "Enter picked the card and did not close the note");
    h.keys("escape");
    let saved = h.saved();
    let note = saved.items().first().expect("the note is saved");
    assert_eq!(note.text.as_deref(), Some(format!("см. {} ", store::mention::token(&report, REPORT)).as_str()));
    assert_eq!(note.title, format!("см. @{REPORT}"));
    assert_eq!(h.read(|shelf| shelf.catalog.citing(&report).to_vec()), vec![note.id.clone()]);
}

#[gpui::test]
fn a_mention_opens_its_card_and_escape_comes_back_to_the_same_place(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, files(&[REPORT]));
    let (note, report) = mention_report(&mut h);
    let at = cursor(&mut h);
    send_area(&mut h, AreaEvent::Open { id: report.clone(), reveal: false });
    assert_eq!(h.previewed(), Some(report));
    assert!(h.read(|shelf| shelf.preview().is_some_and(|preview| preview.back.is_some())));
    h.keys("escape");
    assert_eq!(h.previewed(), Some(note));
    assert_eq!(cursor(&mut h), at);
    h.keys("escape");
    assert_eq!(h.read(|shelf| shelf.page()), Page::Shelf);
}

#[gpui::test]
fn ctrl_click_on_a_mention_shows_the_card_on_the_shelf(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, files(&["другое", REPORT]));
    let (_, report) = mention_report(&mut h);
    send_area(&mut h, AreaEvent::Open { id: report, reveal: true });
    assert_eq!(h.read(|shelf| shelf.page()), Page::Shelf);
    assert_eq!(h.selected(), [REPORT]);
}

#[gpui::test]
fn a_mention_of_a_removed_card_says_so_and_keeps_the_note_open(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, files(&[REPORT]));
    let (note, report) = mention_report(&mut h);
    h.act(|shelf, _, cx| {
        shelf.store.remove(&std::collections::HashSet::from([report.clone()]));
        shelf.items_changed(cx);
    });
    send_area(&mut h, AreaEvent::Open { id: report, reveal: false });
    assert_eq!(h.previewed(), Some(note));
    assert_eq!(h.alert().as_deref(), Some(tr().mention_gone));
}

#[gpui::test]
fn removing_a_mentioned_card_asks_first_unless_its_notes_go_too(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, files(&[REPORT]));
    let (note, report) = mention_report(&mut h);
    h.keys("escape");
    h.act(|shelf, _, cx| shelf.remove(&report, cx));
    assert!(h.read(|shelf| matches!(&shelf.confirming, Some(Confirm::Remove(keys)) if keys.contains(&report))));
    h.keys("escape");
    assert!(h.read(|shelf| shelf.store.item(&report).is_some()), "cancelling keeps the card");
    h.act(|shelf, _, cx| {
        shelf.toggle(&report, cx);
        shelf.toggle(&note, cx);
        shelf.remove_selected(cx);
    });
    assert!(h.read(|shelf| shelf.confirming.is_none()), "no note is left with a broken link");
    assert!(h.read(|shelf| shelf.store.item(&report).is_none() && shelf.store.item(&note).is_none()));
}

#[gpui::test]
fn files_pasted_or_dropped_into_a_note_land_on_the_shelf_and_in_the_text(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    let invoice = h.sandbox.file("счёт мой.pdf", "x");
    let photo = h.sandbox.file("фото.png", png(2, 2));
    h.fake.state().pasted.push_back(Ok(Payload::Paths(vec![invoice.clone()])));
    h.act(|shelf, window, cx| shelf.new_note(window, cx));
    h.cx.simulate_input("Счёт:");
    h.keys("ctrl-v");
    h.send(Event::Drop(Payload::Paths(vec![photo.clone()])));
    assert_eq!(h.read(|shelf| shelf.page()), Page::Preview, "the note stays open");
    let invoice_id = h.read(|shelf| shelf.store.items().iter().find(|item| item.path == invoice).map(|i| i.id.clone()));
    let photo_id = h.read(|shelf| shelf.store.items().iter().find(|item| item.path == photo).map(|i| i.id.clone()));
    let (invoice_id, photo_id) = (invoice_id.expect("pasted file"), photo_id.expect("dropped file"));
    let expected = format!(
        "Счёт: {} {} ",
        store::mention::token(&invoice_id, "счёт мой.pdf"),
        store::mention::token(&photo_id, "фото.png")
    );
    let area = h.note_area();
    assert_eq!(h.cx.update(|_, cx| area.read(cx).text()), expected);
}

#[gpui::test]
fn a_mentioned_card_leads_back_to_its_note(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, files(&[REPORT]));
    let (note, report) = mention_report(&mut h);
    h.keys("escape");
    h.act(|shelf, window, cx| shelf.open_citing(&report, window, cx));
    assert_eq!(h.previewed(), Some(note));
    assert_eq!(cursor(&mut h), "см. ".len() + '\u{E000}'.len_utf8());
}

#[gpui::test]
fn dragging_a_mention_drags_its_card(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, files(&[REPORT]));
    let (_, report) = mention_report(&mut h);
    send_area(&mut h, AreaEvent::Press { id: report.clone(), position: point(px(10.), px(10.)) });
    h.act(|shelf, _, cx| shelf.track(&mouse_move(point(px(10.), px(80.)), Some(MouseButton::Left)), cx));
    h.settle();
    assert_eq!(h.count(&Call::Drag(vec![report])), 1);
}

#[gpui::test]
fn the_list_of_cards_appears_under_the_at_sign(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, files(&["другое", REPORT]));
    h.act(|shelf, window, cx| shelf.new_note(window, cx));
    h.cx.simulate_input("см. @");
    h.settle();
    h.cx.run_until_parked();
    let area = h.note_area();
    let anchor = h.cx.update(|_, cx| area.read(cx).anchor());
    assert!(anchor.is_some(), "the @ is laid out");
    let menu = h.cx.debug_bounds("mention-menu").expect("the list is shown");
    let rows = (0..2).filter(|index| h.cx.debug_bounds(interned(&format!("mention-pick:{index}"))).is_some()).count();
    assert_eq!(rows, 2);
    let note = h.cx.debug_bounds("note").expect("note");
    assert!(menu.top() > note.top() && menu.left() >= note.left(), "{menu:?} inside {note:?}");
}

#[gpui::test]
fn hovering_a_mention_shows_its_card_after_a_short_pause(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, files(&[REPORT]));
    let (_, report) = mention_report(&mut h);
    let bounds = gpui::Bounds::new(point(px(40.), px(60.)), size(px(80.), px(16.)));
    let shown =
        |h: &mut Harness| h.read(|shelf| shelf.note().and_then(|note| note.peek.as_ref()).map(|peek| peek.id.clone()));
    send_area(&mut h, AreaEvent::Hover(Some(crate::textarea::Peek { id: report.clone(), bounds })));
    assert_eq!(shown(&mut h), None, "a passing cursor shows nothing");
    h.elapse(Duration::from_millis(400));
    assert_eq!(shown(&mut h), Some(report));
    h.cx.run_until_parked();
    let card = h.cx.debug_bounds("mention-peek").expect("the card is shown");
    assert_eq!(card.left(), bounds.left(), "the card starts exactly at the mention's left edge");
    assert!(card.top() > bounds.bottom(), "{card:?} opens below {bounds:?}");
    send_area(&mut h, AreaEvent::Hover(None));
    assert_eq!(shown(&mut h), None);
}

#[gpui::test]
fn the_card_of_a_picture_follows_its_proportions(cx: &mut TestAppContext) {
    let sides = [("wide.png", 800, 200), ("tall.png", 200, 800), ("tiny.png", 24, 16)];
    let mut h = open_with(cx, true, move |sandbox, store, _| {
        store.add_paths(sides.iter().map(|(name, width, height)| sandbox.file(name, png(*width, *height))).collect());
    });
    let ids = sides.map(|(name, ..)| h.id_of(name));
    h.act(|shelf, window, cx| shelf.new_note(window, cx));
    let bounds = gpui::Bounds::new(point(px(40.), px(60.)), size(px(80.), px(16.)));
    for ((name, width, height), id) in sides.into_iter().zip(ids) {
        send_area(&mut h, AreaEvent::Hover(Some(crate::textarea::Peek { id, bounds })));
        h.elapse(Duration::from_millis(400));
        h.settle();
        h.cx.run_until_parked();
        let card = h.cx.debug_bounds("mention-peek").expect("the card is shown");
        let picture = h.cx.debug_bounds("mention-peek-picture").expect("the picture is shown");
        let (shown, real) = (picture.size.width / picture.size.height, width as f32 / height as f32);
        assert!((shown / real - 1.).abs() < 0.03, "{name}: {picture:?} keeps the proportions {real}");
        assert!(picture.size.width <= px(width as f32), "{name}: {picture:?} isn't enlarged");
        assert!(picture.left() >= card.left() && picture.right() <= card.right(), "{name}: {picture:?} in {card:?}");
        assert!(card.size.width <= px(300.) && card.size.height <= px(210.), "{name}: {card:?} stays compact");
        send_area(&mut h, AreaEvent::Hover(None));
    }
}

#[gpui::test]
fn a_long_list_scrolls_to_the_chosen_card(cx: &mut TestAppContext) {
    const MANY: &[&str] = &["a1", "a2", "a3", "a4", "a5", "a6", "a7", "a8", "a9", "a10", "a11", "a12"];
    let mut h = open_with(cx, true, files(MANY));
    h.act(|shelf, window, cx| shelf.new_note(window, cx));
    h.cx.simulate_input("@");
    h.settle();
    h.cx.run_until_parked();
    let list = h.cx.debug_bounds("mention-list").expect("the list is shown");
    let window = h.cx.update(|window, _| window.viewport_size());
    assert!(list.size.height < window.height / 2., "{list:?} shows a few rows, not all twelve");
    h.keys("down down down down down down down down down down");
    h.cx.run_until_parked();
    let chosen = h.cx.debug_bounds("mention-pick:10").expect("the chosen row");
    let list = h.cx.debug_bounds("mention-list").expect("the list is shown");
    assert!(chosen.top() >= list.top() && chosen.bottom() <= list.bottom(), "{chosen:?} is scrolled into {list:?}");
}

#[gpui::test]
fn the_card_under_the_mouse_becomes_the_only_chosen_one(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, files(&["список.txt", REPORT]));
    h.act(|shelf, window, cx| shelf.new_note(window, cx));
    h.cx.simulate_input("@");
    h.settle();
    let chosen = |h: &mut Harness| h.read(|shelf| shelf.note().and_then(|note| note.picker.as_ref()).map(|p| p.chosen));
    assert_eq!(chosen(&mut h), Some(0));
    h.act(|shelf, _, cx| shelf.point_pick(1, cx));
    assert_eq!(chosen(&mut h), Some(1));
    h.keys("enter");
    let area = h.note_area();
    let report = h.id_of(REPORT);
    assert_eq!(h.cx.update(|_, cx| area.read(cx).text()), format!("{} ", store::mention::token(&report, REPORT)));
}

#[gpui::test]
fn the_wheel_turns_the_preview_link_through_every_note_that_mentions_the_card(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, files(&[REPORT]));
    let (first, report) = mention_report(&mut h);
    h.keys("escape");
    let (second, _) = mention_report(&mut h);
    h.keys("escape");
    h.act(|shelf, window, cx| shelf.show_preview(report.clone(), window, cx));
    h.cx.run_until_parked();
    let bar = h.center("preview-cited");
    h.cx.simulate_event(gpui::ScrollWheelEvent {
        position: bar,
        delta: gpui::ScrollDelta::Lines(point(0., -1.)),
        ..Default::default()
    });
    h.settle();
    click(&mut h, "preview-cited");
    assert_eq!(h.previewed(), Some(first), "the newest note comes first, one notch down shows the older one");
    h.act(|shelf, window, cx| shelf.show_preview(report.clone(), window, cx));
    h.cx.run_until_parked();
    click(&mut h, "preview-cited");
    assert_eq!(h.previewed(), Some(second), "opening the preview again starts from the newest note");
}

#[gpui::test]
fn drag_start_and_hover_keep_an_open_note_for_dropping_attachments(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    let photo = h.sandbox.file("фото.png", png(2, 2));
    h.act(|shelf, window, cx| shelf.new_note(window, cx));
    let note = h.previewed().expect("note");
    h.send(Event::DragStart);
    h.send(Event::Hover(true));
    assert_eq!(h.previewed(), Some(note.clone()), "dragging over an open note must not leave or delete it");
    h.send(Event::Drop(Payload::Paths(vec![photo.clone()])));
    h.send(Event::Hover(false));
    h.send(Event::DragEnd);
    assert_eq!(h.previewed(), Some(note));
    let photo_id = h.read(|shelf| shelf.store.items().iter().find(|item| item.path == photo).map(|i| i.id.clone()));
    let photo_id = photo_id.expect("dropped file added");
    let area = h.note_area();
    assert_eq!(h.cx.update(|_, cx| area.read(cx).text()), format!("{} ", store::mention::token(&photo_id, "фото.png")));
}

#[gpui::test]
fn pasting_a_mention_into_another_note_refreshes_its_chip_look(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, files(&[REPORT]));
    let (_, report) = mention_report(&mut h);
    h.keys("ctrl-a ctrl-c escape");
    h.act(|shelf, window, cx| shelf.new_note(window, cx));
    h.keys("ctrl-v");
    let area = h.note_area();
    let referenced = h.cx.update(|_, cx| area.read(cx).referenced());
    assert_eq!(referenced, vec![report.clone()]);
    let looks = h.read(|shelf| shelf.chip_looks(&referenced));
    assert_eq!(looks.get(&report).map(|chip| chip.missing), Some(false));
    h.render();
    let peek_open = h.read(|shelf| shelf.store.item(&report).is_some());
    assert!(peek_open);
}

#[gpui::test]
fn clearing_the_shelf_keeps_cards_linked_in_separate_notes(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, files(&["временный.txt", REPORT]));
    let (_, report) = mention_report(&mut h);
    let temp = h.id_of("временный.txt");
    h.keys("escape");
    h.act(|shelf, _, cx| {
        shelf.set_filter(Filter::All, cx);
        shelf.ask_clear(cx);
    });
    assert!(h.read(|shelf| shelf.keeps_linked()));
    h.keys("enter");
    assert!(h.read(|shelf| shelf.store.item(&report).is_some()), "linked card survives shelf clear");
    assert!(h.read(|shelf| shelf.store.item(&temp).is_none()), "unlinked temp card is cleared");
}

#[gpui::test]
fn note_attachment_strip_shows_files_and_drags_all_at_once(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, files(&["один.txt", REPORT]));
    let first = h.id_of("один.txt");
    let report = h.id_of(REPORT);
    h.act(|shelf, window, cx| shelf.new_note(window, cx));
    h.send(Event::Drop(Payload::Paths(vec![h.sandbox.join("один.txt"), h.sandbox.join(REPORT)])));
    h.render();
    assert!(h.cx.debug_bounds("note-attachments").is_some());
    assert!(h.cx.debug_bounds("note-drag-attachments").is_some());
    let drag_btn = h.center("note-drag-attachments");
    h.act(|shelf, _, cx| {
        shelf.press_all_attachments(drag_btn);
        shelf.track(&mouse_move(point(drag_btn.x, drag_btn.y + px(40.)), Some(MouseButton::Left)), cx);
    });
    h.settle();
    assert_eq!(h.count(&Call::Drag(vec![first, report])), 1);
}

#[gpui::test]
fn attach_files_picks_files_from_disk_into_open_note(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    let picked = h.sandbox.file("2026-04-12-report.pdf", "pdf");
    h.fake.state().picked_files.push_back(Ok(vec![picked.clone()]));
    h.act(|shelf, window, cx| shelf.new_note(window, cx));
    h.act(|shelf, _, cx| shelf.attach_files(cx));
    h.settle();
    let id = h.read(|shelf| shelf.store.items().iter().find(|i| i.path == picked).map(|i| i.id.clone()));
    let id = id.expect("picked file added");
    let area = h.note_area();
    assert!(h.cx.update(|_, cx| area.read(cx).text()).contains(&store::mention::token(&id, "2026-04-12-report.pdf")));
}

#[gpui::test]
fn dragging_a_note_exports_its_attached_files_too(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, files(&["один.txt", REPORT]));
    let first = h.id_of("один.txt");
    let report = h.id_of(REPORT);
    h.act(|shelf, window, cx| shelf.new_note(window, cx));
    let note = h.previewed().expect("note");
    h.send(Event::Drop(Payload::Paths(vec![h.sandbox.join("один.txt"), h.sandbox.join(REPORT)])));
    h.keys("escape");
    h.act(|shelf, _, cx| shelf.set_filter(Filter::Notes, cx));
    let card = h.center(&format!("item:{note}"));
    h.cx.simulate_mouse_down(card, MouseButton::Left, Modifiers::none());
    h.act(|shelf, _, cx| {
        shelf.track(&mouse_move(point(card.x, card.y + px(40.)), Some(MouseButton::Left)), cx);
    });
    h.settle();
    assert_eq!(h.count(&Call::Drag(vec![note, first, report])), 1);
}

const SHOT: &str = "Изображение 3 × 2";

fn illustrated(h: &mut Harness) -> (ItemId, ItemId) {
    let shot = h.sandbox.file("image-7.png", png(3, 2));
    h.act(|shelf, _, cx| {
        shelf.store.add_image(shelf.store.workspace(), shot, SHOT.into(), store::Origin::Shelf);
        shelf.items_changed(cx);
    });
    let (shot, report) = (h.id_of(SHOT), h.id_of(REPORT));
    let note = h.act(|shelf, _, _| {
        let note = shelf.store.add_note();
        let (shot, report) = (store::mention::token(&shot, SHOT), store::mention::token(&report, REPORT));
        shelf.store.edit_text(&note, &format!("Кнопка {shot} съехала, см. {report}"));
        note
    });
    h.act(|shelf, _, cx| shelf.items_changed(cx));
    (note, shot)
}

const ILLUSTRATED: &str = "Кнопка съехала, см. отчёт за май.pdf";

#[gpui::test]
fn copying_a_note_gives_clean_text_together_with_its_pictures(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, files(&[REPORT]));
    let (note, _) = illustrated(&mut h);
    h.act(|shelf, _, cx| shelf.copy(vec![shelf.store.item(&note).cloned().expect("note")], "x", cx));
    h.settle();
    assert_eq!(h.count(&Call::CopyLetter(ILLUSTRATED.into())), 1);
}

#[gpui::test]
fn text_copied_inside_a_note_pastes_back_with_its_mentions(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, files(&[REPORT]));
    let (_, report) = mention_report(&mut h);
    h.keys("ctrl-a ctrl-c");
    h.settle();
    assert_eq!(h.clipboard().as_deref().map(str::trim), Some("см. отчёт за май.pdf"));
    h.keys("ctrl-end ctrl-v");
    let area = h.note_area();
    let text = h.cx.update(|_, cx| area.read(cx).text());
    assert_eq!(text.matches(&store::mention::token(&report, REPORT)).count(), 2, "{text}");
}

#[gpui::test]
fn a_note_of_pictures_alone_is_copied_as_pictures(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, files(&[REPORT]));
    let (note, shot) = illustrated(&mut h);
    h.act(|shelf, _, _| shelf.store.edit_text(&note, &store::mention::token(&shot, SHOT)));
    h.act(|shelf, _, cx| shelf.copy(vec![shelf.store.item(&note).cloned().expect("note")], "x", cx));
    h.settle();
    assert_eq!(h.count(&Call::Copy(vec![shot])), 1);
}

#[gpui::test]
fn dragging_a_note_leaves_the_clipboard_alone(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, files(&[REPORT]));
    let (note, _) = illustrated(&mut h);
    h.cx.update(|_, cx| cx.write_to_clipboard(gpui::ClipboardItem::new_string("прежнее".into())));
    h.act(|shelf, _, cx| shelf.set_filter(Filter::Notes, cx));
    let card = h.center(&format!("item:{note}"));
    h.cx.simulate_mouse_down(card, MouseButton::Left, Modifiers::none());
    h.act(|shelf, _, cx| {
        shelf.track(&mouse_move(point(card.x, card.y + px(40.)), Some(MouseButton::Left)), cx);
    });
    h.settle();
    assert!(h.fake.calls().iter().any(|call| matches!(call, Call::Drag(ids) if ids.first() == Some(&note))));
    assert_eq!(h.clipboard().as_deref(), Some("прежнее"));
    assert!(!h.fake.calls().iter().any(|call| matches!(call, Call::Notify(_) | Call::CopyLetter(_) | Call::Copy(_))));
}

fn on_shelf(h: &mut Harness) -> Vec<String> {
    h.act(|shelf, _, cx| shelf.set_filter(Filter::All, cx));
    h.titles()
}

fn private_note(h: &mut Harness) -> (ItemId, PathBuf) {
    h.configure(|s| s.private_attachments = true);
    let inside = h.sandbox.file("внутри.pdf", "x");
    h.act(|shelf, window, cx| shelf.new_note(window, cx));
    let note = h.previewed().expect("note");
    h.send(Event::Drop(Payload::Paths(vec![inside.clone(), h.sandbox.join(REPORT)])));
    (note, inside)
}

#[gpui::test]
fn files_added_to_a_note_stay_off_the_shelf_but_cards_already_there_remain(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, files(&[REPORT]));
    let (note, inside) = private_note(&mut h);
    let id = h.id_of("внутри.pdf");
    h.keys("escape");
    assert_eq!(on_shelf(&mut h), [REPORT, "купить хлеб"]);
    assert!(h.read(|shelf| shelf.store.item(&note).expect("note").attachment_ids().contains(&id)));
    assert!(h.saved().item(&id).expect("saved").attached, "the shelf stays clean after a restart");
    h.configure(|s| s.private_attachments = false);
    assert!(on_shelf(&mut h).contains(&"внутри.pdf".to_string()));
    h.configure(|s| s.private_attachments = true);
    assert!(!on_shelf(&mut h).contains(&"внутри.pdf".to_string()));
    h.send(Event::Drop(Payload::Paths(vec![inside])));
    assert_eq!(on_shelf(&mut h)[0], "внутри.pdf", "dropping the same file on the shelf puts it there");
}

#[gpui::test]
fn private_attachments_leave_and_return_with_their_note(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, files(&[REPORT]));
    let (note, _) = private_note(&mut h);
    let (inside, report) = (h.id_of("внутри.pdf"), h.id_of(REPORT));
    h.keys("escape");
    h.act(|shelf, _, cx| shelf.drop_items(&HashSet::from([note.clone()]), cx));
    assert!(h.read(|shelf| shelf.store.item(&inside).is_none()), "nothing invisible is left behind");
    assert!(h.read(|shelf| shelf.store.item(&report).is_some()), "a card from the shelf survives the note");
    h.act(|shelf, _, cx| shelf.undo_remove(cx));
    assert!(h.read(|shelf| shelf.store.item(&note).is_some() && shelf.store.item(&inside).is_some()));
    assert_eq!(on_shelf(&mut h), [REPORT, "купить хлеб"]);
}

#[gpui::test]
fn an_attachment_erased_from_its_note_goes_when_the_note_is_closed(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, files(&[REPORT]));
    let (_, _) = private_note(&mut h);
    let inside = h.id_of("внутри.pdf");
    h.keys("ctrl-a delete");
    h.cx.simulate_input("текст");
    h.settle();
    assert!(h.read(|shelf| shelf.store.item(&inside).is_some()), "undo in the open note can bring it back");
    h.keys("escape");
    assert!(h.read(|shelf| shelf.store.item(&inside).is_none()));
}

#[gpui::test]
fn turning_private_attachments_on_never_hides_cards_no_note_uses(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, files(&[REPORT]));
    let inside = h.sandbox.file("внутри.pdf", "x");
    h.act(|shelf, window, cx| shelf.new_note(window, cx));
    h.send(Event::Drop(Payload::Paths(vec![inside])));
    h.keys("ctrl-a delete");
    h.keys("escape");
    h.configure(|s| s.private_attachments = true);
    assert!(on_shelf(&mut h).contains(&"внутри.pdf".to_string()));
}

fn hover_attachment(h: &mut Harness, id: &ItemId) -> gpui::Bounds<Pixels> {
    let at = h.center(&format!("note-attach:{id}"));
    h.cx.simulate_mouse_move(at, None, Modifiers::default());
    h.elapse(Duration::from_millis(600));
    h.refresh();
    h.cx.debug_bounds("hint").expect("the attachment's tooltip")
}

#[gpui::test]
fn an_attachment_tooltip_keeps_a_long_path_on_one_line(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        let folder = "очень длинное имя папки один/очень длинное имя папки два/очень длинное имя папки три";
        store.add_paths(vec![sandbox.file(&format!("{folder}/снимок.png"), png(80, 40))]);
    });
    let id = h.id_of("снимок.png");
    h.act(|shelf, window, cx| shelf.new_note(window, cx));
    h.cx.simulate_input("@сним");
    h.settle();
    h.keys("enter");
    h.settle();
    h.refresh();
    let card = hover_attachment(&mut h, &id);
    let detail = h.cx.debug_bounds("hint-detail").expect("type, size and place");
    let badge = h.cx.debug_bounds("hint-badge").expect("the picture");
    assert!(card.size.width <= px(348.5), "{card:?} stays compact");
    assert!(detail.size.height <= px(16.), "{detail:?} is one line");
    assert!(badge.right() <= detail.left() && detail.right() <= card.right(), "{badge:?} and {detail:?} in {card:?}");
    assert!(h.cx.debug_bounds("hint:1").is_some(), "the click hint stays");
}

#[gpui::test]
fn an_attachment_tooltip_keeps_a_long_text_on_one_line(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |_, store, _| {
        store.add_text("снимок экрана и ещё много слов ".repeat(10)).expect("text");
    });
    let id = h.ids().remove(0);
    h.act(|shelf, window, cx| shelf.new_note(window, cx));
    h.cx.simulate_input("@сним");
    h.settle();
    h.keys("enter");
    h.settle();
    h.refresh();
    let card = hover_attachment(&mut h, &id);
    let title = h.cx.debug_bounds("hint-title").expect("the title");
    assert!(title.size.height <= px(16.5), "{title:?} is one line");
    assert!(card.size.width <= px(348.5) && title.right() <= card.right(), "{title:?} in {card:?}");
}

#[gpui::test]
fn a_hidden_attachment_tooltip_offers_no_way_to_the_shelf(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, files(&[REPORT]));
    private_note(&mut h);
    h.refresh();
    let id = h.id_of("внутри.pdf");
    hover_attachment(&mut h, &id);
    assert!(h.cx.debug_bounds("hint-detail").is_some());
    assert!(h.cx.debug_bounds("hint:1").is_none(), "Ctrl+click can't find it on the shelf");
}
