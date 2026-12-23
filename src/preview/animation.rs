use crate::store;
use anyhow::{Context, Result, bail};
use gif::{ColorOutput, DecodeOptions, DisposalMethod};
use gpui::RenderImage;
use image::{ImageBuffer, ImageFormat, Rgba, RgbaImage, imageops};
use image_webp::{DecodingError as WebpError, WebPDecoder};
use std::fs;
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

const MAX_FILE_BYTES: u64 = 64 << 20;
const MAX_PIXELS: u64 = 4096 * 4096;
const DEFAULT_DELAY: Duration = Duration::from_millis(100);
const MIN_GIF_DELAY_MS: u64 = 20;
const MIN_WEBP_DELAY_MS: u64 = 10;
pub const FULL_SIZE: u32 = u32::MAX;

#[derive(Clone)]
pub struct Frame {
    pub image: Arc<RenderImage>,
    pub delay: Duration,
}

pub enum Opened {
    Static(Arc<RenderImage>),
    Animated { first: Frame, stream: Stream },
}

pub enum Stream {
    WebP(Box<WebPStream>),
    Gif(Box<GifStream>),
}

pub struct WebPStream {
    bytes: Arc<[u8]>,
    decoder: WebPDecoder<Cursor<Arc<[u8]>>>,
    scratch: Vec<u8>,
}

pub struct GifStream {
    bytes: Arc<[u8]>,
    decoder: gif::Decoder<Cursor<Arc<[u8]>>>,
    frames: Option<usize>,
    width: usize,
    height: usize,
    canvas: Vec<u8>,
    raw: Vec<u8>,
    pending: Option<Frame>,
}

pub fn may_animate(path: &Path) -> bool {
    path.extension().is_some_and(|ext| matches!(ext.to_string_lossy().to_lowercase().as_str(), "gif" | "webp"))
}

pub fn open(path: &Path) -> Result<Opened> {
    let size = fs::metadata(path).with_context(|| path.display().to_string())?.len();
    if size > MAX_FILE_BYTES {
        return Ok(Opened::Static(open_static_path(path)?));
    }
    let bytes: Arc<[u8]> = fs::read(path).with_context(|| path.display().to_string())?.into();
    match image::guess_format(&bytes) {
        Ok(ImageFormat::WebP) => open_webp(path, bytes),
        Ok(ImageFormat::Gif) => open_gif(bytes),
        _ => Ok(Opened::Static(open_static_path(path)?)),
    }
}

impl Stream {
    pub fn next(&mut self, side: u32) -> Result<Frame> {
        let frame = match self {
            Stream::WebP(stream) => stream.next(),
            Stream::Gif(stream) => stream.next(),
        }?;
        Ok(Frame { image: shrink(frame.image, side)?, ..frame })
    }

    pub fn frames(&self) -> Option<usize> {
        match self {
            Stream::WebP(stream) => Some(stream.decoder.num_frames() as usize),
            Stream::Gif(stream) => stream.frames,
        }
    }

    pub fn frame_bytes(&self, side: u32) -> u64 {
        let (width, height) = match self {
            Stream::WebP(stream) => stream.decoder.dimensions(),
            Stream::Gif(stream) => (stream.width as u32, stream.height as u32),
        };
        let (width, height) = covering(width, height, side);
        u64::from(width) * u64::from(height) * 4
    }
}

fn covering(width: u32, height: u32, side: u32) -> (u32, u32) {
    let least = width.min(height);
    if least <= side {
        return (width, height);
    }
    let scaled = |length: u32| (u64::from(length) * u64::from(side)).div_ceil(u64::from(least)) as u32;
    (scaled(width), scaled(height))
}

fn shrink(image: Arc<RenderImage>, side: u32) -> Result<Arc<RenderImage>> {
    let size = image.size(0).map(|length| length.0 as u32);
    let (width, height) = covering(size.width, size.height, side);
    if (width, height) == (size.width, size.height) {
        return Ok(image);
    }
    let mut pixels = image.as_bytes(0).context("Image has no frames")?.to_vec();
    let opaque = pixels.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == u8::MAX);
    if !opaque {
        weigh_by_alpha(&mut pixels);
    }
    let full = ImageBuffer::<Rgba<u8>, _>::from_raw(size.width, size.height, pixels).context("Invalid image size")?;
    let mut small = imageops::thumbnail(&full, width, height).into_raw();
    if !opaque {
        restore_colors(&mut small);
    }
    render_image(width, height, small)
}

fn weigh_by_alpha(pixels: &mut [u8]) {
    for [a, b, c, alpha] in pixels.as_chunks_mut::<4>().0 {
        for channel in [a, b, c] {
            *channel = (u16::from(*channel) * u16::from(*alpha) / 255) as u8;
        }
    }
}

fn restore_colors(pixels: &mut [u8]) {
    for [a, b, c, alpha] in pixels.as_chunks_mut::<4>().0 {
        for channel in [a, b, c] {
            *channel = (u16::from(*channel) * 255).checked_div(u16::from(*alpha)).unwrap_or(0).min(255) as u8;
        }
    }
}

fn open_webp(path: &Path, bytes: Arc<[u8]>) -> Result<Opened> {
    let mut decoder = WebPDecoder::new(Cursor::new(Arc::clone(&bytes)))?;
    let (width, height) = decoder.dimensions();
    check_dimensions(width, height)?;
    if !decoder.is_animated() || decoder.num_frames() <= 1 {
        return Ok(Opened::Static(open_static_path(path)?));
    }
    let _ = decoder.set_background_color([0, 0, 0, 0]);
    let buffer_size = decoder.output_buffer_size().context("WebP frame size overflow")?;
    let mut stream = WebPStream { bytes, decoder, scratch: vec![0; buffer_size] };
    let first = stream.next()?;
    Ok(Opened::Animated { first, stream: Stream::WebP(Box::new(stream)) })
}

fn open_gif(bytes: Arc<[u8]>) -> Result<Opened> {
    let frames = count_gif_frames(Arc::clone(&bytes));
    let decoder = gif_decoder(Arc::clone(&bytes))?;
    let (width, height) = (u32::from(decoder.width()), u32::from(decoder.height()));
    check_dimensions(width, height)?;
    let (width, height) = (width as usize, height as usize);
    let mut stream = GifStream {
        bytes,
        decoder,
        frames,
        width,
        height,
        canvas: vec![0; width * height * 4],
        raw: Vec::new(),
        pending: None,
    };
    let Some(first) = stream.read_frame()? else {
        bail!("GIF contains no frames");
    };
    match stream.read_frame() {
        Ok(Some(second)) => {
            stream.pending = Some(second);
            Ok(Opened::Animated { first, stream: Stream::Gif(Box::new(stream)) })
        }
        Ok(None) | Err(_) => Ok(Opened::Static(first.image)),
    }
}

impl WebPStream {
    fn next(&mut self) -> Result<Frame> {
        let delay = match self.decoder.read_frame(&mut self.scratch) {
            Ok(delay) => delay,
            Err(WebpError::NoMoreFrames) => {
                self.restart()?;
                self.decoder.read_frame(&mut self.scratch)?
            }
            Err(error) => return Err(error.into()),
        };
        let (width, height) = self.decoder.dimensions();
        let bgra = if self.decoder.has_alpha() {
            let mut bgra = self.scratch.clone();
            rgba_to_bgra(&mut bgra);
            bgra
        } else {
            rgb_to_bgra(&self.scratch)
        };
        Ok(Frame {
            image: render_image(width, height, bgra)?,
            delay: normalize_delay(u64::from(delay), MIN_WEBP_DELAY_MS),
        })
    }

    fn restart(&mut self) -> Result<()> {
        let mut decoder = WebPDecoder::new(Cursor::new(Arc::clone(&self.bytes)))?;
        let _ = decoder.set_background_color([0, 0, 0, 0]);
        self.decoder = decoder;
        Ok(())
    }
}

impl GifStream {
    fn next(&mut self) -> Result<Frame> {
        if let Some(frame) = self.pending.take() {
            return Ok(frame);
        }
        if let Some(frame) = self.read_frame()? {
            return Ok(frame);
        }
        self.restart()?;
        self.read_frame()?.context("GIF contains no frames")
    }

    fn restart(&mut self) -> Result<()> {
        self.decoder = gif_decoder(Arc::clone(&self.bytes))?;
        self.canvas.fill(0);
        Ok(())
    }

    fn read_frame(&mut self) -> Result<Option<Frame>> {
        let Some(info) = self.decoder.next_frame_info()? else {
            return Ok(None);
        };
        let (left, top) = (usize::from(info.left), usize::from(info.top));
        let (fw, fh) = (usize::from(info.width), usize::from(info.height));
        let dispose = info.dispose;
        let delay = normalize_delay(u64::from(info.delay) * 10, MIN_GIF_DELAY_MS);
        let needed = self.decoder.buffer_size();
        self.raw.resize(needed, 0);
        self.decoder.read_into_buffer(&mut self.raw)?;
        let mut output = self.canvas.clone();
        blend_gif_frame(
            &self.raw,
            &mut self.canvas,
            &mut output,
            GifRect { left, top, width: fw, height: fh, canvas_width: self.width, canvas_height: self.height },
            dispose,
        );
        let image = render_image(self.width as u32, self.height as u32, output)?;
        Ok(Some(Frame { image, delay }))
    }
}

struct GifRect {
    left: usize,
    top: usize,
    width: usize,
    height: usize,
    canvas_width: usize,
    canvas_height: usize,
}

fn blend_gif_frame(raw: &[u8], canvas: &mut [u8], output: &mut [u8], rect: GifRect, dispose: DisposalMethod) {
    let rows = rect.height.min(rect.canvas_height.saturating_sub(rect.top));
    let cols = rect.width.min(rect.canvas_width.saturating_sub(rect.left));
    for y in 0..rows {
        let src_start = y * rect.width * 4;
        let dst_start = ((rect.top + y) * rect.canvas_width + rect.left) * 4;
        let len = cols * 4;
        let (Some(src_row), Some(canvas_row), Some(out_row)) = (
            raw.get(src_start..src_start + len),
            canvas.get_mut(dst_start..dst_start + len),
            output.get_mut(dst_start..dst_start + len),
        ) else {
            break;
        };
        for ((&[r, g, b, a], prev), out) in
            src_row.as_chunks::<4>().0.iter().zip(canvas_row.as_chunks_mut::<4>().0).zip(out_row.as_chunks_mut::<4>().0)
        {
            if a != 0 {
                let bgra = [b, g, r, a];
                *out = bgra;
                match dispose {
                    DisposalMethod::Any | DisposalMethod::Keep => *prev = bgra,
                    DisposalMethod::Background => *prev = [0; 4],
                    DisposalMethod::Previous => {}
                }
            } else if dispose == DisposalMethod::Background {
                *prev = [0; 4];
            }
        }
    }
}

fn gif_decoder(bytes: Arc<[u8]>) -> Result<gif::Decoder<Cursor<Arc<[u8]>>>> {
    let mut options = DecodeOptions::new();
    options.set_color_output(ColorOutput::RGBA);
    Ok(options.read_info(Cursor::new(bytes))?)
}

fn count_gif_frames(bytes: Arc<[u8]>) -> Option<usize> {
    let mut options = DecodeOptions::new();
    options.skip_frame_decoding(true);
    let mut decoder = options.read_info(Cursor::new(bytes)).ok()?;
    let mut frames = 0;
    while decoder.next_frame_info().ok()?.is_some() {
        frames += 1;
    }
    Some(frames)
}

fn open_static_path(path: &Path) -> Result<Arc<RenderImage>> {
    let mut rgba = store::open_oriented(path)?.to_rgba8();
    let (width, height) = rgba.dimensions();
    check_dimensions(width, height)?;
    rgba_to_bgra(rgba.as_mut());
    Ok(Arc::new(RenderImage::new(vec![image::Frame::new(rgba)])))
}

fn check_dimensions(width: u32, height: u32) -> Result<()> {
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_PIXELS {
        bail!("Unsupported image dimensions: {width}x{height}");
    }
    Ok(())
}

fn normalize_delay(ms: u64, min_ms: u64) -> Duration {
    if ms < min_ms { DEFAULT_DELAY } else { Duration::from_millis(ms) }
}

fn rgba_to_bgra(bytes: &mut [u8]) {
    for pixel in bytes.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
}

fn rgb_to_bgra(rgb: &[u8]) -> Vec<u8> {
    let mut bgra = Vec::with_capacity(rgb.len() / 3 * 4);
    for &[r, g, b] in rgb.as_chunks::<3>().0 {
        bgra.extend_from_slice(&[b, g, r, 255]);
    }
    bgra
}

fn render_image(width: u32, height: u32, bgra: Vec<u8>) -> Result<Arc<RenderImage>> {
    let buffer = RgbaImage::from_raw(width, height, bgra).context("Invalid image frame dimensions")?;
    Ok(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
}

#[cfg(test)]
mod tests;
