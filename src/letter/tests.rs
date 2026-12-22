use super::*;
use crate::testing::{Sandbox, item, png};
use std::path::PathBuf;

fn letter(template: &str, items: &[Item]) -> Letter {
    let mut stored = template.to_owned();
    for (index, item) in items.iter().enumerate() {
        stored = stored.replace(&format!("#{index}"), &mention::token(&item.id, &item.title));
    }
    let items = items.to_vec();
    Letter::new(stored, move |id| items.iter().find(|item| item.id == *id).cloned())
}

fn screenshot(sandbox: &Sandbox) -> Item {
    item(Kind::Image, "Изображение 3 × 2", sandbox.file("image-1.png", png(3, 2)), None)
}

#[test]
fn screenshots_leave_no_trace_in_the_text() {
    let sandbox = Sandbox::new();
    let shot = [screenshot(&sandbox)];
    for (template, expected) in [
        ("Кнопка #0 съехала", "Кнопка съехала"),
        ("#0 вот так", "вот так"),
        ("Смотри: #0", "Смотри:"),
        ("Было:\n#0\nСтало:", "Было:\nСтало:"),
        ("Было:\n\n#0\n\nСтало:", "Было:\n\nСтало:"),
        ("Список:\n- #0\n- пункт", "Список:\n- пункт"),
        ("#0\n\nТекст", "Текст"),
        ("Без\n\n\nкартинок", "Без\n\n\nкартинок"),
    ] {
        assert_eq!(letter(template, &shot).text(), expected, "{template:?}");
    }
}

#[test]
fn other_mentions_read_as_their_name_or_content() {
    let sandbox = Sandbox::new();
    let items = [
        item(Kind::File, "отчёт.pdf", sandbox.file("отчёт.pdf", "x"), None),
        item(Kind::Image, "схема.png", sandbox.file("схема.png", png(1, 1)), None),
        item(Kind::Link, "example", PathBuf::new(), Some("https://example.com/a?b=1")),
    ];
    let letter = letter("Глянь #0 и #1, детали: #2 @[старое](traydex:gone)", &items);
    assert_eq!(letter.text(), "Глянь отчёт.pdf и схема.png, детали: https://example.com/a?b=1 старое");
    let files: Vec<String> = letter.files().into_iter().map(|file| file.title).collect();
    assert_eq!(files, ["отчёт.pdf", "схема.png"]);
}

#[test]
fn rich_text_keeps_pictures_between_the_lines() {
    let sandbox = Sandbox::new();
    let html = letter("a < b\n#0\nконец", &[screenshot(&sandbox)]).html();
    let image = format!(r#"<img src="data:image/png;base64,{}">"#, base64(&png(3, 2)));
    assert_eq!(html, format!("a &lt; b<br>\n{image}<br>\nконец"));
}

#[test]
fn a_note_of_attachments_alone_is_just_files() {
    let sandbox = Sandbox::new();
    let shot = [screenshot(&sandbox)];
    assert!(letter(" #0\n#0 ", &shot).only_files());
    assert_eq!(letter(" #0\n#0 ", &shot).files().len(), 1);
    assert!(!letter("#0 и", &shot).only_files());
    assert!(!letter("", &[]).only_files());
}
