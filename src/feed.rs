//! Home feed data from public YouTube Music endpoints (RustyPipe, no login): top-songs
//! charts, new album releases, song radios and album track lists.
//!
//! Every fetch is cached in memory for [`FEED_TTL`] per argument set. When a refresh fails
//! and an older value exists, the stale value is returned instead of the error.
//! The functions block; callers should run them off the UI thread.

use std::collections::HashMap;
use std::future::Future;
use std::hash::Hash;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use rustypipe::client::RustyPipe;
use rustypipe::model::{ArtistId, Thumbnail, TrackItem};
use rustypipe::param::Country;

use crate::errors::{ErrorKind, IpcError};
use crate::types::{FeedAlbum, Track};
use crate::ytdlp::normalize_cover;

/// How long a feed result stays fresh.
pub const FEED_TTL: Duration = Duration::from_secs(30 * 60);
/// Upper bound on one RustyPipe request.
const FETCH_TIMEOUT: Duration = Duration::from_secs(15);
/// Radio length after dropping the seed and duplicates.
pub const RADIO_MAX: usize = 25;
/// Entries kept per cache (radio/album keys are open-ended); the oldest is evicted.
const CACHE_MAX_ENTRIES: usize = 64;
const DEFAULT_COUNTRY: &str = "US";

// ---------------------------------------------------------------------------
// Cache
// ---------------------------------------------------------------------------

/// A small TTL cache that keeps expired values for stale-on-error fallback.
pub struct TtlCache<K, V> {
    entries: HashMap<K, (Instant, V)>,
    ttl: Duration,
    max_entries: usize,
}

impl<K: Eq + Hash + Clone, V: Clone> TtlCache<K, V> {
    pub fn new(ttl: Duration, max_entries: usize) -> Self {
        Self { entries: HashMap::new(), ttl, max_entries: max_entries.max(1) }
    }

    /// The value if it was stored less than `ttl` before `now`.
    pub fn fresh(&self, key: &K, now: Instant) -> Option<V> {
        let (at, value) = self.entries.get(key)?;
        (now.saturating_duration_since(*at) < self.ttl).then(|| value.clone())
    }

    /// The value regardless of age.
    pub fn stale(&self, key: &K) -> Option<V> {
        self.entries.get(key).map(|(_, value)| value.clone())
    }

    pub fn put(&mut self, key: K, value: V, now: Instant) {
        if !self.entries.contains_key(&key) && self.entries.len() >= self.max_entries {
            if let Some(oldest) = self.entries.iter().min_by_key(|(_, (at, _))| *at).map(|(k, _)| k.clone()) {
                self.entries.remove(&oldest);
            }
        }
        self.entries.insert(key, (now, value));
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Returns a fresh cached value, else runs `fetch`. A successful fetch is stored; a failed
/// one falls back to any stale value for `key`, and only errors when there is none.
/// The lock is not held during `fetch`.
pub fn cached<K, V>(
    cache: &Mutex<TtlCache<K, V>>,
    key: K,
    now: impl Fn() -> Instant,
    fetch: impl FnOnce() -> Result<V, IpcError>,
) -> Result<V, IpcError>
where
    K: Eq + Hash + Clone,
    V: Clone,
{
    {
        let guard = cache.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(value) = guard.fresh(&key, now()) {
            return Ok(value);
        }
    }
    match fetch() {
        Ok(value) => {
            let mut guard = cache.lock().unwrap_or_else(|p| p.into_inner());
            guard.put(key, value.clone(), now());
            Ok(value)
        }
        Err(error) => {
            let guard = cache.lock().unwrap_or_else(|p| p.into_inner());
            match guard.stale(&key) {
                Some(value) => {
                    eprintln!("[groove] feed refresh failed, serving stale data: {error}");
                    Ok(value)
                }
                None => Err(error),
            }
        }
    }
}

type TrackCache = Mutex<TtlCache<String, Vec<Track>>>;

fn charts_cache() -> &'static TrackCache {
    static C: OnceLock<TrackCache> = OnceLock::new();
    C.get_or_init(|| Mutex::new(TtlCache::new(FEED_TTL, CACHE_MAX_ENTRIES)))
}

fn radio_cache() -> &'static TrackCache {
    static C: OnceLock<TrackCache> = OnceLock::new();
    C.get_or_init(|| Mutex::new(TtlCache::new(FEED_TTL, CACHE_MAX_ENTRIES)))
}

fn album_cache() -> &'static TrackCache {
    static C: OnceLock<TrackCache> = OnceLock::new();
    C.get_or_init(|| Mutex::new(TtlCache::new(FEED_TTL, CACHE_MAX_ENTRIES)))
}

fn new_releases_cache() -> &'static Mutex<TtlCache<(), Vec<FeedAlbum>>> {
    static C: OnceLock<Mutex<TtlCache<(), Vec<FeedAlbum>>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(TtlCache::new(FEED_TTL, 1)))
}

// ---------------------------------------------------------------------------
// Pure mapping helpers
// ---------------------------------------------------------------------------

/// Largest thumbnail by area, as (url, width, height) tuples.
pub fn largest_url<'a>(thumbs: impl IntoIterator<Item = (&'a str, u32, u32)>) -> Option<&'a str> {
    thumbs
        .into_iter()
        .max_by_key(|(_, w, h)| *w as u64 * *h as u64)
        .map(|(url, _, _)| url)
}

fn thumb_tuples(thumbs: &[Thumbnail]) -> impl Iterator<Item = (&str, u32, u32)> {
    thumbs.iter().map(|t| (t.url.as_str(), t.width, t.height))
}

pub fn join_artists<'a>(names: impl IntoIterator<Item = &'a str>) -> String {
    names.into_iter().filter(|n| !n.trim().is_empty()).collect::<Vec<_>>().join(", ")
}

fn artist_names(artists: &[ArtistId]) -> impl Iterator<Item = &str> {
    artists.iter().map(|a| a.name.as_str())
}

/// Builds a YouTube Music `Track` the same way `ytdlp::search_tracks` does for songs:
/// `from_youtube = false`, cover normalised to 544px (ytimg fallback by video id).
/// `fallback_cover` (e.g. the album cover) is used when the item has no art of its own.
pub fn music_track(
    id: String,
    title: String,
    artists: String,
    duration_secs: Option<u32>,
    cover: Option<&str>,
    fallback_cover: Option<&str>,
) -> Track {
    let cover = cover.filter(|c| !c.trim().is_empty()).or(fallback_cover);
    Track {
        cover_url: normalize_cover(cover, &id),
        id,
        title,
        artists,
        duration_secs,
        from_youtube: false,
    }
}

/// Album art at ~544px (googleusercontent/ggpht size suffix rewritten); None when blank.
/// Albums have no video id, so there is no ytimg fallback.
pub fn album_cover(url: &str) -> Option<String> {
    let url = url.trim();
    if url.is_empty() {
        None
    } else if url.contains("googleusercontent.com") || url.contains("ggpht.com") {
        Some(crate::ytdlp::rewrite_ggpht_size(url))
    } else {
        Some(url.to_owned())
    }
}

fn track_from_item(item: TrackItem, fallback_cover: Option<&str>, fallback_artists: &str) -> Track {
    let cover = largest_url(thumb_tuples(&item.cover)).map(str::to_owned);
    let mut artists = join_artists(artist_names(&item.artists));
    if artists.is_empty() {
        artists = fallback_artists.to_owned();
    }
    music_track(item.id, item.name, artists, item.duration, cover.as_deref(), fallback_cover)
}

/// Removes the seed, empty ids and duplicate ids (first wins), then caps at [`RADIO_MAX`].
pub fn finalize_radio(seed: &str, tracks: Vec<Track>) -> Vec<Track> {
    let mut seen = std::collections::HashSet::new();
    seen.insert(seed.to_owned());
    tracks
        .into_iter()
        .filter(|t| !t.id.is_empty() && seen.insert(t.id.clone()))
        .take(RADIO_MAX)
        .collect()
}

/// Dedupes by id, keeping order (charts and albums occasionally repeat an item).
pub fn dedupe(tracks: Vec<Track>) -> Vec<Track> {
    let mut seen = std::collections::HashSet::new();
    tracks.into_iter().filter(|t| !t.id.is_empty() && seen.insert(t.id.clone())).collect()
}

/// Region code from a locale name: "en-IN" -> "IN", "de_DE.UTF-8" -> "DE", "zh-Hans-CN" -> "CN".
pub fn region_from_locale(locale: &str) -> Option<String> {
    let base = locale.split(['.', '@']).next()?;
    base.split(['-', '_'])
        .skip(1)
        .find(|part| part.len() == 2 && part.chars().all(|c| c.is_ascii_alphabetic()))
        .map(|part| part.to_ascii_uppercase())
}

/// Parses an ISO 3166-1 alpha-2 code into a RustyPipe `Country` (case-insensitive).
pub fn parse_country(code: &str) -> Option<Country> {
    let code = code.trim().to_ascii_uppercase();
    if code.len() != 2 {
        return None;
    }
    serde_json::from_value(serde_json::Value::String(code)).ok()
}

/// Picks the chart country: explicit argument if valid, else the system locale's region,
/// else "US". Returns the upper-case code used as the cache key.
pub fn resolve_country(explicit: Option<&str>, system_locale: Option<&str>) -> String {
    explicit
        .map(|c| c.trim().to_ascii_uppercase())
        .filter(|c| parse_country(c).is_some())
        .or_else(|| system_locale.and_then(region_from_locale).filter(|c| parse_country(c).is_some()))
        .unwrap_or_else(|| DEFAULT_COUNTRY.to_owned())
}

#[cfg(windows)]
fn system_locale() -> Option<String> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultLocaleName(name: *mut u16, len: i32) -> i32;
    }
    let mut buf = [0u16; 85]; // LOCALE_NAME_MAX_LENGTH
    // SAFETY: buf is valid for buf.len() u16s; the call writes at most that many.
    let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    if n <= 1 {
        return None;
    }
    Some(String::from_utf16_lossy(&buf[..(n as usize - 1)]))
}

#[cfg(not(windows))]
fn system_locale() -> Option<String> {
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()))
}

// ---------------------------------------------------------------------------
// Network
// ---------------------------------------------------------------------------

fn rustypipe() -> &'static RustyPipe {
    static RP: OnceLock<RustyPipe> = OnceLock::new();
    // No storage: ytdlp.rs's instance owns the on-disk cache file; feed endpoints need no
    // deobfuscation data, and two writers on one file could clobber each other.
    RP.get_or_init(|| RustyPipe::builder().no_storage().build().unwrap_or_else(|_| RustyPipe::new()))
}

fn to_ipc_error(what: &str, error: rustypipe::error::Error) -> IpcError {
    let message = format!("YouTube Music {what}: {error}");
    match error {
        rustypipe::error::Error::Http(_) => IpcError::with_kind(ErrorKind::Network, message),
        _ => IpcError::new(message),
    }
}

thread_local! {
    static IN_REQUEST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The panic hook runs before catch_unwind. A handled request failure must not
/// shut down the terminal from a background worker.
pub fn handling_request() -> bool {
    IN_REQUEST.get()
}

// RustyPipe 0.11.4 unwraps failed HTTP requests in new_visitor_data.
pub(crate) fn request<T>(run: impl FnOnce() -> T) -> Result<T, IpcError> {
    let previous = IN_REQUEST.replace(true);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));
    IN_REQUEST.set(previous);
    result.map_err(|_| IpcError::with_kind(ErrorKind::Network,
        "YouTube Music unavailable. Check your connection and retry."))
}

#[test]
fn failed_request_returns_error_and_clears_guard() {
    assert!(request(|| panic!("simulated provider failure")).is_err());
    assert!(!handling_request());
    assert_eq!(request(|| 42).unwrap(), 42);
}

/// Keep the reactor alive for pooled HTTP connections across feed requests.
fn block_on<T>(what: &str, fut: impl Future<Output = Result<T, rustypipe::error::Error>>) -> Result<T, IpcError> {
    let rt = crate::ytdlp::runtime();
    request(|| rt.block_on(async {
        match tokio::time::timeout(FETCH_TIMEOUT, fut).await {
            Ok(result) => result.map_err(|e| to_ipc_error(what, e)),
            Err(_) => Err(IpcError::with_kind(ErrorKind::Network, format!("YouTube Music {what}: timed out"))),
        }
    }))?
}

// ---------------------------------------------------------------------------
// Feed endpoints (blocking)
// ---------------------------------------------------------------------------

fn nonempty<T>(name: &str, items: Vec<T>) -> Result<Vec<T>, IpcError> {
    if items.is_empty() {
        Err(IpcError::new(format!("YouTube Music returned no {name}")))
    } else {
        Ok(items)
    }
}

fn chart_tracks(country: Option<Country>) -> Result<Vec<Track>, IpcError> {
    let charts = block_on("charts", rustypipe().query().music_charts(country))?;
    let mut items = charts.top_tracks;
    if items.is_empty() {
        items = charts.trending_tracks;
    }
    if items.is_empty() {
        if let Some(id) = charts.top_playlist_id.or(charts.trending_playlist_id) {
            items = block_on("chart playlist", rustypipe().query().music_playlist(&id))?.tracks.items;
        }
    }
    Ok(dedupe(items.into_iter().map(|t| track_from_item(t, None, "")).collect()))
}

/// Top songs chart for `country` (ISO code; default: system region, else US).
pub fn charts(country: Option<&str>) -> Result<Vec<Track>, IpcError> {
    let code = resolve_country(country, system_locale().as_deref());
    cached(charts_cache(), code.clone(), Instant::now, || {
        let tracks = match chart_tracks(parse_country(&code)) {
            Ok(tracks) if !tracks.is_empty() => tracks,
            _ => chart_tracks(None)?,
        };
        nonempty("charts", tracks)
    })
}

/// New album / single releases.
pub fn new_releases() -> Result<Vec<FeedAlbum>, IpcError> {
    cached(new_releases_cache(), (), Instant::now, || {
        let fetch = || block_on("new releases", rustypipe().query().music_new_albums());
        let albums = match fetch() {
            Err(e) if e.kind == ErrorKind::Network => {
                std::thread::sleep(Duration::from_millis(400));
                fetch()?
            }
            result => result?,
        };
        let mut seen = std::collections::HashSet::new();
        nonempty("new releases", albums
            .into_iter()
            .filter(|a| seen.insert(a.id.clone()))
            .map(|a| {
                let cover = largest_url(thumb_tuples(&a.cover)).and_then(album_cover);
                FeedAlbum { title: a.name, artist: join_artists(artist_names(&a.artists)), cover_url: cover, year: a.year, id: a.id }
            })
            .collect())
    })
}

/// A radio seeded by `track_id`: up to [`RADIO_MAX`] tracks, seed excluded, deduped.
pub fn radio(track_id: &str) -> Result<Vec<Track>, IpcError> {
    let seed = track_id.trim().to_owned();
    if seed.is_empty() {
        return Err(IpcError::with_kind(ErrorKind::Other, "radio: empty track id"));
    }
    cached(radio_cache(), seed.clone(), Instant::now, || {
        let primary = block_on("radio", rustypipe().query().music_radio_track(&seed))
            .map(|page| page.items.into_iter().map(|t| track_from_item(t, None, "")).collect());
        radio_results(&seed, primary, || {
            crate::ytdlp::radio_mix(&seed).map_err(|e| IpcError::new(e.to_string()))
        })
    })
}

fn radio_results(
    seed: &str,
    primary: Result<Vec<Track>, IpcError>,
    fallback: impl FnOnce() -> Result<Vec<Track>, IpcError>,
) -> Result<Vec<Track>, IpcError> {
    let usable = |items| nonempty("radio tracks", finalize_radio(seed, items));
    primary.and_then(usable).or_else(|first| {
        fallback().and_then(usable).map_err(|second| {
            IpcError::new(format!("YouTube Mix failed: {} ({})", second.message, first.message))
        })
    })
}

/// The tracks of an album, in album order.
pub fn album(album_id: &str) -> Result<Vec<Track>, IpcError> {
    let id = album_id.trim().to_owned();
    if id.is_empty() {
        return Err(IpcError::with_kind(ErrorKind::Other, "album: empty album id"));
    }
    cached(album_cache(), id.clone(), Instant::now, || {
        let album = block_on("album", rustypipe().query().music_album(&id))?;
        let cover = largest_url(thumb_tuples(&album.cover)).map(str::to_owned);
        let album_artists = join_artists(artist_names(&album.artists));
        Ok(dedupe(
            album.tracks.into_iter().map(|t| track_from_item(t, cover.as_deref(), &album_artists)).collect(),
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn t(id: &str) -> Track {
        Track { id: id.into(), title: id.into(), artists: "A".into(), duration_secs: Some(1), cover_url: None, from_youtube: false }
    }

    #[test]
    fn ttl_cache_fresh_then_stale() {
        let mut c = TtlCache::new(Duration::from_secs(10), 4);
        let t0 = Instant::now();
        c.put("k".to_string(), 1, t0);
        assert_eq!(c.fresh(&"k".to_string(), t0 + Duration::from_secs(9)), Some(1));
        assert_eq!(c.fresh(&"k".to_string(), t0 + Duration::from_secs(10)), None);
        assert_eq!(c.stale(&"k".to_string()), Some(1));
        assert_eq!(c.fresh(&"x".to_string(), t0), None);
    }

    #[test]
    fn ttl_cache_evicts_oldest() {
        let mut c = TtlCache::new(Duration::from_secs(10), 2);
        let t0 = Instant::now();
        c.put("a", 1, t0);
        c.put("b", 2, t0 + Duration::from_secs(1));
        c.put("c", 3, t0 + Duration::from_secs(2));
        assert_eq!(c.len(), 2);
        assert_eq!(c.stale(&"a"), None);
        assert_eq!(c.stale(&"c"), Some(3));
        // Overwriting an existing key never evicts.
        c.put("b", 4, t0 + Duration::from_secs(3));
        assert_eq!(c.len(), 2);
        assert_eq!(c.stale(&"c"), Some(3));
    }

    #[test]
    fn cached_hits_without_fetching_while_fresh() {
        let cache = Mutex::new(TtlCache::new(Duration::from_secs(60), 4));
        let t0 = Instant::now();
        let calls = Cell::new(0);
        let fetch = || {
            calls.set(calls.get() + 1);
            Ok::<_, IpcError>(vec![t("a")])
        };
        assert_eq!(cached(&cache, "US", || t0, fetch).unwrap().len(), 1);
        let again = cached(&cache, "US", || t0 + Duration::from_secs(30), || panic!("must not fetch"));
        assert_eq!(again.unwrap()[0].id, "a");
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn cached_keys_by_args() {
        let cache = Mutex::new(TtlCache::new(Duration::from_secs(60), 4));
        let t0 = Instant::now();
        cached(&cache, "US", || t0, || Ok(vec![t("us")])).unwrap();
        let gb = cached(&cache, "GB", || t0, || Ok(vec![t("gb")])).unwrap();
        assert_eq!(gb[0].id, "gb");
    }

    #[test]
    fn cached_refetches_after_ttl() {
        let cache = Mutex::new(TtlCache::new(Duration::from_secs(60), 4));
        let t0 = Instant::now();
        cached(&cache, "k", || t0, || Ok(vec![t("old")])).unwrap();
        let v = cached(&cache, "k", || t0 + Duration::from_secs(61), || Ok(vec![t("new")])).unwrap();
        assert_eq!(v[0].id, "new");
    }

    #[test]
    fn cached_serves_stale_on_error() {
        let cache = Mutex::new(TtlCache::new(Duration::from_secs(60), 4));
        let t0 = Instant::now();
        cached(&cache, "k", || t0, || Ok(vec![t("old")])).unwrap();
        let v = cached(&cache, "k", || t0 + Duration::from_secs(3600), || {
            Err(IpcError::with_kind(ErrorKind::Network, "offline"))
        })
        .unwrap();
        assert_eq!(v[0].id, "old");
    }

    #[test]
    fn cached_errors_without_stale_value() {
        let cache: Mutex<TtlCache<&str, Vec<Track>>> = Mutex::new(TtlCache::new(Duration::from_secs(60), 4));
        let err = cached(&cache, "k", Instant::now, || Err(IpcError::with_kind(ErrorKind::Network, "offline")))
            .unwrap_err();
        assert_eq!(err.kind, ErrorKind::Network);
        // Failures are not cached.
        assert!(cache.lock().unwrap().is_empty());
    }

    #[test]
    fn music_track_matches_search_conventions() {
        let tr = music_track(
            "vid1".into(),
            "Song".into(),
            "A, B".into(),
            Some(200),
            Some("https://lh3.googleusercontent.com/x=w60-h60"),
            None,
        );
        assert!(!tr.from_youtube);
        assert_eq!(tr.cover_url.as_deref(), Some("https://lh3.googleusercontent.com/x=w544-h544"));
        assert_eq!(tr.duration_secs, Some(200));
        let no_art = music_track("vid2".into(), "S".into(), "A".into(), None, None, None);
        assert_eq!(no_art.cover_url.as_deref(), Some("https://i.ytimg.com/vi/vid2/hqdefault.jpg"));
        let album_art = music_track("vid3".into(), "S".into(), "A".into(), None, Some(" "), Some("https://lh3.googleusercontent.com/alb=s120"));
        assert_eq!(album_art.cover_url.as_deref(), Some("https://lh3.googleusercontent.com/alb=w544-h544"));
    }

    #[test]
    fn album_cover_rewrites_and_blanks() {
        assert_eq!(album_cover("https://yt3.ggpht.com/a=w120-h120").as_deref(), Some("https://yt3.ggpht.com/a=w544-h544"));
        assert_eq!(album_cover("https://i.ytimg.com/a.jpg").as_deref(), Some("https://i.ytimg.com/a.jpg"));
        assert_eq!(album_cover("  "), None);
    }

    #[test]
    fn largest_url_picks_by_area() {
        let thumbs = [("small", 60, 60), ("big", 544, 544), ("mid", 226, 226)];
        assert_eq!(largest_url(thumbs), Some("big"));
        assert_eq!(largest_url(std::iter::empty()), None);
    }

    #[test]
    fn join_artists_skips_blank() {
        assert_eq!(join_artists(["A", " ", "B"]), "A, B");
        assert_eq!(join_artists(std::iter::empty()), "");
    }

    #[test]
    fn radio_retries_empty_or_failed_pages_only() {
        for page in [Ok(vec![]), Ok(vec![t("seed")]), Err(IpcError::new("offline"))] {
            let result = radio_results("seed", page, || Ok(vec![t("seed"), t("b"), t("b")]));
            assert_eq!(result.unwrap(), vec![t("b")]);
        }
        assert!(radio_results("seed", Ok(vec![]), || Ok(vec![t("seed")])).is_err());
        assert_eq!(radio_results("seed", Ok(vec![t("a")]), || panic!()).unwrap(), vec![t("a")]);
    }

    #[test]
    fn feed_runtime_survives_sequential_requests() {
        let task = block_on("first", async { Ok(tokio::spawn(async { 42 })) }).unwrap();
        assert_eq!(block_on("next", async { Ok(task.await.unwrap()) }).unwrap(), 42);
    }

    #[test]
    fn radio_drops_seed_dedupes_and_caps() {
        let mut input = vec![t("seed"), t("a"), t("b"), t("a"), t("")];
        input.extend((0..40).map(|i| t(&format!("x{i}"))));
        let out = finalize_radio("seed", input);
        assert_eq!(out.len(), RADIO_MAX);
        assert_eq!(out[0].id, "a");
        assert_eq!(out[1].id, "b");
        assert!(out.iter().all(|t| t.id != "seed" && !t.id.is_empty()));
        let ids: std::collections::HashSet<_> = out.iter().map(|t| t.id.clone()).collect();
        assert_eq!(ids.len(), out.len());
    }

    #[test]
    fn dedupe_keeps_first() {
        let out = dedupe(vec![t("a"), t("b"), t("a")]);
        assert_eq!(out.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    }

    #[test]
    fn region_from_locale_variants() {
        assert_eq!(region_from_locale("en-IN").as_deref(), Some("IN"));
        assert_eq!(region_from_locale("de_DE.UTF-8").as_deref(), Some("DE"));
        assert_eq!(region_from_locale("zh-Hans-CN").as_deref(), Some("CN"));
        assert_eq!(region_from_locale("en").as_deref(), None);
        assert_eq!(region_from_locale("C").as_deref(), None);
    }

    #[test]
    fn resolve_country_precedence() {
        assert_eq!(resolve_country(Some("gb"), Some("en-IN")), "GB");
        assert_eq!(resolve_country(Some("zz-bad"), Some("en-IN")), "IN");
        assert_eq!(resolve_country(None, Some("en")), "US");
        assert_eq!(resolve_country(None, None), "US");
        assert!(parse_country("us").is_some());
        assert!(parse_country("USA").is_none());
    }
}
pub mod discovery;
