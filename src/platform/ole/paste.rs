use self::field::Watch;
use super::source::process_of;
use super::{MAX_BYTES, global, global_bytes, registered};
use crate::platform::guarded;
use anyhow::{Context, Result, bail, ensure};
use std::cell::RefCell;
use std::sync::{Mutex, TryLockError};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{CopyEnhMetaFileW, DeleteEnhMetaFile, HENHMETAFILE};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::GlobalSize;
use windows::Win32::System::Ole::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

mod field;

const CLASS: PCWSTR = w!("TraydexPaste");
const POLL: Duration = Duration::from_millis(10);
const SETTLE: Duration = Duration::from_millis(350);
const RELEASE_LIMIT: Duration = Duration::from_secs(3);
const QUIET: Duration = Duration::from_millis(50);
const READ_LIMIT: Duration = Duration::from_secs(5);
const READ_MARGIN: Duration = Duration::from_millis(500);
const OPEN_LIMIT: Duration = Duration::from_secs(2);
const RESTORE_LIMIT: Duration = Duration::from_secs(10);
const QUIT_LIMIT: Duration = Duration::from_secs(8);
const ANSWER_LIMIT: u32 = 2000;
const OLE_INTERNAL: [&str; 2] = ["DataObject", "Ole Private Data"];
const STREAMED: &str = "FileContents";
const HELD: [VIRTUAL_KEY; 7] = [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN, VK_LBUTTON, VK_RBUTTON];

static TURN: Mutex<()> = Mutex::new(());

struct Offer {
    text: Vec<u8>,
    reader: u32,
    pressed: bool,
    read: bool,
}

thread_local! {
    static OFFER: RefCell<Option<Offer>> = const { RefCell::new(None) };
}

enum Kept {
    Memory(u32, Vec<u8>),
    Picture(HENHMETAFILE),
}

impl Drop for Kept {
    fn drop(&mut self) {
        if let Kept::Picture(picture) = self
            && !picture.is_invalid()
        {
            let _ = unsafe { DeleteEnhMetaFile(Some(*picture)) };
        }
    }
}

struct Opened;

impl Drop for Opened {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

struct Board(HWND);

impl Drop for Board {
    fn drop(&mut self) {
        OFFER.take();
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

pub fn deliver(text: String, target: HWND) {
    let window = target.0 as isize;
    super::super::spawn(Box::new(move || {
        let _turn = TURN.lock();
        match paste(&text, HWND(window as _)) {
            Ok(()) => log::debug!("The note's text was pasted after its files"),
            Err(error) => log::warn!("The note's text wasn't pasted: {error:#}"),
        }
    }));
}

pub fn finish() {
    let deadline = Instant::now() + QUIT_LIMIT;
    while matches!(TURN.try_lock(), Err(TryLockError::WouldBlock)) && Instant::now() < deadline {
        std::thread::sleep(POLL);
    }
}

fn paste(text: &str, target: HWND) -> Result<()> {
    let dropped = Instant::now();
    let process = process_of(target);
    let mut watch = Watch::new(target, process);
    let in_front = || process_of(unsafe { GetForegroundWindow() }) == process;
    if !in_front() {
        let _ = unsafe { SetForegroundWindow(GetAncestor(target, GA_ROOT)) };
    }
    ensure!(wait(RELEASE_LIMIT, || !held()), "keys are still held");
    let board = Board::new()?;
    let mut settle = || {
        let left = SETTLE.saturating_sub(dropped.elapsed() + QUIET);
        let ready = board.pump(left, || in_front() && watch.arrived());
        board.pump(QUIET, || false);
        let cause = if ready { "the focus came to a field" } else { "no sign from the app" };
        log::debug!("Settled {} ms after the drop: {cause}", dropped.elapsed().as_millis());
        ensure!(answers(target), "the app doesn't respond");
        ensure!(in_front() && !held(), "another window came to the front or a key is held");
        Ok(())
    };
    if board.pump(QUIET, || field::native(process).is_some()) {
        settle()?;
        if let Some(field) = field::native(process) {
            log::debug!("Handing the note's text straight to the field");
            return field::insert(field, text, READ_LIMIT);
        }
    }
    let kept = board.keep()?;
    let pasted = board.offer(text, process).and_then(|()| {
        settle()?;
        OFFER.with_borrow_mut(|offer| offer.iter_mut().for_each(|offer| offer.pressed = true));
        press()?;
        log::debug!("Pasting the note's text {} ms after the drop", dropped.elapsed().as_millis());
        ensure!(board.pump(READ_LIMIT, read), "the app didn't read the text");
        board.pump(READ_MARGIN, || false);
        Ok(())
    });
    board.restore(&kept).context("couldn't put the clipboard back")?;
    pasted
}

fn lines(text: &str) -> String {
    text.replace('\r', "").replace('\n', "\r\n")
}

fn answers(window: HWND) -> bool {
    let limit = ANSWER_LIMIT;
    unsafe { SendMessageTimeoutW(window, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, limit, None) }.0 != 0
}

fn read() -> bool {
    OFFER.with_borrow(|offer| offer.as_ref().is_some_and(|offer| offer.read))
}

fn held() -> bool {
    HELD.iter().any(|key| unsafe { GetAsyncKeyState(key.0.into()) } < 0)
}

fn wait(limit: Duration, done: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + limit;
    while !done() {
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(POLL);
    }
    true
}

fn press() -> Result<()> {
    let key = |key: VIRTUAL_KEY, flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: unsafe { MapVirtualKeyW(key.0.into(), MAPVK_VK_TO_VSC) } as u16,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let down = KEYBD_EVENT_FLAGS(0);
    let keys = [key(VK_CONTROL, down), key(VK_V, down), key(VK_V, KEYEVENTF_KEYUP), key(VK_CONTROL, KEYEVENTF_KEYUP)];
    let sent = unsafe { SendInput(&keys, size_of::<INPUT>() as i32) } as usize;
    ensure!(sent == keys.len(), "Windows blocked the key press");
    Ok(())
}

fn name(format: u32) -> String {
    let mut name = [0u16; 128];
    let length = unsafe { GetClipboardFormatNameW(format, &mut name) }.max(0) as usize;
    String::from_utf16_lossy(name.get(..length).unwrap_or_default())
}

fn held_by_handle(format: u32) -> bool {
    [CF_BITMAP, CF_METAFILEPICT, CF_PALETTE].iter().any(|cf| u32::from(cf.0) == format)
        || (0x80..=0x8E).contains(&format)
        || (0x200..=0x3FF).contains(&format)
}

fn put(format: u32, bytes: &[u8]) -> Result<()> {
    let memory = global(bytes)?;
    if let Err(error) = unsafe { SetClipboardData(format, Some(HANDLE(memory.0))) } {
        let _ = unsafe { GlobalFree(Some(memory)) };
        return Err(error.into());
    }
    Ok(())
}

fn stay_out_of_history() -> Result<()> {
    for name in [w!("CanIncludeInClipboardHistory"), w!("CanUploadToCloudClipboard")] {
        put(registered(name).into(), &0u32.to_le_bytes())?;
    }
    Ok(())
}

impl Board {
    fn new() -> Result<Self> {
        unsafe {
            let instance: HINSTANCE = GetModuleHandleW(None)?.into();
            let class = WNDCLASSW {
                lpfnWndProc: Some(board_proc),
                hInstance: instance,
                lpszClassName: CLASS,
                ..Default::default()
            };
            RegisterClassW(&class);
            let window = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                CLASS,
                None,
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                Some(instance),
                None,
            )?;
            Ok(Self(window))
        }
    }

    fn open(&self, limit: Duration) -> Result<Opened> {
        ensure!(wait(limit, || unsafe { OpenClipboard(Some(self.0)) }.is_ok()), "the clipboard is busy");
        Ok(Opened)
    }

    fn keep(&self) -> Result<Vec<Kept>> {
        let _opened = self.open(OPEN_LIMIT)?;
        let mut kept = Vec::new();
        let (mut format, mut found, mut total) = (0, false, 0);
        loop {
            format = unsafe { EnumClipboardFormats(format) };
            if format == 0 {
                break;
            }
            found = true;
            let name = name(format);
            ensure!(name != STREAMED, "the clipboard holds streamed files that can't be saved");
            if held_by_handle(format) || OLE_INTERNAL.contains(&name.as_str()) {
                continue;
            }
            let Ok(handle) = (unsafe { GetClipboardData(format) }) else {
                log::debug!("Clipboard format {format} {name} is empty, not saved");
                continue;
            };
            if format == u32::from(CF_ENHMETAFILE.0) {
                let copy = unsafe { CopyEnhMetaFileW(HENHMETAFILE(handle.0), None) };
                kept.push(Kept::Picture(copy));
                continue;
            }
            let memory = HGLOBAL(handle.0);
            let size = unsafe { GlobalSize(memory) };
            total += size;
            ensure!(total <= MAX_BYTES, "the clipboard is too big to save");
            let bytes = if size == 0 { Vec::new() } else { unsafe { global_bytes(memory) }.context("locked data")? };
            kept.push(Kept::Memory(format, bytes));
        }
        if found && kept.is_empty() {
            bail!("nothing on the clipboard could be saved");
        }
        Ok(kept)
    }

    fn offer(&self, text: &str, reader: u32) -> Result<()> {
        let text = lines(text).encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        let _opened = self.open(OPEN_LIMIT)?;
        unsafe { EmptyClipboard()? };
        OFFER.set(Some(Offer { text, reader, pressed: false, read: false }));
        let _ = unsafe { SetClipboardData(CF_UNICODETEXT.0.into(), None) };
        put(registered(w!("ExcludeClipboardContentFromMonitorProcessing")).into(), &[0])?;
        stay_out_of_history()
    }

    fn pump(&self, limit: Duration, mut done: impl FnMut() -> bool) -> bool {
        let deadline = Instant::now() + limit;
        loop {
            let mut message = MSG::default();
            while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                unsafe { DispatchMessageW(&message) };
            }
            if done() {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(POLL);
        }
    }

    fn restore(&self, kept: &[Kept]) -> Result<()> {
        let ours = || unsafe { GetClipboardOwner() }.is_ok_and(|owner| owner == self.0);
        if !ours() {
            log::debug!("The clipboard has changed since, leaving it alone");
            return Ok(());
        }
        let _opened = self.open(RESTORE_LIMIT)?;
        if !ours() {
            return Ok(());
        }
        unsafe { EmptyClipboard()? };
        if kept.is_empty() {
            return Ok(());
        }
        let mut failed = Vec::new();
        for item in kept {
            let put = match item {
                Kept::Memory(format, bytes) => put(*format, bytes),
                Kept::Picture(picture) => unsafe {
                    let copy = CopyEnhMetaFileW(*picture, None);
                    SetClipboardData(CF_ENHMETAFILE.0.into(), Some(HANDLE(copy.0))).map(|_| ()).map_err(Into::into)
                },
            };
            failed.extend(put.err());
        }
        let _ = stay_out_of_history();
        match failed.first() {
            Some(error) => bail!("{} format(s) failed: {error:#}", failed.len()),
            None => Ok(()),
        }
    }
}

fn render() {
    let reader = unsafe { GetOpenClipboardWindow() }.map(process_of).unwrap_or_default();
    OFFER.with_borrow_mut(|offer| {
        let Some(offer) = offer else {
            return;
        };
        if !offer.pressed && reader != offer.reader {
            log::debug!("Another program looked at the clipboard, the text stays hidden from it");
            return;
        }
        match put(CF_UNICODETEXT.0.into(), &offer.text) {
            Ok(()) => offer.read = true,
            Err(error) => log::warn!("Couldn't hand over the note's text: {error:#}"),
        }
    });
}

unsafe extern "system" fn board_proc(window: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if message == WM_RENDERFORMAT {
        if wp.0 == usize::from(CF_UNICODETEXT.0) {
            guarded((), render);
        }
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(window, message, wp, lp) }
}

#[cfg(test)]
mod tests;
