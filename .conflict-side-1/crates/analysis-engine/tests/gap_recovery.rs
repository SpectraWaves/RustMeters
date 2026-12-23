use analysis_engine::{AnalysisConfig, Analyzer};
use audio_core::Frame;
use dsp_core::DB_FLOOR;

fn packet(index: u64) -> Frame {
    Frame {
        epoch: 5,
        index,
        sample_rate: 48000,
        channels: 2,
        left: 1.,
        right: 1.,
        ..Default::default()
    }
}

#[test]
fn reset_and_refill_on_gap_epoch_rate_layout_or_sequence_break() {
    for kind in 0..5 {
        let mut dsp = Analyzer::new(AnalysisConfig::default()).unwrap();
        for i in 0..4096 {
            dsp.push(packet(i)).unwrap();
        }
        for i in 0..4096 {
            let mut frame = packet(4096 + i);
            match kind {
                0 => frame.gap = i == 0,
                1 => frame.epoch = 6,
                2 => frame.sample_rate = 96000,
                3 => frame.channels = 1,
                _ => frame.index += 20,
            }
            frame.silent = true;
            let result = dsp.push(frame).unwrap();
            assert_eq!(result.is_some(), i == 4095);
            if let Some(snapshot) = result {
                assert_eq!(snapshot.header.generation, 2);
                assert_eq!(snapshot.waveform_frames, 4096);
                assert_eq!(snapshot.header.epoch, frame.epoch);
                assert_eq!(snapshot.header.sample_rate, frame.sample_rate);
                assert!(snapshot.header.gap && snapshot.header.silent);
                assert_eq!(snapshot.levels.correlation, None);
                assert_eq!(snapshot.levels.peak_db, DB_FLOOR);
                assert!(snapshot.peak_db.iter().all(|&x| x == DB_FLOOR));
                assert!(snapshot.waveform.iter().all(|&x| x == [0., 0.]));
            }
        }
        assert_eq!(dsp.gaps(), 1);
    }
}

#[test]
fn wrap_and_invalid_source() {
    let mut dsp = Analyzer::new(AnalysisConfig::default()).unwrap();
    assert!(dsp.push(Frame::default()).is_err());
    for i in 0..4096 {
        let f = packet((u64::MAX - 2047).wrapping_add(i));
        if let Some(s) = dsp.push(f).unwrap() {
            assert_eq!(s.header.center_sample, 0);
            assert!(!s.header.gap);
        }
    }
    assert_eq!(dsp.gaps(), 0);
}
