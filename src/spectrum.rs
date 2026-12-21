// Goertzel bins evaluated on the UI thread, outside the audio lock.
pub fn bands(samples: &[f32], rate: u32) -> [f32; 12] {
    [
        60., 100., 160., 250., 400., 630., 1000., 1600., 2500., 4000., 6300., 10000.,
    ]
    .map(|freq| {
        if samples.is_empty() || freq >= rate as f32 / 2. {
            return 0.;
        }
        let k = 2. * (std::f32::consts::TAU * freq / rate as f32).cos();
        let (mut a, mut b) = (0., 0.);
        for x in samples {
            (a, b) = (x + k * a - b, a);
        }
        let amplitude = (a * a + b * b - k * a * b).max(0.).sqrt() / samples.len() as f32;
        (amplitude * 12.).sqrt().min(1.)
    })
}
#[test]
fn detects_tone() {
    let samples: Vec<_> = (0..2048)
        .map(|i| (std::f32::consts::TAU * i as f32 / 48.).sin())
        .collect();
    let levels = bands(&samples, 48000);
    assert!(levels[6] > levels[0] && levels[6] > levels[11]);
    assert_eq!(bands(&[0.; 256], 48000), [0.; 12]);
}
