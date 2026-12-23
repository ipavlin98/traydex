use super::*;
use crate::testing::Sandbox;
use gif::{Encoder, Frame as GifFrame, Repeat};
use image_webp::{ColorType, WebPEncoder};

fn write_gif(path: &Path, width: u16, height: u16, frames: &[GifFrame<'_>]) {
    let mut bytes = Vec::new();
    {
        let mut encoder = Encoder::new(&mut bytes, width, height, &[]).expect("gif encoder");
        encoder.set_repeat(Repeat::Infinite).expect("repeat");
        for frame in frames {
            encoder.write_frame(frame).expect("write gif frame");
        }
    }
    fs::write(path, bytes).expect("save gif");
}

fn vp8l_payload(rgba: &[u8; 4]) -> Vec<u8> {
    let mut encoded = Vec::new();
    WebPEncoder::new(&mut encoded).encode(rgba, 1, 1, ColorType::Rgba8).expect("encode static webp");
    assert_eq!(&encoded[12..16], b"VP8L");
    encoded[12..].to_vec()
}

fn push_chunk(out: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(tag);
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    if payload.len() % 2 == 1 {
        out.push(0);
    }
}

fn write_animated_webp(path: &Path, frames: &[([u8; 4], u32)]) {
    let mut body = Vec::new();
    let vp8x = [0x12, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    push_chunk(&mut body, b"VP8X", &vp8x);
    let anim = [0, 0, 0, 0, 0, 0];
    push_chunk(&mut body, b"ANIM", &anim);
    for (rgba, delay_ms) in frames {
        let mut anmf = Vec::new();
        anmf.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let d = delay_ms.to_le_bytes();
        anmf.extend_from_slice(&[d[0], d[1], d[2], 0x02]);
        anmf.extend_from_slice(&vp8l_payload(rgba));
        push_chunk(&mut body, b"ANMF", &anmf);
    }
    let mut riff = Vec::new();
    riff.extend_from_slice(b"RIFF");
    riff.extend_from_slice(&((body.len() + 4) as u32).to_le_bytes());
    riff.extend_from_slice(b"WEBP");
    riff.extend_from_slice(&body);
    fs::write(path, riff).expect("save animated webp");
}

#[test]
fn may_animate_matches_gif_and_webp_case_insensitively() {
    assert!(may_animate(Path::new("cat.gif")));
    assert!(may_animate(Path::new("анимация.GIF")));
    assert!(may_animate(Path::new("demo.webp")));
    assert!(may_animate(Path::new("папка/картинка.WebP")));
    assert!(!may_animate(Path::new("photo.png")));
    assert!(!may_animate(Path::new("no_ext")));
}

#[test]
fn animated_gif_composites_frames_and_loops() {
    let sandbox = Sandbox::new();
    let path = sandbox.join("anim.gif");
    let mut first = GifFrame::from_rgba_speed(2, 1, &mut [255, 0, 0, 255, 0, 255, 0, 255], 1);
    first.delay = 5;
    first.dispose = DisposalMethod::Keep;
    let mut second = GifFrame::from_rgba_speed(1, 1, &mut [0, 0, 255, 255], 1);
    second.left = 1;
    second.delay = 8;
    second.dispose = DisposalMethod::Background;
    write_gif(&path, 2, 1, &[first, second]);

    let Opened::Animated { first, mut stream } = open(&path).expect("open animated gif") else {
        panic!("expected animated gif");
    };
    assert_eq!(first.delay, Duration::from_millis(50));
    assert_eq!(first.image.as_bytes(0), Some(&[0, 0, 255, 255, 0, 255, 0, 255][..]));

    let second = stream.next(FULL_SIZE).expect("second frame");
    assert_eq!(second.delay, Duration::from_millis(80));
    assert_eq!(second.image.as_bytes(0), Some(&[0, 0, 255, 255, 255, 0, 0, 255][..]));

    let looped = stream.next(FULL_SIZE).expect("looped frame");
    assert_eq!(looped.delay, Duration::from_millis(50));
    assert_eq!(looped.image.as_bytes(0), Some(&[0, 0, 255, 255, 0, 255, 0, 255][..]));
}

#[test]
fn single_frame_gif_opens_as_static() {
    let sandbox = Sandbox::new();
    let path = sandbox.join("still.gif");
    let frame = GifFrame::from_rgba_speed(1, 1, &mut [10, 20, 30, 255], 1);
    write_gif(&path, 1, 1, &[frame]);

    let Opened::Static(image) = open(&path).expect("open static gif") else {
        panic!("expected static image");
    };
    assert_eq!(image.as_bytes(0), Some(&[30, 20, 10, 255][..]));
}

#[test]
fn animated_webp_streams_frames_and_loops() {
    let sandbox = Sandbox::new();
    let path = sandbox.join("anim.webp");
    write_animated_webp(&path, &[([255, 0, 0, 255], 40), ([0, 255, 0, 255], 60)]);

    let Opened::Animated { first, mut stream } = open(&path).expect("open animated webp") else {
        panic!("expected animated webp");
    };
    assert_eq!(first.delay, Duration::from_millis(40));
    assert_eq!(first.image.as_bytes(0), Some(&[0, 0, 255, 255][..]));

    let second = stream.next(FULL_SIZE).expect("second webp frame");
    assert_eq!(second.delay, Duration::from_millis(60));
    assert_eq!(second.image.as_bytes(0), Some(&[0, 255, 0, 255][..]));

    let looped = stream.next(FULL_SIZE).expect("looped webp frame");
    assert_eq!(looped.delay, Duration::from_millis(40));
    assert_eq!(looped.image.as_bytes(0), Some(&[0, 0, 255, 255][..]));
}

#[test]
fn static_webp_opens_as_static() {
    let sandbox = Sandbox::new();
    let path = sandbox.join("still.webp");
    let mut encoded = Vec::new();
    WebPEncoder::new(&mut encoded).encode(&[10, 20, 30, 255], 1, 1, ColorType::Rgba8).expect("encode webp");
    fs::write(&path, encoded).expect("save static webp");

    let Opened::Static(image) = open(&path).expect("open static webp") else {
        panic!("expected static webp");
    };
    assert_eq!(image.as_bytes(0), Some(&[30, 20, 10, 255][..]));
}

#[test]
fn corrupt_or_missing_animation_returns_error() {
    let sandbox = Sandbox::new();
    assert!(open(&sandbox.join("missing.gif")).is_err());
    let broken = sandbox.join("broken.gif");
    fs::write(&broken, b"GIF89a broken").expect("write broken gif");
    assert!(open(&broken).is_err());
}

#[test]
fn a_frame_shrunk_for_a_card_covers_it_and_keeps_colors_next_to_transparency() {
    let sandbox = Sandbox::new();
    let path = sandbox.join("wide.gif");
    let stripes: Vec<u8> =
        (0..400 * 200).flat_map(|at| if at % 2 == 0 { [200, 100, 50, 255] } else { [0; 4] }).collect();
    let frames = [1, 2].map(|_| GifFrame::from_rgba_speed(400, 200, &mut stripes.clone(), 1));
    write_gif(&path, 400, 200, &frames);
    let Opened::Animated { mut stream, .. } = open(&path).expect("open") else {
        panic!("expected animated gif");
    };
    assert_eq!(stream.frames(), Some(2));
    assert_eq!(stream.frame_bytes(100), 200 * 100 * 4);
    let image = stream.next(100).expect("frame").image;
    assert_eq!(image.size(0).map(|length| length.0), gpui::size(200, 100));
    let [b, g, r, a] = *image.as_bytes(0).expect("pixels").first_chunk::<4>().expect("a pixel");
    assert!(a.abs_diff(128) <= 1, "half of the pixels are transparent, got {a}");
    for (got, expected) in [(r, 200u8), (g, 100), (b, 50)] {
        assert!(got.abs_diff(expected) <= 6, "colors don't darken at transparent edges: {:?}", [r, g, b]);
    }
}
