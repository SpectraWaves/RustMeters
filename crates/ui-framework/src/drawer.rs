use crate::{
    Action, Controls, Dashboard,
    chrome::{grid_pill, paint_link_icon, pill, speed_slider, toggle_switch},
    theme::ThemePalette,
};
use analysis_engine::{Channel, Window};
use app_config::{
    Channel2, Loudness, ModuleKind, Settings, SourceAccessMode, ThemeName, WaveformHistory,
};
use audio_capture::{Source, SourceCategory, State};
use egui::{
    Align2, CornerRadius, FontId, Frame, Margin, Rect, RichText, ScrollArea, Sense, Stroke, Ui,
    pos2, vec2,
};
use render_engine::{Palette, Scale, WaveformColorMode};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(super) enum Tab {
    #[default]
    Modules,
    Audio,
    Appearance,
    History,
}
const TABS: [(Tab, &str); 4] = [
    (Tab::Modules, "Modules"),
    (Tab::Audio, "Audio"),
    (Tab::Appearance, "Appearance"),
    (Tab::History, "History"),
];

fn choices<T: Copy>(
    ui: &mut Ui,
    items: &[T],
    min: f32,
    max: usize,
    mut draw: impl FnMut(&mut Ui, T, f32),
) {
    ui.spacing_mut().item_spacing = vec2(6., 5.);
    let width = ui.available_width() + 6.;
    let cols = ((width / (min + 6.)) as usize).clamp(1, max);
    for row in items.chunks(cols) {
        ui.horizontal(|ui| {
            for &item in row {
                draw(ui, item, (width / cols as f32 - 6.).max(1.));
            }
        });
    }
}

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
        ui.painter()
            .text(rect.center(), Align2::CENTER_CENTER, label, font, fg);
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

        if drawer_rect.width() < 100. || drawer_rect.height() < 86. {
            return;
        }
        let drawer_rect = Rect::from_min_size(
            drawer_rect.min,
            vec2(drawer_rect.width().min(1230.), drawer_rect.height()),
        );
        let nav = Rect::from_min_size(
            drawer_rect.min + vec2(12., 6.),
            vec2(drawer_rect.width() - 24., 28.),
        );
        let mut tabs = ui.new_child(egui::UiBuilder::new().max_rect(nav));
        tabs.set_clip_rect(nav);
        tabs.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            for (tab, name) in TABS {
                if footer_btn(ui, name, self.drawer_tab == tab, pal).clicked() {
                    self.drawer_tab = tab;
                    self.show_help = false;
                    self.show_licenses = false;
                }
            }
        });
        let footer_h = 34.0;
        let content_rect = Rect::from_min_max(
            drawer_rect.min + vec2(12.0, 40.0),
            pos2(
                drawer_rect.right() - 8.0,
                drawer_rect.bottom() - footer_h - 4.0,
            ),
        );
        let footer_rect = Rect::from_min_max(
            pos2(drawer_rect.left() + 8.0, drawer_rect.bottom() - footer_h),
            pos2(drawer_rect.right() - 8.0, drawer_rect.bottom() - 4.0),
        );

        // Main scrollable settings content
        let mut content_ui = ui.new_child(egui::UiBuilder::new().max_rect(content_rect));
        content_ui.set_clip_rect(content_rect);
        ScrollArea::vertical()
            .id_salt(("drawer_vscroll", self.drawer_tab))
            .auto_shrink([false, false])
            .show(&mut content_ui, |ui| {
                // Optional inline Help / Licenses / Diagnostics view
                if self.show_help {
                    self.show_help_card(ui, pal);
                    ui.add_space(6.0);
                }

                if s.diagnostics {
                    self.show_diagnostics_card(ui, data, pal);
                    ui.add_space(6.0);
                }

                ui.set_width((ui.available_width() - 12.).max(1.));
                ui.spacing_mut().item_spacing = vec2(12., 10.);
                match self.drawer_tab {
                    Tab::Modules => {
                        let wave = s.modules.is_enabled(ModuleKind::Waveform)
                            || s.modules.is_enabled(ModuleKind::WaveTerrain);
                        let mut meters = s.modules.active();
                        meters.retain(|k| {
                            !matches!(k, ModuleKind::Waveform | ModuleKind::WaveTerrain)
                        });
                        let inline = ui.available_width() >= 1140.
                            && meters.as_slice() == [ModuleKind::Loudness];
                        if wave && ui.available_width() >= 890. {
                            ui.horizontal_top(|ui| {
                                ui.allocate_ui(vec2(240., 0.), |ui| self.modules_card(ui, s, pal));
                                if inline {
                                    ui.allocate_ui(vec2(ui.available_width() - 244., 0.), |ui| {
                                        self.wave_cards(ui, s, pal)
                                    });
                                    self.loudness_card(ui, s, data, pal, action);
                                    meters.clear();
                                } else {
                                    self.wave_cards(ui, s, pal);
                                }
                            });
                        } else {
                            self.modules_card(ui, s, pal);
                            if wave {
                                self.wave_cards(ui, s, pal);
                            }
                        }
                        let cols = (((ui.available_width() + 12.) / 285.) as usize).clamp(1, 4);
                        for row in meters.chunks(cols) {
                            ui.columns(cols, |columns| {
                                for (ui, &kind) in columns.iter_mut().zip(row) {
                                    match kind {
                                        ModuleKind::Waveform | ModuleKind::WaveTerrain => {
                                            unreachable!()
                                        }
                                        ModuleKind::Loudness => {
                                            self.loudness_card(ui, s, data, pal, action);
                                        }
                                        ModuleKind::DigitalCymatics => {
                                            self.cymatics_card(ui, s, pal);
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
                                            self.stereo_card(ui, s, data, pal);
                                        }
                                        ModuleKind::Vu => {
                                            self.vu_card(ui, s, data, pal);
                                        }
                                    }
                                }
                            });
                        }
                    }
                    Tab::Audio => self.audio_source_card(ui, s, data, pal, action),
                    Tab::History => self.histories.panel(ui),
                    Tab::Appearance => {
                        if ui.available_width() >= 880. {
                            ui.columns(2, |cols| {
                                self.theme_card(&mut cols[0], s, pal);
                                self.colormap_card(&mut cols[1], s, pal);
                            });
                        } else {
                            self.theme_card(ui, s, pal);
                            self.colormap_card(ui, s, pal);
                        }
                        self.monitor_card(ui, data, pal, action);
                    }
                }
            });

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

            if footer_rect.width() > 480. && data.status.sample_rate > 0 {
                muted_label(
                    ui,
                    &format!("{}Hz {}ch", data.status.sample_rate, data.status.channels),
                    pal,
                );
            }
            let notice = if !data.notice.is_empty() {
                data.notice
            } else if matches!(data.status.state, State::Error | State::Recovering) {
                &data.status.detail
            } else {
                ""
            };
            if !notice.is_empty() && footer_rect.width() > 860. {
                ui.add_sized(
                    [footer_rect.width() - 820., 22.],
                    egui::Label::new(RichText::new(notice).color(pal.warn)).truncate(),
                )
                .on_hover_text(notice);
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

            ui.add_space(6.);
            let tight = footer_rect.width() < 780.0;
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if footer_btn(
                    ui,
                    if tight { "Close" } else { "Close Settings" },
                    false,
                    pal,
                )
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
                    if tight {
                        "Licenses"
                    } else {
                        "Open Source Licenses"
                    },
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

    fn wave_cards(&mut self, ui: &mut Ui, s: &mut Settings, pal: ThemePalette) {
        ui.vertical(|ui| {
            if s.modules.is_enabled(ModuleKind::Waveform) {
                ui.push_id("waveform", |ui| self.waveform_card(ui, s, pal, "Waveform"));
            }
            if s.modules.is_enabled(ModuleKind::WaveTerrain) {
                let mut local = s.terrain_settings();
                ui.push_id("terrain", |ui| {
                    self.waveform_card(ui, &mut local, pal, "Wave Terrain")
                });
                s.terrain.channel = local.analysis.channel;
                s.terrain.options = local.waveform;
                s.terrain.color_mode = local.view.color_mode;
                s.terrain.ms = local.strip_ms;
                s.terrain.gain_db = local.strip_gain_db;
            }
        });
    }

    fn waveform_card(&mut self, ui: &mut Ui, s: &mut Settings, pal: ThemePalette, title: &str) {
        ui.vertical(|ui| {
            section_title(ui, title, pal);
            ui.add_space(2.0);
            card_frame(pal).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(136.0);
                ui.spacing_mut().item_spacing = vec2(6., 5.);
                let wide = ui.available_width() >= 610.;
                let layout = if wide {
                    egui::Layout::left_to_right(egui::Align::Min)
                } else {
                    egui::Layout::top_down(egui::Align::Min)
                };
                ui.with_layout(layout, |ui| {
                    // Left column: Channel 1, Channel 2, Color Mode, History, Speed
                    ui.vertical(|ui| {
                        if wide {
                            ui.set_width(355.);
                        }
                        ui.spacing_mut().item_spacing = vec2(4.0, 5.0);
                        ui.horizontal_wrapped(|ui| {
                            muted_label(ui, "Channel 1:", pal);
                            for (ch, lbl) in [
                                (Channel::Left, "Left"),
                                (Channel::Right, "Right"),
                                (Channel::Mid, "Mid"),
                                (Channel::Side, "Side"),
                                (Channel::Pan, "Pan"),
                            ] {
                                if pill(ui, s.analysis.channel == ch, lbl, pal).clicked() {
                                    s.analysis.channel = ch;
                                }
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            muted_label(ui, "Channel 2:", pal);
                            for (ch2, lbl) in [
                                (Channel2::Off, "Off"),
                                (Channel2::Left, "Left"),
                                (Channel2::Right, "Right"),
                                (Channel2::Mid, "Mid"),
                                (Channel2::Side, "Side"),
                                (Channel2::Pan, "Pan"),
                            ] {
                                if pill(ui, s.waveform.channel_2 == ch2, lbl, pal).clicked() {
                                    s.waveform.channel_2 = ch2;
                                }
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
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
                        ui.horizontal_wrapped(|ui| {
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
                        ui.horizontal_wrapped(|ui| {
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

                    ui.add_space(if wide { 18. } else { 4. });

                    // Right column inside Waveform card: Loop, Timecode Overlay, Gain
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 8.0);
                        ui.horizontal_wrapped(|ui| {
                            muted_label(ui, "Loop:", pal);
                            toggle_switch(ui, &mut s.waveform.loop_mode, true, pal);
                        });
                        ui.horizontal_wrapped(|ui| {
                            muted_label(ui, "Timecode Overlay:", pal);
                            toggle_switch(ui, &mut s.waveform.timecode_overlay, true, pal);
                        });
                        ui.horizontal_wrapped(|ui| {
                            muted_label(ui, "Gain:", pal);
                            ui.add(
                                egui::Slider::new(&mut s.strip_gain_db, -24.0..=24.0)
                                    .max_decimals(1)
                                    .suffix(" dB"),
                            );
                        });
                        muted_label(ui, &format!("Window: {} ms", s.effective_strip_ms()), pal);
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
                ui.set_width(ui.available_width());
                ui.set_min_height(136.0);
                ui.spacing_mut().item_spacing = vec2(6., 5.);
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
                let fmt =
                    |v: Option<f32>| v.map_or_else(|| "  ---".to_owned(), |x| format!("{x:+.1}"));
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

    fn cymatics_card(&mut self, ui: &mut Ui, s: &mut Settings, pal: ThemePalette) {
        ui.vertical(|ui| {
            section_title(ui, "Digital Cymatics", pal);
            card_frame(pal).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    muted_label(ui, "Source:", pal);
                    for (ch, name) in [
                        (Channel::Left, "Left"),
                        (Channel::Right, "Right"),
                        (Channel::Mid, "Mid"),
                        (Channel::Side, "Side"),
                    ] {
                        if pill(ui, s.cymatics.channel == ch, name, pal).clicked() {
                            s.cymatics.channel = ch;
                        }
                    }
                });
                ui.add(
                    egui::Slider::new(&mut s.cymatics.gain_db, -24.0..=36.0)
                        .text("Gain")
                        .suffix(" dB"),
                );
                ui.add(egui::Slider::new(&mut s.cymatics.complexity, 2..=16).text("Complexity"));
                ui.add(
                    egui::Slider::new(&mut s.cymatics.response_ms, 20.0..=1000.0)
                        .text("Response")
                        .suffix(" ms"),
                );
                ui.add(
                    egui::Slider::new(&mut s.cymatics.node_width, 0.03..=0.4)
                        .text("Line width")
                        .max_decimals(2),
                );
            });
        });
    }

    fn spectrum_card(&mut self, ui: &mut Ui, s: &mut Settings, pal: ThemePalette) {
        ui.vertical(|ui| {
            section_title(ui, "Spectrum", pal);
            ui.add_space(2.0);
            card_frame(pal).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(136.0);
                ui.spacing_mut().item_spacing = vec2(6., 5.);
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
                muted_label(ui, "Mid + Side", pal);
            });
        });
    }

    fn spectrogram_card(&mut self, ui: &mut Ui, s: &mut Settings, pal: ThemePalette) {
        ui.vertical(|ui| {
            section_title(ui, "Spectrogram", pal);
            ui.add_space(2.0);
            card_frame(pal).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(136.0);
                ui.spacing_mut().item_spacing = vec2(6., 5.);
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
                ui.set_width(ui.available_width());
                ui.set_min_height(136.0);
                ui.spacing_mut().item_spacing = vec2(6., 5.);
                muted_label(ui, "Zero-crossing trigger", pal);
                muted_label(ui, &format!("Source: {:?}", s.analysis.channel), pal);
            });
        });
    }

    fn stereo_card(
        &mut self,
        ui: &mut Ui,
        s: &mut Settings,
        data: &Dashboard<'_>,
        pal: ThemePalette,
    ) {
        ui.vertical(|ui| {
            section_title(ui, "Stereometer", pal);
            ui.add_space(2.0);
            card_frame(pal).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(136.0);
                ui.spacing_mut().item_spacing = vec2(6., 5.);
                let corr = data
                    .snapshot
                    .and_then(|f| f.levels.correlation)
                    .map_or_else(|| "---".to_owned(), |c| format!("{c:+.2}"));
                muted_label(ui, &format!("Correlation: {corr}"), pal);
                ui.horizontal_wrapped(|ui| {
                    for style in render_engine::StereoStyle::ALL {
                        if pill(ui, s.view.stereo_style == style, &format!("{style:?}"), pal)
                            .clicked()
                        {
                            s.view.stereo_style = style;
                        }
                    }
                });
                ui.add(
                    egui::Slider::new(&mut s.view.stereo_width, 0.5..=2.0)
                        .text("Width")
                        .suffix("×")
                        .fixed_decimals(2),
                )
                .on_hover_text("Display only. 1× shows the original stereo width.");
                muted_label(ui, "Side ↔  ·  Mid ↕", pal);
            });
        });
    }

    fn vu_card(&mut self, ui: &mut Ui, s: &mut Settings, data: &Dashboard<'_>, pal: ThemePalette) {
        ui.vertical(|ui| {
            section_title(ui, "VU", pal);
            ui.add_space(2.0);
            card_frame(pal).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(136.0);
                ui.spacing_mut().item_spacing = vec2(6., 5.);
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
            ui.add_space(2.);
            card_frame(pal).show(ui, |ui| {
                ui.set_min_height(136.);
                choices(ui, &ModuleKind::ALL, 102., 4, |ui, k, w| {
                    if grid_pill(ui, s.modules.is_enabled(k), k.label(), w, pal).clicked() {
                        s.modules.toggle(k);
                    }
                });
            });
        });
    }
    fn theme_card(&mut self, ui: &mut Ui, s: &mut Settings, pal: ThemePalette) {
        ui.vertical(|ui| {
            section_title(ui, "Theme", pal);
            card_frame(pal).show(ui, |ui| {
                choices(ui, &ThemeName::ALL, 128., 5, |ui, k, w| {
                    if grid_pill(ui, s.theme == k, k.label(), w, pal).clicked() {
                        s.theme = k;
                    }
                });
            });
        });
    }
    fn colormap_card(&mut self, ui: &mut Ui, s: &mut Settings, pal: ThemePalette) {
        ui.vertical(|ui| {
            section_title(ui, "Color Map", pal);
            card_frame(pal).show(ui, |ui| {
                choices(ui, &Palette::ALL_COLOR_MAPS, 166., 4, |ui, k, w| {
                    if grid_pill(
                        ui,
                        s.view.palette == k && s.view.color_mode == WaveformColorMode::ColorMap,
                        k.label(),
                        w,
                        pal,
                    )
                    .on_hover_text("Apply to Waveform, Spectrogram and Terrain in Color Map mode")
                    .clicked()
                    {
                        s.view.color_mode = WaveformColorMode::ColorMap;
                        s.view.palette = k;
                    }
                });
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
                ui.set_width(ui.available_width());
                ui.set_min_height(136.0);
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);

                // Source access scope filter (allows isolating OS Output, Input Only, App/DAW, or All)
                ui.horizontal_wrapped(|ui| {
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
                            #[cfg(target_os = "linux")]
                            Source::ApplicationStream { name, index } => {
                                format!("App · {name} (stream {index})")
                            }
                            Source::DawBridge { port } => format!("DAW Bridge (127.0.0.1:{port})"),
                            Source::Demo => "Demo · Stereo".to_owned(),
                            Source::Silence => "Demo · Silence".to_owned(),
                            _ => "Device unavailable".to_owned(),
                        },
                        |d| d.name.clone(),
                    );
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("mini_audio_source")
                        .width((ui.available_width() - 84.).clamp(60., 520.))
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
                    if pill(ui, false, "Refresh", pal)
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

    fn monitor_card(
        &self,
        ui: &mut Ui,
        data: &Dashboard<'_>,
        pal: ThemePalette,
        action: &mut Option<Action>,
    ) {
        ui.vertical(|ui| {
            section_title(ui, "Monitor", pal);
            ui.add_space(2.);
            card_frame(pal).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(136.);
                if pill(ui, false, "Auto-Fit Monitor", pal).clicked() {
                    *action = Some(Action::Reposition(crate::RepositionTarget::FitMonitor));
                }
                if data.monitors.len() > 1 {
                    ui.horizontal_wrapped(|ui| {
                        for (idx, mon) in data.monitors.iter().enumerate() {
                            if pill(ui, mon.is_current, &format!("#{}", idx + 1), pal)
                                .on_hover_text(&mon.label)
                                .clicked()
                            {
                                *action = Some(Action::MoveToMonitor(idx));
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
                     Drag grip to move · Drag edges to resize",
                )
                .font(FontId::monospace(11.0))
                .color(pal.text),
            );
        });
    }

    pub(crate) fn show_about(&mut self, ctx: &egui::Context, pal: ThemePalette) {
        if !self.show_licenses {
            return;
        }
        let response = egui::Modal::new(egui::Id::unique("about_application"))
            .frame(card_frame(pal))
            .show(ctx,|ui|{
                ui.set_width((ctx.content_rect().width()-64.).clamp(120.,520.));
                let mut close=false;
                ui.horizontal(|ui|{
                    ui.heading("About");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                        close=ui.button("×").on_hover_text("Close About").clicked();
                    });
                });
                ui.label(RichText::new("MiniMeters Craft").strong().color(pal.accent));
                ui.monospace(concat!("Version ",env!("CARGO_PKG_VERSION")));
                ui.label("SpectraWaves");
                ui.separator();
                ScrollArea::vertical().id_salt("about_license_scroll")
                    .max_height((ctx.content_rect().height()-210.).clamp(30.,340.))
                    .show(ui,|ui|{
                        ui.label(RichText::new("Apache License 2.0").strong());
                        ui.label("This project is licensed under the Apache License, Version 2.0.");
                        ui.hyperlink_to("View project license on GitHub",
                            "https://github.com/SpectraWaves/minimeters-craft?tab=Apache-2.0-1-ov-file");
                        ui.hyperlink_to("Source code · SpectraWaves/minimeters-craft",
                            "https://github.com/SpectraWaves/minimeters-craft");
                        ui.add_space(8.);
                        egui::CollapsingHeader::new("Full license text").show(ui,|ui|{
                            ui.add(egui::Label::new(include_str!("../../../assets/licenses/project-APACHE-2.0.txt")).wrap().selectable(true));
                        });
                        ui.separator();
                        ui.label(RichText::new("Third-party software").strong());
                        ui.label("Built with Rust, wgpu, winit, egui, wasapi, cpal, realfft and ebur128.");
                        ui.label("Embedded fonts · Hack (MIT) and Ubuntu (Ubuntu Font License).");
                        ui.label("Third-party components retain their respective licenses. Bundled notices are included in the distribution.");
                    });
                ui.add_space(6.);
                close|=ui.button("Close").clicked();
                close
            });
        if response.inner || response.should_close() {
            self.show_licenses = false;
        }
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

#[test]
fn settings_tabs_are_left_aligned_without_dpi() {
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    let mut s = Settings::default();
    let mut controls = Controls::default();
    let data = Dashboard {
        status: &Default::default(),
        active: false,
        frozen: false,
        devices: &[],
        presets: &[],
        snapshot: None,
        history_seconds: 4.,
        audio: Default::default(),
        dsp: Default::default(),
        fps: 60.,
        diagnostics: "",
        notice: "",
        display: Default::default(),
        monitors: &[],
    };
    for all in [false, true] {
        if all {
            for k in ModuleKind::ALL {
                s.modules.set_enabled(k, true);
            }
        }

        for (tab, _) in TABS {
            controls.drawer_tab = tab;
            for width in [360., 800., 1280., 1920., 3000.] {
                let rect = Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 600.));
                let output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(rect),
                        ..Default::default()
                    },
                    |ui| {
                        let pal = crate::palette(s.theme);
                        controls.show_drawer(ui, rect, &mut s, &data, pal, &mut None);
                    },
                );
                let labels: Vec<_> = output
                    .shapes
                    .iter()
                    .filter_map(|shape| {
                        if let egui::Shape::Text(t) = &shape.shape {
                            Some((t.galley.text().to_owned(), t.pos.x))
                        } else {
                            None
                        }
                    })
                    .collect();
                output.drop_without_applying_deltas();
                assert!(!labels.iter().any(|(name, _)| name.contains("DPI")));
                assert!(labels.iter().any(|(name, x)| name == "Modules" && *x < 32.));
                for (target, title) in [
                    (Tab::Modules, "Enable/Disable Modules"),
                    (Tab::Audio, "Audio Source"),
                    (Tab::Appearance, "Theme"),
                ] {
                    assert_eq!(
                        labels.iter().any(|(name, _)| name == title),
                        target == tab,
                        "{tab:?} {width} {title}"
                    );
                }
            }
        }
    }
}
