use std::ops::Range;
use std::sync::{OnceLock, mpsc};
use std::thread;
use windows::Win32::Foundation::S_OK;
use windows::Win32::Globalization::{
    CORRECTIVE_ACTION_NONE, GetLocaleInfoEx, GetUserPreferredUILanguages, ISpellChecker, ISpellCheckerFactory,
    LCIDToLocaleName, LOCALE_SSCRIPTS, MUI_LANGUAGE_NAME, SpellCheckerFactory,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::System::SystemServices::LOCALE_NAME_MAX_LENGTH;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayoutList, HKL};
use windows::core::{PCWSTR, PWSTR};

const MAX_BYTES: usize = 64 * 1024;
const MAX_LANGUAGES: usize = 6;
const MAX_SUGGESTIONS: usize = 5;

enum Request {
    Check { text: String, reply: mpsc::Sender<Vec<Range<usize>>> },
    Suggest { word: String, reply: mpsc::Sender<Vec<String>> },
    Add { word: String, reply: mpsc::Sender<()> },
}

static WORKER: OnceLock<mpsc::Sender<Request>> = OnceLock::new();

pub fn check(text: &str) -> Vec<Range<usize>> {
    if text.len() > MAX_BYTES || text.trim().is_empty() {
        return Vec::new();
    }
    let sender = WORKER.get_or_init(start);
    let (reply, rx) = mpsc::channel();
    if sender.send(Request::Check { text: text.to_owned(), reply }).is_err() {
        return Vec::new();
    }
    rx.recv().unwrap_or_default()
}

pub fn suggest(word: &str) -> Vec<String> {
    if word.trim().is_empty() || word.len() > 256 {
        return Vec::new();
    }
    let sender = WORKER.get_or_init(start);
    let (reply, rx) = mpsc::channel();
    if sender.send(Request::Suggest { word: word.to_owned(), reply }).is_err() {
        return Vec::new();
    }
    rx.recv().unwrap_or_default()
}

pub fn add(word: &str) {
    if word.trim().is_empty() || word.len() > 256 {
        return;
    }
    let sender = WORKER.get_or_init(start);
    let (reply, rx) = mpsc::channel();
    if sender.send(Request::Add { word: word.to_owned(), reply }).is_ok() {
        let _ = rx.recv();
    }
}

fn start() -> mpsc::Sender<Request> {
    let (tx, rx) = mpsc::channel();
    if let Err(error) = thread::Builder::new().name("traydex-spell".into()).spawn(move || run(rx)) {
        log::warn!("Couldn't start the spellcheck worker: {error}");
    }
    tx
}

fn run(rx: mpsc::Receiver<Request>) {
    let initialized = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    let factory: Option<ISpellCheckerFactory> =
        unsafe { CoCreateInstance(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER) }.ok();
    let mut cache = Cache::default();
    while let Ok(request) = rx.recv() {
        if let Some(factory) = &factory {
            cache.sync(factory);
        }
        match request {
            Request::Check { text, reply } => {
                let ranges = if factory.is_some() { cache.check(&text) } else { Vec::new() };
                let _ = reply.send(ranges);
            }
            Request::Suggest { word, reply } => {
                let suggestions = if factory.is_some() { cache.suggest(&word) } else { Vec::new() };
                let _ = reply.send(suggestions);
            }
            Request::Add { word, reply } => {
                if factory.is_some() {
                    cache.add(&word);
                }
                let _ = reply.send(());
            }
        }
    }
    drop(cache);
    drop(factory);
    if initialized {
        unsafe { CoUninitialize() };
    }
}

#[derive(Default)]
struct Cache {
    desired: Option<Vec<String>>,
    checkers: Vec<Checker>,
}

struct Checker {
    spell: ISpellChecker,
    scripts: Vec<Script>,
}

impl Cache {
    fn sync(&mut self, factory: &ISpellCheckerFactory) {
        let desired = desired_languages();
        if self.desired.as_ref() == Some(&desired) {
            return;
        }
        let supported = supported_languages(factory);
        let tags = resolve_languages(&desired, &supported);
        self.desired = Some(desired);
        self.checkers = tags
            .into_iter()
            .filter_map(|tag| {
                let wide: Vec<u16> = tag.encode_utf16().chain(std::iter::once(0)).collect();
                let spell = unsafe { factory.CreateSpellChecker(PCWSTR::from_raw(wide.as_ptr())) }.ok()?;
                let scripts = locale_scripts(&tag);
                Some(Checker { spell, scripts })
            })
            .collect();
    }

    fn check(&self, text: &str) -> Vec<Range<usize>> {
        if self.checkers.is_empty() {
            return Vec::new();
        }
        let utf16 = Utf16Text::new(text);
        let results: Vec<(&[Script], Vec<Range<usize>>)> = self
            .checkers
            .iter()
            .map(|checker| (checker.scripts.as_slice(), check_with(&checker.spell, &utf16)))
            .collect();
        merge_errors(text, &results)
    }

    fn suggest(&self, word: &str) -> Vec<String> {
        let script = word_script(word);
        let wide: Vec<u16> = word.encode_utf16().chain(std::iter::once(0)).collect();
        let mut found = Vec::new();
        for checker in &self.checkers {
            if let Some(script) = script
                && !checker.scripts.contains(&script)
            {
                continue;
            }
            let Ok(list) = (unsafe { checker.spell.Suggest(PCWSTR::from_raw(wide.as_ptr())) }) else {
                continue;
            };
            let mut slots = [PWSTR::null(); 8];
            loop {
                let mut fetched = 0u32;
                let hr = unsafe { list.Next(&mut slots, Some(&mut fetched)) };
                let count = (fetched as usize).min(slots.len());
                for ptr in slots.iter_mut().take(count) {
                    if !ptr.is_null() {
                        if let Ok(text) = unsafe { ptr.to_string() }
                            && !text.is_empty()
                            && !found.iter().any(|seen: &String| seen == &text)
                            && found.len() < MAX_SUGGESTIONS
                        {
                            found.push(text);
                        }
                        unsafe { CoTaskMemFree(Some(ptr.0.cast())) };
                        *ptr = PWSTR::null();
                    }
                }
                if hr != S_OK || count == 0 || found.len() >= MAX_SUGGESTIONS {
                    break;
                }
            }
        }
        found
    }

    fn add(&self, word: &str) {
        let script = word_script(word);
        let wide: Vec<u16> = word.encode_utf16().chain(std::iter::once(0)).collect();
        for checker in &self.checkers {
            if let Some(script) = script
                && !checker.scripts.contains(&script)
            {
                continue;
            }
            let _ = unsafe { checker.spell.Add(PCWSTR::from_raw(wide.as_ptr())) };
        }
    }
}

fn check_with(checker: &ISpellChecker, text: &Utf16Text) -> Vec<Range<usize>> {
    let Ok(errors) = (unsafe { checker.Check(PCWSTR::from_raw(text.wide.as_ptr())) }) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    loop {
        let mut item = None;
        if unsafe { errors.Next(&mut item) } != S_OK {
            break;
        }
        let Some(error) = item else {
            break;
        };
        let action = unsafe { error.CorrectiveAction() }.unwrap_or(CORRECTIVE_ACTION_NONE);
        if action == CORRECTIVE_ACTION_NONE {
            continue;
        }
        let (Ok(start), Ok(len)) = (unsafe { error.StartIndex() }, unsafe { error.Length() }) else {
            continue;
        };
        if let Some(range) = text.utf8_range(start as usize, len as usize) {
            found.push(range);
        }
    }
    found
}

fn desired_languages() -> Vec<String> {
    let mut tags = keyboard_languages();
    tags.extend(ui_languages());
    let mut unique = Vec::new();
    for tag in tags {
        if !unique.iter().any(|seen: &String| seen.eq_ignore_ascii_case(&tag)) {
            unique.push(tag);
        }
    }
    unique
}

fn keyboard_languages() -> Vec<String> {
    let count = unsafe { GetKeyboardLayoutList(None) };
    if count <= 0 {
        return Vec::new();
    }
    let mut handles = vec![HKL::default(); count as usize];
    let written = unsafe { GetKeyboardLayoutList(Some(&mut handles)) };
    if written <= 0 {
        return Vec::new();
    }
    handles.into_iter().take(written as usize).filter_map(|hkl| locale_name((hkl.0 as usize & 0xFFFF) as u32)).collect()
}

fn locale_name(lcid: u32) -> Option<String> {
    let mut buf = [0u16; LOCALE_NAME_MAX_LENGTH as usize];
    let len = unsafe { LCIDToLocaleName(lcid, Some(&mut buf), 0) };
    if len <= 1 {
        return None;
    }
    buf.get(..(len as usize).saturating_sub(1)).map(String::from_utf16_lossy)
}

fn ui_languages() -> Vec<String> {
    let (mut count, mut chars) = (0u32, 0u32);
    if unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, None, &mut chars) }.is_err() || chars == 0 {
        return Vec::new();
    }
    let mut buf = vec![0u16; chars as usize];
    let ok = unsafe {
        GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, Some(PWSTR::from_raw(buf.as_mut_ptr())), &mut chars)
    };
    if ok.is_err() {
        return Vec::new();
    }
    buf.split(|&unit| unit == 0).take_while(|slice| !slice.is_empty()).map(String::from_utf16_lossy).collect()
}

fn supported_languages(factory: &ISpellCheckerFactory) -> Vec<String> {
    let Ok(list) = (unsafe { factory.SupportedLanguages() }) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut slots = [PWSTR::null(); 16];
    loop {
        let mut fetched = 0u32;
        let hr = unsafe { list.Next(&mut slots, Some(&mut fetched)) };
        let count = (fetched as usize).min(slots.len());
        for ptr in slots.iter_mut().take(count) {
            if !ptr.is_null() {
                if let Ok(tag) = unsafe { ptr.to_string() } {
                    found.push(tag);
                }
                unsafe { CoTaskMemFree(Some(ptr.0.cast())) };
                *ptr = PWSTR::null();
            }
        }
        if hr != S_OK || count == 0 {
            break;
        }
    }
    found
}

fn locale_scripts(tag: &str) -> Vec<Script> {
    let wide: Vec<u16> = tag.encode_utf16().chain(std::iter::once(0)).collect();
    let mut buf = [0u16; 64];
    let len = unsafe { GetLocaleInfoEx(PCWSTR::from_raw(wide.as_ptr()), LOCALE_SSCRIPTS, Some(&mut buf)) };
    if len <= 1 {
        return Vec::new();
    }
    let raw = buf.get(..(len as usize).saturating_sub(1)).map(String::from_utf16_lossy).unwrap_or_default();
    let mut scripts = Vec::new();
    for code in raw.split(';').filter(|part| !part.is_empty()) {
        let script = Script::from_iso(code);
        if !scripts.contains(&script) {
            scripts.push(script);
        }
    }
    scripts
}

fn resolve_languages(desired: &[String], supported: &[String]) -> Vec<String> {
    let mut chosen: Vec<String> = Vec::new();
    for want in desired {
        if chosen.len() >= MAX_LANGUAGES {
            break;
        }
        let primary = primary_language(want);
        let matched = supported
            .iter()
            .find(|tag| tag.eq_ignore_ascii_case(want))
            .or_else(|| supported.iter().find(|tag| primary_language(tag).eq_ignore_ascii_case(primary)));
        if let Some(tag) = matched
            && !chosen.iter().any(|seen| seen.eq_ignore_ascii_case(tag))
        {
            chosen.push(tag.clone());
        }
    }
    if chosen.is_empty()
        && let Some(first) = supported.first()
    {
        chosen.push(first.clone());
    }
    chosen
}

fn primary_language(tag: &str) -> &str {
    tag.split('-').next().unwrap_or(tag)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Script {
    Latin,
    Cyrillic,
    Greek,
    Arabic,
    Hebrew,
    Devanagari,
    Other,
}

impl Script {
    fn from_iso(code: &str) -> Self {
        match code {
            "Latn" => Self::Latin,
            "Cyrl" => Self::Cyrillic,
            "Grek" => Self::Greek,
            "Arab" => Self::Arabic,
            "Hebr" => Self::Hebrew,
            "Deva" => Self::Devanagari,
            _ => Self::Other,
        }
    }

    fn of_char(c: char) -> Option<Self> {
        if !c.is_alphabetic() {
            return None;
        }
        Some(match c {
            'A'..='Z' | 'a'..='z' | '\u{00C0}'..='\u{024F}' | '\u{1E00}'..='\u{1EFF}' => Self::Latin,
            '\u{0400}'..='\u{052F}' | '\u{2DE0}'..='\u{2DFF}' | '\u{A640}'..='\u{A69F}' => Self::Cyrillic,
            '\u{0370}'..='\u{03FF}' | '\u{1F00}'..='\u{1FFF}' => Self::Greek,
            '\u{0600}'..='\u{06FF}' | '\u{0750}'..='\u{077F}' | '\u{08A0}'..='\u{08FF}' => Self::Arabic,
            '\u{0590}'..='\u{05FF}' => Self::Hebrew,
            '\u{0900}'..='\u{097F}' => Self::Devanagari,
            _ => Self::Other,
        })
    }
}

fn word_script(word: &str) -> Option<Script> {
    let mut counts = [(Script::Latin, 0usize); 7];
    let scripts = [
        Script::Latin,
        Script::Cyrillic,
        Script::Greek,
        Script::Arabic,
        Script::Hebrew,
        Script::Devanagari,
        Script::Other,
    ];
    for (slot, script) in counts.iter_mut().zip(scripts) {
        slot.0 = script;
    }
    for c in word.chars() {
        let Some(script) = Script::of_char(c) else {
            continue;
        };
        if let Some((_, count)) = counts.iter_mut().find(|(kind, _)| *kind == script) {
            *count += 1;
        }
    }
    counts.into_iter().filter(|(_, count)| *count > 0).max_by_key(|(_, count)| *count).map(|(script, _)| script)
}

struct Utf16Text {
    wide: Vec<u16>,
    utf8_at: Vec<usize>,
}

impl Utf16Text {
    fn new(text: &str) -> Self {
        let mut wide = Vec::with_capacity(text.len() + 1);
        let mut utf8_at = Vec::with_capacity(text.len() + 1);
        let mut pair = [0u16; 2];
        for (byte, c) in text.char_indices() {
            let safe = if c == '\0' { ' ' } else { c };
            for unit in safe.encode_utf16(&mut pair) {
                wide.push(*unit);
                utf8_at.push(byte);
            }
        }
        wide.push(0);
        utf8_at.push(text.len());
        Self { wide, utf8_at }
    }

    fn utf8_range(&self, start: usize, len: usize) -> Option<Range<usize>> {
        let end = start.checked_add(len)?;
        let from = *self.utf8_at.get(start)?;
        let to = *self.utf8_at.get(end)?;
        (from < to).then_some(from..to)
    }
}

fn overlaps(a: &Range<usize>, b: &Range<usize>) -> bool {
    a.start < b.end && b.start < a.end
}

fn merge_errors(text: &str, results: &[(&[Script], Vec<Range<usize>>)]) -> Vec<Range<usize>> {
    let mut candidates = Vec::new();
    for (scripts, errors) in results {
        for range in errors {
            let Some(word) = text.get(range.clone()) else {
                continue;
            };
            let Some(script) = word_script(word) else {
                continue;
            };
            if scripts.contains(&script) {
                candidates.push((range.clone(), script));
            }
        }
    }
    candidates.sort_by_key(|(range, _)| (range.start, range.end));
    let mut kept: Vec<Range<usize>> = Vec::new();
    for (range, script) in candidates {
        let agreed = results
            .iter()
            .filter(|(scripts, _)| scripts.contains(&script))
            .all(|(_, errors)| errors.iter().any(|other| overlaps(other, &range)));
        if !agreed {
            continue;
        }
        if let Some(last) = kept.last_mut()
            && range.start <= last.end
        {
            last.end = last.end.max(range.end);
        } else {
            kept.push(range);
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_ranges_map_ascii_cyrillic_and_emoji_to_utf8() {
        let text = "a превет 😀 helo";
        let encoded = Utf16Text::new(text);
        let cyr = text.find("превет").expect("cyr");
        assert_eq!(encoded.utf8_range(2, 6), Some(cyr..cyr + "превет".len()));
        let lat = text.find("helo").expect("lat");
        assert_eq!(encoded.utf8_range(12, 4), Some(lat..lat + "helo".len()));
        assert_eq!(encoded.utf8_range(99, 1), None);
        assert_eq!(encoded.utf8_range(2, 0), None);
    }

    #[test]
    fn script_grouped_merge_supports_mixed_languages_and_same_script_intersection() {
        let text = "привет превет hello Hallo helo Γεια";
        let span = |word: &str| {
            let start = text.find(word).expect("word");
            start..start + word.len()
        };
        let ru = vec![span("превет"), span("hello"), span("Hallo"), span("helo")];
        let en = vec![span("привет"), span("превет"), span("Hallo"), span("helo"), span("Γεια")];
        let de = vec![span("hello"), span("helo")];
        let merged = merge_errors(text, &[(&[Script::Cyrillic], ru), (&[Script::Latin], en), (&[Script::Latin], de)]);
        assert_eq!(merged, vec![span("превет"), span("helo")]);
    }

    #[test]
    fn language_resolution_matches_exact_falls_back_to_primary_and_dedups() {
        let desired = vec!["en-GB".into(), "ru-RU".into(), "en-us".into(), "ja-JP".into()];
        let supported = vec!["en-US".into(), "ru-RU".into(), "de-DE".into()];
        assert_eq!(resolve_languages(&desired, &supported), vec!["en-US", "ru-RU"]);
        assert_eq!(resolve_languages(&["ja-JP".into()], &supported), vec!["en-US"]);
    }
}
