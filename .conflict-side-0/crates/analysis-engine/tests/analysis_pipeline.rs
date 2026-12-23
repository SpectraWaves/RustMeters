use analysis_engine::{AnalysisConfig, Analyzer, Channel, Levels, Worker};
use audio_core::Frame;
use dsp_core::DB_FLOOR;
use rtrb::RingBuffer;
use std::time::{Duration, Instant};

fn frame(i: u64, l: f32, r: f32) -> Frame {
    Frame {
        left: l,
        right: r,
        index: i,
        channels: 2,
        sample_rate: 48000,
        epoch: 3,
        ..Default::default()
    }
}

#[test]
fn calibration_cancellation_and_cadence() {
    for channel in [Channel::Left, Channel::Right, Channel::Mid, Channel::Side] {
        let mut dsp = Analyzer::new(AnalysisConfig {
            channel,
            ..Default::default()
        })
        .unwrap();
        let mut count = 0;
        for i in 0..8192 {
            let x = 0.5 * (std::f64::consts::TAU * 85. * i as f64 / 4096.).sin() as f32;
            if let Some(snapshot) = dsp.push(frame(i, x, -x)).unwrap() {
                assert_eq!(snapshot.header.sequence, count);
                assert_eq!(snapshot.header.center_sample, 2048 + count * 1024);
                assert!(!snapshot.header.silent && !snapshot.header.gap);
                assert_eq!(snapshot.raw_db.len(), 2049);
                assert_eq!(snapshot.levels.correlation, Some(-1.));
                if channel == Channel::Mid {
                    assert_eq!(snapshot.raw_db[85], DB_FLOOR);
                } else {
                    assert!((snapshot.raw_db[85] + 6.0206).abs() < 0.01);
                    assert!((snapshot.levels.peak_db + 6.0206).abs() < 0.01);
                    assert!((snapshot.levels.rms_db + 9.0309).abs() < 0.01);
                }
                count += 1;
            }
        }
        assert_eq!(count, 5);
    }
}

#[test]
fn waveform_preserves_impulse_and_clipping() {
    let mut dsp = Analyzer::new(AnalysisConfig::default()).unwrap();
    for i in 0..4096 {
        let x = if i == 21 { 1.8 } else { f32::NAN };
        if let Some(snapshot) = dsp.push(frame(i, x, x)).unwrap() {
            assert!(snapshot.levels.clipped);
            assert!(snapshot.waveform.contains(&[0., 1.8]));
            assert!(snapshot.raw_db.iter().all(|v| v.is_finite()));
        }
    }
}

#[test]
fn synthetic_loudness_vu_scope_and_reset() {
    let mut dsp = Analyzer::new(AnalysisConfig {
        extended: true,
        vu_reference_db: -23.,
        ..Default::default()
    })
    .unwrap();
    let amplitude = 10_f32.powf(-23. / 20.);
    let mut last = Levels::default();
    for i in 0..(48_000 * 4) {
        let x = amplitude * (std::f64::consts::TAU * i as f64 / 48.).sin() as f32;
        if let Some(snapshot) = dsp.push(frame(i, x, x)).unwrap() {
            last = snapshot.levels;
            if i < 19200 {
                assert_eq!(last.integrated_lufs, None);
                assert_eq!(last.momentary_lufs, None);
            }
            if i < 144000 {
                assert_eq!(last.short_term_lufs, None);
            }
            assert!(
                snapshot
                    .bands
                    .iter()
                    .all(|b| b.len() == snapshot.waveform.len())
            );
            assert_eq!(snapshot.stereo.len(), 2048);
            assert!(last.triggered && snapshot.scope.len() == 960);
            assert!(snapshot.scope[0] >= 0. && snapshot.scope[1] > snapshot.scope[0]);
        }
    }
    assert_eq!(last.correlation, Some(1.));
    assert!(last.vu.abs() < 0.1, "{last:?}");
    for value in [
        last.momentary_lufs,
        last.short_term_lufs,
        last.integrated_lufs,
        last.true_peak_db,
    ] {
        assert!((value.unwrap() + 23.).abs() < 0.2, "{last:?}");
    }
    assert!(last.lra.unwrap() < 0.2);
    dsp.reset();
    for i in 0..4096 {
        let x = if i % 2 == 0 { 0.005 } else { -0.005 };
        if let Some(snapshot) = dsp.push(frame(i, x, x)).unwrap() {
            assert!(snapshot.header.gap);
            assert_eq!(snapshot.levels.integrated_lufs, None);
            assert!(!snapshot.levels.triggered);
            assert!(snapshot.scope.is_empty());
            assert!(snapshot.levels.true_peak_db.unwrap() < -35.);
        }
    }
}

#[test]
fn invalid_config_rejected_before_switch() {
    let mut dsp = Analyzer::new(AnalysisConfig::default()).unwrap();
    for cfg in [
        AnalysisConfig {
            fft_size: 1000,
            ..Default::default()
        },
        AnalysisConfig {
            hop_size: 0,
            ..Default::default()
        },
        AnalysisConfig {
            release_ms: f32::NAN,
            ..Default::default()
        },
        AnalysisConfig {
            waveform_ms: u32::MAX,
            ..Default::default()
        },
    ] {
        assert!(dsp.configure(cfg).is_err());
    }
    for i in 0..4096 {
        assert_eq!(dsp.push(frame(i, 0., 0.)).unwrap().is_some(), i == 4095);
    }
}

fn wait(mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !done() {
        assert!(Instant::now() < deadline, "Timed out waiting for worker");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn worker_overflow_latest_ordered_gaps_and_visibility() {
    let cfg = AnalysisConfig {
        fft_size: 1024,
        hop_size: 128,
        ..Default::default()
    };
    let (mut tx, rx) = RingBuffer::new(16384);
    let mut worker = Worker::spawn(rx, cfg).unwrap();
    for i in 0..16384 {
        tx.push(frame(i, 0., 0.)).unwrap();
    }
    wait(|| worker.metrics().hops == 121);
    let stats = worker.metrics();
    assert_eq!(stats.dropped_snapshots, 120);
    assert_eq!(stats.dropped_columns, 57);
    assert_eq!(worker.latest().unwrap().header.sequence, 120);
    let mut count = 0;
    worker.drain_columns(|c| {
        assert_eq!(c.header.sequence, count);
        assert_eq!(c.db.len(), 513);
        count += 1;
    });
    assert_eq!(count, 64);
    for i in 16384..16512 {
        tx.push(frame(i, 0., 0.)).unwrap();
    }
    wait(|| worker.metrics().hops == 122);
    worker.drain_columns(|c| {
        assert!(c.header.gap);
        assert_eq!(c.header.sequence, 121);
        count += 1;
    });
    assert_eq!(count, 65);
    worker.set_visible(false);
    assert!(worker.latest().is_none());
    for i in 16512..19000 {
        tx.push(frame(i, 0., 0.)).unwrap();
    }
    wait(|| tx.slots() == 16384);
    assert_eq!(worker.metrics().hops, 122);
    worker.set_visible(true);
    worker.configure(AnalysisConfig::default()).unwrap();
    for i in 19000..23096 {
        tx.push(frame(i, 0., 0.)).unwrap();
    }
    wait(|| worker.latest().is_some());
    let snap = worker.latest().unwrap();
    assert!(snap.header.gap);
    assert_eq!(snap.raw_db.len(), 2049);
    assert_eq!(snap.header.sequence, 122);
    worker.shutdown();
    assert_eq!(worker.metrics().errors, 0);
}

#[test]
fn ten_ms_pulse_reaches_waveform_and_levels_before_long_fft_and_between_hops() {
    let cfg = AnalysisConfig {
        fft_size: 16_384,
        hop_size: 8_192,
        extended: true,
        ..Default::default()
    };
    let (mut tx, rx) = RingBuffer::new(16_384);
    let mut worker = Worker::spawn(rx, cfg).unwrap();
    worker.set_low_latency(true);
    let packet = |first: u64, n: usize, amplitude: f32| {
        (0..n)
            .map(|i| {
                let x = if i == n - 1 { amplitude } else { 0. };
                frame(first + i as u64, x, x)
            })
            .collect::<Vec<_>>()
    };

    // The worker receives exactly one 10 ms packet, far short of the 341 ms
    // FFT warmup. No additional source frame can be used to trigger a view.
    tx.push_entire_slice(&packet(0, 480, 0.5)).unwrap();
    wait(|| worker.latest().is_some());
    let preview = worker.latest().unwrap();
    assert_eq!(preview.header.latest_sample, 479);
    assert_eq!(preview.waveform_frames, 480);
    assert_eq!(preview.stereo.len(), 480);
    assert!(
        preview.raw_db.is_empty() && preview.smoothed_db.is_empty() && preview.peak_db.is_empty()
    );
    assert!((preview.levels.peak_db + 6.0206).abs() < 0.01);
    assert_eq!(preview.waveform.last().unwrap()[1], 0.5);
    for band in &preview.bands {
        assert_eq!(band.len(), preview.waveform.len());
        assert!(band.last().unwrap()[1] > 0.);
    }
    assert_eq!(worker.metrics().hops, 0);
    worker.drain_columns(|_| panic!("preview must not emit a spectral column"));

    tx.push_entire_slice(&packet(480, 16384 - 480, 0.)).unwrap();
    wait(|| worker.metrics().hops == 1);
    let first = worker.latest().unwrap().clone();
    assert_eq!(first.raw_db.len(), 8193);
    assert_eq!(first.header.center_sample, 8192);
    assert_eq!(first.header.latest_sample, 16383);
    tx.push_entire_slice(&packet(16384, 480, 1.)).unwrap();
    wait(|| {
        worker
            .latest()
            .is_some_and(|s| s.header.latest_sample == 16863)
    });
    let newer = worker.latest().unwrap();
    assert_eq!(newer.header.center_sample, first.header.center_sample);
    assert_eq!(newer.header.sequence, first.header.sequence);
    assert_eq!(newer.raw_db, first.raw_db);
    assert_eq!(newer.smoothed_db, first.smoothed_db);
    assert_eq!(newer.waveform.last().unwrap()[1], 1.);
    assert!(newer.levels.clipped);
    let mut columns = 0;
    worker.drain_columns(|c| {
        assert_eq!(c.header, first.header);
        columns += 1;
    });
    assert_eq!(columns, 1);

    // A gap must invalidate the cached FFT and all pre-gap samples before
    // the next preview, even when the stream format is unchanged.
    let mut after_gap = packet(16864, 480, 0.);
    after_gap[0].gap = true;
    tx.push_entire_slice(&after_gap).unwrap();
    wait(|| {
        worker
            .latest()
            .is_some_and(|s| s.header.latest_sample == 17343)
    });
    let after = worker.latest().unwrap();
    assert!(after.header.gap && after.header.silent);
    assert!(after.raw_db.is_empty());
    assert_eq!(after.levels.peak_db, DB_FLOOR);
    assert!(after.stereo.iter().all(|s| *s == [0., 0.]));
    assert_eq!(worker.metrics().hops, 1);
    assert_eq!(worker.metrics().errors, 0);
}

#[test]
fn simultaneous_mid_side_and_pan() {
    for (l, r, mid, side, pan) in [
        (0.5, 0.5, 0.5, 0., 0.),
        (0.5, -0.5, 0., 0.5, 0.),
        (-1., 0., -0.5, -0.5, -1.),
        (0., 1., 0.5, -0.5, 1.),
    ] {
        let mut dsp = Analyzer::new(AnalysisConfig {
            channel: Channel::Mid,
            secondary: Some(Channel::Side),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(Channel::Pan.mix(l, r), pan);
        let mut seen = false;
        for i in 0..4096 {
            if let Some(s) = dsp.push(frame(i, l, r)).unwrap() {
                assert!(!s.waveform.is_empty());
                assert_eq!(s.secondary.len(), s.waveform.len());
                assert!(s.waveform.iter().all(|v| *v == [mid, mid]));
                assert!(s.secondary.iter().all(|v| *v == [side, side]));
                seen = true;
            }
        }
        assert!(seen);
    }
}
