use crate::{
    drawer::{Tab, card_frame, section_title},
    i18n::Strings,
    theme::ThemePalette,
};
use analysis_engine::Channel;
use app_config::{Channel2, Language, Loudness, ModuleKind, SourceAccessMode, WaveformHistory};
use egui::{FontId, Rect, Response, RichText, ScrollArea, Ui, pos2, vec2};
use render_engine::{SpectrumMode, StereoStyle, WaveformColorMode};

const MIN_PANEL_WIDTH: f32 = 220.0;
const MAX_PANEL_WIDTH: f32 = 640.0;
const SIDE_MARGIN: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct HoverInfo {
    pub context: &'static str,
    pub heading: &'static str,
    pub body: &'static str,
}

pub(super) fn observe(
    slot: &mut Option<HoverInfo>,
    resp: &Response,
    info: impl FnOnce() -> HoverInfo,
) {
    if resp.hovered() {
        *slot = Some(info());
    }
}

pub(super) fn panel_rect(full_drawer: Rect, main_drawer: Rect) -> Option<Rect> {
    let left = main_drawer.right() + SIDE_MARGIN;
    let right = full_drawer.right() - SIDE_MARGIN;
    let width = right - left;
    if width < MIN_PANEL_WIDTH || full_drawer.height() < 86.0 {
        return None;
    }
    Some(Rect::from_min_max(
        pos2(left, full_drawer.top() + 6.0),
        pos2(
            left + width.min(MAX_PANEL_WIDTH),
            full_drawer.bottom() - 10.0,
        ),
    ))
}

pub(super) fn show(ui: &mut Ui, rect: Rect, hovered: Option<HoverInfo>, pal: ThemePalette) {
    let Some(info) = hovered else {
        return;
    };
    let mut panel_ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    panel_ui.set_clip_rect(rect);

    panel_ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 5.0);

        ui.horizontal(|ui| {
            section_title(ui, "Info", pal);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(info.context)
                        .font(FontId::monospace(10.5))
                        .color(pal.muted),
                );
            });
        });

        let card_h = ui.available_height().max(40.0);
        card_frame(pal).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let inner_h = (card_h - 16.0).max(24.0);
            ui.set_min_height(inner_h);
            ScrollArea::vertical()
                .id_salt("hover_info_scroll")
                .max_height(inner_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width((ui.available_width() - 8.0).max(1.0));
                    ui.spacing_mut().item_spacing = vec2(6.0, 5.0);

                    ui.label(
                        RichText::new(info.heading)
                            .font(FontId::monospace(12.0))
                            .strong()
                            .color(pal.accent),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(info.body)
                                .font(FontId::monospace(11.0))
                                .color(pal.text),
                        )
                        .wrap(),
                    );
                });
        });
    });
}

fn wave_ctx(t: &Strings, is_terrain: bool) -> &'static str {
    if is_terrain {
        t.wave_terrain
    } else {
        t.waveform
    }
}

pub(super) fn tab(t: &Strings, lang: Language, tab: Tab) -> HoverInfo {
    let (heading, body) = match (lang, tab) {
        (Language::Id, Tab::Modules) => (
            "Tab Modul",
            "Membuka daftar sakelar untuk mengaktifkan atau menonaktifkan kesembilan meter beserta panel pengaturan masing-masing modul aktif.",
        ),
        (Language::En, Tab::Modules) => (
            "Modules Tab",
            "Opens toggles to enable or disable all nine meter modules along with the parameter cards for each active module.",
        ),
        (Language::Id, Tab::Audio) => (
            "Tab Audio",
            "Mengatur sumber penangkapan audio (output OS, mikrofon/input, aplikasi/DAW, atau sinyal uji) serta matriks routing kanal stereo L/R.",
        ),
        (Language::En, Tab::Audio) => (
            "Audio Tab",
            "Configures the audio capture source (OS output, input device, app/DAW stream, or test signals) and the stereo L/R channel routing matrix.",
        ),
        (Language::Id, Tab::Appearance) => (
            "Tab Tampilan",
            "Mengatur bahasa antarmuka, pilihan 20 tema warna, palet Color Map visualisasi, dan penyesuaian posisi jendela pada monitor.",
        ),
        (Language::En, Tab::Appearance) => (
            "Appearance Tab",
            "Configures the interface language, 20 UI/meter themes, visualization Color Map palettes, and monitor placement controls.",
        ),
        (Language::Id, Tab::History) => (
            "Tab Riwayat",
            "Menyediakan kontrol buffer riwayat di memori untuk tiap modul secara terpisah sehingga satu meter dapat dijeda dan ditinjau mundur tanpa menghentikan meter lain.",
        ),
        (Language::En, Tab::History) => (
            "History Tab",
            "Provides isolated per-module in-memory history buffers so you can pause and scrub back through one meter without freezing the others.",
        ),
        (Language::Id, Tab::Updates) => (
            "Tab Pembaruan",
            "Memeriksa, mengunduh, dan mengatur pembaruan aplikasi RustMeters beserta opsi cek otomatis saat startup dan prarilis.",
        ),
        (Language::En, Tab::Updates) => (
            "Updates Tab",
            "Checks for, downloads, and configures RustMeters updates including automatic startup checks and prerelease options.",
        ),
    };
    HoverInfo {
        context: t.settings,
        heading,
        body,
    }
}

pub(super) fn module_toggle(t: &Strings, lang: Language, kind: ModuleKind) -> HoverInfo {
    let (heading, body) = match (lang, kind) {
        (Language::Id, ModuleKind::Oscilloscope) => (
            "Osiloskop",
            "Mengaktifkan atau menyembunyikan meter Osiloskop pada strip atas. Menampilkan gelombang audio yang terkunci pada satu siklus untuk memeriksa bentuk gelombang, clipping, dan fase.",
        ),
        (Language::En, ModuleKind::Oscilloscope) => (
            "Oscilloscope",
            "Toggles the Oscilloscope meter in the strip. Shows a zero-crossing locked waveform to inspect wave shapes, clipping, asymmetry, and phase stability.",
        ),
        (Language::Id, ModuleKind::Stereometer) => (
            "Stereometer",
            "Mengaktifkan atau menyembunyikan Stereometer (vectorscope/goniometer) pada strip atas untuk memantau lebar stereo, korelasi fase, dan keseimbangan energi L/R.",
        ),
        (Language::En, ModuleKind::Stereometer) => (
            "Stereometer",
            "Toggles the Stereometer (X-Y vectorscope/goniometer) in the strip to monitor stereo width, phase correlation, and L/R energy balance.",
        ),
        (Language::Id, ModuleKind::Spectrogram) => (
            "Spektrogram",
            "Mengaktifkan atau menyembunyikan peta waktu-frekuensi (waterfall) pada strip atas untuk melacak perubahan spektrum, resonansi, noise lantai, dan transient sepanjang waktu.",
        ),
        (Language::En, ModuleKind::Spectrogram) => (
            "Spectrogram",
            "Toggles the scrolling time-frequency waterfall in the strip to track spectral changes, resonances, noise floor, and transients over time.",
        ),
        (Language::Id, ModuleKind::Vu) => (
            "VU Meter",
            "Mengaktifkan atau menyembunyikan meter VU bergaya analog pada strip atas untuk menilai rata-rata volume persepsi dan headroom mixing (respons 300 ms).",
        ),
        (Language::En, ModuleKind::Vu) => (
            "VU Meter",
            "Toggles the analog-style VU meter in the strip to judge smooth average loudness and gain-staging headroom (300 ms integration).",
        ),
        (Language::Id, ModuleKind::Waveform) => (
            "Bentuk Gelombang (Waveform)",
            "Mengaktifkan atau menyembunyikan meter Waveform bergulir pada strip atas untuk memantau dinamika, punch transient, batas clipping, dan struktur audio secara real-time.",
        ),
        (Language::En, ModuleKind::Waveform) => (
            "Waveform",
            "Toggles the scrolling Waveform meter in the strip to monitor dynamics, transient punch, clipping limits, and audio structure in real time.",
        ),
        (Language::Id, ModuleKind::Spectrum) => (
            "Spektrum (Spectrum)",
            "Mengaktifkan atau menyembunyikan penganalisis frekuensi FFT (RTA) pada strip atas untuk melihat distribusi energi Mid + Side serta puncak bass 20–250 Hz.",
        ),
        (Language::En, ModuleKind::Spectrum) => (
            "Spectrum",
            "Toggles the real-time FFT Spectrum analyzer in the strip to view Mid + Side frequency distribution and automatic 20–250 Hz peak detection.",
        ),
        (Language::Id, ModuleKind::Loudness) => (
            "Loudness (EBU R128)",
            "Mengaktifkan atau menyembunyikan meter Loudness standar EBU R128 pada strip atas beserta batang peak stereo L/R dan pembacaan LUFS / True Peak.",
        ),
        (Language::En, ModuleKind::Loudness) => (
            "Loudness (EBU R128)",
            "Toggles the EBU R128 Loudness meter in the strip with dual stereo peak bars and LUFS / True Peak readouts.",
        ),
        (Language::Id, ModuleKind::WaveTerrain) => (
            "Medan Gelombang (Wave Terrain)",
            "Mengaktifkan atau menyembunyikan visualisasi topografi gelombang 3D perspektif pada strip atas. Memiliki pengaturan independen dari Waveform.",
        ),
        (Language::En, ModuleKind::WaveTerrain) => (
            "Wave Terrain",
            "Toggles the 3D perspective waveform topography meter in the strip. Keeps its own settings independent from Waveform.",
        ),
        (Language::Id, ModuleKind::DigitalCymatics) => (
            "Simatika Digital",
            "Mengaktifkan atau menyembunyikan pola nodal gelombang berdiri (Chladni) pada pelat persegi yang bereaksi langsung terhadap energi frekuensi audio.",
        ),
        (Language::En, ModuleKind::DigitalCymatics) => (
            "Digital Cymatics",
            "Toggles the Chladni standing-wave nodal plate in the strip that reacts to live audio frequency energy.",
        ),
    };
    HoverInfo {
        context: t.tab_modules,
        heading,
        body,
    }
}

pub(super) fn channel_1(t: &Strings, lang: Language, is_terrain: bool, ch: Channel) -> HoverInfo {
    let target = wave_ctx(t, is_terrain);
    let (heading, body) = match (lang, is_terrain, ch) {
        (Language::Id, false, Channel::Left) => (
            "Channel 1 · Kiri (Waveform)",
            "Mengirim kanal stereo Kiri (L) sebagai sinyal utama pada tampilan Waveform (dan menjadi sumber default Osiloskop).",
        ),
        (Language::En, false, Channel::Left) => (
            "Channel 1 · Left (Waveform)",
            "Routes the stereo Left (L) channel as the primary trace in Waveform (also used by Oscilloscope).",
        ),
        (Language::Id, true, Channel::Left) => (
            "Channel 1 · Kiri (Wave Terrain)",
            "Mengirim kanal stereo Kiri (L) sebagai lapisan gelombang utama pada tampilan 3D Wave Terrain tanpa mengubah pengaturan Waveform.",
        ),
        (Language::En, true, Channel::Left) => (
            "Channel 1 · Left (Wave Terrain)",
            "Routes the stereo Left (L) channel as the primary layer in Wave Terrain independently of Waveform.",
        ),
        (Language::Id, false, Channel::Right) => (
            "Channel 1 · Kanan (Waveform)",
            "Mengirim kanal stereo Kanan (R) sebagai sinyal utama pada tampilan Waveform (dan menjadi sumber default Osiloskop).",
        ),
        (Language::En, false, Channel::Right) => (
            "Channel 1 · Right (Waveform)",
            "Routes the stereo Right (R) channel as the primary trace in Waveform (also used by Oscilloscope).",
        ),
        (Language::Id, true, Channel::Right) => (
            "Channel 1 · Kanan (Wave Terrain)",
            "Mengirim kanal stereo Kanan (R) sebagai lapisan gelombang utama pada tampilan 3D Wave Terrain tanpa mengubah pengaturan Waveform.",
        ),
        (Language::En, true, Channel::Right) => (
            "Channel 1 · Right (Wave Terrain)",
            "Routes the stereo Right (R) channel as the primary layer in Wave Terrain independently of Waveform.",
        ),
        (Language::Id, false, Channel::Mid) => (
            "Channel 1 · Mid (Waveform)",
            "Menampilkan komponen tengah/mono (L+R)/2 pada jalur utama Waveform agar energi pusat seperti vokal, kick, dan bass mudah terbaca.",
        ),
        (Language::En, false, Channel::Mid) => (
            "Channel 1 · Mid (Waveform)",
            "Displays the mono/center sum (L+R)/2 on the primary Waveform lane so center elements like vocals, kick, and bass stand out.",
        ),
        (Language::Id, true, Channel::Mid) => (
            "Channel 1 · Mid (Wave Terrain)",
            "Menampilkan komponen tengah/mono (L+R)/2 pada lapisan utama 3D Wave Terrain. Independen dari pilihan Channel 1 pada Waveform.",
        ),
        (Language::En, true, Channel::Mid) => (
            "Channel 1 · Mid (Wave Terrain)",
            "Displays the mono/center sum (L+R)/2 on the primary Wave Terrain layer independently of Waveform.",
        ),
        (Language::Id, false, Channel::Side) => (
            "Channel 1 · Side (Waveform)",
            "Menampilkan selisih stereo (L−R)/2 pada jalur utama Waveform untuk memeriksa lebar stereo, reverb, atau elemen yang di-pan lebar.",
        ),
        (Language::En, false, Channel::Side) => (
            "Channel 1 · Side (Waveform)",
            "Displays the stereo difference (L−R)/2 on the primary Waveform lane to inspect stereo width, reverb tails, and wide-panned elements.",
        ),
        (Language::Id, true, Channel::Side) => (
            "Channel 1 · Side (Wave Terrain)",
            "Menampilkan selisih stereo (L−R)/2 pada lapisan utama 3D Wave Terrain. Independen dari pengaturan Waveform.",
        ),
        (Language::En, true, Channel::Side) => (
            "Channel 1 · Side (Wave Terrain)",
            "Displays the stereo difference (L−R)/2 on the primary Wave Terrain layer independently of Waveform.",
        ),
        (Language::Id, false, Channel::Pan) => (
            "Channel 1 · Pan (Waveform)",
            "Menampilkan selisih amplitudo absolut |R| − |L| pada Waveform untuk melihat kecenderungan arah stereo (+R di atas, −L di bawah).",
        ),
        (Language::En, false, Channel::Pan) => (
            "Channel 1 · Pan (Waveform)",
            "Plots absolute balance |R| − |L| in Waveform to visualize left/right panning lean (+R up, −L down).",
        ),
        (Language::Id, true, Channel::Pan) => (
            "Channel 1 · Pan (Wave Terrain)",
            "Menampilkan selisih amplitudo absolut |R| − |L| pada Wave Terrain untuk mengamati pergerakan panning (+R / −L) dari waktu ke waktu.",
        ),
        (Language::En, true, Channel::Pan) => (
            "Channel 1 · Pan (Wave Terrain)",
            "Plots absolute balance |R| − |L| in Wave Terrain so panning movement (+R / −L) stands out across depth slices.",
        ),
    };
    HoverInfo {
        context: target,
        heading,
        body,
    }
}

pub(super) fn channel_2(t: &Strings, lang: Language, is_terrain: bool, ch2: Channel2) -> HoverInfo {
    let target = wave_ctx(t, is_terrain);
    let (heading, body) = match (lang, is_terrain, ch2) {
        (Language::Id, false, Channel2::Off) => (
            "Channel 2 · Mati (Waveform)",
            "Menonaktifkan jalur kedua sehingga panel Waveform menggunakan satu jalur penuh untuk Channel 1.",
        ),
        (Language::En, false, Channel2::Off) => (
            "Channel 2 · Off (Waveform)",
            "Disables the secondary lane so Waveform uses its full height for Channel 1.",
        ),
        (Language::Id, true, Channel2::Off) => (
            "Channel 2 · Mati (Wave Terrain)",
            "Menonaktifkan lapisan kedua sehingga Wave Terrain hanya merender satu bidang 3D untuk Channel 1.",
        ),
        (Language::En, true, Channel2::Off) => (
            "Channel 2 · Off (Wave Terrain)",
            "Disables the secondary layer so Wave Terrain renders a single 3D surface for Channel 1.",
        ),
        (Language::Id, false, Channel2::Left) => (
            "Channel 2 · Kiri (Waveform)",
            "Membagi panel Waveform menjadi dua jalur dan menampilkan kanal Kiri (L) di jalur bawah untuk dibandingkan dengan Channel 1.",
        ),
        (Language::En, false, Channel2::Left) => (
            "Channel 2 · Left (Waveform)",
            "Splits Waveform into two lanes and renders the Left (L) channel on the bottom lane alongside Channel 1.",
        ),
        (Language::Id, true, Channel2::Left) => (
            "Channel 2 · Kiri (Wave Terrain)",
            "Membagi panel Wave Terrain menjadi dua dan menampilkan kanal Kiri (L) di bidang bawah sebagai pembanding terhadap Channel 1.",
        ),
        (Language::En, true, Channel2::Left) => (
            "Channel 2 · Left (Wave Terrain)",
            "Splits Wave Terrain and renders the Left (L) channel on the lower surface alongside Channel 1.",
        ),
        (Language::Id, false, Channel2::Right) => (
            "Channel 2 · Kanan (Waveform)",
            "Membagi panel Waveform menjadi dua jalur dan menampilkan kanal Kanan (R) di jalur bawah untuk dibandingkan dengan Channel 1.",
        ),
        (Language::En, false, Channel2::Right) => (
            "Channel 2 · Right (Waveform)",
            "Splits Waveform into two lanes and renders the Right (R) channel on the bottom lane alongside Channel 1.",
        ),
        (Language::Id, true, Channel2::Right) => (
            "Channel 2 · Kanan (Wave Terrain)",
            "Membagi panel Wave Terrain menjadi dua dan menampilkan kanal Kanan (R) di bidang bawah sebagai pembanding terhadap Channel 1.",
        ),
        (Language::En, true, Channel2::Right) => (
            "Channel 2 · Right (Wave Terrain)",
            "Splits Wave Terrain and renders the Right (R) channel on the lower surface alongside Channel 1.",
        ),
        (Language::Id, false, Channel2::Mid) => (
            "Channel 2 · Mid (Waveform)",
            "Membagi panel Waveform menjadi dua jalur dan menampilkan komponen Mid (L+R)/2 di jalur bawah.",
        ),
        (Language::En, false, Channel2::Mid) => (
            "Channel 2 · Mid (Waveform)",
            "Splits Waveform into two lanes and renders the Mid (L+R)/2 component on the bottom lane.",
        ),
        (Language::Id, true, Channel2::Mid) => (
            "Channel 2 · Mid (Wave Terrain)",
            "Membagi panel Wave Terrain menjadi dua dan menampilkan komponen Mid (L+R)/2 di bidang bawah.",
        ),
        (Language::En, true, Channel2::Mid) => (
            "Channel 2 · Mid (Wave Terrain)",
            "Splits Wave Terrain and renders the Mid (L+R)/2 component on the lower surface.",
        ),
        (Language::Id, false, Channel2::Side) => (
            "Channel 2 · Side (Waveform)",
            "Membagi panel Waveform menjadi dua jalur dan menampilkan komponen Side (L−R)/2 di jalur bawah — cocok dipasang bersama Mid di Channel 1.",
        ),
        (Language::En, false, Channel2::Side) => (
            "Channel 2 · Side (Waveform)",
            "Splits Waveform into two lanes and renders the Side (L−R)/2 component on the bottom lane — ideal paired with Mid on Channel 1.",
        ),
        (Language::Id, true, Channel2::Side) => (
            "Channel 2 · Side (Wave Terrain)",
            "Membagi panel Wave Terrain menjadi dua dan menampilkan komponen Side (L−R)/2 di bidang bawah untuk membandingkan lebar stereo dengan Mid.",
        ),
        (Language::En, true, Channel2::Side) => (
            "Channel 2 · Side (Wave Terrain)",
            "Splits Wave Terrain and renders the Side (L−R)/2 component on the lower surface to compare stereo width against Mid.",
        ),
        (Language::Id, false, Channel2::Pan) => (
            "Channel 2 · Pan (Waveform)",
            "Membagi panel Waveform menjadi dua jalur dan menampilkan selisih amplitudo kanan-kiri |R| − |L| di jalur bawah.",
        ),
        (Language::En, false, Channel2::Pan) => (
            "Channel 2 · Pan (Waveform)",
            "Splits Waveform into two lanes and plots left/right amplitude balance |R| − |L| on the bottom lane.",
        ),
        (Language::Id, true, Channel2::Pan) => (
            "Channel 2 · Pan (Wave Terrain)",
            "Membagi panel Wave Terrain menjadi dua dan menampilkan selisih amplitudo kanan-kiri |R| − |L| di bidang bawah.",
        ),
        (Language::En, true, Channel2::Pan) => (
            "Channel 2 · Pan (Wave Terrain)",
            "Splits Wave Terrain and plots left/right amplitude balance |R| − |L| on the lower surface.",
        ),
    };
    HoverInfo {
        context: target,
        heading,
        body,
    }
}

pub(super) fn color_mode(
    t: &Strings,
    lang: Language,
    is_terrain: bool,
    mode: WaveformColorMode,
) -> HoverInfo {
    let target = wave_ctx(t, is_terrain);
    let (heading, body) = match (lang, is_terrain, mode) {
        (Language::Id, false, WaveformColorMode::Static) => (
            "Mode Warna · Statis",
            "Mewarnai seluruh bentuk gelombang Waveform dengan satu warna aksen dari tema aktif untuk tampilan bersih dan fokus.",
        ),
        (Language::En, false, WaveformColorMode::Static) => (
            "Color Mode · Static",
            "Draws the Waveform trace in a single solid accent color taken from the active theme for a clean, minimal look.",
        ),
        (Language::Id, true, WaveformColorMode::Static) => (
            "Mode Warna · Statis",
            "Mewarnai lapisan Wave Terrain menggunakan gradasi monokrom dari warna aksen tema aktif menuju putih pada puncak amplitudo.",
        ),
        (Language::En, true, WaveformColorMode::Static) => (
            "Color Mode · Static",
            "Shades Wave Terrain ridges from the active theme accent toward white on higher amplitudes.",
        ),
        (Language::Id, false, WaveformColorMode::MultiBand) => (
            "Mode Warna · Multi-Pita",
            "Memisahkan warna Waveform berdasarkan 3 pita frekuensi (rendah, menengah, tinggi) sehingga elemen bass, vokal/mid, dan hi-hat langsung terlihat berbeda.",
        ),
        (Language::En, false, WaveformColorMode::MultiBand) => (
            "Color Mode · Multi-Band",
            "Colors the Waveform across three frequency bands (low, mid, high) so bass, midrange, and high-frequency transients stand apart at a glance.",
        ),
        (Language::Id, true, WaveformColorMode::MultiBand) => (
            "Mode Warna · Multi-Pita",
            "Mode bawaan Wave Terrain yang memakai aksen tema dengan sorotan amplitudo cerah; disimpan terpisah dari mode warna Waveform.",
        ),
        (Language::En, true, WaveformColorMode::MultiBand) => (
            "Color Mode · Multi-Band",
            "Default Wave Terrain shading using the theme accent with brighter highlights on stronger peaks, stored separately from Waveform.",
        ),
        (Language::Id, false, WaveformColorMode::ColorMap) => (
            "Mode Warna · Peta Warna",
            "Mewarnai Waveform memakai gradasi Color Map yang dipilih pada tab Tampilan (Appearance).",
        ),
        (Language::En, false, WaveformColorMode::ColorMap) => (
            "Color Mode · Color Map",
            "Colors the Waveform using the Color Map palette chosen under the Appearance tab.",
        ),
        (Language::Id, true, WaveformColorMode::ColorMap) => (
            "Mode Warna · Peta Warna",
            "Mewarnai kedalaman dan amplitudo irisan Wave Terrain memakai palet Color Map aktif dari tab Tampilan (Appearance).",
        ),
        (Language::En, true, WaveformColorMode::ColorMap) => (
            "Color Mode · Color Map",
            "Maps Wave Terrain ridge depth and amplitude through the active Color Map palette from the Appearance tab.",
        ),
    };
    HoverInfo {
        context: target,
        heading,
        body,
    }
}

pub(super) fn wave_history(
    t: &Strings,
    lang: Language,
    is_terrain: bool,
    hist: WaveformHistory,
) -> HoverInfo {
    let target = wave_ctx(t, is_terrain);
    let (heading, body) = match (lang, hist) {
        (Language::Id, WaveformHistory::Off) => (
            "Riwayat · Mati (4000 ms)",
            if is_terrain {
                "Mengembalikan durasi dasar jendela Wave Terrain ke 4000 ms (interval irisan bawaan 25 ms)."
            } else {
                "Mengembalikan durasi dasar jendela Waveform ke 4000 ms untuk tampilan keseimbangan antara detail dan konteks lagu."
            },
        ),
        (Language::En, WaveformHistory::Off) => (
            "History · Off (4000 ms)",
            if is_terrain {
                "Resets the base Wave Terrain window to 4000 ms (default 25 ms slice cadence)."
            } else {
                "Resets the base Waveform window to 4000 ms for a balanced view of detail and phrasing."
            },
        ),
        (Language::Id, WaveformHistory::Fast) => (
            "Riwayat · Cepat (2000 ms)",
            if is_terrain {
                "Memperpendek jendela dasar Wave Terrain menjadi 2000 ms agar pergerakan irisan 3D terasa lebih cepat dan responsif."
            } else {
                "Memperpendek jendela dasar Waveform menjadi 2000 ms agar transient cepat dan detail bentuk gelombang terlihat lebih jelas."
            },
        ),
        (Language::En, WaveformHistory::Fast) => (
            "History · Fast (2000 ms)",
            if is_terrain {
                "Shortens the base Wave Terrain window to 2000 ms for faster, more responsive 3D slice motion."
            } else {
                "Shortens the base Waveform window to 2000 ms to zoom in on fast transients and wave detail."
            },
        ),
        (Language::Id, WaveformHistory::Slow) => (
            "Riwayat · Lambat (8000 ms)",
            if is_terrain {
                "Memperpanjang jendela dasar Wave Terrain menjadi 8000 ms agar lebih banyak riwayat tekstur suara terekam dalam perspektif."
            } else {
                "Memperpanjang jendela dasar Waveform menjadi 8000 ms untuk membaca dinamika bagian lagu yang lebih panjang sekaligus."
            },
        ),
        (Language::En, WaveformHistory::Slow) => (
            "History · Slow (8000 ms)",
            if is_terrain {
                "Extends the base Wave Terrain window to 8000 ms to hold a longer span of evolving texture in perspective."
            } else {
                "Extends the base Waveform window to 8000 ms to inspect longer musical phrases and macro dynamics."
            },
        ),
    };
    HoverInfo {
        context: target,
        heading,
        body,
    }
}

pub(super) fn speed_link(t: &Strings, lang: Language, is_terrain: bool) -> HoverInfo {
    let target = wave_ctx(t, is_terrain);
    let (heading, body) = match lang {
        Language::Id => (
            "Tautkan Kecepatan",
            if is_terrain {
                "Menyalakan atau mematikan penautan kecepatan gulir Wave Terrain terhadap pilihan durasi riwayat."
            } else {
                "Menyalakan atau mematikan penautan kecepatan gulir Waveform terhadap pilihan durasi riwayat."
            },
        ),
        Language::En => (
            "Link Speed",
            if is_terrain {
                "Links Wave Terrain scroll speed to the selected history duration setting."
            } else {
                "Links Waveform scroll speed to the selected history duration setting."
            },
        ),
    };
    HoverInfo {
        context: target,
        heading,
        body,
    }
}

pub(super) fn speed_slider(t: &Strings, lang: Language, is_terrain: bool) -> HoverInfo {
    let target = wave_ctx(t, is_terrain);
    let (heading, body) = match lang {
        Language::Id => (
            "Kecepatan Gulir (Speed)",
            if is_terrain {
                "Pengali kecepatan pergerakan irisan Wave Terrain (0.25× – 4.00×). Durasi efektif = jendela dasar dibagi kecepatan. Klik dua kali slider untuk reset ke 1.00."
            } else {
                "Pengali kecepatan gulir tampilan Waveform (0.25× – 4.00×). Durasi efektif = jendela dasar dibagi kecepatan. Klik dua kali slider untuk reset ke 1.00."
            },
        ),
        Language::En => (
            "Scroll Speed",
            if is_terrain {
                "Multiplier for Wave Terrain slice movement (0.25× – 4.00×). Effective window = base window divided by speed. Double-click to reset to 1.00."
            } else {
                "Multiplier for Waveform scrolling speed (0.25× – 4.00×). Effective window = base window divided by speed. Double-click to reset to 1.00."
            },
        ),
    };
    HoverInfo {
        context: target,
        heading,
        body,
    }
}

pub(super) fn loop_toggle(t: &Strings, lang: Language, is_terrain: bool) -> HoverInfo {
    let target = wave_ctx(t, is_terrain);
    let (heading, body) = match lang {
        Language::Id => (
            "Loop",
            if is_terrain {
                "Mengaktifkan atau mematikan opsi mode loop pada profil pengaturan Wave Terrain."
            } else {
                "Mengaktifkan atau mematikan opsi mode loop pada profil pengaturan Waveform."
            },
        ),
        Language::En => (
            "Loop",
            if is_terrain {
                "Toggles loop display mode for the Wave Terrain configuration profile."
            } else {
                "Toggles loop display mode for the Waveform configuration profile."
            },
        ),
    };
    HoverInfo {
        context: target,
        heading,
        body,
    }
}

pub(super) fn timecode_toggle(t: &Strings, lang: Language, is_terrain: bool) -> HoverInfo {
    let target = wave_ctx(t, is_terrain);
    let (heading, body) = match lang {
        Language::Id => (
            "Overlay Timecode",
            if is_terrain {
                "Menampilkan atau menyembunyikan label waktu (MM:SS.ss) dan sample rate di pojok kiri bawah panel Wave Terrain."
            } else {
                "Menampilkan atau menyembunyikan label waktu (MM:SS.ss) dan sample rate di pojok kiri bawah panel Waveform."
            },
        ),
        Language::En => (
            "Timecode Overlay",
            if is_terrain {
                "Shows or hides the MM:SS.ss timestamp and sample-rate badge at the bottom-left corner of Wave Terrain."
            } else {
                "Shows or hides the MM:SS.ss timestamp and sample-rate badge at the bottom-left corner of Waveform."
            },
        ),
    };
    HoverInfo {
        context: target,
        heading,
        body,
    }
}

pub(super) fn wave_gain(t: &Strings, lang: Language, is_terrain: bool) -> HoverInfo {
    let target = wave_ctx(t, is_terrain);
    let (heading, body) = match lang {
        Language::Id => (
            "Gain Visual",
            if is_terrain {
                "Memperbesar atau memperkecil tinggi gelombang Wave Terrain (−24.0 sampai +24.0 dB). Hanya memengaruhi tampilan visual dan tidak mengubah volume audio."
            } else {
                "Memperbesar atau memperkecil amplitudo tampilan Waveform (−24.0 sampai +24.0 dB). Hanya memengaruhi tampilan visual dan tidak mengubah volume audio."
            },
        ),
        Language::En => (
            "Visual Gain",
            if is_terrain {
                "Scales the displayed height of Wave Terrain ridges (−24.0 to +24.0 dB). Display only — never modifies the audio level."
            } else {
                "Scales the displayed amplitude of Waveform (−24.0 to +24.0 dB). Display only — never modifies the audio level."
            },
        ),
    };
    HoverInfo {
        context: target,
        heading,
        body,
    }
}

pub(super) fn wave_window(t: &Strings, lang: Language, is_terrain: bool) -> HoverInfo {
    let target = wave_ctx(t, is_terrain);
    let (heading, body) = match lang {
        Language::Id => (
            "Jendela Efektif (Window)",
            if is_terrain {
                "Menunjukkan total rentang waktu efektif Wave Terrain setelah memperhitungkan pengali Speed (dibatasi 50 – 10.000 ms)."
            } else {
                "Menunjukkan total rentang waktu efektif Waveform setelah memperhitungkan pengali Speed (dibatasi 50 – 10.000 ms)."
            },
        ),
        Language::En => (
            "Effective Window",
            if is_terrain {
                "Shows the effective Wave Terrain time window after applying the Speed multiplier (clamped to 50 – 10,000 ms)."
            } else {
                "Shows the effective Waveform time window after applying the Speed multiplier (clamped to 50 – 10,000 ms)."
            },
        ),
    };
    HoverInfo {
        context: target,
        heading,
        body,
    }
}

pub(super) fn loudness_mode(t: &Strings, lang: Language, mode: Loudness) -> HoverInfo {
    let (heading, body) = match (lang, mode) {
        (Language::Id, Loudness::Momentary) => (
            "Mode Loudness · Sesaat (400 ms)",
            "Mengatur angka utama pada badge Loudness ke pengukuran Momentary EBU R128 (jendela 400 ms) untuk melihat lonjakan kenyaringan cepat.",
        ),
        (Language::En, Loudness::Momentary) => (
            "Loudness · Momentary (400 ms)",
            "Shows EBU R128 Momentary loudness (400 ms window) on the Loudness strip badge to track fast perceived volume changes.",
        ),
        (Language::Id, Loudness::ShortTerm) => (
            "Mode Loudness · Jangka Pendek (3 s)",
            "Mengatur angka utama ke pengukuran Short-Term EBU R128 (jendela 3 detik) untuk menilai keseimbangan bagian reff atau verse.",
        ),
        (Language::En, Loudness::ShortTerm) => (
            "Loudness · Short-Term (3 s)",
            "Shows EBU R128 Short-Term loudness (3-second window) on the badge to judge verse or chorus level balance.",
        ),
        (Language::Id, Loudness::Integrated) => (
            "Mode Loudness · Terintegrasi",
            "Mengatur angka utama ke rata-rata kenyaringan keseluruhan sesi (Integrated LUFS) sesuai standar EBU R128 untuk target mastering dan streaming.",
        ),
        (Language::En, Loudness::Integrated) => (
            "Loudness · Integrated",
            "Shows overall program Integrated LUFS according to EBU R128 for mastering and streaming loudness targets.",
        ),
        (Language::Id, Loudness::TruePeak) => (
            "Mode Loudness · True Peak (dBTP)",
            "Mengatur angka utama ke puncak sejati antar-sampel (dBTP) untuk mendeteksi risiko distorsi saat konversi digital ke analog atau encoding lossy.",
        ),
        (Language::En, Loudness::TruePeak) => (
            "Loudness · True Peak (dBTP)",
            "Shows inter-sample True Peak (dBTP) on the badge to catch potential clipping during D/A conversion or lossy encoding.",
        ),
    };
    HoverInfo {
        context: t.loudness,
        heading,
        body,
    }
}

pub(super) fn loudness_reset(t: &Strings, lang: Language) -> HoverInfo {
    let (heading, body) = match lang {
        Language::Id => (
            "Atur Ulang Loudness (R)",
            "Mereset akumulasi Integrated LUFS, LRA, True Peak, dan garis peak hold pada meter Loudness untuk memulai pengukuran ulang dari nol.",
        ),
        Language::En => (
            "Reset Loudness (R)",
            "Clears accumulated Integrated LUFS, LRA, True Peak, and peak-hold lines on the Loudness meter to start a fresh measurement.",
        ),
    };
    HoverInfo {
        context: t.loudness,
        heading,
        body,
    }
}

pub(super) fn cymatics_source(t: &Strings, lang: Language, ch: Channel) -> HoverInfo {
    let (heading, body) = match (lang, ch) {
        (Language::Id, Channel::Left) => (
            "Sumber Simatika · Kiri",
            "Menggerakkan pola gelombang berdiri Chladni menggunakan sinyal kanal Kiri (L).",
        ),
        (Language::En, Channel::Left) => (
            "Cymatics Source · Left",
            "Drives the Chladni standing-wave plate pattern from the Left (L) channel.",
        ),
        (Language::Id, Channel::Right) => (
            "Sumber Simatika · Kanan",
            "Menggerakkan pola gelombang berdiri Chladni menggunakan sinyal kanal Kanan (R).",
        ),
        (Language::En, Channel::Right) => (
            "Cymatics Source · Right",
            "Drives the Chladni standing-wave plate pattern from the Right (R) channel.",
        ),
        (Language::Id, Channel::Mid) => (
            "Sumber Simatika · Mid",
            "Menggerakkan pola gelombang berdiri Chladni menggunakan sinyal tengah/mono (L+R)/2.",
        ),
        (Language::En, Channel::Mid) => (
            "Cymatics Source · Mid",
            "Drives the Chladni standing-wave plate pattern from the mono/center (L+R)/2 signal.",
        ),
        (Language::Id, _) => (
            "Sumber Simatika · Side",
            "Menggerakkan pola gelombang berdiri Chladni menggunakan selisih stereo (L−R)/2.",
        ),
        (Language::En, _) => (
            "Cymatics Source · Side",
            "Drives the Chladni standing-wave plate pattern from the stereo difference (L−R)/2 signal.",
        ),
    };
    HoverInfo {
        context: t.digital_cymatics,
        heading,
        body,
    }
}

pub(super) fn cymatics_param(t: &Strings, lang: Language, param: CymaticsParam) -> HoverInfo {
    let (heading, body) = match (lang, param) {
        (Language::Id, CymaticsParam::Gain) => (
            "Gain Simatika",
            "Mengatur sensitivitas penguatan pola Digital Cymatics (−24 sampai +36 dB) terhadap level sinyal input agar pola tetap terlihat jelas pada audio pelan.",
        ),
        (Language::En, CymaticsParam::Gain) => (
            "Cymatics Gain",
            "Adjusts input sensitivity (−24 to +36 dB) driving the Digital Cymatics plate so quiet audio still produces visible patterns.",
        ),
        (Language::Id, CymaticsParam::Complexity) => (
            "Kompleksitas",
            "Mengatur jumlah mode/pita gelombang berdiri (2 – 16) yang dipadukan. Rentang analisis tetap 45 Hz – 12 kHz, hanya kepadatan bentuk pola yang berubah.",
        ),
        (Language::En, CymaticsParam::Complexity) => (
            "Complexity",
            "Sets how many standing-wave mode bands (2 – 16) blend together without changing the analyzed 45 Hz – 12 kHz range.",
        ),
        (Language::Id, CymaticsParam::Response) => (
            "Respons",
            "Mengatur konstanta waktu penghalusan (20 – 1000 ms). Nilai kecil membuat pola lincah mengikuti beat; nilai besar membuat transisi lebih lembut.",
        ),
        (Language::En, CymaticsParam::Response) => (
            "Response",
            "Sets the smoothing time constant (20 – 1000 ms). Lower values react quickly to transients; higher values glide smoothly.",
        ),
        (Language::Id, CymaticsParam::LineWidth) => (
            "Lebar Garis",
            "Mengatur ketebalan kontur garis nodal terang pada pelat Digital Cymatics (0.03 – 0.40).",
        ),
        (Language::En, CymaticsParam::LineWidth) => (
            "Line Width",
            "Controls the thickness of the bright nodal contour lines drawn on the Digital Cymatics plate (0.03 – 0.40).",
        ),
    };
    HoverInfo {
        context: t.digital_cymatics,
        heading,
        body,
    }
}

pub(super) enum CymaticsParam {
    Gain,
    Complexity,
    Response,
    LineWidth,
}

pub(super) fn spectrum_param(t: &Strings, lang: Language, param: SpectrumParam) -> HoverInfo {
    let (heading, body) = match (lang, param) {
        (Language::Id, SpectrumParam::ScaleLog) => (
            "Skala · Log",
            "Menampilkan sumbu frekuensi secara logaritmik sesuai persepsi nada musik (berlaku juga pada Spektrogram).",
        ),
        (Language::En, SpectrumParam::ScaleLog) => (
            "Scale · Log",
            "Uses a logarithmic frequency axis matching musical pitch perception (shared with Spectrogram).",
        ),
        (Language::Id, SpectrumParam::ScaleLinear) => (
            "Skala · Linear",
            "Menampilkan sumbu frekuensi dengan jarak Hz yang merata dari 0 hingga Nyquist (berlaku juga pada Spektrogram).",
        ),
        (Language::En, SpectrumParam::ScaleLinear) => (
            "Scale · Linear",
            "Uses uniform Hz spacing across the horizontal axis from 0 to Nyquist (shared with Spectrogram).",
        ),
        (Language::Id, SpectrumParam::Fft(2048)) => (
            "FFT · 2048",
            "Menggunakan jendela FFT lebih kecil untuk respons transient cepat dengan resolusi bass lebih lebar (memengaruhi Spektrum & Spektrogram).",
        ),
        (Language::En, SpectrumParam::Fft(2048)) => (
            "FFT · 2048",
            "Smaller FFT window for faster transient response at the cost of coarser low-end frequency resolution (shared with Spectrogram).",
        ),
        (Language::Id, SpectrumParam::Fft(4096)) => (
            "FFT · 4096",
            "Ukuran FFT seimbang (bawaan) antara ketajaman frekuensi dan kecepatan respons waktu (memengaruhi Spektrum & Spektrogram).",
        ),
        (Language::En, SpectrumParam::Fft(4096)) => (
            "FFT · 4096",
            "Balanced default FFT size trading off frequency resolution and time responsiveness (shared with Spectrogram).",
        ),
        (Language::Id, SpectrumParam::Fft(_)) => (
            "FFT · 8192",
            "Ukuran FFT besar untuk resolusi frekuensi rendah/bass paling tajam, dengan respons waktu sedikit lebih lambat (memengaruhi Spektrum & Spektrogram).",
        ),
        (Language::En, SpectrumParam::Fft(_)) => (
            "FFT · 8192",
            "Large FFT window for crisp low-frequency/bass resolution with slightly slower time tracking (shared with Spectrogram).",
        ),
        (Language::Id, SpectrumParam::WindowHann) => (
            "Window · Hann",
            "Fungsi jendela FFT serbaguna dengan keseimbangan baik antara lebar puncak utama dan peredaman kebocoran spektral.",
        ),
        (Language::En, SpectrumParam::WindowHann) => (
            "Window · Hann",
            "General-purpose FFT window balancing main-lobe width and spectral leakage rejection.",
        ),
        (Language::Id, SpectrumParam::WindowBlackman) => (
            "Window · Blackman-Harris",
            "Fungsi jendela FFT dengan side-lobe sangat rendah untuk memisahkan nada/resonansi tajam tanpa kebocoran energi di sekitarnya.",
        ),
        (Language::En, SpectrumParam::WindowBlackman) => (
            "Window · Blackman-Harris",
            "Low side-lobe FFT window ideal for isolating sharp resonances and harmonics with minimal spectral leakage.",
        ),
        (Language::Id, SpectrumParam::PeakHold) => (
            "Tahan Puncak (Peak Hold)",
            "Menahan garis puncak tertinggi per bin frekuensi pada Spektrum agar lonjakan sesaat tetap mudah diamati.",
        ),
        (Language::En, SpectrumParam::PeakHold) => (
            "Peak Hold",
            "Holds each frequency bin's highest recent value on Spectrum so brief spikes remain visible.",
        ),
        (Language::Id, SpectrumParam::Mode(SpectrumMode::Fft)) => (
            "Mode · FFT",
            "Menampilkan hanya garis kurva FFT untuk kanal Mid dan Side.",
        ),
        (Language::En, SpectrumParam::Mode(SpectrumMode::Fft)) => {
            ("Mode · FFT", "Shows only the Mid and Side FFT trace lines.")
        }
        (Language::Id, SpectrumParam::Mode(SpectrumMode::ColorBars)) => (
            "Mode · Batang Warna",
            "Menampilkan kolom energi frekuensi bercahaya (Color Bars) menggunakan palet Color Map aktif tanpa garis FFT.",
        ),
        (Language::En, SpectrumParam::Mode(SpectrumMode::ColorBars)) => (
            "Mode · Color Bars",
            "Shows glowing vertical frequency Color Bars driven by the active Color Map without FFT lines.",
        ),
        (Language::Id, SpectrumParam::Mode(SpectrumMode::Both)) => (
            "Mode · Keduanya",
            "Menggabungkan batang warna bercahaya (Color Bars) di belakang garis kurva FFT Mid dan Side.",
        ),
        (Language::En, SpectrumParam::Mode(SpectrumMode::Both)) => (
            "Mode · Both",
            "Layers glowing vertical Color Bars behind crisp Mid and Side FFT trace lines.",
        ),
        (Language::Id, SpectrumParam::ColorBarsOpacity) => (
            "Opasitas Batang Warna",
            "Mengatur tingkat kecerahan/transparansi Color Bars di belakang atau di dalam tampilan Spektrum (0.00 – 1.00).",
        ),
        (Language::En, SpectrumParam::ColorBarsOpacity) => (
            "Color Bars Opacity",
            "Adjusts the brightness/opacity of the Spectrum Color Bars overlay (0.00 – 1.00).",
        ),
        (Language::Id, SpectrumParam::ColorMap) => (
            "Peta Warna Spektrum",
            "Memilih gradasi Color Map untuk Color Bars pada Spektrum (berbagi palet dengan Spektrogram).",
        ),
        (Language::En, SpectrumParam::ColorMap) => (
            "Spectrum Color Map",
            "Selects the Color Map gradient used by Spectrum Color Bars (shared with Spectrogram).",
        ),
    };
    HoverInfo {
        context: t.spectrum,
        heading,
        body,
    }
}

pub(super) enum SpectrumParam {
    ScaleLog,
    ScaleLinear,
    Fft(usize),
    WindowHann,
    WindowBlackman,
    PeakHold,
    Mode(SpectrumMode),
    ColorBarsOpacity,
    ColorMap,
}

pub(super) fn spectrogram_param(t: &Strings, lang: Language, is_floor: bool) -> HoverInfo {
    let (heading, body) = match (lang, is_floor) {
        (Language::Id, false) => (
            "Riwayat Spektrogram",
            "Mengatur berapa detik riwayat spektrum yang ditampilkan di panel Spektrogram (1 – 30 detik).",
        ),
        (Language::En, false) => (
            "Spectrogram History",
            "Sets how many seconds of spectral history remain visible across the Spectrogram (1 – 30 s).",
        ),
        (Language::Id, true) => (
            "Batas Bawah (Floor dB)",
            "Mengatur ambang dB terendah (−144 sampai −36 dB) pada Spektrogram agar noise latar halus di bawah batas ini tetap gelap.",
        ),
        (Language::En, true) => (
            "Floor (dB)",
            "Sets the lowest displayed dB threshold (−144 to −36 dB) on Spectrogram to keep faint background noise below the floor dark.",
        ),
    };
    HoverInfo {
        context: t.spectrogram,
        heading,
        body,
    }
}

pub(super) fn scope_info(t: &Strings, lang: Language) -> HoverInfo {
    let (heading, body) = match lang {
        Language::Id => (
            "Osiloskop · Zero-Crossing",
            "Osiloskop mengunci tampilan pada titik perlintasan nol sisi naik (ambang ±0.01) dan mengikuti pilihan Channel 1 di kartu Waveform.",
        ),
        Language::En => (
            "Oscilloscope · Zero-Crossing",
            "Oscilloscope locks onto rising zero-crossings (±0.01 threshold) and follows the active Channel 1 selection from Waveform.",
        ),
    };
    HoverInfo {
        context: t.oscilloscope,
        heading,
        body,
    }
}

pub(super) fn stereo_style(lang: Language, style: StereoStyle) -> HoverInfo {
    let (heading, body) = match (lang, style) {
        (Language::Id, StereoStyle::Dots) => (
            "Gaya Stereometer · Titik",
            "Menampilkan sampel audio stereo sebagai sebaran titik X-Y untuk pembacaan kepadatan fase yang ringan dan presisi.",
        ),
        (Language::En, StereoStyle::Dots) => (
            "Stereometer · Dots",
            "Plots stereo samples as an X-Y point cloud for crisp, lightweight phase density readings.",
        ),
        (Language::Id, StereoStyle::Trace) => (
            "Gaya Stereometer · Jejak",
            "Menghubungkan sampel berurutan dengan garis kontinu sehingga lintasan fase dan harmonik stereo terlihat jelas.",
        ),
        (Language::En, StereoStyle::Trace) => (
            "Stereometer · Trace",
            "Connects consecutive samples with continuous lines so stereo phase orbits and harmonics are easy to follow.",
        ),
        (Language::Id, StereoStyle::Glow) => (
            "Gaya Stereometer · Glow",
            "Merender jejak Stereometer dengan efek berpijar lembut agar area energi terkuat menonjol pada latar gelap.",
        ),
        (Language::En, StereoStyle::Glow) => (
            "Stereometer · Glow",
            "Renders the Stereometer trace with a soft phosphor-like glow so dense energy regions stand out.",
        ),
    };
    HoverInfo {
        context: "Stereometer",
        heading,
        body,
    }
}

pub(super) fn stereo_width(lang: Language) -> HoverInfo {
    let (heading, body) = match lang {
        Language::Id => (
            "Lebar Stereometer",
            "Memperbesar atau memperkecil skala tampilan horizontal pada Stereometer (0.50× – 2.00×). Hanya visual; 1.00× menampilkan lebar stereo asli tanpa mengubah audio.",
        ),
        Language::En => (
            "Stereo Display Width",
            "Scales the Stereometer display width (0.50× – 2.00×). Visual only — 1.00× shows the original stereo image without processing audio.",
        ),
    };
    HoverInfo {
        context: "Stereometer",
        heading,
        body,
    }
}

pub(super) fn stereo_balance_bar(lang: Language) -> HoverInfo {
    let (heading, body) = match lang {
        Language::Id => (
            "Keseimbangan Stereo (L · C · R)",
            "Menunjukkan kecenderungan energi kiri-kanan berdasarkan (R² − L²) / (R² + L²), independen dari korelasi fase.",
        ),
        Language::En => (
            "Stereo Balance (L · C · R)",
            "Shows left-right energy balance via (R² − L²) / (R² + L²), measured independently from phase correlation.",
        ),
    };
    HoverInfo {
        context: "Stereometer",
        heading,
        body,
    }
}

pub(super) fn vu_ref(lang: Language) -> HoverInfo {
    let (heading, body) = match lang {
        Language::Id => (
            "Referensi 0 VU (dBFS)",
            "Menentukan level puncak gelombang sinus tunak yang akan dibaca sebagai 0 VU (−24 sampai −6 dBFS, bawaan −18 dB untuk kalibrasi headroom).",
        ),
        Language::En => (
            "0 VU Reference (dBFS)",
            "Sets the steady-state sine peak level that reads 0 VU (−24 to −6 dBFS, default −18 dB for mixing headroom calibration).",
        ),
    };
    HoverInfo {
        context: "VU",
        heading,
        body,
    }
}

pub(super) fn audio_access(t: &Strings, lang: Language, mode: SourceAccessMode) -> HoverInfo {
    let (heading, body) = match (lang, mode) {
        (Language::Id, SourceAccessMode::All) => (
            "Cakupan · Semua",
            "Menampilkan seluruh sumber audio di dropdown: output sistem OS, perangkat input, sesi aplikasi/DAW, serta sinyal uji.",
        ),
        (Language::En, SourceAccessMode::All) => (
            "Scope · All",
            "Lists every available source in the dropdown: OS output loopback, hardware inputs, running apps/DAWs, and test signals.",
        ),
        (Language::Id, SourceAccessMode::SystemOutputOnly) => (
            "Cakupan · Output OS",
            "Memfilter dropdown agar hanya menampilkan perangkat loopback output sistem operasi.",
        ),
        (Language::En, SourceAccessMode::SystemOutputOnly) => (
            "Scope · OS Output",
            "Filters the source dropdown to OS loopback output devices only.",
        ),
        (Language::Id, SourceAccessMode::InputOnly) => (
            "Cakupan · Input Saja",
            "Memfilter dropdown agar hanya menampilkan mikrofon atau kanal input audio interface.",
        ),
        (Language::En, SourceAccessMode::InputOnly) => (
            "Scope · Input Only",
            "Filters the source dropdown to microphones and hardware audio inputs only.",
        ),
        (Language::Id, SourceAccessMode::AppAndDawOnly) => (
            "Cakupan · Aplikasi / DAW",
            "Memfilter dropdown agar hanya menampilkan stream audio aplikasi tertentu dan koneksi VST3 DAW Bridge.",
        ),
        (Language::En, SourceAccessMode::AppAndDawOnly) => (
            "Scope · App / DAW",
            "Filters the source dropdown to individual app streams and VST3 DAW Plugin Bridge sessions only.",
        ),
    };
    HoverInfo {
        context: t.tab_audio,
        heading,
        body,
    }
}

pub(super) fn audio_control(t: &Strings, lang: Language, ctl: AudioControl) -> HoverInfo {
    let (heading, body) = match (lang, ctl) {
        (Language::Id, AudioControl::Dropdown) => (
            "Pilih Sumber Audio",
            "Memilih perangkat, sesi aplikasi, DAW Bridge, atau sinyal uji (Demo/Senyap) yang dianalisis oleh seluruh meter.",
        ),
        (Language::En, AudioControl::Dropdown) => (
            "Select Capture Source",
            "Picks the device, app stream, DAW Bridge, or test signal (Demo/Silence) feeding every meter.",
        ),
        (Language::Id, AudioControl::Refresh) => (
            "Segarkan Sumber",
            "Memindai ulang daftar perangkat audio OS serta sesi aplikasi/DAW yang sedang aktif tanpa menutup aplikasi.",
        ),
        (Language::En, AudioControl::Refresh) => (
            "Refresh Sources",
            "Rescans OS audio devices and active app/DAW sessions to update the source dropdown.",
        ),
        (Language::Id, AudioControl::Mono) => (
            "Jumlahkan Mono",
            "Menggabungkan bus L dan R hasil routing menjadi sinyal mono untuk memeriksa kompatibilitas fase mono.",
        ),
        (Language::En, AudioControl::Mono) => (
            "Mono Sum",
            "Sums the routed L and R buses into mono so you can check mono compatibility and phase issues.",
        ),
        (Language::Id, AudioControl::MatrixLeft) => (
            "Routing Bus Kiri (L)",
            "Memilih nomor kanal input fisik (1–8) yang masuk ke bus analisis Kiri (L).",
        ),
        (Language::En, AudioControl::MatrixLeft) => (
            "Left Bus Routing (L)",
            "Selects which physical input channel (1–8) feeds the Left (L) analysis bus.",
        ),
        (Language::Id, AudioControl::MatrixRight) => (
            "Routing Bus Kanan (R)",
            "Memilih nomor kanal input fisik (1–8) yang masuk ke bus analisis Kanan (R).",
        ),
        (Language::En, AudioControl::MatrixRight) => (
            "Right Bus Routing (R)",
            "Selects which physical input channel (1–8) feeds the Right (R) analysis bus.",
        ),
    };
    HoverInfo {
        context: t.tab_audio,
        heading,
        body,
    }
}

pub(super) enum AudioControl {
    Dropdown,
    Refresh,
    Mono,
    MatrixLeft,
    MatrixRight,
}

pub(super) fn appearance_control(t: &Strings, lang: Language, ctl: AppearanceControl) -> HoverInfo {
    let (heading, body) = match (lang, ctl) {
        (Language::Id, AppearanceControl::LanguageEn) => (
            "Bahasa · English",
            "Mengubah seluruh label UI dan panduan info ke Bahasa Inggris secara langsung tanpa restart.",
        ),
        (Language::En, AppearanceControl::LanguageEn) => (
            "Language · English",
            "Switches all UI labels and hover info text to English immediately without restarting.",
        ),
        (Language::Id, AppearanceControl::LanguageId) => (
            "Bahasa · Bahasa Indonesia",
            "Mengubah seluruh label UI dan panduan info ke Bahasa Indonesia secara langsung tanpa restart.",
        ),
        (Language::En, AppearanceControl::LanguageId) => (
            "Language · Bahasa Indonesia",
            "Switches all UI labels and hover info text to Bahasa Indonesia immediately without restarting.",
        ),
        (Language::Id, AppearanceControl::ThemeBtn) => (
            "Pilihan Tema",
            "Mengganti palet warna UI (latar belakang, kartu, border, dan teks aksen) sekaligus warna dasar shader meter GPU.",
        ),
        (Language::En, AppearanceControl::ThemeBtn) => (
            "Theme Preset",
            "Updates UI surface, border, and accent colors along with the matching GPU meter shader colors.",
        ),
        (Language::Id, AppearanceControl::ColorMapBtn) => (
            "Palet Color Map",
            "Mengaktifkan mode Peta Warna dan menerapkan gradasi ini ke Color Bars Spektrum, Spektrogram, Waveform, serta Wave Terrain.",
        ),
        (Language::En, AppearanceControl::ColorMapBtn) => (
            "Color Map Palette",
            "Switches to Color Map mode and applies this gradient across Spectrum Color Bars, Spectrogram, Waveform, and Wave Terrain.",
        ),
        (Language::Id, AppearanceControl::AutoFit) => (
            "Sesuaikan ke Monitor",
            "Menyesuaikan ukuran dan posisi bilah meter agar pas dengan lebar monitor tempat jendela sedang berada.",
        ),
        (Language::En, AppearanceControl::AutoFit) => (
            "Auto-Fit Monitor",
            "Resizes and aligns the meter bar to fit the width of the current monitor.",
        ),
        (Language::Id, AppearanceControl::SwitchMonitor) => (
            "Pindah Monitor",
            "Memindahkan jendela bilah meter langsung ke monitor lain yang dipilih.",
        ),
        (Language::En, AppearanceControl::SwitchMonitor) => (
            "Move to Monitor",
            "Moves the meter bar window directly to the selected display monitor.",
        ),
    };
    HoverInfo {
        context: t.tab_appearance,
        heading,
        body,
    }
}

pub(super) enum AppearanceControl {
    LanguageEn,
    LanguageId,
    ThemeBtn,
    ColorMapBtn,
    AutoFit,
    SwitchMonitor,
}

pub(super) fn history_control(
    t: &Strings,
    lang: Language,
    module: ModuleKind,
    action: &'static str,
) -> HoverInfo {
    let (heading, body) = match (lang, action) {
        (Language::Id, "pause") => (
            "Jeda Riwayat Modul",
            "Menghentikan perekaman buffer riwayat khusus untuk modul ini saja (modul lain tetap berjalan live) sehingga Anda dapat menggeser frame mundur.",
        ),
        (Language::En, "pause") => (
            "Pause Module History",
            "Stops recording history for this module only (other modules keep running live) so you can scrub backward through its frames.",
        ),
        (Language::Id, "clear") => (
            "Hapus Riwayat Modul",
            "Menghapus frame tersimpan di memori khusus untuk modul ini saja (termasuk buffer kolom jika ini Spektrogram).",
        ),
        (Language::En, "clear") => (
            "Clear Module History",
            "Removes buffered frames in memory for this module only (including Spectrogram column buffers).",
        ),
        (Language::Id, _) => (
            "Geser Frame Mundur",
            "Meninjau ulang snapshot analisis sebelumnya (hingga ~4 detik / 120 frame). Aktif saat riwayat modul sedang dijeda.",
        ),
        (Language::En, _) => (
            "Frames Back",
            "Scrubs backward through buffered snapshots (up to ~4 s / 120 frames). Active while the module history is paused.",
        ),
    };
    HoverInfo {
        context: t.module_label(module),
        heading,
        body,
    }
}

pub(super) fn footer_control(t: &Strings, lang: Language, ctl: FooterControl) -> HoverInfo {
    let (heading, body) = match (lang, ctl) {
        (Language::Id, FooterControl::Status) => (
            "Status Penangkapan Audio",
            "Menunjukkan kondisi aliran audio saat ini (LIVE, SILENT, WAIT, PAUSED, RETRY, ERROR, atau STOPPED). Arahkan kursor pada teks status untuk detail perangkat.",
        ),
        (Language::En, FooterControl::Status) => (
            "Capture Status",
            "Shows live audio stream health (LIVE, SILENT, WAIT, PAUSED, RETRY, ERROR, or STOPPED).",
        ),
        (Language::Id, FooterControl::Fps) => (
            "Batas FPS Render",
            "Mengatur target frame rate tampilan meter dan UI (30, 60, atau 120 FPS) untuk menyeimbangkan kehalusan animasi dengan beban GPU.",
        ),
        (Language::En, FooterControl::Fps) => (
            "Render FPS Target",
            "Selects the target refresh rate (30, 60, or 120 FPS) to balance visual smoothness against GPU load.",
        ),
        (Language::Id, FooterControl::Diag) => (
            "Diagnostik (D)",
            "Menampilkan atau menyembunyikan kartu diagnostik DSP dan GPU untuk memantau celah paket, drop, dan performa rendering.",
        ),
        (Language::En, FooterControl::Diag) => (
            "Diagnostics (D)",
            "Toggles the DSP and GPU diagnostics card showing packet gaps, drops, and rendering metrics.",
        ),
        (Language::Id, FooterControl::Vsync) => (
            "V-Sync",
            "Menyinkronkan presentasi frame dengan refresh rate layar (V-Sync aktif) atau present secepat mungkin tanpa sinkron (V-Sync mati). Batas FPS tetap berlaku.",
        ),
        (Language::En, FooterControl::Vsync) => (
            "V-Sync",
            "Syncs frame presentation to the display refresh rate (on) or presents as fast as possible without sync (off). The FPS cap still applies.",
        ),
        (Language::Id, FooterControl::Close) => (
            "Tutup Pengaturan (S / Esc)",
            "Menutup laci pengaturan dan kembali ke tampilan bilah meter ringkas.",
        ),
        (Language::En, FooterControl::Close) => (
            "Close Settings (S / Esc)",
            "Collapses the settings drawer and returns to the compact meter strip.",
        ),
        (Language::Id, FooterControl::Help) => (
            "Bantuan",
            "Menampilkan daftar pintasan keyboard dan petunjuk interaksi jendela di bagian atas area pengaturan.",
        ),
        (Language::En, FooterControl::Help) => (
            "Help",
            "Shows keyboard shortcuts and window interaction instructions inside the drawer.",
        ),
        (Language::Id, FooterControl::Licenses) => (
            "Lisensi Sumber Terbuka",
            "Membuka jendela informasi versi, lisensi AGPL-3.0-only proyek, dan kredit pustaka pihak ketiga.",
        ),
        (Language::En, FooterControl::Licenses) => (
            "Open Source Licenses",
            "Opens the About modal with app version, AGPL-3.0-only license text, and third-party notices.",
        ),
    };
    HoverInfo {
        context: t.settings,
        heading,
        body,
    }
}

pub(super) enum FooterControl {
    Status,
    Fps,
    Diag,
    Vsync,
    Close,
    Help,
    Licenses,
}

pub(super) fn strip_order(lang: Language, kind: ModuleKind, idx: usize) -> HoverInfo {
    let (heading, body) = match (lang, idx) {
        (Language::Id, 0) => (
            "Geser Meter ke Kiri",
            "Memindahkan posisi panel meter ini satu langkah ke kiri di dalam strip atas.",
        ),
        (Language::En, 0) => (
            "Move Module Left",
            "Moves this meter panel one slot to the left on the strip.",
        ),
        (Language::Id, 1) => (
            "Ubah Lebar Meter",
            "Mengganti skala lebar relatif meter ini secara bertahap (0.7× → 1.0× → 1.5× → 2.0×).",
        ),
        (Language::En, 1) => (
            "Cycle Module Width",
            "Cycles this meter's relative width scale (0.7× → 1.0× → 1.5× → 2.0×).",
        ),
        (Language::Id, _) => (
            "Geser Meter ke Kanan",
            "Memindahkan posisi panel meter ini satu langkah ke kanan di dalam strip atas.",
        ),
        (Language::En, _) => (
            "Move Module Right",
            "Moves this meter panel one slot to the right on the strip.",
        ),
    };
    HoverInfo {
        context: kind.label(),
        heading,
        body,
    }
}

pub(super) fn loudness_badge(t: &Strings, lang: Language) -> HoverInfo {
    let (heading, body) = match lang {
        Language::Id => (
            "Meter Loudness & Peak",
            "Menampilkan batang peak stereo L/R dan badge angka LUFS. Klik area ini untuk berganti mode Momentary / Short-Term / Integrated / True Peak.",
        ),
        Language::En => (
            "Loudness & Peak Meter",
            "Displays stereo L/R peak bars and the LUFS badge. Click to cycle between Momentary, Short-Term, Integrated, and True Peak.",
        ),
    };
    HoverInfo {
        context: t.loudness,
        heading,
        body,
    }
}

pub(super) fn toolbar_control(lang: Language, ctl: ToolbarControl) -> HoverInfo {
    let (heading, body) = match (lang, ctl) {
        (Language::Id, ToolbarControl::Grip) => (
            "Pindahkan Jendela",
            "Seret pegangan ini untuk menggeser posisi jendela bilah meter di layar.",
        ),
        (Language::En, ToolbarControl::Grip) => (
            "Move Window",
            "Drag this grip to reposition the meter bar window anywhere on screen.",
        ),
        (Language::Id, ToolbarControl::Pin) => (
            "Kunci di Atas (P)",
            "Menjaga jendela bilah meter selalu melayang di atas jendela aplikasi lain.",
        ),
        (Language::En, ToolbarControl::Pin) => (
            "Lock on Top (P)",
            "Keeps the meter bar floating above other windows.",
        ),
        (Language::Id, ToolbarControl::Quit) => ("Keluar", "Menutup aplikasi RustMeters."),
        (Language::En, ToolbarControl::Quit) => ("Quit", "Closes the RustMeters application."),
        (Language::Id, ToolbarControl::Minimize) => (
            "Minimalkan",
            "Meminimalkan jendela bilah meter ke taskbar/dock.",
        ),
        (Language::En, ToolbarControl::Minimize) => (
            "Minimize",
            "Minimizes the meter bar window to the taskbar or dock.",
        ),
        (Language::Id, ToolbarControl::Preset) => (
            "Menu Preset",
            "Membuka daftar preset cepat, preset tersimpan, penyimpanan preset baru, atau reset ke default pabrik.",
        ),
        (Language::En, ToolbarControl::Preset) => (
            "Presets Menu",
            "Opens quick layout presets, saved user presets, save controls, and factory defaults.",
        ),
        (Language::Id, ToolbarControl::Reposition) => (
            "Posisikan Ulang",
            "Menempatkan bilah meter ke atas, bawah, tengah, menyesuaikan ukuran layar, atau memindahkannya antar monitor.",
        ),
        (Language::En, ToolbarControl::Reposition) => (
            "Reposition",
            "Docks the meter bar to top, bottom, center, fits the screen width, or moves it between monitors.",
        ),
        (Language::Id, ToolbarControl::Capture) => (
            "Mulai / Hentikan Audio (Spasi)",
            "Mengaktifkan atau menghentikan penangkapan aliran audio ke seluruh meter.",
        ),
        (Language::En, ToolbarControl::Capture) => (
            "Start / Stop Capture (Space)",
            "Starts or stops live audio capture feeding every meter.",
        ),
        (Language::Id, ToolbarControl::Freeze) => (
            "Jeda / Bekukan Tampilan (F)",
            "Membekukan tampilan visual meter sementara untuk inspeksi tanpa mematikan analisis audio di latar belakang.",
        ),
        (Language::En, ToolbarControl::Freeze) => (
            "Pause / Freeze Display (F)",
            "Freezes meter visuals in place for inspection while background analysis continues.",
        ),
        (Language::Id, ToolbarControl::Settings) => (
            "Pengaturan (S)",
            "Membuka atau menutup laci pengaturan di bawah bilah meter.",
        ),
        (Language::En, ToolbarControl::Settings) => (
            "Settings (S)",
            "Opens or closes the settings drawer underneath the meter bar.",
        ),
        (Language::Id, ToolbarControl::PinToolbar) => (
            "Sembunyikan / Tahan Toolbar",
            "Mengatur apakah toolbar melayang ini disembunyikan otomatis saat kursor menjauh atau tetap terlihat.",
        ),
        (Language::En, ToolbarControl::PinToolbar) => (
            "Auto-Hide / Keep Toolbar",
            "Toggles whether this floating toolbar auto-hides when the pointer leaves or stays visible.",
        ),
    };
    HoverInfo {
        context: "Toolbar",
        heading,
        body,
    }
}

pub(super) enum ToolbarControl {
    Grip,
    Pin,
    Quit,
    Minimize,
    Preset,
    Reposition,
    Capture,
    Freeze,
    Settings,
    PinToolbar,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Controls, Dashboard};
    use app_config::Settings;
    use egui::{Event, RawInput, pos2, vec2};

    fn collect_text(output: &egui::FullOutput) -> Vec<(String, f32)> {
        output
            .shapes
            .iter()
            .filter_map(|shape| {
                if let egui::Shape::Text(t) = &shape.shape {
                    Some((t.galley.text().to_owned(), t.pos.x))
                } else {
                    None
                }
            })
            .collect()
    }

    #[test]
    fn hover_info_docs_have_no_dpi_and_distinguish_wave_targets() {
        let mut s = Settings::default();
        for lang in [Language::En, Language::Id] {
            s.language = lang;
            let t = Strings::for_settings(&s);
            let wf = channel_1(t, lang, false, Channel::Mid);
            let wt = channel_1(t, lang, true, Channel::Mid);
            assert_ne!(wf.body, wt.body);
            assert!(!wf.body.contains("DPI") && !wt.body.contains("DPI"));
            for kind in ModuleKind::ALL {
                let info = module_toggle(t, lang, kind);
                assert!(!info.heading.is_empty() && !info.body.is_empty());
                assert!(!info.body.contains("DPI"));
            }
        }
    }

    #[test]
    fn hover_info_updates_on_hover_and_returns_to_idle() {
        let full_wide = Rect::from_min_size(pos2(0.0, 0.0), vec2(1920.0, 260.0));
        let main_wide = Rect::from_min_size(pos2(0.0, 0.0), vec2(1230.0, 260.0));
        assert!(panel_rect(full_wide, main_wide).is_some());
        assert!(
            panel_rect(
                Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 260.0)),
                main_wide
            )
            .is_none()
        );

        let ctx = egui::Context::default();
        crate::apply_theme(&ctx);
        let mut controls = Controls::default();
        let mut s = Settings {
            language: Language::Id,
            ..Settings::default()
        };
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

        // Idle state: completely blank on the right (no Info title, no frame).
        let out_idle = ctx.run_ui(
            RawInput {
                screen_rect: Some(full_wide),
                events: vec![Event::PointerMoved(pos2(1000.0, 220.0))],
                ..Default::default()
            },
            |ui| {
                let pal = crate::palette(s.theme);
                controls.show_drawer(ui, full_wide, &mut s, &data, pal, &mut None);
            },
        );
        let idle_labels = collect_text(&out_idle);
        let idle_has_right_box = out_idle
            .shapes
            .iter()
            .any(|s| matches!(&s.shape, egui::Shape::Rect(r) if r.rect.left() > 1230.0));
        out_idle.drop_without_applying_deltas();
        assert!(!idle_labels.iter().any(|(_, x)| *x > 1230.0));
        assert!(!idle_has_right_box);

        // Hover over the Audio tab button and verify heading + paragraph show on the right.
        let audio_pos = idle_labels
            .iter()
            .find(|(text, _)| text == "Audio")
            .map(|(_, x)| pos2(*x + 12.0, 20.0))
            .expect("Audio tab visible");
        let out_hover = ctx.run_ui(
            RawInput {
                screen_rect: Some(full_wide),
                events: vec![Event::PointerMoved(audio_pos)],
                ..Default::default()
            },
            |ui| {
                let pal = crate::palette(s.theme);
                controls.show_drawer(ui, full_wide, &mut s, &data, pal, &mut None);
            },
        );
        let hover_labels = collect_text(&out_hover);
        out_hover.drop_without_applying_deltas();
        assert!(
            hover_labels
                .iter()
                .any(|(text, x)| text == "Info" && *x > 1230.0)
        );
        assert!(
            hover_labels
                .iter()
                .any(|(text, x)| text == "Tab Audio" && *x > 1230.0)
        );

        // Moving away returns to completely blank on the right.
        let out_away = ctx.run_ui(
            RawInput {
                screen_rect: Some(full_wide),
                events: vec![Event::PointerMoved(pos2(1000.0, 220.0))],
                ..Default::default()
            },
            |ui| {
                let pal = crate::palette(s.theme);
                controls.show_drawer(ui, full_wide, &mut s, &data, pal, &mut None);
            },
        );
        let away_labels = collect_text(&out_away);
        let away_has_right_box = out_away
            .shapes
            .iter()
            .any(|s| matches!(&s.shape, egui::Shape::Rect(r) if r.rect.left() > 1230.0));
        out_away.drop_without_applying_deltas();
        assert!(!away_labels.iter().any(|(_, x)| *x > 1230.0));
        assert!(!away_has_right_box);
    }
}
