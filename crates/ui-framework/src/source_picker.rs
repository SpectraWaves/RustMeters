use crate::{Action, Controls, Dashboard, theme::*};
use audio_capture::{Source, State};
use egui::{Button, RichText, Ui, vec2};

impl Controls {
    pub(crate) fn picker(
        &mut self,
        ui: &mut Ui,
        data: &Dashboard<'_>,
        action: &mut Option<Action>,
    ) {
        let name = data
            .devices
            .iter()
            .find(|d| d.source == self.source)
            .map_or("Device unavailable", |d| d.name.as_str());
        let running = data.active && data.status.state != State::Error;
        egui::ComboBox::from_id_salt("endpoint")
            .width(if ui.available_width() > 820. {
                235.
            } else {
                165.
            })
            .selected_text(name)
            .truncate()
            .show_ui(ui, |ui| {
                for device in data.devices {
                    if ui
                        .selectable_value(&mut self.source, device.source.clone(), &device.name)
                        .changed()
                        && running
                    {
                        *action = Some(Action::Start(self.source.clone()));
                    }
                }
                ui.separator();
                if ui.button("Refresh devices").clicked() {
                    *action = Some(Action::Refresh);
                    ui.close();
                }
            })
            .response
            .on_hover_text(name);
        let (text, color) = if running {
            ("Stop", WARN)
        } else {
            ("Start", MINT)
        };
        if ui
            .add(
                Button::new(RichText::new(text).strong().color(INK))
                    .fill(color)
                    .min_size(vec2(60., 26.)),
            )
            .on_hover_text("Space")
            .clicked()
        {
            *action = Some(self.toggle(running));
        }
        if !running
            && ui
                .button("Demo")
                .on_hover_text("Play a synthetic signal inside the meters")
                .clicked()
        {
            self.source = Source::Demo;
            *action = Some(Action::Start(Source::Demo));
        }
    }
}
