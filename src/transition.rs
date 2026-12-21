//! DSP for stereo interleaved samples.
pub fn blend(old: &mut [f32], head: usize, new: &[f32]) {
    let frames = new.len() / 2;
    for (frame, pair) in new.chunks_exact(2).enumerate() {
        let mix = (frame + 1) as f32 / frames as f32;
        let index = (head + 2 * frame) % old.len();
        for c in 0..2 {
            old[index + c] = old[index + c] * (1. - mix) + pair[c] * mix;
        }
    }
}

/// Slowly adapt gain toward -18 dB RMS. Ignore near-silence and cap boost at 6 dB.
pub struct Leveler(f32);
impl Default for Leveler {
    fn default() -> Self {
        Self(1.)
    }
}
impl Leveler {
    pub fn process(&mut self, samples: &mut [f32], rate: u32, enabled: bool) {
        if samples.is_empty() || (!enabled && self.0 == 1.) {
            return;
        }
        let rms = (samples.iter().map(|v| v * v).sum::<f32>() / samples.len() as f32).sqrt();
        let target = if !enabled {
            1.
        } else if rms < 0.01 {
            self.0
        } else {
            (0.126 / rms).clamp(0.25, 2.)
        };
        let step = (target - self.0) / (rate as f32 * 0.5).max(samples.len() as f32 / 2.);
        for pair in samples.chunks_mut(2) {
            self.0 += step;
            for v in pair {
                *v = (*v * self.0).clamp(-1., 1.);
            }
        }
        if !enabled && (self.0 - 1.).abs() < 0.0001 {
            self.0 = 1.
        }
    }
}
#[test]
fn stereo_fade_wraps_at_ring_boundary() {
    let mut old = [1.; 8];
    blend(&mut old, 6, &[0., -1., 0., -1.]);
    assert_eq!(old, [0., -1., 1., 1., 1., 1., 0.5, 0.]);
}
#[test]
fn leveler_is_bounded_and_optional() {
    let mut l = Leveler::default();
    let mut pcm = [0.8; 200];
    l.process(&mut pcm, 200, false);
    assert_eq!(pcm, [0.8; 200]);
    l.process(&mut pcm, 200, true);
    assert!(pcm[198] < 0.3 && pcm[198] == pcm[199]);
}
