# Rust Audio Lab — Baby

Tiny desktop proof-of-concept that fetches the audio-only stream for the YouTube video ID `kffacxfA7G4` ("Baby" by Justin Bieber ft. Ludacris), downloads the response into RAM, decodes it with Symphonia, then sends PCM to the default audio device through CPAL.

## Run

Install Rust using rustup first. On Windows, use the MSVC toolchain and install the Visual Studio C++ Build Tools + a Windows SDK if they are not already installed.

From this folder:

```powershell
cargo run
```

The first build may take a while because it compiles the GUI, audio and networking dependencies.

## Notes

- This is a test harness, not production streaming. It buffers the full response in memory before playback, so playback start can be delayed and seeking is not implemented.
- Symphonia decodes audio; CPAL provides speaker output.
- The stream lookup is explicitly pinned to RustyPipe's iOS client profile and uses RustyPipe's matching user-agent for the media request. If it still returns 403, YouTube may require an additional token or may have changed its stream requirements; RustyPipe documents the optional `rustypipe-botguard` helper for web-based Desktop/Mobile clients. The error handler prints only a short response excerpt rather than the full signed stream URL.
- The app does not save the track to disk. Use media and services in accordance with the source's terms and applicable rights.


---

# Groove desktop app

`Groove` is the full Tauri 2 desktop player built on top of the research in this repo.
The Rust backend lives in `src-tauri/` and the Svelte UI in `ui/`. The backend implements
real streaming playback (progressive ranged download + Symphonia decode into one persistent
cpal output stream with instant seek), a queue/repeat state machine, LRCLIB lyrics, and the
`player://*` event stream the UI listens on.

## Prerequisites

- Rust (MSVC toolchain on Windows) + Visual Studio C++ Build Tools and a Windows SDK.
- Node.js and npm.
- `tools/yt-dlp.exe` and `tools/deno.exe` (git-ignored). yt-dlp resolves the audio stream URL
  and needs Deno for YouTube's player scripts. Download both from their official GitHub
  releases into `tools/`. An optional `tools/cookies.txt` is used automatically if YouTube
  shows the "Sign in to confirm you're not a bot" check.

## Install

```powershell
cd ui
npm install      # installs @tauri-apps/cli (v2) and the frontend deps
```

## Run (development)

The Tauri CLI lives in `ui/`'s dev dependencies and the `tauri` npm script runs it from the
repo root so it finds `src-tauri/`. From the `ui` folder:

```powershell
cd ui
npm run tauri dev
```

This starts the Vite dev server on http://localhost:5173 and launches the Groove window
pointed at it (hot reload for the UI).

## Build (release)

```powershell
cd ui
npm run tauri build
```

`beforeBuildCommand` runs `npm run build` in `ui/` first, then Tauri bundles the installer.
Artifacts land under `src-tauri/target/release/bundle/`.

## Smoke test (no window)

A hidden flag runs the search → URL → stream-decode pipeline headlessly and prints timings:

```powershell
cd src-tauri
cargo build
.\target\debug\groove.exe --smoke "sinning with you"
```

Exit code 0 on success (prints `search`, `url`, `first_audio` ms and decoded seconds);
exit code 1 with a classified error (`bot_check` / `network` / `other`) otherwise.

## Tests

Pure logic (resampler, title cleaning, LRCLIB match picking, error classification, queue /
repeat state machine) has unit tests:

```powershell
cd src-tauri
cargo test
```
