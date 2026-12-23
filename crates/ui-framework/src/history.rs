//! Bounded in-memory histories, isolated by source and module. No audio is
//! written to disk. Snapshot allocations are shared between recording lanes.
use analysis_engine::{Column, Snapshot};
use app_config::ModuleKind;
use audio_capture::Source;
use std::{collections::VecDeque, sync::Arc};

const FRAMES: usize = 120;
const SOURCES: usize = 4;
const COLUMN_BYTES: usize = 8 * 1024 * 1024;

#[derive(Default)]
struct Lane {
    frames: VecDeque<Arc<Snapshot>>,
    paused: bool,
    back: usize,
}
struct Bank {
    source: Source,
    lanes: [Lane; ModuleKind::ALL.len()],
    columns: VecDeque<Column>,
    bytes: usize,
    last: Option<(u64, u64, u64)>,
}
impl Bank {
    fn new(source: Source) -> Self {
        Self {
            source,
            lanes: std::array::from_fn(|_| Lane::default()),
            columns: VecDeque::new(),
            bytes: 0,
            last: None,
        }
    }
}
#[derive(Default)]
pub struct Histories {
    banks: VecDeque<Bank>,
    dirty: bool,
}
impl Histories {
    pub fn select(&mut self, source: &Source) {
        if self.banks.front().is_some_and(|b| &b.source == source) {
            return;
        }
        let bank = self
            .banks
            .iter()
            .position(|b| &b.source == source)
            .and_then(|i| self.banks.remove(i))
            .unwrap_or_else(|| Bank::new(source.clone()));
        self.banks.push_front(bank);
        self.banks.truncate(SOURCES);
        self.dirty = true;
    }
    pub fn ingest(&mut self, frame: Option<&Snapshot>) {
        let (Some(bank), Some(frame)) = (self.banks.front_mut(), frame) else {
            return;
        };
        let h = frame.header;
        let key = (h.epoch, h.generation, h.latest_sample);
        if bank.last.is_some_and(|(e, g, t)| {
            e == h.epoch
                && g == h.generation
                && h.latest_sample.saturating_sub(t) < (h.sample_rate as u64 / 30).max(1)
        }) {
            return;
        }
        bank.last = Some(key);
        let frame = Arc::new(frame.clone());
        for lane in &mut bank.lanes {
            if lane.paused {
                continue;
            }
            lane.frames.push_back(frame.clone());
            if lane.frames.len() > FRAMES {
                lane.frames.pop_front();
            }
        }
    }
    pub fn frame<'a>(
        &'a self,
        module: ModuleKind,
        live: Option<&'a Snapshot>,
    ) -> Option<&'a Snapshot> {
        let Some(bank) = self.banks.front() else {
            return live;
        };
        let lane = &bank.lanes[module.index()];
        if !lane.paused {
            return live;
        }
        lane.frames
            .get(lane.frames.len().saturating_sub(lane.back + 1))
            .map(Arc::as_ref)
    }
    pub fn paused(&self, module: ModuleKind) -> bool {
        self.banks
            .front()
            .is_some_and(|b| b.lanes[module.index()].paused)
    }
    pub fn selected_frames(&self, module: ModuleKind) -> impl Iterator<Item = &Snapshot> {
        let lane = self.banks.front().map(|b| &b.lanes[module.index()]);
        let end = lane.map_or(0, |l| l.frames.len().saturating_sub(l.back));
        lane.into_iter()
            .flat_map(move |l| l.frames.iter().take(end).map(Arc::as_ref))
    }
    pub fn record_column(&mut self, column: &Column) -> bool {
        let Some(bank) = self.banks.front_mut() else {
            return true;
        };
        if bank.lanes[ModuleKind::Spectrogram.index()].paused {
            return false;
        }
        let bytes = column.db.len() * 4;
        while bank.bytes + bytes > COLUMN_BYTES && !bank.columns.is_empty() {
            bank.bytes -= bank.columns.pop_front().unwrap().db.len() * 4;
        }
        if bytes <= COLUMN_BYTES {
            bank.bytes += bytes;
            bank.columns.push_back(column.clone());
        }
        true
    }
    pub fn replay(&mut self) -> Option<Vec<Column>> {
        if !std::mem::take(&mut self.dirty) {
            return None;
        }
        let bank = self.banks.front()?;
        let lane = &bank.lanes[ModuleKind::Spectrogram.index()];
        let header = lane
            .frames
            .get(lane.frames.len().saturating_sub(lane.back + 1))
            .map(|f| f.header);
        Some(
            bank.columns
                .iter()
                .filter(|c| {
                    header.is_none_or(|h| {
                        c.header.epoch == h.epoch
                            && c.header.generation == h.generation
                            && (!lane.paused
                                || c.header
                                    .center_sample
                                    .saturating_add(c.header.fft_size as u64 / 2)
                                    <= h.latest_sample)
                    })
                })
                .cloned()
                .collect(),
        )
    }
    pub fn clear_all(&mut self) {
        if let Some(bank) = self.banks.front_mut() {
            *bank = Bank::new(bank.source.clone());
        }
        self.dirty = true;
    }
    pub fn panel(&mut self, ui: &mut egui::Ui) {
        let _ = self.panel_with_hover(ui);
    }
    pub(crate) fn panel_with_hover(
        &mut self,
        ui: &mut egui::Ui,
    ) -> Option<(ModuleKind, &'static str)> {
        ui.label("History per module · current audio source");
        ui.small("Up to 4 seconds per module, in memory. The last 4 sources are kept separately.");
        ui.small("Pause stops this module's history. Clear removes its saved frames only.");
        let bank = self.banks.front_mut()?;
        let mut hovered = None;
        egui::Grid::new("module_histories")
            .spacing(egui::vec2(12., 8.))
            .show(ui, |ui| {
                for module in ModuleKind::ALL {
                    let lane = &mut bank.lanes[module.index()];
                    ui.label(module.label());
                    let pause = ui.selectable_label(lane.paused, "Pause");
                    if pause.hovered() {
                        hovered = Some((module, "pause"));
                    }
                    if pause.clicked() {
                        lane.paused = !lane.paused;
                        lane.back = 0;
                        self.dirty |= module == ModuleKind::Spectrogram;
                    }
                    let clear = ui.button("Clear");
                    if clear.hovered() {
                        hovered = Some((module, "clear"));
                    }
                    if clear.clicked() {
                        *lane = Lane::default();
                        if module == ModuleKind::Spectrogram {
                            bank.columns.clear();
                            bank.bytes = 0;
                            self.dirty = true;
                        }
                    }
                    let max = lane.frames.len().saturating_sub(1);
                    let slider = ui.add_enabled(
                        lane.paused && max > 0,
                        egui::Slider::new(&mut lane.back, 0..=max).text("frames back"),
                    );
                    if slider.hovered() {
                        hovered = Some((module, "scrub"));
                    }
                    if slider.changed() {
                        self.dirty |= module == ModuleKind::Spectrogram;
                    }
                    ui.end_row();
                }
            });
        hovered
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sources_and_modules_are_isolated_and_bounded() {
        let mut h = Histories::default();
        h.select(&Source::Demo);
        let mut f = Snapshot::default();
        f.header.sample_rate = 48000;
        for i in 0..180 {
            f.header.latest_sample = i * 1600;
            h.ingest(Some(&f));
        }
        assert_eq!(h.banks[0].lanes[0].frames.len(), FRAMES);
        h.banks[0].lanes[0].paused = true;
        let frozen = h.frame(ModuleKind::Oscilloscope, None).unwrap().header;
        f.header.latest_sample += 1600;
        h.ingest(Some(&f));
        assert_eq!(
            h.frame(ModuleKind::Oscilloscope, Some(&f)).unwrap().header,
            frozen
        );
        assert_eq!(
            h.frame(ModuleKind::Waveform, Some(&f)).unwrap().header,
            f.header
        );
        h.select(&Source::Silence);
        assert!(h.banks[0].lanes[0].frames.is_empty());
        h.select(&Source::Demo);
        assert_eq!(
            h.frame(ModuleKind::Oscilloscope, None).unwrap().header,
            frozen
        );
        h.banks[0].lanes[4] = Lane::default();
        assert_eq!(
            h.frame(ModuleKind::Oscilloscope, None).unwrap().header,
            frozen
        );
        h.clear_all();
        assert!(h.banks[0].lanes.iter().all(|v| v.frames.is_empty()));
    }
}
