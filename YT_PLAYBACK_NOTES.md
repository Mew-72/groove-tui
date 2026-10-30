# Playing YouTube audio from Rust: what we tried, what failed, what we decided

Notes from building the `ytmPlayer` test app (Rust, egui, Symphonia, cpal). The goal: search for a
song, get its audio from YouTube, decode it and play it, without a browser or webview.

Test video used for stream tests: `kffacxfA7G4` (Justin Bieber - Baby ft. Ludacris, confirmed with YouTube's oEmbed endpoint).
Test searches: "sinning with you" (Sam Hunt) and "saaho baby won't you tell me".

Cargo package name is `baby_rustypipe_test` (the folder is `ytmPlayer`).

## TL;DR

- **Search: decided and verified.** RustyPipe searches YouTube Music songs and regular YouTube videos at the same time. Songs are listed first, then YouTube-only results. Each row has artist or channel and duration.
- **Stream URL: decided and now verified.** Use **yt-dlp as a subprocess** (`yt-dlp -g`) with **Deno** next to it. Every pure-Rust route failed. YouTube's "Sign in to confirm you're not a bot" check blocked yt-dlp for a while and then stopped on its own; it can come back, so keep the cookie fallback.
- **The whole pipeline ran end to end in a test, except the speakers.** Search, yt-dlp URL lookup, Rust ranged download, saving the `.m4a`, and Symphonia decoding all worked on "Sinning With You" (Sam Hunt). Result: 3,182,207 bytes downloaded in 0.7 s, decoded to 196.5 s at 44.1 kHz stereo. The URL lookup took 8.0 s that time.
- **Not yet checked:** hearing the audio through the speakers from a YouTube track (the app was not launched), and the bot check coming back.

## Decisions (what the full app should use)

| Area | Decision | Status |
|---|---|---|
| Search | RustyPipe: `music_search_tracks` (YouTube Music songs) plus `search::<VideoItem>` (regular YouTube), run together, songs first, duplicate ids removed | Verified (2 queries) |
| Stream URL | `yt-dlp -g -f "140/bestaudio[ext=m4a]/bestaudio" --no-playlist <watch URL>` as a subprocess, with `tools/` on `PATH` so it finds `deno.exe` | Verified (8.0 s in the last test) |
| Bot check | Try no cookies (or `tools/cookies.txt` if present), then Firefox, Edge, Chrome, Brave browser cookies | Cookie fallback fails on this machine (see below); not needed in the last test |
| Download | `reqwest` ranged GET, 4 MB chunks, size from `Content-Range`, browser User-Agent, YouTube Referer | Verified: 3.0 MB in 0.7 s |
| Decode | Symphonia (`all` features), extension hint `m4a` or `webm` from the URL's `mime=` | Verified on a YouTube `.m4a` (196.5 s) and a local MP3 |
| Output | resample to stereo at the device rate, then cpal (f32, i16, u16 formats) | Resampling verified; speaker output not checked by me |
| Saved copy | After download, the raw bytes are written to `<title>.m4a` (or `.webm`) in the current directory | Verified (file written, 3,182,207 bytes) |
| Not used | RustyPipe for stream URLs, direct Innertube calls | Failed (see below) |

Why the saved copy is `.m4a` and not `.mp3`: YouTube's audio is AAC in an M4A container (or Opus in WebM). Renaming it to `.mp3` would mislabel the file. A real MP3 needs re-encoding (ffmpeg or an encoder crate).

Why there is a decode step: the file from YouTube is compressed. The sound card only accepts raw PCM samples, so something has to decode.

## Architecture of the current app (`src/main.rs`)

```text
search box -> RustyPipe music_search_tracks + search::<VideoItem> (in parallel)
           -> list of Track {id, title, channel/artists, duration, from_youtube}
click      -> yt-dlp -g         -> signed googlevideo URL (audio only, itag 140 = AAC/M4A)
           -> reqwest ranged GET (4 MB chunks) -> Vec<u8> in memory
           -> write <title>.m4a to the current directory (failure does not stop playback)
           -> Symphonia decode  -> Vec<f32> (interleaved PCM)
           -> resample_to_stereo -> cpal output stream
```

| Piece | Function | Notes |
|---|---|---|
| Search | `search_tracks` | Shared multi-thread Tokio runtime and one shared `RustyPipe`. Takes up to 8 songs and 8 videos. If one search fails it shows the other; it errors only when both fail |
| Find tools | `tools_dir`, `ytdlp_command` | Uses `./tools/yt-dlp.exe`, puts `./tools` on the child's `PATH`, hides the console window on Windows |
| URL lookup | `resolve_stream_url`, `cookie_sources`, `run_ytdlp` | Retries with the next cookie source only for bot-check or cookie errors |
| Download | `download_stream` | Stop flag checked between chunks |
| Save | `sanitize_file_name` + `std::fs::write` in `play_track` | Replaces `< > : " / \ | ? *` and control chars, 120 char limit |
| Decode | `decode_audio` | Skips damaged packets |
| Play | `play_pcm`, `render_samples`, `resample_to_stereo` | Stop flag checked while playing |
| UI | `MusicTestApp::update` | Search box, "SONGS · YOUTUBE MUSIC" and "MORE FROM YOUTUBE" sections, Stop button, status line |

Versions used: RustyPipe 0.11.4, yt-dlp 2026.08.19, Deno 2.9.8, eframe/egui 0.31, Symphonia 0.5.5, cpal 0.15, reqwest 0.12 (rustls), Tokio 1.

## Search: what we tried and why we picked RustyPipe

All three searches below were run on the same machine.

| Approach | "sinning with you" result | Verdict |
|---|---|---|
| yt-dlp `ytsearch8:<q>` (plain YouTube) | Official Audio, lyrics, dance clips, covers. Gives channel and duration | Returns videos, not songs. This was the original complaint |
| yt-dlp `https://music.youtube.com/search?q=<q>#songs` | Right song first (`k_fDyXreRNU`, Sam Hunt) | Songs only, but no artist or duration in the flat listing |
| RustyPipe `music_search_tracks` | `Sinning With You, Sam Hunt, 3:17` first, with artists and durations | Best for songs. Needs no cookies |
| RustyPipe `search::<VideoItem>` | Same kind of results as plain `ytsearch` | Used as the "more from YouTube" fallback |

Some songs exist on YouTube but not on YouTube Music (official audio uploads, lyric videos, T-Series uploads), which is why the regular YouTube search is shown too.

Notes:
- RustyPipe's search works even though its stream extraction does not. The deobfuscation problem only affects stream URLs.
- The yt-dlp `#songs` section is built into yt-dlp (`youtube:music:search_url`). Other sections: `albums`, `artists`, `videos`, `community playlists`, `featured playlists`.
- Search is a separate and easier problem than stream URLs. `ytmapi-rs` (what Auricle uses) is another pure-Rust option. I did not test it.
- A screenshot once showed odd results because the box contained a half-typed query (`sinning with yo`). The code was searching exactly what was typed.

## Stream URL: what we tried, in order

### 1. RustyPipe 0.11.4: `player()` plus a plain HTTP GET

RustyPipe returned player data and an audio stream URL. A plain `reqwest` GET with a browser User-Agent returned **403 Forbidden**. The URL contained `c=IOS`, so RustyPipe had used the iOS client.

Along the way there was an ordinary compile error: the closure used `audio_bytes`, which does not exist until the closure returns. Fix: use the closure's own variable (`body`).

### 2. Match the client's User-Agent and use ranged requests

This is what RustyPipe's own downloader crate does: User-Agent from `rustypipe.query().user_agent(player.client_type)` and `Range: bytes=start-end` requests of about 9-10 MB. Still **403**. The change is correct and worth keeping, but it is not the cause.

**Why it fails:** the [yt-dlp PO Token guide](https://github.com/yt-dlp/yt-dlp/wiki/PO-Token-Guide) says the `ios` and `android` clients need a PO token for googlevideo requests, otherwise they get 403. iOS tokens come from "iOSGuard", not web BotGuard, and a token from one platform cannot be used on another. This is my best explanation. I did not prove it directly.

### 3. Try the other RustyPipe clients

| Client | Result |
|---|---|
| Ios | URL returned, download 403 |
| Tv, Android, Mobile, Desktop | `extraction error: deobfuscation error: could not extract sig fn name` / `could not get deobf data` |

RustyPipe extracts signature functions from YouTube's `player.js` with regexes, and they no longer match the current script.

### 4. RustyPipe from git master

Pinned `rustypipe` to commit `c93bafd` (the version string is still 0.11.4). Same results: iOS still 403, other clients still `could not get deobf data`. Reverted to `rustypipe = "0.11.4"`.

`rustypipe-botguard` (a separate binary that generates PO tokens) was **not tried**. It would only matter for the Desktop client, which already fails deobfuscation, and iOS needs a different kind of token.

### 5. Call the Innertube API directly with the `ANDROID_VR` client

Tested outside the project with PowerShell and curl (client version `1.65.10`, from yt-dlp's source).

- Without `visitorData`: `LOGIN_REQUIRED - Sign in to confirm you're not a bot`.
- With `visitorData` (taken from a first response's `responseContext.visitorData`): status OK, 4 audio formats with plain URLs and no signature needed.
- But downloading any of those URLs gave **403**, with ranged or plain requests and with a VR or browser User-Agent.

A comment in [yt-dlp's client table](https://raw.githubusercontent.com/yt-dlp/yt-dlp/master/yt_dlp/extractor/youtube/_base.py) says that since 2026.08.17 all formats from `android_vr` 1.65.10 are 403, and that newer client versions may return only SABR streams.

Also tried with `visitorData`: `TVHTML5` returned "The page needs to be reloaded", `WEB_EMBEDDED_PLAYER` returned "This video is unavailable", and iOS returned URLs that gave 403.

### 6. yt-dlp as a subprocess (the chosen route)

- `yt-dlp -g -f "140/bestaudio[ext=m4a]/bestaudio" --no-playlist kffacxfA7G4` with `tools` on `PATH` printed a googlevideo URL (itag 140, `mime=audio/mp4`).
- A `curl` test of that URL succeeded: ranged request (0 to 1 MB) gave **HTTP 206** with 1,048,576 bytes, and a plain GET gave **HTTP 200**. A Referer header was not needed.
- After a number of lookups, every video (including `kffacxfA7G4`) failed with `Sign in to confirm you're not a bot`, even after waiting a few minutes. My repeated test calls may have caused it, but I did not prove that.
- Later the block was gone: with no cookies, `yt-dlp -g` returned a URL again, and a full pipeline test passed. Nothing was changed to fix it, so I don't know what cleared it (a time-based or IP-reputation block is my guess). Plan for it to return.
- The URL from that later run was bound to an IPv4 address (`ip=103.103.209.146`), and the Rust downloader fetched it without a 403. The earlier URL was IPv6. So `--force-ipv4` was not needed in this run.

yt-dlp needs Deno (a JavaScript runtime) to run YouTube's player scripts. Both are single `.exe` files in `tools/` (yt-dlp about 17 MB, Deno about 94 MB), downloaded from their official GitHub releases. `tools/` is git-ignored.

Cookie sources tried when the bot check appears:

| Source | Result |
|---|---|
| none | bot check |
| Edge | `Could not copy Chrome cookie database` while Edge was running. With Edge closed (3 background `msedge` processes were still alive) it failed with `Failed to decrypt with DPAPI`, like Chrome |
| Chrome | `Failed to decrypt with DPAPI` |
| Brave | `Failed to decrypt with DPAPI` |
| Firefox | not installed |

So browser cookies cannot be read on this machine (Edge, Chrome, Brave). **Not yet tried:** exporting a `cookies.txt` with a browser extension (the app already uses `tools/cookies.txt` if it exists). That is now the only working fallback to test, for the day the bot check returns.

## Local file playback (verified)

Temporarily replaced the network code with "play the first audio file in the current directory". A test decoded `Baby Won't You Tell Me - Saaho (320 kbps).mp3` to 262.9 s at 44.1 kHz stereo and resampled it to 48 kHz. This confirmed Symphonia, the resampler and the playback code path up to the sound card. The test and the local-file code were removed afterwards.

## Research: how other apps do it

- **Auricle** (<https://github.com/californiaAlmonds/auricle>) is a Rust and Slint player I could read. It uses `ytmapi-rs` for search and **runs `yt-dlp -g` to get the stream URL**. Details are in the next section.
- **InnerTune / OuterTune / Metrolist** are Android apps on a shared Kotlin Innertube module. I could not read their source (the paths I tried returned 404). OuterTune lists "Response code: 403" as a won't-fix error, and its README says it is no longer maintained. That they try several clients in order and fall back on 403 is my inference, not something I read.
- **Meld** is only a Spotify-to-YouTube Music matcher, so it does not solve this either.

### Reference: how Auricle does it

From Auricle's `Cargo.toml`, `README.md`, `src/core/stream_player.rs` and `src/core/playback.rs`:

- **Stream URL:** runs this command (no audio is downloaded by yt-dlp):
  ```text
  yt-dlp -g -f "140/bestaudio[ext=m4a]/bestaudio" --no-playlist --force-ipv4 \
         --no-check-certificates --no-warnings --extractor-retries 2 --socket-timeout 10 <watch URL>
  ```
- **Cookies:** tries `--cookies-from-browser <browser>` for each browser it detects, then falls back to no cookies.
- **Deno:** its add-on installer fetches Deno together with yt-dlp.
- **If a stream gets a 403:** retries with a fresh URL, and after repeated failures forces a yt-dlp update. An out-of-date yt-dlp is the usual cause.
- **URL cache:** resolved URLs are kept for 6 hours (and persisted), and the next queued song's URL is pre-fetched.
- **Playback:** `rodio` plus Symphonia. Audio streams over HTTP, with `Range: bytes=N-` requests for seeking, plus an LRU on-disk audio cache.

## Lessons for the real build

1. **Don't depend on a Rust YouTube library for stream URLs.** YouTube changes signature scripts and token rules often. RustyPipe (0.11.4 and git master) and direct Innertube calls with `ios` or `android_vr` all failed. yt-dlp is updated within hours of changes, so run it as a subprocess and ship or auto-update it.
2. **RustyPipe is still useful for search and metadata.** Keep it in `Cargo.toml`.
3. **Plan for the bot check.** Support `cookies.txt` and show a clear error. Chrome and Brave cookies cannot be read by yt-dlp on Windows, Edge needs the browser closed, and Firefox works best.
4. **Budget about 2 s for URL lookup** (Auricle's own comment). Hide it by caching URLs (about 6 h), pre-fetching the next track, and running yt-dlp on a background thread. The app already runs it on a background thread.
5. **googlevideo URLs are tied to the requesting IP.** The yt-dlp URL I saw had an IPv6 `ip=` value. Auricle passes `--force-ipv4`; our code does not. If the downloader connects over a different IP family than yt-dlp used, expect a 403. Untested.
6. **Always download with ranged requests**, and use the browser-like User-Agent that worked in `curl`.
7. **Streaming instead of downloading.** The app downloads the whole file, decodes all of it to `f32`, then plays. For a 4-minute AAC (about 4 MB) that is fine, but decoded audio is roughly 10x larger, and long tracks make the wait grow. A streaming design: a seekable HTTP `MediaSource` for Symphonia, a ring buffer filled by a decode thread, and cpal draining it. `rodio` wraps most of this. The URL lookup is the slow part either way.
8. **Tool quirk:** in this environment, PowerShell commands containing certain `$env:` patterns produced garbled output. Putting commands into a `.ps1` file and running it fixed that.

## Open items (do these before building the full app)

- [x] Get one successful `yt-dlp -g` again (it works again without cookies).
- [x] Run the pipeline end to end except the speakers (search, URL, download, save `.m4a`, decode).
- [ ] Launch the app, click a result and listen. This is the only part of the basic pipeline not checked.
- [ ] Test `tools/cookies.txt` export, for when the bot check returns.
- [ ] Decide on `--force-ipv4`. It was not needed in the last run, but the URL's IP family has varied.
- [ ] Look at the 8 s URL lookup time. Auricle reports about 2 s. Check whether Deno is the slow part.
- [ ] Replace download-then-play with streaming playback.
- [ ] Add URL caching and next-track pre-fetch.
- [ ] Decide how to ship yt-dlp and Deno: bundle them, or auto-download them as Auricle does. `tools/` is git-ignored, so a fresh checkout needs instructions for getting `yt-dlp.exe` and `deno.exe`.
- [ ] Decide on the UI toolkit for the full app. The test app uses egui; Auricle uses Slint. Nothing has been decided.
- [ ] Optional: a real MP3 export (needs ffmpeg or an encoder crate).
- [ ] Optional: hide the empty channel/duration parts of a result row cleanly, and clean up very long YouTube titles.

## Sources

- yt-dlp PO Token Guide: <https://github.com/yt-dlp/yt-dlp/wiki/PO-Token-Guide>
- yt-dlp client definitions (`android_vr` note): <https://raw.githubusercontent.com/yt-dlp/yt-dlp/master/yt_dlp/extractor/youtube/_base.py>
- yt-dlp music search extractor (`#songs` sections): <https://raw.githubusercontent.com/yt-dlp/yt-dlp/master/yt_dlp/extractor/youtube/_search.py>
- yt-dlp issue on `android_vr` and PO tokens: <https://github.com/yt-dlp/yt-dlp/issues/17348>
- yt-dlp issue on erratic `android_vr` formats: <https://github.com/yt-dlp/yt-dlp/issues/16150>
- PipePipe issue on SABR, visitorData and 403: <https://github.com/InfinityLoop1308/PipePipe/issues/2820>
- OuterTune playback errors thread: <https://github.com/OuterTune/OuterTune/issues/735>
- Auricle: <https://github.com/californiaAlmonds/auricle>
- RustyPipe (downloader chunk size and User-Agent handling): <https://codeberg.org/ThetaDev/rustypipe>
