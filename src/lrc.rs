//! Pure-Rust LRC synced-lyrics parser and lookup helpers.

/// A single parsed line from an LRC document.
#[derive(Clone, Debug, PartialEq)]
pub struct LrcLine {
    pub time_secs: f64,
    pub text: String,
    pub is_gap: bool,
}

/// Minimum silence/break duration (in seconds) that UI renderers treat as an interlude.
pub const INTERLUDE_MIN_SECS: f64 = 4.5;

/// Parses a `[mm:ss]`, `[mm:ss.x]`, `[mm:ss.xx]`, `[mm:ss.xxx]`, or `[mm:ss:xx]` timestamp
/// at the start of `s`. Returns `(seconds, bytes_consumed)`.
fn parse_timestamp(s: &str) -> Option<(f64, usize)> {
    let (secs, consumed) = parse_bracketed_time(s, b'[', b']')?;
    Some((secs, consumed))
}

/// Parses a `<mm:ss...>` inline enhanced word-sync tag at the start of `s`.
fn parse_enhanced_tag(s: &str) -> Option<usize> {
    let (_, consumed) = parse_bracketed_time(s, b'<', b'>')?;
    Some(consumed)
}

/// Parses `<open>mm:ss([.:]frac)?<close>` at the start of `s`.
/// Accepts 1-3 digit minutes, 2 digit seconds, and optional 1-3 digit fractional part.
fn parse_bracketed_time(s: &str, open: u8, close: u8) -> Option<(f64, usize)> {
    let bytes = s.as_bytes();
    if bytes.first().copied() != Some(open) {
        return None;
    }
    let mut i = 1;

    // Minutes: 1..=3 ASCII digits.
    let min_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    let min_len = i - min_start;
    if !(1..=3).contains(&min_len) {
        return None;
    }
    let minutes: u32 = s[min_start..i].parse().ok()?;

    // Colon separator.
    if bytes.get(i).copied() != Some(b':') {
        return None;
    }
    i += 1;

    // Seconds: exactly 2 ASCII digits.
    let sec_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i - sec_start != 2 {
        return None;
    }
    let seconds: u32 = s[sec_start..i].parse().ok()?;

    // Optional fractional seconds: '.' or ':' followed by 1..=3 ASCII digits.
    let mut frac = 0.0;
    if matches!(bytes.get(i).copied(), Some(b'.' | b':')) {
        i += 1;
        let frac_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        let frac_len = i - frac_start;
        if !(1..=3).contains(&frac_len) {
            return None;
        }
        let frac_val: u32 = s[frac_start..i].parse().ok()?;
        let denom = match frac_len {
            1 => 10.0,
            2 => 100.0,
            _ => 1000.0,
        };
        frac = frac_val as f64 / denom;
    }

    if bytes.get(i).copied() != Some(close) {
        return None;
    }
    i += 1;

    Some((minutes as f64 * 60.0 + seconds as f64 + frac, i))
}

/// Removes inline enhanced word-sync tags like `<00:12.34>` from `text`.
fn strip_enhanced_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let bytes = text.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'<' {
            if let Some(consumed) = parse_enhanced_tag(&text[i..]) {
                i += consumed;
                continue;
            }
        }
        let ch = text[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Strips one or more contiguous leading `[mm:ss...]` timestamps from `line`.
fn strip_leading_timestamps(mut line: &str) -> &str {
    loop {
        let trimmed = line.trim_start();
        if let Some((_, consumed)) = parse_timestamp(trimmed) {
            line = &trimmed[consumed..];
        } else {
            return line;
        }
    }
}

/// Collapses runs of whitespace to single spaces and trims both ends.
fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Extracts the `[offset:+/-ms]` metadata tag value in milliseconds (0 if absent/invalid).
pub fn parse_offset_ms(lrc: &str) -> i64 {
    let mut offset = 0i64;
    for raw in lrc.lines() {
        let line = raw.trim_start_matches('\u{feff}').trim();
        let Some(inner) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) else {
            continue;
        };
        let Some((tag, value)) = inner.split_once(':') else {
            continue;
        };
        if tag.trim().eq_ignore_ascii_case("offset") {
            if let Ok(ms) = value.trim().parse::<i64>() {
                offset = ms;
            }
        }
    }
    offset
}

/// Parses synced LRC text into timestamp-sorted [`LrcLine`] entries.
/// Returns an empty `Vec` if no timestamped lines are present.
pub fn parse_lrc(lrc: &str) -> Vec<LrcLine> {
    let mut parsed: Vec<LrcLine> = Vec::new();

    for raw in lrc.lines() {
        let mut rest = raw.trim_start_matches('\u{feff}').trim_start();
        let mut times: Vec<f64> = Vec::new();

        while let Some((secs, consumed)) = parse_timestamp(rest) {
            times.push(secs);
            rest = &rest[consumed..];
            // Stop consuming if there is non-whitespace text before another bracket.
            if !rest.starts_with('[') {
                let trimmed = rest.trim_start();
                if trimmed.starts_with('[') && parse_timestamp(trimmed).is_some() {
                    rest = trimmed;
                } else {
                    break;
                }
            }
        }

        if times.is_empty() {
            continue;
        }

        let text = collapse_whitespace(&strip_enhanced_tags(rest));
        let is_gap = text.is_empty();
        for time_secs in times {
            parsed.push(LrcLine {
                time_secs,
                text: text.clone(),
                is_gap,
            });
        }
    }

    if parsed.is_empty() {
        return Vec::new();
    }

    parsed.sort_by(|a, b| a.time_secs.total_cmp(&b.time_secs));

    let mut result: Vec<LrcLine> = Vec::with_capacity(parsed.len());
    for line in parsed {
        if line.is_gap && result.last().is_some_and(|prev| prev.is_gap) {
            continue;
        }
        result.push(line);
    }
    result
}

/// Returns the index of the last line whose `time_secs <= pos_secs + offset_ms / 1000.0`,
/// or `None` if `lines` is empty or playback is before the first line.
///
/// Per LRC convention, a positive `[offset:+ms]` makes lyrics appear earlier.
pub fn active_index(lines: &[LrcLine], pos_secs: f64, offset_ms: i64) -> Option<usize> {
    if lines.is_empty() {
        return None;
    }
    let adjusted = pos_secs + (offset_ms as f64 / 1000.0);
    let idx = lines.partition_point(|line| line.time_secs <= adjusted);
    idx.checked_sub(1)
}

/// Converts lyrics text to plain display lines: strips timestamps and enhanced `<...>` tags,
/// trims and collapses whitespace, and drops leading/trailing and consecutive blank lines.
pub fn plain_lines(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in text.lines() {
        let line = raw.trim_start_matches('\u{feff}');
        let without_ts = strip_leading_timestamps(line);
        let without_enhanced = strip_enhanced_tags(without_ts);
        let cleaned = collapse_whitespace(&without_enhanced);
        if cleaned.is_empty() {
            if !out.is_empty() && !out.last().unwrap().is_empty() {
                out.push(String::new());
            }
        } else {
            out.push(cleaned);
        }
    }
    while out.last().is_some_and(|l| l.is_empty()) {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn parses_basic_synced_lrc_and_metadata() {
        let input = "\
[ar:Artist]
[ti:Song]
[al:Album]
[au:Author]
[by:Creator]
[length:03:00]
[re:Editor]
[ve:1.0]
[#:comment]
[00:01.5]Line one
[00:10.25]Line two
[01:02.345]Line three
[02:03:50]Line four
[03:04]Line five
";
        let lines = parse_lrc(input);
        assert_eq!(lines.len(), 5);
        assert!(approx(lines[0].time_secs, 1.5));
        assert_eq!(lines[0].text, "Line one");
        assert!(!lines[0].is_gap);
        assert!(approx(lines[1].time_secs, 10.25));
        assert_eq!(lines[1].text, "Line two");
        assert!(approx(lines[2].time_secs, 62.345));
        assert_eq!(lines[2].text, "Line three");
        assert!(approx(lines[3].time_secs, 123.5));
        assert_eq!(lines[3].text, "Line four");
        assert!(approx(lines[4].time_secs, 184.0));
        assert_eq!(lines[4].text, "Line five");
    }

    #[test]
    fn expands_multi_timestamp_lines_and_sorts() {
        let input = "\
[00:12.00][01:40.00]Chorus
[00:30.00]Verse
";
        let lines = parse_lrc(input);
        assert_eq!(lines.len(), 3);
        assert!(approx(lines[0].time_secs, 12.0));
        assert_eq!(lines[0].text, "Chorus");
        assert!(approx(lines[1].time_secs, 30.0));
        assert_eq!(lines[1].text, "Verse");
        assert!(approx(lines[2].time_secs, 100.0));
        assert_eq!(lines[2].text, "Chorus");
    }

    #[test]
    fn parses_offset_and_applies_in_active_index() {
        assert_eq!(parse_offset_ms("[offset:+250]\n[00:10.00]Hi"), 250);
        assert_eq!(parse_offset_ms("[offset:-500]\n[00:10.00]Hi"), -500);
        assert_eq!(parse_offset_ms("[OFFSET: 120 ]"), 120);
        assert_eq!(parse_offset_ms("[ar:Nobody]"), 0);

        let lines = parse_lrc("[00:10.00]First\n[00:20.00]Second");
        assert_eq!(active_index(&lines, 9.9, 0), None);
        assert_eq!(active_index(&lines, 10.0, 0), Some(0));
        assert_eq!(active_index(&lines, 25.0, 0), Some(1));

        // Positive offset makes lines activate earlier.
        assert_eq!(active_index(&lines, 9.8, 250), Some(0));
        assert_eq!(active_index(&lines, 9.7, 250), None);

        // Negative offset makes lines activate later.
        assert_eq!(active_index(&lines, 10.2, -500), None);
        assert_eq!(active_index(&lines, 10.5, -500), Some(0));

        assert_eq!(active_index(&[], 10.0, 0), None);
    }

    #[test]
    fn strips_enhanced_word_sync_tags_and_collapses_whitespace() {
        let input = "[00:05.00]<00:05.00>Hello   <00:05.50>world   <00:06.00>again";
        let lines = parse_lrc(input);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "Hello world again");
    }

    #[test]
    fn empty_stamped_lines_become_deduped_gaps() {
        let input = "\
[00:01.00]Intro
[00:10.00]
[00:15.00]   
[00:20.00]Back
";
        let lines = parse_lrc(input);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].text, "Intro");
        assert!(!lines[0].is_gap);
        assert!(approx(lines[1].time_secs, 10.0));
        assert_eq!(lines[1].text, "");
        assert!(lines[1].is_gap);
        assert_eq!(lines[2].text, "Back");
        assert!(!lines[2].is_gap);
    }

    #[test]
    fn plain_lines_strips_tags_and_normalizes_blanks() {
        let input = "\n\n[00:01.00]  First   <00:01.50>line  \n\n\n[00:05.00][00:06.00]Second line\n\n   \n";
        assert_eq!(
            plain_lines(input),
            vec!["First line", "", "Second line"]
        );
    }

    #[test]
    fn empty_or_non_lrc_input_returns_empty_vec() {
        assert!(parse_lrc("").is_empty());
        assert!(parse_lrc("   \n\n").is_empty());
        assert!(parse_lrc("[ar:Artist]\n[ti:Title]\nJust plain lyrics\nNo timestamps here").is_empty());
    }
}
