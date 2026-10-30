use anyhow::{bail, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use eframe::egui;
use rustypipe::client::{ClientType, RustyPipe};
use std::io::{Cursor, ErrorKind};
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    Arc, Mutex,
};
use std::{thread, time::Duration};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

// Official music video for "Baby" by Justin Bieber ft. Ludacris.
// This is intentionally hard-coded: the test is about stream retrieval + decoding + audio output,
// not about implementing search yet.
const VIDEO_ID: &str = "kffacxfA7G4";
const SONG_TITLE: &str = "Baby";
const SONG_ARTIST: &str = "Justin Bieber ft. Ludacris";

type SharedStatus = Arc<Mutex<String>>;

fn set_status(status: &SharedStatus, message: impl Into<String>) {
    if let Ok(mut current) = status.lock() {
        *current = message.into();
    }
}

struct MusicTestApp {
    status: SharedStatus,
    running: Arc<AtomicBool>,
}

impl Default for MusicTestApp {
    fn default() -> Self {
        Self {
            status: Arc::new(Mutex::new("Ready. Click the button to test playback.".to_owned())),
            running: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl eframe::App for MusicTestApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.set_visuals(egui::Visuals::dark());
        let status_text = self
            .status
            .lock()
            .map(|value| value.clone())
            .unwrap_or_else(|_| "Status unavailable".to_owned());
        let is_running = self.running.load(Ordering::Relaxed);

        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(egui::Color32::from_rgb(15, 17, 24)))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(26.0);
                    ui.label(
                        egui::RichText::new("RUST AUDIO LAB")
                            .size(12.0)
                            .strong()
                            .color(egui::Color32::from_rgb(145, 155, 180)),
                    );
                    ui.add_space(18.0);
                    ui.label(
                        egui::RichText::new(SONG_TITLE)
                            .size(34.0)
                            .strong()
                            .color(egui::Color32::WHITE),
                    );
                    ui.label(
                        egui::RichText::new(SONG_ARTIST)
                            .size(16.0)
                            .color(egui::Color32::from_rgb(175, 181, 198)),
                    );
                    ui.add_space(26.0);

                    let label = if is_running {
                        "Fetching / decoding / playing…"
                    } else {
                        "Fetch stream & play"
                    };
                    let play_button = egui::Button::new(
                        egui::RichText::new(label).size(16.0).strong(),
                    )
                    .fill(egui::Color32::from_rgb(124, 92, 255))
                    .min_size(egui::vec2(230.0, 48.0));

                    if ui.add_enabled(!is_running, play_button).clicked() {
                        let status = Arc::clone(&self.status);
                        let running = Arc::clone(&self.running);
                        if !running.swap(true, Ordering::AcqRel) {
                            set_status(&status, "Starting RustyPipe…");
                            thread::spawn(move || {
                                let result = run_test(&status);
                                if let Err(error) = result {
                                    set_status(&status, format!("Error: {error:#}"));
                                }
                                running.store(false, Ordering::Release);
                            });
                        }
                    }

                    ui.add_space(18.0);
                    ui.label(
                        egui::RichText::new("STATUS")
                            .size(11.0)
                            .strong()
                            .color(egui::Color32::from_rgb(145, 155, 180)),
                    );
                    ui.add_space(5.0);
                    ui.label(egui::RichText::new(status_text).size(13.0));
                    ui.add_space(16.0);
                    ui.label(
                        egui::RichText::new(
                            "Test only · downloads audio into memory, not to a file",
                        )
                        .size(11.0)
                        .color(egui::Color32::from_rgb(120, 128, 148)),
                    );
                });
            });

        // Refresh the status label while the worker thread is doing network/audio work.
        ctx.request_repaint_after(Duration::from_millis(200));
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([560.0, 360.0])
            .with_min_inner_size([480.0, 320.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Rust Audio Lab — Baby",
        options,
        Box::new(|_creation_context| Ok(Box::new(MusicTestApp::default()))),
    )
}

fn run_test(status: &SharedStatus) -> Result<()> {
    set_status(status, "Looking up the audio stream with RustyPipe…");

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("Could not create the Tokio runtime")?;

    let rustypipe = RustyPipe::new();

    // Fetch explicitly with the iOS client profile. The failing URL had `c=IOS`,
    // so the media request uses the user-agent that RustyPipe associates with
    // the same client instead of impersonating Windows Chrome.
    let player_query = rustypipe.query();
    let stream_user_agent = player_query.user_agent(ClientType::Ios).into_owned();
    let player = runtime
        .block_on(player_query.player_from_client(VIDEO_ID, ClientType::Ios))
        .context("RustyPipe could not retrieve YouTube player data using the iOS client")?;

    let audio_stream = player
        .audio_streams
        .iter()
        .max_by_key(|stream| stream.average_bitrate)
        .cloned()
        .context(
            "RustyPipe returned no audio-only streams for this video. YouTube may have changed its requirements, or the video may be unavailable.",
        )?;

    set_status(
        status,
        format!(
            "Found {} audio stream (~{} kb/s). Fetching bytes…",
            audio_stream.mime,
            audio_stream.average_bitrate / 1_000
        ),
    );

    // For a minimal test, fetch the media into RAM before decoding. This is not yet
    // low-latency streaming and intentionally does not write the audio to disk.
    let audio_bytes = runtime.block_on(async {
        let client = reqwest::Client::builder()
            .user_agent(&stream_user_agent)
            .build()
            .context("Could not create the HTTP client")?;

        let response = client
            .get(&audio_stream.url)
            .send()
            .await
            .context("HTTP request for the audio stream failed")?;

        // Do not print the full signed Googlevideo URL in errors. A short
        // response excerpt is more useful for diagnosing 403 responses.
        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            let preview: String = body.chars().take(400).collect();
            bail!(
                "YouTube stream request failed with HTTP {status}. Response excerpt: {}",
                if preview.is_empty() { "<empty body>".to_owned() } else { preview }
            );
        }

        let bytes = response
            .bytes()
            .await
            .context("Could not read the audio response body")?;
        Ok::<Vec<u8>, anyhow::Error>(bytes.to_vec())
    })?;

    if audio_bytes.is_empty() {
        bail!("The audio URL returned an empty response.");
    }

    set_status(
        status,
        format!(
            "Received {:.1} MB. Decoding with Symphonia…",
            audio_bytes.len() as f64 / (1024.0 * 1024.0)
        ),
    );

    let (decoded_samples, source_rate, source_channels) =
        decode_audio(audio_bytes, &audio_stream.mime)?;

    set_status(
        status,
        format!(
            "Decoded audio ({} Hz, {} channel(s)). Preparing output…",
            source_rate, source_channels
        ),
    );

    play_pcm(decoded_samples, source_rate, source_channels, status)?;
    set_status(status, "Playback finished.");
    Ok(())
}

fn decode_audio(bytes: Vec<u8>, mime: &str) -> Result<(Vec<f32>, u32, usize)> {
    let source = Cursor::new(bytes);
    let media_stream = MediaSourceStream::new(Box::new(source), Default::default());

    let mut hint = Hint::new();
    if mime.contains("webm") {
        hint.with_extension("webm");
    } else if mime.contains("mp4") || mime.contains("m4a") {
        hint.with_extension("m4a");
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            media_stream,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .context("Symphonia could not identify/de-mux the fetched audio format")?;

    let mut format = probed.format;
    let track = format
        .default_track()
        .context("No default audio track was found")?;
    let track_id = track.id;
    let codec_params = track.codec_params.clone();
    drop(track);

    let mut decoder = symphonia::default::get_codecs()
        .make(&codec_params, &DecoderOptions::default())
        .context("Symphonia does not support this audio codec")?;

    let mut samples = Vec::<f32>::new();
    let mut sample_buffer: Option<SampleBuffer<f32>> = None;
    let mut source_rate: Option<u32> = None;
    let mut source_channels: Option<usize> = None;

    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(SymphoniaError::IoError(error)) if error.kind() == ErrorKind::UnexpectedEof => {
                break;
            }
            Err(SymphoniaError::ResetRequired) => {
                bail!("Symphonia requested a decoder reset; this simple test does not handle chained streams.");
            }
            Err(error) => return Err(error).context("Error while reading an audio packet"),
        };

        if packet.track_id() != track_id {
            continue;
        }

        match decoder.decode(&packet) {
            Ok(decoded) => {
                if sample_buffer.is_none() {
                    source_rate = Some(decoded.spec().rate);
                    source_channels = Some(decoded.spec().channels.count());
                    sample_buffer = Some(SampleBuffer::<f32>::new(
                        decoded.capacity() as u64,
                        *decoded.spec(),
                    ));
                }

                let output = sample_buffer
                    .as_mut()
                    .expect("sample buffer was initialized above");
                output.copy_interleaved_ref(decoded);
                samples.extend_from_slice(output.samples());
            }
            Err(SymphoniaError::DecodeError(_)) => {
                // A damaged packet can be skipped; keep trying the remaining packets.
                continue;
            }
            Err(SymphoniaError::IoError(error)) if error.kind() == ErrorKind::UnexpectedEof => {
                break;
            }
            Err(error) => return Err(error).context("Symphonia failed to decode an audio packet"),
        }
    }

    if samples.is_empty() {
        bail!("Symphonia decoded zero audio samples.");
    }

    Ok((
        samples,
        source_rate.context("Could not determine the decoded sample rate")?,
        source_channels.context("Could not determine the decoded channel count")?,
    ))
}

fn play_pcm(
    source_samples: Vec<f32>,
    source_rate: u32,
    source_channels: usize,
    status: &SharedStatus,
) -> Result<()> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .context("No default audio output device was found")?;
    let supported_config = device
        .default_output_config()
        .context("Could not query the default audio output configuration")?;
    let sample_format = supported_config.sample_format();
    let config: cpal::StreamConfig = supported_config.into();
    let output_rate = config.sample_rate.0;
    let output_channels = config.channels as usize;

    let stereo_samples = Arc::new(resample_to_stereo(
        &source_samples,
        source_rate,
        source_channels,
        output_rate,
    ));
    if stereo_samples.is_empty() {
        bail!("No samples remained after converting to the output sample rate.");
    }

    let cursor = Arc::new(AtomicUsize::new(0));
    let stream = match sample_format {
        cpal::SampleFormat::F32 => {
            let audio = Arc::clone(&stereo_samples);
            let position = Arc::clone(&cursor);
            device.build_output_stream(
                &config,
                move |output: &mut [f32], _| {
                    render_samples(output, &audio, &position, output_channels, |v| v);
                },
                |error| eprintln!("CPAL output error: {error}"),
                None,
            )?
        }
        cpal::SampleFormat::I16 => {
            let audio = Arc::clone(&stereo_samples);
            let position = Arc::clone(&cursor);
            device.build_output_stream(
                &config,
                move |output: &mut [i16], _| {
                    render_samples(output, &audio, &position, output_channels, |v| {
                        (v.clamp(-1.0, 1.0) * i16::MAX as f32) as i16
                    });
                },
                |error| eprintln!("CPAL output error: {error}"),
                None,
            )?
        }
        cpal::SampleFormat::U16 => {
            let audio = Arc::clone(&stereo_samples);
            let position = Arc::clone(&cursor);
            device.build_output_stream(
                &config,
                move |output: &mut [u16], _| {
                    render_samples(output, &audio, &position, output_channels, |v| {
                        (((v.clamp(-1.0, 1.0) + 1.0) * 0.5) * u16::MAX as f32) as u16
                    });
                },
                |error| eprintln!("CPAL output error: {error}"),
                None,
            )?
        }
        other => bail!("Unsupported default audio sample format: {other:?}"),
    };

    stream.play().context("Could not start the audio output stream")?;
    set_status(
        status,
        format!(
            "Playing via CPAL at {} Hz / {} output channel(s)…",
            output_rate, output_channels
        ),
    );

    // Keep the CPAL stream alive until the callback has consumed the decoded audio.
    while cursor.load(Ordering::Relaxed) < stereo_samples.len() {
        thread::sleep(Duration::from_millis(100));
    }
    drop(stream);
    Ok(())
}

fn render_samples<T, F>(
    output: &mut [T],
    stereo: &[f32],
    cursor: &AtomicUsize,
    output_channels: usize,
    convert: F,
) where
    F: Fn(f32) -> T,
{
    let channels = output_channels.max(1);
    let mut position = cursor.load(Ordering::Relaxed);

    for frame in output.chunks_mut(channels) {
        let left = stereo.get(position).copied().unwrap_or(0.0);
        let right = stereo.get(position + 1).copied().unwrap_or(0.0);

        if position < stereo.len() {
            position = (position + 2).min(stereo.len());
        }

        if channels == 1 {
            frame[0] = convert((left + right) * 0.5);
        } else {
            for (channel, sample) in frame.iter_mut().enumerate() {
                *sample = convert(match channel {
                    0 => left,
                    1 => right,
                    _ => 0.0,
                });
            }
        }
    }

    cursor.store(position, Ordering::Relaxed);
}

fn resample_to_stereo(
    input: &[f32],
    source_rate: u32,
    source_channels: usize,
    output_rate: u32,
) -> Vec<f32> {
    let channels = source_channels.max(1);
    let source_frames = input.len() / channels;
    if source_frames == 0 || source_rate == 0 || output_rate == 0 {
        return Vec::new();
    }

    let output_frames = ((source_frames as u128 * output_rate as u128) / source_rate as u128)
        .min(usize::MAX as u128) as usize;
    let mut output = Vec::with_capacity(output_frames.saturating_mul(2));

    for frame in 0..output_frames {
        let source_position = frame as f64 * source_rate as f64 / output_rate as f64;
        let first = (source_position.floor() as usize).min(source_frames - 1);
        let second = (first + 1).min(source_frames - 1);
        let fraction = (source_position - first as f64) as f32;
        let (left_a, right_a) = source_stereo_frame(input, first, channels);
        let (left_b, right_b) = source_stereo_frame(input, second, channels);
        output.push(left_a + (left_b - left_a) * fraction);
        output.push(right_a + (right_b - right_a) * fraction);
    }

    output
}

fn source_stereo_frame(input: &[f32], frame: usize, channels: usize) -> (f32, f32) {
    let offset = frame * channels;
    if channels == 1 {
        let mono = input.get(offset).copied().unwrap_or(0.0);
        (mono, mono)
    } else {
        (
            input.get(offset).copied().unwrap_or(0.0),
            input.get(offset + 1).copied().unwrap_or(0.0),
        )
    }
}
