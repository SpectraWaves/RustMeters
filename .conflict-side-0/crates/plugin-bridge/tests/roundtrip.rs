use std::{
    io::{self, Write},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use audio_core::{Format, PacketTime};
use audio_ipc::StreamReader;
use plugin_bridge::{Bridge, CAPACITY};

#[test]
fn planar_daw_tap_is_read_only_and_drains_all_batches_on_shutdown() {
    let format = Format::new(48_000, 2).unwrap();
    let mut bridge = Bridge::stream(Vec::new(), format, 17).unwrap();
    let left = [1.125; 1000];
    let right = [-0.5; 1000];
    let time = PacketTime {
        timestamp_ns: Some(100),
        ..PacketTime::default()
    };
    assert_eq!(
        bridge.process(&left, Some(&right), time).unwrap().accepted,
        1000
    );
    let bytes = bridge.finish().unwrap();
    let mut stream = StreamReader::new(bytes.as_slice());
    let mut count = 0;
    while let Some(batch) = stream.receive().unwrap() {
        for frame in batch {
            assert_eq!((frame.epoch, frame.index), (17, count as u64));
            assert_eq!((frame.left, frame.right), (left[count], right[count]));
            assert_eq!(frame.timestamp_ns, time.at_frame(count, 48_000));
            assert!(!frame.gap);
            count += 1;
        }
    }
    assert_eq!(count, 1000);
}

#[test]
fn mono_silence_and_incompatible_layout() {
    let mut bridge = Bridge::stream(Vec::new(), Format::new(44_100, 1).unwrap(), 2).unwrap();
    assert!(
        bridge
            .process(&[0.5], Some(&[0.5]), PacketTime::default())
            .is_err()
    );
    bridge
        .process(&[f32::NAN, 0.2], None, PacketTime::default())
        .unwrap();
    bridge
        .process(
            &[1.0],
            None,
            PacketTime {
                silent: true,
                ..PacketTime::default()
            },
        )
        .unwrap();
    let bytes = bridge.finish().unwrap();
    let mut stream = StreamReader::new(bytes.as_slice());
    let mut frames = Vec::new();
    while let Some(batch) = stream.receive().unwrap() {
        frames.extend_from_slice(batch);
    }
    assert!(frames[0].gap && frames[0].left == 0.0);
    assert_eq!((frames[1].left, frames[1].right), (0.2, 0.2));
    assert!(frames[2].silent && frames[2].right == 0.0);
}

struct SlowStream {
    ready: Option<mpsc::Sender<()>>,
    resume: mpsc::Receiver<()>,
    bytes: Vec<u8>,
}

impl Write for SlowStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if let Some(ready) = self.ready.take() {
            ready.send(()).unwrap();
            self.resume.recv_timeout(Duration::from_secs(5)).unwrap();
        }
        self.bytes.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn stalled_stream_never_blocks_host_and_marks_discontinuity() {
    let (ready, reaching_write) = mpsc::channel();
    let (resume, blocked) = mpsc::channel();
    let writer = SlowStream {
        ready: Some(ready),
        resume: blocked,
        bytes: Vec::new(),
    };
    let mut bridge = Bridge::stream(writer, Format::new(48_000, 1).unwrap(), 0).unwrap();
    let time = PacketTime::default();
    bridge.process(&[0.5], None, time).unwrap();
    reaching_write.recv_timeout(Duration::from_secs(5)).unwrap();
    let transfer = bridge.process(&[0.0; CAPACITY + 3], None, time).unwrap();
    assert_eq!((transfer.accepted, transfer.dropped), (CAPACITY, 3));
    resume.send(()).unwrap();
    let mut missing = 3;
    let deadline = Instant::now() + Duration::from_secs(5);
    while bridge.process(&[1.0], None, time).unwrap().accepted == 0 {
        missing += 1;
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(1));
    }
    let bytes = bridge.finish().unwrap().bytes;
    let mut stream = StreamReader::new(bytes.as_slice());
    let mut last = None;
    while let Some(batch) = stream.receive().unwrap() {
        last = batch.last().copied();
    }
    let frame = last.unwrap();
    assert_eq!(frame.index, (CAPACITY + 1 + missing) as u64);
    assert!(frame.gap);
    assert_eq!(frame.left, 1.0);
}

#[cfg(feature = "recording")]
#[test]
fn opt_in_wav_preserves_stereo_float_and_refuses_overwrite() {
    let format = Format::new(48_000, 2).unwrap();
    let path = std::env::temp_dir().join(format!("audio-meter-test-{}.wav", std::process::id()));
    let mut bridge = Bridge::record_wav(&path, format, 1).unwrap();
    bridge
        .process(&[1.2, 0.3], Some(&[-0.25, -0.4]), PacketTime::default())
        .unwrap();
    bridge.finish().unwrap();
    assert!(Bridge::record_wav(&path, format, 2).is_err());
    let mut file = hound::WavReader::open(&path).unwrap();
    assert_eq!(file.spec().sample_rate, 48_000);
    assert_eq!(file.spec().channels, 2);
    let samples = file
        .samples::<f32>()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    drop(file);
    std::fs::remove_file(path).unwrap();
    assert_eq!(samples, [1.2, -0.25, 0.3, -0.4]);
}
