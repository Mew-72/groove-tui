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
