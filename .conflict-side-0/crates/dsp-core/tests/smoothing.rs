use dsp_core::*;

#[test]
fn smoothing_invariant_to_analysis_step_and_separate_attack_release() {
    let mut slow = SpectrumDisplay::new(2, 100., 200., 80.);
    let mut fast = SpectrumDisplay::new(2, 100., 200., 80.);
    for state in [&mut slow, &mut fast] {
        state.update(&[-100., 0.], 0.);
    }
    slow.update(&[0., -100.], 100.);
    for _ in 0..10 {
        fast.update(&[0., -100.], 10.);
    }
    for (a, b) in slow.smoothed().iter().zip(fast.smoothed()) {
        assert!((a - b).abs() < 0.001);
    }
    assert!((slow.smoothed()[0] + 36.78794).abs() < 0.001);
    assert!((slow.smoothed()[1] + 39.34694).abs() < 0.001);
    assert!((slow.peaks()[1] + 0.48).abs() < 0.001);
    assert!((slow.peaks()[1] - fast.peaks()[1]).abs() < 0.001);
    fast.reset();
    fast.update(&[-10., -10.], 10.);
    assert_eq!(fast.peaks(), &[-10.; 2]);
}

#[test]
fn envelope_wrap_preserves_impulses_and_partial_bucket() {
    let mut envelope = Envelope::new(201, 10);
    let mut dest = Vec::new();
    for i in 0..402 {
        envelope.push(match i {
            10 => 10.,
            202 => 2.,
            401 => -3.,
            _ => 0.,
        });
    }
    envelope.write(&mut dest);
    assert_eq!(dest.len(), 10);
    assert_eq!(dest[0], [0., 2.]);
    assert_eq!(dest[9], [-3., 0.]);
    envelope.push(0.7);
    envelope.write(&mut dest);
    assert_eq!(dest[9], [0.7, 0.7]);
    assert_eq!(dest[8], [-3., 0.]);
}

#[test]
fn signal_statistics() {
    assert_eq!(Statistics::default().correlation(), None);
    let mut stats = Statistics::default();
    for i in 0..1024 {
        let x = 0.5 * (std::f32::consts::TAU * i as f32 / 64.).sin();
        stats.push(x, x, -x);
    }
    assert!((dbfs(stats.peak()) + 6.0206).abs() < 0.01);
    assert!((dbfs(stats.rms()) + 9.0309).abs() < 0.01);
    assert_eq!(stats.correlation(), Some(-1.));
}
