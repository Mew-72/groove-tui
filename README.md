# Groove TUI

A fast, keyboard-first Rust terminal music player built on `ratatui` + `crossterm`. It reuses `groove_lib` for YouTube Music streaming, caching, library persistence, and LRCLIB / YouTube Music lyrics.

Groove TUI replaces the earlier Tauri / Svelte / WebView2 desktop frontend to drastically cut resource usage—running at roughly **20–35 MB RAM and <1% CPU** instead of ~424 MB RAM and ~124% of a single core.

## Features

- **Home**: Browse Charts and New Releases with album drill-down.
- **Search**: Query tracks with clear YouTube Music vs. YouTube source tags.
- **Library**: Manage Liked tracks, Recent history, and custom playlists (create, rename, delete, add/remove tracks).
- **Queue**: Inspect and manage the upcoming queue, and save it as a new playlist.
- **Lyrics**: Synced LRC and plain lyrics with live timing offset adjustment.
- **Media Keys**: Windows SMTC integration with graceful fallback when unavailable or on non-Windows platforms.
- **Efficient Rendering**: Dirty-flag redrawing for 0% idle CPU usage.

## Prerequisites

- **Rust** (stable toolchain via `rustup`).
  - **Linux**: Install ALSA development headers (`libasound2-dev` and `pkg-config`).
  - **Windows**: MSVC toolchain with Visual Studio C++ Build Tools and a Windows SDK.
- **Audio resolution tools**:
  - **Windows**: Place `yt-dlp.exe` and `deno.exe` in `tools/` (git-ignored). `yt-dlp` resolves audio stream URLs and uses Deno for YouTube's player scripts.
  - **Linux / macOS**: Ensure `yt-dlp` is available on your `PATH`.
- **Optional cookies**: Place `tools/cookies.txt` (git-ignored) to authenticate automatically if YouTube presents a bot-check prompt.

## Build & Run

```sh
cargo run --release
```

## Keybindings

### Global

| Key | Action |
| --- | --- |
| `1`–`5` | Switch tabs (Home, Search, Library, Queue, Lyrics) |
| `Tab` / `Shift+Tab` | Cycle tabs |
| `Space` | Play / Pause |
| `<` / `>` | Previous / Next track |
| `,` / `.` | Seek -5s / +5s |
| `-` / `+` (or `=`) | Volume -5% / +5% |
| `r` | Cycle repeat mode (Off / All / One) |
| `f` | Like / unlike selected track (or current track) |
| `/` | Jump to Search and focus input |
| `?` | Toggle help overlay |
| `q` / `Ctrl+C` | Quit |

### Navigation

| Key | Action |
| --- | --- |
| `j` / `Down`, `k` / `Up` | Move selection / scroll |
| `h` / `Left`, `l` / `Right` | Switch active pane |
| `Esc` | Go back / unfocus search / close modal |

### Actions

| Key | Action |
| --- | --- |
| `Enter` | Play selected item / open album / submit |
| `a` | Append selected track to queue |
| `g` | Start song radio from selected track |
| `p` | Add selected track to a playlist |
| `n` | New playlist (Library) |
| `R` | Rename playlist (Library) |
| `d` | Delete playlist / remove track from playlist or upcoming queue |
| `c` | Clear recent (Library) or clear upcoming (Queue) |
| `s` | Save upcoming queue as a playlist (Queue) |
| `[` / `]` | Adjust lyric sync offset by -250 ms / +250 ms (Lyrics) |

## Testing & Smoke Checks

```sh
# Unit tests
cargo test

# Headless smoke test (search -> URL -> stream-decode pipeline)
cargo run -- --smoke "believer"

# Engine smoke test
cargo run -- --smoke-engine "believer"

# Search / lyrics probe
cargo run -- --probe "believer"
```

## Library & Data Path

- **Windows**: `%APPDATA%\com.groove.player\library.json`
- **Linux**: `$XDG_DATA_HOME/com.groove.player/library.json` (or `~/.local/share/com.groove.player/library.json`)

Existing libraries created by the Tauri version load automatically without migration.

## CI

[`.github/workflows/ci.yml`](.github/workflows/ci.yml) runs `cargo test` on Linux and Windows (plus `cargo check --all-targets` on Linux) and builds and uploads the Windows release binary (`groove.exe`) as the `groove-windows-x86_64` artifact.
