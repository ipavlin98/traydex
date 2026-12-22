use super::{child, corner, download, drag, media, ole, preview, registry, relay, shell, spell, window};
use crate::keys::{Command, Shortcut};
use crate::letter::Parcel;
use crate::os;
use crate::store::{Corner, Item, Payload, ShakeLevel, Storage};
use crate::system::{
    AppData, Caption, Desktop, DragEnd, Embedded, Frame, Handler, PathPicker, Progress, Server, Services,
};
use anyhow::Result;
use image::RgbaImage;
use std::ffi::OsString;
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::{self, Output};
use windows::Win32::Foundation::RECT;
use windows::core::GUID;

pub struct Native;

fn rect(frame: Frame) -> RECT {
    RECT { left: frame.left, top: frame.top, right: frame.right, bottom: frame.bottom }
}

impl Embedded for preview::Host {
    fn place(&self, frame: Frame) {
        preview::Host::place(self, rect(frame));
    }
}

impl Desktop for Native {
    fn layout_char(&self, key: u16) -> Option<char> {
        os::layout_char(key)
    }

    fn animation_effects(&self) -> bool {
        os::animation_effects()
    }

    fn visible(&self) -> bool {
        window::visible()
    }

    fn show(&self, activate: bool) {
        window::show(activate);
    }

    fn hide(&self) {
        window::hide();
    }

    fn focus(&self) {
        preview::focus();
    }

    fn pointer_inside(&self) -> bool {
        window::pointer_inside()
    }

    fn buttons_down(&self) -> bool {
        drag::buttons_down()
    }

    fn exporting(&self) -> bool {
        ole::exporting()
    }

    fn prepare(&self, width: f32, height: f32) {
        window::prepare(width, height);
    }

    fn place(&self, position: Option<(i32, i32)>) {
        window::place(position);
    }

    fn place_near_cursor(&self) {
        window::place_near_cursor();
    }

    fn resize(&self, width: f32, height: f32) {
        window::resize(width, height);
    }

    fn set_alpha(&self, alpha: f32) {
        window::set_alpha(alpha);
    }

    fn set_min_size(&self, width: f32, height: f32) {
        window::set_min_size(width, height);
    }

    fn set_caption(&self, caption: Caption) {
        window::set_caption(caption);
    }

    fn set_automatic(&self, enabled: bool) {
        drag::set_automatic(enabled);
    }

    fn set_shake(&self, level: ShakeLevel) {
        drag::set_shake(level);
    }

    fn set_corner(&self, corner: Option<Corner>) {
        corner::set_corner(corner);
    }

    fn set_corner_drag(&self, enabled: bool) {
        corner::set_corner_drag(enabled);
    }

    fn set_tray(&self, visible: bool) {
        relay::set_tray(visible);
    }

    fn set_reject(&self, reject: bool) {
        ole::set_reject(reject);
    }

    fn bind(&self, command: Command, shortcut: Shortcut) -> bool {
        relay::bind(command, shortcut)
    }

    fn capture(&self, enabled: bool) {
        relay::capture(enabled);
    }

    fn stop_watch(&self) {
        relay::stop();
    }

    fn notify(&self, text: &str) {
        relay::notify(text);
    }

    fn set_autostart(&self, enabled: bool) -> Result<()> {
        registry::set_autostart(enabled)
    }

    fn set_context_menu(&self, enabled: bool, label: &str) -> Result<()> {
        registry::set_context_menu(enabled, label)
    }

    fn open(&self, item: &Item) {
        shell::open(item);
    }

    fn reveal(&self, item: &Item) {
        shell::reveal(item);
    }

    fn copy(&self, parcel: Parcel) -> Result<()> {
        ole::copy(parcel)
    }

    fn paste(&self, storage: &Storage) -> Result<Payload> {
        ole::paste(storage)
    }

    fn drag(&self, parcel: Parcel) -> Result<DragEnd> {
        ole::drag(parcel)
    }

    fn flush_clipboard(&self) {
        ole::flush_clipboard();
    }

    fn embed(
        &self,
        handler: Handler,
        path: &Path,
        frame: Frame,
        background: u32,
        text: u32,
    ) -> Result<Box<dyn Embedded>> {
        Ok(Box::new(preview::Host::open(GUID::from_u128(handler.0), path, rect(frame), background, text)?))
    }
}

impl Services for Native {
    fn spawn(&self, job: Box<dyn FnOnce() + Send>) {
        super::spawn(job);
    }

    fn shell_open(&self, target: &str) {
        shell::shell_open(target);
    }

    fn pick(&self, title: &str, picker: PathPicker) -> Result<Option<PathBuf>> {
        shell::pick(title, picker)
    }

    fn pick_files(&self, title: &str) -> Result<Vec<PathBuf>> {
        shell::pick_files(title)
    }

    fn display_name(&self, path: &Path) -> String {
        shell::display_name(path)
    }

    fn downloads_folder(&self) -> Result<PathBuf> {
        shell::downloads()
    }

    fn desktop_folder(&self) -> Option<PathBuf> {
        shell::desktop()
    }

    fn transfer(&self, files: &[PathBuf], folder: &Path, copy: bool) -> Result<()> {
        shell::transfer(files, folder, copy)
    }

    fn recycle(&self, paths: &[PathBuf]) -> Result<()> {
        shell::recycle(paths)
    }

    fn unrecycle(&self, paths: &[PathBuf]) -> Result<Vec<PathBuf>> {
        shell::unrecycle(paths)
    }

    fn thumbnail(&self, path: &Path, size: i32) -> Option<(u32, u32, Vec<u8>)> {
        preview::thumbnail(path, size)
    }

    fn cover(&self, path: &Path, size: i32) -> Option<(u32, u32, Vec<u8>)> {
        preview::cover(path, size)
    }

    fn preview_handler(&self, path: &Path) -> Option<Handler> {
        preview::preview_handler(path).map(|clsid| Handler(clsid.to_u128()))
    }

    fn type_name(&self, path: &Path) -> Option<String> {
        preview::type_name(path)
    }

    fn launch(&self, command: &mut process::Command) -> io::Result<()> {
        command.spawn().map(drop)
    }

    fn output(
        &self,
        command: &mut process::Command,
        input: Option<Vec<u8>>,
        progress: &Progress,
    ) -> io::Result<Output> {
        child::output(command, input, progress)
    }

    fn stream(
        &self,
        command: &mut process::Command,
        input: Option<Vec<u8>>,
        progress: &Progress,
        line: &mut dyn FnMut(&str),
    ) -> io::Result<Output> {
        child::stream(command, input, progress, line)
    }

    fn download(&self, url: &str, target: &Path, progress: &Progress) -> Result<()> {
        download::download(url, target, progress)
    }

    fn serve(&self, files: Vec<PathBuf>) -> Result<Server> {
        crate::actions::serve(files)
    }

    fn search_path(&self) -> Option<OsString> {
        std::env::var_os("PATH")
    }

    fn temp_dir(&self) -> PathBuf {
        crate::profile::current().temp_dir()
    }

    fn app_data(&self, place: AppData) -> Option<PathBuf> {
        let name = match place {
            AppData::Roaming => "APPDATA",
            AppData::Local => "LOCALAPPDATA",
        };
        std::env::var_os(name).map(PathBuf::from)
    }

    fn recognize(&self, image: &RgbaImage, language: &str) -> Result<String> {
        media::recognize(image, language)
    }

    fn ocr_languages(&self) -> Vec<(String, String)> {
        media::ocr_languages()
    }

    fn render_pdf(&self, path: &Path, each: &mut (dyn FnMut(RgbaImage) -> Result<()> + Send)) -> Result<()> {
        media::render_pdf(path, each)
    }

    fn spellcheck(&self, text: &str) -> Vec<Range<usize>> {
        spell::check(text)
    }

    fn spell_suggest(&self, word: &str) -> Vec<String> {
        spell::suggest(word)
    }

    fn spell_add(&self, word: &str) {
        spell::add(word);
    }

    fn font(&self) -> Option<PathBuf> {
        media::font()
    }
}
