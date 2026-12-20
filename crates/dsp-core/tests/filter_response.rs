#![cfg(feature = "filters")]
use dsp_core::Crossover;

#[test]
fn sweep_checks_bands_and_summed_amplitude() {
    for rate in [44100, 48000, 96000] {
        for frequency in [50., 200., 800., 2500., 10000., 19000.] {
            let mut filters = Crossover::new(rate, 200., 2500.).unwrap();
            let mut energy = [0.; 4];
            for i in 0..rate / 5 {
                let x = (std::f64::consts::TAU * frequency * i as f64 / rate as f64).sin();
                let [l, m, h] = filters.push(x as f32);
                if i >= rate / 10 {
                    for (sum, v) in energy.iter_mut().zip([l, m, h, l + m + h]) {
                        *sum += (v as f64).powi(2);
                    }
                }
            }
            let gain = energy.map(|sum| (sum * 20. / rate as f64).sqrt());
            assert!((gain[3] - 1.).abs() < 0.002, "{rate} {frequency} {gain:?}");
            match frequency as u32 {
                50 => assert!(gain[0] > 0.99),
                200 => assert!((gain[0] - 0.5).abs() < 0.01 && (gain[1] - 0.5).abs() < 0.01),
                800 => assert!(gain[1] > 0.98),
                2500 => assert!((gain[1] - 0.5).abs() < 0.01 && (gain[2] - 0.5).abs() < 0.01),
                _ => assert!(gain[2] > 0.99),
            }
        }
    }
}

#[test]
fn impulse_stability_and_cutoff_validation() {
    assert!(Crossover::new(48000, 200., 24000.).is_err());
    assert!(Crossover::new(48000, 1000., 100.).is_err());
    let mut filters = Crossover::new(48000, 200., 2500.).unwrap();
    filters.push(1.);
    for _ in 0..4800 {
        assert!(filters.push(0.).iter().all(|x| x.is_finite()));
    }
    assert!(filters.push(0.).iter().all(|x| x.abs() < 1e-10));
}
