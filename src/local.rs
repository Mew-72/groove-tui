//! Pure-Rust local audio folder scanner using Symphonia for metadata and duration.

use std::collections::HashSet;
use std::fs::File;
use std::path::{Path, PathBuf};

use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::{MetadataOptions, MetadataRevision, StandardTagKey};
use symphonia::core::probe::Hint;

use crate::types::{Track, LOCAL_ID_PREFIX};

/// Supported lowercase audio file extensions.
pub const SUPPORTED_EXTENSIONS: &[&str] =
    &["mp3", "m4a", "flac", "wav", "ogg", "aac", "alac", "aiff", "aif", "caf"];

/// Maximum directory recursion depth when scanning local folders.
const MAX_SCAN_DEPTH: usize = 8;

/// Returns `true` if `path` has a supported audio file extension (case-insensitive).
pub fn is_supported_audio(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    let lower = ext.to_ascii_lowercase();
    SUPPORTED_EXTENSIONS.contains(&lower.as_str())
}

/// Cleans a user-entered folder path: trims whitespace, strips matching surrounding quotes,
/// and expands a leading `~`, `~/`, or `~\` using `HOME` / `USERPROFILE`.
pub fn normalize_folder_path(raw: &str) -> String {
    let mut s = raw.trim();
    if s.len() >= 2 {
        let bytes = s.as_bytes();
        let quoted = (bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\'');
        if quoted {
            s = s[1..s.len() - 1].trim();
        }
    }

    if s == "~" || s.starts_with("~/") || s.starts_with("~\\") {
        if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
            if s == "~" {
                return home;
            }
            let base = home.trim_end_matches(['/', '\\']);
            return format!("{base}{}", &s[1..]);
        }
    }

    s.to_string()
}

/// Strips common leading track-number prefixes like `"01 - "`, `"01. "`, or `"01_"`
/// when followed by additional text.
fn strip_track_number_prefix(stem: &str) -> &str {
    let digits_len = stem.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits_len == 0 || digits_len > 3 {
        return stem;
    }
    let after = &stem[digits_len..];
    for sep in [" - ", ". ", "_"] {
        if let Some(rest) = after.strip_prefix(sep) {
            let rest = rest.trim();
            if !rest.is_empty() {
                return rest;
            }
        }
    }
    stem
}

/// Derives fallback `(artist, title)` metadata from a file path.
///
/// - Falls back to `"Unknown Title"` if no file stem exists.
/// - Strips leading track number prefixes such as `"01 - "`, `"01. "`, `"01_"` when more text follows.
/// - Splits once on `" - "` into `(artist, title)` when both sides are non-empty.
/// - Otherwise returns `(parent_folder_name_or_local_file, stem)`.
pub fn parse_filename_meta(path: &Path) -> (String, String) {
    let raw_stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Unknown Title");

    let stem = strip_track_number_prefix(raw_stem);

    if let Some((artist, title)) = stem.split_once(" - ") {
        let artist = artist.trim();
        let title = title.trim();
        if !artist.is_empty() && !title.is_empty() {
            return (artist.to_string(), title.to_string());
        }
    }

    let parent = path
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Local File");

    (parent.to_string(), stem.to_string())
}

/// Reads `(title, artist, duration_secs)` from an audio file header via Symphonia,
/// falling back to [`parse_filename_meta`] for missing or blank title/artist tags.
pub fn read_audio_meta(path: &Path) -> (String, String, Option<u32>) {
    let (fallback_artist, fallback_title) = parse_filename_meta(path);
    let mut title: Option<String> = None;
    let mut artist: Option<String> = None;
    let mut album_artist: Option<String> = None;
    let mut duration_secs: Option<u32> = None;

    if let Ok(file) = File::open(path) {
        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(&ext.to_ascii_lowercase());
        }
        if let Ok(mut probed) = symphonia::default::get_probe().format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        ) {
            if let Some(track) = probed.format.default_track() {
                let params = &track.codec_params;
                if let (Some(tb), Some(n_frames)) = (params.time_base, params.n_frames) {
                    let t = tb.calc_time(n_frames);
                    let secs = t.seconds as f64 + t.frac;
                    if secs.is_finite() && secs >= 0.0 {
                        duration_secs = Some(secs.round() as u32);
                    }
                }
            }

            let mut apply_rev = |rev: &MetadataRevision| {
                for tag in rev.tags() {
                    let val = tag.value.to_string();
                    let val = val.trim();
                    if val.is_empty() {
                        continue;
                    }
                    match tag.std_key {
                        Some(StandardTagKey::TrackTitle) => {
                            if title.is_none() {
                                title = Some(val.to_string());
                            }
                        }
                        Some(StandardTagKey::Artist) => {
                            if artist.is_none() {
                                artist = Some(val.to_string());
                            }
                        }
                        Some(StandardTagKey::AlbumArtist) => {
                            if album_artist.is_none() {
                                album_artist = Some(val.to_string());
                            }
                        }
                        _ => {}
                    }
                }
            };

            if let Some(mut meta) = probed.metadata.get() {
                if let Some(rev) = meta.skip_to_latest() {
                    apply_rev(rev);
                }
            }
            {
                let mut meta = probed.format.metadata();
                if let Some(rev) = meta.skip_to_latest() {
                    apply_rev(rev);
                }
            }
        }
    }

    let final_title = title.unwrap_or(fallback_title);
    let final_artist = artist.or(album_artist).unwrap_or(fallback_artist);
    (final_title, final_artist, duration_secs)
}

/// Recursively scans `folders` for supported audio files (up to depth 8, skipping symlinks
/// and unreadable entries), deduplicates by track id (preserving first), and sorts
/// case-insensitively by `(artists, title, id)`.
pub fn scan_folders(folders: &[String]) -> Vec<Track> {
    let mut seen = HashSet::new();
    let mut tracks = Vec::new();

    for raw in folders {
        let normalized = normalize_folder_path(raw);
        if normalized.is_empty() {
            continue;
        }
        let root = PathBuf::from(&normalized);
        if !root.is_dir() {
            continue;
        }
        walk_dir(&root, 0, &mut seen, &mut tracks);
    }

    tracks.sort_by(|a, b| {
        a.artists
            .to_lowercase()
            .cmp(&b.artists.to_lowercase())
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            .then_with(|| a.id.to_lowercase().cmp(&b.id.to_lowercase()))
    });

    tracks
}

fn walk_dir(dir: &Path, depth: usize, seen: &mut HashSet<String>, tracks: &mut Vec<Track>) {
    if depth > MAX_SCAN_DEPTH {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        let path = entry.path();
        if ft.is_dir() {
            walk_dir(&path, depth + 1, seen, tracks);
        } else if ft.is_file() && is_supported_audio(&path) {
            let resolved = std::fs::canonicalize(&path).unwrap_or(path);
            let path_str = resolved.to_string_lossy().into_owned();
            let id = format!("{LOCAL_ID_PREFIX}{path_str}");
            if !seen.insert(id) {
                continue;
            }
            let (title, artists, duration_secs) = read_audio_meta(&resolved);
            tracks.push(Track::local(&path_str, title, artists, duration_secs));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(tag: &str) -> Self {
            static N: AtomicU64 = AtomicU64::new(0);
            let n = N.fetch_add(1, Ordering::Relaxed);
            let ts = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            let dir = std::env::temp_dir().join(format!(
                "groove-local-test-{tag}-{}-{ts}-{n}",
                std::process::id()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn is_supported_audio_checks_extensions_case_insensitively() {
        for ext in SUPPORTED_EXTENSIONS {
            assert!(is_supported_audio(Path::new(&format!("song.{ext}"))));
            assert!(is_supported_audio(Path::new(&format!("song.{}", ext.to_ascii_uppercase()))));
        }
        assert!(!is_supported_audio(Path::new("notes.txt")));
        assert!(!is_supported_audio(Path::new("cover.jpg")));
        assert!(!is_supported_audio(Path::new("README")));
    }

    #[test]
    fn normalize_folder_path_trims_and_unquotes() {
        assert_eq!(normalize_folder_path("  /music/library  "), "/music/library");
        assert_eq!(normalize_folder_path("\"/music/my library\""), "/music/my library");
        assert_eq!(normalize_folder_path("  '/music/rock'  "), "/music/rock");
        assert_eq!(normalize_folder_path("/plain/path"), "/plain/path");
        assert_eq!(normalize_folder_path("\"/unmatched"), "\"/unmatched");
    }

    #[test]
    fn parse_filename_meta_handles_common_patterns() {
        assert_eq!(
            parse_filename_meta(Path::new("/music/Artist - Title.mp3")),
            ("Artist".to_string(), "Title".to_string())
        );
        assert_eq!(
            parse_filename_meta(Path::new("/music/Album/01 - Song.flac")),
            ("Album".to_string(), "Song".to_string())
        );
        assert_eq!(
            parse_filename_meta(Path::new("/music/Album/02. Artist - Track.m4a")),
            ("Artist".to_string(), "Track".to_string())
        );
        assert_eq!(
            parse_filename_meta(Path::new("/music/Album/03_Plain.ogg")),
            ("Album".to_string(), "Plain".to_string())
        );
        assert_eq!(
            parse_filename_meta(Path::new("/music/My Album/Untitled.wav")),
            ("My Album".to_string(), "Untitled".to_string())
        );
        assert_eq!(
            parse_filename_meta(Path::new("Lone.mp3")),
            ("Local File".to_string(), "Lone".to_string())
        );
    }

    #[test]
    fn scan_folders_recurses_filters_dedupes_and_sorts() {
        let dir = TempDir::new("scan");
        let sub = dir.0.join("nested");
        std::fs::create_dir_all(&sub).unwrap();

        let file_a = dir.0.join("Zeta - Alpha.mp3");
        let file_b = sub.join("Beta - Gamma.flac");
        let file_c = sub.join("01 - Delta.wav");
        let ignored_txt = dir.0.join("notes.txt");
        let ignored_jpg = sub.join("cover.jpg");

        std::fs::write(&file_a, b"not real audio").unwrap();
        std::fs::write(&file_b, b"not real audio").unwrap();
        std::fs::write(&file_c, b"not real audio").unwrap();
        std::fs::write(&ignored_txt, b"ignore me").unwrap();
        std::fs::write(&ignored_jpg, b"ignore me").unwrap();

        let missing = dir.0.join("does-not-exist");
        let tracks = scan_folders(&[
            dir.0.to_string_lossy().into_owned(),
            sub.to_string_lossy().into_owned(), // overlaps with root -> must dedupe
            missing.to_string_lossy().into_owned(),
        ]);

        assert_eq!(tracks.len(), 3);
        assert!(tracks.iter().all(|t| t.is_local() && !t.from_youtube && t.cover_url.is_none()));
        // Expected case-insensitive sort by (artists, title, id):
        // ("Beta", "Gamma"), ("nested", "Delta"), ("Zeta", "Alpha")
        let summary: Vec<(&str, &str)> =
            tracks.iter().map(|t| (t.artists.as_str(), t.title.as_str())).collect();
        assert_eq!(
            summary,
            vec![("Beta", "Gamma"), ("nested", "Delta"), ("Zeta", "Alpha")]
        );
    }
}
