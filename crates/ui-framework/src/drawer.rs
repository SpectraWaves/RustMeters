use crate::{
    Action, Controls, Dashboard,
    chrome::{grid_pill, paint_link_icon, pill, speed_slider, toggle_switch},
    theme::ThemePalette,
};
use analysis_engine::{Channel, Window};
use app_config::{
    Channel2, DpiMode, Loudness, ModuleKind, Settings, SourceAccessMode, ThemeName,
    WaveformHistory,
};
use audio_capture::{Source, SourceCategory, State};
use egui::{
    Align2, CornerRadius, FontId, Frame, Margin, Rect, RichText, ScrollArea, Sense, Stroke, Ui,
    pos2, vec2,
};
use render_engine::{Palette, Scale, WaveformColorMode};

fn section_title(ui: &mut Ui, title: &str, pal: ThemePalette) {
    ui.label(
        RichText::new(title)
            .font(FontId::monospace(11.5))
            .color(pal.accent),
    );
}

fn muted_label(ui: &mut Ui, text: &str, pal: ThemePalette) {
    ui.label(
        RichText::new(text)
            .font(FontId::monospace(11.0))
            .color(pal.muted),
    );
}

fn card_frame(pal: ThemePalette) -> Frame {
    Frame::new()
        .fill(pal.card_bg)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(2))
        .inner_margin(Margin::symmetric(10, 8))
}

fn footer_btn(ui: &mut Ui, label: &str, active: bool, pal: ThemePalette) -> egui::Response {
    let font = FontId::monospace(11.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), pal.text);
    let desired = vec2(galley.size().x + 18.0, 24.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    if ui.is_rect_visible(rect) {
        let bg = if active {
            pal.accent
        } else if resp.hovered() {
            pal.control_hover
        } else {
            pal.control_bg
        };
        let fg = if active { pal.accent_text } else { pal.text };
        ui.painter().rect_filled(rect, CornerRadius::same(2), bg);
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, font, fg);
    }
    resp
}

impl Controls {
    pub(crate) fn show_drawer(
        &mut self,
        ui: &mut Ui,
        drawer_rect: Rect,
        s: &mut Settings,
        data: &Dashboard<'_>,
        pal: ThemePalette,
        action: &mut Option<Action>,
    ) {
        ui.painter().rect_filled(drawer_rect, 0.0, pal.drawer_bg);
        ui.painter().hline(
            drawer_rect.x_range(),
            drawer_rect.top(),
            Stroke::new(1.0, pal.border),
        );

        let footer_h = 34.0;
        let content_rect = Rect::from_min_max(
            drawer_rect.min + vec2(8.0, 6.0),
            pos2(drawer_rect.right() - 8.0, drawer_rect.bottom() - footer_h - 4.0),
        );
        let footer_rect = Rect::from_min_max(
            pos2(drawer_rect.left() + 8.0, drawer_rect.bottom() - footer_h),
            pos2(drawer_rect.right() - 8.0, drawer_rect.bottom() - 4.0),
        );

        // Main scrollable settings content
        let mut content_ui = ui.new_child(egui::UiBuilder::new().max_rect(content_rect));
        content_ui.set_clip_rect(content_rect);
        ScrollArea::vertical()
            .id_salt("drawer_vscroll")
            .auto_shrink([false, false])
            .show(&mut content_ui, |ui| {
                // Optional inline Help / Licenses / Diagnostics view
                if self.show_help {
                    self.show_help_card(ui, pal);
                    ui.add_space(6.0);
                }
                if self.show_licenses {
                    self.show_licenses_card(ui, pal);
                    ui.add_space(6.0);
                }
                if s.diagnostics {
                    self.show_diagnostics_card(ui, data, pal);
                    ui.add_space(6.0);
                }

                // ROW 1: Active module-specific settings cards side-by-side (Screenshot 1 top)
                let active_modules = s.modules.active();
                if !active_modules.is_empty() {
                    ScrollArea::horizontal()
                        .id_salt("drawer_modules_hscroll")
                        .show(ui, |ui| {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                for kind in active_modules {
                                    match kind {
                                        ModuleKind::Waveform => {
                                            self.waveform_card(ui, s, pal);
                                        }
                                        ModuleKind::Loudness => {
                                            self.loudness_card(ui, s, data, pal, action);
                                        }
                                        ModuleKind::Spectrum => {
                                            self.spectrum_card(ui, s, pal);
                                        }
                                        ModuleKind::Spectrogram => {
                                            self.spectrogram_card(ui, s, pal);
                                        }
                                        ModuleKind::Oscilloscope => {
                                            self.scope_card(ui, s, pal);
                                        }
                                        ModuleKind::Stereometer => {
                                            self.stereo_card(ui, data, pal);
                                        }
                                        ModuleKind::Vu => {
                                            self.vu_card(ui, s, data, pal);
                                        }
                                    }
                                }
                            });
                        });
                    ui.add_space(8.0);
                }

                // ROW 2: Enable/Disable Modules | Theme | Color Map | Audio Source | Display & DPI
                ScrollArea::horizontal()
                    .id_salt("drawer_global_hscroll")
                    .show(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            self.modules_card(ui, s, pal);
                            self.theme_card(ui, s, pal);
                            self.colormap_card(ui, s, pal);
                            self.audio_source_card(ui, s, data, pal, action);
                            self.display_dpi_card(ui, s, data, pal, action);
                        });
                    });
            });

        // ROW 3: Bottom Footer Bar (Screenshot 1 bottom)
        let mut footer_ui = ui.new_child(egui::UiBuilder::new().max_rect(footer_rect));
        footer_ui.set_clip_rect(footer_rect);
        footer_ui.horizontal_centered(|ui| {
            // Left side: status + sample rate + FPS selector + Diagnostics
            let (st_col, st_txt) = match data.status.state {
                State::Error => (pal.clip, "ERROR"),
                State::Running if data.frozen => (pal.warn, "PAUSED"),
                State::Running if data.audio.stale => (pal.warn, "WAIT"),
                State::Running if data.audio.last_silent => (pal.muted, "SILENT"),
                State::Running => (pal.live, "LIVE"),
                State::Recovering => (pal.warn, "RETRY"),
                State::Starting | State::Reconfiguring => (pal.warn, "OPEN"),
                State::Stopped => (pal.muted, "STOPPED"),
            };
            ui.label(
                RichText::new(st_txt)
                    .font(FontId::monospace(11.0))
                    .strong()
                    .color(st_col),
            )
            .on_hover_text(&data.status.detail);

            if data.status.sample_rate > 0 {
                muted_label(
                    ui,
                    &format!("{}Hz {}ch", data.status.sample_rate, data.status.channels),
                    pal,
                );
            }
            if !data.notice.is_empty() {
                ui.label(
                    RichText::new(data.notice)
                        .font(FontId::monospace(10.5))
                        .color(pal.warn),
                );
            } else if matches!(data.status.state, State::Error | State::Recovering) {
                ui.label(
                    RichText::new(&data.status.detail)
                        .font(FontId::monospace(10.5))
                        .color(pal.warn),
                );
            }

            if footer_rect.width() > 680.0 {
                ui.add_space(6.0);
                muted_label(ui, "FPS:", pal);
                for fps in [30, 60, 120] {
                    if pill(ui, s.fps == fps, &fps.to_string(), pal).clicked() {
                        s.fps = fps;
                    }
                }
                if pill(ui, s.diagnostics, "Diag", pal)
                    .on_hover_text("Toggle DSP & GPU diagnostics (D)")
                    .clicked()
                {
                    s.diagnostics = !s.diagnostics;
                }
            }

            // Right-aligned buttons matching Screenshot 1 (compact labels on 800x600)
            let tight = footer_rect.width() < 780.0;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if footer_btn(ui, if tight { "Close" } else { "Close Settings" }, false, pal)
                    .clicked()
                {
                    self.settings_open = false;
                    s.diagnostics = false;
                    self.show_help = false;
                    self.show_licenses = false;
                }
                if footer_btn(ui, "Help", self.show_help, pal).clicked() {
                    self.show_help = !self.show_help;
                    if self.show_help {
                        self.show_licenses = false;
                    }
                }
                if footer_btn(
                    ui,
                    if tight { "Licenses" } else { "Open Source Licenses" },
                    self.show_licenses,
                    pal,
                )
                .clicked()
                {
                    self.show_licenses = !self.show_licenses;
                    if self.show_licenses {
                        self.show_help = false;
                    }
                }
            });
        });
    }

    fn waveform_card(&mut self, ui: &mut Ui, s: &mut Settings, pal: ThemePalette) {
        ui.vertical(|ui| {
            section_title(ui, "Waveform", pal);
            ui.add_space(2.0);
            card_frame(pal).show(ui, |ui| {
                ui.set_min_width(540.0);
                ui.set_min_height(136.0);
                ui.horizontal_top(|ui| {
                    // Left column: Channel 1, Channel 2, Color Mode, History, Speed
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing = vec2(4.0, 5.0);
                        ui.horizontal(|ui| {
                            muted_label(ui, "Channel 1:", pal);
                            for (ch, lbl) in [
                                (Channel::Left, "Left"),
                                (Channel::Right, "Right"),
                                (Channel::Mid, "Mid"),
                                (Channel::Side, "Side"),
                            ] {
                                if pill(ui, s.analysis.channel == ch, lbl, pal).clicked() {
                                    s.analysis.channel = ch;
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            muted_label(ui, "Channel 2:", pal);
                            for (ch2, lbl) in [
                                (Channel2::Off, "Off"),
                                (Channel2::Left, "Left"),
                                (Channel2::Right, "Right"),
                                (Channel2::Mid, "Mid"),
                                (Channel2::Side, "Side"),
                            ] {
                                if pill(ui, s.waveform.channel_2 == ch2, lbl, pal).clicked() {
                                    s.waveform.channel_2 = ch2;
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            muted_label(ui, "Color Mode:", pal);
                            for (mode, lbl) in [
                                (WaveformColorMode::Static, "Static"),
                                (WaveformColorMode::MultiBand, "Multi-Band"),
                                (WaveformColorMode::ColorMap, "Color Map"),
                            ] {
                                if pill(ui, s.view.color_mode == mode, lbl, pal).clicked() {
                                    s.view.color_mode = mode;
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            muted_label(ui, "History:", pal);
                            for (hist, lbl) in [
                                (WaveformHistory::Off, "Off"),
                                (WaveformHistory::Fast, "Fast"),
                                (WaveformHistory::Slow, "Slow"),
                            ] {
                                if pill(ui, s.waveform.history == hist, lbl, pal).clicked() {
                                    s.waveform.history = hist;
                                    match hist {
                                        WaveformHistory::Off => s.strip_ms = 4000,
                                        WaveformHistory::Fast => s.strip_ms = 2000,
                                        WaveformHistory::Slow => s.strip_ms = 8000,
                                    }
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            let (link_r, link_resp) =
                                ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                            let link_bg = if s.waveform.sync_speed {
                                pal.accent
                            } else if link_resp.hovered() {
                                pal.control_hover
                            } else {
                                pal.control_bg
                            };
                            let link_fg = if s.waveform.sync_speed {
                                pal.accent_text
                            } else {
                                pal.text
                            };
                            ui.painter()
                                .rect_filled(link_r, CornerRadius::same(2), link_bg);
                            paint_link_icon(ui.painter(), link_r, link_fg);
                            if link_resp
                                .on_hover_text("Link waveform scroll speed to history duration")
                                .clicked()
                            {
                                s.waveform.sync_speed = !s.waveform.sync_speed;
                            }
                            muted_label(ui, "Speed:", pal);
                            speed_slider(ui, &mut s.waveform.speed, 165.0, pal);
                        });
                    });

                    ui.add_space(18.0);

                    // Right column inside Waveform card: Loop, Timecode Overlay, Gain
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 8.0);
                        ui.horizontal(|ui| {
                            muted_label(ui, "Loop:", pal);
                            toggle_switch(ui, &mut s.waveform.loop_mode, true, pal);
                        });
                        ui.horizontal(|ui| {
                            muted_label(ui, "Timecode Overlay:", pal);
                            toggle_switch(ui, &mut s.waveform.timecode_overlay, true, pal);
                        });
                        ui.horizontal(|ui| {
                            muted_label(ui, "Gain:", pal);
                            ui.add(
                                egui::Slider::new(&mut s.strip_gain_db, -24.0..=24.0)
                                    .max_decimals(1)
                                    .suffix(" dB"),
                            );
                        });
                        muted_label(
                            ui,
                            &format!("Window: {} ms", s.effective_strip_ms()),
                            pal,
                        );
                    });
                });
            });
        });
    }

    fn loudness_card(
        &mut self,
        ui: &mut Ui,
        s: &mut Settings,
        data: &Dashboard<'_>,
        pal: ThemePalette,
        action: &mut Option<Action>,
    ) {
        ui.vertical(|ui| {
            section_title(ui, "Loudness", pal);
            ui.add_space(2.0);
            card_frame(pal).show(ui, |ui| {
                ui.set_min_width(185.0);
                ui.set_min_height(136.0);
                ui.spacing_mut().item_spacing = vec2(4.0, 6.0);
                egui::ComboBox::from_id_salt("loudness_mode_combo")
                    .width(168.0)
                    .selected_text(s.loudness.label())
                    .show_ui(ui, |ui| {
                        for mode in [
                            Loudness::Momentary,
                            Loudness::ShortTerm,
                            Loudness::Integrated,
                            Loudness::TruePeak,
                        ] {
                            ui.selectable_value(&mut s.loudness, mode, mode.label());
                        }
                    });
                let fmt = |v: Option<f32>| {
                    v.map_or_else(|| "  ---".to_owned(), |x| format!("{x:+.1}"))
                };
                if let Some(snap) = data.snapshot {
                    let l = snap.levels;
                    ui.label(
                        RichText::new(format!(
                            "M {}  S {}\nI {}  TP {}",
                            fmt(l.momentary_lufs),
                            fmt(l.short_term_lufs),
                            fmt(l.integrated_lufs),
                            fmt(l.true_peak_db),
                        ))
                        .font(FontId::monospace(10.5))
                        .color(pal.muted),
                    );
                } else {
                    muted_label(ui, "M ---  S ---\nI ---  TP ---", pal);
                }
                if pill(ui, false, "Reset Loudness", pal)
                    .on_hover_text("Reset integrated loudness & peak hold (R)")
                    .clicked()
                {
                    *action = Some(Action::Reset);
                }
            });
        });
    }

    fn spectrum_card(&mut self, ui: &mut Ui, s: &mut Settings, pal: ThemePalette) {
        ui.vertical(|ui| {
            section_title(ui, "Spectrum", pal);
            ui.add_space(2.0);
            card_frame(pal).show(ui, |ui| {
                ui.set_min_width(215.0);
                ui.set_min_height(136.0);
                ui.horizontal(|ui| {
                    muted_label(ui, "Scale:", pal);
                    if pill(ui, s.view.scale == Scale::Log, "Log", pal).clicked() {
                        s.view.scale = Scale::Log;
                    }
                    if pill(ui, s.view.scale == Scale::Linear, "Linear", pal).clicked() {
                        s.view.scale = Scale::Linear;
                    }
                });
                ui.horizontal(|ui| {
                    muted_label(ui, "FFT:", pal);
                    let div = (s.analysis.fft_size / s.analysis.hop_size).max(1);
                    for n in [2048, 4096, 8192] {
                        if pill(ui, s.analysis.fft_size == n, &n.to_string(), pal).clicked() {
                            s.analysis.fft_size = n;
                            s.analysis.hop_size = n / div;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    muted_label(ui, "Window:", pal);
                    if pill(ui, s.analysis.window == Window::Hann, "Hann", pal).clicked() {
                        s.analysis.window = Window::Hann;
                    }
                    if pill(
                        ui,
                        s.analysis.window == Window::BlackmanHarris,
                        "Blackman",
                        pal,
                    )
                    .clicked()
                    {
                        s.analysis.window = Window::BlackmanHarris;
                    }
                });
                ui.horizontal(|ui| {
                    muted_label(ui, "Peak Hold:", pal);
                    toggle_switch(ui, &mut s.view.peak_hold, true, pal);
                });
            });
        });
    }

    fn spectrogram_card(&mut self, ui: &mut Ui, s: &mut Settings, pal: ThemePalette) {
        ui.vertical(|ui| {
            section_title(ui, "Spectrogram", pal);
            ui.add_space(2.0);
            card_frame(pal).show(ui, |ui| {
                ui.set_min_width(195.0);
                ui.set_min_height(136.0);
                ui.horizontal(|ui| {
                    muted_label(ui, "History:", pal);
                    ui.add(
                        egui::Slider::new(&mut s.view.history_secs, 1.0..=30.0)
                            .max_decimals(0)
                            .suffix(" s"),
                    );
                });
                ui.horizontal(|ui| {
                    muted_label(ui, "Floor:", pal);
                    ui.add(
                        egui::Slider::new(&mut s.view.floor_db, -144.0..=-36.0)
                            .max_decimals(0)
                            .suffix(" dB"),
                    );
                });
                muted_label(ui, &format!("Map: {}", s.view.palette.label()), pal);
            });
        });
    }

    fn scope_card(&mut self, ui: &mut Ui, s: &mut Settings, pal: ThemePalette) {
        ui.vertical(|ui| {
            section_title(ui, "Oscilloscope", pal);
            ui.add_space(2.0);
            card_frame(pal).show(ui, |ui| {
                ui.set_min_width(155.0);
                ui.set_min_height(136.0);
                muted_label(ui, "Zero-crossing trigger", pal);
                muted_label(ui, &format!("Source: {:?}", s.analysis.channel), pal);
            });
        });
    }

    fn stereo_card(&mut self, ui: &mut Ui, data: &Dashboard<'_>, pal: ThemePalette) {
        ui.vertical(|ui| {
            section_title(ui, "Stereometer", pal);
            ui.add_space(2.0);
            card_frame(pal).show(ui, |ui| {
                ui.set_min_width(155.0);
                ui.set_min_height(136.0);
                let corr = data
                    .snapshot
                    .and_then(|f| f.levels.correlation)
                    .map_or_else(|| "---".to_owned(), |c| format!("{c:+.2}"));
                muted_label(ui, &format!("Correlation: {corr}"), pal);
                muted_label(ui, "L/R Lissajous phase", pal);
            });
        });
    }

    fn vu_card(&mut self, ui: &mut Ui, s: &mut Settings, data: &Dashboard<'_>, pal: ThemePalette) {
        ui.vertical(|ui| {
            section_title(ui, "VU", pal);
            ui.add_space(2.0);
            card_frame(pal).show(ui, |ui| {
                ui.set_min_width(175.0);
                ui.set_min_height(136.0);
                muted_label(ui, "0 VU Ref (dBFS):", pal);
                ui.add(
                    egui::Slider::new(&mut s.analysis.vu_reference_db, -24.0..=-6.0)
                        .max_decimals(0)
                        .suffix(" dB"),
                );
                let vu = data
                    .snapshot
                    .map_or_else(|| "---".to_owned(), |f| format!("{:+.1} VU", f.levels.vu));
                muted_label(ui, &format!("Current: {vu}"), pal);
            });
        });
    }

    fn modules_card(&mut self, ui: &mut Ui, s: &mut Settings, pal: ThemePalette) {
        ui.vertical(|ui| {
            section_title(ui, "Enable/Disable Modules", pal);
            ui.add_space(2.0);
            card_frame(pal).show(ui, |ui| {
                ui.set_min_height(106.0);
                let rows: [(ModuleKind, Option<ModuleKind>); 4] = [
                    (ModuleKind::Oscilloscope, Some(ModuleKind::Stereometer)),
                    (ModuleKind::Spectrogram, Some(ModuleKind::Vu)),
                    (ModuleKind::Waveform, Some(ModuleKind::Spectrum)),
                    (ModuleKind::Loudness, None),
                ];
                ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                for (left, right) in rows {
                    ui.horizontal(|ui| {
                        if grid_pill(ui, s.modules.is_enabled(left), left.label(), 92.0, pal)
                            .clicked()
                        {
                            s.modules.toggle(left);
                        }
                        if let Some(r) = right {
                            if grid_pill(ui, s.modules.is_enabled(r), r.label(), 86.0, pal)
                                .clicked()
                            {
                                s.modules.toggle(r);
                            }
                        }
                    });
                }
            });
        });
    }

    fn theme_card(&mut self, ui: &mut Ui, s: &mut Settings, pal: ThemePalette) {
        ui.vertical(|ui| {
            section_title(ui, "Theme", pal);
            ui.add_space(2.0);
            card_frame(pal).show(ui, |ui| {
                ui.set_min_height(106.0);
                ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                // 4 rows x 5 columns matching Screenshot 1
                let cols = 5;
                let rows = 4;
                for row in 0..rows {
                    ui.horizontal(|ui| {
                        for col in 0..cols {
                            let idx = col * rows + row;
                            if let Some(&theme) = ThemeName::ALL.get(idx) {
                                let w = if col == 4 { 114.0 } else if col == 3 { 98.0 } else { 80.0 };
                                if grid_pill(ui, s.theme == theme, theme.label(), w, pal).clicked()
                                {
                                    s.theme = theme;
                                }
                            }
                        }
                    });
                }
            });
        });
    }

    fn colormap_card(&mut self, ui: &mut Ui, s: &mut Settings, pal: ThemePalette) {
        ui.vertical(|ui| {
            section_title(ui, "Color Map", pal);
            ui.add_space(2.0);
            card_frame(pal).show(ui, |ui| {
                ui.set_min_height(106.0);
                ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                let cols = 4;
                let rows = 4;
                for row in 0..rows {
                    ui.horizontal(|ui| {
                        for col in 0..cols {
                            let idx = col * rows + row;
                            if let Some(&cm) = Palette::ALL_COLOR_MAPS.get(idx) {
                                let w = if col == 0 { 156.0 } else { 76.0 };
                                if grid_pill(ui, s.view.palette == cm, cm.label(), w, pal).clicked()
                                {
                                    s.view.palette = cm;
                                }
                            }
                        }
                    });
                }
            });
        });
    }

    fn audio_source_card(
        &mut self,
        ui: &mut Ui,
        s: &mut Settings,
        data: &Dashboard<'_>,
        pal: ThemePalette,
        action: &mut Option<Action>,
    ) {
        ui.vertical(|ui| {
            section_title(ui, "Audio Source", pal);
            ui.add_space(2.0);
            card_frame(pal).show(ui, |ui| {
                ui.set_min_width(252.0);
                ui.set_min_height(106.0);
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);

                // Source access scope filter (allows isolating OS Output, Input Only, App/DAW, or All)
                ui.horizontal(|ui| {
                    for mode in [
                        SourceAccessMode::All,
                        SourceAccessMode::SystemOutputOnly,
                        SourceAccessMode::InputOnly,
                        SourceAccessMode::AppAndDawOnly,
                    ] {
                        if pill(ui, s.access_mode == mode, mode.label(), pal).clicked() {
                            s.access_mode = mode;
                        }
                    }
                });

                // Device dropdown + Refresh button
                let current_name = data
                    .devices
                    .iter()
                    .find(|d| d.source == self.source)
                    .map_or_else(
                        || match &self.source {
                            Source::Loopback(None) => "Default Output (All OS Audio)".to_owned(),
                            Source::Input(None) => "Default Input".to_owned(),
                            Source::Process { name, pid } => format!("App · {name} (PID {pid})"),
                            Source::DawBridge { port } => format!("DAW Bridge (127.0.0.1:{port})"),
                            Source::Demo => "Demo · Stereo".to_owned(),
                            Source::Silence => "Demo · Silence".to_owned(),
                            _ => "Device unavailable".to_owned(),
                        },
                        |d| d.name.clone(),
                    );
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("mini_audio_source")
                        .width(200.0)
                        .selected_text(&current_name)
                        .truncate()
                        .show_ui(ui, |ui| {
                            let groups = [
                                (SourceCategory::SystemOutput, "OS OUTPUT (ALL AUDIO)"),
                                (SourceCategory::AudioInput, "AUDIO INPUTS"),
                                (SourceCategory::Application, "RUNNING APPS / DAWS"),
                                (SourceCategory::DawBridge, "DAW PLUGIN BRIDGE"),
                                (SourceCategory::Synthetic, "TEST SIGNALS"),
                            ];
                            let mut any_shown = false;
                            for (cat, heading) in groups {
                                let matching: Vec<_> = data
                                    .devices
                                    .iter()
                                    .filter(|d| {
                                        d.category == cat
                                            && device_matches_access(&d.source, s.access_mode)
                                    })
                                    .collect();
                                if matching.is_empty() {
                                    continue;
                                }
                                if any_shown {
                                    ui.separator();
                                }
                                any_shown = true;
                                ui.label(
                                    RichText::new(heading)
                                        .font(FontId::monospace(9.5))
                                        .color(pal.muted),
                                );
                                for device in matching {
                                    if ui
                                        .selectable_value(
                                            &mut self.source,
                                            device.source.clone(),
                                            &device.name,
                                        )
                                        .changed()
                                    {
                                        *action = Some(Action::Start(self.source.clone()));
                                    }
                                }
                            }
                            ui.separator();
                            if ui.button("Refresh Audio Sources & Apps").clicked() {
                                *action = Some(Action::Refresh);
                                ui.close();
                            }
                        });
                    if pill(ui, false, "Ref", pal)
                        .on_hover_text("Refresh OS audio devices & active app/DAW sessions")
                        .clicked()
                    {
                        *action = Some(Action::Refresh);
                    }
                });

                // Channel Routing matrix (matching Screenshot 1 bottom-right!)
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Channel Routing")
                            .font(FontId::monospace(10.5))
                            .color(pal.accent),
                    );
                    ui.add_space(8.0);
                    if pill(ui, s.routing.mono, "Mono", pal)
                        .on_hover_text("Sum routed L+R into mono")
                        .clicked()
                    {
                        s.routing.mono = !s.routing.mono;
                    }
                });

                let raw_ch = data
                    .status
                    .source_channels
                    .max(u16::from(data.status.channels));
                let ch_count = (raw_ch as usize).clamp(2, 8);
                egui::Grid::new("channel_routing_matrix")
                    .spacing(vec2(3.0, 2.0))
                    .show(ui, |ui| {
                        ui.label("");
                        for ch in 0..ch_count {
                            ui.label(
                                RichText::new((ch + 1).to_string())
                                    .font(FontId::monospace(9.5))
                                    .color(pal.muted),
                            );
                        }
                        ui.end_row();

                        // Left bus row
                        ui.label(
                            RichText::new("L")
                                .font(FontId::monospace(10.0))
                                .color(pal.text),
                        );
                        for ch in 0..ch_count {
                            let selected = s.routing.left as usize == ch;
                            if routing_cell(ui, selected, "L", pal).clicked() {
                                s.routing.left = ch as u8;
                            }
                        }
                        ui.end_row();

                        // Right bus row
                        ui.label(
                            RichText::new("R")
                                .font(FontId::monospace(10.0))
                                .color(pal.text),
                        );
                        for ch in 0..ch_count {
                            let selected = s.routing.right as usize == ch;
                            if routing_cell(ui, selected, "R", pal).clicked() {
                                s.routing.right = ch as u8;
                            }
                        }
                        ui.end_row();
                    });
            });
        });
    }

    fn display_dpi_card(
        &mut self,
        ui: &mut Ui,
        s: &mut Settings,
        data: &Dashboard<'_>,
        pal: ThemePalette,
        action: &mut Option<Action>,
    ) {
        ui.vertical(|ui| {
            section_title(ui, "Display & DPI", pal);
            ui.add_space(2.0);
            card_frame(pal).show(ui, |ui| {
                ui.set_min_width(250.0);
                ui.set_min_height(106.0);
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);

                ui.label(
                    RichText::new(data.display.summary())
                        .font(FontId::monospace(10.0))
                        .color(pal.muted),
                );

                // DPI Mode pills: Auto | OS Native | TV / Large | Custom
                ui.horizontal(|ui| {
                    for mode in DpiMode::ALL {
                        if pill(ui, s.dpi_mode == mode, mode.label(), pal).clicked() {
                            s.dpi_mode = mode;
                            if mode == DpiMode::Custom {
                                s.ui_scale = data.display.effective_scale.clamp(0.5, 4.0);
                            }
                        }
                    }
                });

                // Quick DPI Scale presets (75%..400% covering 800x600 up to 4K/8K TVs)
                for row in [
                    [0.75_f32, 1.0, 1.25, 1.5],
                    [2.0_f32, 2.5, 3.0, 4.0],
                ] {
                    ui.horizontal(|ui| {
                        for scale in row {
                            let active = s.dpi_mode == DpiMode::Custom
                                && (s.ui_scale - scale).abs() < 0.03;
                            if pill(ui, active, &format!("{:.0}%", scale * 100.0), pal).clicked() {
                                s.dpi_mode = DpiMode::Custom;
                                s.ui_scale = scale;
                            }
                        }
                    });
                }

                ui.horizontal(|ui| {
                    if pill(ui, false, "Auto-Fit Monitor", pal)
                        .on_hover_text("Snap full-width bar to current monitor")
                        .clicked()
                    {
                        *action = Some(crate::Action::Reposition(
                            crate::RepositionTarget::FitMonitor,
                        ));
                    }
                    muted_label(ui, "Ctrl +/-/0", pal);
                });

                if data.monitors.len() > 1 {
                    ui.horizontal_wrapped(|ui| {
                        muted_label(ui, "Monitor:", pal);
                        for (idx, mon) in data.monitors.iter().enumerate() {
                            if pill(ui, mon.is_current, &format!("#{}", idx + 1), pal)
                                .on_hover_text(&mon.label)
                                .clicked()
                            {
                                *action = Some(crate::Action::MoveToMonitor(idx));
                            }
                        }
                    });
                }
            });
        });
    }

    fn show_help_card(&self, ui: &mut Ui, pal: ThemePalette) {
        card_frame(pal).show(ui, |ui| {
            section_title(ui, "Keyboard Shortcuts & Controls", pal);
            ui.label(
                RichText::new(
                    "Space: Start/Stop capture  ·  F: Pause/Resume  ·  R: Reset meters\n\
                     S: Toggle Settings  ·  P: Always on top  ·  D: Diagnostics  ·  M: Classic Studio\n\
                     Ctrl +/-/0: DPI Zoom In / Out / Auto  ·  Drag grip to move · Drag edges to resize",
                )
                .font(FontId::monospace(11.0))
                .color(pal.text),
            );
        });
    }

    fn show_licenses_card(&self, ui: &mut Ui, pal: ThemePalette) {
        card_frame(pal).show(ui, |ui| {
            section_title(ui, "Open Source Licenses", pal);
            ui.label(
                RichText::new(
                    "MiniMeters Open Source · Built with Rust, wgpu, winit, egui, wasapi, cpal, realfft, ebur128.\n\
                     Embedded fonts: Hack (MIT) & Ubuntu (Ubuntu Font License).",
                )
                .font(FontId::monospace(11.0))
                .color(pal.text),
            );
        });
    }

    fn show_diagnostics_card(&self, ui: &mut Ui, data: &Dashboard<'_>, pal: ThemePalette) {
        card_frame(pal).show(ui, |ui| {
            section_title(ui, "Diagnostics", pal);
            ui.label(
                RichText::new(data.diagnostics)
                    .font(FontId::monospace(10.5))
                    .color(pal.text),
            );
        });
    }
}

fn routing_cell(ui: &mut Ui, selected: bool, tag: &str, pal: ThemePalette) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(17.0, 16.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let bg = if selected {
            pal.accent
        } else if resp.hovered() {
            pal.control_hover
        } else {
            pal.control_bg
        };
        ui.painter().rect_filled(rect, CornerRadius::same(1), bg);
        if selected {
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                tag,
                FontId::monospace(9.5),
                pal.accent_text,
            );
        }
    }
    resp
}

fn device_matches_access(source: &Source, mode: SourceAccessMode) -> bool {
    match mode {
        SourceAccessMode::All => true,
        SourceAccessMode::SystemOutputOnly => source.category() == SourceCategory::SystemOutput,
        SourceAccessMode::InputOnly => source.category() == SourceCategory::AudioInput,
        SourceAccessMode::AppAndDawOnly => matches!(
            source.category(),
            SourceCategory::Application | SourceCategory::DawBridge
        ),
    }
}
