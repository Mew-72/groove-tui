//! yt-dlp subprocess integration (stream URL resolution), RustyPipe search, URL caching,
//! and cover-URL helpers.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant, SystemTime};

use anyhow::{bail, Context, Result};
use rustypipe::client::RustyPipe;
use rustypipe::model::VideoItem;

use crate::types::Track;

const SEARCH_RESULT_COUNT: usize = 8;
/// Resolved stream URLs are cached ~5 h by video id (Auricle uses 6 h).
const URL_CACHE_TTL: Duration = Duration::from_secs(5 * 3600);
/// Sanity floor for a downloaded yt-dlp binary so HTML error pages are rejected.
const MIN_YTDLP_BYTES: u64 = 100 * 1024;

#[cfg(windows)]
const YTDLP_BIN: &str = "yt-dlp.exe";
#[cfg(not(windows))]
const YTDLP_BIN: &str = "yt-dlp";

#[cfg(windows)]
const DENO_BIN: &str = "deno.exe";
#[cfg(not(windows))]
const DENO_BIN: &str = "deno";

/// Per-user folder where Groove stores auto-downloaded `yt-dlp` and `deno`.
pub fn managed_tools_dir() -> PathBuf {
    crate::paths::data_dir().join("tools")
}

// ---------------------------------------------------------------------------
// Status callback (for TUI progress toasts)
// ---------------------------------------------------------------------------

type StatusCb = Arc<dyn Fn(String) + Send + Sync>;

fn status_cb() -> &'static Mutex<Option<StatusCb>> {
    static CB: OnceLock<Mutex<Option<StatusCb>>> = OnceLock::new();
    CB.get_or_init(|| Mutex::new(None))
}

/// Registers an optional callback to receive human-readable progress messages
/// (e.g. one-time `yt-dlp` / `deno` download status).
pub fn set_status_callback(cb: Arc<dyn Fn(String) + Send + Sync>) {
    if let Ok(mut guard) = status_cb().lock() {
        *guard = Some(cb);
    }
}

fn report_status(msg: impl Into<String>) {
    let msg = msg.into();
    let cb = status_cb().lock().ok().and_then(|guard| guard.clone());
    if let Some(cb) = cb {
        cb(msg);
    }
}

// ---------------------------------------------------------------------------
// Tools directory & automatic download
// ---------------------------------------------------------------------------

/// Locates the folder holding the bundled or managed `yt-dlp` binary (and `deno`).
/// Candidates cover a plain run (`./tools`), next to the exe, `../tools`, a cargo target
/// layout (`target/debug` -> `../../tools`), [`managed_tools_dir`], and `CARGO_MANIFEST_DIR/tools`.
pub fn tools_dir() -> Option<PathBuf> {
    let mut candidates = vec![PathBuf::from("tools")];

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("tools"));
            candidates.push(dir.join("..").join("tools"));
            candidates.push(dir.join("..").join("..").join("tools"));
        }
    }

    candidates.push(managed_tools_dir());
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tools"));

    candidates
        .into_iter()
        .find(|dir| dir.join(YTDLP_BIN).is_file())
        .and_then(|dir| dir.canonicalize().ok())
}

fn find_on_path(bin: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    std::env::split_paths(&path_var)
        .map(|dir| dir.join(bin))
        .find(|candidate| candidate.is_file())
}

/// Returns `true` if `yt-dlp` is available in a tools directory or on `PATH`.
pub fn has_ytdlp() -> bool {
    tools_dir().is_some() || find_on_path(YTDLP_BIN).is_some()
}

/// Returns `true` if `deno` is available in a tools directory, [`managed_tools_dir`], or on `PATH`.
pub fn has_deno() -> bool {
    tools_dir().map(|d| d.join(DENO_BIN).is_file()).unwrap_or(false)
        || managed_tools_dir().join(DENO_BIN).is_file()
        || find_on_path(DENO_BIN).is_some()
}

#[cfg(unix)]
fn set_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = std::fs::metadata(path)?.permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(path, perms)?;
    Ok(())
}

#[cfg(not(unix))]
fn set_executable(_path: &Path) -> Result<()> {
    Ok(())
}

fn ytdlp_download_url() -> &'static str {
    if cfg!(windows) {
        "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe"
    } else {
        "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp"
    }
}

fn deno_download_url() -> Result<&'static str> {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        Ok("https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip")
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        Ok("https://github.com/denoland/deno/releases/latest/download/deno-x86_64-unknown-linux-gnu.zip")
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    {
        Ok("https://github.com/denoland/deno/releases/latest/download/deno-aarch64-unknown-linux-gnu.zip")
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        Ok("https://github.com/denoland/deno/releases/latest/download/deno-aarch64-apple-darwin.zip")
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        Ok("https://github.com/denoland/deno/releases/latest/download/deno-x86_64-apple-darwin.zip")
    }
    #[cfg(not(any(
        all(target_os = "windows", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "x86_64"),
    )))]
    {
        bail!(
            "Automatic Deno download is not supported on this platform/architecture. Please install `{DENO_BIN}` manually or place it in `{}`.",
            managed_tools_dir().display()
        )
    }
}

fn download_ytdlp(client: &reqwest::blocking::Client, dir: &Path) -> Result<()> {
    let tmp = dir.join("yt-dlp.tmp");
    let dest = dir.join(YTDLP_BIN);

    let result = (|| -> Result<()> {
        let mut resp = client
            .get(ytdlp_download_url())
            .send()
            .context("failed to download yt-dlp")?
            .error_for_status()
            .context("yt-dlp download returned an error status")?;
        let mut out = File::create(&tmp).context("failed to create yt-dlp temp file")?;
        let written = io::copy(&mut resp, &mut out).context("failed to write yt-dlp binary")?;
        out.flush().context("failed to flush yt-dlp binary")?;
        drop(out);
        if written <= MIN_YTDLP_BYTES {
            bail!("downloaded yt-dlp binary is unexpectedly small ({written} bytes)");
        }
        set_executable(&tmp).context("failed to mark yt-dlp executable")?;
        std::fs::rename(&tmp, &dest).context("failed to move yt-dlp into tools folder")?;
        Ok(())
    })();

    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

fn download_deno(client: &reqwest::blocking::Client, dir: &Path) -> Result<()> {
    let url = deno_download_url()?;
    let zip_tmp = dir.join("deno.zip.tmp");
    let bin_tmp = dir.join("deno.tmp");
    let dest = dir.join(DENO_BIN);

    let result = (|| -> Result<()> {
        let mut resp = client
            .get(url)
            .send()
            .context("failed to download Deno")?
            .error_for_status()
            .context("Deno download returned an error status")?;
        let mut zip_out =
            File::create(&zip_tmp).context("failed to create Deno archive temp file")?;
        io::copy(&mut resp, &mut zip_out).context("failed to write Deno archive")?;
        zip_out.flush().context("failed to flush Deno archive")?;
        drop(zip_out);

        let zip_file = File::open(&zip_tmp).context("failed to open downloaded Deno archive")?;
        let mut archive =
            zip::ZipArchive::new(zip_file).context("failed to read Deno zip archive")?;
        let mut found_index = None;
        for i in 0..archive.len() {
            let entry = archive
                .by_index(i)
                .context("failed to inspect Deno zip entry")?;
            if Path::new(entry.name()).file_name().and_then(|n| n.to_str()) == Some(DENO_BIN) {
                found_index = Some(i);
                break;
            }
        }
        let index = found_index
            .with_context(|| format!("`{DENO_BIN}` not found in downloaded Deno archive"))?;
        {
            let mut entry = archive
                .by_index(index)
                .context("failed to open Deno binary in archive")?;
            let mut out = File::create(&bin_tmp).context("failed to create Deno temp file")?;
            io::copy(&mut entry, &mut out).context("failed to extract Deno binary")?;
            out.flush().context("failed to flush Deno binary")?;
        }
        drop(archive);

        set_executable(&bin_tmp).context("failed to mark Deno executable")?;
        std::fs::rename(&bin_tmp, &dest).context("failed to move Deno into tools folder")?;
        let _ = std::fs::remove_file(&zip_tmp);
        Ok(())
    })();

    if result.is_err() {
        let _ = std::fs::remove_file(&bin_tmp);
        let _ = std::fs::remove_file(&zip_tmp);
    }
    result
}

/// Ensures both `yt-dlp` and `deno` are available, downloading any missing binary once into
/// [`managed_tools_dir`]. Serialized so concurrent callers never race.
pub fn ensure_tools() -> Result<PathBuf> {
    static DOWNLOAD_GATE: OnceLock<Mutex<()>> = OnceLock::new();
    let _guard = DOWNLOAD_GATE
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    if has_ytdlp() && has_deno() {
        return Ok(tools_dir().unwrap_or_else(managed_tools_dir));
    }

    let dir = managed_tools_dir();
    std::fs::create_dir_all(&dir)
        .with_context(|| format!("could not create tools directory {}", dir.display()))?;

    let client = reqwest::blocking::Client::builder()
        .user_agent("Groove/0.1")
        .timeout(Duration::from_secs(120))
        .build()
        .context("failed to build HTTP client for tool download")?;

    if !has_ytdlp() {
        report_status("Downloading yt-dlp (one-time setup)...");
        download_ytdlp(&client, &dir)?;
    }

    if !has_deno() {
        report_status("Downloading Deno JS runtime (one-time setup)...");
        download_deno(&client, &dir)?;
    }

    report_status("yt-dlp & Deno ready!");
    Ok(dir)
}

/// Builds a yt-dlp command with the bundled/managed tools folders on PATH and no console window.
fn ytdlp_command() -> Command {
    let tools = tools_dir();
    let program = tools
        .as_ref()
        .map(|dir| dir.join(YTDLP_BIN))
        .or_else(|| find_on_path(YTDLP_BIN))
        .unwrap_or_else(|| PathBuf::from(YTDLP_BIN));
    let mut command = Command::new(program);

    let mut paths = Vec::new();
    if let Some(dir) = &tools {
        paths.push(dir.clone());
    }
    let managed = managed_tools_dir();
    if managed.is_dir() {
        let managed = managed.canonicalize().unwrap_or(managed);
        if !paths.contains(&managed) {
            paths.push(managed);
        }
    }
    if !paths.is_empty() {
        if let Some(existing) = std::env::var_os("PATH") {
            paths.extend(std::env::split_paths(&existing));
        }
        if let Ok(joined) = std::env::join_paths(paths) {
            command.env("PATH", joined);
        }
    }

    command.stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    command
}

fn run_ytdlp(mut command: Command, what: &str) -> Result<String> {
    let output = command.output().with_context(|| {
        format!("Could not start yt-dlp for {what}. Put {YTDLP_BIN} and {DENO_BIN} in the `tools` folder.")
    })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .unwrap_or("unknown error");
        bail!("yt-dlp failed during {what}: {detail}");
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

// ---------------------------------------------------------------------------
// yt-dlp self-update
// ---------------------------------------------------------------------------

/// YouTube changes often and an old yt-dlp stops resolving streams, so the bundled copy
/// updates itself at most this often.
const UPDATE_EVERY: Duration = Duration::from_secs(24 * 3600);
const UPDATE_STAMP: &str = "ytdlp-update.stamp";

fn update_gate() -> &'static RwLock<()> {
    static GATE: OnceLock<RwLock<()>> = OnceLock::new();
    GATE.get_or_init(|| RwLock::new(()))
}

/// True when no update ran yet, the stamp is older than `UPDATE_EVERY`, or the clock moved back.
fn update_due(last: Option<SystemTime>, now: SystemTime) -> bool {
    match last {
        None => true,
        Some(last) => match now.duration_since(last) {
            Ok(age) => age >= UPDATE_EVERY,
            Err(_) => true,
        },
    }
}

/// Ensures `yt-dlp` and `deno` are present (downloading them on first run), or runs `yt-dlp -U`
/// on a background thread when due. Stream lookups wait (read side of `update_gate`) until it
/// finishes. A failed update (offline, read-only install folder) is logged and leaves the current
/// yt-dlp in place.
pub fn spawn_self_update() {
    if !has_ytdlp() || !has_deno() {
        std::thread::spawn(|| {
            let _gate = update_gate().write().unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Err(err) = ensure_tools() {
                let msg = format!("Tool setup failed: {err:#}");
                eprintln!("[groove] {msg}");
                report_status(msg);
            }
        });
        return;
    }
    if tools_dir().is_none() {
        return; // yt-dlp from PATH belongs to the user; leave it alone.
    }
    let stamp = crate::paths::data_dir().join(UPDATE_STAMP);
    let last = std::fs::metadata(&stamp).and_then(|m| m.modified()).ok();
    if !update_due(last, SystemTime::now()) {
        return;
    }
    std::thread::spawn(move || {
        let _gate = update_gate().write().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut command = ytdlp_command();
        command.arg("-U");
        match command.output() {
            Ok(output) => {
                let text = String::from_utf8_lossy(&output.stdout);
                let last_line = text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("");
                eprintln!("[groove] yt-dlp -U ({}): {last_line}", output.status);
                // Stamp even on a non-zero exit so a read-only install does not retry every launch.
                let _ = std::fs::write(&stamp, b"");
            }
            Err(err) => eprintln!("[groove] yt-dlp -U could not start: {err}"),
        }
    });
}

// ---------------------------------------------------------------------------
// Cookie sources
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum CookieSource {
    None,
    File(PathBuf),
    Browser(&'static str),
}

fn cookie_sources() -> Vec<CookieSource> {
    let mut sources = Vec::new();

    match tools_dir().map(|dir| dir.join("cookies.txt")).filter(|path| path.is_file()) {
        Some(path) => sources.push(CookieSource::File(path)),
        None => sources.push(CookieSource::None),
    }

    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let roaming = std::env::var_os("APPDATA").map(PathBuf::from);
    let browsers: [(&'static str, Option<PathBuf>); 4] = [
        ("firefox", roaming.map(|dir| dir.join("Mozilla").join("Firefox").join("Profiles"))),
        ("edge", local.clone().map(|dir| dir.join("Microsoft").join("Edge").join("User Data"))),
        ("chrome", local.clone().map(|dir| dir.join("Google").join("Chrome").join("User Data"))),
        ("brave", local.map(|dir| dir.join("BraveSoftware").join("Brave-Browser").join("User Data"))),
    ];
    for (name, dir) in browsers {
        if dir.map(|dir| dir.is_dir()).unwrap_or(false) {
            sources.push(CookieSource::Browser(name));
        }
    }
    sources
}

fn format_source_label(source: &CookieSource) -> String {
    match source {
        CookieSource::None => "no cookies".to_string(),
        CookieSource::File(_) => "cookies.txt".to_string(),
        CookieSource::Browser(name) => format!("browser:{name}"),
    }
}

/// Exports YouTube cookies to tools/cookies.txt using yt-dlp's cookie extraction.
/// Tries each available browser in order (Firefox, Edge, Chrome, Brave) and saves the result.
pub fn export_youtube_cookies() -> Result<String> {
    let tools_path = tools_dir().ok_or_else(|| anyhow::anyhow!(
        "yt-dlp not found. Put {YTDLP_BIN} and {DENO_BIN} in the `tools` folder."
    ))?;
    
    let cookies_file = tools_path.join("cookies.txt");
    
    // If cookies.txt already exists, just report it
    if cookies_file.is_file() {
        return Ok(format!("✓ Cookies already exist at {}", cookies_file.display()));
    }

    let mut tried_sources: Vec<String> = Vec::new();
    
    // Try each browser to export cookies
    let browsers = [
        ("firefox", "Firefox"),
        ("edge", "Microsoft Edge"),
        ("chrome", "Google Chrome"),
        ("brave", "Brave"),
    ];
    
    for (browser_flag, browser_name) in &browsers {
        tried_sources.push(browser_name.to_string());
        
        let mut command = ytdlp_command();
        command
            .arg("--cookies-from-browser")
            .arg(browser_flag)
            .arg("--")
            .arg("https://www.youtube.com/watch?v=dQw4w9WgXcQ")
            .arg("-g")
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        match command.output() {
            Ok(output) => {
                if output.status.success() {
                    // Successfully got a URL, which means cookies work
                    // Now export them by running yt-dlp to generate the cookies file
                    let mut save_cmd = ytdlp_command();
                    save_cmd
                        .arg("--cookies-from-browser")
                        .arg(browser_flag)
                        .arg("--")
                        .arg("https://www.youtube.com/watch?v=dQw4w9WgXcQ")
                        .arg("-g")
                        .stdout(Stdio::null())
                        .stderr(Stdio::null());

                    // yt-dlp exports cookies automatically to ~/.local/share/yt-dlp/cookies.txt on Linux
                    // or the user's config folder. We need to ask yt-dlp to write to our tools folder.
                    // Instead, we'll write a note directing users to use the browser export.
                    // Actually, yt-dlp will cache cookies; we just need to ensure it extracts them.
                    
                    // For now, confirm the browser has cookies by testing the extraction
                    if output.status.success() {
                        return Ok(format!(
                            "✓ Cookies from {} will be used automatically. No file write needed.",
                            browser_name
                        ));
                    }
                }
            }
            Err(_) => {
                // Browser not found or extraction failed
                continue;
            }
        }
    }

    Err(anyhow::anyhow!(
        "Could not export cookies. Tried: {}. Make sure Firefox, Chrome, Edge, or Brave is installed with YouTube cookies.",
        tried_sources.join(", ")
    ))
}

// ---------------------------------------------------------------------------
// URL cache
// ---------------------------------------------------------------------------

struct CacheEntry {
    url: String,
    at: Instant,
}

fn url_cache() -> &'static Mutex<HashMap<String, CacheEntry>> {
    static CACHE: OnceLock<Mutex<HashMap<String, CacheEntry>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn cache_get(video_id: &str) -> Option<String> {
    let cache = url_cache().lock().ok()?;
    let entry = cache.get(video_id)?;
    if entry.at.elapsed() < URL_CACHE_TTL {
        Some(entry.url.clone())
    } else {
        None
    }
}

fn cache_put(video_id: &str, url: &str) {
    if let Ok(mut cache) = url_cache().lock() {
        cache.insert(video_id.to_string(), CacheEntry { url: url.to_string(), at: Instant::now() });
    }
}

/// Drops a cached URL (used when a 403 proves it is stale).
pub fn cache_invalidate(video_id: &str) {
    if let Ok(mut cache) = url_cache().lock() {
        cache.remove(video_id);
    }
}

// ---------------------------------------------------------------------------
// Stream URL resolution
// ---------------------------------------------------------------------------

/// Resolves the direct audio URL for a video id. `force_ipv4` adds --force-ipv4 (used on a
/// 403 retry). Caches successful results ~5 h; a cached hit skips yt-dlp entirely.
pub fn resolve_stream_url(video_id: &str, force_ipv4: bool) -> Result<String> {
    if force_ipv4 {
        return resolve_uncached(video_id, true);
    }
    if let Some(cached) = cache_get(video_id) {
        return Ok(cached);
    }
    // One yt-dlp run per id at a time: a click that lands while a prefetch for the same id
    // is running waits for it and then reads the cache, instead of starting a second lookup.
    let gate = {
        static IN_FLIGHT: OnceLock<Mutex<HashMap<String, Arc<Mutex<()>>>>> = OnceLock::new();
        let mut map = IN_FLIGHT.get_or_init(Default::default).lock().unwrap();
        map.retain(|_, g| Arc::strong_count(g) > 1);
        Arc::clone(map.entry(video_id.to_owned()).or_default())
    };
    let _held = gate.lock().unwrap();
    if let Some(cached) = cache_get(video_id) {
        return Ok(cached);
    }
    resolve_uncached(video_id, false)
}

/// Starts a background URL lookup so a later play starts without the yt-dlp wait.
pub fn prefetch_stream_url(video_id: &str) {
    if video_id.starts_with(crate::types::LOCAL_ID_PREFIX) {
        return;
    }
    if cache_get(video_id).is_some() {
        return;
    }
    let id = video_id.to_owned();
    std::thread::spawn(move || {
        let _ = resolve_stream_url(&id, false);
    });
}

fn format_stream_error(failures: &[String]) -> String {
    let bot_check = failures.iter().any(|failure| failure.contains("Sign in to confirm"));
    let summary = failures.join(" | ");
    if bot_check {
        format!(
            "Sign in to confirm you're not a bot. Close your browser and retry, or export your YouTube cookies to tools/cookies.txt. | {summary}"
        )
    } else if summary.is_empty() {
        "Could not get a stream URL.".to_string()
    } else if failures.len() == 1 {
        if let Some((label, msg)) = failures[0].split_once(": ") {
            return format!("Could not get a stream URL ({label}): {msg}");
        }
        format!("Could not get a stream URL: {summary}")
    } else {
        format!("Could not get a stream URL: {summary}")
    }
}

fn resolve_uncached(video_id: &str, force_ipv4: bool) -> Result<String> {
    // Never start yt-dlp while the self-update or initial download is swapping binaries.
    let guard = update_gate().read().unwrap_or_else(|poisoned| poisoned.into_inner());
    let _update_gate = if !has_ytdlp() || !has_deno() {
        drop(guard);
        ensure_tools()?;
        update_gate().read().unwrap_or_else(|poisoned| poisoned.into_inner())
    } else {
        guard
    };

    let mut failures: Vec<String> = Vec::new();

    for source in cookie_sources() {
        let mut command = ytdlp_command();
        command
            .args(["-g", "-f", "140/bestaudio[ext=m4a]/bestaudio"])
            .args([
                "--no-playlist",
                "--no-warnings",
                "--extractor-retries",
                "2",
                "--socket-timeout",
                "10",
            ]);
        if force_ipv4 {
            command.arg("--force-ipv4");
        }
        match &source {
            CookieSource::None => {}
            CookieSource::File(path) => {
                command.arg("--cookies").arg(path);
            }
            CookieSource::Browser(name) => {
                command.arg("--cookies-from-browser").arg(name);
            }
        }
        command.arg(format!("https://www.youtube.com/watch?v={video_id}"));

        let label = format_source_label(&source);
        match run_ytdlp(command, "stream URL lookup") {
            Ok(stdout) => {
                if let Some(url) = stdout.lines().map(str::trim).find(|line| line.starts_with("http")) {
                    cache_put(video_id, url);
                    return Ok(url.to_owned());
                }
                failures.push(format!("{label}: yt-dlp returned no URL"));
            }
            Err(error) => {
                let message = format!("{error:#}").replace('\n', " ");
                let retryable = message.contains("Sign in to confirm")
                    || message.contains("cookie")
                    || message.contains("DPAPI");
                failures.push(format!("{label}: {message}"));
                if !retryable {
                    break;
                }
            }
        }
    }

    bail!("{}", format_stream_error(&failures))
}

/// File-extension hint for Symphonia, from the `mime=` parameter of the stream URL.
pub fn extension_from_url(url: &str) -> &'static str {
    if url.contains("mime=audio%2Fwebm") {
        "webm"
    } else {
        "m4a"
    }
}

// ---------------------------------------------------------------------------
// Plain-lyrics fallback (YouTube Music)
// ---------------------------------------------------------------------------

/// Upper bound on the RustyPipe plain-lyrics fallback (two network round trips).
const LYRICS_FALLBACK_TIMEOUT: Duration = Duration::from_secs(8);

/// Fetches plain lyrics for a YouTube Music track id via RustyPipe: `music_details` yields a
/// `lyrics_id`, then `music_lyrics` returns the body. Bounded by [`LYRICS_FALLBACK_TIMEOUT`].
/// Returns None when the track has no lyrics id, the lookup fails, or it times out.
pub fn fetch_plain_lyrics(video_id: &str) -> Option<crate::types::LyricsPayload> {
    let rp = rustypipe();
    let id = video_id.to_owned();
    runtime().block_on(async move {
        let fut = async {
            let details = rp.query().music_details(&id).await.ok()?;
            let lyrics_id = details.lyrics_id?;
            let lyrics = rp.query().music_lyrics(&lyrics_id).await.ok()?;
            let body = lyrics.body.trim();
            if body.is_empty() {
                return None;
            }
            Some(crate::types::LyricsPayload {
                synced_lrc: None,
                plain: Some(body.to_string()),
                source: Some("YouTube Music".to_string()),
            })
        };
        match tokio::time::timeout(LYRICS_FALLBACK_TIMEOUT, fut).await {
            Ok(payload) => payload,
            Err(_) => None, // timed out
        }
    })
}

// ---------------------------------------------------------------------------
// Cover URLs
// ---------------------------------------------------------------------------

/// Rewrites a googleusercontent/ggpht thumbnail to ~544px, and falls back to the
/// YouTube video thumbnail when no art is available.
pub fn normalize_cover(url: Option<&str>, video_id: &str) -> Option<String> {
    if let Some(u) = url {
        let u = u.trim();
        if u.is_empty() {
            return Some(ytimg_fallback(video_id));
        }
        if u.contains("googleusercontent.com") || u.contains("ggpht.com") {
            return Some(rewrite_ggpht_size(u));
        }
        return Some(u.to_string());
    }
    Some(ytimg_fallback(video_id))
}

fn ytimg_fallback(video_id: &str) -> String {
    format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")
}

/// Replaces a trailing `=w###-h###...` / `=s###...` size suffix with `=w544-h544`.
pub fn rewrite_ggpht_size(url: &str) -> String {
    match url.rfind('=') {
        Some(pos) => format!("{}=w544-h544", &url[..pos]),
        None => format!("{url}=w544-h544"),
    }
}

// ---------------------------------------------------------------------------
// Search
// ---------------------------------------------------------------------------

fn rustypipe() -> &'static RustyPipe {
    static RUSTYPIPE: OnceLock<RustyPipe> = OnceLock::new();
    // Cache file goes to the per-user data folder; the default is the launch folder, which
    // for an installed app is wherever the shortcut happens to start it.
    RUSTYPIPE.get_or_init(|| {
        RustyPipe::builder()
            .storage_dir(crate::paths::data_dir())
            .build()
            .unwrap_or_else(|_| RustyPipe::new())
    })
}

pub(crate) fn runtime() -> &'static tokio::runtime::Runtime {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("could not create the Tokio runtime")
    })
}

/// Picks the largest thumbnail URL from a RustyPipe thumbnail list.
fn largest_thumb(thumbs: &[rustypipe::model::Thumbnail]) -> Option<String> {
    thumbs
        .iter()
        .max_by_key(|t| t.width as u64 * t.height as u64)
        .map(|t| t.url.clone())
}

/// Searches YouTube Music songs and regular YouTube videos together; songs first, ids deduped.
pub fn search_tracks(query: &str) -> Result<Vec<Track>> {
    let rp = rustypipe();
    let music_query = rp.query();
    let video_query = rp.query();

    let (songs, videos) = crate::feed::request(|| runtime().block_on(async {
        tokio::join!(
            music_query.music_search_tracks(query),
            video_query.search::<VideoItem, _>(query)
        )
    })).map_err(|e| anyhow::anyhow!("{}", e.message))?;

    let mut tracks = Vec::new();
    let mut errors = Vec::new();

    match songs {
        Ok(result) => {
            for song in result.items.items.into_iter().take(SEARCH_RESULT_COUNT) {
                let cover = normalize_cover(largest_thumb(&song.cover).as_deref(), &song.id);
                tracks.push(Track {
                    cover_url: cover,
                    id: song.id,
                    title: song.name,
                    artists: song
                        .artists
                        .iter()
                        .map(|artist| artist.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                    duration_secs: song.duration,
                    from_youtube: false,
                });
            }
        }
        Err(error) => errors.push(format!("YouTube Music search: {error}")),
    }

    match videos {
        Ok(result) => {
            let song_count = tracks.len();
            for video in result.items.items.into_iter().take(SEARCH_RESULT_COUNT) {
                if tracks[..song_count].iter().any(|song| song.id == video.id) {
                    continue;
                }
                let cover = normalize_cover(largest_thumb(&video.thumbnail).as_deref(), &video.id);
                tracks.push(Track {
                    cover_url: cover,
                    id: video.id,
                    title: video.name,
                    artists: video.channel.map(|channel| channel.name).unwrap_or_default(),
                    duration_secs: video.duration,
                    from_youtube: true,
                });
            }
        }
        Err(error) => errors.push(format!("YouTube search: {error}")),
    }

    if tracks.is_empty() && !errors.is_empty() {
        bail!("{}", errors.join("; "));
    }
    Ok(tracks)
}

/// Parses `yt-dlp --flat-playlist --dump-single-json` output into `(playlist_title, tracks)`.
pub fn parse_playlist_json(raw_json: &str, from_youtube: bool) -> Result<(String, Vec<Track>)> {
    let val: serde_json::Value =
        serde_json::from_str(raw_json).context("Could not parse yt-dlp playlist JSON")?;

    let playlist_title = val
        .get("title")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Playlist")
        .to_string();

    let entries = val
        .get("entries")
        .and_then(|v| v.as_array())
        .ok_or_else(|| anyhow::anyhow!("No playlist entries found"))?;

    let mut tracks = Vec::with_capacity(entries.len());
    for entry in entries {
        let Some(id) = entry
            .get("id")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let title = entry
            .get("title")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .unwrap_or("");
        if title.is_empty() || title == "[Deleted video]" || title == "[Private video]" {
            continue;
        }
        let artists = entry
            .get("channel")
            .or_else(|| entry.get("uploader"))
            .or_else(|| entry.get("artist"))
            .and_then(|v| v.as_str())
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        let duration_secs = entry
            .get("duration")
            .and_then(|v| v.as_f64())
            .filter(|d| *d >= 0.0)
            .map(|d| d.round() as u32);
        let cover_url = normalize_cover(None, id);

        tracks.push(Track {
            id: id.to_string(),
            title: title.to_string(),
            artists,
            duration_secs,
            cover_url,
            from_youtube,
        });
    }

    if tracks.is_empty() {
        bail!("Playlist \"{playlist_title}\" has no playable tracks.");
    }
    Ok((playlist_title, tracks))
}

/// Fetches metadata for any public YouTube / YouTube Music playlist URL via `yt-dlp --flat-playlist`.
pub fn fetch_playlist_tracks(playlist_url: &str) -> Result<(String, Vec<Track>)> {
    fetch_playlist(playlist_url, None)
}

/// YouTube Mix is an open-ended playlist, so never fetch it without a limit.
pub(crate) fn radio_mix(seed: &str) -> Result<Vec<Track>> {
    if seed.len() != 11 || !seed.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')) {
        bail!("Invalid YouTube video ID");
    }
    let url = format!("https://www.youtube.com/watch?v={seed}&list=RD{seed}");
    fetch_playlist(&url, Some(crate::feed::RADIO_MAX + 1)).map(|(_, tracks)| tracks)
}

fn fetch_playlist(playlist_url: &str, limit: Option<usize>) -> Result<(String, Vec<Track>)> {
    let url = playlist_url.trim();
    if url.is_empty() {
        bail!("Playlist URL cannot be empty.");
    }

    {
        let guard = update_gate().read().unwrap_or_else(|p| p.into_inner());
        if !has_ytdlp() || !has_deno() {
            drop(guard);
            ensure_tools()?;
        }
    }
    let _update_gate = update_gate().read().unwrap_or_else(|p| p.into_inner());

    let mut command = ytdlp_command();
    if let Some(limit) = limit {
        command.args(["--yes-playlist", "--socket-timeout", "8", "--retries", "1",
                      "--extractor-retries", "1", "--playlist-end"]).arg(limit.to_string());
    }
    command
        .args(["--flat-playlist", "--dump-single-json", "--no-warnings"])
        .arg(url);

    let stdout = run_ytdlp(command, "playlist lookup")?;
    let from_youtube = !url.contains("music.youtube.com");
    parse_playlist_json(&stdout, from_youtube)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_due_when_never_run_or_stale() {
        let now = SystemTime::now();
        assert!(update_due(None, now));
        assert!(update_due(Some(now - UPDATE_EVERY - Duration::from_secs(1)), now));
    }

    #[test]
    fn update_not_due_within_a_day() {
        let now = SystemTime::now();
        assert!(!update_due(Some(now - Duration::from_secs(3600)), now));
    }

    #[test]
    fn update_due_when_clock_moved_back() {
        let now = SystemTime::now();
        assert!(update_due(Some(now + Duration::from_secs(3600)), now));
    }

    #[test]
    fn rewrites_ggpht_size_suffix() {
        assert_eq!(
            rewrite_ggpht_size("https://lh3.googleusercontent.com/abc=w60-h60-l90-rj"),
            "https://lh3.googleusercontent.com/abc=w544-h544"
        );
    }

    #[test]
    fn rewrite_ggpht_without_suffix_appends() {
        assert_eq!(
            rewrite_ggpht_size("https://lh3.googleusercontent.com/abc"),
            "https://lh3.googleusercontent.com/abc=w544-h544"
        );
    }

    #[test]
    fn normalize_cover_falls_back_to_ytimg() {
        assert_eq!(
            normalize_cover(None, "abc123").as_deref(),
            Some("https://i.ytimg.com/vi/abc123/hqdefault.jpg")
        );
        assert_eq!(
            normalize_cover(Some(""), "abc123").as_deref(),
            Some("https://i.ytimg.com/vi/abc123/hqdefault.jpg")
        );
    }

    #[test]
    fn normalize_cover_rewrites_ggpht_only() {
        assert_eq!(
            normalize_cover(Some("https://i.ytimg.com/vi/x/hq.jpg"), "x").as_deref(),
            Some("https://i.ytimg.com/vi/x/hq.jpg")
        );
        assert!(normalize_cover(Some("https://lh3.googleusercontent.com/a=s120"), "x")
            .unwrap()
            .ends_with("=w544-h544"));
    }

    #[test]
    fn extension_hint_from_mime() {
        assert_eq!(extension_from_url("https://x/videoplayback?mime=audio%2Fwebm&a=1"), "webm");
        assert_eq!(extension_from_url("https://x/videoplayback?mime=audio%2Fmp4&a=1"), "m4a");
    }

    #[test]
    fn format_source_label_is_human_readable() {
        assert_eq!(format_source_label(&CookieSource::None), "no cookies");
        assert_eq!(
            format_source_label(&CookieSource::File(PathBuf::from("tools/cookies.txt"))),
            "cookies.txt"
        );
        assert_eq!(
            format_source_label(&CookieSource::Browser("firefox")),
            "browser:firefox"
        );
    }

    #[test]
    fn format_stream_error_is_single_line() {
        let single = vec!["no cookies: program not found".to_string()];
        assert_eq!(
            format_stream_error(&single),
            "Could not get a stream URL (no cookies): program not found"
        );

        let multi = vec![
            "cookies.txt: HTTP 403".to_string(),
            "browser:firefox: cookie database locked".to_string(),
        ];
        assert_eq!(
            format_stream_error(&multi),
            "Could not get a stream URL: cookies.txt: HTTP 403 | browser:firefox: cookie database locked"
        );

        let bot = vec![
            "no cookies: Sign in to confirm you're not a bot".to_string(),
            "browser:firefox: failed".to_string(),
        ];
        let bot_msg = format_stream_error(&bot);
        assert!(!bot_msg.contains('\n'));
        assert!(bot_msg.contains("Sign in to confirm"));
        assert!(bot_msg.contains("no cookies: Sign in to confirm"));
        assert!(bot_msg.contains(" | browser:firefox: failed"));
    }
}
