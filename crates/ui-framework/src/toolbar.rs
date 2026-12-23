use crate::{
    Action, Controls, Dashboard, RepositionTarget,
    chrome::{
        paint_dropdown_arrow, paint_gear_icon, paint_grip, paint_hamburger_icon, paint_minimize,
        paint_pause_icon, paint_preset_icon, paint_record_dot, paint_reposition_icon,
        toolbar_icon_btn, toolbar_text_btn,
    },
    i18n::Strings,
    info_panel,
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
        let t = Strings::for_settings(s);
        let expanded = self.expanded(s);
        let id = ui.make_persistent_id("mini_toolbar");
        let bounds = ui
            .ctx()
            .memory(|m| m.area_rect(id))
            .map_or(vec2(580., 36.), |r| r.size());
        let zone = Rect::from_min_size(strip.min, bounds + vec2(6., 5.)).intersect(strip);
        let (now, hover, pressing) = ui.input(|i| {
            (
                i.time,
                i.pointer.hover_pos().is_some_and(|p| zone.contains(p)),
                i.pointer.any_down(),
            )
        });
        let interacting =
            hover || Popup::is_any_open(ui.ctx()) || (pressing && self.toolbar_until.is_some());
        if interacting {
            self.toolbar_until = Some(now + 0.28);
        } else if !s.toolbar_pinned {
            let remaining = self.toolbar_until.unwrap_or(now) - now;
            if remaining <= 0. {
                self.toolbar_until = None;
                return;
            }
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(remaining));
        }
        let max_popup_h = (ui.ctx().content_rect().height() - 36.0).max(68.0);

        egui::Area::new(id)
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
                            // The version label doubles as a window drag handle.
                            let version = concat!("v", env!("CARGO_PKG_VERSION"));
                            let font = FontId::monospace(11.0);
                            let galley = ui.painter().layout_no_wrap(
                                version.to_owned(),
                                font,
                                pal.text.gamma_multiply(0.85),
                            );
                            let (rect, response) = ui.allocate_exact_size(
                                vec2(galley.size().x + 4.0, 22.0),
                                Sense::drag(),
                            );
                            ui.painter().galley(
                                rect.center() - galley.size() * 0.5,
                                galley,
                                pal.text,
                            );
                            if response.drag_started_by(egui::PointerButton::Primary) {
                                *action = Some(Action::Drag);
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
                                .on_hover_text(t.drag_move);
                            info_panel::observe(&mut self.hovered_info, &grip_resp, || {
                                info_panel::toolbar_control(
                                    s.language,
                                    info_panel::ToolbarControl::Grip,
                                )
                            });
                            if grip_resp.drag_started_by(egui::PointerButton::Primary) {
                                *action = Some(Action::Drag);
                            }

                            let pinned = s.is_pinned();
                            let pin_resp = toolbar_text_btn(ui, t.lock_on_top, pinned, pal)
                                .on_hover_text(if pinned {
                                    t.lock_on_top_hint_pinned
                                } else {
                                    t.lock_on_top_hint_unpinned
                                });
                            info_panel::observe(&mut self.hovered_info, &pin_resp, || {
                                info_panel::toolbar_control(
                                    s.language,
                                    info_panel::ToolbarControl::Pin,
                                )
                            });
                            if pin_resp.clicked() {
                                *s.pinned() = !pinned;
                            }

                            // 3. Quit button
                            let quit_resp =
                                toolbar_text_btn(ui, t.quit, false, pal).on_hover_text(t.close_app);
                            info_panel::observe(&mut self.hovered_info, &quit_resp, || {
                                info_panel::toolbar_control(
                                    s.language,
                                    info_panel::ToolbarControl::Quit,
                                )
                            });
                            if quit_resp.clicked() {
                                *action = Some(Action::Quit);
                            }

                            // 4. Minimize button (_)
                            let min_resp =
                                toolbar_icon_btn(ui, vec2(22.0, 22.0), false, pal, paint_minimize)
                                    .on_hover_text(t.minimize_window);
                            info_panel::observe(&mut self.hovered_info, &min_resp, || {
                                info_panel::toolbar_control(
                                    s.language,
                                    info_panel::ToolbarControl::Minimize,
                                )
                            });
                            if min_resp.clicked() {
                                *action = Some(Action::Minimize);
                            }

                            // 5. Preset dropdown
                            if strip.width() >= 470.0 {
                                let preset_btn =
                                    dropdown_button(ui, "Preset", pal, paint_preset_icon);
                                info_panel::observe(&mut self.hovered_info, &preset_btn, || {
                                    info_panel::toolbar_control(
                                        s.language,
                                        info_panel::ToolbarControl::Preset,
                                    )
                                });
                                Popup::menu(&preset_btn)
                                    .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                                    .show(|ui| {
                                        ui.set_min_width(210.0);
                                        egui::ScrollArea::vertical().max_height(max_popup_h).show(
                                            ui,
                                            |ui| {
                                                ui.label(
                                                    egui::RichText::new(t.quick_presets)
                                                        .font(FontId::monospace(10.0))
                                                        .color(pal.muted),
                                                );
                                                for name in [
                                                    "Waveform + Loudness",
                                                    "Mastering",
                                                    "Spectrum + Spectrogram",
                                                    "All Modules",
                                                ] {
                                                    if ui
                                                        .button(t.builtin_preset_label(name))
                                                        .clicked()
                                                    {
                                                        apply_builtin_preset(s, name);
                                                        ui.close();
                                                    }
                                                }
                                                if !data.presets.is_empty() {
                                                    ui.separator();
                                                    ui.label(
                                                        egui::RichText::new(t.saved_presets)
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
                                                        .hint_text(t.preset_name_hint)
                                                        .char_limit(48),
                                                    );
                                                    if ui
                                                        .add_enabled(
                                                            !self.preset.trim().is_empty(),
                                                            egui::Button::new(t.save),
                                                        )
                                                        .clicked()
                                                    {
                                                        *action = Some(Action::Save(
                                                            self.preset.trim().to_owned(),
                                                        ));
                                                        ui.close();
                                                    }
                                                });
                                                if ui.button(t.factory_defaults).clicked() {
                                                    *action = Some(Action::Defaults);
                                                    ui.close();
                                                }
                                            },
                                        );
                                    });
                            }

                            // 6. Reposition dropdown (full-width dock positions + multi-monitor switcher)
                            if strip.width() >= 580.0 {
                                let repo_btn =
                                    dropdown_button(ui, t.reposition, pal, paint_reposition_icon);
                                info_panel::observe(&mut self.hovered_info, &repo_btn, || {
                                    info_panel::toolbar_control(
                                        s.language,
                                        info_panel::ToolbarControl::Reposition,
                                    )
                                });
                                Popup::menu(&repo_btn).show(|ui| {
                                    ui.set_min_width(210.0);
                                    egui::ScrollArea::vertical().max_height(max_popup_h).show(
                                        ui,
                                        |ui| {
                                            egui::Grid::new("reposition_grid")
                                                .spacing(vec2(4.0, 4.0))
                                                .show(ui, |ui| {
                                                    if ui.button(t.dock_top).clicked() {
                                                        *action = Some(Action::Reposition(
                                                            RepositionTarget::Top,
                                                        ));
                                                        ui.close();
                                                    }
                                                    if ui.button(t.dock_bottom).clicked() {
                                                        *action = Some(Action::Reposition(
                                                            RepositionTarget::Bottom,
                                                        ));
                                                        ui.close();
                                                    }
                                                    if ui.button(t.center).clicked() {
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
                                                        "{} ({})",
                                                        t.auto_fit,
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
                                            ui.separator();
                                            ui.label(t.auto_split);
                                            if cfg!(windows)
                                                || (cfg!(target_os = "linux")
                                                    && std::env::var_os(
                                                        "HYPRLAND_INSTANCE_SIGNATURE",
                                                    )
                                                    .is_some())
                                            {
                                                for (bottom, label) in [
                                                    (false, t.reserve_top),
                                                    (true, t.reserve_bottom),
                                                ] {
                                                    if ui
                                                        .selectable_label(
                                                            s.reserve_screen
                                                                && s.dock_bottom == bottom,
                                                            label,
                                                        )
                                                        .clicked()
                                                    {
                                                        s.dock_configured = true;
                                                        s.reserve_screen = true;
                                                        s.dock_bottom = bottom;
                                                        ui.close();
                                                    }
                                                }
                                                if ui
                                                    .selectable_label(
                                                        !s.reserve_screen,
                                                        t.floating_no_reserve,
                                                    )
                                                    .clicked()
                                                {
                                                    s.dock_configured = true;
                                                    s.reserve_screen = false;
                                                    ui.close();
                                                }
                                            } else {
                                                ui.label(t.reserve_requires);
                                            }
                                            if data.monitors.len() > 1 {
                                                ui.separator();
                                                ui.label(
                                                    egui::RichText::new(t.switch_monitor)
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
                                        },
                                    );
                                });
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
                            let dot_resp = dot_resp.on_hover_text(if running {
                                t.capture_active_hint
                            } else {
                                t.capture_stopped_hint
                            });
                            info_panel::observe(&mut self.hovered_info, &dot_resp, || {
                                info_panel::toolbar_control(
                                    s.language,
                                    info_panel::ToolbarControl::Capture,
                                )
                            });
                            if dot_resp.clicked() {
                                *action = Some(self.toggle(running));
                            }

                            // 9. Pause / Freeze button (||)
                            let pause_resp = toolbar_icon_btn(
                                ui,
                                vec2(22.0, 22.0),
                                data.frozen,
                                pal,
                                paint_pause_icon,
                            )
                            .on_hover_text(if data.frozen {
                                t.resume_meters_hint
                            } else {
                                t.pause_display_hint
                            });
                            info_panel::observe(&mut self.hovered_info, &pause_resp, || {
                                info_panel::toolbar_control(
                                    s.language,
                                    info_panel::ToolbarControl::Freeze,
                                )
                            });
                            if pause_resp.clicked() && data.active {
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
                                    Rect::from_min_size(
                                        set_rect.min + vec2(4.0, 3.0),
                                        vec2(16.0, 16.0),
                                    ),
                                    fg,
                                );
                                if set_w > 30.0 {
                                    ui.painter().text(
                                        pos2(set_rect.left() + 23.0, set_rect.center().y),
                                        Align2::LEFT_CENTER,
                                        t.settings,
                                        font,
                                        fg,
                                    );
                                }
                            }
                            let set_resp = set_resp.on_hover_text(t.toggle_settings_hint);
                            info_panel::observe(&mut self.hovered_info, &set_resp, || {
                                info_panel::toolbar_control(
                                    s.language,
                                    info_panel::ToolbarControl::Settings,
                                )
                            });
                            if set_resp.clicked() {
                                self.settings_open = !expanded;
                                s.diagnostics = false;
                            }

                            // 11. Hamburger menu button (≡) — toggle toolbar auto-hide vs pinned
                            let pin_tb_resp = toolbar_icon_btn(
                                ui,
                                vec2(22.0, 22.0),
                                !s.toolbar_pinned,
                                pal,
                                paint_hamburger_icon,
                            )
                            .on_hover_text(if s.toolbar_pinned {
                                t.toolbar_autohide_hint
                            } else {
                                t.toolbar_keep_hint
                            });
                            info_panel::observe(&mut self.hovered_info, &pin_tb_resp, || {
                                info_panel::toolbar_control(
                                    s.language,
                                    info_panel::ToolbarControl::PinToolbar,
                                )
                            });
                            if pin_tb_resp.clicked() {
                                s.toolbar_pinned = !s.toolbar_pinned;
                            }
                        });
                    });
            });
    }
}

#[test]
fn toolbar_reveals_on_hover_then_fully_hides() {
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

    let strip = Rect::from_min_size(egui::Pos2::ZERO, vec2(1200., 140.));
    let mut frame = |time, event, pinned| {
        s.toolbar_pinned = pinned;
        let input = egui::RawInput {
            screen_rect: Some(strip),
            time: Some(time),
            events: vec![event],
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            let pal = crate::palette(s.theme);
            controls.show_toolbar(ui, strip, &mut s, &data, pal, &mut None);
        });
        let visible = output
            .shapes
            .iter()
            .any(|shape| matches!(&shape.shape, egui::Shape::Text(t) if t.galley.text() == "Quit"));
        output.drop_without_applying_deltas();
        visible
    };
    let hover = || egui::Event::PointerMoved(pos2(110., 16.));
    let away = || egui::Event::PointerMoved(pos2(110., 110.));
    assert!(!frame(0., away(), false));
    frame(0.1, hover(), false);
    assert!(frame(0.2, hover(), false));
    assert!(frame(0.3, away(), false));
    assert!(!frame(0.6, away(), false));
    assert!(frame(0.7, hover(), false));
    assert!(!frame(1.1, egui::Event::PointerGone, false));
    assert!(frame(1.2, away(), true));
}
