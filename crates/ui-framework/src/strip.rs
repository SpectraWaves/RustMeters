use crate::{
    Action, Controls, Dashboard,
    chrome::resize_borders,
    i18n::Strings,
    info_panel,
    theme::{ThemePalette, palette},
};
use app_config::{Loudness, ModuleKind, Settings};
use audio_capture::State;
use egui::{Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, Ui, pos2, vec2};
use render_engine::{Layout, Rect as Viewport, Scale};

fn mono_text(
    p: &egui::Painter,
    at: egui::Pos2,
    anchor: Align2,
    s: impl ToString,
    size: f32,
    color: Color32,
) {
    p.text(at, anchor, s, FontId::monospace(size), color);
}

fn draw_module_order_controls(
    ui: &mut Ui,
    r: Rect,
    kind: ModuleKind,
    s: &mut Settings,
    pal: ThemePalette,
    hovered_info: &mut Option<info_panel::HoverInfo>,
) {
    let t = Strings::for_settings(s);
    let w = 48.0;
    let h = 16.0;
    if r.width() < w + 8.0 || r.height() < h + 8.0 {
        return;
    }
    let box_rect = Rect::from_min_size(pos2(r.right() - w - 4.0, r.bottom() - h - 4.0), vec2(w, h));
    ui.painter()
        .rect_filled(box_rect, CornerRadius::same(1), pal.toolbar_bg);
    ui.painter().rect_stroke(
        box_rect,
        CornerRadius::same(1),
        Stroke::new(1.0, pal.border),
        egui::StrokeKind::Inside,
    );
    let cell_w = w / 3.0;
    for (idx, sym, tip) in [
        (0, "<", t.move_left),
        (1, "^", t.cycle_width),
        (2, ">", t.move_right),
    ] {
        let cell = Rect::from_min_size(
            pos2(box_rect.left() + idx as f32 * cell_w, box_rect.top()),
            vec2(cell_w, h),
        );
        let resp = ui
            .interact(
                cell,
                ui.scope_id().with(("mod_ctl", kind.index(), idx)),
                Sense::click(),
            )
            .on_hover_text(tip);
        info_panel::observe(hovered_info, &resp, || {
            info_panel::strip_order(s.language, kind, idx)
        });
        if resp.hovered() {
            ui.painter()
                .rect_filled(cell, CornerRadius::same(1), pal.control_hover);
        }
        // Draw crisp mini triangles instead of relying on font arrows
        let c = cell.center();
        let col = if resp.hovered() { pal.accent } else { pal.text };
        let tri = match sym {
            "<" => vec![
                pos2(c.x - 2.6, c.y),
                pos2(c.x + 2.0, c.y - 2.6),
                pos2(c.x + 2.0, c.y + 2.6),
            ],
            ">" => vec![
                pos2(c.x + 2.6, c.y),
                pos2(c.x - 2.0, c.y - 2.6),
                pos2(c.x - 2.0, c.y + 2.6),
            ],
            _ => vec![
                pos2(c.x, c.y - 2.6),
                pos2(c.x - 2.8, c.y + 2.0),
                pos2(c.x + 2.8, c.y + 2.0),
            ],
        };
        ui.painter()
            .add(egui::Shape::convex_polygon(tri, col, Stroke::NONE));
        if resp.clicked() {
            match idx {
                0 => s.modules.move_left(kind),
                1 => s.modules.cycle_scale(kind),
                _ => s.modules.move_right(kind),
            }
        }
    }
}

fn draw_loudness_module(
    ui: &mut Ui,
    r: Rect,
    s: &mut Settings,
    data: &Dashboard<'_>,
    pal: ThemePalette,
    peak_hold: &mut [f32; 2],
    expanded: bool,
) -> egui::Response {
    let t = Strings::for_settings(s);
    let p = ui.painter_at(r);
    p.rect_filled(r, 0.0, pal.meter_bg);
    p.vline(
        r.left(),
        r.y_range(),
        Stroke::new(1.0, pal.border.gamma_multiply(0.75)),
    );

    let frame = data.snapshot;
    let mut peaks = [0.0_f32; 2];
    if let Some(f) = frame {
        for pair in &f.stereo {
            peaks[0] = peaks[0].max(pair[0].abs());
            peaks[1] = peaks[1].max(pair[1].abs());
        }
    }

    // Smooth peak hold decay per channel
    for i in 0..2 {
        let db = (20.0 * peaks[i].max(1e-6).log10()).clamp(-60.0, 0.0);
        if data.frozen {
            // Keep current hold while paused
        } else if db >= peak_hold[i] {
            peak_hold[i] = db;
        } else {
            peak_hold[i] = (peak_hold[i] - 0.35).max(db).max(-60.0);
        }
    }

    let compact = r.width() < 118.0;
    let scale_x = r.left() + if compact { 6.0 } else { 26.0 };
    let top = r.top() + 6.0;
    let bottom = r.bottom() - 6.0;
    let span = (bottom - top).max(1.0);
    let y_for_db = |db: f32| top + span * (-db / 60.0).clamp(0.0, 1.0);

    // Crisp dB ticks matching Screenshot 2: 0, 6, 12, 24, 36, 50
    if !compact {
        let ticks: &[i32] = if r.height() < 80.0 {
            &[0, 12, 24, 50]
        } else {
            &[0, 6, 12, 24, 36, 50]
        };
        for &db in ticks {
            let y = y_for_db(-(db as f32));
            mono_text(
                &p,
                pos2(scale_x - 5.0, y),
                Align2::RIGHT_CENTER,
                db.to_string(),
                8.5,
                pal.muted,
            );
            p.hline(
                (scale_x - 3.5)..=(scale_x - 1.0),
                y,
                Stroke::new(1.0, pal.muted.gamma_multiply(0.7)),
            );
        }
    }

    // Dual stereo vertical peak bars matching Screenshot 2
    let bar_w = if compact { 7.0 } else { 8.0 };
    let bar_gap = 4.0;
    let bars_left = scale_x + 2.0;
    for i in 0..2 {
        let x0 = bars_left + i as f32 * (bar_w + bar_gap);
        let track = Rect::from_min_max(pos2(x0, top), pos2(x0 + bar_w, bottom));
        p.rect_filled(track, 0.0, pal.control_bg);

        let db = (20.0 * peaks[i].max(1e-6).log10()).clamp(-60.0, 0.0);
        let fill_top = y_for_db(db);
        if fill_top < bottom - 0.5 {
            let fill = Rect::from_min_max(pos2(x0, fill_top), pos2(x0 + bar_w, bottom));
            p.rect_filled(fill, 0.0, pal.accent);
        }
        // Clip cap when >= 0 dBFS
        if peaks[i] >= 0.995 {
            p.rect_filled(
                Rect::from_min_max(pos2(x0, top), pos2(x0 + bar_w, top + 3.0)),
                0.0,
                pal.clip,
            );
        }
        // Peak hold hairline
        if peak_hold[i] > -59.0 {
            let hy = y_for_db(peak_hold[i]);
            p.hline(
                x0..=(x0 + bar_w),
                hy,
                Stroke::new(1.3, pal.text.gamma_multiply(0.9)),
            );
        }
    }

    // Top-right crisp light pill readout matching Screenshot 2 (`-6.96LUFS`)
    let readout_left = bars_left + 2.0 * bar_w + bar_gap + 5.0;
    let readout_avail = (r.right() - readout_left - 4.0).max(0.0);
    if readout_avail >= 44.0 {
        let text = match s.loudness {
            Loudness::Momentary => frame
                .and_then(|f| f.levels.momentary_lufs)
                .map_or_else(|| "--- LUFS".to_owned(), |v| format!("{v:.2}LUFS")),
            Loudness::ShortTerm => frame
                .and_then(|f| f.levels.short_term_lufs)
                .map_or_else(|| "--- LUFS".to_owned(), |v| format!("{v:.2}LUFS")),
            Loudness::Integrated => frame
                .and_then(|f| f.levels.integrated_lufs)
                .map_or_else(|| "--- LUFS".to_owned(), |v| format!("{v:.2}LUFS")),
            Loudness::TruePeak => frame
                .and_then(|f| f.levels.true_peak_db)
                .map_or_else(|| "--- dBTP".to_owned(), |v| format!("{v:.2}dBTP")),
        };
        let badge_h = 22.0;
        let badge_y = r.top() + 12.0;
        let badge_rect = Rect::from_min_max(
            pos2(readout_left, badge_y),
            pos2(r.right() - 4.0, (badge_y + badge_h).min(r.bottom() - 4.0)),
        );
        let badge_bg = if data.frozen { pal.warn } else { pal.accent };
        p.rect_filled(badge_rect, CornerRadius::same(1), badge_bg);
        let font_sz = if readout_avail >= 74.0 { 11.0 } else { 9.5 };
        mono_text(
            &p,
            badge_rect.center(),
            Align2::CENTER_CENTER,
            text,
            font_sz,
            pal.accent_text,
        );

        // Subtle mode label below badge when height allows
        if r.height() >= 76.0 {
            let mode_tag = t.loudness_tag(s.loudness);
            mono_text(
                &p,
                pos2(badge_rect.center().x, badge_rect.bottom() + 10.0),
                Align2::CENTER_CENTER,
                mode_tag,
                8.5,
                pal.muted,
            );
        }
    }

    // Click to cycle Loudness mode (avoid overlapping order arrows when expanded)
    let click_rect = if expanded {
        Rect::from_min_max(
            r.min,
            pos2(r.right(), (r.bottom() - 22.0).max(r.top() + 1.0)),
        )
    } else {
        r
    };
    let resp = ui
        .interact(
            click_rect,
            ui.scope_id().with("loudness_cycle"),
            Sense::click(),
        )
        .on_hover_text(t.loudness_cycle_hint);
    if resp.clicked() {
        s.loudness = s.loudness.next();
    }
    resp
}

fn draw_vu_module(ui: &mut Ui, r: Rect, data: &Dashboard<'_>, pal: ThemePalette) {
    let p = ui.painter_at(r);
    p.rect_filled(r, 0.0, pal.meter_bg);
    p.vline(
        r.left(),
        r.y_range(),
        Stroke::new(1.0, pal.border.gamma_multiply(0.75)),
    );

    let vu = data.snapshot.map_or(-24.0, |f| f.levels.vu);
    let norm = ((vu + 20.0) / 23.0).clamp(0.0, 1.0);
    let zero_x = r.left() + 10.0 + (r.width() - 20.0) * (20.0 / 23.0);

    mono_text(
        &p,
        pos2(r.left() + 8.0, r.top() + 10.0),
        Align2::LEFT_CENTER,
        "VU",
        10.0,
        pal.muted,
    );
    let reading = if data.snapshot.is_some() {
        format!("{vu:+.1} VU")
    } else {
        "--- VU".to_owned()
    };
    mono_text(
        &p,
        pos2(r.right() - 8.0, r.top() + 10.0),
        Align2::RIGHT_CENTER,
        reading,
        10.5,
        if vu > 0.0 { pal.clip } else { pal.accent },
    );

    let bar = Rect::from_min_max(
        pos2(r.left() + 10.0, r.center().y - 8.0),
        pos2(r.right() - 10.0, r.center().y + 8.0),
    );
    if bar.width() > 20.0 {
        p.rect_filled(bar, 1.0, pal.control_bg);
        let fill_x = bar.left() + bar.width() * norm;
        if fill_x > bar.left() {
            let safe_end = fill_x.min(zero_x);
            if safe_end > bar.left() {
                p.rect_filled(
                    Rect::from_min_max(bar.min, pos2(safe_end, bar.bottom())),
                    1.0,
                    pal.accent,
                );
            }
            if fill_x > zero_x {
                p.rect_filled(
                    Rect::from_min_max(pos2(zero_x, bar.top()), pos2(fill_x, bar.bottom())),
                    1.0,
                    pal.clip,
                );
            }
        }
        p.vline(
            zero_x,
            (bar.top() - 3.0)..=(bar.bottom() + 3.0),
            Stroke::new(1.2, pal.warn),
        );
        for &(val, lbl) in &[
            (-20.0, "-20"),
            (-10.0, "-10"),
            (-3.0, "-3"),
            (0.0, "0"),
            (3.0, "+3"),
        ] {
            let tx = bar.left() + bar.width() * ((val + 20.0) / 23.0);
            mono_text(
                &p,
                pos2(tx, bar.bottom() + 10.0),
                Align2::CENTER_CENTER,
                lbl,
                8.5,
                pal.muted,
            );
        }
    }
}

#[derive(Default)]
pub(super) struct Divider {
    hover: Option<(egui::Id, f64)>,
    dragging: Option<(egui::Id, f32)>,
}

impl Divider {
    const DELAY: f64 = 3.0;

    fn show(
        &mut self,
        ui: &mut Ui,
        strip: Rect,
        rects: &[(ModuleKind, Rect)],
        s: &mut Settings,
        pal: ThemePalette,
    ) {
        let (now, press, pos) = ui.input(|i| {
            (
                i.time,
                i.pointer
                    .primary_pressed()
                    .then(|| i.pointer.press_origin())
                    .flatten(),
                i.pointer.interact_pos(),
            )
        });
        let mut over = false;
        let popup = egui::Popup::is_any_open(ui.ctx());
        for pair in rects.windows(2) {
            let [(left, a), (right, b)] = [pair[0], pair[1]];
            let x = a.right();
            let id = ui
                .scope_id()
                .with(("meter_divider", left.index(), right.index()));
            let zone = Rect::from_center_size(
                pos2(x, strip.center().y),
                vec2(
                    14.0_f32.min(a.width()).min(b.width()),
                    (strip.height() - 16.).max(0.),
                ),
            );
            // Reserve this lane even when pressing before the hover delay.
            ui.interact(zone, id, Sense::click_and_drag());
            let hovered = !popup && self.dragging.is_none() && ui.rect_contains_pointer(zone);
            if !popup
                && self.dragging.is_none()
                && let Some(origin) = press.filter(|p| zone.contains(*p))
                && ui.ctx().layer_id_at(origin) == Some(ui.layer_id())
            {
                self.dragging = Some((id, origin.x - x));
            }
            let grab = self.dragging.filter(|(key, _)| *key == id);
            let mut ready = grab.is_some();
            if hovered || ready {
                over = true;
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                if self.hover.map(|h| h.0) != Some(id) {
                    self.hover = Some((id, now));
                }
                let elapsed = now - self.hover.unwrap().1;
                ready |= elapsed >= Self::DELAY;
                if let Some((_, offset)) = grab {
                    if let Some(pos) = pos {
                        resize_pair(s, strip.width(), pair[0], pair[1], pos.x - offset - x);
                    }
                } else if !ready {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_secs_f64(
                            Self::DELAY - elapsed,
                        ));
                }
            }
            let stroke = if ready {
                Stroke::new(6., pal.accent)
            } else if hovered {
                Stroke::new(1.5, pal.accent.gamma_multiply(0.8))
            } else {
                Stroke::new(1., pal.border.gamma_multiply(0.75))
            };
            ui.painter().vline(x, strip.y_range(), stroke);
            if ready {
                let center = pos2(x, strip.center().y);
                ui.painter().rect_filled(
                    Rect::from_center_size(center, vec2(14., 30.)),
                    6.,
                    pal.accent,
                );
                for dx in [-2., 2.] {
                    ui.painter().vline(
                        x + dx,
                        (center.y - 6.)..=(center.y + 6.),
                        Stroke::new(1., pal.accent_text),
                    );
                }
            }
        }
        if !over {
            self.hover = None;
        }
        if !over || !ui.input(|i| i.pointer.primary_down()) {
            self.dragging = None;
        }
    }
}

// Preserve the pair's combined width. Loudness uses pixels, other meters use
// relative weights, so convert through the current pixels per unit of weight.
fn resize_pair(
    s: &mut Settings,
    width: f32,
    left: (ModuleKind, Rect),
    right: (ModuleKind, Rect),
    delta: f32,
) {
    if delta == 0. {
        return;
    }
    let flex = if left.0 == ModuleKind::Loudness {
        right
    } else {
        left
    };
    let unit = flex.1.width() / s.modules.weight(flex.0);
    if unit <= 0. {
        return;
    }
    let limits = |kind: ModuleKind| {
        if kind == ModuleKind::Loudness {
            (138., loudness_width(width, 0.5), loudness_width(width, 2.5))
        } else {
            let base = unit * kind.default_weight();
            (base, (base * 0.5).max(42.), base * 2.5)
        }
    };
    let (la, lmin, lmax) = limits(left.0);
    let (ra, rmin, rmax) = limits(right.0);
    let (a, b) = (left.1.width(), right.1.width());
    let low = (lmin - a).max(b - rmax).min(0.);
    let high = (lmax - a).min(b - rmin).max(0.);
    let shift = delta.clamp(low, high);
    if shift == 0. {
        return;
    }
    s.modules.scale[left.0.index()] = ((a + shift) / la).clamp(0.5, 2.5);
    s.modules.scale[right.0.index()] = ((b - shift) / ra).clamp(0.5, 2.5);
}

// Energy balance is independent of phase correlation. Equal channel levels
// must stay centered for mono, antiphase and uncorrelated stereo signals.
fn stereo_pan(samples: &[[f32; 2]]) -> Option<f32> {
    let [left, right] = samples.iter().fold([0.0_f64; 2], |[l, r], v| {
        [l + (v[0] as f64).powi(2), r + (v[1] as f64).powi(2)]
    });
    let total = left + right;
    (total > 1e-16 && total.is_finite()).then(|| ((right - left) / total).clamp(-1.0, 1.0) as f32)
}

fn loudness_width(strip_w: f32, scale: f32) -> f32 {
    let max_w = (strip_w * 0.38).max(1.0);
    let min_w = 96.0_f32.min(max_w);
    (138.0 * scale).clamp(min_w, max_w)
}

fn compute_module_rects(
    strip: Rect,
    active: &[ModuleKind],
    s: &Settings,
) -> Vec<(ModuleKind, Rect)> {
    if active.is_empty() || strip.width() < 2.0 || strip.height() < 2.0 {
        return Vec::new();
    }
    if active.len() == 1 {
        return vec![(active[0], strip)];
    }
    // Keep Loudness compact and crisp on the right (like Screenshot 2!) unless it's scaled up
    let mut fixed_total = 0.0_f32;
    let mut flex_weight = 0.0_f32;
    for &kind in active {
        if kind == ModuleKind::Loudness {
            fixed_total += loudness_width(strip.width(), s.modules.scale[kind.index()]);
        } else {
            flex_weight += s.modules.weight(kind);
        }
    }
    let flex_avail = (strip.width() - fixed_total).max(1.0);
    let mut x = strip.left();
    let mut out = Vec::with_capacity(active.len());
    for (i, &kind) in active.iter().enumerate() {
        let w = if i + 1 == active.len() {
            (strip.right() - x).max(1.0)
        } else if kind == ModuleKind::Loudness {
            loudness_width(strip.width(), s.modules.scale[kind.index()])
        } else {
            flex_avail * (s.modules.weight(kind) / flex_weight.max(0.01))
        };
        let rect = Rect::from_min_max(
            pos2(x, strip.top()),
            pos2((x + w).min(strip.right()), strip.bottom()),
        );
        out.push((kind, rect));
        x = rect.right();
    }
    out
}

impl Controls {
    pub fn expanded(&self, s: &Settings) -> bool {
        s.floating && (self.settings_open || s.diagnostics)
    }

    pub(crate) fn strip(
        &mut self,
        ui: &mut Ui,
        s: &mut Settings,
        data: &Dashboard<'_>,
        action: &mut Option<Action>,
    ) -> Layout {
        let t = Strings::for_settings(s);
        let pal = palette(s.theme);
        let screen = ui.ctx().content_rect();
        let expanded = self.expanded(s);
        self.hovered_info = None;

        // Top strip area (responsive clamp so drawer always stays usable on 800x600 & 720p)
        let mut strip = screen;
        if expanded {
            let max_top = (screen.height() - 220.0)
                .min(screen.height() * 0.34)
                .max(52.0);
            let target_h = (s.strip_height as f32).clamp(52.0, max_top);
            strip.max.y = strip.top() + target_h;
        }

        // Note: GPU meters render underneath egui, and swapchain already clears
        // to pal.meter_bg. Do NOT paint an opaque rect over GPU meter viewports.

        let active_modules = s.modules.active();
        let module_rects = compute_module_rects(strip, &active_modules, s);
        let ppp = ui.ctx().pixels_per_point();
        let to_vp = |r: Rect| {
            Viewport::new(
                r.left() * ppp,
                r.top() * ppp,
                r.width() * ppp,
                r.height() * ppp,
            )
        };

        let mut layout = Layout::default();
        let rate = data
            .snapshot
            .map_or(data.status.sample_rate, |f| f.header.sample_rate);

        if active_modules.is_empty() {
            mono_text(
                ui.painter(),
                strip.center(),
                Align2::CENTER_CENTER,
                t.no_modules,
                12.0,
                pal.muted,
            );
            let drag = ui.interact(strip, ui.scope_id().with("empty_strip_drag"), Sense::drag());
            if drag.drag_started_by(egui::PointerButton::Primary) {
                *action = Some(Action::Drag);
            }
        }

        for &(kind, rect) in &module_rects {
            let module_data = Dashboard {
                snapshot: self.histories.frame(kind, data.snapshot),
                frozen: data.frozen || self.histories.paused(kind),
                ..*data
            };
            let data = &module_data;
            // The window drag must never compete with a divider.
            let mut body = rect;
            let margin = 7.0_f32.min(rect.width() * 0.5);
            if rect.left() > strip.left() {
                body.min.x += margin;
            }
            if rect.right() < strip.right() {
                body.max.x -= margin;
            }
            if rect.width() < 8.0 || rect.height() < 8.0 {
                continue;
            }
            let timecode = |ui: &Ui, enabled: bool| {
                if enabled {
                    let secs = data.snapshot.map_or(0.0, |f| {
                        if f.header.sample_rate > 0 {
                            f.header.latest_sample as f64 / f.header.sample_rate as f64
                        } else {
                            0.0
                        }
                    });
                    let mins = (secs / 60.0).floor() as u64;
                    let rem = secs - mins as f64 * 60.0;
                    let tc = format!("{mins:02}:{rem:05.2}  ·  {}Hz", rate);
                    let p = ui.painter_at(rect);
                    let badge = Rect::from_min_size(
                        pos2(rect.left() + 6.0, rect.bottom() - 22.0),
                        vec2(150.0, 17.0),
                    );
                    p.rect_filled(badge, CornerRadius::same(1), pal.toolbar_bg);
                    mono_text(
                        &p,
                        badge.center(),
                        Align2::CENTER_CENTER,
                        tc,
                        10.0,
                        pal.text,
                    );
                }
            };
            match kind {
                ModuleKind::DigitalCymatics => {
                    self.cymatics.paint(ui, rect, data.snapshot, s);
                    if ui
                        .interact(body, ui.scope_id().with("cymatics_drag"), Sense::drag())
                        .drag_started()
                    {
                        *action = Some(Action::Drag);
                    }
                }
                ModuleKind::WaveTerrain => {
                    let terrain = s.terrain_settings();
                    if self.histories.paused(kind) {
                        self.terrain.replay_if_needed(
                            self.histories.selected_frames(kind),
                            data.snapshot,
                            &terrain,
                        );
                    }
                    self.terrain.paint(ui, rect, data.snapshot, &terrain);
                    timecode(ui, terrain.waveform.timecode_overlay);
                    if ui
                        .interact(body, ui.scope_id().with("terrain_drag"), Sense::drag())
                        .drag_started()
                    {
                        *action = Some(Action::Drag);
                    }
                }
                ModuleKind::Waveform => {
                    layout.waveform = to_vp(crate::terrain::split_wave(ui, rect, data.snapshot, s));
                    let drag = ui.interact(body, ui.scope_id().with("wave_drag"), Sense::drag());
                    if drag.drag_started_by(egui::PointerButton::Primary) {
                        *action = Some(Action::Drag);
                    }
                    timecode(ui, s.waveform.timecode_overlay);
                }
                ModuleKind::Loudness => {
                    let resp = draw_loudness_module(
                        ui,
                        rect,
                        s,
                        data,
                        pal,
                        &mut self.peak_hold_db,
                        expanded,
                    );
                    info_panel::observe(&mut self.hovered_info, &resp, || {
                        info_panel::loudness_badge(t, s.language)
                    });
                }
                ModuleKind::Spectrum => {
                    layout.spectrum = to_vp(rect);
                    let hover = ui.interact(
                        body,
                        ui.scope_id().with("spec_hover"),
                        Sense::click_and_drag(),
                    );
                    if hover.drag_started_by(egui::PointerButton::Primary) {
                        *action = Some(Action::Drag);
                    }
                    if let Some(f) = data.snapshot {
                        let bins = if f.mid_db.is_empty() {
                            &f.smoothed_db
                        } else {
                            &f.mid_db
                        };
                        if rate > 0 && f.header.fft_size > 0 && !f.header.silent {
                            let resolution = rate as f32 / f.header.fft_size as f32;
                            let peak = bins
                                .iter()
                                .enumerate()
                                .filter(|(k, db)| {
                                    (20.0..=250.0).contains(&(*k as f32 * resolution))
                                        && db.is_finite()
                                        && **db > -72.
                                })
                                .max_by(|a, b| a.1.total_cmp(b.1));
                            if let Some((k, db)) = peak {
                                let hz = k as f32 * resolution;
                                let x = match s.view.scale {
                                    Scale::Log => {
                                        (hz / 20.).ln() / ((rate as f32 * 0.5) / 20.).ln()
                                    }
                                    Scale::Linear => hz / (rate as f32 * 0.5),
                                };
                                let x = rect.left() + x.clamp(0., 1.) * rect.width();
                                let p = ui.painter_at(rect);
                                p.vline(
                                    x,
                                    rect.y_range(),
                                    Stroke::new(1., pal.muted.gamma_multiply(0.6)),
                                );
                                mono_text(
                                    &p,
                                    pos2(
                                        x.clamp(
                                            rect.left() + 75.,
                                            (rect.right() - 75.).max(rect.left() + 75.),
                                        ),
                                        rect.top() + 10.,
                                    ),
                                    Align2::CENTER_CENTER,
                                    format!(
                                        "{} · {hz:.0}Hz {db:.1}dB",
                                        crate::piano::note_name(hz)
                                    ),
                                    9.5,
                                    pal.accent,
                                );
                            }
                        }
                    }
                }
                ModuleKind::Spectrogram => {
                    layout.spectrogram = to_vp(rect);
                    let drag = ui.interact(body, ui.scope_id().with("sgram_drag"), Sense::drag());
                    if drag.drag_started_by(egui::PointerButton::Primary) {
                        *action = Some(Action::Drag);
                    }
                }
                ModuleKind::Oscilloscope => {
                    layout.scope = to_vp(rect);
                    let drag = ui.interact(body, ui.scope_id().with("scope_drag"), Sense::drag());
                    if drag.drag_started_by(egui::PointerButton::Primary) {
                        *action = Some(Action::Drag);
                    }
                }
                ModuleKind::Stereometer => {
                    let canvas = Rect::from_min_max(
                        rect.min + vec2(5.0, 4.0),
                        pos2(
                            rect.right() - 5.0,
                            (rect.bottom() - 23.0).max(rect.top() + 5.0),
                        ),
                    );
                    let sq = Rect::from_center_size(
                        canvas.center(),
                        egui::Vec2::splat(canvas.width().min(canvas.height()).max(1.0)),
                    );
                    layout.stereo = to_vp(sq);
                    let drag = ui.interact(body, ui.scope_id().with("stereo_drag"), Sense::drag());
                    if drag.drag_started_by(egui::PointerButton::Primary) {
                        *action = Some(Action::Drag);
                    }
                    let p = ui.painter_at(rect);
                    let bar = Rect::from_min_max(
                        pos2(rect.left() + 10.0, rect.bottom() - 16.0),
                        pos2(
                            (rect.right() - 10.0).max(rect.left() + 10.0),
                            rect.bottom() - 13.0,
                        ),
                    );
                    p.rect_filled(bar, 1.0, pal.control_bg);
                    p.vline(
                        bar.center().x,
                        (bar.top() - 3.0)..=(bar.bottom() + 3.0),
                        Stroke::new(1.0, pal.muted),
                    );
                    let pan = data.snapshot.and_then(|f| stereo_pan(&f.stereo));
                    let x =
                        bar.center().x + pan.unwrap_or(0.0) * (bar.width() * 0.5 - 3.0).max(0.0);
                    p.rect_filled(
                        Rect::from_center_size(pos2(x, bar.center().y), vec2(5.0, 5.0)),
                        1.0,
                        if pan.is_some() { pal.accent } else { pal.muted },
                    );
                    if rect.width() >= 65.0 {
                        for (x, text, align) in [
                            (bar.left(), "L", Align2::LEFT_BOTTOM),
                            (bar.center().x, "C", Align2::CENTER_BOTTOM),
                            (bar.right(), "R", Align2::RIGHT_BOTTOM),
                        ] {
                            mono_text(
                                &p,
                                pos2(x, rect.bottom() - 1.0),
                                align,
                                text,
                                8.0,
                                pal.muted,
                            );
                        }
                    }
                    let correlation = data
                        .snapshot
                        .and_then(|f| f.levels.correlation)
                        .map_or_else(|| "—".to_owned(), |c| format!("{c:+.2}"));
                    let bal_resp = ui
                        .interact(
                            bar.expand(4.0),
                            ui.scope_id().with("stereo_balance"),
                            Sense::hover(),
                        )
                        .on_hover_text(format!(
                            "{} · L / C / R\n{} {correlation}",
                            t.stereo_balance, t.correlation
                        ));
                    info_panel::observe(&mut self.hovered_info, &bal_resp, || {
                        info_panel::stereo_balance_bar(s.language)
                    });
                }
                ModuleKind::Vu => {
                    draw_vu_module(ui, rect, data, pal);
                    let drag = ui.interact(body, ui.scope_id().with("vu_drag"), Sense::drag());
                    if drag.drag_started_by(egui::PointerButton::Primary) {
                        *action = Some(Action::Drag);
                    }
                }
            }

            if expanded {
                draw_module_order_controls(ui, rect, kind, s, pal, &mut self.hovered_info);
            }
        }

        self.divider.show(ui, strip, &module_rects, s, pal);

        // Status overlay when stopped or encountering an audio error (clean, unobtrusive)
        if data.snapshot.is_none() && strip.height() >= 68.0 {
            let is_err = matches!(data.status.state, State::Error | State::Recovering);
            let msg = if is_err {
                Some(data.status.detail.as_str())
            } else if !data.active {
                Some(t.audio_paused_strip)
            } else {
                None
            };
            if let Some(text) = msg {
                let target = module_rects.first().map_or(strip, |(_, r)| *r);
                let box_w = (text.len() as f32 * 7.2 + 24.0).min(target.width() - 16.0);
                if box_w > 90.0 {
                    let badge = Rect::from_center_size(
                        pos2(target.center().x, target.center().y + 10.0),
                        vec2(box_w, 24.0),
                    );
                    ui.painter()
                        .rect_filled(badge, CornerRadius::same(2), pal.toolbar_bg);
                    mono_text(
                        ui.painter(),
                        badge.center(),
                        Align2::CENTER_CENTER,
                        text,
                        11.0,
                        if is_err { pal.warn } else { pal.text },
                    );
                }
            }
        } else if !expanded && !data.notice.is_empty() && strip.height() >= 76.0 {
            mono_text(
                ui.painter(),
                pos2(strip.left() + 10.0, strip.bottom() - 8.0),
                Align2::LEFT_BOTTOM,
                data.notice,
                10.5,
                pal.warn,
            );
        }

        // Floating top-left custom toolbar (Screenshot 1 & 2!) — drawn before
        // the drawer so hovered toolbar items update the Info panel same-frame.
        self.show_toolbar(ui, strip, s, data, pal, action);

        // Integrated Settings Drawer below strip when expanded (Screenshot 1!)
        if expanded {
            let drawer = Rect::from_min_max(strip.left_bottom(), screen.max);
            self.show_drawer(ui, drawer, s, data, pal, action);
        }

        // Crisp 1px outer hairline border on the frameless desktop window
        ui.painter().rect_stroke(
            screen,
            0.0,
            Stroke::new(1.0, pal.border.gamma_multiply(0.65)),
            egui::StrokeKind::Inside,
        );

        // Invisible frameless window edge/corner resize handles
        if self.divider.dragging.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            if matches!(action, Some(Action::Drag)) {
                *action = None;
            }
        } else {
            resize_borders(ui, screen, action);
        }

        layout
    }
}

#[cfg(test)]
mod divider_tests {
    use super::*;
    use egui::{CursorIcon, Event, Modifiers, PointerButton};

    #[test]
    fn hover_delay_drag_and_leave() {
        let ctx = egui::Context::default();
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

        let mut settings = Settings::default();
        let strip = Rect::from_min_size(egui::Pos2::ZERO, vec2(900., 120.));
        let active = [ModuleKind::Waveform, ModuleKind::Loudness];
        let start = compute_module_rects(strip, &active, &settings)[0].1.right();
        let mut frame = |time, x, press: Option<bool>| {
            let pos = pos2(x, 60.);
            let mut events = vec![Event::PointerMoved(pos)];
            if let Some(pressed) = press {
                events.push(Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
            }
            let out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(strip),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let output = controls.show(ui, &mut settings, &data);
                    assert!(!matches!(output.action, Some(Action::Drag)));
                },
            );
            let cursor = out.platform_output.cursor_icon;
            out.drop_without_applying_deltas();
            cursor
        };
        frame(0., start, None);
        assert_eq!(frame(0.1, start, None), CursorIcon::ResizeHorizontal);
        frame(0.11, start + 4., Some(true));
        assert_eq!(frame(0.12, start + 24., None), CursorIcon::ResizeHorizontal);
        frame(0.13, start + 24., Some(false));
        assert_eq!(frame(0.15, start + 20., None), CursorIcon::ResizeHorizontal);
        frame(0.16, start + 20., Some(true));
        frame(0.17, start, None);
        frame(0.18, start, Some(false));
        assert_eq!(frame(2.99, start, None), CursorIcon::ResizeHorizontal);
        assert_eq!(frame(3.11, start, None), CursorIcon::ResizeHorizontal);
        frame(3.2, start, Some(true));
        frame(3.3, start - 40., None);
        frame(3.4, start - 40., Some(false));
        assert_ne!(frame(3.5, 20., None), CursorIcon::ResizeHorizontal);
        let finish = compute_module_rects(strip, &active, &settings)[0].1.right();
        assert!((finish - start + 40.).abs() < 0.1, "{finish} vs {start}");
    }

    #[test]
    fn resize_leaves_other_meters_in_place() {
        let strip = Rect::from_min_size(egui::Pos2::ZERO, vec2(1200., 120.));
        let active = [
            ModuleKind::Spectrum,
            ModuleKind::Waveform,
            ModuleKind::Loudness,
            ModuleKind::Vu,
        ];
        let mut s = Settings::default();
        for (i, dx) in [(0, 30.), (1, -30.), (2, 20.)] {
            let before = compute_module_rects(strip, &active, &s);
            resize_pair(&mut s, 1200., before[i], before[i + 1], dx);
            let after = compute_module_rects(strip, &active, &s);
            for j in 0..active.len() {
                let shift = if i == j { dx } else { 0. };
                assert!((after[j].1.right() - before[j].1.right() - shift).abs() < 0.01);
            }
            s.modules.validate().unwrap();
        }
    }
}

#[test]
fn stereo_balance_is_centered_independently_of_phase() {
    assert_eq!(stereo_pan(&[[0.5, 0.5]; 32]), Some(0.0));
    assert_eq!(stereo_pan(&[[0.5, -0.5]; 32]), Some(0.0));
    assert_eq!(stereo_pan(&[[0.5, 0.0]; 32]), Some(-1.0));
    assert_eq!(stereo_pan(&[[0.0, 0.5]; 32]), Some(1.0));
    assert_eq!(stereo_pan(&[[0.0, 0.0]; 32]), None);
}
