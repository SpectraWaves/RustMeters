use std::{
    net::{TcpListener, TcpStream},
    thread,
    time::{Duration, Instant},
};

use audio_capture::{
    Capture, ChannelRouting, Source, SourceAccessPolicy, SourceCategory, SourceRegistry, State,
};
use audio_core::Frame;
use audio_ipc::StreamWriter;

fn wait_until(mut check: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(8);
    while !check() {
        assert!(
            Instant::now() < deadline,
            "timeout waiting for capture worker"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
#[cfg(target_os = "linux")]
#[ignore = "Run via scripts/test-linux-monitor.sh with the private test sink"]
fn synthetic_application_stream() {
    let runtime = std::env::var("PULSE_RUNTIME_PATH").unwrap();
    assert_eq!(
        std::env::var("PULSE_SERVER").unwrap(),
        format!("unix:{runtime}/meter")
    );
    let devices = Capture::enumerate_with_policy(SourceAccessPolicy::AppAndDawOnly).unwrap();
    let source = devices
        .into_iter()
        .find(|d| matches!(d.source, Source::ApplicationStream { .. }))
        .unwrap();
    let (mut capture, mut rx) = Capture::new().unwrap();
    capture.start(source.source);
    wait_until(|| {
        while let Ok(frame) = rx.pop() {
            if frame.left.abs() > 0.001 {
                assert_eq!(frame.sample_rate, 48000);
                return true;
            }
        }
        false
    });
    capture.shutdown();
}

#[test]
fn one_shot_discovery_completes_without_opening_an_endpoint() {
    let devices = Capture::enumerate().unwrap();
    assert!(devices.iter().any(|d| d.source == Source::Demo));
    assert!(devices.iter().any(|d| d.source == Source::Input(None)));
    #[cfg(any(windows, target_os = "linux"))]
    assert!(devices.iter().any(|d| d.source == Source::Loopback(None)));
}

#[test]
fn no_implicit_capture_then_switch_source_stop_and_join() {
    let (mut capture, mut rx) = Capture::new().unwrap();
    assert!(rx.is_empty());
    assert_eq!(capture.status().state, State::Stopped);
    assert!(capture.devices().iter().any(|d| d.source == Source::Demo));
    capture.start(Source::Demo);
    wait_until(|| capture.status().state == State::Running && rx.slots() >= 2);
    let first = capture.status();
    assert_eq!((first.sample_rate, first.channels), (48_000, 2));
    assert_eq!(rx.pop().unwrap().index, 0);
    let second_sample = rx.pop().unwrap();
    assert_ne!(second_sample.left, 0.0);
    capture.refresh();
    capture.start(Source::Silence);
    wait_until(|| {
        let status = capture.status();
        while let Ok(frame) = rx.pop() {
            if frame.epoch != first.epoch {
                assert!(frame.silent);
                assert_eq!((frame.left, frame.right), (0.0, 0.0));
                if status.state == State::Running && status.epoch == frame.epoch {
                    return true;
                }
            }
        }
        false
    });
    capture.stop();
    wait_until(|| capture.status().state == State::Stopped);
    let before = capture.metrics().attempted;
    assert!(capture.metrics().stale);
    capture.shutdown();
    capture.shutdown();
    assert!(rx.is_abandoned());
    assert_eq!(capture.metrics().attempted, before);
}

#[test]
fn invalid_device_recovery_can_be_interrupted_by_source_switch() {
    let (mut capture, mut rx) = Capture::new().unwrap();
    capture.start(Source::Input(Some("invalid-device-id".into())));
    wait_until(|| capture.status().state == State::Recovering);
    assert!(!capture.status().detail.is_empty());
    assert!(capture.metrics().errors > 0);
    assert!(rx.is_empty());
    let failed_epoch = capture.status().epoch;
    capture.start(Source::Demo);
    wait_until(|| capture.status().state == State::Running && !rx.is_empty());
    assert!(rx.pop().unwrap().epoch > failed_epoch);
    capture.shutdown();
    assert!(rx.is_abandoned());
}

#[test]
fn overload_does_not_stall_shutdown() {
    let (mut capture, rx) = Capture::new().unwrap();
    capture.start(Source::Silence);
    wait_until(|| capture.metrics().dropped > 0);
    assert_eq!(rx.slots(), audio_capture::CAPACITY);
    assert_eq!(capture.metrics().gaps, 1);
    capture.shutdown();
    assert!(rx.is_abandoned());
}

#[test]
fn access_policy_restricts_enumeration_and_opening() {
    let input_only = Capture::enumerate_with_policy(SourceAccessPolicy::InputOnly).unwrap();
    assert!(!input_only.is_empty());
    assert!(
        input_only
            .iter()
            .all(|d| d.category == SourceCategory::AudioInput)
    );

    let daw_only = Capture::enumerate_with_policy(SourceAccessPolicy::AppAndDawOnly).unwrap();
    assert!(
        daw_only
            .iter()
            .any(|d| d.category == SourceCategory::DawBridge)
    );
    assert!(daw_only.iter().all(|d| matches!(
        d.category,
        SourceCategory::Application | SourceCategory::DawBridge
    )));

    let (mut capture, _rx) =
        Capture::with_registry(SourceRegistry::standard(), SourceAccessPolicy::InputOnly).unwrap();
    capture.start(Source::Demo);
    wait_until(|| matches!(capture.status().state, State::Recovering | State::Error));
    assert!(capture.status().detail.contains("restricted"));
    capture.shutdown();
}

#[test]
fn live_channel_routing_swaps_and_sums_without_restart() {
    let (mut capture, mut rx) = Capture::new().unwrap();
    capture.start(Source::Demo);
    wait_until(|| capture.status().state == State::Running && rx.slots() >= 32);
    let epoch = capture.status().epoch;

    capture.set_routing(ChannelRouting {
        left: 0,
        right: 1,
        mono: true,
    });
    // Drain pre-existing buffered frames and observe routed mono frames on the same epoch.
    wait_until(|| {
        let mut matched = 0usize;
        while let Ok(frame) = rx.pop() {
            if frame.epoch == epoch
                && (frame.left - frame.right).abs() < 1e-6
                && frame.left.abs() > 1e-4
            {
                matched += 1;
            }
        }
        matched >= 16
    });
    assert_eq!(capture.status().epoch, epoch);
    capture.shutdown();
}

#[test]
fn daw_bridge_streams_audio_ipc_packets_end_to_end() {
    // Pick an ephemeral free localhost port.
    let probe = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = probe.local_addr().unwrap().port();
    drop(probe);

    let (mut capture, mut rx) = Capture::new().unwrap();
    capture.start(Source::DawBridge { port });
    wait_until(|| capture.status().state == State::Running);

    let stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let mut writer = StreamWriter::new(stream);
    let frames: Vec<Frame> = (0..64)
        .map(|i| Frame {
            epoch: 1,
            index: i,
            sample_rate: 48_000,
            channels: 2,
            left: 0.75,
            right: -0.25,
            gap: i == 0,
            silent: false,
            timestamp_ns: Some(1_000 + i * 20_833),
        })
        .collect();
    writer.send(&frames).unwrap();
    let _ = writer.finish().unwrap();

    wait_until(|| {
        while let Ok(f) = rx.pop() {
            if (f.left - 0.75).abs() < 1e-5 && (f.right + 0.25).abs() < 1e-5 {
                return true;
            }
        }
        false
    });
    capture.shutdown();
}

#[test]
#[ignore = "Requires explicit local playback capture and a supported default output"]
#[cfg(windows)]
fn windows_loopback_hardware_smoke() {
    let (mut capture, mut rx) = Capture::new().unwrap();
    capture.start(Source::Loopback(None));
    wait_until(|| matches!(capture.status().state, State::Running | State::Error));
    let status = capture.status();
    assert_eq!(status.state, State::Running, "{}", status.detail);
    assert!((1..=2).contains(&status.channels));
    assert!(status.sample_rate > 0);
    wait_until(|| !rx.is_empty());
    let frame = rx.pop().unwrap();
    assert!(frame.left.is_finite() && frame.right.is_finite());
    assert_eq!(frame.sample_rate, status.sample_rate);
    capture.shutdown();
}

#[test]
#[ignore = "Requires explicit microphone permission and a supported default input"]
fn cpal_hardware_smoke() {
    let (mut capture, rx) = Capture::new().unwrap();
    capture.start(Source::Input(None));
    wait_until(|| matches!(capture.status().state, State::Running | State::Error));
    let status = capture.status();
    assert_eq!(status.state, State::Running, "{}", status.detail);
    wait_until(|| !rx.is_empty());
    capture.shutdown();
    assert!(rx.is_abandoned());
}
