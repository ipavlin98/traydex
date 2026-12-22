use crate::actions::{base64, mime};
use crate::store::{Item, ItemId, Kind, mention};
use std::fs;

const DROPPED: char = '\u{FFFC}';

#[derive(Clone)]
enum Piece {
    Text(String),
    Attached(Item),
}

#[derive(Clone)]
pub struct Letter {
    pieces: Vec<Piece>,
    stored: String,
}

pub struct Parcel {
    pub items: Vec<Item>,
    pub letter: Option<Letter>,
}

impl From<Vec<Item>> for Parcel {
    fn from(items: Vec<Item>) -> Self {
        Self { items, letter: None }
    }
}

impl From<Letter> for Parcel {
    fn from(letter: Letter) -> Self {
        Self { items: Vec::new(), letter: Some(letter) }
    }
}

impl Letter {
    pub fn new(stored: String, find: impl Fn(&ItemId) -> Option<Item>) -> Self {
        let mut pieces = Vec::new();
        let mut last = 0;
        for mention in mention::mentions(&stored) {
            pieces.push(Piece::Text(stored.get(last..mention.range.start).unwrap_or_default().to_owned()));
            last = mention.range.end;
            pieces.push(match find(&mention.id) {
                Some(item) => match item.shown_text() {
                    Some(text) => Piece::Text(text.trim().to_owned()),
                    None => Piece::Attached(item),
                },
                None => Piece::Text(mention.name.to_owned()),
            });
        }
        pieces.push(Piece::Text(stored.get(last..).unwrap_or_default().to_owned()));
        Self { pieces, stored }
    }

    pub fn stored(&self) -> &str {
        &self.stored
    }

    pub fn files(&self) -> Vec<Item> {
        let mut files: Vec<Item> = Vec::new();
        for piece in &self.pieces {
            if let Piece::Attached(item) = piece
                && !files.iter().any(|file| file.id == item.id)
            {
                files.push(item.clone());
            }
        }
        files
    }

    pub fn only_files(&self) -> bool {
        let mut attached = false;
        for piece in &self.pieces {
            match piece {
                Piece::Text(text) if !text.trim().is_empty() => return false,
                Piece::Text(_) => {}
                Piece::Attached(_) => attached = true,
            }
        }
        attached
    }

    pub fn pictured(&self) -> bool {
        self.pieces.iter().any(|piece| matches!(piece, Piece::Attached(item) if item.kind == Kind::Image))
    }

    pub fn text(&self) -> String {
        if self.only_files() {
            return String::new();
        }
        let mut raw = String::new();
        for piece in &self.pieces {
            match piece {
                Piece::Text(text) => raw.push_str(&text.replace(DROPPED, "")),
                Piece::Attached(item) if nameless(item) => raw.push(DROPPED),
                Piece::Attached(item) => raw.push_str(&item.title),
            }
        }
        close_gaps(&raw)
    }

    pub fn html(&self) -> String {
        let mut html = String::new();
        for piece in &self.pieces {
            match piece {
                Piece::Text(text) => html.push_str(&escape(text)),
                Piece::Attached(item) => match picture(item) {
                    Some(picture) => html.push_str(&picture),
                    None => html.push_str(&escape(&item.title)),
                },
            }
        }
        html
    }
}

fn nameless(item: &Item) -> bool {
    item.kind == Kind::Image && item.path.file_name().is_none_or(|name| name.to_string_lossy() != item.title)
}

fn close_gaps(raw: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut closed = false;
    for line in raw.split('\n') {
        let blank = line.trim().is_empty();
        if blank && std::mem::take(&mut closed) && lines.last().is_none_or(|last| last.trim().is_empty()) {
            continue;
        }
        if !line.contains(DROPPED) {
            closed = false;
            lines.push(line.to_owned());
            continue;
        }
        let rest = line.replace(&format!(" {DROPPED}"), "").replace(&format!("{DROPPED} "), "").replace(DROPPED, "");
        closed = matches!(rest.trim(), "" | "-" | "*");
        if !closed {
            lines.push(rest);
        }
    }
    lines.join("\n")
}

fn picture(item: &Item) -> Option<String> {
    if item.kind != Kind::Image {
        return None;
    }
    let bytes = fs::read(&item.path).inspect_err(|error| log::warn!("Couldn't read a note's picture: {error}")).ok()?;
    Some(format!(r#"<img src="data:{};base64,{}">"#, mime(&item.path), base64(&bytes)))
}

fn escape(text: &str) -> String {
    text.replace('\r', "")
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace("  ", "&nbsp; ")
        .replace('\n', "<br>\n")
}

#[cfg(test)]
mod tests;
