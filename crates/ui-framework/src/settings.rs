use crate::theme::*;
use analysis_engine::{Channel, Window};
use app_config::{Layout, Settings};
use egui::{Slider, Ui};
use render_engine::{Palette, Scale};

pub fn layout(ui: &mut Ui, layout: &mut Layout) {
    egui::ComboBox::from_id_salt("layout")
        .selected_text(format!("{layout:?}"))
        .width(96.)
        .show_ui(ui, |ui| {
            for mode in [
                Layout::Studio,
                Layout::Stack,
                Layout::Spectrum,
                Layout::History,
                Layout::Waveform,
            ] {
                ui.selectable_value(layout, mode, format!("{mode:?}"));
            }
        });
}

pub fn channel(ui: &mut Ui, channel: &mut Channel) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.;
        for (mode, label, hint) in [
            (Channel::Left, "L", "Left"),
            (Channel::Right, "R", "Right"),
            (Channel::Mid, "M", "Mid  (L + R) / 2"),
            (Channel::Side, "S", "Side  (L - R) / 2"),
        ] {
            ui.selectable_value(channel, mode, label)
                .on_hover_text(hint);
        }
    });
}

pub fn show(ui: &mut Ui, s: &mut Settings) {
    let a = &mut s.analysis;
    let v = &mut s.view;
    ui.set_min_width(305.);
    ui.colored_label(MINT, "ANALYSIS");
    ui.horizontal(|ui| {
        ui.label("Channel");
        channel(ui, &mut a.channel);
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
        ui.label("Window");
        ui.selectable_value(&mut a.window, Window::Hann, "Hann");
        ui.selectable_value(&mut a.window, Window::BlackmanHarris, "Blackman-Harris");
    });
    ui.add(
        Slider::new(&mut a.attack_ms, 0.0..=5000.)
            .logarithmic(true)
            .text("Attack (ms)"),
    );
    ui.add(
        Slider::new(&mut a.release_ms, 0.0..=5000.)
            .logarithmic(true)
            .text("Release (ms)"),
    );
    ui.checkbox(&mut v.peak_hold, "Peak hold");
    ui.add_enabled(
        v.peak_hold,
        Slider::new(&mut a.hold_ms, 0.0..=10000.).text("Hold (ms)"),
    );
    ui.separator();
    ui.colored_label(MINT, "DISPLAY");
    ui.horizontal(|ui| {
        layout(ui, &mut s.layout);
        ui.selectable_value(&mut v.scale, Scale::Log, "Log");
        ui.selectable_value(&mut v.scale, Scale::Linear, "Linear");
    });
    ui.horizontal(|ui| {
        for p in [Palette::Aurora, Palette::Ember, Palette::Ice] {
            ui.selectable_value(&mut v.palette, p, format!("{p:?}"));
        }
    });
    ui.add(Slider::new(&mut v.gain_db, -48.0..=48.).text("Visual gain (dB)"));
    ui.add(Slider::new(&mut v.floor_db, -160.0..=-20.).text("Floor (dB)"));
    ui.add(Slider::new(&mut v.ceiling_db, -12.0..=24.).text("Ceiling (dB)"));
    ui.add(Slider::new(&mut v.history_secs, 1.0..=30.).text("History (s)"));
    ui.add(
        Slider::new(&mut a.waveform_ms, 10..=10000)
            .logarithmic(true)
            .text("Waveform (ms)"),
    );
    ui.horizontal(|ui| {
        ui.label("FPS");
        for fps in [30, 60, 120] {
            ui.selectable_value(&mut s.fps, fps, fps.to_string());
        }
        ui.checkbox(&mut s.always_on_top, "Pin on top");
    });
    ui.separator();
    ui.checkbox(&mut a.extended, "Stereo, scope and loudness");
    if a.extended {
        ui.checkbox(&mut v.multiband, "Three-band waveform");
        ui.horizontal_wrapped(|ui| {
            ui.label("Stereometer");
            for style in render_engine::StereoStyle::ALL {
                ui.selectable_value(&mut v.stereo_style, style, format!("{style:?}"));
            }
        });
        ui.add(
            Slider::new(&mut v.stereo_width, 0.5..=2.0)
                .text("Stereo display width")
                .suffix("×"),
        );
        ui.add(Slider::new(&mut a.vu_reference_db, -36.0..=0.).text("0 VU (dBFS sine)"));
    } else {
        v.multiband = false;
    }
    ui.checkbox(&mut s.diagnostics, "Diagnostics");
    ui.separator();
    ui.small("Space  Start / stop     F  Freeze     R  Reset");
    ui.small("D  Diagnostics     P  Pin     S  Settings");
    ui.small("Changing analysis settings restarts measurement.");
}
