use audio_capture::{
    Capture, DawBridgeProvider, Source, SourceAccessPolicy, SourceRegistry, State,
};
use audio_core::{Format, PacketTime};
use audio_ipc::discovery::{Instance, instances};
use plugin_bridge::Bridge;
use std::{
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

fn wait(mut condition: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(5);
    while !condition() {
        assert!(Instant::now() < end, "test timed out");
        thread::sleep(Duration::from_millis(5));
    }
}
fn make(rate: u32) -> (Bridge<()>, Instance) {
    let before: Vec<_> = instances().into_iter().map(|i| i.id).collect();
    let bridge = Bridge::discoverable(Format::new(rate, 2).unwrap()).unwrap();
    let instance = instances()
        .into_iter()
        .find(|i| !before.contains(&i.id))
        .unwrap();
    (bridge, instance)
}
fn capture(i: &Instance) -> (Capture, rtrb::Consumer<audio_core::Frame>) {
    let mut registry = SourceRegistry::empty();
    registry.register(Arc::new(DawBridgeProvider));
    let (capture, rx) =
        Capture::with_registry(registry, SourceAccessPolicy::AppAndDawOnly).unwrap();
    capture.start(Source::Vst3 {
        port: i.port,
        id: i.id.clone(),
        sample_rate: i.sample_rate,
    });
    wait(|| capture.status().state == State::Running);
    (capture, rx)
}

#[test]
fn simultaneous_instances_keep_samples_rates_and_discovery_separate() {
    let (mut a, ia) = make(44100);
    let (mut b, ib) = make(96000);
    assert_ne!(ia.id, ib.id);
    assert_ne!(ia.port, ib.port);
    let (mut ca, mut ra) = capture(&ia);
    let (mut cb, mut rb) = capture(&ib);
    a.process(&[0.125; 256], Some(&[-0.25; 256]), PacketTime::default())
        .unwrap();
    b.process(&[0.75; 256], Some(&[0.5; 256]), PacketTime::default())
        .unwrap();
    wait(|| !ra.is_empty() && !rb.is_empty());
    let fa = ra.pop().unwrap();
    let fb = rb.pop().unwrap();
    assert_eq!((fa.left, fa.right, fa.sample_rate), (0.125, -0.25, 44100));
    assert_eq!((fb.left, fb.right, fb.sample_rate), (0.75, 0.5, 96000));
    let start = Instant::now();
    ca.shutdown();
    cb.shutdown();
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "idle TCP reads must be cancellable"
    );
    a.finish().unwrap();
    b.finish().unwrap();
    assert!(!instances().iter().any(|i| i.id == ia.id || i.id == ib.id));
}
