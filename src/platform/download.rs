use super::child::NO_WINDOW;
use crate::actions::{CONNECT_TIMEOUT, curl_exe, curl_failure};
use crate::i18n::tr;
use crate::system::Progress;
use anyhow::{Result, bail};
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

const LOG_LIMIT: usize = 4096;
const CANCEL_POLL: Duration = Duration::from_millis(100);

pub fn download(url: &str, target: &Path, progress: &Progress) -> Result<()> {
    let mut child = Command::new(curl_exe())
        .args(["-fL", "--connect-timeout", CONNECT_TIMEOUT, "--progress-bar", "-o"])
        .arg(target)
        .arg(url)
        .creation_flags(NO_WINDOW)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let _tether = super::child::tether(&child);
    let reader = child.stderr.take().map(|mut stderr| {
        let progress = progress.clone();
        thread::spawn(move || {
            let mut log = Vec::new();
            let mut buffer = [0u8; 512];
            while let Ok(read) = stderr.read(&mut buffer) {
                if read == 0 {
                    break;
                }
                log.extend_from_slice(&buffer[..read]);
                if let Some(fraction) = percent(&log) {
                    progress.set_fraction(fraction);
                }
                if log.len() > LOG_LIMIT {
                    let excess = log.len() - LOG_LIMIT / 4;
                    log.drain(..excess);
                }
            }
            log
        })
    });
    let status = loop {
        if progress.cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            if let Some(reader) = reader {
                let _ = reader.join();
            }
            bail!(tr().operation_cancelled);
        }
        if let Some(status) = child.try_wait()? {
            break status;
        }
        thread::sleep(CANCEL_POLL);
    };
    let log = reader.and_then(|reader| reader.join().ok()).unwrap_or_default();
    if !status.success() {
        bail!(curl_failure(status.code(), &log));
    }
    Ok(())
}

fn percent(log: &[u8]) -> Option<f32> {
    let end = log.iter().rposition(|&b| b == b'%')?;
    let head = log.get(..end)?;
    let start = head.iter().rposition(|&b| !b.is_ascii_digit() && b != b'.').map_or(0, |i| i + 1);
    std::str::from_utf8(head.get(start..)?).ok()?.parse::<f32>().ok().map(|value| value / 100.)
}

#[cfg(test)]
mod tests;
