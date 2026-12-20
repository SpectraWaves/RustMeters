use dsp_core::*;
use std::f64::consts::TAU;

fn transform(input: &[f32], window: Window) -> Vec<f32> {
    let mut plan = CalibratedFft::new(input.len(), window).unwrap();
    let mut db = vec![0.; plan.bins()];
    let (first, last) = input.split_at(7);
    plan.analyze(first, last, &mut db).unwrap();
    db
}

fn tone(n: usize, k: f64) -> Vec<f32> {
    (0..n)
        .map(|i| 0.5 * (TAU * k * i as f64 / n as f64).sin() as f32)
        .collect()
}

#[test]
fn amplitude_dc_nyquist_both_windows_all_sizes() {
    for window in [Window::Hann, Window::BlackmanHarris] {
        for n in [1024, 2048, 4096, 8192, 16384] {
            let alternating: Vec<_> = (0..n)
                .map(|i| if i % 2 == 0 { 0.5 } else { -0.5 })
                .collect();
            let values = [
                transform(&tone(n, 85.), window)[85],
                transform(&vec![0.5; n], window)[0],
                transform(&alternating, window)[n / 2],
            ];
            for value in values {
                assert!((value + 6.0206).abs() < 0.001, "{n} {window:?} {value}");
            }
        }
    }
    assert_eq!(bin_hz(85., 48000, 4096), 996.09375);
}

#[test]
fn silence_nonfinite_subnormal_and_above_full_scale() {
    let mut input = vec![1e-44; 1024];
    input[..3].copy_from_slice(&[f32::NAN, f32::INFINITY, f32::NEG_INFINITY]);
    assert!(
        transform(&input, Window::Hann)
            .iter()
            .all(|&db| db == DB_FLOOR)
    );
    assert!((transform(&vec![2.; 1024], Window::Hann)[0] - 6.0206).abs() < 0.001);
}

#[test]
fn off_bin_peak_estimator_and_two_tones() {
    let db = transform(&tone(4096, 85.25), Window::Hann);
    let (bin, peak) = estimate_peak(&db, 85).unwrap();
    assert!((bin - 85.25).abs() < 0.03);
    assert!((peak + 6.0206).abs() < 0.2);
    assert!(db[85] < -6.2);
    assert!(estimate_peak(&db, 0).is_none());
    assert!(estimate_peak(&db, db.len() - 1).is_none());
    assert!(estimate_peak(&[DB_FLOOR; 3], 1).is_none());
    let mut both = tone(4096, 60.);
    for (x, y) in both.iter_mut().zip(tone(4096, 68.)) {
        *x += 0.5 * y;
    }
    let db = transform(&both, Window::Hann);
    assert!((db[60] + 6.0206).abs() < 0.01 && (db[68] + 12.0412).abs() < 0.01);
}

#[test]
fn seeded_noise_matches_direct_dft_and_psd_integral() {
    let n = 64;
    let mut state = 123_u32;
    let samples: Vec<f32> = (0..n)
        .map(|_| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            state as i32 as f32 / 2147483648.
        })
        .collect();
    let window = Window::Hann;
    let mut fft = CalibratedFft::new(n, window).unwrap();
    let mut db = vec![0.; fft.bins()];
    let mut psd = vec![0.; fft.bins()];
    fft.analyze(&samples, &[], &mut db).unwrap();
    fft.psd(48000, &mut psd).unwrap();
    let mut power = 0.;
    for (k, &bin) in db.iter().enumerate() {
        let mut re = 0.;
        let mut im = 0.;
        for (i, &x) in samples.iter().enumerate() {
            let angle = TAU * i as f64 * k as f64 / n as f64;
            let sample = x as f64 * window.coefficient(i, n) as f64;
            re += sample * angle.cos();
            im -= sample * angle.sin();
            if k == 0 {
                power += sample * sample;
            }
        }
        let sided = if k == 0 || k == n / 2 { 1. } else { 2. };
        let amplitude = sided * re.hypot(im) / (n as f64 * 0.5);
        assert!((bin as f64 - 20. * amplitude.log10()).abs() < 0.001);
    }
    let integrated = psd.iter().sum::<f64>() * 48000. / n as f64;
    assert!((integrated - power / (n as f64 * 0.375)).abs() < 1e-6);
}

#[test]
fn stft_cadence_chirp_and_refill() {
    let mut stft = Stft::new(1024, 256, Window::Hann).unwrap();
    let mut outputs = vec![];
    for i in 0..4096 {
        let phase = 0.5 * TAU * (i as f64).powi(2) / 32768.;
        if let Some(db) = stft.push(phase.sin() as f32).unwrap() {
            let peak = db
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .unwrap()
                .0;
            outputs.push((i, peak));
        }
    }
    assert_eq!(outputs.len(), 13);
    assert_eq!(outputs[0].0, 1023);
    assert!(
        outputs
            .windows(2)
            .all(|w| w[1].0 - w[0].0 == 256 && w[1].1 > w[0].1)
    );
    stft.reset();
    assert_eq!(stft.until_next(), 1024);
    for _ in 0..1023 {
        assert!(stft.push(0.).unwrap().is_none());
    }
    assert_eq!(stft.push(0.).unwrap().unwrap(), &[DB_FLOOR; 513]);
}
