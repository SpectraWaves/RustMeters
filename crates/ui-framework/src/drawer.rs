use crate::{
    Action, Controls, Dashboard,
    chrome::{grid_pill, paint_link_icon, pill, speed_slider, toggle_switch},
    i18n::Strings,
    info_panel,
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
use render_engine::{Palette, Scale, SpectrumMode, WaveformColorMode};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(super) enum Tab {
    #[default]
    Modules,
    Audio,
    Appearance,
    History,
    Updates,
}
fn tab_label(t: &Strings, tab: Tab) -> &'static str {
    match tab {
        Tab::Modules => t.tab_modules,
        Tab::Audio => t.tab_audio,
        Tab::Appearance => t.tab_appearance,
        Tab::History => t.tab_history,
        Tab::Updates => t.update_title,
    }
}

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

pub(super) fn section_title(ui: &mut Ui, title: &str, pal: ThemePalette) {
    ui.label(
        RichText::new(title)
            .font(FontId::monospace(11.5))
            .color(pal.accent),
    );
}

pub(super) fn muted_label(ui: &mut Ui, text: &str, pal: ThemePalette) {
    ui.label(
        RichText::new(text)
            .font(FontId::monospace(11.0))
            .color(pal.muted),
    );
}

pub(super) fn card_frame(pal: ThemePalette) -> Frame {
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
    pub fn reveal_updates(&mut self) {
        self.drawer_tab = Tab::Updates;
        self.settings_open = true;
        self.show_help = false;
        self.show_licenses = false;
    }

    pub(crate) fn show_drawer(
        &mut self,
        ui: &mut Ui,
        drawer_rect: Rect,
        s: &mut Settings,
        data: &Dashboard<'_>,
        pal: ThemePalette,
        action: &mut Option<Action>,
    ) {
        let t = Strings::for_settings(s);
        ui.painter().rect_filled(drawer_rect, 0.0, pal.drawer_bg);
        ui.painter().hline(
            drawer_rect.x_range(),
            drawer_rect.top(),
            Stroke::new(1.0, pal.border),
        );

        if drawer_rect.width() < 100. || drawer_rect.height() < 86. {
            return;
        }
        let full_drawer_rect = drawer_rect;
        let mut hovered_info = self.hovered_info.take();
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
            for tab in [
                Tab::Modules,
                Tab::Audio,
                Tab::Appearance,
                Tab::History,
                Tab::Updates,
            ] {
                let resp = footer_btn(ui, tab_label(t, tab), self.drawer_tab == tab, pal);
                info_panel::observe(&mut hovered_info, &resp, || {
                    info_panel::tab(t, s.language, tab)
                });
                if resp.clicked() {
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
                    self.show_help_card(ui, t, pal);
                    ui.add_space(6.0);
                }

                if s.diagnostics {
                    self.show_diagnostics_card(ui, t, data, pal);
                    ui.add_space(6.0);
                }

                ui.set_width((ui.available_width() - 12.).max(1.));
                ui.spacing_mut().item_spacing = vec2(12., 10.);
                match self.drawer_tab {
                    Tab::Modules => {
                        self.hovered_info = hovered_info;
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
                        hovered_info = self.hovered_info.take();
                    }
                    Tab::Audio => {
                        self.hovered_info = hovered_info;
                        self.audio_source_card(ui, s, data, pal, action);
                        hovered_info = self.hovered_info.take();
                    }
                    Tab::History => {
                        if let Some((module, act)) = self.histories.panel_with_hover(ui) {
                            hovered_info =
                                Some(info_panel::history_control(t, s.language, module, act));
                        }
                    }
                    Tab::Updates => crate::update_panel::show(ui, t, &mut self.update, action),
                    Tab::Appearance => {
                        self.hovered_info = hovered_info;
                        self.language_card(ui, s, pal);
                        ui.add_space(6.0);
                        if ui.available_width() >= 880. {
                            ui.columns(2, |cols| {
                                self.theme_card(&mut cols[0], s, pal);
                                self.colormap_card(&mut cols[1], s, pal);
                            });
                        } else {
                            self.theme_card(ui, s, pal);
                            self.colormap_card(ui, s, pal);
                        }
                        self.monitor_card(ui, s, data, pal, action);
                        hovered_info = self.hovered_info.take();
                    }
                }
            });

        let mut footer_ui = ui.new_child(egui::UiBuilder::new().max_rect(footer_rect));
        footer_ui.set_clip_rect(footer_rect);
        footer_ui.horizontal_centered(|ui| {
            // Left side: status + sample rate + FPS selector + Diagnostics
            let (st_col, st_txt) = match data.status.state {
                State::Error => (pal.clip, t.footer_error),
                State::Running if data.frozen => (pal.warn, t.footer_paused),
                State::Running if data.audio.stale => (pal.warn, t.footer_wait),
                State::Running if data.audio.last_silent => (pal.muted, t.footer_silent),
                State::Running => (pal.live, t.footer_live),
                State::Recovering => (pal.warn, t.footer_retry),
                State::Starting | State::Reconfiguring => (pal.warn, t.footer_open),
                State::Stopped => (pal.muted, t.footer_stopped),
            };
            let st_resp = ui
                .label(
                    RichText::new(st_txt)
                        .font(FontId::monospace(11.0))
                        .strong()
                        .color(st_col),
                )
                .on_hover_text(&data.status.detail);
            info_panel::observe(&mut hovered_info, &st_resp, || {
                info_panel::footer_control(t, s.language, info_panel::FooterControl::Status)
            });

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
                    let resp = pill(ui, s.fps == fps, &fps.to_string(), pal);
                    info_panel::observe(&mut hovered_info, &resp, || {
                        info_panel::footer_control(t, s.language, info_panel::FooterControl::Fps)
                    });
                    if resp.clicked() {
                        s.fps = fps;
                    }
                }
                let diag_resp = pill(ui, s.diagnostics, "Diag", pal).on_hover_text(t.diag_hint);
                info_panel::observe(&mut hovered_info, &diag_resp, || {
                    info_panel::footer_control(t, s.language, info_panel::FooterControl::Diag)
                });
                if diag_resp.clicked() {
                    s.diagnostics = !s.diagnostics;
                }
                let vsync_resp = pill(ui, s.vsync, t.vsync, pal);
                info_panel::observe(&mut hovered_info, &vsync_resp, || {
                    info_panel::footer_control(t, s.language, info_panel::FooterControl::Vsync)
                });
                if vsync_resp.clicked() {
                    s.vsync = !s.vsync;
                }
            }

            ui.add_space(6.);
            let tight = footer_rect.width() < 780.0;
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let close_resp = footer_btn(
                    ui,
                    if tight { t.close } else { t.close_settings },
                    false,
                    pal,
                );
                info_panel::observe(&mut hovered_info, &close_resp, || {
                    info_panel::footer_control(t, s.language, info_panel::FooterControl::Close)
                });
                if close_resp.clicked() {
                    self.settings_open = false;
                    s.diagnostics = false;
                    self.show_help = false;
                    self.show_licenses = false;
                }
                let help_resp = footer_btn(ui, t.help, self.show_help, pal);
                info_panel::observe(&mut hovered_info, &help_resp, || {
                    info_panel::footer_control(t, s.language, info_panel::FooterControl::Help)
                });
                if help_resp.clicked() {
                    self.show_help = !self.show_help;
                    if self.show_help {
                        self.show_licenses = false;
                    }
                }
                let lic_resp = footer_btn(
                    ui,
                    if tight {
                        t.licenses_short
                    } else {
                        t.licenses_long
                    },
                    self.show_licenses,
                    pal,
                );
                info_panel::observe(&mut hovered_info, &lic_resp, || {
                    info_panel::footer_control(t, s.language, info_panel::FooterControl::Licenses)
                });
                if lic_resp.clicked() {
                    self.show_licenses = !self.show_licenses;
                    if self.show_licenses {
                        self.show_help = false;
                    }
                }
            });
        });

        if let Some(info_rect) = info_panel::panel_rect(full_drawer_rect, drawer_rect) {
            info_panel::show(ui, info_rect, hovered_info, pal);
        }
    }

    fn wave_cards(&mut self, ui: &mut Ui, s: &mut Settings, pal: ThemePalette) {
        let t = Strings::for_settings(s);
        ui.vertical(|ui| {
            if s.modules.is_enabled(ModuleKind::Waveform) {
                ui.push_id("waveform", |ui| {
                    self.waveform_card(ui, s, pal, t.waveform, false)
                });
            }
            if s.modules.is_enabled(ModuleKind::WaveTerrain) {
                let mut local = s.terrain_settings();
                ui.push_id("terrain", |ui| {
                    self.waveform_card(ui, &mut local, pal, t.wave_terrain, true)
                });
                s.terrain.channel = local.analysis.channel;
                s.terrain.options = local.waveform;
                s.terrain.color_mode = local.view.color_mode;
                s.terrain.ms = local.strip_ms;
                s.terrain.gain_db = local.strip_gain_db;
            }
        });
    }

    fn waveform_card(
        &mut self,
        ui: &mut Ui,
        s: &mut Settings,
        pal: ThemePalette,
        title: &str,
        is_terrain: bool,
    ) {
        let t = Strings::for_settings(s);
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
                            muted_label(ui, &format!("{}:", t.channel_1), pal);
                            for ch in [
                                Channel::Left,
                                Channel::Right,
                                Channel::Mid,
                                Channel::Side,
                                Channel::Pan,
                            ] {
                                let resp =
                                    pill(ui, s.analysis.channel == ch, t.channel_label(ch), pal);
                                info_panel::observe(&mut self.hovered_info, &resp, || {
                                    info_panel::channel_1(t, s.language, is_terrain, ch)
                                });
                                if resp.clicked() {
                                    s.analysis.channel = ch;
                                }
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            muted_label(ui, &format!("{}:", t.channel_2), pal);
                            for ch2 in [
                                Channel2::Off,
                                Channel2::Left,
                                Channel2::Right,
                                Channel2::Mid,
                                Channel2::Side,
                                Channel2::Pan,
                            ] {
                                let resp = pill(
                                    ui,
                                    s.waveform.channel_2 == ch2,
                                    t.channel_2_label(ch2),
                                    pal,
                                );
                                info_panel::observe(&mut self.hovered_info, &resp, || {
                                    info_panel::channel_2(t, s.language, is_terrain, ch2)
                                });
                                if resp.clicked() {
                                    s.waveform.channel_2 = ch2;
                                }
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            muted_label(ui, &format!("{}:", t.color_mode), pal);
                            for mode in [
                                WaveformColorMode::Static,
                                WaveformColorMode::MultiBand,
                                WaveformColorMode::ColorMap,
                            ] {
                                let resp = pill(
                                    ui,
                                    s.view.color_mode == mode,
                                    t.color_mode_label(mode),
                                    pal,
                                );
                                info_panel::observe(&mut self.hovered_info, &resp, || {
                                    info_panel::color_mode(t, s.language, is_terrain, mode)
                                });
                                if resp.clicked() {
                                    s.view.color_mode = mode;
                                }
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            muted_label(ui, &format!("{}:", t.history), pal);
                            for hist in [
                                WaveformHistory::Off,
                                WaveformHistory::Fast,
                                WaveformHistory::Slow,
                            ] {
                                let lbl = t.waveform_history_label(hist);
                                let resp = pill(ui, s.waveform.history == hist, lbl, pal);
                                info_panel::observe(&mut self.hovered_info, &resp, || {
                                    info_panel::wave_history(t, s.language, is_terrain, hist)
                                });
                                if resp.clicked() {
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
                            let link_resp = link_resp.on_hover_text(t.link_speed_hint);
                            info_panel::observe(&mut self.hovered_info, &link_resp, || {
                                info_panel::speed_link(t, s.language, is_terrain)
                            });
                            if link_resp.clicked() {
                                s.waveform.sync_speed = !s.waveform.sync_speed;
                            }
                            muted_label(ui, &format!("{}:", t.speed), pal);
                            let speed_resp =
                                speed_slider(ui, &mut s.waveform.speed, 165.0, t.speed_hint, pal);
                            info_panel::observe(&mut self.hovered_info, &speed_resp, || {
                                info_panel::speed_slider(t, s.language, is_terrain)
                            });
                        });
                    });

                    ui.add_space(if wide { 18. } else { 4. });

                    // Right column inside Waveform card: Loop, Timecode Overlay, Gain
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 8.0);
                        ui.horizontal_wrapped(|ui| {
                            muted_label(ui, "Loop:", pal);
                            let resp = toggle_switch(ui, &mut s.waveform.loop_mode, true, pal);
                            info_panel::observe(&mut self.hovered_info, &resp, || {
                                info_panel::loop_toggle(t, s.language, is_terrain)
                            });
                        });
                        ui.horizontal_wrapped(|ui| {
                            muted_label(ui, &format!("{}:", t.timecode_overlay), pal);
                            let resp =
                                toggle_switch(ui, &mut s.waveform.timecode_overlay, true, pal);
                            info_panel::observe(&mut self.hovered_info, &resp, || {
                                info_panel::timecode_toggle(t, s.language, is_terrain)
                            });
                        });
                        ui.horizontal_wrapped(|ui| {
                            muted_label(ui, "Gain:", pal);
                            let resp = ui.add(
                                egui::Slider::new(&mut s.strip_gain_db, -24.0..=24.0)
                                    .max_decimals(1)
                                    .suffix(" dB"),
                            );
                            info_panel::observe(&mut self.hovered_info, &resp, || {
                                info_panel::wave_gain(t, s.language, is_terrain)
                            });
                        });
                        let win_resp = ui.label(
                            RichText::new(format!("{}: {} ms", t.window, s.effective_strip_ms()))
                                .font(FontId::monospace(11.0))
                                .color(pal.muted),
                        );
                        info_panel::observe(&mut self.hovered_info, &win_resp, || {
                            info_panel::wave_window(t, s.language, is_terrain)
                        });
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
        let t = Strings::for_settings(s);
        ui.vertical(|ui| {
            section_title(ui, t.loudness, pal);
            ui.add_space(2.0);
            card_frame(pal).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(136.0);
                ui.spacing_mut().item_spacing = vec2(6., 5.);
                ui.spacing_mut().item_spacing = vec2(4.0, 6.0);
                let combo = egui::ComboBox::from_id_salt("loudness_mode_combo")
                    .width(168.0)
                    .selected_text(t.loudness_label(s.loudness))
                    .show_ui(ui, |ui| {
                        for mode in [
                            Loudness::Momentary,
                            Loudness::ShortTerm,
                            Loudness::Integrated,
                            Loudness::TruePeak,
                        ] {
                            let resp =
                                ui.selectable_value(&mut s.loudness, mode, t.loudness_label(mode));
                            info_panel::observe(&mut self.hovered_info, &resp, || {
                                info_panel::loudness_mode(t, s.language, mode)
                            });
                        }
                    });
                info_panel::observe(&mut self.hovered_info, &combo.response, || {
                    info_panel::loudness_mode(t, s.language, s.loudness)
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
                let reset_resp =
                    pill(ui, false, t.reset_loudness, pal).on_hover_text(t.reset_loudness_hint);
                info_panel::observe(&mut self.hovered_info, &reset_resp, || {
                    info_panel::loudness_reset(t, s.language)
                });
                if reset_resp.clicked() {
                    *action = Some(Action::Reset);
                }
            });
        });
    }

    fn cymatics_card(&mut self, ui: &mut Ui, s: &mut Settings, pal: ThemePalette) {
        let t = Strings::for_settings(s);
        ui.vertical(|ui| {
            section_title(ui, t.digital_cymatics, pal);
            card_frame(pal).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    muted_label(ui, &format!("{}:", t.source_label), pal);
                    for ch in [Channel::Left, Channel::Right, Channel::Mid, Channel::Side] {
                        let resp = pill(ui, s.cymatics.channel == ch, t.channel_label(ch), pal);
                        info_panel::observe(&mut self.hovered_info, &resp, || {
                            info_panel::cymatics_source(t, s.language, ch)
                        });
                        if resp.clicked() {
                            s.cymatics.channel = ch;
                        }
                    }
                });
                let gain_resp = ui.add(
                    egui::Slider::new(&mut s.cymatics.gain_db, -24.0..=36.0)
                        .text(t.gain)
                        .suffix(" dB"),
                );
                info_panel::observe(&mut self.hovered_info, &gain_resp, || {
                    info_panel::cymatics_param(t, s.language, info_panel::CymaticsParam::Gain)
                });
                let comp_resp = ui
                    .add(egui::Slider::new(&mut s.cymatics.complexity, 2..=16).text(t.complexity));
                info_panel::observe(&mut self.hovered_info, &comp_resp, || {
                    info_panel::cymatics_param(t, s.language, info_panel::CymaticsParam::Complexity)
                });
                let resp_slider = ui.add(
                    egui::Slider::new(&mut s.cymatics.response_ms, 20.0..=1000.0)
                        .text(t.response)
                        .suffix(" ms"),
                );
                info_panel::observe(&mut self.hovered_info, &resp_slider, || {
                    info_panel::cymatics_param(t, s.language, info_panel::CymaticsParam::Response)
                });
                let width_resp = ui.add(
                    egui::Slider::new(&mut s.cymatics.node_width, 0.03..=0.4)
                        .text(t.line_width)
                        .max_decimals(2),
                );
                info_panel::observe(&mut self.hovered_info, &width_resp, || {
                    info_panel::cymatics_param(t, s.language, info_panel::CymaticsParam::LineWidth)
                });
            });
        });
    }

    fn spectrum_card(&mut self, ui: &mut Ui, s: &mut Settings, pal: ThemePalette) {
        let t = Strings::for_settings(s);
        ui.vertical(|ui| {
            section_title(ui, t.spectrum, pal);
            ui.add_space(2.0);
            card_frame(pal).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(136.0);
                ui.spacing_mut().item_spacing = vec2(6., 5.);
                ui.horizontal(|ui| {
                    muted_label(ui, &format!("{}:", t.scale), pal);
                    let log_resp = pill(ui, s.view.scale == Scale::Log, "Log", pal);
                    info_panel::observe(&mut self.hovered_info, &log_resp, || {
                        info_panel::spectrum_param(
                            t,
                            s.language,
                            info_panel::SpectrumParam::ScaleLog,
                        )
                    });
                    if log_resp.clicked() {
                        s.view.scale = Scale::Log;
                    }
                    let lin_resp = pill(ui, s.view.scale == Scale::Linear, "Linear", pal);
                    info_panel::observe(&mut self.hovered_info, &lin_resp, || {
                        info_panel::spectrum_param(
                            t,
                            s.language,
                            info_panel::SpectrumParam::ScaleLinear,
                        )
                    });
                    if lin_resp.clicked() {
                        s.view.scale = Scale::Linear;
                    }
                });
                ui.horizontal(|ui| {
                    muted_label(ui, "FFT:", pal);
                    let div = (s.analysis.fft_size / s.analysis.hop_size).max(1);
                    for n in [2048, 4096, 8192] {
                        let resp = pill(ui, s.analysis.fft_size == n, &n.to_string(), pal);
                        info_panel::observe(&mut self.hovered_info, &resp, || {
                            info_panel::spectrum_param(
                                t,
                                s.language,
                                info_panel::SpectrumParam::Fft(n),
                            )
                        });
                        if resp.clicked() {
                            s.analysis.fft_size = n;
                            s.analysis.hop_size = n / div;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    muted_label(ui, &format!("{}:", t.window), pal);
                    let hann_resp = pill(ui, s.analysis.window == Window::Hann, "Hann", pal);
                    info_panel::observe(&mut self.hovered_info, &hann_resp, || {
                        info_panel::spectrum_param(
                            t,
                            s.language,
                            info_panel::SpectrumParam::WindowHann,
                        )
                    });
                    if hann_resp.clicked() {
                        s.analysis.window = Window::Hann;
                    }
                    let bh_resp = pill(
                        ui,
                        s.analysis.window == Window::BlackmanHarris,
                        "Blackman",
                        pal,
                    );
                    info_panel::observe(&mut self.hovered_info, &bh_resp, || {
                        info_panel::spectrum_param(
                            t,
                            s.language,
                            info_panel::SpectrumParam::WindowBlackman,
                        )
                    });
                    if bh_resp.clicked() {
                        s.analysis.window = Window::BlackmanHarris;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    muted_label(ui, &format!("{}:", t.mode_label), pal);
                    for mode in SpectrumMode::ALL {
                        let resp = pill(
                            ui,
                            s.view.spectrum_mode == mode,
                            t.spectrum_mode_label(mode),
                            pal,
                        );
                        info_panel::observe(&mut self.hovered_info, &resp, || {
                            info_panel::spectrum_param(
                                t,
                                s.language,
                                info_panel::SpectrumParam::Mode(mode),
                            )
                        });
                        if resp.clicked() {
                            s.view.spectrum_mode = mode;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    muted_label(ui, &format!("{}:", t.opacity_label), pal);
                    let resp = ui.add_enabled(
                        s.view.spectrum_mode != SpectrumMode::Fft,
                        egui::Slider::new(&mut s.view.color_bars_opacity, 0.0..=1.0)
                            .fixed_decimals(2),
                    );
                    info_panel::observe(&mut self.hovered_info, &resp, || {
                        info_panel::spectrum_param(
                            t,
                            s.language,
                            info_panel::SpectrumParam::ColorBarsOpacity,
                        )
                    });
                });
                ui.horizontal(|ui| {
                    muted_label(ui, &format!("{}:", t.color_map), pal);
                    let width = (ui.available_width() - 4.0).clamp(96.0, 160.0);
                    let combo = egui::ComboBox::from_id_salt("spectrum_color_map")
                        .selected_text(s.view.palette.label())
                        .width(width)
                        .show_ui(ui, |ui| {
                            for p in Palette::ALL_COLOR_MAPS {
                                let resp = ui.selectable_value(&mut s.view.palette, p, p.label());
                                info_panel::observe(&mut self.hovered_info, &resp, || {
                                    info_panel::spectrum_param(
                                        t,
                                        s.language,
                                        info_panel::SpectrumParam::ColorMap,
                                    )
                                });
                            }
                        })
                        .response
                        .on_hover_text(t.color_map_hint);
                    info_panel::observe(&mut self.hovered_info, &combo, || {
                        info_panel::spectrum_param(
                            t,
                            s.language,
                            info_panel::SpectrumParam::ColorMap,
                        )
                    });
                });
                let swatch_w = ui.available_width().max(24.0);
                let (swatch_r, swatch_resp) =
                    ui.allocate_exact_size(vec2(swatch_w, 6.0), Sense::hover());
                if ui.is_rect_visible(swatch_r) {
                    let painter = ui.painter();
                    let steps = 32usize;
                    let step_w = swatch_r.width() / steps as f32;
                    for i in 0..steps {
                        let t_pos = (i as f32 + 0.5) / steps as f32;
                        let [r, g, b] = s.view.palette.sample(t_pos);
                        let seg = Rect::from_min_max(
                            pos2(swatch_r.left() + i as f32 * step_w, swatch_r.top()),
                            pos2(
                                swatch_r.left() + (i + 1) as f32 * step_w + 0.5,
                                swatch_r.bottom(),
                            ),
                        );
                        painter.rect_filled(
                            seg,
                            CornerRadius::ZERO,
                            egui::Color32::from_rgb(r, g, b),
                        );
                    }
                    painter.rect_stroke(
                        swatch_r,
                        CornerRadius::ZERO,
                        Stroke::new(0.5, pal.border),
                        egui::StrokeKind::Inside,
                    );
                }
                let swatch_resp = swatch_resp.on_hover_text(t.color_map_hint);
                info_panel::observe(&mut self.hovered_info, &swatch_resp, || {
                    info_panel::spectrum_param(t, s.language, info_panel::SpectrumParam::ColorMap)
                });
                ui.horizontal(|ui| {
                    muted_label(ui, &format!("{}:", t.peak_hold), pal);
                    let resp = toggle_switch(ui, &mut s.view.peak_hold, true, pal);
                    info_panel::observe(&mut self.hovered_info, &resp, || {
                        info_panel::spectrum_param(
                            t,
                            s.language,
                            info_panel::SpectrumParam::PeakHold,
                        )
                    });
                });
                muted_label(
                    ui,
                    &format!(
                        "{} + {}",
                        t.channel_label(Channel::Mid),
                        t.channel_label(Channel::Side)
                    ),
                    pal,
                );
            });
        });
    }

    fn spectrogram_card(&mut self, ui: &mut Ui, s: &mut Settings, pal: ThemePalette) {
        let t = Strings::for_settings(s);
        ui.vertical(|ui| {
            section_title(ui, t.spectrogram, pal);
            ui.add_space(2.0);
            card_frame(pal).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(136.0);
                ui.spacing_mut().item_spacing = vec2(6., 5.);
                ui.horizontal(|ui| {
                    muted_label(ui, &format!("{}:", t.history), pal);
                    let resp = ui.add(
                        egui::Slider::new(&mut s.view.history_secs, 1.0..=30.0)
                            .max_decimals(0)
                            .suffix(" s"),
                    );
                    info_panel::observe(&mut self.hovered_info, &resp, || {
                        info_panel::spectrogram_param(t, s.language, false)
                    });
                });
                ui.horizontal(|ui| {
                    muted_label(ui, &format!("{}:", t.floor), pal);
                    let resp = ui.add(
                        egui::Slider::new(&mut s.view.floor_db, -144.0..=-36.0)
                            .max_decimals(0)
                            .suffix(" dB"),
                    );
                    info_panel::observe(&mut self.hovered_info, &resp, || {
                        info_panel::spectrogram_param(t, s.language, true)
                    });
                });
                muted_label(
                    ui,
                    &format!("{}: {}", t.map_label, s.view.palette.label()),
                    pal,
                );
            });
        });
    }

    fn scope_card(&mut self, ui: &mut Ui, s: &mut Settings, pal: ThemePalette) {
        let t = Strings::for_settings(s);
        ui.vertical(|ui| {
            section_title(ui, t.oscilloscope, pal);
            ui.add_space(2.0);
            let frame_resp = card_frame(pal)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(136.0);
                    ui.spacing_mut().item_spacing = vec2(6., 5.);
                    muted_label(ui, t.zero_crossing, pal);
                    muted_label(
                        ui,
                        &format!(
                            "{}: {}",
                            t.source_label,
                            t.channel_label(s.analysis.channel)
                        ),
                        pal,
                    );
                })
                .response;
            info_panel::observe(&mut self.hovered_info, &frame_resp, || {
                info_panel::scope_info(t, s.language)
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
        let t = Strings::for_settings(s);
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
                muted_label(ui, &format!("{}: {corr}", t.correlation), pal);
                ui.horizontal_wrapped(|ui| {
                    for style in render_engine::StereoStyle::ALL {
                        let resp = pill(
                            ui,
                            s.view.stereo_style == style,
                            t.stereo_style_label(style),
                            pal,
                        );
                        info_panel::observe(&mut self.hovered_info, &resp, || {
                            info_panel::stereo_style(s.language, style)
                        });
                        if resp.clicked() {
                            s.view.stereo_style = style;
                        }
                    }
                });
                let width_resp = ui
                    .add(
                        egui::Slider::new(&mut s.view.stereo_width, 0.5..=2.0)
                            .text(t.stereo_width)
                            .suffix("×")
                            .fixed_decimals(2),
                    )
                    .on_hover_text(t.stereo_width_hint);
                info_panel::observe(&mut self.hovered_info, &width_resp, || {
                    info_panel::stereo_width(s.language)
                });
                muted_label(ui, "Side ↔  ·  Mid ↕", pal);
            });
        });
    }

    fn vu_card(&mut self, ui: &mut Ui, s: &mut Settings, data: &Dashboard<'_>, pal: ThemePalette) {
        let t = Strings::for_settings(s);
        ui.vertical(|ui| {
            section_title(ui, "VU", pal);
            ui.add_space(2.0);
            card_frame(pal).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(136.0);
                ui.spacing_mut().item_spacing = vec2(6., 5.);
                muted_label(ui, &format!("{}:", t.vu_ref), pal);
                let ref_resp = ui.add(
                    egui::Slider::new(&mut s.analysis.vu_reference_db, -24.0..=-6.0)
                        .max_decimals(0)
                        .suffix(" dB"),
                );
                info_panel::observe(&mut self.hovered_info, &ref_resp, || {
                    info_panel::vu_ref(s.language)
                });
                let vu = data
                    .snapshot
                    .map_or_else(|| "---".to_owned(), |f| format!("{:+.1} VU", f.levels.vu));
                muted_label(ui, &format!("{}: {vu}", t.current), pal);
            });
        });
    }

    fn modules_card(&mut self, ui: &mut Ui, s: &mut Settings, pal: ThemePalette) {
        let t = Strings::for_settings(s);
        ui.vertical(|ui| {
            section_title(ui, t.modules_card_title, pal);
            ui.add_space(2.);
            card_frame(pal).show(ui, |ui| {
                ui.set_min_height(136.);
                choices(ui, &ModuleKind::ALL, 102., 4, |ui, k, w| {
                    let resp = grid_pill(ui, s.modules.is_enabled(k), t.module_label(k), w, pal);
                    info_panel::observe(&mut self.hovered_info, &resp, || {
                        info_panel::module_toggle(t, s.language, k)
                    });
                    if resp.clicked() {
                        s.modules.toggle(k);
                    }
                });
            });
        });
    }
    fn language_card(&mut self, ui: &mut Ui, s: &mut Settings, pal: ThemePalette) {
        let t = Strings::for_settings(s);
        ui.vertical(|ui| {
            section_title(ui, t.language_name, pal);
            ui.add_space(2.);
            card_frame(pal).show(ui, |ui| {
                ui.set_min_height(48.);
                ui.horizontal_wrapped(|ui| {
                    let en_resp = pill(ui, s.language == app_config::Language::En, "English", pal);
                    info_panel::observe(&mut self.hovered_info, &en_resp, || {
                        info_panel::appearance_control(
                            t,
                            s.language,
                            info_panel::AppearanceControl::LanguageEn,
                        )
                    });
                    if en_resp.clicked() {
                        s.language = app_config::Language::En;
                    }
                    let id_resp = pill(
                        ui,
                        s.language == app_config::Language::Id,
                        "Bahasa Indonesia",
                        pal,
                    );
                    info_panel::observe(&mut self.hovered_info, &id_resp, || {
                        info_panel::appearance_control(
                            t,
                            s.language,
                            info_panel::AppearanceControl::LanguageId,
                        )
                    });
                    if id_resp.clicked() {
                        s.language = app_config::Language::Id;
                    }
                });
            });
        });
    }

    fn theme_card(&mut self, ui: &mut Ui, s: &mut Settings, pal: ThemePalette) {
        let t = Strings::for_settings(s);
        ui.vertical(|ui| {
            section_title(ui, t.theme, pal);
            card_frame(pal).show(ui, |ui| {
                choices(ui, &ThemeName::ALL, 128., 5, |ui, k, w| {
                    let resp = grid_pill(ui, s.theme == k, k.label(), w, pal);
                    info_panel::observe(&mut self.hovered_info, &resp, || {
                        info_panel::appearance_control(
                            t,
                            s.language,
                            info_panel::AppearanceControl::ThemeBtn,
                        )
                    });
                    if resp.clicked() {
                        s.theme = k;
                    }
                });
            });
        });
    }
    fn colormap_card(&mut self, ui: &mut Ui, s: &mut Settings, pal: ThemePalette) {
        let t = Strings::for_settings(s);
        ui.vertical(|ui| {
            section_title(ui, t.color_map, pal);
            card_frame(pal).show(ui, |ui| {
                choices(ui, &Palette::ALL_COLOR_MAPS, 166., 4, |ui, k, w| {
                    let resp = grid_pill(
                        ui,
                        s.view.palette == k && s.view.color_mode == WaveformColorMode::ColorMap,
                        k.label(),
                        w,
                        pal,
                    )
                    .on_hover_text(t.color_map_hint);
                    info_panel::observe(&mut self.hovered_info, &resp, || {
                        info_panel::appearance_control(
                            t,
                            s.language,
                            info_panel::AppearanceControl::ColorMapBtn,
                        )
                    });
                    if resp.clicked() {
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
        let t = Strings::for_settings(s);
        ui.vertical(|ui| {
            section_title(ui, t.audio_source, pal);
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
                        let resp = pill(ui, s.access_mode == mode, t.access_label(mode), pal);
                        info_panel::observe(&mut self.hovered_info, &resp, || {
                            info_panel::audio_access(t, s.language, mode)
                        });
                        if resp.clicked() {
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
                            Source::Loopback(None) => t.default_output.to_owned(),
                            Source::Input(None) => t.default_input.to_owned(),
                            Source::Process { name, pid } => {
                                format!("{} · {name} (PID {pid})", t.app_prefix)
                            }
                            #[cfg(target_os = "linux")]
                            Source::ApplicationStream { name, index } => {
                                format!("{} · {name} (stream {index})", t.app_prefix)
                            }
                            Source::DawBridge { port } => format!("DAW Bridge (127.0.0.1:{port})"),
                            Source::Demo => "Demo · Stereo".to_owned(),
                            Source::Silence => t.demo_silence.to_owned(),
                            _ => t.device_unavailable.to_owned(),
                        },
                        |d| d.name.clone(),
                    );
                ui.horizontal(|ui| {
                    let combo = egui::ComboBox::from_id_salt("mini_audio_source")
                        .width((ui.available_width() - 84.).clamp(60., 520.))
                        .selected_text(&current_name)
                        .truncate()
                        .show_ui(ui, |ui| {
                            let groups = [
                                (SourceCategory::SystemOutput, t.group_os_output),
                                (SourceCategory::AudioInput, t.group_audio_inputs),
                                (SourceCategory::Application, t.group_running_apps),
                                (SourceCategory::DawBridge, "DAW PLUGIN BRIDGE"),
                                (SourceCategory::Synthetic, t.group_test_signals),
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
                            if ui.button(t.refresh_sources).clicked() {
                                *action = Some(Action::Refresh);
                                ui.close();
                            }
                        });
                    info_panel::observe(&mut self.hovered_info, &combo.response, || {
                        info_panel::audio_control(t, s.language, info_panel::AudioControl::Dropdown)
                    });
                    let ref_resp = pill(ui, false, t.refresh, pal).on_hover_text(t.refresh_hint);
                    info_panel::observe(&mut self.hovered_info, &ref_resp, || {
                        info_panel::audio_control(t, s.language, info_panel::AudioControl::Refresh)
                    });
                    if ref_resp.clicked() {
                        *action = Some(Action::Refresh);
                    }
                });

                // Channel Routing matrix (matching Screenshot 1 bottom-right!)
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(t.channel_routing)
                            .font(FontId::monospace(10.5))
                            .color(pal.accent),
                    );
                    ui.add_space(8.0);
                    let mono_resp =
                        pill(ui, s.routing.mono, "Mono", pal).on_hover_text(t.mono_hint);
                    info_panel::observe(&mut self.hovered_info, &mono_resp, || {
                        info_panel::audio_control(t, s.language, info_panel::AudioControl::Mono)
                    });
                    if mono_resp.clicked() {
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
                            let resp = routing_cell(ui, selected, "L", pal);
                            info_panel::observe(&mut self.hovered_info, &resp, || {
                                info_panel::audio_control(
                                    t,
                                    s.language,
                                    info_panel::AudioControl::MatrixLeft,
                                )
                            });
                            if resp.clicked() {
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
                            let resp = routing_cell(ui, selected, "R", pal);
                            info_panel::observe(&mut self.hovered_info, &resp, || {
                                info_panel::audio_control(
                                    t,
                                    s.language,
                                    info_panel::AudioControl::MatrixRight,
                                )
                            });
                            if resp.clicked() {
                                s.routing.right = ch as u8;
                            }
                        }
                        ui.end_row();
                    });
            });
        });
    }

    fn monitor_card(
        &mut self,
        ui: &mut Ui,
        s: &Settings,
        data: &Dashboard<'_>,
        pal: ThemePalette,
        action: &mut Option<Action>,
    ) {
        let t = Strings::for_settings(s);
        ui.vertical(|ui| {
            section_title(ui, "Monitor", pal);
            ui.add_space(2.);
            card_frame(pal).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(136.);
                let fit_resp = pill(ui, false, t.auto_fit_monitor, pal);
                info_panel::observe(&mut self.hovered_info, &fit_resp, || {
                    info_panel::appearance_control(
                        t,
                        s.language,
                        info_panel::AppearanceControl::AutoFit,
                    )
                });
                if fit_resp.clicked() {
                    *action = Some(Action::Reposition(crate::RepositionTarget::FitMonitor));
                }
                if data.monitors.len() > 1 {
                    ui.horizontal_wrapped(|ui| {
                        for (idx, mon) in data.monitors.iter().enumerate() {
                            let resp = pill(ui, mon.is_current, &format!("#{}", idx + 1), pal)
                                .on_hover_text(&mon.label);
                            info_panel::observe(&mut self.hovered_info, &resp, || {
                                info_panel::appearance_control(
                                    t,
                                    s.language,
                                    info_panel::AppearanceControl::SwitchMonitor,
                                )
                            });
                            if resp.clicked() {
                                *action = Some(Action::MoveToMonitor(idx));
                            }
                        }
                    });
                }
            });
        });
    }

    fn show_help_card(&self, ui: &mut Ui, t: &Strings, pal: ThemePalette) {
        card_frame(pal).show(ui, |ui| {
            section_title(ui, t.help_title, pal);
            ui.label(
                RichText::new(t.help_text)
                    .font(FontId::monospace(11.0))
                    .color(pal.text),
            );
        });
    }

    pub(crate) fn show_about(&mut self, ctx: &egui::Context, t: &Strings, pal: ThemePalette) {
        if !self.show_licenses {
            return;
        }
        let response = egui::Modal::new(egui::Id::unique("about_application"))
            .frame(card_frame(pal))
            .show(ctx, |ui| {
                ui.set_width((ctx.content_rect().width() - 64.).clamp(120., 520.));
                let mut close = false;
                ui.horizontal(|ui| {
                    ui.heading(t.about);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = ui.button("×").on_hover_text(t.close_about).clicked();
                    });
                });
                ui.label(RichText::new("RustMeters").strong().color(pal.accent));
                ui.monospace(format!("{} {}", t.version_label, env!("CARGO_PKG_VERSION")));
                ui.label("SpectraWaves");
                ui.separator();
                ScrollArea::vertical()
                    .id_salt("about_license_scroll")
                    .max_height((ctx.content_rect().height() - 210.).clamp(30., 340.))
                    .show(ui, |ui| {
                        ui.label(RichText::new("GNU AGPL v3.0 (AGPL-3.0-only)").strong());
                        ui.label(t.licensed_under);
                        ui.hyperlink_to(
                            t.view_license_github,
                            "https://github.com/SpectraWaves/rustmeters/blob/main/LICENSE",
                        );
                        ui.hyperlink_to(
                            t.source_code_link,
                            "https://github.com/SpectraWaves/rustmeters",
                        );
                        ui.add_space(8.);
                        egui::CollapsingHeader::new(t.full_license_text).show(ui, |ui| {
                            ui.add(
                                egui::Label::new(include_str!(
                                    "../../../assets/licenses/project-AGPL-3.0-only.txt"
                                ))
                                .wrap()
                                .selectable(true),
                            );
                        });
                        ui.separator();
                        ui.label(RichText::new(t.third_party).strong());
                        ui.label(t.built_with);
                        ui.label(t.embedded_fonts);
                        ui.label(t.third_party_note);
                    });
                ui.add_space(6.);
                close |= ui.button(t.close).clicked();
                close
            });
        if response.inner || response.should_close() {
            self.show_licenses = false;
        }
    }

    fn show_diagnostics_card(
        &self,
        ui: &mut Ui,
        t: &Strings,
        data: &Dashboard<'_>,
        pal: ThemePalette,
    ) {
        card_frame(pal).show(ui, |ui| {
            section_title(ui, t.diagnostics, pal);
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

        for tab in [Tab::Modules, Tab::Audio, Tab::Appearance, Tab::Updates] {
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
                assert_eq!(
                    labels
                        .iter()
                        .any(|(name, _)| name == "Check for updates on startup"),
                    tab == Tab::Updates,
                    "{tab:?} {width} update toggle"
                );
            }
        }
    }
    s.language = app_config::Language::Id;
    controls.drawer_tab = Tab::Appearance;
    let rect = Rect::from_min_size(egui::Pos2::ZERO, vec2(1280., 600.));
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
                Some(t.galley.text().to_owned())
            } else {
                None
            }
        })
        .collect();
    output.drop_without_applying_deltas();
    assert!(labels.iter().any(|name| name == "Bahasa"));
    assert!(labels.iter().any(|name| name == "Tema"));
    assert!(labels.iter().any(|name| name == "Tampilan"));
}
