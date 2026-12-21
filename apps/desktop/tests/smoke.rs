use analysis_engine::{AnalysisConfig, Worker};
use audio_capture::{Capture, Source, State};
use std::{
    thread,
    time::{Duration, Instant},
};

#[test]
fn malformed_parameters_rejected_before_window_or_capture() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_desktop"))
        .args(["--seconds", "2", "--fft", "1500"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("FFT size"));
}

#[test]
fn synthetic_capture_through_worker_and_ui() {
    let (mut capture, rx) = Capture::new().unwrap();
    let mut worker = Worker::spawn(rx, AnalysisConfig::default()).unwrap();
    let mut settings = app_config::Settings {
        floating: false,
        ..Default::default()
    };
    let mut controls = ui_framework::Controls::default();
    let ctx = egui::Context::default();
    ui_framework::apply_theme(&ctx);
    let mut last_epoch = 0;
    for source in [Source::Demo, Source::Silence] {
        capture.start(source.clone());
        controls.source = source.clone();
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut last_column = None;
        loop {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(5));
            let status = capture.status();
            if status.state != State::Running || status.epoch == last_epoch {
                continue;
            }
            worker.drain_columns(|c| {
                if c.header.epoch == status.epoch {
                    assert_eq!(c.db.len(), 2049);
                    last_column = Some(c.header.sequence);
                }
            });
            let dsp = worker.metrics();
            let Some(frame) = worker.latest().filter(|s| s.header.epoch == status.epoch) else {
                continue;
            };
            if last_column != Some(frame.header.sequence) {
                continue;
            }
            assert_eq!(frame.header.silent, source == Source::Silence);
            let devices = capture.device_snapshot();
            let data = ui_framework::Dashboard {
                status: &status,
                active: true,
                frozen: false,
                devices: &devices,
                presets: &[],
                snapshot: Some(frame),
                history_seconds: 10.,
                audio: capture.metrics(),
                dsp,
                fps: 60.,
                diagnostics: "",
                notice: "",
                display: app_config::ResolvedDpi::default(),
                monitors: &[],
            };
            for scale in [1.0, 1.5, 2.0] {
                let mut input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280., 720.),
                    )),
                    ..Default::default()
                };
                input
                    .viewports
                    .get_mut(&egui::ViewportId::ROOT)
                    .unwrap()
                    .native_pixels_per_point = Some(scale);
                let output = ctx.run_ui(input, |ui| {
                    let out = controls.show(ui, &mut settings, &data);
                    assert!(out.action.is_none());
                    for r in [
                        out.plots.spectrum,
                        out.plots.spectrogram,
                        out.plots.waveform,
                    ] {
                        assert!(r.width > 400. * scale && r.height > 50. * scale);
                        assert!(r.x + r.width <= 1280. * scale && r.y + r.height <= 720. * scale);
                    }
                    ui.fonts_mut(|fonts| {
                        assert!(fonts.glyph_width(&egui::FontId::proportional(14.), 'M') > 1.)
                    });
                });
                assert!(!output.shapes.is_empty());
                output.drop_without_applying_deltas();
            }
            last_epoch = status.epoch;
            break;
        }
    }
    capture.shutdown();
    worker.shutdown();
    assert_eq!(worker.metrics().errors, 0);
}

#[test]
fn floating_strip_and_settings_drawer_render_cleanly() {
    let (mut capture, rx) = Capture::new().unwrap();
    let mut settings = app_config::Settings::default();
    assert!(settings.floating);
    settings.analysis.channel = analysis_engine::Channel::Mid;
    settings.waveform.channel_2 = app_config::Channel2::Side;
    let mut worker = Worker::spawn(rx, settings.analysis_config()).unwrap();
    worker.set_low_latency(true);
    let mut controls = ui_framework::Controls::default();
    let ctx = egui::Context::default();
    ui_framework::apply_theme(&ctx);

    capture.start(Source::Demo);
    controls.source = Source::Demo;
    let deadline = Instant::now() + Duration::from_secs(5);
    let frame = loop {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(5));
        let status = capture.status();
        if status.state != State::Running {
            continue;
        }
        if let Some(f) = worker.latest().filter(|s| s.header.epoch == status.epoch) {
            break f.clone();
        }
    };
    let status = capture.status();
    let devices = capture.device_snapshot();
    let data = ui_framework::Dashboard {
        status: &status,
        active: true,
        frozen: false,
        devices: &devices,
        presets: &[],
        snapshot: Some(&frame),
        history_seconds: 4.,
        audio: capture.metrics(),
        dsp: worker.metrics(),
        fps: 60.,
        diagnostics: "",
        notice: "",
        display: app_config::ResolvedDpi::default(),
        monitors: &[],
    };

    for (open, height) in [(false, 136.), (true, 501.)] {
        controls.settings_open = open;
        for scale in [1.0, 1.5, 2.0] {
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1180., height),
                )),
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(scale);
            let output = ctx.run_ui(input, |ui| {
                let out = controls.show(ui, &mut settings, &data);
                assert!(out.action.is_none());
                assert!(out.plots.waveform.width > 800. * scale);
                assert!(out.plots.waveform.height >= 60. * scale);
                assert!(out.plots.waveform.height <= 100. * scale);
            });
            assert!(!output.shapes.is_empty());
            output.drop_without_applying_deltas();
        }
    }

    // Enable all modules and confirm every GPU plot gets a valid viewport.
    for kind in app_config::ModuleKind::ALL {
        settings.modules.set_enabled(kind, true);
    }
    controls.settings_open = true;
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280., 501.),
        )),
        ..Default::default()
    };
    let output = ctx.run_ui(input, |ui| {
        let out = controls.show(ui, &mut settings, &data);
        for vp in [
            out.plots.waveform,
            out.plots.spectrum,
            out.plots.spectrogram,
            out.plots.scope,
            out.plots.stereo,
        ] {
            assert!(vp.width > 40. && vp.height > 40., "bad viewport: {vp:?}");
        }
    });
    assert!(!output.shapes.is_empty());
    output.drop_without_applying_deltas();

    capture.shutdown();
    worker.shutdown();
    assert_eq!(worker.metrics().errors, 0);
}

#[test]
fn responsive_dpi_renders_cleanly_from_800x600_through_8k_and_tv() {
    let (mut capture, rx) = Capture::new().unwrap();
    let mut settings = app_config::Settings::default();
    let mut worker = Worker::spawn(rx, settings.analysis_config()).unwrap();
    worker.set_low_latency(true);
    let mut controls = ui_framework::Controls::default();
    let ctx = egui::Context::default();
    ui_framework::apply_theme(&ctx);

    capture.start(Source::Demo);
    let deadline = Instant::now() + Duration::from_secs(5);
    let frame = loop {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(5));
        let status = capture.status();
        if status.state == State::Running
            && let Some(f) = worker.latest().filter(|s| s.header.epoch == status.epoch)
        {
            break f.clone();
        }
    };
    let status = capture.status();
    let devices = capture.device_snapshot();

    let profiles = [
        ("800x600 SVGA", 800, 600, 1.0, app_config::DpiMode::Auto),
        ("800x600 @125%", 800, 600, 1.25, app_config::DpiMode::Auto),
        ("1280x720 HD", 1280, 720, 1.0, app_config::DpiMode::Auto),
        ("1280x720 @125%", 1280, 720, 1.25, app_config::DpiMode::Auto),
        ("1366x768 Laptop", 1366, 768, 1.0, app_config::DpiMode::Auto),
        ("1440x900 Laptop", 1440, 900, 1.0, app_config::DpiMode::Auto),
        ("1920x1080 FHD", 1920, 1080, 1.0, app_config::DpiMode::Auto),
        (
            "1920x1080 Laptop 125%",
            1920,
            1080,
            1.25,
            app_config::DpiMode::Auto,
        ),
        ("2560x1440 QHD", 2560, 1440, 1.25, app_config::DpiMode::Auto),
        (
            "3840x2160 4K Unscaled",
            3840,
            2160,
            1.0,
            app_config::DpiMode::Auto,
        ),
        (
            "3840x2160 4K @200%",
            3840,
            2160,
            2.0,
            app_config::DpiMode::Auto,
        ),
        ("3840x2160 4K TV", 3840, 2160, 1.5, app_config::DpiMode::Tv),
        ("5120x2880 5K", 5120, 2880, 2.0, app_config::DpiMode::Auto),
        (
            "7680x4320 8K Unscaled",
            7680,
            4320,
            1.0,
            app_config::DpiMode::Auto,
        ),
        (
            "7680x4320 8K @300%",
            7680,
            4320,
            3.0,
            app_config::DpiMode::Auto,
        ),
        (
            "7680x4320 8K TV 400%",
            7680,
            4320,
            2.0,
            app_config::DpiMode::Tv,
        ),
    ];

    for (label, phys_w, phys_h, os_scale, mode) in profiles {
        let mon = app_config::MonitorInfo::new(phys_w, phys_h, os_scale);
        let resolved = mon.resolve(mode, 1.0);
        settings.dpi_mode = mode;
        let (bw, bh) = resolved.recommended_bar_size();
        settings.strip_width = bw;
        settings.strip_height = bh;

        let data = ui_framework::Dashboard {
            status: &status,
            active: true,
            frozen: false,
            devices: &devices,
            presets: &[],
            snapshot: Some(&frame),
            history_seconds: 4.,
            audio: capture.metrics(),
            dsp: worker.metrics(),
            fps: 60.,
            diagnostics: "",
            notice: "",
            display: resolved,
            monitors: &[],
        };

        for expanded in [false, true] {
            controls.settings_open = expanded;
            let (ui_w, ui_h) = if expanded {
                resolved.fit_expanded_drawer(bw, bh)
            } else {
                (bw, bh)
            };
            let (win_pw, win_ph) = resolved.full_width_bar_physical(ui_h, 16384);
            assert_eq!(
                win_pw, phys_w,
                "{label} expanded={expanded}: bar width {win_pw} must equal full monitor width {phys_w}"
            );
            assert!(
                win_ph <= phys_h,
                "{label} expanded={expanded}: height {win_ph} exceeds {phys_h}"
            );

            ctx.set_zoom_factor(resolved.egui_zoom);
            // egui commits `set_zoom_factor` at end of pass; run a settle pass when zoom changes.
            for pass in 0..2 {
                let mut input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(ui_w as f32, ui_h as f32),
                    )),
                    ..Default::default()
                };
                input
                    .viewports
                    .get_mut(&egui::ViewportId::ROOT)
                    .unwrap()
                    .native_pixels_per_point = Some(resolved.os_scale);

                let output = ctx.run_ui(input, |ui| {
                    let out = controls.show(ui, &mut settings, &data);
                    if pass == 1 {
                        let wf = out.plots.waveform;
                        assert!(
                            wf.width > 100. && wf.height >= 40.,
                            "{label}: bad waveform {wf:?}"
                        );
                        assert!(
                            wf.x + wf.width <= win_pw as f32 + 2.0
                                && wf.y + wf.height <= win_ph as f32 + 2.0,
                            "{label}: waveform {wf:?} out of {win_pw}x{win_ph}"
                        );
                    }
                });
                assert!(!output.shapes.is_empty(), "{label}: empty UI");
                output.drop_without_applying_deltas();
            }
        }
    }

    capture.shutdown();
    worker.shutdown();
    assert_eq!(worker.metrics().errors, 0);
}

#[test]
fn tiny_and_transient_sizes_never_panic_during_monitor_transition() {
    let mut settings = app_config::Settings::default();
    let mut controls = ui_framework::Controls::default();
    let ctx = egui::Context::default();
    ui_framework::apply_theme(&ctx);
    let status = audio_capture::Status::default();
    let data = ui_framework::Dashboard {
        status: &status,
        active: false,
        frozen: false,
        devices: &[],
        presets: &[],
        snapshot: None,
        history_seconds: 4.,
        audio: audio_capture::Metrics::default(),
        dsp: analysis_engine::Metrics::default(),
        fps: 60.,
        diagnostics: "",
        notice: "",
        display: app_config::ResolvedDpi::default(),
        monitors: &[],
    };

    for (w, h) in [
        (1.0_f32, 1.0_f32),
        (32.0, 24.0),
        (120.0, 40.0),
        (206.4, 36.0),
        (247.2, 48.0),
        (320.0, 48.0),
        (800.0, 96.0),
        (1920.0, 136.0),
    ] {
        for expanded in [false, true] {
            controls.settings_open = expanded;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(w, h),
                )),
                ..Default::default()
            };
            let output = ctx.run_ui(input, |ui| {
                let _ = controls.show(ui, &mut settings, &data);
            });
            output.drop_without_applying_deltas();
        }
    }
}
