# Groove TUI

A fast, keyboard-first Rust terminal music player built on `ratatui` + `crossterm`. It reuses `groove_lib` for YouTube Music streaming, caching, library persistence, and LRCLIB / YouTube Music lyrics.

Groove TUI replaces the earlier Tauri / Svelte / WebView2 desktop frontend to drastically cut resource usage—running at roughly **20–35 MB RAM and <1% CPU** instead of ~424 MB RAM and ~124% of a single core.

## Features

- **Home**: Browse Charts and New Releases with album drill-down.
- **Search**: Query tracks with clear YouTube Music vs. YouTube source tags.
- **Library**: Manage Liked tracks, Recent history, Local music folders, and custom playlists (create, rename, delete, add/remove tracks).
- **Local Files Playback**: Scan local folders recursively for MP3, M4A, FLAC, WAV, OGG, AAC, ALAC, AIFF, and CAF files with embedded tags and duration read via Symphonia. Press `F` to add a folder and `M` to manage folders in Library.
- **Queue**: Inspect and manage the upcoming queue, and save it as a new playlist.
- **Lyrics**: Synced LRC and plain lyrics with live timing offset adjustment.
- **Media Keys**: Windows SMTC integration with graceful fallback when unavailable or on non-Windows platforms.
- **Efficient Rendering**: Dirty-flag redrawing for 0% idle CPU usage.

## Prerequisites

- **Rust** (stable toolchain via `rustup`).
  - **Linux**: Install ALSA development headers (`libasound2-dev` and `pkg-config`).
  - **Windows**: MSVC toolchain with Visual Studio C++ Build Tools and a Windows SDK.
- **Audio resolution tools (`yt-dlp` & `deno`)**:
  - Automatically downloaded on first use into the app data `tools/` folder — no manual setup required.
  - Existing binaries in `./tools/` (git-ignored) or on your `PATH` are still respected and preferred.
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
| `Enter` in an open album, mix or saved playlist | Replace Upcoming and play from the selection, wrapping to earlier tracks once |
| `a` | Append selected track to queue |
| `F5` on Home | Retry unavailable charts and new releases |
| `g` | Start radio from the selected YouTube song or the current song if nothing is selected |
| `p` | Add selected track to a playlist |
| `n` | New playlist (Library) |
| `F` | Add local music folder (Library) |
| `M` | Manage local music folders (Library) |
| `u` / `F5` | Refresh local music files manually (Library) |
| `R` | Rename playlist (Library) |
| `d` | Delete playlist / manage Local folders / remove track from playlist or upcoming queue |
| `c` | Clear recent (Library) or clear upcoming (Queue) |
| `s` | Save the entire open album or mix as a Library playlist (Home), or save upcoming queue as a playlist (Queue) |
| `[` / `]` | Adjust lyric sync offset by -250 ms / +250 ms (Lyrics) |

## Updating Without Rebuilding

Groove checks GitHub Releases on demand and replaces the binary in place:

```sh
groove --update
groove --version
```

On Windows, the running `groove.exe` is safely renamed aside to `groove.exe.old` and cleaned up on the next launch. Prebuilt binaries are published automatically whenever a `v*` tag (e.g. `v0.1.1`) is pushed, via [`.github/workflows/release.yml`](.github/workflows/release.yml).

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

## CI & Releases

- [`.github/workflows/ci.yml`](.github/workflows/ci.yml) runs `cargo test` on Linux and Windows (plus `cargo check --all-targets` on Linux) and builds and uploads the Windows release binary (`groove.exe`) as the `groove-windows-x86_64` artifact.
- [`.github/workflows/release.yml`](.github/workflows/release.yml) builds Windows and Linux release binaries on `v*` tags and attaches them to a GitHub Release used by `groove --update`.

### Queue and session controls (0.1.4)

Press `N` to play a selection next, or `J` / `K` to move an Upcoming entry down / up.
`S` shuffles Upcoming and enables shuffle for newly started collections. Turning it off
keeps the present order. A normal exit saves the current track, position, queue, history,
volume, shuffle and repeat in session.json beside the library. Press Space to resume.

### Discovery (0.1.5)

Press `/` and search for songs, or try `album: Discovery`, `artist: Daft Punk`,
`playlist: chill` (curated) and `community: synthwave` (user playlists).
Enter opens an artist's popular tracks and discography or browses a collection.
Use Esc to return to results, or s in a collection to save it.

### Visuals (0.1.6)

Press `T` to cycle Groove, Catppuccin, Dracula, Nord and Gruvbox.
Press `v` for ASCII cover art and live track stats. Press `v` or Esc to return.
The cover uses the [mewfetch](https://github.com/Mew-72/Mew-72/blob/main/mewfetch.svg)
character palette and adapts to your terminal. Groove loads online artwork or
embedded local covers on demand. Narrow windows stack the panels vertically.

The details pane shows timing, source, recent play count, local likes, playback
settings, the live 12-band spectrum and what plays next. Recent plays count
only the plays tracked in Groove’s Recent history. Press `f` to like the playing
song. Use a larger window and a smaller font for finer artwork.

### Audio transitions (0.1.7)

Gapless playback is the default. Groove decodes the next source while the tail of
the current track plays. Press `X` to cycle through 500, 1000 and 1500 ms crossfades
and back to gapless. Press `L` to toggle adaptive volume leveling. Both preferences
are saved on normal exit. Changes affect newly decoded audio.

Crossfades shorten for short tracks or late streams. Slow network responses can
still cause a gap. Encoder padding removal depends on format and decoder support.

### Radio (0.1.8)

Press `g` outside text input. Radio tries YouTube Music first and falls back to
a YouTube Mix. On success it replaces Upcoming with up to 25 related tracks.
If idle, Groove starts the seed song. Playing and paused tracks keep their state.
Failed requests leave the queue intact. Press `4` to inspect the result.
