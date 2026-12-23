use super::super::source::process_of;
use crate::platform::drag::class_name;
use crate::platform::guarded;
use anyhow::{Result, ensure};
use std::cell::RefCell;
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Controls::EM_REPLACESEL;
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::WindowsAndMessaging::*;

const PAGE_CLASSES: [&str; 2] = ["Chrome_", "Mozilla"];
const RICH_EDIT: &str = "richedit";
const EDIT: &str = "edit";

#[derive(Clone, Copy, PartialEq)]
struct Spot {
    window: HWND,
    object: i32,
    child: i32,
}

thread_local! {
    static SPOTS: RefCell<Vec<Spot>> = const { RefCell::new(Vec::new()) };
}

impl Spot {
    fn editable(self) -> bool {
        let read = || unsafe {
            let (mut found, mut child) = (None::<IAccessible>, VARIANT::default());
            AccessibleObjectFromEvent(self.window, self.object as u32, self.child as u32, &mut found, &mut child)
                .ok()?;
            let object = found?;
            let role = i32::try_from(&object.get_accRole(&child).ok()?).ok()? as u32;
            let state = i32::try_from(&object.get_accState(&child).ok()?).ok()? as u32;
            Some((role, state))
        };
        let seen = read();
        log::debug!("Focus came to '{}', role and state {seen:?}", class_name(self.window));
        seen.is_some_and(|(role, state)| {
            matches!(role, ROLE_SYSTEM_TEXT | ROLE_SYSTEM_DOCUMENT) && state & STATE_SYSTEM_READONLY == 0
        })
    }
}

pub(super) struct Watch {
    hook: HWINEVENTHOOK,
    last: Option<Spot>,
    moves: usize,
    needed: usize,
}

impl Watch {
    pub fn new(target: HWND, process: u32) -> Self {
        SPOTS.take();
        let root = class_name(unsafe { GetAncestor(target, GA_ROOT) });
        let page = PAGE_CLASSES.iter().any(|class| root.starts_with(class));
        let hook = unsafe {
            SetWinEventHook(
                EVENT_OBJECT_FOCUS,
                EVENT_OBJECT_FOCUS,
                None,
                Some(focus_moved),
                process,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        if hook.is_invalid() {
            log::debug!("Couldn't follow the focus of '{root}', a plain pause will do");
        }
        Self { hook, last: None, moves: 0, needed: if page { 2 } else { 1 } }
    }

    pub fn arrived(&mut self) -> bool {
        let before = self.moves;
        for spot in SPOTS.take() {
            if self.last.replace(spot) != Some(spot) {
                self.moves += 1;
            }
        }
        self.moves > before && self.moves >= self.needed && self.last.is_some_and(Spot::editable)
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        if !self.hook.is_invalid() {
            let _ = unsafe { UnhookWinEvent(self.hook) };
        }
    }
}

unsafe extern "system" fn focus_moved(_: HWINEVENTHOOK, _: u32, window: HWND, object: i32, child: i32, _: u32, _: u32) {
    guarded((), || SPOTS.with_borrow_mut(|spots| spots.push(Spot { window, object, child })));
}

fn takes_lines(class: &str, style: u32) -> bool {
    let class = class.to_lowercase();
    (class == EDIT || class.contains(RICH_EDIT)) && style & ES_MULTILINE as u32 != 0 && style & ES_READONLY as u32 == 0
}

pub(super) fn native(process: u32) -> Option<HWND> {
    unsafe {
        let thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
        let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        GetGUIThreadInfo(thread, &mut info).ok()?;
        let field = info.hwndFocus;
        let mut class = [0u16; 64];
        let length = RealGetWindowClassW(field, &mut class) as usize;
        let class = String::from_utf16_lossy(class.get(..length)?);
        let fits = process_of(field) == process
            && IsWindowEnabled(field).as_bool()
            && takes_lines(&class, GetWindowLongW(field, GWL_STYLE) as u32);
        fits.then_some(field)
    }
}

pub(super) fn insert(field: HWND, text: &str, limit: Duration) -> Result<()> {
    let text: Vec<u16> = super::lines(text).encode_utf16().chain([0]).collect();
    let (undoable, text) = (WPARAM(1), LPARAM(text.as_ptr() as _));
    let limit = limit.as_millis() as u32;
    let answer = unsafe { SendMessageTimeoutW(field, EM_REPLACESEL, undoable, text, SMTO_ABORTIFHUNG, limit, None) };
    ensure!(answer.0 != 0, "the field didn't take the text: {}", windows::core::Error::from_thread());
    Ok(())
}

#[cfg(test)]
pub(super) mod tests;
