use super::{Filter, Page, Shelf};
use crate::i18n::tr;
use crate::input::{Changed, Submitted, TextInput};
use crate::preview::{Content, Loaded};
use crate::store::{self, Item, ItemId, Origin, Payload};
use crate::textarea::{AreaEvent, TextArea};
use gpui::*;
use std::ops::Range;
use std::path::PathBuf;
use std::time::Duration;

const OPEN_SPELL_DELAY: Duration = Duration::from_millis(50);
const SPELL_DELAY: Duration = Duration::from_millis(350);

fn placeholder(title: String) -> SharedString {
    if title.is_empty() { tr().new_note.into() } else { title.into() }
}

pub struct Note {
    pub area: Entity<TextArea>,
    pub title: Entity<TextInput>,
    pub picker: Option<Picker>,
    pub peek: Option<NotePeek>,
    pub spell: Option<SpellMenu>,
    pub find: Option<NoteFind>,
    pub attachments: ScrollHandle,
    pub(super) peeking: Option<Task<()>>,
    pub(super) spelling: Option<Task<()>>,
    pub(super) spell_lookup: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

pub struct NotePeek {
    pub id: ItemId,
    pub bounds: Bounds<Pixels>,
    pub loaded: Option<Loaded>,
}

pub struct Picker {
    pub hits: Vec<ItemId>,
    pub chosen: usize,
    pub scroll: ScrollHandle,
}

pub struct SpellMenu {
    pub version: usize,
    pub range: Range<usize>,
    pub word: String,
    pub bounds: Bounds<Pixels>,
    pub suggestions: Vec<String>,
}

pub struct NoteFind {
    pub input: Entity<TextInput>,
    pub count: usize,
    pub current: usize,
    _subscriptions: Vec<Subscription>,
}

impl Note {
    pub(super) fn hide_peek(&mut self, cx: &mut App) -> bool {
        self.peeking = None;
        let Some(peek) = self.peek.take() else {
            return false;
        };
        if let Some(Loaded { content: Content::Thumbnail(Some(image)), .. }) = peek.loaded {
            cx.defer(move |cx| cx.drop_image(image, None));
        }
        true
    }

    fn clear_popups(&mut self, cx: &mut App) -> bool {
        let had = self.picker.take().is_some() || self.spell.take().is_some();
        let had = self.hide_peek(cx) || had;
        self.spell_lookup = None;
        had
    }
}

impl Shelf {
    pub(crate) fn has_attachable_selection(&self) -> bool {
        self.filter() != Filter::Notes
            && self.store.items().iter().any(|item| self.selection.contains(&item.id) && !item.note())
    }

    pub(crate) fn attachable_selection(&self) -> Vec<ItemId> {
        if self.filter() == Filter::Notes {
            return Vec::new();
        }
        self.store
            .items()
            .iter()
            .filter(|item| self.selection.contains(&item.id) && !item.note())
            .map(|item| item.id.clone())
            .collect()
    }

    pub fn new_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = self.build_note(Vec::new(), None, cx);
        self.show_preview(key, window, cx);
    }

    pub fn new_note_from_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ids = if self.page() == Page::Shelf { self.attachable_selection() } else { Vec::new() };
        let key = self.build_note(ids, None, cx);
        self.show_preview(key, window, cx);
    }

    fn build_note(&mut self, ids: Vec<ItemId>, text: Option<String>, cx: &mut Context<Self>) -> ItemId {
        let mut parts = Vec::new();
        for id in ids {
            if let Some(item) = self.store.item(&id).filter(|item| !item.note()) {
                parts.push(store::mention::token(&item.id, &item.title));
            }
        }
        let mut body = parts.join(" ");
        if !body.is_empty() {
            body.push(' ');
        }
        if let Some(extra) = text {
            body.push_str(&extra);
        }
        self.clear_search(cx);
        self.selection.clear();
        let key = self.store.add_note();
        if !body.is_empty() {
            self.store.edit_text(&key, &body);
        }
        if !self.store.items().iter().any(|item| item.id == key && self.shows(self.filter(), item)) {
            self.set_filter(Filter::Notes, cx);
        }
        self.items_changed(cx);
        key
    }

    pub(super) fn create_note_with(&mut self, ids: Vec<ItemId>, text: Option<String>, cx: &mut Context<Self>) {
        let key = self.build_note(ids, text, cx);
        let handle = self.window;
        if !self.shown(cx) {
            self.reveal(cx);
        }
        cx.spawn(async move |this, cx| {
            let _ = handle.update(cx, |_, window, cx| {
                let _ = this.update(cx, |shelf, cx| {
                    shelf.guarded(cx, |shelf, cx| shelf.show_preview(key, window, cx));
                });
            });
        })
        .detach();
    }

    fn ids_for_paths(&self, paths: &[PathBuf]) -> Vec<ItemId> {
        let mut ids = Vec::new();
        for path in paths {
            if let Some(item) = self.store.items().iter().find(|item| item.path == *path && !item.note())
                && !ids.contains(&item.id)
            {
                ids.push(item.id.clone());
            }
        }
        ids
    }

    pub(super) fn note_from_items(&mut self, items: Vec<Item>, cx: &mut Context<Self>) {
        let workspace = self.store.workspace();
        let mut ids = Vec::new();
        let mut texts = Vec::new();
        for item in items.into_iter().filter(|item| !item.note()) {
            if item.workspace == workspace {
                if !ids.contains(&item.id) {
                    ids.push(item.id);
                }
            } else if item.editable() {
                if let Some(text) = item.shown_text() {
                    texts.push(text.into_owned());
                }
            } else {
                let path = item.path;
                self.store.attach_paths(vec![path.clone()]);
                for id in self.ids_for_paths(&[path]) {
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
            }
        }
        let text = (!texts.is_empty()).then(|| texts.join("\n"));
        if !ids.is_empty() || text.is_some() {
            self.create_note_with(ids, text, cx);
        }
    }

    pub(super) fn note_from_payload(&mut self, payload: Payload, cx: &mut Context<Self>) {
        match payload {
            Payload::Paths(paths) => {
                let paths = self.take_bundles(paths, cx);
                if !paths.is_empty() {
                    self.store.attach_paths(paths.clone());
                    self.create_note_for_paths(&paths, cx);
                }
            }
            Payload::Stored(stored) => {
                let paths = stored.paths().to_vec();
                self.store.adopt(stored, Origin::Note);
                self.create_note_for_paths(&paths, cx);
            }
            Payload::Image(data) => {
                let start_page = self.page();
                let start_preview = self.previewed();
                let was_shown = self.shown(cx);
                self.save_image(data, Origin::Note, cx, move |shelf, path, cx| {
                    let ids = shelf.ids_for_paths(&[path]);
                    if ids.is_empty() {
                        return;
                    }
                    let still_here = (!was_shown || shelf.shown(cx))
                        && shelf.page() == start_page
                        && shelf.previewed() == start_preview;
                    if still_here {
                        shelf.create_note_with(ids, None, cx);
                    } else {
                        shelf.build_note(ids, None, cx);
                    }
                });
            }
            Payload::Text(text) => self.create_note_with(Vec::new(), Some(text), cx),
        }
    }

    fn create_note_for_paths(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        let ids = self.ids_for_paths(paths);
        if !ids.is_empty() {
            self.create_note_with(ids, None, cx);
        }
    }

    pub(super) fn note_for(&self, item: &Item, window: &mut Window, cx: &mut Context<Self>) -> Option<Note> {
        if !item.editable() {
            return None;
        }
        let text = item.text.clone().unwrap_or_default();
        let area = cx.new(|cx| TextArea::new(&text, tr().note_placeholder, cx));
        let custom = if item.named { item.title.clone() } else { String::new() };
        let placeholder = placeholder(item.title.clone());
        let title = cx.new(|cx| TextInput::new(custom, placeholder, false, cx).bare().fading(|t| t.bg));
        let area_focus = area.read(cx).focus_handle().clone();
        let subscriptions = vec![
            cx.subscribe(&area, |shelf, area, _: &Changed, cx| {
                shelf.guarded(cx, |shelf, cx| shelf.note_changed(area, cx))
            }),
            cx.subscribe(&title, |shelf, title, _: &Changed, cx| {
                shelf.guarded(cx, |shelf, cx| shelf.title_changed(title, cx))
            }),
            cx.subscribe_in(&title, window, |shelf, _, _: &Submitted, window, cx| shelf.focus_note(window, cx)),
            cx.subscribe_in(&area, window, |shelf, _, event: &AreaEvent, window, cx| {
                shelf.guarded(cx, |shelf, cx| shelf.area_event(event, window, cx))
            }),
            cx.on_blur(&area_focus, window, |shelf, _, cx| {
                shelf.guarded(cx, |shelf, cx| shelf.dismiss_note_popups(cx));
            }),
        ];
        let looks = self.chip_looks(&area.read(cx).referenced());
        area.update(cx, |area, cx| area.set_looks(looks, cx));
        Some(Note {
            area,
            title,
            picker: None,
            peek: None,
            spell: None,
            find: None,
            attachments: ScrollHandle::new(),
            peeking: None,
            spelling: None,
            spell_lookup: None,
            _subscriptions: subscriptions,
        })
    }

    pub(super) fn dismiss_note_popups(&mut self, cx: &mut Context<Self>) {
        let Some(note) = self.note_mut() else {
            return;
        };
        let had = note.clear_popups(cx);
        let area = note.area.clone();
        area.update(cx, |area, cx| {
            area.set_suggesting(false);
            area.dismiss(cx);
        });
        if had {
            self.sync_animations(cx);
            cx.notify();
        }
    }

    pub(crate) fn dismiss_spell_menu(&mut self, cx: &mut Context<Self>) {
        if let Some(note) = self.note_mut() {
            note.spell_lookup = None;
            if note.spell.take().is_some() {
                cx.notify();
            }
        }
    }

    pub(super) fn open_spell_menu(
        &mut self,
        version: usize,
        range: Range<usize>,
        word: String,
        bounds: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(note) = self.note_mut() else {
            return;
        };
        note.clear_popups(cx);
        let area = note.area.clone();
        let services = self.services.clone();
        let lookup = word.clone();
        let task = self.background_task(
            cx,
            move || Ok(services.spell_suggest(&lookup)),
            move |shelf, result, cx| {
                let suggestions = result.unwrap_or_default();
                let valid = area.read(cx).matches_word(version, &range, &word);
                if valid && let Some(note) = shelf.note_mut().filter(|note| note.area == area) {
                    note.spell = Some(SpellMenu { version, range, word, bounds, suggestions });
                    cx.notify();
                }
            },
        );
        if let Some(note) = self.note_mut() {
            note.spell_lookup = Some(task);
        }
    }

    pub fn apply_spell(&mut self, replacement: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some((area, spell)) = self.note_mut().and_then(|note| {
            note.spell_lookup = None;
            let spell = note.spell.take()?;
            Some((note.area.clone(), spell))
        }) else {
            return;
        };
        area.update(cx, |area, cx| {
            area.replace_word(spell.version, spell.range, &spell.word, &replacement, cx);
            area.focus(window, cx);
        });
        cx.notify();
    }

    pub fn add_spell_word(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((area, word)) = self.note_mut().and_then(|note| {
            let spell = note.spell.take()?;
            Some((note.area.clone(), spell.word))
        }) else {
            return;
        };
        area.update(cx, |input, cx| input.focus(window, cx));
        let services = self.services.clone();
        self.background(
            cx,
            move || {
                services.spell_add(&word);
                Ok(())
            },
            move |shelf, _, cx| {
                if shelf.is_note_area(&area) {
                    shelf.check_note_spelling(cx);
                }
            },
        );
        cx.notify();
    }

    pub fn open_note_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(input) = self.note().and_then(|note| note.find.as_ref()).map(|find| find.input.clone()) {
            input.update(cx, |input, cx| {
                input.focus(window, cx);
                input.select_all(cx);
            });
            return;
        }
        if self.note().is_none() {
            return;
        }
        let input = cx.new(|cx| TextInput::new(String::new(), tr().search_placeholder, false, cx).bare());
        let subscriptions = vec![
            cx.subscribe(&input, |shelf, _, _: &Changed, cx| {
                shelf.guarded(cx, |shelf, cx| shelf.update_note_find(true, true, cx));
            }),
            cx.subscribe(&input, |shelf, _, submitted: &Submitted, cx| {
                let forward = !submitted.shift;
                shelf.guarded(cx, |shelf, cx| shelf.step_note_find(forward, cx));
            }),
        ];
        input.update(cx, |input, cx| input.focus(window, cx));
        if let Some(note) = self.note_mut() {
            note.find = Some(NoteFind { input, count: 0, current: 0, _subscriptions: subscriptions });
        }
        cx.notify();
    }

    pub fn close_note_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(area) = self.note_mut().and_then(|note| {
            note.find.take()?;
            Some(note.area.clone())
        }) else {
            return;
        };
        area.update(cx, |area, cx| {
            area.clear_find(cx);
            area.focus(window, cx);
        });
        cx.notify();
    }

    pub(super) fn note_find_focused(&self, window: &Window, cx: &App) -> bool {
        self.note().and_then(|note| note.find.as_ref()).is_some_and(|find| find.input.read(cx).focused(window))
    }

    fn update_note_find(&mut self, reset: bool, scroll: bool, cx: &mut Context<Self>) {
        let Some((area, query, current)) = self.note().and_then(|note| {
            let find = note.find.as_ref()?;
            let current = if reset { 0 } else { find.current };
            Some((note.area.clone(), find.input.read(cx).text().to_owned(), current))
        }) else {
            return;
        };
        let count = area.update(cx, |area, cx| area.set_find(&query, current, scroll, cx));
        if let Some(find) = self.note_mut().and_then(|note| note.find.as_mut()) {
            find.count = count;
            find.current = if count == 0 { 0 } else { current.min(count - 1) };
        }
        cx.notify();
    }

    fn step_note_find(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(find) = self.note_mut().and_then(|note| note.find.as_mut()) else {
            return;
        };
        if find.count == 0 {
            return;
        }
        find.current =
            if forward { (find.current + 1) % find.count } else { (find.current + find.count - 1) % find.count };
        self.update_note_find(false, true, cx);
    }

    fn note_changed(&mut self, area: Entity<TextArea>, cx: &mut Context<Self>) {
        let Some(key) = self.previewed() else {
            return;
        };
        if let Some(note) = self.note_mut() {
            note.spell = None;
            note.spell_lookup = None;
        }
        let before = self.title_of(&key);
        let text = area.read(cx).text();
        self.store.edit_text(&key, &text);
        if self.title_of(&key) != before {
            self.refresh_note_title(&key, cx);
        }
        self.note_edited(key, cx);
        self.refresh_mentions(cx);
        self.update_note_find(false, false, cx);
        self.schedule_spellcheck(SPELL_DELAY, cx);
    }

    fn refresh_note_title(&self, key: &ItemId, cx: &mut Context<Self>) {
        if let Some(note) = self.note() {
            let title = placeholder(self.title_of(key));
            note.title.update(cx, |input, cx| input.set_placeholder(title, cx));
        }
    }

    pub(super) fn reload_note(&self, key: &ItemId, text: &str, cx: &mut Context<Self>) {
        if self.previewed().as_ref() != Some(key) {
            return;
        }
        self.refresh_note_title(key, cx);
        if let Some(area) = self.note_area() {
            area.update(cx, |area, cx| area.reload(text, cx));
        }
    }

    pub(super) fn check_note_spelling(&mut self, cx: &mut Context<Self>) {
        self.schedule_spellcheck(OPEN_SPELL_DELAY, cx);
    }

    fn schedule_spellcheck(&mut self, delay: Duration, cx: &mut Context<Self>) {
        let Some(area) = self.note_area() else {
            return;
        };
        let (version, text) = area.read(cx).spell_snapshot();
        if text.trim().is_empty() {
            if let Some(note) = self.note_mut() {
                note.spelling = None;
            }
            return;
        }
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let _ = this
                .update(cx, |shelf, cx| shelf.guarded(cx, |shelf, cx| shelf.run_spellcheck(area, version, text, cx)));
        });
        if let Some(note) = self.note_mut() {
            note.spelling = Some(task);
        }
    }

    fn run_spellcheck(&mut self, area: Entity<TextArea>, version: usize, text: String, cx: &mut Context<Self>) {
        if !self.is_note_area(&area) {
            return;
        }
        let services = self.services.clone();
        let task = self.background_task(
            cx,
            move || Ok(services.spellcheck(&text)),
            move |shelf, result, cx| {
                let Ok(ranges) = result else {
                    return;
                };
                if shelf.is_note_area(&area) {
                    area.update(cx, |area, cx| area.set_misspelled(version, ranges, cx));
                }
            },
        );
        if let Some(note) = self.note_mut() {
            note.spelling = Some(task);
        }
    }

    fn title_changed(&mut self, input: Entity<TextInput>, cx: &mut Context<Self>) {
        let Some(key) = self.previewed() else {
            return;
        };
        let text = input.read(cx).text().to_owned();
        if !self.store.rename(&key, &text) {
            return;
        }
        let title = self.title_of(&key);
        input.update(cx, |input, cx| input.set_placeholder(placeholder(title), cx));
        self.note_edited(key, cx);
    }

    fn title_of(&self, key: &ItemId) -> String {
        self.store.item(key).map(|item| item.title.clone()).unwrap_or_default()
    }

    fn note_edited(&mut self, key: ItemId, cx: &mut Context<Self>) {
        if let Some(item) = self.store.item(&key) {
            self.catalog.describe(item);
        }
        self.catalog.cite(self.store.items());
        self.update_hits(cx);
        self.index_contents(cx);
        cx.notify();
    }

    pub(super) fn note(&self) -> Option<&Note> {
        self.preview().and_then(|preview| preview.note.as_deref())
    }

    pub(super) fn note_mut(&mut self) -> Option<&mut Note> {
        self.preview_mut().and_then(|preview| preview.note.as_deref_mut())
    }

    pub(super) fn note_area(&self) -> Option<Entity<TextArea>> {
        self.note().map(|note| note.area.clone())
    }

    pub(super) fn is_note_area(&self, area: &Entity<TextArea>) -> bool {
        self.note().is_some_and(|note| note.area == *area)
    }

    pub(super) fn note_focused(&self, window: &Window, cx: &App) -> bool {
        self.note().is_some_and(|note| note.area.read(cx).focused(window))
    }

    pub(super) fn title_focused(&self, window: &Window, cx: &App) -> bool {
        self.note().is_some_and(|note| note.title.read(cx).focused(window))
    }

    pub(super) fn focus_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_note_popups(cx);
        if let Some(title) = self.note().map(|note| note.title.clone()) {
            title.update(cx, |title, cx| {
                title.select_all(cx);
                title.focus(window, cx);
            });
        }
    }

    pub(super) fn focus_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(note) = self.note() {
            note.area.update(cx, |input, cx| input.focus(window, cx));
        }
    }
}
