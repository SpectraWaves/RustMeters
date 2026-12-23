use crate::{Action, UpdateStatus, UpdateView, i18n::Strings, theme::*};
use egui::{Align2, Ui, vec2};

fn human_bytes(n: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = n as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{n} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

pub fn show(ui: &mut Ui, t: &Strings, view: &mut UpdateView, action: &mut Option<Action>) {
    ui.colored_label(MINT, t.update_title);
    ui.horizontal(|ui| {
        ui.label(t.update_current);
        ui.monospace(&view.current_version);
    });

    let busy = matches!(
        view.status,
        UpdateStatus::Checking | UpdateStatus::Downloading | UpdateStatus::Installing
    );
    match view.status {
        UpdateStatus::Idle => {}
        UpdateStatus::Checking => {
            ui.label(t.update_checking);
        }
        UpdateStatus::UpToDate => {
            ui.colored_label(MINT, t.update_up_to_date);
        }
        UpdateStatus::Available => {
            ui.horizontal(|ui| {
                ui.label(t.update_latest);
                ui.monospace(&view.latest_version);
                if view.mandatory {
                    ui.colored_label(WARN, t.update_mandatory);
                }
            });
            if !view.notes.is_empty() {
                ui.add(egui::Label::new(&view.notes).wrap_mode(egui::TextWrapMode::Wrap));
            }
            if !view.notes_url.is_empty() {
                ui.hyperlink(&view.notes_url);
            }
            ui.horizontal(|ui| {
                if ui.button(t.update_download).clicked() {
                    *action = Some(Action::DownloadUpdate);
                }
                if !view.mandatory {
                    if ui.button(t.update_skip).clicked() {
                        *action = Some(Action::SkipUpdate);
                    }
                    if ui.button(t.update_remind).clicked() {
                        *action = Some(Action::RemindLater);
                    }
                }
            });
        }
        UpdateStatus::Downloading => {
            ui.label(t.update_downloading);
            let fraction = if view.total > 0 {
                view.received as f32 / view.total as f32
            } else {
                0.0
            };
            ui.add(
                egui::ProgressBar::new(fraction.clamp(0.0, 1.0)).text(format!(
                    "{} / {}",
                    human_bytes(view.received),
                    human_bytes(view.total)
                )),
            );
        }
        UpdateStatus::Downloaded => {
            ui.colored_label(MINT, t.update_downloaded);
            if ui.button(t.update_restart).clicked() {
                view.confirm_restart = true;
            }
        }
        UpdateStatus::Installing => {
            ui.label(t.update_installing);
        }
        UpdateStatus::Failed => {
            if view.error.is_empty() {
                ui.colored_label(WARN, t.update_failed);
            } else {
                ui.colored_label(WARN, format!("{}: {}", t.update_failed, view.error));
            }
        }
    }

    if ui
        .add_enabled(!busy, egui::Button::new(t.update_check))
        .clicked()
    {
        *action = Some(Action::CheckForUpdates);
    }
    ui.checkbox(&mut view.enabled, t.update_enabled);
    ui.checkbox(&mut view.include_prereleases, t.update_prereleases);

    if view.confirm_restart {
        egui::Window::new(t.update_restart_title)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .collapsible(false)
            .resizable(false)
            .show(ui.ctx(), |ui| {
                ui.add(egui::Label::new(t.update_restart_body).wrap_mode(egui::TextWrapMode::Wrap));
                ui.horizontal(|ui| {
                    if ui.button(t.update_now).clicked() {
                        view.confirm_restart = false;
                        *action = Some(Action::RestartUpdate);
                    }
                    if ui.button(t.update_later).clicked() {
                        view.confirm_restart = false;
                    }
                });
            });
    }
}
