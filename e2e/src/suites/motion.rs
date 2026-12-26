use super::dnd::{start_drag, wiggle_until, zip_tile};
use super::input::{TOGGLE, focus_helper};
use super::{Session, Spec, Suite, none, spec};
use crate::app::{self, Diag};
use crate::frames::{Frames, OPACITY, offset};
use crate::helper::{self, Payload};
use crate::{Ctx, input, mismatch, pause, win};
use anyhow::{Context, Result};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::POINT;

pub const SUITE: Suite = Suite { id: "motion", title: "Animation smoothness", specs, run };

const NOTES: usize = 100;
const FADE_WATCH: Duration = Duration::from_millis(900);
const FADE_SETTLE_MS: u64 = 300;

fn specs() -> Vec<Spec> {
    vec![
        spec("fade-smooth", "Showing and hiding the window with animations runs at 120+ FPS", true),
        spec("fade-gradual", "The window appears and hides smoothly and without delay", true),
        spec("first-fade", "After a hidden start the animated window shows up visible the first time", true),
        spec("cancel-steady", "When a drag is cancelled the fading window keeps its contents", true),
    ]
}

fn log_path(ctx: &Ctx) -> Result<PathBuf> {
    fs::create_dir_all(&ctx.reports)?;
    Ok(ctx.reports.join("motion-frames.log"))
}

fn launch(ctx: &Ctx, animations: bool) -> Result<()> {
    ctx.reset()?;
    let mut settings = app::settings(ctx);
    settings["window_animations"] = animations.into();
    settings["automatic"] = false.into();
    settings["pinned"] = true.into();
    settings["size"] = serde_json::json!([540.0, 700.0]);
    let items = (0..NOTES)
        .map(|index| app::note_item(ctx, &format!("Note {index}: a row with long text that gets cut off in the list")))
        .collect::<Result<Vec<_>>>()?;
    ctx.start_measured(settings, items, none(), &log_path(ctx)?)?;
    ctx.app()?.wait_shown(true, "the panel is visible after start", Duration::from_secs(10))?;
    Ok(())
}

fn item_rects(ctx: &Ctx, min: usize) -> Result<(Diag, Vec<[i32; 4]>)> {
    let app = ctx.app()?;
    let diag = app.wait_diag("shelf items drawn", Duration::from_secs(10), |d| {
        d.marks.keys().filter(|mark| mark.starts_with("item:")).count() >= min
    })?;
    let mut rects: Vec<[i32; 4]> = diag
        .marks
        .keys()
        .filter(|mark| mark.starts_with("item:"))
        .filter_map(|mark| app.rect(&diag, mark).ok())
        .collect();
    rects.sort_by_key(|rect| (rect[1], rect[0]));
    Ok((diag, rects))
}

fn rows(ctx: &Ctx) -> Result<(POINT, POINT)> {
    let (_, rects) = item_rects(ctx, 5)?;
    let bottom = win::client(ctx.app()?.panel().context("panel not found")?).bottom;
    let centers: Vec<POINT> = rects
        .into_iter()
        .filter(|rect| rect[3] < bottom - 60)
        .map(|rect| POINT { x: (rect[0] + rect[2]) / 2 - 60, y: (rect[1] + rect[3]) / 2 })
        .collect();
    let first = *centers.first().context("no shelf rows")?;
    let last = *centers.last().context("no shelf rows")?;
    Ok((first, last))
}

fn toggles(ctx: &Ctx) -> Result<Frames> {
    let path = log_path(ctx)?;
    let from = offset(&path);
    for _ in 0..4 {
        focus_helper(ctx)?;
        input::chord(&TOGGLE)?;
        ctx.app()?.wait_shown(false, "the panel was hidden by the shortcut", Duration::from_secs(4))?;
        pause(300)?;
        input::chord(&TOGGLE)?;
        ctx.app()?.wait_shown(true, "the panel was shown by the shortcut", Duration::from_secs(4))?;
        pause(500)?;
    }
    Ok(Frames::read(&path, from, OPACITY))
}

fn within_budget(what: &str, frames: &Frames) -> Result<()> {
    println!();
    println!("    {what}: {}", frames.summary());
    frames.within_budget(what)
}

fn sample_pixel(probe: POINT, duration: Duration) -> Vec<(u64, [u8; 3])> {
    let started = Instant::now();
    let mut timeline: Vec<(u64, [u8; 3])> = Vec::new();
    while started.elapsed() < duration {
        if let Some(color) = win::screen_pixel(probe)
            && timeline.last().is_none_or(|(_, last)| *last != color)
        {
            timeline.push((started.elapsed().as_millis() as u64, color));
        }
    }
    timeline
}

fn watch(probe: POINT, during: impl FnOnce() -> Result<()>) -> Result<Vec<(u64, [u8; 3])>> {
    let sampler = std::thread::spawn(move || sample_pixel(probe, FADE_WATCH));
    let result = during();
    let timeline = sampler.join().map_err(|_| anyhow::anyhow!("the pixel sampling thread crashed"))?;
    result.map(|()| timeline)
}

fn gradual(what: &str, timeline: &[(u64, [u8; 3])]) -> Result<()> {
    let (Some((_, from)), Some((end, to))) = (timeline.first(), timeline.last()) else {
        return Err(mismatch(what, "pixel samples", "empty"));
    };
    let steps = timeline.iter().filter(|(_, color)| color != from && color != to).count();
    let started = timeline.get(1).map(|(at, _)| *at).unwrap_or_default();
    println!("    {what}: {} ms from the first change to the end, {steps} intermediate colors", end - started);
    if from == to {
        return Err(mismatch(what, "the color under the panel differs from the panel", format!("{timeline:?}")));
    }
    if steps < 3 || end - started > FADE_SETTLE_MS {
        return Err(mismatch(what, format!("smooth, at most {FADE_SETTLE_MS} ms"), format!("{timeline:?}")));
    }
    Ok(())
}

fn fade_gradual(ctx: &Ctx) -> Result<()> {
    launch(ctx, true)?;
    let (top, _) = rows(ctx)?;
    let app = ctx.app()?;
    let diag = app.wait_diag("shelf rows drawn", Duration::from_secs(5), |d| d.has("items"))?;
    let items = app.rect(&diag, "items")?;
    let probe = POINT { x: items[0] + 6, y: top.y };
    focus_helper(ctx)?;
    pause(300)?;
    let hiding = watch(probe, || {
        input::chord(&TOGGLE)?;
        app.wait_shown(false, "the panel was hidden by the shortcut", Duration::from_secs(4))
    })?;
    println!();
    gradual("hiding", &hiding)?;
    pause(300)?;
    let showing = watch(probe, || {
        input::chord(&TOGGLE)?;
        app.wait_shown(true, "the panel was shown by the shortcut", Duration::from_secs(4))
    })?;
    gradual("showing", &showing)
}

fn first_fade(ctx: &Ctx) -> Result<()> {
    ctx.reset()?;
    let mut settings = app::settings(ctx);
    settings["window_animations"] = true.into();
    settings["automatic"] = false.into();
    settings["pinned"] = true.into();
    ctx.start(settings, vec![], none(), &["--autostart"])?;
    let app = ctx.app()?;
    pause(1000)?;
    if app.shown() {
        return Err(mismatch("the panel after a hidden start", "hidden", "visible"));
    }
    let panel = app.panel().context("panel not found")?;
    let area = win::client(panel);
    let probe = POINT { x: (area.left + area.right) / 2, y: area.bottom - 40 };
    focus_helper(ctx)?;
    pause(300)?;
    let showing = watch(probe, || {
        input::chord(&TOGGLE)?;
        app.wait_shown(true, "the panel was shown by the shortcut", Duration::from_secs(4))
    })?;
    println!();
    gradual("first show", &showing)
}

fn cancel_steady(ctx: &Ctx) -> Result<()> {
    ctx.reset()?;
    let mut settings = app::settings(ctx);
    settings["window_animations"] = true.into();
    ctx.start(settings, vec![], zip_tile(), &["--autostart"])?;
    pause(500)?;
    helper::arm(Payload::Text("E2E: cancel during the animation".into()));
    let from = win::center(ctx.layout.helper);
    let hold = POINT { x: from.x + 24, y: from.y + 24 };
    start_drag(from)?;
    let app = ctx.app()?;
    wiggle_until("the panel showed the drop zones", Duration::from_secs(6), hold, || {
        app.diag().filter(|d| app.shown() && d.dropping)
    })?;
    pause(400)?;
    input::right_click()?;
    let mut seen = Vec::new();
    let started = Instant::now();
    while app.shown() && started.elapsed() < Duration::from_secs(2) {
        if let Some(diag) = app.diag().filter(|_| app.shown()) {
            seen.push((diag.page.clone(), diag.dropping));
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    app.wait_shown(false, "the panel hid on the right click", Duration::from_secs(4))?;
    input::move_to(hold);
    input::release(hold)?;
    let changed: Vec<_> = seen.iter().filter(|(page, dropping)| page != "shelf" || !dropping).collect();
    if !changed.is_empty() {
        return Err(mismatch("contents of the fading panel", "drop zones until hidden", format!("{changed:?}")));
    }
    Ok(())
}

fn run(s: &mut Session) {
    s.run("fade-smooth", |ctx| {
        launch(ctx, true)?;
        let frames = toggles(ctx)?;
        within_budget("showing and hiding with animations", &frames)
    });

    s.run("fade-gradual", fade_gradual);
    s.run("first-fade", first_fade);
    s.run("cancel-steady", cancel_steady);
}
