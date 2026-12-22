use crate::{Action, Controls, i18n::Strings, theme::*};
use egui::Ui;

impl Controls {
    pub(crate) fn presets(
        &mut self,
        ui: &mut Ui,
        t: &Strings,
        names: &[String],
        action: &mut Option<Action>,
    ) {
        ui.set_min_width(250.);
        ui.colored_label(MINT, t.saved_presets);
        if ui.button(t.factory_settings).clicked() {
            *action = Some(Action::Defaults);
            ui.close();
        }
        egui::ScrollArea::vertical()
            .max_height(200.)
            .show(ui, |ui| {
                for name in names {
                    if ui.button(name).clicked() {
                        *action = Some(Action::Load(name.clone()));
                        self.preset.clone_from(name);
                        ui.close();
                    }
                }
            });
        ui.separator();
        ui.add(
            egui::TextEdit::singleline(&mut self.preset)
                .hint_text(t.preset_name_hint)
                .char_limit(48),
        );
        let label = if names
            .iter()
            .any(|n| n.eq_ignore_ascii_case(self.preset.trim()))
        {
            t.replace_preset
        } else {
            t.save_preset
        };
        if ui
            .add_enabled(!self.preset.trim().is_empty(), egui::Button::new(label))
            .clicked()
        {
            *action = Some(Action::Save(self.preset.trim().to_owned()));
            ui.close();
        }
    }
}
