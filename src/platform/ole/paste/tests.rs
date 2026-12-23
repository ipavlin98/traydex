use super::*;
use std::process::Command;
use windows::Win32::System::StationsAndDesktops::{
    CreateDesktopW, CreateWindowStationW, DESKTOP_CONTROL_FLAGS, SetProcessWindowStation, SetThreadDesktop,
};

const ISOLATED: &str = "TRAYDEX_ISOLATED_CLIPBOARD";
const FULL_STATION: u32 = 0x37F;
const FULL_DESKTOP: u32 = 0x1FF;

fn isolated(test: &str) -> bool {
    if std::env::var_os(ISOLATED).is_some() {
        unsafe {
            let station = CreateWindowStationW(None, 0, FULL_STATION, None).expect("a private window station");
            SetProcessWindowStation(station).expect("switch the station");
            let desktop = CreateDesktopW(w!("test"), None, None, DESKTOP_CONTROL_FLAGS(0), FULL_DESKTOP, None);
            SetThreadDesktop(desktop.expect("a private desktop")).expect("switch the desktop");
        }
        return true;
    }
    let name = format!("platform::ole::paste::tests::{test}");
    let output = Command::new(std::env::current_exe().expect("test exe"))
        .args([&name, "--exact", "--nocapture"])
        .env(ISOLATED, "1")
        .output()
        .expect("run the isolated copy");
    let printed = String::from_utf8_lossy(&output.stdout).into_owned() + &String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success() && printed.contains("1 passed"), "{printed}");
    false
}

fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

fn fill(board: &Board, items: &[(u32, Vec<u8>)]) {
    let _opened = board.open(OPEN_LIMIT).expect("open");
    unsafe { EmptyClipboard() }.expect("empty");
    for (format, bytes) in items {
        put(*format, bytes).expect("put");
    }
}

fn content(board: &Board, format: u32) -> Option<Vec<u8>> {
    let _opened = board.open(OPEN_LIMIT).expect("open");
    let handle = unsafe { GetClipboardData(format) }.ok()?;
    unsafe { global_bytes(HGLOBAL(handle.0)) }
}

fn text() -> u32 {
    CF_UNICODETEXT.0.into()
}

fn everything_the_user_copied_comes_back_after_the_paste() {
    let (user, board) = (Board::new().expect("user"), Board::new().expect("board"));
    let custom = u32::from(registered(w!("Traydex test format")));
    let copied = [(custom, vec![7; 300_000]), (text(), utf16("важное")), (CF_HDROP.0.into(), vec![1, 2, 3, 4])];
    fill(&user, &copied);
    let kept = board.keep().expect("keep");
    board.offer("первая\nвторая", std::process::id()).expect("offer");
    assert!(content(&board, custom).is_none(), "only the text is offered");
    assert!(content(&board, text()).expect("text").starts_with(&utf16("первая\r\nвторая")));
    assert!(read(), "the app's reading is noticed");
    board.restore(&kept).expect("restore");
    for (format, bytes) in copied {
        assert!(content(&board, format).expect("format").starts_with(&bytes), "format {format}");
    }
}

fn an_empty_clipboard_is_empty_again() {
    let board = Board::new().expect("board");
    fill(&board, &[]);
    let kept = board.keep().expect("keep");
    board.offer("текст", std::process::id()).expect("offer");
    board.restore(&kept).expect("restore");
    assert_eq!(unsafe { CountClipboardFormats() }, 0);
}

fn something_copied_meanwhile_is_not_replaced() {
    let (user, board) = (Board::new().expect("user"), Board::new().expect("board"));
    fill(&user, &[(text(), utf16("старое"))]);
    let kept = board.keep().expect("keep");
    board.offer("заметка", std::process::id()).expect("offer");
    fill(&user, &[(text(), utf16("новое"))]);
    board.restore(&kept).expect("restore");
    assert!(content(&board, text()).expect("text").starts_with(&utf16("новое")));
}

fn clipboard_watchers_dont_see_the_text_before_the_paste() {
    let board = Board::new().expect("board");
    board.offer("заметка", std::process::id() + 1).expect("offer");
    assert!(content(&board, text()).is_none());
    assert!(!read());
    OFFER.with_borrow_mut(|offer| offer.as_mut().expect("offer").pressed = true);
    assert!(content(&board, text()).expect("text").starts_with(&utf16("заметка")));
}

fn a_clipboard_that_cant_be_saved_is_left_untouched() {
    let (user, board) = (Board::new().expect("user"), Board::new().expect("board"));
    fill(&user, &[(registered(w!("FileContents")).into(), vec![1]), (text(), utf16("письмо"))]);
    assert!(board.keep().is_err());
    assert!(content(&board, text()).expect("text").starts_with(&utf16("письмо")));
}

#[test]
fn the_clipboard_is_only_borrowed() {
    if !isolated("the_clipboard_is_only_borrowed") {
        return;
    }
    everything_the_user_copied_comes_back_after_the_paste();
    an_empty_clipboard_is_empty_again();
    something_copied_meanwhile_is_not_replaced();
    clipboard_watchers_dont_see_the_text_before_the_paste();
    a_clipboard_that_cant_be_saved_is_left_untouched();
}

#[test]
fn plain_fields_and_their_focus_are_recognized() {
    if !isolated("plain_fields_and_their_focus_are_recognized") {
        return;
    }
    super::field::tests::the_text_goes_to_the_caret_of_a_plain_field();
    super::field::tests::only_focus_in_a_field_that_can_be_edited_counts();
}
