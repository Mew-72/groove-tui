use super::*;
use std::time::Instant;
struct Silent;
impl Emitter for Silent {
    fn state(&self, _: &PlayerStateEvent) {}
    fn position(&self, _: &PositionEvent) {}
    fn level(&self, _: &LevelEvent) {}
    fn error(&self, e: &crate::types::PlayerErrorEvent) {
        panic!("{}", e.message)
    }
    fn queue(&self, _: &QueueEvent) {}
}

// 1 second mono PCM. Distinct values make missing samples and incorrect order visible.
fn wav(sample: i16) -> Vec<u8> {
    let mut bytes = b"RIFF".to_vec();
    bytes.extend(96036u32.to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16u32.to_le_bytes());
    bytes.extend([1, 0, 1, 0]);
    bytes.extend(48000u32.to_le_bytes());
    bytes.extend(96000u32.to_le_bytes());
    bytes.extend([2, 0, 16, 0]);
    bytes.extend(b"data");
    bytes.extend(96000u32.to_le_bytes());
    for _ in 0..48000 {
        bytes.extend(sample.to_le_bytes());
    }
    bytes
}
fn wait_for(condition: impl Fn() -> bool) {
    let until = Instant::now() + Duration::from_secs(5);
    while !condition() {
        assert!(Instant::now() < until, "audio worker timed out");
        thread::sleep(Duration::from_millis(3));
    }
}
#[test]
fn local_wav_handoff_preserves_frames_and_blends_only_the_overlap() {
    let dir = std::env::temp_dir().join(format!("groove-handoff-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let tracks = [16384i16, -16384].map(|value| {
        let path = dir.join(format!("{value}.wav"));
        std::fs::write(&path, wav(value)).unwrap();
        Track::local(
            path.to_str().unwrap(),
            value.to_string(),
            String::new(),
            Some(1),
        )
    });
    for fade in [0, 500, 1500] {
        let audio = Arc::new(AudioEngine::offline());
        let engine = PlayerEngine::with_audio(Arc::new(Silent), audio.clone());
        engine.audio_options(fade, false);
        engine.play_collection(&tracks, 0);
        wait_for(|| audio.ring_available() == 96000);
        engine.pause();
        let overlap = fade.min(500) as usize * 96;
        let first = audio.read_samples(96000 - overlap - 2400);
        assert!(first.iter().all(|&x| x == 0.5));
        assert_eq!(engine.snapshot().track.as_ref(), Some(&tracks[0]));
        engine.resume();
        wait_for(|| audio.ring_available() == 98400);
        let tail = audio.read_samples(98400);
        assert!(tail[..2400].iter().all(|&x| x == 0.5));
        assert!(tail[2400 + overlap..].iter().all(|&x| x == -0.5));
        if fade > 0 {
            assert!(tail[2400 + overlap / 2].abs() < 0.001);
        }
        wait_for(|| engine.snapshot().status == PlayerStatus::Idle);
        assert_eq!(engine.snapshot().history, vec![tracks[0].clone()]);
    }
    std::fs::remove_dir_all(dir).unwrap();
}
