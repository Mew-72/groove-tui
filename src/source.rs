//! A seekable, progressively-downloaded media source for Symphonia.
//!
//! A background thread fetches the googlevideo stream in 4 MB ranged chunks into a shared
//! buffer. The `StreamSource` implements blocking `Read` + `Seek` over that buffer, blocking
//! only until enough bytes have arrived (or the download finishes / errors). Symphonia can
//! `seek` anywhere in the known length; bytes past what has downloaded are waited for.

use std::io::{self, Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use symphonia::core::io::MediaSource;

const CHUNK: u64 = 4 * 1024 * 1024;
const USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/124.0.0.0 Safari/537.36";

/// Shared, growable buffer filled by the downloader thread.
struct Shared {
    data: Mutex<Vec<u8>>,
    /// Signalled whenever more data arrives, the download ends, or it errors.
    cond: Condvar,
    /// Total content length once known (0 = unknown yet).
    total: AtomicU64,
    done: AtomicBool,
    /// Set to a classified message if the download failed.
    error: Mutex<Option<String>>,
}

/// Handle shared with the owning engine: lets it cancel the download and read progress.
pub struct DownloadHandle {
    shared: Arc<Shared>,
    cancel: Arc<AtomicBool>,
}

impl DownloadHandle {
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Release);
        self.shared.cond.notify_all();
    }

    pub fn downloaded(&self) -> usize {
        self.shared.data.lock().map(|d| d.len()).unwrap_or(0)
    }

    pub fn total(&self) -> u64 {
        self.shared.total.load(Ordering::Acquire)
    }

    /// Returns any download error surfaced so far (consuming it).
    pub fn take_error(&self) -> Option<String> {
        self.shared.error.lock().ok().and_then(|mut slot| slot.take())
    }
}

/// Read+Seek view over the shared buffer, handed to Symphonia.
pub struct StreamSource {
    shared: Arc<Shared>,
    cancel: Arc<AtomicBool>,
    pos: u64,
}

impl StreamSource {
    /// Starts downloading `url` in the background and returns a seekable source plus a handle.
    pub fn start(url: &str) -> Result<(StreamSource, DownloadHandle)> {
        let shared = Arc::new(Shared {
            data: Mutex::new(Vec::new()),
            cond: Condvar::new(),
            total: AtomicU64::new(0),
            done: AtomicBool::new(false),
            error: Mutex::new(None),
        });
        let cancel = Arc::new(AtomicBool::new(false));

        let url = url.to_string();
        let dl_shared = Arc::clone(&shared);
        let dl_cancel = Arc::clone(&cancel);
        std::thread::spawn(move || {
            if let Err(error) = download_loop(&url, &dl_shared, &dl_cancel) {
                if let Ok(mut slot) = dl_shared.error.lock() {
                    *slot = Some(format!("{error:#}"));
                }
            }
            dl_shared.done.store(true, Ordering::Release);
            dl_shared.cond.notify_all();
        });

        let source = StreamSource { shared: Arc::clone(&shared), cancel: Arc::clone(&cancel), pos: 0 };
        let handle = DownloadHandle { shared, cancel };
        Ok((source, handle))
    }
}

/// Downloads in ranged chunks, growing the shared buffer and signalling waiters.
fn download_loop(url: &str, shared: &Arc<Shared>, cancel: &Arc<AtomicBool>) -> Result<()> {
    let client = reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(30))
        .build()
        .context("Could not create the HTTP client")?;

    let mut offset: u64 = 0;
    loop {
        if cancel.load(Ordering::Acquire) {
            return Ok(());
        }
        let end = offset + CHUNK - 1;
        let response = client
            .get(url)
            .header(reqwest::header::RANGE, format!("bytes={offset}-{end}"))
            .header(reqwest::header::REFERER, "https://www.youtube.com/")
            .send()
            .context("HTTP request for the audio stream failed")?;

        if !response.status().is_success() {
            bail!("The audio server rejected the request (HTTP {})", response.status().as_u16());
        }

        if shared.total.load(Ordering::Acquire) == 0 {
            if let Some(total) = response
                .headers()
                .get(reqwest::header::CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.rsplit('/').next())
                .and_then(|v| v.trim().parse::<u64>().ok())
            {
                shared.total.store(total, Ordering::Release);
            }
        }

        let chunk = response.bytes().context("Could not read the audio response body")?;
        if chunk.is_empty() {
            break;
        }
        {
            let mut data = shared.data.lock().expect("buffer mutex poisoned");
            data.extend_from_slice(&chunk);
        }
        shared.cond.notify_all();
        offset += chunk.len() as u64;

        let total = shared.total.load(Ordering::Acquire);
        if total != 0 && offset >= total {
            break;
        }
    }
    Ok(())
}

impl Read for StreamSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut data = self.shared.data.lock().unwrap();
        loop {
            if self.cancel.load(Ordering::Acquire) {
                return Ok(0);
            }
            let available = data.len() as u64;
            if self.pos < available {
                let start = self.pos as usize;
                let n = std::cmp::min(buf.len(), data.len() - start);
                buf[..n].copy_from_slice(&data[start..start + n]);
                self.pos += n as u64;
                return Ok(n);
            }
            // At or past the current end.
            if self.shared.done.load(Ordering::Acquire) {
                // EOF (or error already recorded).
                return Ok(0);
            }
            // Wait for more bytes.
            let (guard, _) = self
                .shared
                .cond
                .wait_timeout(data, Duration::from_millis(200))
                .unwrap();
            data = guard;
        }
    }
}

impl Seek for StreamSource {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let total = self.shared.total.load(Ordering::Acquire);
        let new_pos = match pos {
            SeekFrom::Start(n) => n,
            SeekFrom::Current(delta) => (self.pos as i64 + delta).max(0) as u64,
            SeekFrom::End(delta) => {
                if total == 0 {
                    return Err(io::Error::new(
                        io::ErrorKind::Unsupported,
                        "stream length unknown",
                    ));
                }
                (total as i64 + delta).max(0) as u64
            }
        };
        self.pos = new_pos;
        Ok(new_pos)
    }
}

impl MediaSource for StreamSource {
    fn is_seekable(&self) -> bool {
        // We can seek within bytes already downloaded, and wait for bytes ahead, as long
        // as the total length is known. Symphonia uses this for container-level seeks.
        self.shared.total.load(Ordering::Acquire) != 0
    }

    fn byte_len(&self) -> Option<u64> {
        match self.shared.total.load(Ordering::Acquire) {
            0 => None,
            n => Some(n),
        }
    }
}
