//! Pure linear resampler: interleaved source PCM -> interleaved stereo at the output rate.
//!
//! Kept free of any audio-device or I/O dependency so it can be unit tested.

/// Reads one source frame as a stereo pair (mono is duplicated).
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

/// Linearly resamples `input` (interleaved, `source_channels` channels at `source_rate`)
/// to interleaved stereo at `output_rate`. Returns an empty vec for degenerate input.
pub fn resample_to_stereo(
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

    // Fast path: same rate, already stereo — just copy.
    if source_rate == output_rate && channels == 2 {
        return input.to_vec();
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

/// Stateful linear resampler for streaming decode. It carries the last source frame and the
/// fractional read position across calls, so packet boundaries are seamless and no time is
/// lost or gained between packets (the one-shot function above drops a fraction per call).
pub struct StreamResampler {
    /// Source frames advanced per output frame.
    step: f64,
    /// Read position; index 0 is `prev` when it is set, else the first frame of the input.
    pos: f64,
    prev: Option<(f32, f32)>,
}

impl StreamResampler {
    pub fn new(source_rate: u32, output_rate: u32) -> Self {
        let step = if source_rate == 0 || output_rate == 0 {
            1.0
        } else {
            source_rate as f64 / output_rate as f64
        };
        Self { step, pos: 0.0, prev: None }
    }

    /// Forget carried state (after a seek or flush).
    pub fn reset(&mut self) {
        self.pos = 0.0;
        self.prev = None;
    }

    /// Appends interleaved stereo output for `input` (interleaved, `channels` channels) to `out`.
    pub fn process(&mut self, input: &[f32], channels: usize, out: &mut Vec<f32>) {
        let ch = channels.max(1);
        let n = input.len() / ch;
        if n == 0 {
            return;
        }
        if self.step == 1.0 {
            out.reserve(n * 2);
            for i in 0..n {
                let (l, r) = source_stereo_frame(input, i, ch);
                out.push(l);
                out.push(r);
            }
            return;
        }

        let offset = usize::from(self.prev.is_some());
        let total = n + offset;
        let prev = self.prev;
        let frame_at = |i: usize| -> (f32, f32) {
            match prev {
                Some(p) if i == 0 => p,
                _ => source_stereo_frame(input, i - offset, ch),
            }
        };

        out.reserve(((n as f64 / self.step) as usize + 2) * 2);
        loop {
            let i = self.pos.floor() as usize;
            if i + 1 >= total {
                break;
            }
            let frac = (self.pos - i as f64) as f32;
            let (la, ra) = frame_at(i);
            let (lb, rb) = frame_at(i + 1);
            out.push(la + (lb - la) * frac);
            out.push(ra + (rb - ra) * frac);
            self.pos += self.step;
        }
        self.prev = Some(frame_at(total - 1));
        self.pos -= (total - 1) as f64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_resampler_keeps_frame_count_across_packets() {
        // One second at 44.1 kHz fed in 1024-frame packets should give ~48000 frames.
        let input: Vec<f32> = (0..44_100 * 2).map(|n| ((n / 2) as f32 * 0.001).sin()).collect();
        let mut rs = StreamResampler::new(44_100, 48_000);
        let mut out = Vec::new();
        for chunk in input.chunks(1024 * 2) {
            rs.process(chunk, 2, &mut out);
        }
        let frames = out.len() / 2;
        assert!((47_995..=48_001).contains(&frames), "got {frames} frames");
    }

    #[test]
    fn stream_resampler_matches_one_shot_and_is_seamless() {
        let input: Vec<f32> = (0..4000).map(|n| ((n / 2) as f32 * 0.01).sin()).collect();
        let mut whole = Vec::new();
        StreamResampler::new(44_100, 48_000).process(&input, 2, &mut whole);
        let mut pieces = Vec::new();
        let mut rs = StreamResampler::new(44_100, 48_000);
        for chunk in input.chunks(300) {
            rs.process(chunk, 2, &mut pieces);
        }
        let n = whole.len().min(pieces.len());
        assert!(n > 4000);
        for i in 0..n {
            assert!((whole[i] - pieces[i]).abs() < 1e-4, "sample {i}: {} vs {}", whole[i], pieces[i]);
        }
    }

    #[test]
    fn stream_resampler_same_rate_is_identity() {
        let input = vec![0.1, -0.1, 0.2, -0.2];
        let mut out = Vec::new();
        StreamResampler::new(48_000, 48_000).process(&input, 2, &mut out);
        assert_eq!(out, input);
    }

    #[test]
    fn empty_input_yields_empty() {
        assert!(resample_to_stereo(&[], 44100, 2, 48000).is_empty());
        assert!(resample_to_stereo(&[0.1, 0.2], 0, 2, 48000).is_empty());
        assert!(resample_to_stereo(&[0.1, 0.2], 44100, 2, 0).is_empty());
    }

    #[test]
    fn same_rate_stereo_is_identity() {
        let input = vec![0.1, -0.1, 0.2, -0.2, 0.3, -0.3];
        let out = resample_to_stereo(&input, 48000, 2, 48000);
        assert_eq!(out, input);
    }

    #[test]
    fn mono_is_duplicated_to_both_channels() {
        let input = vec![0.5, 0.25];
        let out = resample_to_stereo(&input, 48000, 1, 48000);
        assert_eq!(out.len(), 4);
        assert!((out[0] - 0.5).abs() < 1e-6);
        assert!((out[1] - 0.5).abs() < 1e-6);
        assert!((out[2] - 0.25).abs() < 1e-6);
        assert!((out[3] - 0.25).abs() < 1e-6);
    }

    #[test]
    fn upsampling_doubles_frame_count() {
        // 4 stereo frames at 24k -> ~8 stereo frames at 48k.
        let input: Vec<f32> = (0..8).map(|n| n as f32 * 0.1).collect();
        let out = resample_to_stereo(&input, 24000, 2, 48000);
        let out_frames = out.len() / 2;
        assert!(out_frames >= 7 && out_frames <= 8, "got {out_frames} frames");
    }

    #[test]
    fn downsampling_halves_frame_count() {
        let input: Vec<f32> = (0..16).map(|n| n as f32 * 0.1).collect();
        let out = resample_to_stereo(&input, 48000, 2, 24000);
        let out_frames = out.len() / 2;
        assert_eq!(out_frames, 4);
    }

    #[test]
    fn interpolation_is_between_samples() {
        // Two stereo frames: L goes 0.0 -> 1.0. Midpoint resample should land near 0.5.
        let input = vec![0.0f32, 0.0, 1.0, 0.0];
        let out = resample_to_stereo(&input, 1, 2, 2); // 2 frames -> ~4 frames
        // Frame 1 at source_position 0.5 => left ~0.5.
        assert!(out.len() >= 4);
        assert!((out[2] - 0.5).abs() < 0.05, "midpoint left was {}", out[2]);
    }
}
