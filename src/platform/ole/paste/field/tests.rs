use super::*;
use windows::core::{HSTRING, PCWSTR, w};

fn field(style: i32) -> HWND {
    let style = WS_POPUP | WS_VISIBLE | WINDOW_STYLE(style as u32);
    unsafe {
        CreateWindowExW(Default::default(), w!("EDIT"), PCWSTR::null(), style, 0, 0, 200, 100, None, None, None, None)
    }
    .expect("an edit field")
}

fn text(field: HWND) -> String {
    let mut text = [0u16; 256];
    let length = unsafe { GetWindowTextW(field, &mut text) } as usize;
    String::from_utf16_lossy(&text[..length])
}

fn watch(needed: usize) -> Watch {
    SPOTS.take();
    Watch { hook: HWINEVENTHOOK::default(), last: None, moves: 0, needed }
}

fn focus(window: HWND) {
    SPOTS.with_borrow_mut(|spots| spots.push(Spot { window, object: OBJID_CLIENT.0, child: 0 }));
}

pub fn the_text_goes_to_the_caret_of_a_plain_field() {
    let field = field(ES_MULTILINE);
    unsafe { SetWindowTextW(field, &HSTRING::from("до после")) }.expect("text");
    unsafe { SendMessageW(field, windows::Win32::UI::Controls::EM_SETSEL, Some(WPARAM(3)), Some(LPARAM(3))) };
    insert(field, "первая\nвторая ", Duration::from_secs(1)).expect("insert");
    assert_eq!(text(field), "до первая\r\nвторая после");
    unsafe { DestroyWindow(field) }.expect("destroy");
}

pub fn only_focus_in_a_field_that_can_be_edited_counts() {
    let (open, locked) = (field(ES_MULTILINE), field(ES_MULTILINE | ES_READONLY));
    let mut app = watch(1);
    assert!(!app.arrived(), "nothing happened yet");
    focus(locked);
    assert!(!app.arrived(), "a read-only field");
    focus(open);
    assert!(app.arrived());
    let mut page = watch(2);
    focus(open);
    focus(open);
    assert!(!page.arrived(), "a page's window only came to the front");
    focus(locked);
    focus(open);
    assert!(page.arrived());
    for window in [open, locked] {
        unsafe { DestroyWindow(window) }.expect("destroy");
    }
}

#[test]
fn only_multiline_editable_fields_take_text_directly() {
    let lines = ES_MULTILINE as u32;
    assert!(takes_lines("Edit", lines));
    assert!(takes_lines("WindowsForms10.RichEdit20W.app.0.1", lines));
    assert!(!takes_lines("Edit", 0), "a single line would lose the line breaks");
    assert!(!takes_lines("Edit", lines | ES_READONLY as u32));
    assert!(!takes_lines("Chrome_RenderWidgetHostHWND", lines));
}
