use super::*;
use crate::shelf::Picture;

const DELAY: Duration = Duration::from_millis(50);
const SIDE: u16 = 600;
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

fn clip(colors: &[[u8; 4]]) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = gif::Encoder::new(&mut bytes, SIDE, SIDE, &[]).expect("gif encoder");
    encoder.set_repeat(gif::Repeat::Infinite).expect("repeat");
    for color in colors {
        let mut pixels = color.repeat(usize::from(SIDE) * usize::from(SIDE));
        let mut frame = gif::Frame::from_rgba_speed(SIDE, SIDE, &mut pixels, 30);
        frame.delay = 5;
        encoder.write_frame(&frame).expect("gif frame");
    }
    drop(encoder);
    bytes
}

fn shown(h: &mut Harness, path: &Path) -> Option<([u8; 4], i32)> {
    h.read_cx(|shelf, cx| match shelf.animations(cx).picture(path) {
        Some(Picture::Frame(image)) => {
            let [b, g, r, a] = *image.as_bytes(0)?.first_chunk::<4>()?;
            Some(([r, g, b, a], image.size(0).width.0))
        }
        _ => None,
    })
}

fn color(h: &mut Harness, path: &Path) -> Option<[u8; 4]> {
    shown(h, path).map(|(color, _)| color)
}

#[gpui::test]
fn a_clip_repeats_every_frame_in_order_without_decoding_again(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        store.add_paths(vec![sandbox.file("clip.gif", clip(&[RED, GREEN, BLUE]))]);
    });
    let path = h.sandbox.join("clip.gif");
    let mut seen = vec![color(&mut h, &path)];
    for _ in 0..3 {
        h.elapse(DELAY);
        seen.push(color(&mut h, &path));
    }
    let mut decoded = 0;
    for _ in 0..6 {
        h.cx.executor().advance_clock(DELAY);
        h.cx.run_until_parked();
        decoded += h.fake.run_jobs();
        seen.push(color(&mut h, &path));
    }
    let round = [RED, GREEN, BLUE].map(Some);
    assert_eq!(seen, round.iter().copied().cycle().take(10).collect::<Vec<_>>());
    assert_eq!(decoded, 0, "after the first round the frames come from memory");
    let before_hide = color(&mut h, &path);
    h.act(|shelf, _, cx| shelf.hide("test", cx));
    h.elapse(DELAY * 4);
    assert_eq!(color(&mut h, &path), before_hide, "hidden window pauses animation playback");
    let id = h.ids()[0].clone();
    h.act(|shelf, _, cx| shelf.remove(&id, cx));
    assert_eq!(color(&mut h, &path), None, "removing the card clears its animation state");
}

#[gpui::test]
fn a_preview_opened_from_a_playing_card_is_sharp_at_once(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, _| {
        store.add_paths(vec![sandbox.file("clip.gif", clip(&[RED, GREEN, BLUE]))]);
    });
    let path = h.sandbox.join("clip.gif");
    h.elapse(DELAY);
    let (_, card) = shown(&mut h, &path).expect("a frame on the card");
    assert!(card < i32::from(SIDE), "the card gets frames of its own size, got {card}");
    let id = h.ids()[0].clone();
    h.pending(|shelf, window, cx| shelf.show_preview(id, window, cx));
    assert_eq!(shown(&mut h, &path).map(|(_, width)| width), Some(i32::from(SIDE)), "before anything is decoded");
    h.settle();
    h.elapse(DELAY);
    assert_eq!(shown(&mut h, &path), Some((GREEN, i32::from(SIDE))), "the preview plays in full size");
    h.act(|shelf, _, cx| shelf.leave_preview(cx));
    h.elapse(DELAY);
    assert_eq!(color(&mut h, &path), Some(GREEN), "the card plays on after the preview");
}

#[gpui::test]
fn a_clip_scrolled_out_of_view_rests_until_it_comes_back(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, |sandbox, store, fake| {
        store.add_paths(vec![sandbox.file("clip.gif", clip(&[RED, GREEN]))]);
        many_notes(80)(sandbox, store, fake);
    });
    let path = h.sandbox.join("clip.gif");
    assert_eq!(color(&mut h, &path), Some(RED), "the picture is ready before the card is scrolled to");
    h.elapse(DELAY);
    assert_eq!(color(&mut h, &path), Some(RED), "a card far below doesn't play");
    let scroll_to = |h: &mut Harness, end: bool| {
        h.act(|shelf, _, cx| {
            let scroll = shelf.scroll(Page::Shelf);
            scroll.set_offset(point(px(0.), if end { -scroll.max_offset().y } else { px(0.) }));
            cx.notify();
        });
    };
    scroll_to(&mut h, true);
    h.elapse(DELAY);
    assert_eq!(color(&mut h, &path), Some(GREEN), "it plays once in view");
    scroll_to(&mut h, false);
    h.elapse(DELAY);
    let resting = color(&mut h, &path);
    h.elapse(DELAY);
    assert_eq!(color(&mut h, &path), resting, "it rests again after leaving the view");
}

#[gpui::test]
fn a_clip_hidden_in_a_note_has_a_picture_for_its_tooltip(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    h.configure(|s| s.private_attachments = true);
    let path = h.sandbox.file("clip.gif", clip(&[RED, GREEN]));
    h.act(|shelf, window, cx| shelf.new_note(window, cx));
    h.send(Event::Drop(Payload::Paths(vec![path.clone()])));
    h.settle();
    assert_eq!(color(&mut h, &path), Some(RED));
}
