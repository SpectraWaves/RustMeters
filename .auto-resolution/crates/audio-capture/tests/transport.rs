use audio_capture::AudioSink;
use audio_core::{Format, FormatError, PacketTime};

#[test]
fn overflow_drops_complete_frames_marks_one_gap_and_preserves_sequence() {
    let (mut sink, mut rx) = AudioSink::new(13, Format::new(44_100, 2).unwrap(), 3);
    let time = PacketTime::default();
    assert!(rx.pop().is_err());
    assert_eq!(sink.try_push_frames(&[0i16; 4], time), Ok(2));
    assert_eq!(
        sink.try_push_frames(&[16_384i16, -16_384, 0, 1], time),
        Ok(1)
    );
    assert_eq!(sink.try_push_frames(&[0i16; 12], time), Ok(0));
    assert_eq!(sink.metrics().queue_depth, 3);
    for index in 0..3 {
        let frame = rx.pop().unwrap();
        assert_eq!(frame.index, index);
        assert_eq!(frame.epoch, 13);
        assert!(!frame.gap);
        if index == 2 {
            assert_eq!((frame.left, frame.right), (0.5, -0.5));
        }
    }
    assert_eq!(sink.try_push_frames(&[0.0f32; 4], time), Ok(2));
    let after_gap = rx.pop().unwrap();
    assert_eq!(after_gap.index, 10);
    assert!(after_gap.gap);
    assert!(rx.pop().unwrap().follows(&after_gap));
    let m = sink.metrics();
    assert_eq!((m.attempted, m.accepted, m.dropped, m.gaps), (12, 5, 7, 1));
}

#[test]
fn fractional_frames_are_rejected_and_nonfinite_samples_sanitized() {
    let (mut sink, mut rx) = AudioSink::new(1, Format::new(48_000, 2).unwrap(), 8);
    let time = PacketTime {
        timestamp_ns: Some(1_000_000),
        ..PacketTime::default()
    };
    assert_eq!(
        sink.try_push_frames(&[0f32; 3], time),
        Err(FormatError::IncompleteFrame)
    );
    assert!(rx.is_empty());
    assert_eq!(sink.metrics().errors, 1);
    assert_eq!(
        sink.try_push_frames(&[f32::NAN, 1.23, -2.0, f32::NEG_INFINITY], time),
        Ok(2)
    );
    let a = rx.pop().unwrap();
    let b = rx.pop().unwrap();
    assert!(a.gap && b.follows(&a));
    assert_eq!((a.left, a.right), (0.0, 1.23));
    assert_eq!((b.left, b.right), (-2.0, 0.0));
    assert_eq!(a.timestamp_ns, Some(1_000_000));
    assert_eq!(b.timestamp_ns, Some(1_020_833));
}

#[test]
fn empty_silent_and_mono_are_distinct() {
    let (mut sink, mut rx) = AudioSink::new(23, Format::new(96_000, 1).unwrap(), 2);
    let empty: [f32; 0] = [];
    assert_eq!(sink.try_push_frames(&empty, PacketTime::default()), Ok(0));
    assert!(sink.metrics().stale && rx.is_empty());
    sink.try_push_frames(&[0u16], PacketTime::default())
        .unwrap();
    let sample = rx.pop().unwrap();
    assert_eq!(
        (sample.channels, sample.left, sample.right),
        (1, -1.0, -1.0)
    );
    assert!(!sample.silent);
    sink.try_push_frames(
        &[0.8f32],
        PacketTime {
            silent: true,
            ..PacketTime::default()
        },
    )
    .unwrap();
    let silence = rx.pop().unwrap();
    assert!(silence.silent);
    assert_eq!((silence.left, silence.right), (0.0, 0.0));
    assert_eq!(sink.metrics().silent, 1);
    assert!(sink.metrics().last_silent);
}

#[test]
fn variable_packet_sizes_wrap_and_report_hardware_discontinuities() {
    for rate in [44_100, 48_000, 96_000] {
        let (mut sink, mut rx) = AudioSink::new(99, Format::new(rate, 2).unwrap(), 512);
        let mut index = 0u64;
        for (i, count) in [251, 13, 300, 221, 408, 500, 239, 17, 511]
            .into_iter()
            .enumerate()
        {
            if i == 4 {
                sink.discontinuity(176);
                index += 176;
            }
            let mut packet = [0.0; 1024];
            for (n, frame) in packet
                .as_chunks_mut::<2>()
                .0
                .iter_mut()
                .take(count)
                .enumerate()
            {
                frame[0] = (index + n as u64) as f32;
                frame[1] = -frame[0];
            }
            assert_eq!(
                sink.try_push_frames(&packet[..2 * count], PacketTime::default()),
                Ok(count)
            );
            for n in 0..count {
                let frame = rx.pop().unwrap();
                assert_eq!(frame.index, index);
                assert_eq!(frame.sample_rate, rate);
                assert_eq!(frame.gap, n == 0 && i == 4);
                assert_eq!(frame.left, index as f32);
                assert_eq!(frame.right, -(index as f32));
                index += 1;
            }
        }
        assert_eq!(sink.metrics().gaps, 1);
        assert_eq!(sink.metrics().dropped, 0);
    }
}
