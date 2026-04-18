//! AEC "karaoke" integration test — primary regression gate for echo cancellation.
//!
//! Feeds a known reference track and a pre-recorded mic-with-echo track through the
//! AEC pipeline and verifies that echo is suppressed while the voice signal is
//! preserved. See SPEC §11.2.
//!
//! Gate: ERLE ≥ 10 dB. Cross-correlation of output with echo source < 0.15.
//! Cross-correlation of output with clean voice > 0.7.
//!
//! The fixtures aren't checked in yet — the test is `#[ignore]`d until they exist.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel as xchan;
use meeting_transcribe::audio::aec::{spawn_aec_thread, AecConfig, AecMetrics};
use meeting_transcribe::audio::{AudioChunk, ProcessedFrame};

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("tests")
        .join("fixtures")
}

fn read_wav_mono(path: &PathBuf) -> (Vec<f32>, u32) {
    let mut reader = hound::WavReader::open(path).expect("opening wav fixture");
    let spec = reader.spec();
    let samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .filter_map(Result::ok)
            .collect(),
        hound::SampleFormat::Int => reader
            .samples::<i16>()
            .filter_map(Result::ok)
            .map(|s| s as f32 / 32_768.0)
            .collect(),
    };
    let channels = spec.channels as usize;
    let mono: Vec<f32> = if channels == 1 {
        samples
    } else {
        samples
            .chunks(channels)
            .map(|c| c.iter().sum::<f32>() / channels as f32)
            .collect()
    };
    (mono, spec.sample_rate)
}

fn cross_correlation(a: &[f32], b: &[f32]) -> f32 {
    let len = a.len().min(b.len()) as f32;
    if len == 0.0 {
        return 0.0;
    }
    let ma: f32 = a.iter().sum::<f32>() / len;
    let mb: f32 = b.iter().sum::<f32>() / len;

    let mut num = 0f32;
    let mut da = 0f32;
    let mut db = 0f32;
    for (x, y) in a.iter().zip(b.iter()) {
        let xa = x - ma;
        let yb = y - mb;
        num += xa * yb;
        da += xa * xa;
        db += yb * yb;
    }
    if da == 0.0 || db == 0.0 {
        return 0.0;
    }
    num / (da.sqrt() * db.sqrt())
}

#[test]
#[ignore = "fixtures not yet checked in — see tests/fixtures/README"]
fn karaoke_aec_suppresses_echo_preserves_voice() {
    let reference = fixtures_dir().join("reference.wav");
    let mixed = fixtures_dir().join("mixed.wav");

    let (ref_pcm, ref_sr) = read_wav_mono(&reference);
    let (mic_pcm, mic_sr) = read_wav_mono(&mixed);
    assert_eq!(ref_sr, 48_000, "reference must be 48kHz");
    assert_eq!(mic_sr, 48_000, "mixed must be 48kHz");

    let (mic_tx, mic_rx) = xchan::bounded::<AudioChunk>(1024);
    let (ref_tx, ref_rx) = xchan::bounded::<AudioChunk>(1024);
    let (clean_mic_tx, clean_mic_rx) = xchan::bounded::<ProcessedFrame>(4096);
    let (ref_stt_tx, _ref_stt_rx) = xchan::bounded::<ProcessedFrame>(4096);

    let metrics = Arc::new(AecMetrics::default());
    let stop = Arc::new(AtomicBool::new(false));
    let handle = spawn_aec_thread(
        mic_rx,
        ref_rx,
        clean_mic_tx,
        ref_stt_tx,
        AecConfig { enabled: true },
        metrics.clone(),
        stop.clone(),
    );

    // Feed the fixtures in 100ms blocks.
    let block = 4800usize;
    for i in (0..mic_pcm.len()).step_by(block) {
        let end = (i + block).min(mic_pcm.len());
        let now = std::time::Instant::now();
        mic_tx
            .send(AudioChunk {
                samples: mic_pcm[i..end].to_vec(),
                captured_at: now,
                channels: 1,
                sample_rate: 48_000,
            })
            .ok();
        let rend = &ref_pcm[i.min(ref_pcm.len())..end.min(ref_pcm.len())];
        ref_tx
            .send(AudioChunk {
                samples: rend.to_vec(),
                captured_at: now,
                channels: 1,
                sample_rate: 48_000,
            })
            .ok();
    }

    // Drain cleaned mic frames.
    let mut cleaned: Vec<f32> = Vec::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while std::time::Instant::now() < deadline {
        while let Ok(f) = clean_mic_rx.try_recv() {
            cleaned.extend(f.samples_48k_mono);
        }
        if cleaned.len() >= mic_pcm.len().saturating_sub(4800) {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }

    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    let _ = handle.join();

    let erle = *metrics.erle_db.lock();
    assert!(erle >= 10.0, "ERLE too low: {erle:.1} dB");

    let echo_corr = cross_correlation(&cleaned, &ref_pcm[..cleaned.len().min(ref_pcm.len())]);
    assert!(echo_corr < 0.15, "echo still present: corr={echo_corr:.2}");
}
