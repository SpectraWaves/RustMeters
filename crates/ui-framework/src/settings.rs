use crate::{i18n::Strings, theme::*};
use analysis_engine::{Channel, Window};
use app_config::{Layout, Settings};
use egui::{Slider, Ui};
use render_engine::{Palette, Scale, SpectrumMode};

pub fn layout(ui: &mut Ui, t: &Strings, layout: &mut Layout) {
    egui::ComboBox::from_id_salt("layout")
        .selected_text(t.layout_label(*layout))
        .width(96.)
        .show_ui(ui, |ui| {
            for mode in [
                Layout::Studio,
                Layout::Stack,
                Layout::Spectrum,
                Layout::History,
                Layout::Waveform,
            ] {
                ui.selectable_value(layout, mode, t.layout_label(mode));
            }
        });
}

pub fn channel(ui: &mut Ui, t: &Strings, channel: &mut Channel) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.;
        for mode in [Channel::Left, Channel::Right, Channel::Mid, Channel::Side] {
            let hint = match mode {
                Channel::Left | Channel::Right => t.channel_label(mode).to_owned(),
                Channel::Mid => format!("{}  (L + R) / 2", t.channel_label(mode)),
                _ => format!("{}  (L - R) / 2", t.channel_label(mode)),
            };
            let short = match mode {
                Channel::Left => "L",
                Channel::Right => "R",
                Channel::Mid => "M",
                _ => "S",
            };
            ui.selectable_value(channel, mode, short)
                .on_hover_text(hint);
        }
    });
}

pub fn show(ui: &mut Ui, s: &mut Settings) {
    let t = Strings::for_settings(s);
    let a = &mut s.analysis;
    let v = &mut s.view;
    ui.set_min_width(305.);
    ui.colored_label(MINT, t.analysis);
    ui.horizontal(|ui| {
        ui.label(t.channel);
        channel(ui, t, &mut a.channel);
    });
    ui.horizontal(|ui| {
        ui.label("FFT");
        let divisor = a.fft_size / a.hop_size;
        egui::ComboBox::from_id_salt("size")
            .selected_text(a.fft_size.to_string())
            .width(78.)
            .show_ui(ui, |ui| {
                for n in [1024, 2048, 4096, 8192, 16384] {
                    ui.selectable_value(&mut a.fft_size, n, n.to_string());
                }
            });
        a.hop_size = a.fft_size / divisor;
        ui.label("Hop");
        egui::ComboBox::from_id_salt("hop")
            .selected_text(a.hop_size.to_string())
            .width(78.)
            .show_ui(ui, |ui| {
                for h in [a.fft_size / 8, a.fft_size / 4, a.fft_size / 2, a.fft_size] {
                    ui.selectable_value(&mut a.hop_size, h, h.to_string());
                }
            });
    });
    ui.horizontal(|ui| {
        ui.label(t.window);
        ui.selectable_value(&mut a.window, Window::Hann, "Hann");
        ui.selectable_value(&mut a.window, Window::BlackmanHarris, "Blackman-Harris");
    });
    ui.add(
        Slider::new(&mut a.attack_ms, 0.0..=5000.)
            .logarithmic(true)
            .text(t.attack),
    );
    ui.add(
        Slider::new(&mut a.release_ms, 0.0..=5000.)
            .logarithmic(true)
            .text(t.release),
    );
    ui.horizontal(|ui| {
        ui.label(t.mode_label);
        for mode in SpectrumMode::ALL {
            ui.selectable_value(&mut v.spectrum_mode, mode, t.spectrum_mode_label(mode));
        }
    });
    ui.add_enabled(
        v.spectrum_mode != SpectrumMode::Fft,
        Slider::new(&mut v.color_bars_opacity, 0.0..=1.0)
            .fixed_decimals(2)
            .text(t.opacity_label),
    );
    ui.checkbox(&mut v.peak_hold, t.peak_hold);
    ui.add_enabled(
        v.peak_hold,
        Slider::new(&mut a.hold_ms, 0.0..=10000.).text(t.hold),
    );
    ui.separator();
    ui.colored_label(MINT, t.display);
    ui.horizontal(|ui| {
        layout(ui, t, &mut s.layout);
        ui.selectable_value(&mut v.scale, Scale::Log, "Log");
        ui.selectable_value(&mut v.scale, Scale::Linear, "Linear");
    });
    ui.horizontal(|ui| {
        for p in [Palette::Aurora, Palette::Ember, Palette::Ice] {
            ui.selectable_value(&mut v.palette, p, format!("{p:?}"));
        }
    });
    ui.add(Slider::new(&mut v.gain_db, -48.0..=48.).text(t.visual_gain));
    ui.add(Slider::new(&mut v.floor_db, -160.0..=-20.).text(t.floor_db));
    ui.add(Slider::new(&mut v.ceiling_db, -12.0..=24.).text(t.ceiling_db));
    ui.add(Slider::new(&mut v.history_secs, 1.0..=30.).text(t.history_secs));
    ui.add(
        Slider::new(&mut a.waveform_ms, 10..=10000)
            .logarithmic(true)
            .text(t.waveform_ms),
    );
    ui.horizontal(|ui| {
        ui.label("FPS");
        for fps in [30, 60, 120] {
            ui.selectable_value(&mut s.fps, fps, fps.to_string());
        }
        ui.checkbox(&mut s.always_on_top, t.pin_on_top);
    });
    ui.checkbox(&mut s.vsync, t.vsync);
    ui.separator();
    ui.checkbox(&mut a.extended, t.stereo_scope_loudness);
    if a.extended {
        ui.checkbox(&mut v.multiband, t.three_band_waveform);
        ui.horizontal_wrapped(|ui| {
            ui.label("Stereometer");
            for style in render_engine::StereoStyle::ALL {
                ui.selectable_value(&mut v.stereo_style, style, t.stereo_style_label(style));
            }
        });
        ui.add(
            Slider::new(&mut v.stereo_width, 0.5..=2.0)
                .text(t.stereo_display_width)
                .suffix("×"),
        );
        ui.add(Slider::new(&mut a.vu_reference_db, -36.0..=0.).text(t.vu_ref_sine));
    } else {
        v.multiband = false;
    }
    ui.checkbox(&mut s.diagnostics, t.diagnostics);
    ui.separator();
    ui.small(t.shortcuts_1);
    ui.small(t.shortcuts_2);
    ui.small(t.settings_restart_note);
}
