mod child;
mod corner;
mod download;
mod drag;
mod media;
mod native;
mod ole;
mod preview;
mod registry;
mod relay;
mod shell;
mod spell;
mod window;

#[cfg(test)]
pub use media::font;
pub use native::Native;
pub use registry::{AUTOSTART_FLAG, SEND_FLAG};
pub use relay::{single_instance, start as start_watch, stop as stop_watch};
pub use window::visible;

use crate::{
    guard,
    store::{Payload, Storage},
    system::Event,
};
use futures::channel::mpsc::UnboundedSender;
use std::sync::OnceLock;
use windows::Win32::{
    Foundation::{HWND, POINT},
    System::Ole::{OleInitialize, OleUninitialize},
    UI::WindowsAndMessaging::{GetCursorPos, GetWindowThreadProcessId},
};

static EVENTS: OnceLock<UnboundedSender<Event>> = OnceLock::new();

pub fn connect(tx: UnboundedSender<Event>) {
    let _ = EVENTS.set(tx);
}

pub fn send(event: Event) {
    if let Some(tx) = EVENTS.get() {
        let _ = tx.unbounded_send(event);
    }
}

fn guarded<T>(fallback: T, job: impl FnOnce() -> T) -> T {
    guard::or_else(|| fallback, job)
}

pub(super) fn cursor_pos() -> Option<POINT> {
    let mut point = POINT::default();
    unsafe { GetCursorPos(&mut point) }.ok().map(|()| point)
}

pub(super) fn process_of(window: HWND) -> u32 {
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    process
}

pub fn attach(hwnd: HWND, hidden: bool, storage: Storage) -> anyhow::Result<()> {
    window::attach(hwnd, hidden);
    ole::register(hwnd, storage)
}

pub fn spawn(job: Box<dyn FnOnce() + Send>) {
    let started = std::thread::Builder::new().name("traydex-job".into()).spawn(move || {
        let initialized = unsafe { OleInitialize(None) }.is_ok();
        job();
        if initialized {
            unsafe { OleUninitialize() };
        }
    });
    if let Err(error) = started {
        log::error!("Couldn't start a background job: {error}");
    }
}
