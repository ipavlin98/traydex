use super::input::outer_corners;
use super::{Session, Spec, Suite, same_file, spec, write};
use crate::explorer::{self, Explorer};
use crate::helper::{self, Payload};
use crate::{Ctx, app, expect_eq, input, mismatch, pause, wait, win};
use anyhow::{Context, Result};
use serde_json::json;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_A, VK_CONTROL};

pub const SUITE: Suite = Suite { id: "dnd", title: "Drag and drop (OLE)", specs, run };

fn specs() -> Vec<Spec> {
    vec![
        spec(
            "explorer-to-shelf",
            "Files and a folder from Explorer land on the shelf, the panel shows up by itself",
            true,
        ),
        spec("auto-hide", "The panel shows up while dragging and hides after a drop elsewhere", true),
        spec("archive-tile", "Dropping a file on the archive tile: the archive is correct, the source is intact", true),
        spec(
            "plugin-bundle",
            "A .tdx plugin bundle from Explorer gets installed instead of landing on the shelf",
            true,
        ),
        spec("shelf-to-explorer", "Cards from the shelf are copied to Explorer", true),
        spec(
            "shelf-to-tile",
            "Dragging from the shelf opens the tiles, and an item dropped on a tile is processed",
            true,
        ),
        spec("text-source", "Text from a source window with a real DoDragDrop becomes a note", true),
        spec(
            "note-to-app",
            "A note dropped on another app gives it the picture and pastes the text, the clipboard comes back",
            true,
        ),
        spec("note-to-field", "A note dropped on a plain text field fills it without touching the clipboard", true),
        spec("leaves-after-drop", "With the setting on, a card dropped on another app leaves the shelf", true),
        spec(
            "corner-drag",
            "Dragging into the hot corner area shows the panel even with auto-show off, and the drop works",
            true,
        ),
        spec(
            "right-click-hides",
            "A right click during a drag hides even a pinned panel, keeps the drag going and doesn't reach Windows",
            true,
        ),
    ]
}

const CORNER_DRAG_ZONE: i32 = 440;
const PLUGIN_ID: &str = "e2e-plugin";
const NOTE_TEXT: &str = "Первая строка\r\nсхема.png\r\nвторая — 42";

fn note_with_picture(ctx: &Ctx) -> Result<(POINT, PathBuf)> {
    ctx.reset()?;
    let picture = write(&ctx.sandbox.folder("dnd-note")?.join("схема.png"), b"picture")?;
    let attached = app::path_item(&picture);
    let id = attached["id"].as_str().context("the picture has an id")?.to_owned();
    let mut note = app::note_item(ctx, &format!("Первая строка\n@[схема.png](traydex:{id})\nвторая — 42"))?;
    note["kind"] = json!("Note");
    let grab = format!("item:{}", note["id"].as_str().context("the note has an id")?);
    let mut settings = app::settings(ctx);
    settings["separate_notes"] = json!(false);
    ctx.start(settings, vec![note, attached], zip_tile(), &[])?;
    let traydex = ctx.app()?;
    let diag = traydex.wait_diag("the note is on the shelf", Duration::from_secs(8), |d| d.has(&grab))?;
    Ok((traydex.point(&diag, &grab)?, picture))
}

fn write_bundle(path: &Path) -> Result<()> {
    let manifest = json!({ "id": PLUGIN_ID, "name": "E2E plugin", "entry": "main.ps1" }).to_string();
    let mut writer = zip::ZipWriter::new(fs::File::create(path)?);
    for (name, data) in [("action.json", manifest.as_str()), ("main.ps1", "exit 0")] {
        writer.start_file(name, zip::write::SimpleFileOptions::default())?;
        writer.write_all(data.as_bytes())?;
    }
    writer.finish()?;
    Ok(())
}

pub(super) fn zip_tile() -> serde_json::Value {
    json!([{ "type": "zip", "destination": "both" }])
}

fn offset(point: POINT, by: i32) -> POINT {
    POINT { x: point.x + by, y: point.y + by }
}

pub(super) fn start_drag(from: POINT) -> Result<()> {
    input::press(from)?;
    for by in [4, 8, 12, 18, 24] {
        input::move_to(offset(from, by));
        pause(40)?;
    }
    Ok(())
}

pub(super) fn wiggle_until<T>(
    what: &str,
    timeout: Duration,
    base: POINT,
    mut probe: impl FnMut() -> Option<T>,
) -> Result<T> {
    let mut tick = 0;
    wait(what, timeout, || {
        tick += 1;
        input::move_to(POINT { x: base.x + tick % 2, y: base.y });
        probe()
    })
}

fn drop_on(app: &crate::app::App, target: &str) -> Result<()> {
    let diag = wait("the panel showed the drop zone", Duration::from_secs(5), || {
        app.diag().filter(|d| d.dropping && d.has(target))
    })?;
    let point = app.point(&diag, target)?;
    input::glide(point, 24, Duration::from_millis(20))?;
    wiggle_until(&format!("cursor over \"{target}\""), Duration::from_secs(4), point, || {
        app.diag().filter(|d| d.over.as_deref() == Some(target))
    })?;
    pause(150)?;
    input::release(point)
}

fn read_note(app: &crate::app::App) -> Result<String> {
    let item = wait("the note appeared on the shelf", Duration::from_secs(6), || {
        app.diag().and_then(|d| d.items.into_iter().find(|i| i.kind == "Text"))
    })?;
    item.text.clone().or_else(|| fs::read_to_string(&item.path).ok()).context("note text not found")
}

pub(super) fn drag_into(ctx: &Ctx, from: POINT, target: &str) -> Result<()> {
    start_drag(from)?;
    let app = ctx.app()?;
    let hold = offset(from, 24);
    wiggle_until("the panel appeared when the drag started", Duration::from_secs(6), hold, || {
        app.shown().then_some(())
    })?;
    drop_on(&app, target)
}

struct Source {
    folder: PathBuf,
    alpha: PathBuf,
    beta: PathBuf,
    gamma: PathBuf,
}

fn source(ctx: &Ctx) -> Result<Source> {
    let folder = ctx.sandbox.folder("dnd-src")?;
    let alpha = write(&folder.join("alpha.txt"), &super::pattern(1, 3000))?;
    let beta = write(&folder.join("бета файл.txt"), "Проверка перетаскивания — бета".as_bytes())?;
    let gamma = folder.join("gamma");
    write(&gamma.join("inner.txt"), b"inner file")?;
    Ok(Source { folder, alpha, beta, gamma })
}

fn hidden(ctx: &Ctx) -> Result<()> {
    ctx.reset()?;
    ctx.start(app::settings(ctx), vec![], zip_tile(), &["--autostart"])?;
    pause(500)
}

fn run(s: &mut Session) {
    s.run("explorer-to-shelf", |ctx| {
        hidden(ctx)?;
        let src = source(ctx)?;
        let window = explorer::open(&src.folder, ctx.layout.explorer)?;
        let alpha = Explorer::center(window.item("alpha.txt")?);
        input::click(alpha)?;
        pause(300)?;
        input::chord(&[VK_CONTROL, VK_A])?;
        pause(input::double_click_time() + 200)?;
        let alpha = Explorer::center(window.item("alpha.txt")?);
        drag_into(ctx, alpha, "zone")?;
        let app = ctx.app()?;
        wait("three items from Explorer on the shelf", Duration::from_secs(8), || {
            let saved = app.saved_paths();
            [&src.alpha, &src.beta, &src.gamma].iter().all(|p| saved.contains(p)).then_some(())
        })
        .map_err(|_| {
            mismatch("items from Explorer on the shelf", [&src.alpha, &src.beta, &src.gamma], app.saved_paths())
        })?;
        Ok(())
    });

    s.run("auto-hide", |ctx| {
        hidden(ctx)?;
        let src = source(ctx)?;
        let window = explorer::open(&src.folder, ctx.layout.explorer)?;
        let alpha = Explorer::center(window.item("alpha.txt")?);
        start_drag(alpha)?;
        let app = ctx.app()?;
        wiggle_until("the panel appeared when the drag started", Duration::from_secs(6), offset(alpha, 24), || {
            app.shown().then_some(())
        })?;
        let away = win::center(ctx.layout.helper);
        input::glide(away, 20, Duration::from_millis(20))?;
        pause(300)?;
        input::release(away)?;
        app.wait_shown(false, "the panel hid after a drop elsewhere", Duration::from_secs(6))?;
        expect_eq("nothing was added to the shelf", Vec::<PathBuf>::new(), app.saved_paths())?;
        Ok(())
    });

    s.run("archive-tile", |ctx| {
        hidden(ctx)?;
        let src = source(ctx)?;
        let original = fs::read(&src.alpha)?;
        let window = explorer::open(&src.folder, ctx.layout.explorer)?;
        let alpha = Explorer::center(window.item("alpha.txt")?);
        drag_into(ctx, alpha, "tile:0")?;
        let archive = src.folder.join("alpha.zip");
        let entries =
            wait("the archive was created next to the source", Duration::from_secs(10), || read_zip(&archive).ok())?;
        expect_eq("archive contents", vec![("alpha.txt".to_string(), original.clone())], entries)?;
        expect_eq("the source file didn't change", original, fs::read(&src.alpha)?)?;
        expect_eq("only the new archive is on the shelf", vec![archive.clone()], ctx.app()?.saved_paths())?;
        expect_eq("archive path on the clipboard", Some(archive.display().to_string()), crate::win::clipboard_text())?;
        Ok(())
    });

    s.run("plugin-bundle", |ctx| {
        hidden(ctx)?;
        let folder = ctx.sandbox.folder("dnd-plugin")?;
        write_bundle(&folder.join("plugin.tdx"))?;
        let window = explorer::open(&folder, ctx.layout.explorer)?;
        let bundle = Explorer::center(window.item("plugin.tdx")?);
        drag_into(ctx, bundle, "zone")?;
        let app = ctx.app()?;
        let manifest = app.data().join("actions").join("custom").join(PLUGIN_ID).join("action.json");
        wait("the plugin was unpacked into the actions folder", Duration::from_secs(8), || {
            manifest.is_file().then_some(())
        })?;
        expect_eq("the plugin bundle didn't land on the shelf", Vec::<PathBuf>::new(), app.saved_paths())?;
        Ok(())
    });

    s.run("shelf-to-explorer", |ctx| {
        ctx.reset()?;
        let src = source(ctx)?;
        let target = ctx.sandbox.folder("dnd-dst")?;
        let window = explorer::open(&target, ctx.layout.explorer)?;
        let drop = window.empty_point()?;
        let items = vec![app::path_item(&src.alpha), app::path_item(&src.beta), app::path_item(&src.gamma)];
        ctx.start(app::settings(ctx), items, zip_tile(), &[])?;
        let traydex = ctx.app()?;
        let diag = traydex.wait_diag("the panel has the \"drag everything\" button", Duration::from_secs(8), |d| {
            d.has("drag-all") && d.items.len() == 3
        })?;
        let grab = traydex.point(&diag, "drag-all")?;
        input::drag(grab, drop, 30)?;
        let copies = [
            (src.alpha.clone(), target.join("alpha.txt")),
            (src.beta.clone(), target.join("бета файл.txt")),
            (src.gamma.join("inner.txt"), target.join("gamma").join("inner.txt")),
        ];
        wait("the files and the folder were copied to Explorer", Duration::from_secs(10), || {
            copies.iter().all(|(from, to)| same_file(from, to)).then_some(())
        })
        .map_err(|_| {
            let present: Vec<String> = fs::read_dir(&target)
                .map(|e| e.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
                .unwrap_or_default();
            mismatch("copies in the target folder", ["alpha.txt", "бета файл.txt", "gamma\\inner.txt"], present)
        })?;
        for path in [&src.alpha, &src.beta, &src.gamma] {
            expect_eq(&format!("source still in place: {}", path.display()), true, path.exists())?;
        }
        Ok(())
    });

    s.run("shelf-to-tile", |ctx| {
        ctx.reset()?;
        let src = source(ctx)?;
        let original = fs::read(&src.alpha)?;
        ctx.start(app::settings(ctx), vec![app::path_item(&src.alpha)], zip_tile(), &[])?;
        let traydex = ctx.app()?;
        let diag = traydex.wait_diag("the shelf has the \"drag everything\" button", Duration::from_secs(8), |d| {
            d.has("drag-all") && d.items.len() == 1
        })?;
        let grab = traydex.point(&diag, "drag-all")?;
        drag_into(ctx, grab, "tile:0")?;
        let archive = src.folder.join("alpha.zip");
        let entries =
            wait("the archive was created next to the source", Duration::from_secs(10), || read_zip(&archive).ok())?;
        expect_eq("archive contents", vec![("alpha.txt".to_string(), original)], entries)?;
        Ok(())
    });

    s.run("text-source", |ctx| {
        hidden(ctx)?;
        let text = "E2E: текст из окна-источника — 42";
        helper::arm(Payload::Text(text.into()));
        drag_into(ctx, win::center(ctx.layout.helper), "zone")?;
        let app = ctx.app()?;
        expect_eq("note text", text.to_string(), read_note(&app)?)?;
        let effect = wait("the source got the drop result", Duration::from_secs(3), helper::effect)?;
        expect_eq("the drop was accepted as a copy", 1, effect)?;
        Ok(())
    });

    s.run("note-to-app", |ctx| {
        let (from, picture) = note_with_picture(ctx)?;
        let own = "скопировано раньше";
        anyhow::ensure!(win::set_clipboard_text(own), "couldn't fill the clipboard");
        helper::accept_files(true);
        input::drag(from, win::center(ctx.layout.helper), 30)?;
        let pasted = wait("the text was pasted after the drop", Duration::from_secs(8), helper::pasted);
        let dropped = helper::dropped();
        helper::accept_files(false);
        expect_eq("the app got only the picture, without the .txt", Some(vec![picture]), dropped)?;
        expect_eq("pasted text", NOTE_TEXT.to_string(), pasted?)?;
        wait("the clipboard came back", Duration::from_secs(5), || win::clipboard_text().filter(|text| text == own))
            .map_err(|_| mismatch("clipboard after the paste", own, win::clipboard_text().unwrap_or_default()))?;
        Ok(())
    });

    s.run("note-to-field", |ctx| {
        let (from, picture) = note_with_picture(ctx)?;
        anyhow::ensure!(win::set_clipboard_text("скопировано раньше"), "couldn't fill the clipboard");
        let untouched = win::clipboard_changes();
        helper::show_field(true);
        helper::accept_files(true);
        input::drag(from, win::center(ctx.layout.helper), 30)?;
        let filled = wait("the text came to the field", Duration::from_secs(8), helper::field_text);
        let dropped = helper::dropped();
        helper::accept_files(false);
        helper::show_field(false);
        expect_eq("the app got only the picture", Some(vec![picture]), dropped)?;
        expect_eq("text in the field", NOTE_TEXT.to_string(), filled?)?;
        expect_eq("clipboard changes", untouched, win::clipboard_changes())?;
        Ok(())
    });

    s.run("leaves-after-drop", |ctx| {
        ctx.reset()?;
        let src = source(ctx)?;
        let mut settings = app::settings(ctx);
        settings["drag_removes"] = json!(true);
        ctx.start(settings, vec![app::path_item(&src.alpha)], zip_tile(), &[])?;
        let traydex = ctx.app()?;
        let diag = traydex.wait_diag("the card is on the shelf", Duration::from_secs(8), |d| d.has("drag-all"))?;
        let from = traydex.point(&diag, "drag-all")?;
        helper::accept_files(true);
        input::drag(from, win::center(ctx.layout.helper), 30)?;
        let dropped = wait("the app got the file", Duration::from_secs(5), helper::dropped);
        helper::accept_files(false);
        expect_eq("dropped files", vec![src.alpha.clone()], dropped?)?;
        wait("the card left the shelf", Duration::from_secs(5), || traydex.saved_paths().is_empty().then_some(()))?;
        expect_eq("the file itself is intact", true, src.alpha.exists())?;
        Ok(())
    });

    s.run("corner-drag", |ctx| {
        let from = win::center(ctx.layout.helper);
        let reach = |tip: &POINT| (tip.x - from.x).abs().max((tip.y - from.y).abs());
        let (corner, tip, (dx, dy)) = outer_corners()
            .into_iter()
            .max_by_key(|(_, tip, _)| reach(tip))
            .context("the primary monitor has no outer corner (every corner borders another monitor)")?;
        let zone = CORNER_DRAG_ZONE * ctx.layout.dpi as i32 / 96;
        anyhow::ensure!(
            reach(&tip) > zone,
            "the drag source is in the area near corner {corner}, the screen is too small"
        );
        ctx.reset()?;
        let mut settings = app::settings(ctx);
        settings["automatic"] = json!(false);
        settings["corner"] = corner.into();
        settings["corner_drag"] = json!(true);
        ctx.start(settings, vec![], zip_tile(), &["--autostart"])?;
        pause(500)?;
        let text = "E2E: drag into the hot corner";
        helper::arm(Payload::Text(text.into()));
        start_drag(from)?;
        pause(600)?;
        let app = ctx.app()?;
        expect_eq("without auto-show the drag didn't show the panel by itself", false, app.shown())?;
        let inward = 300 * ctx.layout.dpi as i32 / 96;
        let area = POINT { x: tip.x - dx * inward, y: tip.y - dy * inward };
        input::glide(area, 30, Duration::from_millis(15))?;
        wiggle_until(
            &format!("the area near hot corner {corner} showed the panel during the drag"),
            Duration::from_secs(4),
            area,
            || app.shown().then_some(()),
        )?;
        drop_on(&app, "zone")?;
        expect_eq("note text", text.to_string(), read_note(&app)?)?;
        Ok(())
    });

    s.run("right-click-hides", |ctx| {
        ctx.reset()?;
        let mut settings = app::settings(ctx);
        settings["pinned"] = json!(true);
        ctx.start(settings, vec![], zip_tile(), &["--autostart"])?;
        pause(500)?;
        helper::arm(Payload::Text("E2E: cancel with the right button".into()));
        let from = win::center(ctx.layout.helper);
        start_drag(from)?;
        let app = ctx.app()?;
        wiggle_until("the panel appeared when the drag started", Duration::from_secs(6), offset(from, 24), || {
            app.shown().then_some(())
        })?;
        input::right_click()?;
        app.wait_shown(false, "the panel hid on the right click", Duration::from_secs(4))?;
        pause(300)?;
        expect_eq("the drag goes on after the right click", None, helper::effect())?;
        input::move_to(offset(from, 24));
        input::release(offset(from, 24))?;
        wait("the drag ended on release", Duration::from_secs(4), helper::effect)?;
        expect_eq("the right click didn't reach the window under the cursor", 0, helper::right_button_messages())?;
        expect_eq("nothing was added to the shelf", Vec::<PathBuf>::new(), app.saved_paths())?;
        Ok(())
    });
}

fn read_zip(path: &Path) -> Result<Vec<(String, Vec<u8>)>> {
    let mut archive = zip::ZipArchive::new(fs::File::open(path)?)?;
    let mut entries = Vec::new();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        entries.push((file.name()?.to_string(), bytes));
    }
    Ok(entries)
}
