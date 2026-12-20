use crate::{
    Action, Controls, Dashboard, RepositionTarget,
    chrome::{
        paint_dropdown_arrow, paint_gear_icon, paint_grip, paint_hamburger_icon, paint_logo,
        paint_minimize, paint_pause_icon, paint_pin_icon, paint_preset_icon, paint_record_dot,
        paint_reposition_icon, toolbar_icon_btn, toolbar_text_btn,
    },
    theme::ThemePalette,
};
use app_config::{ModuleKind, Settings};
use audio_capture::State;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Margin, Order, Popup,
    PopupCloseBehavior, Rect, Sense, Stroke, Ui, pos2, vec2,
};

fn dropdown_button(
    ui: &mut Ui,
    label: &str,
    pal: ThemePalette,
    paint_icon: impl FnOnce(&egui::Painter, Rect, Color32),
) -> egui::Response {
    let font = FontId::monospace(11.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), pal.text);
    let desired = vec2(20.0 + galley.size().x + 18.0, 22.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    if ui.is_rect_visible(rect) {
        let bg = if response.hovered() {
            pal.control_hover
        } else {
            pal.control_bg
        };
        ui.painter().rect_filled(rect, CornerRadius::same(1), bg);
        let icon_rect = Rect::from_min_size(rect.min + vec2(4.0, 3.0), vec2(15.0, 16.0));
        paint_icon(ui.painter(), icon_rect, pal.text);
        ui.painter().text(
            pos2(rect.left() + 21.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font,
            pal.text,
        );
        paint_dropdown_arrow(
            ui.painter(),
            pos2(rect.right() - 8.5, rect.center().y),
            pal.text,
        );
    }
    response
}

fn apply_builtin_preset(s: &mut Settings, name: &str) {
    for kind in ModuleKind::ALL {
        s.modules.set_enabled(kind, false);
    }
    match name {
        "Waveform + Loudness" => {
            s.modules.set_enabled(ModuleKind::Waveform, true);
            s.modules.set_enabled(ModuleKind::Loudness, true);
        }
        "Mastering" => {
            s.modules.set_enabled(ModuleKind::Waveform, true);
            s.modules.set_enabled(ModuleKind::Spectrum, true);
            s.modules.set_enabled(ModuleKind::Stereometer, true);
            s.modules.set_enabled(ModuleKind::Loudness, true);
        }
        "Spectrum + Spectrogram" => {
            s.modules.set_enabled(ModuleKind::Spectrum, true);
            s.modules.set_enabled(ModuleKind::Spectrogram, true);
            s.modules.set_enabled(ModuleKind::Loudness, true);
        }
        "All Modules" => {
            for kind in ModuleKind::ALL {
                s.modules.set_enabled(kind, true);
            }
        }
        _ => {
            s.modules.set_enabled(ModuleKind::Waveform, true);
            s.modules.set_enabled(ModuleKind::Loudness, true);
        }
    }
}

impl Controls {
    pub(crate) fn show_toolbar(
        &mut self,
        ui: &mut Ui,
        strip: Rect,
        s: &mut Settings,
        data: &Dashboard<'_>,
        pal: ThemePalette,
        action: &mut Option<Action>,
    ) {
        let hover = ui
            .ctx()
            .pointer_hover_pos()
            .is_some_and(|p| strip.contains(p));
        let expanded = self.expanded(s);
        let popup_open = Popup::is_any_open(ui.ctx());
        let show_full = s.toolbar_pinned
            || hover
            || expanded
            || popup_open
            || !data.active
            || data.frozen
            || data.status.state == State::Error;

        let max_popup_h = (ui.ctx().content_rect().height() - 36.0).max(68.0);

        if !show_full {
            // Subtle unobtrusive corner hamburger button when toolbar is auto-hidden
            egui::Area::new(ui.make_persistent_id("mini_toolbar_collapsed"))
                .order(Order::Foreground)
                .fixed_pos(strip.min + vec2(4.0, 4.0))
                .movable(false)
                .show(ui.ctx(), |ui| {
                    let btn = toolbar_icon_btn(
                        ui,
                        vec2(22.0, 22.0),
                        false,
                        pal,
                        paint_hamburger_icon,
                    );
                    if btn.on_hover_text("Show toolbar").clicked() {
                        s.toolbar_pinned = true;
                    }
                });
            return;
        }

        egui::Area::new(ui.make_persistent_id("mini_toolbar"))
            .order(Order::Foreground)
            .fixed_pos(strip.min)
            .movable(false)
            .show(ui.ctx(), |ui| {
                Frame::new()
                    .fill(pal.toolbar_bg)
                    .stroke(Stroke::new(1.0, pal.border.gamma_multiply(0.85)))
                    .inner_margin(Margin::symmetric(6, 4))
                    .corner_radius(CornerRadius {
                        nw: 0,
                        ne: 0,
                        sw: 0,
                        se: 2,
                    })
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = vec2(4.0, 0.0);
                        ui.horizontal(|ui| {
                            // 1. Logo + Version (also acts as drag area)
                            let (logo_rect, logo_resp) =
                                ui.allocate_exact_size(vec2(20.0, 22.0), Sense::drag());
                            paint_logo(ui.painter(), logo_rect, pal.text);
                            if logo_resp.drag_started_by(egui::PointerButton::Primary) {
                                *action = Some(Action::Drag);
                            }

                            if strip.width() >= 540.0 {
                                let (ver_rect, ver_resp) =
                                    ui.allocate_exact_size(vec2(52.0, 22.0), Sense::drag());
                                ui.painter().text(
                                    ver_rect.left_center(),
                                    Align2::LEFT_CENTER,
                                    concat!("v", env!("CARGO_PKG_VERSION")),
                                    FontId::monospace(11.0),
                                    pal.text.gamma_multiply(0.85),
                                );
                                if ver_resp.drag_started_by(egui::PointerButton::Primary) {
                                    *action = Some(Action::Drag);
                                }
                            }

                            // 2. 8-dot drag grip
                            let (grip_rect, grip_resp) =
                                ui.allocate_exact_size(vec2(14.0, 22.0), Sense::drag());
                            paint_grip(
                                ui.painter(),
                                grip_rect,
                                if grip_resp.hovered() {
                                    pal.accent
                                } else {
                                    pal.muted
                                },
                            );
                            let grip_resp = grip_resp
                                .on_hover_cursor(CursorIcon::Grab)
                                .on_hover_text("Drag to move window");
                            if grip_resp.drag_started_by(egui::PointerButton::Primary) {
                                *action = Some(Action::Drag);
                            }

                            // 3. Quit button
                            if toolbar_text_btn(ui, "Quit", false, pal)
                                .on_hover_text("Close application")
                                .clicked()
                            {
                                *action = Some(Action::Quit);
                            }

                            // 4. Minimize button (_)
                            if toolbar_icon_btn(ui, vec2(22.0, 22.0), false, pal, paint_minimize)
                                .on_hover_text("Minimize window")
                                .clicked()
                            {
                                *action = Some(Action::Minimize);
                            }

                            // 5. Preset dropdown
                            if strip.width() >= 470.0 {
                                let preset_btn =
                                    dropdown_button(ui, "Preset", pal, paint_preset_icon);
                                Popup::menu(&preset_btn)
                                    .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                                    .show(|ui| {
                                        ui.set_min_width(210.0);
                                        egui::ScrollArea::vertical()
                                            .max_height(max_popup_h)
                                            .show(ui, |ui| {
                                                ui.label(
                                                    egui::RichText::new("QUICK PRESETS")
                                                        .font(FontId::monospace(10.0))
                                                        .color(pal.muted),
                                                );
                                                for name in [
                                                    "Waveform + Loudness",
                                                    "Mastering",
                                                    "Spectrum + Spectrogram",
                                                    "All Modules",
                                                ] {
                                                    if ui.button(name).clicked() {
                                                        apply_builtin_preset(s, name);
                                                        ui.close();
                                                    }
                                                }
                                                if !data.presets.is_empty() {
                                                    ui.separator();
                                                    ui.label(
                                                        egui::RichText::new("SAVED PRESETS")
                                                            .font(FontId::monospace(10.0))
                                                            .color(pal.muted),
                                                    );
                                                    for name in data.presets {
                                                        if ui.button(name).clicked() {
                                                            *action =
                                                                Some(Action::Load(name.clone()));
                                                            self.preset.clone_from(name);
                                                            ui.close();
                                                        }
                                                    }
                                                }
                                                ui.separator();
                                                ui.horizontal(|ui| {
                                                    ui.add(
                                                        egui::TextEdit::singleline(
                                                            &mut self.preset,
                                                        )
                                                        .desired_width(120.0)
                                                        .hint_text("Preset name")
                                                        .char_limit(48),
                                                    );
                                                    if ui
                                                        .add_enabled(
                                                            !self.preset.trim().is_empty(),
                                                            egui::Button::new("Save"),
                                                        )
                                                        .clicked()
                                                    {
                                                        *action = Some(Action::Save(
                                                            self.preset.trim().to_owned(),
                                                        ));
                                                        ui.close();
                                                    }
                                                });
                                                if ui.button("Factory Defaults").clicked() {
                                                    *action = Some(Action::Defaults);
                                                    ui.close();
                                                }
                                            });
                                    });
                            }

                            // 6. Reposition dropdown (full-width dock positions + multi-monitor switcher)
                            if strip.width() >= 580.0 {
                                let repo_btn =
                                    dropdown_button(ui, "Reposition", pal, paint_reposition_icon);
                                Popup::menu(&repo_btn).show(|ui| {
                                    ui.set_min_width(210.0);
                                    egui::ScrollArea::vertical()
                                        .max_height(max_popup_h)
                                        .show(ui, |ui| {
                                            egui::Grid::new("reposition_grid")
                                                .spacing(vec2(4.0, 4.0))
                                                .show(ui, |ui| {
                                                    if ui.button("Dock Top").clicked() {
                                                        *action = Some(Action::Reposition(
                                                            RepositionTarget::Top,
                                                        ));
                                                        ui.close();
                                                    }
                                                    if ui.button("Dock Bottom").clicked() {
                                                        *action = Some(Action::Reposition(
                                                            RepositionTarget::Bottom,
                                                        ));
                                                        ui.close();
                                                    }
                                                    if ui.button("Center").clicked() {
                                                        *action = Some(Action::Reposition(
                                                            RepositionTarget::Center,
                                                        ));
                                                        ui.close();
                                                    }
                                                    ui.end_row();
                                                });
                                            ui.horizontal(|ui| {
                                                if ui
                                                    .button(format!(
                                                        "Auto-Fit ({})",
                                                        data.display.class.label()
                                                    ))
                                                    .clicked()
                                                {
                                                    *action = Some(Action::Reposition(
                                                        RepositionTarget::FitMonitor,
                                                    ));
                                                    ui.close();
                                                }
                                            });
                                            if data.monitors.len() > 1 {
                                                ui.separator();
                                                ui.label(
                                                    egui::RichText::new("SWITCH MONITOR")
                                                        .font(FontId::monospace(9.5))
                                                        .color(pal.muted),
                                                );
                                                for (idx, mon) in data.monitors.iter().enumerate() {
                                                    let resp = ui.selectable_label(
                                                        mon.is_current,
                                                        &mon.label,
                                                    );
                                                    if resp.clicked() {
                                                        *action = Some(Action::MoveToMonitor(idx));
                                                        ui.close();
                                                    }
                                                }
                                            }
                                        });
                                });
                            }

                            // 7. Pin Always-on-Top button
                            if toolbar_icon_btn(
                                ui,
                                vec2(22.0, 22.0),
                                s.strip_pin,
                                pal,
                                |p, r, fg| paint_pin_icon(p, r, fg, s.strip_pin),
                            )
                            .on_hover_text("Always on top (P)")
                            .clicked()
                            {
                                s.strip_pin = !s.strip_pin;
                            }

                            // 8. Live Audio Capture Toggle dot (●)
                            let running = data.active && data.status.state != State::Error;
                            let dot_color = if data.status.state == State::Error {
                                pal.clip
                            } else if running && !data.audio.stale {
                                pal.text
                            } else if running {
                                pal.warn
                            } else {
                                pal.muted
                            };
                            let (dot_rect, dot_resp) =
                                ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                            if ui.is_rect_visible(dot_rect) {
                                let bg = if dot_resp.hovered() {
                                    pal.control_hover
                                } else {
                                    pal.control_bg
                                };
                                ui.painter()
                                    .rect_filled(dot_rect, CornerRadius::same(1), bg);
                                paint_record_dot(ui.painter(), dot_rect, dot_color, running);
                            }
                            if dot_resp
                                .on_hover_text(if running {
                                    "Audio capture active · Click to stop (Space)"
                                } else {
                                    "Audio capture stopped · Click to start (Space)"
                                })
                                .clicked()
                            {
                                *action = Some(self.toggle(running));
                            }

                            // 9. Pause / Freeze button (||)
                            if toolbar_icon_btn(
                                ui,
                                vec2(22.0, 22.0),
                                data.frozen,
                                pal,
                                paint_pause_icon,
                            )
                            .on_hover_text(if data.frozen {
                                "Resume meters (F)"
                            } else {
                                "Pause / freeze display (F)"
                            })
                            .clicked()
                                && data.active
                            {
                                *action = Some(Action::Freeze);
                            }

                            // 10. Settings button ([gear] Settings)
                            let font = FontId::monospace(11.5);
                            let set_w = if strip.width() >= 440.0 { 82.0 } else { 24.0 };
                            let (set_rect, set_resp) =
                                ui.allocate_exact_size(vec2(set_w, 22.0), Sense::click());
                            if ui.is_rect_visible(set_rect) {
                                let bg = if expanded {
                                    pal.accent
                                } else if set_resp.hovered() {
                                    pal.control_hover
                                } else {
                                    pal.control_bg
                                };
                                let fg = if expanded { pal.accent_text } else { pal.text };
                                ui.painter()
                                    .rect_filled(set_rect, CornerRadius::same(1), bg);
                                paint_gear_icon(
                                    ui.painter(),
                                    Rect::from_min_size(set_rect.min + vec2(4.0, 3.0), vec2(16.0, 16.0)),
                                    fg,
                                );
                                if set_w > 30.0 {
                                    ui.painter().text(
                                        pos2(set_rect.left() + 23.0, set_rect.center().y),
                                        Align2::LEFT_CENTER,
                                        "Settings",
                                        font,
                                        fg,
                                    );
                                }
                            }
                            if set_resp.on_hover_text("Toggle Settings (S)").clicked() {
                                self.settings_open = !expanded;
                                s.diagnostics = false;
                            }

                            // 11. Hamburger menu button (≡) — toggle toolbar auto-hide vs pinned
                            if toolbar_icon_btn(
                                ui,
                                vec2(22.0, 22.0),
                                !s.toolbar_pinned,
                                pal,
                                paint_hamburger_icon,
                            )
                            .on_hover_text(if s.toolbar_pinned {
                                "Auto-hide toolbar when mouse leaves"
                            } else {
                                "Keep toolbar visible"
                            })
                            .clicked()
                            {
                                s.toolbar_pinned = !s.toolbar_pinned;
                            }
                        });
                    });
            });
    }
}
