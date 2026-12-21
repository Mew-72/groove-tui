//! LRCLIB lyrics lookup plus the pure title-cleaning and match-picking logic (unit tested).

use serde::Deserialize;

use crate::types::{LyricsPayload, Track};

const USER_AGENT: &str = "Groove/0.1 (desktop music player)";
const TIMEOUT_SECS: u64 = 6;

/// A YouTube title/channel cleaned into (track_name, artist_name) for LRCLIB.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanedQuery {
    pub track_name: String,
    pub artist_name: String,
}

/// Suffix / tag noise stripped from YouTube titles before searching lyrics.
const NOISE_PATTERNS: &[&str] = &[
    "(official audio)",
    "[official audio]",
    "(official video)",
    "[official video]",
    "(official music video)",
    "[official music video]",
    "(official lyric video)",
    "[official lyric video]",
    "(lyric video)",
    "[lyric video]",
    "(lyrics)",
    "[lyrics]",
    "(audio)",
    "[audio]",
    "(visualizer)",
    "[visualizer]",
    "(video)",
    "(4k remastered)",
    "(remastered)",
    "(hd)",
];

/// Bracketed groups that never belong in a lyrics query, matched on the lower-cased inside:
/// film credits (`(From "Happy New Year")`), guest credits and video tags. A group is dropped
/// when it STARTS with one of [`GROUP_STARTS`] or CONTAINS one of [`GROUP_HAS`].
const GROUP_STARTS: &[&str] = &["from ", "feat", "ft.", "ft ", "with ", "prod"];
const GROUP_HAS: &[&str] = &["official", "lyric", "audio", "video", "visualizer", "remaster", "4k", "full song"];

/// Drops every `(...)` / `[...]` group that is noise. Unbalanced brackets are left alone.
fn drop_noisy_groups(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < chars.len() {
        let close = match chars[i] {
            '(' => Some(')'),
            '[' => Some(']'),
            _ => None,
        };
        if let Some(close) = close {
            if let Some(rel) = chars[i + 1..].iter().position(|&c| c == close) {
                let inner: String = chars[i + 1..i + 1 + rel].iter().collect();
                let lower = inner.trim().to_lowercase();
                let noisy = GROUP_STARTS.iter().any(|p| lower.starts_with(p))
                    || GROUP_HAS.iter().any(|p| lower.contains(p));
                if noisy {
                    out.push(' ');
                    i += rel + 2;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// The lead artist of a credit line like "Aditya Rikhari, Ravator" or "A & B": LRCLIB indexes
/// the first name (or a "; "-joined list), so the whole line rarely matches.
pub fn first_artist(artists: &str) -> String {
    artists
        .split(|c| c == ',' || c == ';' || c == '&')
        .next()
        .unwrap_or("")
        .trim()
        .to_string()
}

/// Removes bracketed noise, feat tails and extra whitespace from a title fragment.
fn strip_noise(input: &str) -> String {
    let mut text = drop_noisy_groups(input);

    // "Title - From \"Film\"" style suffixes.
    if let Some(pos) = text.to_lowercase().find(" - from ") {
        text.truncate(pos);
    }

    // Repeatedly strip known bracketed tags (case-insensitive).
    loop {
        let lower = text.to_lowercase();
        let mut cut: Option<(usize, usize)> = None;
        for pat in NOISE_PATTERNS {
            if let Some(pos) = lower.find(pat) {
                cut = Some((pos, pos + pat.len()));
                break;
            }
        }
        match cut {
            Some((start, end)) => {
                text.replace_range(start..end, " ");
            }
            None => break,
        }
    }

    // Strip "ft." / "feat." tails (and anything after them).
    let lower = text.to_lowercase();
    for marker in [" ft.", " ft ", " feat.", " feat ", " featuring "] {
        if let Some(pos) = lower.find(marker) {
            text.truncate(pos);
            break;
        }
    }

    // Drop any remaining empty bracket pairs and collapse whitespace.
    text = text.replace("()", " ").replace("[]", " ");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Cleans a track into an LRCLIB query. For YouTube tracks the title is parsed as
/// "Artist - Title"; non-YouTube (YouTube Music) tracks already carry clean fields.
pub fn clean_query(track: &Track) -> CleanedQuery {
    if !track.from_youtube {
        return CleanedQuery {
            track_name: strip_noise(&track.title),
            artist_name: first_artist(&track.artists),
        };
    }

    // Channel: drop a " - Topic" suffix.
    let channel = track
        .artists
        .trim()
        .strip_suffix(" - Topic")
        .unwrap_or(track.artists.trim())
        .to_string();

    // Title: try "Artist - Title".
    let cleaned_title = strip_noise(&track.title);
    if let Some((left, right)) = cleaned_title.split_once(" - ") {
        let artist = left.trim();
        let title = right.trim();
        if !artist.is_empty() && !title.is_empty() {
            return CleanedQuery {
                track_name: title.to_string(),
                artist_name: artist.to_string(),
            };
        }
    }

    CleanedQuery {
        track_name: cleaned_title,
        artist_name: channel,
    }
}

/// One LRCLIB record (from /api/get or /api/search). LRCLIB returns camelCase JSON
/// (trackName, artistName, plainLyrics, syncedLyrics, duration as a float), so the
/// struct is renamed accordingly — without this every field deserializes to None.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LrclibRecord {
    #[serde(default)]
    pub track_name: Option<String>,
    #[serde(default)]
    pub artist_name: Option<String>,
    #[serde(default)]
    pub duration: Option<f64>,
    #[serde(default)]
    pub plain_lyrics: Option<String>,
    #[serde(default)]
    pub synced_lyrics: Option<String>,
}

/// Picks the best search record for a target duration: within +/-4 s, preferring synced
/// lyrics, then the closest duration. Pure so it can be tested.
pub fn pick_best<'a>(
    records: &'a [LrclibRecord],
    target_duration: Option<u32>,
) -> Option<&'a LrclibRecord> {
    let has_lyrics = |r: &LrclibRecord| {
        r.synced_lyrics.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false)
            || r.plain_lyrics.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false)
    };

    let candidates: Vec<&LrclibRecord> = match target_duration {
        Some(target) => records
            .iter()
            .filter(|r| has_lyrics(r))
            .filter(|r| match r.duration {
                Some(d) => (d - target as f64).abs() <= 6.0,
                None => true,
            })
            .collect(),
        None => records.iter().filter(|r| has_lyrics(r)).collect(),
    };

    candidates.into_iter().min_by(|a, b| {
        // Prefer synced lyrics.
        let synced = |r: &LrclibRecord| {
            r.synced_lyrics.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false)
        };
        let a_synced = synced(a);
        let b_synced = synced(b);
        if a_synced != b_synced {
            // true should sort first -> reverse boolean order.
            return b_synced.cmp(&a_synced);
        }
        // Then closest duration to target.
        let dist = |r: &LrclibRecord| match (r.duration, target_duration) {
            (Some(d), Some(t)) => (d - t as f64).abs(),
            _ => f64::MAX,
        };
        dist(a).partial_cmp(&dist(b)).unwrap_or(std::cmp::Ordering::Equal)
    })
}

/// Builds a [`LyricsPayload`] from a chosen record, or None if it carries no lyrics.
fn record_to_payload(record: &LrclibRecord) -> Option<LyricsPayload> {
    let synced = record.synced_lyrics.as_deref().filter(|s| !s.trim().is_empty());
    let plain = record.plain_lyrics.as_deref().filter(|s| !s.trim().is_empty());
    if synced.is_none() && plain.is_none() {
        return None;
    }
    Some(LyricsPayload {
        synced_lrc: synced.map(|s| s.to_string()),
        plain: plain.map(|s| s.to_string()),
        source: Some("LRCLIB".to_string()),
    })
}

/// Fetches lyrics for a track: LRCLIB first (synced source), then a RustyPipe plain-lyrics
/// fallback from YouTube Music when LRCLIB has nothing. Network errors and "no match" both
/// return None rather than failing the whole command.
pub fn fetch_lyrics(track: &Track) -> LyricsPayload_Option {
    if let Some(payload) = fetch_lrclib(track) {
        return Some(payload);
    }
    if track.is_local() {
        return None;
    }
    // LRCLIB found nothing: fall back to YouTube Music plain lyrics.
    crate::ytdlp::fetch_plain_lyrics(&track.id)
}

/// LRCLIB lookup: try /api/get first, fall back to /api/search. Returns None on any network
/// error or no match. Keeps the 6 s timeout.
fn fetch_lrclib(track: &Track) -> LyricsPayload_Option {
    let query = clean_query(track);
    let client = match reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(std::time::Duration::from_secs(TIMEOUT_SECS))
        .build()
    {
        Ok(c) => c,
        Err(_) => return None,
    };

    // 1. /api/get with exact track+artist+duration.
    if let Some(duration) = track.duration_secs {
        let url = format!(
            "https://lrclib.net/api/get?track_name={}&artist_name={}&duration={}",
            urlencode(&query.track_name),
            urlencode(&query.artist_name),
            duration
        );
        if let Ok(resp) = client.get(&url).send() {
            if resp.status().is_success() {
                if let Ok(record) = resp.json::<LrclibRecord>() {
                    if let Some(payload) = record_to_payload(&record) {
                        return Some(payload);
                    }
                }
            }
        }
    }

    // 2. /api/search: exact fields, then progressively broader (title only, "title artist", title
    // alone). LRCLIB often lists a different artist spelling or a joined list, so the later
    // attempts are what find songs the first one misses; pick_best's duration window keeps
    // them honest.
    let search_urls = [
        format!(
            "https://lrclib.net/api/search?track_name={}&artist_name={}",
            urlencode(&query.track_name),
            urlencode(&query.artist_name)
        ),
        format!("https://lrclib.net/api/search?track_name={}", urlencode(&query.track_name)),
        format!(
            "https://lrclib.net/api/search?q={}",
            urlencode(&format!("{} {}", query.track_name, query.artist_name))
        ),
        format!("https://lrclib.net/api/search?q={}", urlencode(&query.track_name)),
    ];

    for url in search_urls {
        if let Ok(resp) = client.get(&url).send() {
            if resp.status().is_success() {
                if let Ok(records) = resp.json::<Vec<LrclibRecord>>() {
                    if let Some(best) = pick_best(&records, track.duration_secs) {
                        if let Some(payload) = record_to_payload(best) {
                            return Some(payload);
                        }
                    }
                }
            }
        }
    }

    None
}

/// Alias so the return type reads clearly at call sites.
#[allow(non_camel_case_types)]
pub type LyricsPayload_Option = Option<LyricsPayload>;

/// Minimal percent-encoding for query values (encodes everything that is not unreserved).
fn urlencode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 3);
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn yt(title: &str, channel: &str, dur: u32) -> Track {
        Track {
            id: "x".into(),
            title: title.into(),
            artists: channel.into(),
            duration_secs: Some(dur),
            cover_url: None,
            from_youtube: true,
        }
    }

    #[test]
    fn splits_artist_title_and_strips_official_audio() {
        let t = yt("Sam Hunt - Sinning With You (Official Audio)", "SamHuntVEVO", 197);
        let q = clean_query(&t);
        assert_eq!(q.artist_name, "Sam Hunt");
        assert_eq!(q.track_name, "Sinning With You");
    }

    #[test]
    fn drops_film_credit_and_uses_the_lead_artist() {
        let t = Track {
            id: "m".into(),
            title: "Manwa Laage (From \"Happy New Year\")".into(),
            artists: "Shreya Ghoshal, Arijit Singh".into(),
            duration_secs: Some(269),
            cover_url: None,
            from_youtube: false,
        };
        let q = clean_query(&t);
        assert_eq!(q.track_name, "Manwa Laage");
        assert_eq!(q.artist_name, "Shreya Ghoshal");
    }

    #[test]
    fn keeps_meaningful_brackets_and_drops_noisy_ones() {
        assert_eq!(strip_noise("Song (Acoustic)"), "Song (Acoustic)");
        assert_eq!(strip_noise("Song [Official Video] (feat. X)"), "Song");
        assert_eq!(strip_noise("Kesariya - From \"Brahmastra\""), "Kesariya");
        assert_eq!(strip_noise("Odd (unclosed"), "Odd (unclosed");
    }

    #[test]
    fn first_artist_splits_credit_lines() {
        assert_eq!(first_artist("Aditya Rikhari, Ravator"), "Aditya Rikhari");
        assert_eq!(first_artist("A & B"), "A");
        assert_eq!(first_artist("Solo"), "Solo");
    }

    #[test]
    fn strips_lyric_video_tag() {
        let t = yt("Artist - Song Name [Lyric Video]", "chan", 200);
        let q = clean_query(&t);
        assert_eq!(q.track_name, "Song Name");
    }

    #[test]
    fn strips_feat_tail() {
        let t = yt("Justin Bieber - Baby ft. Ludacris", "chan", 214);
        let q = clean_query(&t);
        assert_eq!(q.artist_name, "Justin Bieber");
        assert_eq!(q.track_name, "Baby");
    }

    #[test]
    fn strips_topic_from_channel_when_no_dash() {
        let t = yt("Low Orbit", "Mara Vell - Topic", 214);
        let q = clean_query(&t);
        assert_eq!(q.artist_name, "Mara Vell");
        assert_eq!(q.track_name, "Low Orbit");
    }

    #[test]
    fn music_track_passes_fields_through() {
        let t = Track {
            id: "y".into(),
            title: "Velvet Static".into(),
            artists: "Neon Harbor".into(),
            duration_secs: Some(198),
            cover_url: None,
            from_youtube: false,
        };
        let q = clean_query(&t);
        assert_eq!(q.artist_name, "Neon Harbor");
        assert_eq!(q.track_name, "Velvet Static");
    }

    fn rec(dur: f64, synced: bool, plain: bool) -> LrclibRecord {
        LrclibRecord {
            track_name: Some("t".into()),
            artist_name: Some("a".into()),
            duration: Some(dur),
            plain_lyrics: plain.then(|| "plain".to_string()),
            synced_lyrics: synced.then(|| "[00:01.00]line".to_string()),
        }
    }

    #[test]
    fn pick_best_prefers_synced_within_tolerance() {
        let records = vec![rec(200.0, false, true), rec(201.0, true, true)];
        let best = pick_best(&records, Some(200)).unwrap();
        assert!(best.synced_lyrics.is_some());
        assert_eq!(best.duration, Some(201.0));
    }

    #[test]
    fn pick_best_rejects_out_of_tolerance() {
        let records = vec![rec(210.0, true, true)];
        assert!(pick_best(&records, Some(200)).is_none());
    }

    #[test]
    fn pick_best_picks_closest_duration_when_no_synced() {
        let records = vec![rec(203.0, false, true), rec(200.5, false, true)];
        let best = pick_best(&records, Some(200)).unwrap();
        assert_eq!(best.duration, Some(200.5));
    }

    #[test]
    fn pick_best_skips_empty_records() {
        let records = vec![rec(200.0, false, false)];
        assert!(pick_best(&records, Some(200)).is_none());
    }

    #[test]
    fn urlencode_escapes_spaces_and_punctuation() {
        assert_eq!(urlencode("Sam Hunt"), "Sam%20Hunt");
        assert_eq!(urlencode("a&b"), "a%26b");
    }

    // A real LRCLIB /api/get response body (camelCase). Before the rename fix every field
    // deserialized to None and no payload was ever produced.
    const LRCLIB_GET_JSON: &str = r#"{
        "id": 3396226,
        "trackName": "Sinning With You",
        "artistName": "Sam Hunt",
        "albumName": "Southside",
        "duration": 197.0,
        "instrumental": false,
        "plainLyrics": "I know all about those other lovers\nComing back around",
        "syncedLyrics": "[00:18.50] I know all about those other lovers\n[00:22.10] Coming back around"
    }"#;

    const LRCLIB_SEARCH_JSON: &str = r#"[
        {
            "id": 1,
            "trackName": "Believer",
            "artistName": "Imagine Dragons",
            "albumName": "Evolve",
            "duration": 204.0,
            "instrumental": false,
            "plainLyrics": "First things first",
            "syncedLyrics": "[00:00.00] First things first"
        },
        {
            "id": 2,
            "trackName": "Believer (sped up)",
            "artistName": "Imagine Dragons",
            "albumName": null,
            "duration": 150.0,
            "instrumental": false,
            "plainLyrics": null,
            "syncedLyrics": null
        }
    ]"#;

    #[test]
    fn deserializes_lrclib_get_camelcase_into_payload() {
        let record: LrclibRecord = serde_json::from_str(LRCLIB_GET_JSON).unwrap();
        assert_eq!(record.track_name.as_deref(), Some("Sinning With You"));
        assert_eq!(record.artist_name.as_deref(), Some("Sam Hunt"));
        assert_eq!(record.duration, Some(197.0));
        assert!(record.synced_lyrics.as_deref().unwrap().starts_with("[00:18.50]"));
        let payload = record_to_payload(&record).expect("a payload");
        assert!(payload.synced_lrc.is_some());
        assert!(payload.plain.is_some());
        assert_eq!(payload.source.as_deref(), Some("LRCLIB"));
    }

    #[test]
    fn deserializes_lrclib_search_array_and_picks_best() {
        let records: Vec<LrclibRecord> = serde_json::from_str(LRCLIB_SEARCH_JSON).unwrap();
        assert_eq!(records.len(), 2);
        // The second record has no lyrics; pick_best must choose the first (synced, in tolerance).
        let best = pick_best(&records, Some(204)).expect("a match");
        assert_eq!(best.track_name.as_deref(), Some("Believer"));
        let payload = record_to_payload(best).expect("a payload");
        assert!(payload.synced_lrc.is_some());
    }
}
