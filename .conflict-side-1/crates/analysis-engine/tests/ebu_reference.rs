//! Optional validation against local EBU Loudness Test Set v5 files.
//! Set EBU_TEST_DIR to the WAV directory and run
//! cargo test --release -p analysis-engine --test ebu_reference -- --ignored
//! Source and usage terms: https://tech.ebu.ch/publications/ebu_loudness_test_set
//! The test sequences © EBU are not distributed with this project.

use analysis_engine::{AnalysisConfig, Analyzer, Levels};
use audio_core::Frame;
use std::path::PathBuf;

fn measure(name: &str) -> Levels {
    let folder = PathBuf::from(
        std::env::var_os("EBU_TEST_DIR").expect("Set EBU_TEST_DIR to the EBU v5 WAV directory"),
    );
    let path = folder.join(name);
    let path = if path.is_file() {
        path
    } else {
        folder.join(format!("{name}.wav"))
    };
    let mut wav =
        hound::WavReader::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let format = wav.spec();
    assert_eq!(format.channels, 2);
    assert_eq!(format.sample_rate, 48000);
    let gain = 2_f32.powi(1 - i32::from(format.bits_per_sample));
    let mut samples = wav.samples::<i32>().map(|v| v.unwrap() as f32 * gain);
    let mut analyzer = Analyzer::new(AnalysisConfig {
        fft_size: 1024,
        hop_size: 128,
        extended: true,
        ..Default::default()
    })
    .unwrap();
    let mut last = Levels::default();
    for index in 0.. {
        let Some(left) = samples.next() else { break };
        let right = samples.next().expect("incomplete stereo frame");
        let frame = Frame {
            left,
            right,
            index,
            sample_rate: format.sample_rate,
            channels: 2,
            ..Default::default()
        };
        if let Some(snapshot) = analyzer.push(frame).unwrap() {
            last = snapshot.levels;
        }
    }
    last
}

#[test]
#[ignore = "Requires external EBU test WAVs"]
fn ebu_3341_loudness_and_gating() {
    for (name, expected) in [
        ("seq-3341-1-16bit.wav", -23.),
        ("seq-3341-2-16bit.wav", -33.),
        ("seq-3341-3-16bit-v02.wav", -23.),
        ("seq-3341-4-16bit-v02.wav", -23.),
        ("seq-3341-5-16bit-v02.wav", -23.),
        ("seq-3341-7_seq-3342-5-24bit.wav", -23.),
        ("seq-3341-2011-8_seq-3342-6-24bit-v02.wav", -23.),
    ] {
        let values = measure(name);
        assert!(
            (values.integrated_lufs.unwrap() - expected).abs() <= 0.1,
            "{name} {values:?}"
        );
        if name == "seq-3341-1-16bit.wav" || name == "seq-3341-2-16bit.wav" {
            assert!(
                (values.momentary_lufs.unwrap() - expected).abs() <= 0.1,
                "{name} {values:?}"
            );
            assert!(
                (values.short_term_lufs.unwrap() - expected).abs() <= 0.1,
                "{name} {values:?}"
            );
        }
    }
}

#[test]
#[ignore = "Requires external EBU test WAVs"]
fn ebu_3341_true_peak() {
    for i in 15..=23 {
        let name = format!("seq-3341-{i}-24bit.wav");
        let value = measure(&name).true_peak_db.unwrap();
        let expected = match i {
            15..=18 => -6.,
            19 => 3.,
            _ => 0.,
        };
        assert!(
            (expected - 0.4..=expected + 0.2).contains(&value),
            "{name} {value}"
        );
    }
}

#[test]
#[ignore = "Requires external EBU test WAVs"]
fn ebu_3342_lra() {
    for (i, expected) in [10., 5., 20., 15.].into_iter().enumerate() {
        let name = format!("seq-3342-{}-16bit.wav", i + 1);
        let value = measure(&name).lra.unwrap();
        assert!((value - expected).abs() <= 1.0, "{name} {value}");
    }
}
