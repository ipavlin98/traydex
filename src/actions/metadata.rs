use super::{Outcome, Progress, Report, extension, output, stem};
use crate::i18n::tr;
use crate::store::{self, Storage};
use anyhow::{Context, Result, bail};
use image::codecs::jpeg::JpegEncoder;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder};
use std::fs;
use std::path::{Path, PathBuf};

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
        "png" => strip_png(&bytes).context(tr().image_read_failed)?,
        "webp" => strip_webp(&bytes).context(tr().image_read_failed)?,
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

fn strip_jpeg_file(file: &Path, bytes: &[u8]) -> Result<Option<Vec<u8>>> {
    let orientation = image::ImageReader::open(file)
        .ok()
        .and_then(|reader| reader.with_guessed_format().ok())
        .and_then(|reader| reader.into_decoder().ok())
        .and_then(|mut decoder| decoder.orientation().ok())
        .unwrap_or(Orientation::NoTransforms);
    if orientation != Orientation::NoTransforms {
        let image = store::open_oriented(file).context(tr().image_read_failed)?;
        let mut out = Vec::new();
        DynamicImage::ImageRgb8(super::convert::flatten(&image))
            .write_with_encoder(JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY))
            .context(tr().image_read_failed)?;
        return Ok(Some(out));
    }
    strip_jpeg(bytes).context(tr().image_read_failed)
}

fn strip_jpeg(bytes: &[u8]) -> Option<Option<Vec<u8>>> {
    if bytes.get(0..2) != Some(&[0xFF, 0xD8]) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(&[0xFF, 0xD8]);
    let mut pos = 2;
    let mut removed = false;
    while pos < bytes.len() {
        if *bytes.get(pos)? != 0xFF {
            return None;
        }
        while pos < bytes.len() && bytes.get(pos) == Some(&0xFF) {
            pos += 1;
        }
        let marker = *bytes.get(pos)?;
        pos += 1;
        if marker == 0xDA {
            out.extend_from_slice(&[0xFF, marker]);
            out.extend_from_slice(bytes.get(pos..)?);
            return Some(removed.then_some(out));
        }
        if marker == 0xD9 {
            out.extend_from_slice(&[0xFF, marker]);
            return Some(removed.then_some(out));
        }
        if matches!(marker, 0x01 | 0xD0..=0xD8) {
            out.extend_from_slice(&[0xFF, marker]);
            continue;
        }
        let len = u16::from_be_bytes(bytes.get(pos..pos + 2)?.try_into().ok()?) as usize;
        if len < 2 || pos + len > bytes.len() {
            return None;
        }
        let drop_segment = matches!(marker, 0xE1 | 0xE3..=0xEF | 0xFE);
        if drop_segment {
            removed = true;
        } else {
            out.extend_from_slice(&[0xFF, marker]);
            out.extend_from_slice(bytes.get(pos..pos + len)?);
        }
        pos += len;
    }
    Some(removed.then_some(out))
}

fn strip_png(bytes: &[u8]) -> Option<Option<Vec<u8>>> {
    if bytes.get(0..8) != Some(&PNG_SIGNATURE) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(&PNG_SIGNATURE);
    let mut pos = 8;
    let mut removed = false;
    while pos < bytes.len() {
        let len = u32::from_be_bytes(bytes.get(pos..pos + 4)?.try_into().ok()?) as usize;
        let kind: [u8; 4] = bytes.get(pos + 4..pos + 8)?.try_into().ok()?;
        let end = pos.checked_add(12)?.checked_add(len)?;
        let chunk = bytes.get(pos..end)?;
        if matches!(&kind, b"eXIf" | b"tEXt" | b"zTXt" | b"iTXt" | b"tIME") {
            removed = true;
        } else {
            out.extend_from_slice(chunk);
        }
        pos = end;
        if &kind == b"IEND" {
            break;
        }
    }
    Some(removed.then_some(out))
}

fn strip_webp(bytes: &[u8]) -> Option<Option<Vec<u8>>> {
    if bytes.get(0..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WEBP") {
        return None;
    }
    let mut body = Vec::with_capacity(bytes.len());
    body.extend_from_slice(b"WEBP");
    let mut pos = 12;
    let mut removed = false;
    while pos + 8 <= bytes.len() {
        let kind: [u8; 4] = bytes.get(pos..pos + 4)?.try_into().ok()?;
        let size = u32::from_le_bytes(bytes.get(pos + 4..pos + 8)?.try_into().ok()?) as usize;
        let padded = size.checked_add(size & 1)?;
        let end = pos.checked_add(8)?.checked_add(padded)?;
        let chunk = bytes.get(pos..end)?;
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
}
