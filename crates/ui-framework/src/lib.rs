mod chrome;
mod cymatics;
mod drawer;
mod history;
mod i18n;
mod info_panel;
mod layout;
mod piano;
mod preset_panel;
mod settings;
mod source_picker;
mod strip;
mod terrain;
mod theme;
mod toolbar;
mod update_panel;

use app_config::{DpiMode, ResolvedDpi, Settings};
use audio_capture::{Device, Source, State, Status};
use egui::{Align2, FontId, Key, RichText, Ui, vec2};
use theme::*;
pub use theme::{apply_theme, palette};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorChoice {
    pub label: String,
    pub is_current: bool,
}

pub struct Dashboard<'a> {
    pub status: &'a Status,
    pub active: bool,
    pub frozen: bool,
    pub devices: &'a [Device],
    pub presets: &'a [String],
    pub snapshot: Option<&'a analysis_engine::Snapshot>,
    pub history_seconds: f32,
    pub audio: audio_capture::Metrics,
    pub dsp: analysis_engine::Metrics,
    pub fps: f32,
    pub diagnostics: &'a str,
    pub notice: &'a str,
    pub display: ResolvedDpi,
    pub monitors: &'a [MonitorChoice],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeEdge {
    North,
    South,
    East,
    West,
    NorthEast,
    NorthWest,
    SouthEast,
    SouthWest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepositionTarget {
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Center,
    FullWidth,
    CompactDefault,
    FitMonitor,
}

#[derive(Debug, Clone)]
pub enum Action {
    Start(Source),
    Stop,
    Refresh,
    Freeze,
    Reset,
    Defaults,
    Load(String),
    Save(String),
    Drag,
    Resize(ResizeEdge),
    Minimize,
    Quit,
    Reposition(RepositionTarget),
    MoveToMonitor(usize),
    CheckForUpdates,
    DownloadUpdate,
    RestartUpdate,
    SkipUpdate,
    RemindLater,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UpdateStatus {
    Idle,
    Checking,
    Available,
    Downloading,
    Downloaded,
    Installing,
    UpToDate,
    Failed,
}

/// Plain snapshot the desktop session fills before every frame; the panel
/// only reads it and reports clicks back through `Action`.
#[derive(Debug, Clone, PartialEq)]
pub struct UpdateView {
    pub current_version: String,
    pub status: UpdateStatus,
    pub latest_version: String,
    pub mandatory: bool,
    pub notes: String,
    pub notes_url: String,
    pub received: u64,
    pub total: u64,
    pub enabled: bool,
    pub include_prereleases: bool,
    pub error: String,
    pub confirm_restart: bool,
}

impl Default for UpdateView {
    fn default() -> Self {
        Self {
            current_version: String::new(),
            status: UpdateStatus::Idle,
            latest_version: String::new(),
            mandatory: false,
            notes: String::new(),
            notes_url: String::new(),
            received: 0,
            total: 0,
            enabled: true,
            include_prereleases: false,
            error: String::new(),
            confirm_restart: false,
        }
    }
}

pub struct Controls {
    pub histories: history::Histories,
    pub update: UpdateView,
    divider: strip::Divider,
    toolbar_until: Option<f64>,
    drawer_tab: drawer::Tab,
    hovered_info: Option<info_panel::HoverInfo>,
    terrain: terrain::Terrain,
    cymatics: cymatics::Cymatics,
    pub source: Source,
    pub settings_open: bool,
    preset: String,
    peak_hold_db: [f32; 2],
    show_help: bool,
    show_licenses: bool,
    last_visual_key: Option<(app_config::ThemeName, bool)>,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            divider: Default::default(),
            toolbar_until: None,
            drawer_tab: Default::default(),
            hovered_info: None,
            terrain: Default::default(),
            cymatics: Default::default(),
            histories: Default::default(),
            update: UpdateView::default(),
            source: Source::default_os_audio(),
            settings_open: false,
            preset: String::new(),
            peak_hold_db: [-60.0; 2],
            show_help: false,
            show_licenses: false,
            last_visual_key: None,
        }
    }
}

pub struct Output {
    pub plots: render_engine::Layout,
    pub action: Option<Action>,
}

fn metric(value: Option<f32>) -> String {
    value.map_or_else(|| "—".to_owned(), |v| format!("{v:.1}"))
}

impl Controls {
    pub(crate) fn toggle(&self, running: bool) -> Action {
        if running {
            Action::Stop
        } else {
            Action::Start(self.source.clone())
        }
    }

    pub fn show(&mut self, ui: &mut Ui, s: &mut Settings, data: &Dashboard<'_>) -> Output {
        let t = i18n::Strings::for_settings(s);
        let visual_key = (s.theme, s.floating);
        if self.last_visual_key != Some(visual_key) {
            sync_visuals(ui.ctx(), s.theme, s.floating);
            self.last_visual_key = Some(visual_key);
        }

        let mut action = None;
        if !ui.ctx().egui_wants_keyboard_input() {
            ui.input_mut(|i| {
                if i.consume_key(egui::Modifiers::COMMAND, Key::Plus)
                    || i.consume_key(egui::Modifiers::COMMAND, Key::Equals)
                {
                    let base = if s.dpi_mode == DpiMode::Custom {
                        s.ui_scale
                    } else {
                        data.display.effective_scale
                    };
                    s.dpi_mode = DpiMode::Custom;
                    s.ui_scale = ((base * 4.0).round() / 4.0 + 0.25).clamp(0.5, 4.0);
                }
                if i.consume_key(egui::Modifiers::COMMAND, Key::Minus) {
                    let base = if s.dpi_mode == DpiMode::Custom {
                        s.ui_scale
                    } else {
                        data.display.effective_scale
                    };
                    s.dpi_mode = DpiMode::Custom;
                    s.ui_scale = ((base * 4.0).round() / 4.0 - 0.25).clamp(0.5, 4.0);
                }
                if i.consume_key(egui::Modifiers::COMMAND, Key::Num0) {
                    s.dpi_mode = DpiMode::Auto;
                    s.ui_scale = 1.0;
                }
                let mut key = |k| i.consume_key(egui::Modifiers::NONE, k);
                if key(Key::Space) {
                    action = Some(self.toggle(data.active && data.status.state != State::Error));
                }
                if key(Key::F) && data.active {
                    action = Some(Action::Freeze);
                }
                if key(Key::R) {
                    action = Some(Action::Reset);
                }
                if key(Key::P) {
                    let pin = s.pinned();
                    *pin = !*pin;
                }
                if key(Key::D) {
                    s.diagnostics = !s.diagnostics;
                }
                if key(Key::S) {
                    self.settings_open = !self.settings_open;
                }
                if key(Key::M) {
                    s.floating = !s.floating;
                    self.settings_open = false;
                    s.diagnostics = false;
                }
                if self.show_licenses {
                    if key(Key::Escape) {
                        self.show_licenses = false;
                    }
                    return;
                }
                if key(Key::Escape) {
                    self.settings_open = false;
                    s.diagnostics = false;
                    self.show_help = false;
                    self.show_licenses = false;
                }
            });
        }

        if s.floating {
            let plots = self.strip(ui, s, data, &mut action);
            self.show_about(ui.ctx(), t, palette(s.theme));
            return Output { plots, action };
        }

        egui::Panel::top("controls").show(ui, |ui| {
            ui.add_space(5.);
            let wide = ui.available_width() >= 1070.;
            ui.horizontal_wrapped(|ui| {
                if wide {
                    let (r, _) = ui.allocate_exact_size(vec2(24., 26.), egui::Sense::hover());
                    for (x, h) in [5., 13., 21., 9., 15.].into_iter().enumerate() {
                        let c = r.left_center() + vec2(2. + x as f32 * 4.5, 0.);
                        ui.painter().rect_filled(
                            egui::Rect::from_center_size(c, vec2(2.8, h)),
                            1.4,
                            MINT,
                        );
                    }
                    ui.label(RichText::new(t.audio_meter).strong().size(17.));
                    ui.separator();
                }
                self.picker(ui, t, data, &mut action);
                ui.add_enabled_ui(data.active, |ui| {
                    if ui
                        .selectable_label(
                            data.frozen,
                            if data.frozen { t.resume } else { t.freeze },
                        )
                        .on_hover_text(t.freeze_hint)
                        .clicked()
                    {
                        action = Some(Action::Freeze);
                    }
                    if ui.button(t.reset).on_hover_text(t.reset_hint).clicked() {
                        action = Some(Action::Reset);
                    }
                });
                if wide {
                    ui.separator();
                    settings::channel(ui, t, &mut s.analysis.channel);
                    settings::layout(ui, t, &mut s.layout);
                }
                ui.menu_button(t.presets_menu, |ui| {
                    self.presets(ui, t, data.presets, &mut action)
                });
                if ui
                    .selectable_label(self.settings_open, t.settings)
                    .clicked()
                {
                    self.settings_open = !self.settings_open;
                }
                if ui
                    .button("Mini Bar")
                    .on_hover_text(t.mini_bar_hint)
                    .clicked()
                {
                    s.floating = true;
                    self.settings_open = false;
                    s.diagnostics = false;
                }
                if wide && ui.selectable_label(s.always_on_top, t.pin).clicked() {
                    s.always_on_top = !s.always_on_top;
                }
            });
            ui.add_space(5.);
        });
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let (color, state) = match data.status.state {
                    State::Error => (WARN, t.state_error),
                    State::Running if data.frozen => (WARN, t.state_frozen),
                    State::Running if data.audio.stale => (WARN, t.state_no_packets),
                    State::Running
                        if data.audio.last_silent
                            || data.snapshot.is_some_and(|s| s.header.silent) =>
                    {
                        (MINT, t.state_silent)
                    }
                    State::Running => (MINT, t.state_live),
                    State::Recovering => (WARN, t.state_recovering),
                    State::Starting | State::Reconfiguring => (WARN, t.state_starting),
                    State::Stopped => (MUTED, t.state_stopped),
                };
                ui.colored_label(color, RichText::new(state).strong())
                    .on_hover_text(&data.status.detail);
                if data.status.sample_rate > 0 {
                    ui.monospace(format!(
                        "{} Hz  ·  {} ch",
                        data.status.sample_rate, data.status.channels
                    ));
                }
                if let Some(snap) = data.snapshot {
                    let l = snap.levels;
                    ui.separator();
                    ui.monospace(format!("Peak {:.1}   RMS {:.1} dBFS", l.peak_db, l.rms_db));
                    if l.clipped {
                        ui.colored_label(WARN, "CLIP");
                    }
                }
                ui.separator();
                let gaps = data.dsp.gaps.max(data.audio.gaps);
                ui.colored_label(
                    if gaps > 0 { WARN } else { MUTED },
                    format!("{} {gaps}   {} {}", t.gaps, t.dropped, data.audio.dropped),
                );
                if ui
                    .selectable_label(
                        s.diagnostics,
                        format!("{:.0} FPS   /   {}", data.fps, t.diagnostics),
                    )
                    .clicked()
                {
                    s.diagnostics = !s.diagnostics;
                }
            });
            if matches!(data.status.state, State::Error | State::Recovering) {
                ui.colored_label(WARN, &data.status.detail);
            }
            if !data.notice.is_empty() {
                ui.colored_label(WARN, data.notice);
            }
            if s.analysis.extended
                && let Some(snap) = data.snapshot
            {
                let l = snap.levels;
                ui.monospace(format!(
                    "M {}   S {}   I {} LUFS    LRA {} LU    TP {} dBTP    {:+.1} VU",
                    metric(l.momentary_lufs),
                    metric(l.short_term_lufs),
                    metric(l.integrated_lufs),
                    metric(l.lra),
                    metric(l.true_peak_db),
                    l.vu
                ));
            }
        });
        let area = ui.available_rect_before_wrap().shrink(9.);
        let plots = layout::plots(ui, area, s, data);
        if !data.active && data.snapshot.is_none() {
            let pos = area.center();
            let msg = t.choose_source;
            let box_rect = egui::Rect::from_center_size(pos, vec2(344., 40.));
            ui.painter().rect_filled(box_rect, 6., EDGE);
            ui.painter().text(
                pos,
                Align2::CENTER_CENTER,
                msg,
                FontId::proportional(14.),
                TEXT,
            );
        }
        egui::Window::new(t.settings)
            .open(&mut self.settings_open)
            .anchor(Align2::RIGHT_TOP, vec2(-12., 54.))
            .default_height(680.)
            .resizable(true)
            .vscroll(true)
            .max_height((ui.ctx().content_rect().height() - 110.).max(140.))
            .show(ui.ctx(), |ui| {
                settings::show(ui, s);
                ui.separator();
                update_panel::show(ui, t, &mut self.update, &mut action);
                ui.separator();
                self.histories.panel(ui);
            });
        egui::Window::new(t.diagnostics)
            .open(&mut s.diagnostics)
            .default_pos(egui::pos2(24., 66.))
            .default_width(515.)
            .resizable(true)
            .show(ui.ctx(), |ui| {
                ui.monospace(data.diagnostics);
                ui.label(&data.status.detail);
            });
        self.show_about(ui.ctx(), t, palette(s.theme));
        Output { plots, action }
    }
}
