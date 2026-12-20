use crate::{Action, ResizeEdge, theme::ThemePalette};
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Painter, Pos2, Rect, Response, Sense,
    Stroke, Ui, pos2, vec2,
};
use std::f32::consts::TAU;

/// Handle custom borderless window resizing on all four edges and corners.
///
/// This is called last in the strip UI so a press on an edge/corner wins over
/// the module move-drag handlers registered earlier in the same frame (they
/// only *start* a drag, which is exactly the press this checks). Clicks set
/// their action on release, when `primary_pressed` is false, so they are not
/// overridden. The window keeps whatever size this produces: nothing snaps
/// it back to full monitor width afterwards.
pub fn resize_borders(ui: &mut Ui, screen: Rect, action: &mut Option<Action>) {
    if egui::Popup::is_any_open(ui.ctx()) {
        return;
    }
    let edge = 8.0;
    let corner = 12.0;
    let (l, t, r, b) = (screen.left(), screen.top(), screen.right(), screen.bottom());
    // Corners first so the diagonal cursor/direction wins at the corners.
    let zones: [(ResizeEdge, Rect, CursorIcon); 8] = [
        (
            ResizeEdge::NorthWest,
            Rect::from_min_max(pos2(l, t), pos2(l + corner, t + corner)),
            CursorIcon::ResizeNwSe,
        ),
        (
            ResizeEdge::NorthEast,
            Rect::from_min_max(pos2(r - corner, t), pos2(r, t + corner)),
            CursorIcon::ResizeNeSw,
        ),
        (
            ResizeEdge::SouthWest,
            Rect::from_min_max(pos2(l, b - corner), pos2(l + corner, b)),
            CursorIcon::ResizeNeSw,
        ),
        (
            ResizeEdge::SouthEast,
            Rect::from_min_max(pos2(r - corner, b - corner), pos2(r, b)),
            CursorIcon::ResizeNwSe,
        ),
        (
            ResizeEdge::North,
            Rect::from_min_max(pos2(l, t), pos2(r, t + edge)),
            CursorIcon::ResizeVertical,
        ),
        (
            ResizeEdge::South,
            Rect::from_min_max(pos2(l, b - edge), pos2(r, b)),
            CursorIcon::ResizeVertical,
        ),
        (
            ResizeEdge::West,
            Rect::from_min_max(pos2(l, t), pos2(l + edge, b)),
            CursorIcon::ResizeHorizontal,
        ),
        (
            ResizeEdge::East,
            Rect::from_min_max(pos2(r - edge, t), pos2(r, b)),
            CursorIcon::ResizeHorizontal,
        ),
    ];

    let pointer = ui.ctx().pointer_hover_pos();
    let pressed = ui.input(|i| i.pointer.primary_pressed());
    for (dir, rect, cursor) in zones {
        if pointer.is_some_and(|p| rect.contains(p)) {
            ui.ctx().set_cursor_icon(cursor);
            if pressed {
                *action = Some(Action::Resize(dir));
            }
            break;
        }
    }
}

/// Crisp MiniMeters-style geometric M waveform logo.
pub fn paint_logo(p: &Painter, r: Rect, color: Color32) {
    let w = r.width();
    let h = r.height();
    let x = r.left();
    let y = r.top();
    let pts = [
        pos2(x + w * 0.08, y + h * 0.78),
        pos2(x + w * 0.22, y + h * 0.20),
        pos2(x + w * 0.40, y + h * 0.74),
        pos2(x + w * 0.54, y + h * 0.26),
        pos2(x + w * 0.68, y + h * 0.78),
        pos2(x + w * 0.80, y + h * 0.42),
        pos2(x + w * 0.92, y + h * 0.60),
    ];
    p.add(egui::Shape::line(pts.to_vec(), Stroke::new(1.8, color)));
}

/// 2x4 dot drag handle.
pub fn paint_grip(p: &Painter, r: Rect, color: Color32) {
    let cx = r.center().x;
    let cy = r.center().y;
    for col in [-1.8_f32, 1.8] {
        for row in [-4.5_f32, -1.5, 1.5, 4.5] {
            p.rect_filled(
                Rect::from_center_size(pos2(cx + col, cy + row), vec2(1.6, 1.6)),
                0.0,
                color,
            );
        }
    }
}

/// Minimize underscore icon `_`.
pub fn paint_minimize(p: &Painter, r: Rect, color: Color32) {
    let y = r.bottom() - 4.5;
    p.hline((r.left() + 4.0)..=(r.right() - 4.0), y, Stroke::new(1.6, color));
}

/// Preset 3-pane layout box icon.
pub fn paint_preset_icon(p: &Painter, r: Rect, color: Color32) {
    let b = Rect::from_center_size(r.center(), vec2(11.0, 10.0));
    p.rect_stroke(b, 1.0, Stroke::new(1.2, color), egui::StrokeKind::Inside);
    let mid_x = b.left() + 4.5;
    p.vline(mid_x, b.y_range(), Stroke::new(1.1, color));
    p.hline(mid_x..=b.right(), b.center().y, Stroke::new(1.1, color));
}

/// Reposition / dock bar + upward triangle icon.
pub fn paint_reposition_icon(p: &Painter, r: Rect, color: Color32) {
    let b = Rect::from_center_size(r.center(), vec2(11.0, 10.0));
    p.rect_filled(
        Rect::from_min_max(b.min, pos2(b.right(), b.top() + 2.4)),
        0.5,
        color,
    );
    let tri = vec![
        pos2(b.center().x, b.top() + 4.5),
        pos2(b.left() + 1.5, b.bottom()),
        pos2(b.right() - 1.5, b.bottom()),
    ];
    p.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
}

/// Always-on-top diagonal pushpin icon.
pub fn paint_pin_icon(p: &Painter, r: Rect, color: Color32, active: bool) {
    let c = r.center();
    let head = [
        pos2(c.x - 1.0, c.y - 4.5),
        pos2(c.x + 4.5, c.y + 1.0),
        pos2(c.x + 1.2, c.y + 2.8),
        pos2(c.x - 2.8, c.y - 1.2),
    ];
    if active {
        p.add(egui::Shape::convex_polygon(head.to_vec(), color, Stroke::NONE));
    } else {
        p.add(egui::Shape::closed_line(head.to_vec(), Stroke::new(1.2, color)));
    }
    p.line_segment(
        [pos2(c.x - 1.0, c.y + 1.0), pos2(c.x - 5.0, c.y + 5.0)],
        Stroke::new(1.5, color),
    );
}

/// Filled circle live capture indicator/toggle icon.
pub fn paint_record_dot(p: &Painter, r: Rect, color: Color32, active: bool) {
    if active {
        p.circle_filled(r.center(), 4.2, color);
    } else {
        p.circle_stroke(r.center(), 4.0, Stroke::new(1.4, color));
    }
}

/// Pause `||` icon.
pub fn paint_pause_icon(p: &Painter, r: Rect, color: Color32) {
    let c = r.center();
    p.rect_filled(
        Rect::from_center_size(pos2(c.x - 2.3, c.y), vec2(2.2, 9.5)),
        0.5,
        color,
    );
    p.rect_filled(
        Rect::from_center_size(pos2(c.x + 2.3, c.y), vec2(2.2, 9.5)),
        0.5,
        color,
    );
}

/// Gear settings icon.
pub fn paint_gear_icon(p: &Painter, r: Rect, color: Color32) {
    let c = r.center();
    p.circle_stroke(c, 3.0, Stroke::new(1.5, color));
    for i in 0..8 {
        let a = i as f32 * (TAU / 8.0);
        let dir = vec2(a.cos(), a.sin());
        p.line_segment(
            [c + dir * 3.4, c + dir * 5.4],
            Stroke::new(1.5, color),
        );
    }
}

/// Hamburger `≡` icon.
pub fn paint_hamburger_icon(p: &Painter, r: Rect, color: Color32) {
    let c = r.center();
    for dy in [-3.5_f32, 0.0, 3.5] {
        p.hline((c.x - 5.5)..=(c.x + 5.5), c.y + dy, Stroke::new(1.6, color));
    }
}

/// Downward dropdown arrow triangle `▼`.
pub fn paint_dropdown_arrow(p: &Painter, center: Pos2, color: Color32) {
    let tri = vec![
        pos2(center.x - 3.2, center.y - 1.6),
        pos2(center.x + 3.2, center.y - 1.6),
        pos2(center.x, center.y + 2.4),
    ];
    p.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
}

/// Chain-link icon for waveform speed sync.
pub fn paint_link_icon(p: &Painter, r: Rect, color: Color32) {
    let c = r.center();
    let stroke = Stroke::new(1.4, color);
    p.rect_stroke(
        Rect::from_center_size(pos2(c.x - 2.2, c.y + 1.8), vec2(5.5, 4.0)),
        2.0,
        stroke,
        egui::StrokeKind::Inside,
    );
    p.rect_stroke(
        Rect::from_center_size(pos2(c.x + 2.2, c.y - 1.8), vec2(5.5, 4.0)),
        2.0,
        stroke,
        egui::StrokeKind::Inside,
    );
}

/// Compact flat selection pill matching MiniMeters Settings (e.g. `Left`, `Multi-Band`, `Direct`).
pub fn pill(ui: &mut Ui, selected: bool, label: &str, pal: ThemePalette) -> Response {
    let font = FontId::monospace(11.5);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font.clone(), pal.text);
    let desired = vec2((galley.size().x + 12.0).max(28.0), 21.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    if ui.is_rect_visible(rect) {
        let bg = if selected {
            pal.accent
        } else if response.hovered() {
            pal.control_hover
        } else {
            Color32::TRANSPARENT
        };
        let fg = if selected { pal.accent_text } else { pal.text };
        if bg != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, CornerRadius::same(2), bg);
        }
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            font,
            fg,
        );
    }
    response
}

/// Fixed-width grid pill (for Enable/Disable Modules, Theme, Color Map columns).
pub fn grid_pill(ui: &mut Ui, selected: bool, label: &str, width: f32, pal: ThemePalette) -> Response {
    let font = FontId::monospace(11.0);
    let desired = vec2(width, 20.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    if ui.is_rect_visible(rect) {
        let bg = if selected {
            pal.accent
        } else if response.hovered() {
            pal.control_hover
        } else {
            Color32::TRANSPARENT
        };
        let fg = if selected { pal.accent_text } else { pal.text };
        if bg != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, CornerRadius::same(2), bg);
        }
        let clipped = ui.painter().with_clip_rect(rect.shrink2(vec2(3.0, 0.0)));
        clipped.text(
            pos2(rect.left() + 5.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font,
            fg,
        );
    }
    response
}

/// Sleek iOS/MiniMeters dark pill toggle switch (for Loop / Timecode Overlay).
pub fn toggle_switch(ui: &mut Ui, on: &mut bool, enabled: bool, pal: ThemePalette) -> Response {
    let desired = vec2(32.0, 17.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, mut response) = ui.allocate_exact_size(desired, sense);
    if enabled && response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let radius = rect.height() * 0.5;
        let bg = if !enabled {
            pal.card_bg.gamma_multiply(0.8)
        } else if *on {
            pal.accent
        } else {
            rgb_dark_track(pal.drawer_bg)
        };
        let stroke = if !enabled {
            pal.border.gamma_multiply(0.6)
        } else if *on {
            pal.accent
        } else {
            pal.border
        };
        ui.painter().rect(
            rect,
            CornerRadius::same(radius as u8),
            bg,
            Stroke::new(1.0, stroke),
            egui::StrokeKind::Inside,
        );
        let knob_x = if *on {
            rect.right() - radius
        } else {
            rect.left() + radius
        };
        let knob_col = if !enabled {
            pal.muted.gamma_multiply(0.5)
        } else if *on {
            pal.accent_text
        } else {
            pal.control_hover
        };
        ui.painter()
            .circle_filled(pos2(knob_x, rect.center().y), radius - 2.5, knob_col);
    }
    response
}

fn rgb_dark_track(c: Color32) -> Color32 {
    Color32::from_rgb(
        c.r().saturating_sub(14),
        c.g().saturating_sub(14),
        c.b().saturating_sub(14),
    )
}

/// Custom MiniMeters Speed slider with accent numeric pill handle (`[1.00] ━━━━━━━━`).
pub fn speed_slider(ui: &mut Ui, speed: &mut f32, width: f32, pal: ThemePalette) -> Response {
    let desired = vec2(width, 22.0);
    let (rect, mut response) = ui.allocate_exact_size(desired, Sense::click_and_drag());
    let min = 0.25_f32;
    let max = 4.0_f32;
    let handle_w = 34.0;
    let travel = (rect.width() - handle_w).max(1.0);
    if response.dragged() || response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let t = ((pos.x - rect.left() - handle_w * 0.5) / travel).clamp(0.0, 1.0);
            let next = ((min + t * (max - min)) * 20.0).round() / 20.0;
            if (next - *speed).abs() > 1e-4 {
                *speed = next.clamp(min, max);
                response.mark_changed();
            }
        }
    }
    if response.double_clicked() {
        *speed = 1.0;
        response.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let t = ((*speed - min) / (max - min)).clamp(0.0, 1.0);
        let track_y = rect.center().y;
        ui.painter().hline(
            (rect.left() + 4.0)..=(rect.right() - 4.0),
            track_y,
            Stroke::new(3.0, pal.control_hover),
        );
        let hx = rect.left() + t * travel;
        let handle = Rect::from_min_size(pos2(hx, rect.top() + 1.0), vec2(handle_w, rect.height() - 2.0));
        ui.painter().rect_filled(handle, CornerRadius::same(2), pal.accent);
        ui.painter().text(
            handle.center(),
            Align2::CENTER_CENTER,
            format!("{:.2}", *speed),
            FontId::monospace(10.5),
            pal.accent_text,
        );
    }
    response.on_hover_text("Scroll speed multiplier (double-click to reset to 1.00)")
}

/// Toolbar square/compact button with custom painter callback.
pub fn toolbar_icon_btn(
    ui: &mut Ui,
    size: egui::Vec2,
    active: bool,
    pal: ThemePalette,
    paint: impl FnOnce(&Painter, Rect, Color32),
) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let bg = if active {
            pal.accent
        } else if response.hovered() {
            pal.control_hover
        } else {
            pal.control_bg
        };
        let fg = if active { pal.accent_text } else { pal.text };
        ui.painter().rect_filled(rect, CornerRadius::same(1), bg);
        paint(ui.painter(), rect, fg);
    }
    response
}

/// Toolbar text button (`Quit`).
pub fn toolbar_text_btn(ui: &mut Ui, text: &str, active: bool, pal: ThemePalette) -> Response {
    let font = FontId::monospace(11.5);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font.clone(), pal.text);
    let desired = vec2(galley.size().x + 12.0, 22.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    if ui.is_rect_visible(rect) {
        let bg = if active {
            pal.accent
        } else if response.hovered() {
            pal.control_hover
        } else {
            pal.control_bg
        };
        let fg = if active { pal.accent_text } else { pal.text };
        ui.painter().rect_filled(rect, CornerRadius::same(1), bg);
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, font, fg);
    }
    response
}
