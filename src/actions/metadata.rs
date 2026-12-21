use super::{Outcome, Progress, Report, extension, output, stem};
use crate::i18n::tr;
use crate::store::{self, Storage};
use anyhow::{Context, Result, bail};
use image::codecs::jpeg::JpegEncoder;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat};
use std::path::{Path, PathBuf};
use std::{fs, io};

const STRIPPABLE: [&str; 4] = ["jpg", "jpeg", "png", "webp"];
const JPEG_QUALITY: u8 = 92;
const PNG_SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];

pub(super) fn strippable(path: &Path) -> bool {
    STRIPPABLE.contains(&extension(path).as_str())
}

pub(super) fn strip(files: &[PathBuf], progress: &Progress, storage: &Storage) -> Result<Outcome> {
    let images: Vec<&PathBuf> = files.iter().filter(|file| file.is_file() && strippable(file)).collect();
    if images.is_empty() {
        bail!(tr().metadata_needs);
    }
    let mut report = Report { skipped: files.len() - images.len(), ..Report::default() };
    let mut clean = 0;
    for (done, file) in images.iter().enumerate() {
        if !progress.step(done, images.len()) {
            break;
        }
        match strip_one(file, progress, storage) {
            Ok(Some(target)) => report.created.push(target),
            Ok(None) => {
                report.skipped += 1;
                clean += 1;
            }
            Err(error) => report.fail(file, error),
        }
    }
    if report.created.is_empty() && report.error.is_none() && clean > 0 {
        return Ok(Outcome::note(tr().metadata_clean.into()));
    }
    report.finish(tr().metadata_needs.into())
}

fn strip_one(file: &Path, progress: &Progress, storage: &Storage) -> Result<Option<PathBuf>> {
    let ext = extension(file);
    let bytes = fs::read(file)?;
    progress.ensure_running()?;
    let cleaned = match ext.as_str() {
        "jpg" | "jpeg" => strip_jpeg_file(file, &bytes)?,
        "png" => strip_png_file(file, &bytes)?,
        "webp" => strip_webp_file(file, &bytes)?,
        _ => return Ok(None),
    };
    let Some(cleaned) = cleaned else {
        return Ok(None);
    };
    progress.ensure_running()?;
    let target = output(file, &format!("{}-clean.{ext}", stem(file)), storage, |target| {
        fs::write(target, &cleaned).map_err(Into::into)
    })?;
    Ok(Some(target))
}

fn orientation_of(bytes: &[u8]) -> Orientation {
    image::ImageReader::new(io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()
        .and_then(|reader| reader.into_decoder().ok())
        .and_then(|mut decoder| decoder.orientation().ok())
        .unwrap_or(Orientation::NoTransforms)
}

fn strip_jpeg_file(file: &Path, bytes: &[u8]) -> Result<Option<Vec<u8>>> {
    if orientation_of(bytes) != Orientation::NoTransforms {
        let image = store::open_oriented(file).context(tr().image_read_failed)?;
        let mut out = Vec::new();
        DynamicImage::ImageRgb8(super::convert::flatten(&image))
            .write_with_encoder(JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY))
            .context(tr().image_read_failed)?;
        return Ok(Some(out));
    }
    strip_jpeg(bytes).context(tr().image_read_failed)
}

fn strip_png_file(file: &Path, bytes: &[u8]) -> Result<Option<Vec<u8>>> {
    if orientation_of(bytes) != Orientation::NoTransforms {
        let image = store::open_oriented(file).context(tr().image_read_failed)?;
        let mut out = Vec::new();
        image.write_to(&mut io::Cursor::new(&mut out), ImageFormat::Png).context(tr().image_read_failed)?;
        return Ok(Some(out));
    }
    strip_png(bytes).context(tr().image_read_failed)
}

fn strip_webp_file(file: &Path, bytes: &[u8]) -> Result<Option<Vec<u8>>> {
    let cleaned = strip_webp(bytes).context(tr().image_read_failed)?;
    if cleaned.is_some() && !webp_animated(bytes) && orientation_of(bytes) != Orientation::NoTransforms {
        let image = store::open_oriented(file).context(tr().image_read_failed)?;
        let mut out = Vec::new();
        image.write_to(&mut io::Cursor::new(&mut out), ImageFormat::WebP).context(tr().image_read_failed)?;
        return Ok(Some(out));
    }
    Ok(cleaned)
}

fn webp_animated(bytes: &[u8]) -> bool {
    let Some(size) = bytes.get(4..8).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes) else {
        return false;
    };
    let limit = (size as usize).saturating_add(8).min(bytes.len());
    let mut pos = 12;
    while pos + 8 <= limit {
        let Some(kind) = bytes.get(pos..pos + 4) else { break };
        if kind == b"ANIM" || kind == b"ANMF" {
            return true;
        }
        let Some(chunk_size) = bytes.get(pos + 4..pos + 8).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes)
        else {
            break;
        };
        let Some(next) = pos
            .checked_add(8)
            .and_then(|p| p.checked_add(chunk_size as usize))
            .and_then(|p| p.checked_add((chunk_size as usize) & 1))
        else {
            break;
        };
        pos = next;
    }
    false
}

fn scan_entropy_end(bytes: &[u8], mut pos: usize) -> Option<usize> {
    loop {
        if *bytes.get(pos)? != 0xFF {
            pos += 1;
            continue;
        }
        let marker_start = pos;
        while bytes.get(pos) == Some(&0xFF) {
            pos += 1;
        }
        let next = *bytes.get(pos)?;
        if next == 0x00 {
            if pos - marker_start > 1 {
                return None;
            }
            pos += 1;
        } else if matches!(next, 0xD0..=0xD7) {
            pos += 1;
        } else {
            return Some(marker_start);
        }
    }
}

fn strip_jpeg(bytes: &[u8]) -> Option<Option<Vec<u8>>> {
    if bytes.get(0..2) != Some(&[0xFF, 0xD8]) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(&[0xFF, 0xD8]);
    let mut pos = 2;
    let mut removed = false;
    let mut saw_scan = false;
    let mut saw_eoi = false;
    while pos < bytes.len() {
        if *bytes.get(pos)? != 0xFF {
            return None;
        }
        while bytes.get(pos) == Some(&0xFF) {
            pos += 1;
        }
        let marker = *bytes.get(pos)?;
        pos += 1;
        if marker == 0xD9 {
            out.extend_from_slice(&[0xFF, marker]);
            saw_eoi = true;
            removed |= pos < bytes.len();
            break;
        }
        if matches!(marker, 0x01 | 0xD0..=0xD7) {
            out.extend_from_slice(&[0xFF, marker]);
            continue;
        }
        if marker == 0x00 || marker == 0xD8 {
            return None;
        }
        let len = u16::from_be_bytes(bytes.get(pos..pos + 2)?.try_into().ok()?) as usize;
        if len < 2 || pos + len > bytes.len() {
            return None;
        }
        if marker == 0xDA {
            out.extend_from_slice(&[0xFF, marker]);
            out.extend_from_slice(bytes.get(pos..pos + len)?);
            pos += len;
            let scan_end = scan_entropy_end(bytes, pos)?;
            out.extend_from_slice(bytes.get(pos..scan_end)?);
            pos = scan_end;
            saw_scan = true;
            continue;
        }
        if matches!(marker, 0xE1 | 0xE3..=0xEF | 0xFE) {
            removed = true;
        } else {
            out.extend_from_slice(&[0xFF, marker]);
            out.extend_from_slice(bytes.get(pos..pos + len)?);
        }
        pos += len;
    }
    (saw_scan && saw_eoi).then(|| removed.then_some(out))
}

fn strip_png(bytes: &[u8]) -> Option<Option<Vec<u8>>> {
    if bytes.get(0..8) != Some(&PNG_SIGNATURE) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(&PNG_SIGNATURE);
    let mut pos = 8;
    let mut removed = false;
    let mut saw_ihdr = false;
    let mut saw_idat = false;
    let mut saw_iend = false;
    while pos < bytes.len() {
        let len = u32::from_be_bytes(bytes.get(pos..pos + 4)?.try_into().ok()?) as usize;
        let kind: [u8; 4] = bytes.get(pos + 4..pos + 8)?.try_into().ok()?;
        let end = pos.checked_add(12)?.checked_add(len)?;
        let chunk = bytes.get(pos..end)?;
        if !saw_ihdr {
            if &kind != b"IHDR" || len != 13 {
                return None;
            }
            saw_ihdr = true;
        }
        if &kind == b"IDAT" {
            saw_idat = true;
        }
        if matches!(&kind, b"eXIf" | b"tEXt" | b"zTXt" | b"iTXt" | b"tIME") {
            removed = true;
        } else {
            out.extend_from_slice(chunk);
        }
        pos = end;
        if &kind == b"IEND" {
            if len != 0 {
                return None;
            }
            saw_iend = true;
            if pos < bytes.len() {
                removed = true;
            }
            break;
        }
    }
    if !saw_ihdr || !saw_idat || !saw_iend {
        return None;
    }
    Some(removed.then_some(out))
}

fn strip_webp(bytes: &[u8]) -> Option<Option<Vec<u8>>> {
    if bytes.get(0..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WEBP") {
        return None;
    }
    let riff_size = u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?) as usize;
    let limit = riff_size.checked_add(8)?;
    if riff_size < 4 || limit > bytes.len() {
        return None;
    }
    let mut body = Vec::with_capacity(riff_size);
    body.extend_from_slice(b"WEBP");
    let mut pos = 12;
    let mut removed = limit < bytes.len();
    let mut has_image = false;
    while pos < limit {
        let kind: [u8; 4] = bytes.get(pos..pos + 4)?.try_into().ok()?;
        let size = u32::from_le_bytes(bytes.get(pos + 4..pos + 8)?.try_into().ok()?) as usize;
        let padded = size.checked_add(size & 1)?;
        let end = pos.checked_add(8)?.checked_add(padded)?;
        if end > limit {
            return None;
        }
        let chunk = bytes.get(pos..end)?;
        if matches!(&kind, b"VP8 " | b"VP8L" | b"ANMF") {
            has_image = true;
        }
        if matches!(&kind, b"EXIF" | b"XMP ") {
            removed = true;
        } else if &kind == b"VP8X" && size >= 10 {
            let mut copy = chunk.to_vec();
            if let Some(flags) = copy.get_mut(8) {
                *flags &= !(0x04 | 0x08);
            }
            body.extend_from_slice(&copy);
        } else {
            body.extend_from_slice(chunk);
        }
        pos = end;
    }
    if !has_image {
        return None;
    }
    if !removed {
        return Some(None);
    }
    let mut out = Vec::with_capacity(body.len() + 8);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(u32::try_from(body.len()).ok()?).to_le_bytes());
    out.extend_from_slice(&body);
    Some(Some(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Sandbox, png};

    fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        out.extend_from_slice(&0u32.to_be_bytes());
        out
    }

    #[test]
    fn strip_png_removes_text_and_exif_chunks_losslessly() {
        let base = png(2, 2);
        let iend = base.len() - 12;
        let mut with_meta = Vec::new();
        with_meta.extend_from_slice(&base[..iend]);
        with_meta.extend_from_slice(&png_chunk(b"tEXt", b"Author\0Secret"));
        with_meta.extend_from_slice(&png_chunk(b"eXIf", b"GPS-DATA"));
        with_meta.extend_from_slice(&base[iend..]);
        let cleaned = strip_png(&with_meta).expect("valid png").expect("metadata stripped");
        assert_eq!(cleaned, base);
        assert!(strip_png(&cleaned).expect("valid").is_none(), "clean png reports no changes");
    }

    #[test]
    fn strip_jpeg_removes_exif_and_comments_without_reencoding() {
        let sandbox = Sandbox::new();
        let path = sandbox.join("photo.jpg");
        let img = image::RgbImage::from_pixel(4, 4, image::Rgb([10, 20, 30]));
        img.save_with_format(&path, image::ImageFormat::Jpeg).expect("jpeg");
        let clean = fs::read(&path).expect("bytes");
        let mut with_meta = Vec::new();
        with_meta.extend_from_slice(&clean[..2]);
        let payload = b"Exif\0\0secret-camera-gps";
        with_meta.extend_from_slice(&[0xFF, 0xE1]);
        with_meta.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
        with_meta.extend_from_slice(payload);
        let comment = b"private comment";
        with_meta.extend_from_slice(&[0xFF, 0xFE]);
        with_meta.extend_from_slice(&((comment.len() + 2) as u16).to_be_bytes());
        with_meta.extend_from_slice(comment);
        with_meta.extend_from_slice(&clean[2..]);

        let stripped = strip_jpeg(&with_meta).expect("valid jpeg").expect("metadata stripped");
        assert_eq!(stripped, clean);
        assert!(strip_jpeg(&stripped).expect("valid").is_none());
    }

    #[test]
    fn strip_webp_removes_exif_and_clears_vp8x_flags() {
        let mut body = Vec::new();
        body.extend_from_slice(b"WEBP");
        body.extend_from_slice(b"VP8X");
        body.extend_from_slice(&10u32.to_le_bytes());
        body.extend_from_slice(&[0x0C, 0, 0, 0, 1, 0, 0, 1, 0, 0]);
        body.extend_from_slice(b"VP8 ");
        body.extend_from_slice(&2u32.to_le_bytes());
        body.extend_from_slice(&[1, 2]);
        body.extend_from_slice(b"EXIF");
        body.extend_from_slice(&4u32.to_le_bytes());
        body.extend_from_slice(b"GPS!");
        let mut file = Vec::new();
        file.extend_from_slice(b"RIFF");
        file.extend_from_slice(&(body.len() as u32).to_le_bytes());
        file.extend_from_slice(&body);

        let cleaned = strip_webp(&file).expect("valid webp").expect("exif stripped");
        assert!(!cleaned.windows(4).any(|w| w == b"EXIF"));
        assert_eq!(cleaned[20] & 0x0C, 0, "EXIF and XMP VP8X bits are cleared");
        assert!(strip_webp(&cleaned).expect("valid").is_none());
    }

    #[test]
    fn strip_action_writes_clean_copy_and_reports_already_clean_images() {
        let sandbox = Sandbox::new();
        let storage = sandbox.storage();
        let clean_path = sandbox.file("already.png", png(2, 2));
        let outcome = strip(&[clean_path], &Progress::default(), &storage).expect("clean outcome");
        assert!(outcome.created.is_empty());
        assert_eq!(outcome.message, tr().metadata_clean);

        let base = png(2, 2);
        let iend = base.len() - 12;
        let mut dirty = Vec::new();
        dirty.extend_from_slice(&base[..iend]);
        dirty.extend_from_slice(&png_chunk(b"tEXt", b"Software\0SecretApp"));
        dirty.extend_from_slice(&base[iend..]);
        let dirty_path = sandbox.file("photo.png", dirty);
        let outcome = strip(&[dirty_path], &Progress::default(), &storage).expect("stripped");
        assert_eq!(outcome.created.len(), 1);
        assert_eq!(fs::read(&outcome.created[0]).expect("written"), base);
    }

    #[test]
    fn strip_jpeg_removes_metadata_between_progressive_scans_and_after_eoi() {
        let sandbox = Sandbox::new();
        let storage = sandbox.storage();
        let mut comp = mozjpeg::Compress::new(mozjpeg::ColorSpace::JCS_RGB);
        comp.set_size(8, 8);
        comp.set_quality(90.);
        comp.set_progressive_mode();
        let mut started = comp.start_compress(Vec::new()).expect("compress");
        started.write_scanlines(&[120u8; 8 * 8 * 3]).expect("scanlines");
        let progressive = started.finish().expect("finish");

        let mut pos = 2;
        let mut second_scan_at = None;
        let mut scans = 0;
        while pos < progressive.len() {
            assert_eq!(progressive[pos], 0xFF);
            while progressive.get(pos) == Some(&0xFF) {
                pos += 1;
            }
            let marker = progressive[pos];
            pos += 1;
            if marker == 0xD9 {
                break;
            }
            let len = u16::from_be_bytes([progressive[pos], progressive[pos + 1]]) as usize;
            if marker == 0xDA {
                scans += 1;
                if scans == 2 {
                    second_scan_at = Some(pos - 2);
                    break;
                }
                pos += len;
                pos = scan_entropy_end(&progressive, pos).expect("scan end");
            } else {
                pos += len;
            }
        }
        let insert_at = second_scan_at.expect("progressive jpeg has multiple scans");
        let xmp = b"http://ns.adobe.com/xap/1.0/\0<GPSLatitude>55.7558</GPSLatitude>";
        let mut dirty = Vec::new();
        dirty.extend_from_slice(&progressive[..insert_at]);
        dirty.extend_from_slice(&[0xFF, 0xE1]);
        dirty.extend_from_slice(&((xmp.len() + 2) as u16).to_be_bytes());
        dirty.extend_from_slice(xmp);
        dirty.extend_from_slice(&progressive[insert_at..]);
        dirty.extend_from_slice(b"TRAILING-SECRET-GPS");

        let path = sandbox.file("progressive.jpg", dirty);
        let outcome = strip(&[path], &Progress::default(), &storage).expect("stripped");
        assert_eq!(outcome.created.len(), 1);
        let cleaned = fs::read(&outcome.created[0]).expect("cleaned");
        assert!(!cleaned.windows(11).any(|w| w == b"GPSLatitude"));
        assert!(!cleaned.windows(15).any(|w| w == b"TRAILING-SECRET"));
        assert_eq!(cleaned, progressive);
    }

    #[test]
    fn strip_rejects_truncated_containers_and_preserves_webp_orientation() {
        assert!(strip_png(&PNG_SIGNATURE).is_none());
        assert!(strip_jpeg(&[0xFF, 0xD8, 0xFF, 0xD9]).is_none());
        assert!(strip_webp(b"RIFF\x04\x00\x00\x00WEBP").is_none());

        let sandbox = Sandbox::new();
        let storage = sandbox.storage();
        let img = image::RgbImage::from_pixel(4, 8, image::Rgb([40, 80, 120]));
        let mut raw_webp = Vec::new();
        DynamicImage::ImageRgb8(img).write_to(&mut io::Cursor::new(&mut raw_webp), ImageFormat::WebP).expect("webp");
        let vp8_chunk = &raw_webp[12..];
        let mut exif = Vec::new();
        exif.extend_from_slice(b"II");
        exif.extend_from_slice(&42u16.to_le_bytes());
        exif.extend_from_slice(&8u32.to_le_bytes());
        exif.extend_from_slice(&1u16.to_le_bytes());
        exif.extend_from_slice(&0x0112u16.to_le_bytes());
        exif.extend_from_slice(&3u16.to_le_bytes());
        exif.extend_from_slice(&1u32.to_le_bytes());
        exif.extend_from_slice(&6u16.to_le_bytes());
        exif.extend_from_slice(&0u16.to_le_bytes());
        exif.extend_from_slice(&0u32.to_le_bytes());

        let mut body = Vec::new();
        body.extend_from_slice(b"WEBP");
        body.extend_from_slice(b"VP8X");
        body.extend_from_slice(&10u32.to_le_bytes());
        body.extend_from_slice(&[0x08, 0, 0, 0, 3, 0, 0, 7, 0, 0]);
        body.extend_from_slice(vp8_chunk);
        body.extend_from_slice(b"EXIF");
        body.extend_from_slice(&(exif.len() as u32).to_le_bytes());
        body.extend_from_slice(&exif);
        let mut with_exif = Vec::new();
        with_exif.extend_from_slice(b"RIFF");
        with_exif.extend_from_slice(&(body.len() as u32).to_le_bytes());
        with_exif.extend_from_slice(&body);

        let path = sandbox.file("rotated.webp", with_exif);
        let outcome = strip(&[path], &Progress::default(), &storage).expect("stripped");
        assert_eq!(outcome.created.len(), 1);
        let cleaned = fs::read(&outcome.created[0]).expect("cleaned");
        assert!(!cleaned.windows(4).any(|w| w == b"EXIF"));
        let decoded = image::load_from_memory(&cleaned).expect("decoded webp");
        assert_eq!((decoded.width(), decoded.height()), (8, 4), "Orientation 6 rotated 4x8 into 8x4");
    }
}
