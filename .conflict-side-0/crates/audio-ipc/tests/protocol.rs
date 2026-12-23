use std::io::ErrorKind;

use audio_core::Frame;
use audio_ipc::{MAX_FRAMES, StreamReader, StreamWriter};

fn stereo(index: u64) -> Frame {
    Frame {
        epoch: 3,
        index,
        channels: 2,
        sample_rate: 48_000,
        left: 1.4,
        right: -0.25,
        timestamp_ns: Some(0),
        ..Frame::default()
    }
}

#[test]
fn exact_roundtrip_wrap_cross_packet_gap_and_format_reset() {
    let mut out = StreamWriter::new(Vec::new());
    out.send(&[stereo(u64::MAX), stereo(0)]).unwrap();
    out.send(&[stereo(13), stereo(14)]).unwrap();
    let mono = Frame {
        epoch: 4,
        sample_rate: 96_000,
        channels: 1,
        silent: true,
        ..Frame::default()
    };
    out.send(&[mono]).unwrap();
    let bytes = out.finish().unwrap();
    let mut input = StreamReader::new(bytes.as_slice());
    assert_eq!(
        input.receive().unwrap().unwrap(),
        &[stereo(u64::MAX), stereo(0)]
    );
    let second = input.receive().unwrap().unwrap();
    assert_eq!(
        second,
        &[
            Frame {
                gap: true,
                ..stereo(13)
            },
            stereo(14)
        ]
    );
    assert_eq!(
        input.receive().unwrap().unwrap(),
        &[Frame { gap: true, ..mono }]
    );
    assert!(input.receive().unwrap().is_none());
}

#[test]
fn reject_unbounded_partial_nonfinite_and_unknown_protocol_input() {
    let mut out = StreamWriter::new(Vec::new());
    out.send(&[stereo(1)]).unwrap();
    let encoded = out.finish().unwrap();
    for end in 1..encoded.len() {
        assert_eq!(
            StreamReader::new(&encoded[..end])
                .receive()
                .unwrap_err()
                .kind(),
            ErrorKind::UnexpectedEof
        );
    }
    for (offset, value) in [
        (0, 0),
        (4, 0xff),
        (6, 0),
        (7, 0xff),
        (36, 3),
        (37, 128),
        (38, 1),
    ] {
        let mut bytes = encoded.clone();
        bytes[offset] = value;
        assert_eq!(
            StreamReader::new(bytes.as_slice())
                .receive()
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidData
        );
    }
    let mut nan = encoded;
    nan[40..44].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(StreamReader::new(nan.as_slice()).receive().is_err());
}

#[test]
fn invalid_writer_batches_never_publish_partial_bytes() {
    let mut out = StreamWriter::new(Vec::new());
    assert!(out.send(&[]).is_err());
    assert!(out.send(&[stereo(1); MAX_FRAMES + 1]).is_err());
    for invalid in [
        Frame {
            channels: 1,
            ..stereo(2)
        },
        Frame {
            right: f32::NAN,
            ..stereo(2)
        },
        Frame {
            silent: true,
            ..stereo(2)
        },
        Frame {
            sample_rate: 44_100,
            ..stereo(2)
        },
    ] {
        assert!(out.send(&[stereo(1), invalid]).is_err());
    }
    assert!(out.finish().unwrap().is_empty());
}
