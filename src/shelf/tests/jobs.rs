use super::*;

fn start_job(h: &mut Harness, label: &str, subject: Option<&str>) -> (super::super::JobId, crate::system::Progress) {
    h.pending(|shelf, _, cx| {
        shelf.jobs.update(cx, |jobs, cx| {
            jobs.start(shelf.store.workspace(), label.into(), subject.map(Into::into), JobKind::Other, cx)
        })
    })
}

fn mock_ytdlp_files(h: &Harness, files: &'static [&'static str]) {
    h.fake.state().streamer = Some(Box::new(move |invocation: &Invocation| {
        let args = invocation.args();
        let folder = args.iter().position(|arg| arg == "-P").and_then(|at| args.get(at + 1)).expect("folder");
        for file in files {
            std::fs::write(Path::new(folder).join(file), "content").expect("file");
        }
        Ok(output(0, "", ""))
    }));
}

#[gpui::test]
fn job_progress_redraws_only_when_the_shown_percent_changes(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    let (_, progress) = start_job(&mut h, "", None);
    let jobs = h.read(|shelf| shelf.jobs.clone());
    let redraws = std::rc::Rc::new(std::cell::Cell::new(0));
    let counter = redraws.clone();
    let _watch = h.cx.update(|_, cx| cx.observe(&jobs, move |_, _| counter.set(counter.get() + 1)));
    h.elapse(Duration::from_secs(1));
    assert_eq!(redraws.get(), 0, "a job without new progress keeps the window as it is");
    progress.set_fraction(0.5);
    h.elapse(Duration::from_secs(1));
    assert_eq!(redraws.get(), 1);
}

#[gpui::test]
fn job_progress_fraction_and_100_percent_cap(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    let shown = |h: &mut Harness| {
        h.read_cx(|shelf, cx| {
            let jobs = shelf.jobs.read(cx);
            (jobs.last().and_then(|job| job.percent()), jobs.fraction())
        })
    };
    let (_, first) = start_job(&mut h, "", None);
    first.set_fraction(0.99);
    assert_eq!(shown(&mut h), (Some("99%".to_string()), Some(0.99)));
    for almost in [0.996, 1., 1.5] {
        first.set_fraction(almost);
        assert_eq!(shown(&mut h), (None, None), "{almost} is shown as a spinner, not a frozen 100%");
    }
    let (_, second) = start_job(&mut h, "", None);
    first.set_fraction(0.25);
    assert_eq!(shown(&mut h).1, None, "a job with unknown progress keeps the spinner");
    second.set_fraction(0.75);
    assert_eq!(shown(&mut h).1, Some(0.5));
}

#[gpui::test]
fn video_link_offers_choices_and_downloads_onto_the_shelf(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |_, store, _| plant_tools(store.storage()));
    let index = add_tile(&mut h, actions::Kind::Ytdlp(actions::Fetch::default()));
    assert!(h.read(|shelf| shelf.ready(shelf.tiles.get(index).expect("tile"))), "all three tools are found");
    h.fake.state().outputs.push_back(Ok(output(0, &video_info("Клип о котах"), "")));
    h.pending(|shelf, _, cx| shelf.perform(index, Payload::Text("https://youtu.be/abc".into()), cx));
    assert!(h.read(|shelf| shelf.page() == Page::Media && shelf.pending().is_some()), "the choices wait in place");
    h.settle();
    assert_eq!(h.read(|shelf| shelf.fetching().map(|f| f.media.title.clone())), Some("Клип о котах".into()));
    h.act(|shelf, _, cx| {
        shelf.set_media_mode(actions::Mode::Audio, cx);
        shelf.set_quality(actions::Quality::Height(2160), cx);
        shelf.set_quality(actions::Quality::Height(720), cx);
        shelf.toggle_extra(actions::Extra::Subtitles, cx);
        shelf.toggle_extra(actions::Extra::Playlist, cx);
    });
    let fetch = h.read(|shelf| shelf.fetching().expect("page").fetch);
    assert_eq!(fetch.quality, actions::Quality::Height(720), "a resolution the video lacks can't be picked");
    assert!(fetch.subtitles && !fetch.playlist, "the link has no playlist to switch on");
    mock_ytdlp_files(&h, &["Клип о котах.mp3"]);
    h.pending(|shelf, _, cx| shelf.download_media(cx));
    assert!(h.page() == Page::Shelf, "the page closes while the download runs");
    assert!(h.read_cx(|shelf, cx| shelf.jobs.read(cx).last().is_some()));
    h.settle();
    assert_eq!(h.titles(), ["Клип о котах.mp3"]);
    assert_eq!(h.toast(), Some(fill(tr().converted, 1)));
    let remembered = saved_tiles(&h).into_iter().find_map(|action| match action.kind {
        actions::Kind::Ytdlp(fetch) => Some(fetch),
        _ => None,
    });
    assert_eq!(
        remembered,
        Some(actions::Fetch { playlist: false, ..fetch }),
        "the next link starts from these choices"
    );
}

#[gpui::test]
fn video_download_uses_global_or_per_tile_destination(cx: &mut TestAppContext) {
    use crate::actions::Destination;
    use crate::store::TileOutput;
    for (choice, shelf, copy) in [
        (Destination::Default, false, true),
        (Destination::To(TileOutput::Both), true, true),
        (Destination::Disk, false, false),
    ] {
        let mut h = open_with(cx, true, |_, store, _| plant_tools(store.storage()));
        let tile = add_tile(&mut h, actions::Kind::Ytdlp(actions::Fetch::default()));
        h.fake.state().outputs.push_back(Ok(output(0, &video_info("Clip"), "")));
        mock_ytdlp_files(&h, &["clip.mp4", "clip.srt"]);
        h.act(|shelf, _, cx| {
            shelf.update_settings(|s| s.tile_output = TileOutput::Clipboard, cx);
            shelf.set_destination(tile, choice, cx);
            shelf.perform(tile, Payload::Text("https://youtu.be/abc".into()), cx);
        });
        h.cx.write_to_clipboard(gpui::ClipboardItem::new_string("before".into()));
        h.act(|shelf, _, cx| shelf.download_media(cx));
        assert_eq!(h.titles().len(), if shelf { 2 } else { 0 });
        let text = h.clipboard().expect("clipboard");
        if copy {
            let paths: Vec<_> = text.lines().map(Path::new).collect();
            assert_eq!(paths.len(), 2);
            assert!(paths.iter().all(|path| path.is_file() && h.sandbox.storage().owned(path) == shelf));
        } else {
            assert_eq!(text, "before");
        }
        if !shelf {
            let folder = h.sandbox.join("Downloads/Traydex/Clip");
            assert!(folder.join("clip.mp4").is_file() && folder.join("clip.srt").is_file());
        }
    }
}

#[gpui::test]
fn a_tool_button_stays_beside_its_status_and_moves_under_the_text_when_it_does_not_fit(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    h.act(|shelf, window, cx| {
        shelf.toggle_action(Action::new(actions::Kind::Ytdlp(actions::Fetch::default())), None, window, cx)
    });
    assert!(h.read(|shelf| shelf.page() == Page::Edit), "a tile without its tools opens for setup");
    let row = format!("tool:{}", Tool::YtDlp.name());
    let (text, action) = (interned(&format!("{row}:text")), interned(&format!("{row}:action")));
    let laid_out = |h: &mut Harness, width: f32| {
        h.cx.simulate_resize(size(px(width), px(900.)));
        h.settle();
        h.render();
        (h.cx.debug_bounds(text).expect("status text"), h.cx.debug_bounds(action).expect("download button"))
    };
    let (status, button) = laid_out(&mut h, 1200.);
    assert!(button.left() >= status.right(), "a wide window keeps the button beside the text: {status:?} {button:?}");
    assert!(
        button.top() < status.bottom() && status.top() < button.bottom(),
        "on the same line: {status:?} {button:?}"
    );
    let (status, button) = laid_out(&mut h, 360.);
    assert!(button.top() >= status.bottom(), "a narrow window moves the button under the text: {status:?} {button:?}");
    assert!(
        (f32::from(button.left()) - f32::from(status.left())).abs() <= 0.5,
        "aligned with the text: {status:?} {button:?}"
    );
}

#[gpui::test]
fn job_tooltip_keeps_a_long_subject_inside_its_box(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    let subject = "МЕНЯЮТ МУЗЫКУ! Apple выпустила iOS 27.2 Beta 4 для iPhone! Стоит ли Ставить? Что Нового?";
    start_job(&mut h, "Скачивание… · Скачать видео", Some(subject));
    h.refresh();
    let anchor = h.center("jobs");
    let frame = h.hover_hint(anchor).expect("the jobs tooltip");
    let rows: Vec<_> = (0..).map_while(|n| h.bounds(&format!("hint:1:{n}"))).collect();
    assert!(rows.len() >= 2, "the subject wraps: {rows:?}");
    for row in rows {
        let inside = row.left() >= frame.left() && row.right() <= frame.right() && row.bottom() <= frame.bottom();
        assert!(inside, "{row:?} leaves the tooltip {frame:?}");
    }
}

#[gpui::test]
fn the_result_icon_waits_until_the_job_controls_are_gone(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    let frame = |h: &mut Harness, wait: u64| {
        h.elapse(Duration::from_millis(wait));
        h.refresh();
        ["jobs", "jobs-leaving", "toast-icon"].map(|mark| h.cx.debug_bounds(mark).is_some())
    };
    let start = |h: &mut Harness| {
        let (id, _) = start_job(h, "", None);
        h.refresh();
        id
    };
    let finish = |h: &mut Harness, id| {
        h.pending(|shelf, _, cx| {
            shelf.jobs.update(cx, |jobs, cx| jobs.end(id, cx));
            shelf.show_toast("Готово".into(), cx);
        })
    };
    let quick = start(&mut h);
    frame(&mut h, 100);
    finish(&mut h, quick);
    assert_eq!(frame(&mut h, 0), [false, false, true], "a quick job shows only its result");
    h.act(|shelf, _, cx| shelf.dismiss_notice(super::super::Notice::Toast, cx));
    let long = start(&mut h);
    assert_eq!(frame(&mut h, 700), [true, false, false]);
    finish(&mut h, long);
    assert_eq!(frame(&mut h, 50), [false, true, false], "the controls fade out before the result appears");
    assert_eq!(frame(&mut h, 300), [false, false, true]);
}
