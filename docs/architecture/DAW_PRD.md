# Product Requirements Document — Linux DAW Foundation (Ableton-Style DSP Engine + Rust MiniMeters UI)

**Version:** 0.1.0 | **Date:** 21 December 2026 | **Status:** Draft Foundation Engineering  
**Codename:** `minimeters-daw` (sementara) | **Target awal:** Linux `x86_64` (Wayland + X11/XWayland, PipeWire-native)  
**Dokumen saudara:** [PRD.md](PRD.md) (Audio Meter standalone tetap utuh dan tidak digantikan oleh dokumen ini)

---

## 1. Visi Produk & Hubungan dengan `minimeters-craft`

Dokumen ini mendefinisikan **pondasi teknis (PRD)** untuk membangun **Digital Audio Workstation (DAW) native di Linux** dengan dua pilar utama:

1. **Backend DSP terinspirasi Ableton Live (konsep publik):** arsitektur real-time audio graph (DAG) dengan eksekusi multicore berbasis *critical path* vs cabang paralel, *Plugin Delay Compensation* (PDC) sample-accurate, dual timebase (sample + musical beats/PPQ), arsitektur *Track / Device Chain / Rack / Sends / Sidechain*, disk streaming dengan RAM preload, warping (time-stretch/pitch-shift), serta dukungan plugin modern (CLAP, VST3, LV2).
2. **UI 100% Rust berbasis `minimeters-craft`:** antarmuka native GPU-accelerated (`winit` + `wgpu` + `egui` + custom WGSL shaders) tanpa Electron, WebView, atau browser runtime. Estetika gelap studio, sistem palet tema, font offline, dan metering real-time diwarisi langsung dari workspace ini.

> [!NOTE]
> **Disiplin Referensi & Independensi:** Seperti prinsip pada [MINIMETERS_TECHNICAL_ANALYSIS.md](../research/MINIMETERS_TECHNICAL_ANALYSIS.md), dokumen ini **tidak** mengakses atau menyalin kode, shader, aset, maupun algoritma proprietary dari Ableton Live maupun MiniMeters. Semua rujukan ke Ableton berasal dari dokumentasi publik (Reference Manual, Knowledge Base FAQ multi-core & delay compensation).

### 1.1 Aset Existing `minimeters-craft` yang Dipakai Ulang

Berdasarkan struktur workspace saat ini ([Cargo.toml](../../Cargo.toml), `edition = "2024"`, `resolver = "3"`, toolchain `1.100.1` di [rust-toolchain.toml](../../rust-toolchain.toml)):

| Crate Existing | Status di DAW Foundation | Peran Konkret |
|---|---|---|
| `crates/audio-core` | **Reuse + Perluas** | Tetap menjadi skema format/timestamp dasar; ditambah tipe planar audio block, musical timebase (`PPQ`/beats), & event MIDI/parameter tanpa dependensi UI/OS. |
| `crates/dsp-core` | **Reuse** | Mempertahankan FFT/STFT (`realfft`), windowing, kalibrasi dB, decimation, & filter (`biquad`) untuk analisis dan metering (`#![forbid(unsafe_code)]`). |
| `crates/analysis-engine` | **Reuse + Adaptasi** | Dipakai sebagai **inline meter tap** di track, return bus, dan Master bus (via ring buffer lock-free langsung dari audio engine, bukan loopback OS). |
| `crates/render-engine` | **Reuse + Ekspansi** | Fondasi `wgpu 30.0` + WGSL (`common`, `grid`, `spectrum`, `spectrogram`, `waveform`, `vectorscope`, `#![forbid(unsafe_code)]`). Diperluas untuk waveform clip timeline, piano roll, automation lane, dan mixer meters. |
| `crates/ui-framework` | **Reuse + Ekspansi** | Mempertahankan `egui 0.38.1`, 20 preset `ThemePalette` di [theme.rs](../../crates/ui-framework/src/theme.rs), font bundled offline (`Ubuntu` + `Hack` dari `epaint_default_fonts = "=0.38.0"`), serta mode *Mini Bar* floating. |
| `crates/app-config` | **Reuse** | Validasi skema `serde`/`toml` & penyimpanan atomik untuk preferensi audio, display DPI, keymap, dan tema. |
| `crates/window-dock` | **Reuse (Opsional)** | Memanfaatkan reservasi layar Hyprland + Wayland `layer-shell` ([linux.rs](../../crates/window-dock/src/linux.rs)) untuk mode floating meter bar pendamping DAW. |
| `crates/audio-capture` | **Tetap untuk Standalone Meter** | Backend loopback Linux saat ini ([linux.rs](../../crates/audio-capture/src/linux.rs)) melakukan `spawn` subprocess `pw-record` / `parec`. Ini memadai untuk metering pasif, **tidak cocok** untuk mesin audio duplex low-latency DAW (lihat Bagian 3.1). |
| `crates/audio-ipc`, `crates/plugin-bridge`, `crates/vst3-plugin` | **Referensi / Opsional** | Protokol framing PCM lokal & pengalaman `vst3 = "0.3.0"` menjadi modal awal untuk IPC/sandboxing plugin atau tap meter eksternal. |

---

## 2. Evaluasi Arsitektur Hybrid: Rust + C++ (Apakah Cocok?)

**Keputusan: YA — arsitektur hybrid Rust + C++20 SANGAT cocok**, dengan syarat **batas FFI (boundary) dibuat tipis, statis, dan strict RT-safe**. Pendekatan hybrid ini memberi keuntungan terbaik dari kedua ekosistem tanpa mengorbankan keamanan UI/control plane di Rust.

### 2.1 Pembagian Tanggung Jawab (Rust vs C++20)

| Lapisan Sistem | Bahasa Rekomendasi | Alasan Teknis |
|---|---|---|
| **UI, Layout, GPU Rendering & Metering View** | **100% Rust** (`winit`, `wgpu`, `egui`, WGSL) | Target produk; zero-cost integration dengan `render-engine` dan `ui-framework` yang sudah berjalan. |
| **Project Model, Undo/Redo, Serialization, IPC, Supervisor** | **100% Rust** | Memory safety tanpa GC, `serde`, typed error (`thiserror`), penanganan crash/recovery yang aman dan mudah dites. |
| **Audio Engine Orchestration (Graph Compiler, PDC Solver, Thread Pool, Lock-free Transport)** | **Rust** (default) | Memanfaatkan ownership model untuk immutable graph snapshot, `rtrb` SPSC, atomics terukur, serta bebas data race saat mem-build/swap graph. |
| **Time-Stretching / Warping Engine** | **C++20** (via static lib) | Ekosistem C++ matang: `signalsmith-stretch` (MIT, header-only C++11/20) jauh lebih siap produksi dibanding menulis ulang phase vocoder dari nol. |
| **DSP Hot-Kernels & Built-in Devices (Opsional / Bertahap)** | **C++20** *atau* **Rust** | C++ unggul jika memakai `Google Highway` / `xsimd` (portabel AVX2/AVX-512/NEON) atau integrasi library DSP C++ (mis. FAUST C++ output, filter ZDF, convolution reverb). Rust tetap cocok untuk utility/biquad/FFT (`realfft`). |
| **Plugin Hosting Shims (VST3 / LV2)** | **C++20** untuk VST3 SDK resmi; **Rust** untuk CLAP (`clack-host`) & LV2 (`livi`) | VST3 SDK resmi adalah C++ (dan sejak v3.8 Oktober 2025 berlisensi **MIT**!). Sementara CLAP berbasis C ABI bersih dan sangat nyaman di-host lewat `clack-host` (MIT/Apache-2.0). |
| **Audio I/O Linux (PipeWire / ALSA / JACK)** | **Rust wrapper** (`pipewire`, `alsa`, `jack`, `midir`) | Binding resmi/komunitas matang & berlisensi permisif (MIT / Apache-2.0). Tidak perlu menulis lapisan OS I/O dalam C++. |

> [!TIP]
> **Prinsip Anti-Lock-in:** Bungkus seluruh modul C++ di belakang **Rust trait + crate `*-sys` terisolasi** (mis. `crates/daw-dsp-sys` & `native/`). Dengan cara ini, `apps/desktop` (MiniMeters Meter) dan crate murni Rust (`audio-core`, `dsp-core`, `analysis-engine`, `render-engine`) tetap bebas C++ dan tetap bisa mempertahankan `#![forbid(unsafe_code)]`.

### 2.2 Kontrak Wajib FFI Boundary (RT-Safe Flat C ABI)

Jika C++ dipakai di jalur audio real-time, boundary **wajib** mengikuti aturan berikut:

1. **Flat C ABI (`extern "C"` + `#[repr(C)]`) di Hot Path:** Gunakan raw C API sederhana untuk fungsi `process(...)` dan `prepare(...)` guna menghindari overhead/kompleksitas binding object di audio thread. Crate `cxx` **hanya** disarankan untuk *control plane* non-RT (loading preset, scan plugin, konfigurasi engine).
2. **Dilarang `std::exception` Melintasi ABI:** Kompilasi kernel RT C++ dengan `-fno-exceptions` (atau bungkus `try/catch` penuh di batas C shim non-RT). Semua fungsi RT bertanda `noexcept` dan mengembalikan kode error integer (`int32_t`).
3. **Zero Heap Allocation & Zero Blocking di `process()`:** Tidak boleh ada `new`/`malloc`/`std::vector::push_back`/`std::string`/`std::mutex`/logging/`printf` di dalam fungsi C++ maupun Rust yang berjalan di audio callback. Semua scratch buffer dialokasikan sekali saat `prepare(sample_rate, max_block_size)`.
4. **Layout Buffer Planar & Aligned:** Audio diserahkan sebagai **planar (non-interleaved)** `float* const* channels` dengan alignment 32/64-byte (`alignas(64)`) agar auto-vectorization dan SIMD AVX2/AVX-512 berjalan optimal tanpa copy ulang.
5. **Denormal Protection (FTZ/DAZ):** Set MXCSR flags (*Flush-To-Zero* & *Denormals-Are-Zero*) di setiap thread audio RT x86_64 sebelum memanggil DSP Rust maupun C++, mencegah lonjakan CPU drastis saat tail reverb/filter meluruh.
6. **Build System Terpisah & Reproducible:**
   - Gunakan crate `cc` untuk modul C++ kecil/header-only (`signalsmith-stretch`, kernel SIMD tunggal).
   - Gunakan crate `cmake` hanya untuk dependency C++ besar (mis. VST3 SDK hosting layer).
   - Wajib jalankan CI Linux dengan sanitizers (`ASan`, `UBSan`, `TSan`) pada test harness non-RT C++ + Rust FFI.

---

## 3. Checklist Keputusan Backend Ableton-Like ("Apa Saja yang Perlu Dipilih?")

Ini adalah daftar lengkap subsistem backend yang harus diputuskan saat memfondasikan DAW ala Ableton di Linux, beserta rekomendasi utama, alternatif, dan implikasi lisensi terhadap [deny.toml](../../deny.toml).

### 3.1 Audio I/O Duplex (Linux-First)

| Opsi | Lisensi | Kelebihan | Kekurangan / Catatan | Keputusan |
|---|---|---|---|---|
| **PipeWire Native (`pipewire` crate / `libpipewire`)** | MIT | Standar desktop Linux modern; duplex low-latency, dynamic quantum/clock, interoperabilitas pro-audio & desktop. | Memerlukan `libpipewire-0.3-dev` & pembelajaran API spa/graph PipeWire. | **Rekomendasi Utama (M1)** |
| **ALSA Direct (`alsa` crate)** | MIT OR Apache-2.0 | Latensi paling rendah & deterministik untuk studio/audio interface dedicated; tanpa layer daemon. | Mengunci device (eksklusif); tidak berbagi audio desktop lain secara default. | **Fallback Pro-Audio (M1/M2)** |
| **JACK (`jack` crate)** | MIT OR Apache-2.0 | Standar klasik DAW Linux & kompatibel dengan `pipewire-jack` + JACK Transport. | Menambah dependensi jika PipeWire native sudah tersedia. | **Opsional (M2/M6)** |
| **`cpal` (sudah ada di workspace)** | Apache-2.0 | Cepat untuk prototipe M0/offline smoke. | Abstraksi terlalu tipis untuk DAW pro (kontrol quantum, sample-accurate MIDI sync, multi-bus routing, transport). | **Hanya Spike M0 / Fallback Dasar** |

*Catatan:* Backend `pw-record`/`parec` di `crates/audio-capture/src/linux.rs` hanya untuk loopback metering satu arah dan **tidak** digunakan sebagai engine audio DAW.

### 3.2 MIDI I/O & Expression Model

- **Pilihan Utama:** `ALSA Sequencer` (via `alsa` / `midir`, MIT) dan/atau **PipeWire MIDI** native.
- **Model Event Internal:** Abstrak dan *sample-accurate* `(sample_offset: u32, channel: u8, payload)` yang sejak awal mendukung **Note ID, per-note Pitch/Pressure/Timbre (MPE / MIDI 2.0 UMP readiness)** — selaras dengan kapabilitas CLAP dan workflow ekspresif Ableton Live 11/12.

### 3.3 Real-Time OS Scheduling & Hardening (Linux)

- **RT Priority:** Minta prioritas thread real-time via **RTKit D-Bus** (berfungsi di desktop Linux tanpa hak `root`), dengan fallback `SCHED_FIFO` ketika user berada di grup `audio`/`realtime` (`RLIMIT_RTPRIO` memadai).
- **Memory Locking:** Opsional `mlockall(MCL_CURRENT | MCL_FUTURE)` (dikendalikan config agar tidak gagal pada limit default distro); pre-fault seluruh buffer arena sebelum stream mulai.
- **CPU Affinity & Power:** Opsi pinning thread worker (menghindari migrasi core & mempertimbangkan hybrid P-core/E-core). Tidak boleh memanggil `std::thread::sleep` kasar di dalam callback.

### 3.4 DSP Graph & Multicore Task Scheduler (Inti Gaya Ableton)

Mengacu pada dokumentasi publik arsitektur multi-core Ableton Live:

- **Topologi DAG (Directed Acyclic Graph):** Node merepresentasikan `Track` (Audio/MIDI), `Group/Submix Bus`, `Return/Send Bus`, `Sidechain Tap`, `Rack/Parallel Chain`, `Device/Plugin`, dan `Main/Master Bus`.
- **Series (Critical Path) vs Parallel Execution:**
  - Rantai serial pada track yang sama (Clip -> Device A -> Device B -> Mixer -> Sidechain target) dijalankan berurutan.
  - Cabang independen tanpa dependensi silang dieksekusi paralel oleh **real-time worker thread pool** tetap (pre-spawned, wakeup via lock-free atomic counter + `futex`/spin-backoff terbatas; tanpa mutex/condvar yang memicu priority inversion).
- **Immutable Compiled Graph + Epoch Reclamation:** Perubahan routing/tambah-hapus plugin terjadi di *control thread*, menghasilkan `CompiledGraph` baru dengan buffer pool siap pakai, lalu ditukar atomik via pointer swap/slot double-buffer. Graph lama **di-drop di thread reclaimer non-RT**, tidak pernah di audio thread.
- **Feedback Loops:** Deteksi cycle di graph compiler. Feedback yang disengaja (mis. Send ke Return A yang masuk balik ke Return A) hanya diizinkan lewat **unit-delay edge** eksplisit (minimum 1 buffer block).
- **Split-Block Processing:** Satu hardware block dapat dipecah di sub-block batas *loop point*, *clip launch boundary*, atau *tempo change* agar timing selalu sample-accurate.
- **Presisi Internal:** Planar `f32` sebagai default (kompatibel penuh dengan `dsp-core`/`render-engine`/mayoritas plugin); arsitektur trait mengizinkan opsi `f64` summing/bus tertentu di fase lanjut.

### 3.5 Delay Compensation / PDC (Plugin Delay Compensation)

Salah satu pilar utama backend Ableton-like:

1. Setiap node mendeklarasikan `latency_samples: u32` (baik dari plugin, oversampling, lookahead compressor, maupun user Track Delay).
2. **Topological Longest-Path Solver** dijalankan di control thread setiap kali graph atau latency berubah: menghitung akumulasi latensi terpanjang menuju tiap *merge point* (mixer sum, send/return, sidechain input, Main bus).
3. Graph compiler otomatis menyisipkan **preallocated delay-line ring buffer** pada cabang lebih pendek sehingga semua cabang tiba dengan offset **0 sample** di merge point.
4. **Automation & Event Delay Compensation:** Kurva otomasi dan event parameter ikut digeser sesuai latensi kumulatif node tujuan agar perubahan parameter tetap jatuh pada transien audio yang tepat.
5. **Bypass Latency Preservation:** Perangkat dengan lookahead tetap melaporkan latensi footprint (opsional per-device) agar toggle bypass saat playback tidak membuat pergeseran waktu/glitch.
6. **Reduced Latency When Monitoring (opsi user):** Memungkinkan bypass kompensasi khusus pada track yang sedang *armed / Monitor In* agar latensi bermain instrumen/vokal tetap minimal.

### 3.6 Dual Timebase & Transport Engine

- **Sample Clock (`u64` frames):** Sumber kebenaran hardware audio I/O (kontinu, monotonik).
- **Musical Time (`f64` beats atau integer high-res `i64` ticks, mis. 9600 PPQ):** Terhubung ke Sample Clock lewat **Tempo Map** yang mendukung perubahan tempo bertahap, time signature (mis. `4/4`, `3/4`, `7/8`), loop brace, count-in metronome, dan **quantized clip launch** (1 bar / 1/4 / 1/8 / none) untuk fondasi Session View.
- **Eksternal Sync (M6 Opsional):** JACK Transport / PipeWire Transport, MIDI Clock/MTC.
  - *Peringatan Lisensi:* **Ableton Link** berlisensi ganda **GPLv2+ atau lisensi komersial proprietary**. Jangan masukkan langsung ke core kecuali model lisensi proyek diputuskan kompatibel (atau jadikan plugin/feature opsional terpisah).

### 3.7 Audio Clip Streaming, Decoding & Waveform Cache

- **Hybrid Preload + Disk Streaming:** Seperti workflow DAW modern untuk trigger clip instan (baik di Arrangement maupun Session View), awal setiap audio clip (mis. 0.5–2 detik pertama) di-preload ke RAM; sisanya dialirkan oleh **dedicated disk worker thread** ke ring buffer per-clip (SPSC). **Zero file I/O di audio thread.**
- **Kandidat Decoder File:**
  - `hound` (WAV, Apache-2.0 — sudah dipakai di dev-deps `analysis-engine`).
  - `symphonia` (WAV/FLAC/OGG/MP3/AAC, **MPL-2.0** — perlu review kebijakan `deny.toml` karena weak copyleft file-level, atau isolasi di crate decoder).
  - Alternatif C: `libsndfile` (LGPL-2.1+ dynamic link — perlu review distribusi).
- **Waveform Overview Cache (`.peak` mipmap pyramid):** Dibuat asinkron di background worker saat import audio agar `render-engine` (WGSL) dapat menggambar ribuan clip dan zoom in/out ekstrem di 60–120 FPS tanpa membaca ulang file PCM.

### 3.8 Warping / Time-Stretching & Pitch-Shifting Engine

Ableton Live memakai kombinasi teknik granular/OLA (*Beats/Tones/Texture*) dan lisensi proprietary **zplane élastique** (*Complex/Complex Pro*). Untuk pondasi Linux independen:

| Opsi | Bahasa | Lisensi | Posisi / Catatan |
|---|---|---|---|
| **`signalsmith-stretch`** | C++ (header-only) | **MIT** | **Rekomendasi Utama** — cocok dengan `deny.toml`, mendukung polyphonic time-stretch & pitch-shift real-time, integrasi mudah lewat `cc` + flat C ABI. |
| **Custom Transient Beats / OLA + Re-Pitch** | Rust atau C++ | Internal proyek | Melengkapi `signalsmith-stretch` untuk mode **Beats** (slice pada transient marker) dan **Re-Pitch** (resampling via `rubato` MIT atau sinc interpolator sendiri). |
| **Bungee (`bungee-audio-stretch`)** | C++ | **MPL-2.0** | Kualitas kompetitif; butuh review policy MPL-2.0 di `deny.toml` (file-level copyleft). |
| **Rubber Band Library** | C++ | **GPLv2+** atau komersial berbayar | Sangat matang, tetapi GPLv2+ menular jika didistribusikan closed-source tanpa membeli lisensi komersial. |
| **zplane élastique** | C++ SDK | Proprietary berbayar | Opsi komersial jangka panjang jika produk berkembang ke tier komersial. |

**Data Model Warping:** Setiap audio clip menyimpan daftar *Warp Markers* berupa pemetaan piecewise-linear `(sample_pos: f64 <-> beat_pos: f64)` + daftar *Transient Markers* hasil analisis offline non-RT.

### 3.9 Plugin Hosting (CLAP, VST3, LV2) & Strategi Linux GUI

| Format | Stack Hosting Rekomendasi | Lisensi | Prioritas & Catatan |
|---|---|---|---|
| **CLAP** | `clack-host` (Rust) atau C ABI langsung | **MIT OR Apache-2.0** | **Prioritas 1 (M5)** — API paling modern, thread-pool extension sinergis dengan multicore DAG, per-note modulation & sample-accurate events. |
| **VST3** | C++20 shim dengan VST3 SDK resmi (v3.8+) *atau* evaluasi crate `vst3` | **MIT** (sejak Okt 2025!) | **Prioritas 2 (M5)** — ekosistem plugin komersial/gratis terbesar; merek dagang "VST" tetap tunduk pada pedoman trademark Steinberg. |
| **LV2** | `livi` (Rust wrapper di atas `lilv`) | `livi`: **MIT**; `lilv`: **ISC** | **Prioritas 3 (M5)** — penting untuk ekosistem plugin open-source native Linux. |

> [!WARNING]
> **Risiko Kritis Plugin GUI di Linux (Wayland vs X11):** Mayoritas plugin VST3/LV2/CLAP Linux masih merender GUI mereka melalui **X11 (`XEmbed`)**, sementara Wayland tidak mengizinkan embedding surface asing lintas-proses secara bebas. Arsitektur plugin host **harus** merancang **out-of-process plugin sandbox** (child process + shared memory audio/event ring buffer + jendela host X11/XWayland terpisah) sebagai opsi arsitektur sejak awal agar (1) plugin yang crash tidak menjatuhkan DAW, dan (2) GUI plugin X11 tetap berfungsi saat DAW berjalan di sesi Wayland.

### 3.10 Control Plane, Automation, Racks & Modulation

- **Command Queue (UI/Control -> Audio):** Bounded lock-free SPSC/MPSC (`rtrb` atau `crossbeam-queue` terbatasi kapasitas) untuk transport play/stop/seek, note preview, perubahan parameter live.
- **Sample-Accurate Parameter Events:** Di dalam tiap block, perubahan parameter/otomasi diurutkan per `sample_offset` (`0..block_size`), lalu di-smooth (linear/one-pole) bila bersifat kontinu untuk menghindari *zipper noise*.
- **Rack & Macro Model sejak M1:** `DeviceSlot` dapat berupa `Plugin`, `BuiltInDevice`, atau `Rack` (kumpulan *Chain* paralel dengan zone split/crossfade & Macro Knobs `1..=16`). Dengan memodelkan ini dari awal, fitur signature Ableton tidak memerlukan rewrite data model di fase akhir.
- **Built-in DSP Devices Awal (M2–M4):** Utility (Gain/Pan/Width/Phase), Parametric EQ (SVF/ZDF atau `biquad`), Dynamics Compressor/Limiter (dengan opsi *lookahead* — sekaligus test bed nyata untuk PDC), Delay/Simple Reverb, dan Basic Poly Synth / Sampler (untuk memverifikasi jalur MIDI -> Audio).

### 3.11 Project Persistence, Undo/Redo & Offline Bounce

- **Format Project:** Folder bundle yang ramah version-control & debuggable:
  - `project.json` atau `project.ron` / `project.toml` (skema ber-versi dengan migration handler; atau SQLite jika set sangat besar).
  - Subfolder `Samples/`, `Cache/` (`.peak` waveform mipmaps & transient maps), dan `States/` (binary chunk preset/plugin state).
  - **Atomic Save + Autosave Crash Recovery:** Tulis ke file temp -> `fsync` -> atomic `rename`.
- **Undo/Redo:** Berbasis *Command Pattern* di control thread atas struktur data project; setiap aksi menghasilkan diff terbalik sehingga Undo/Redo tetap deterministik dan tidak menyentuh audio thread secara langsung (hanya mendorong state/compiled graph delta baru).
- **Offline Bounce / Stem Export:** Menggunakan fungsi `CompiledGraph::process()` yang **sama persis** dengan real-time engine, dijalankan *faster-than-realtime* pada worker thread terpisah dengan determinisme bit-exact.

---

## 4. Arsitektur UI 100% Rust Berbasis MiniMeters

UI seluruhnya ditulis dalam Rust dengan mengadopsi dan memperluas pondasi visual `minimeters-craft`:

- **Window & Event Loop:** `winit 0.30.13` (dukungan native `wayland` + `wayland-dlopen` + `x11` sudah aktif di [Cargo.toml](../../Cargo.toml)).
- **GPU Backend:** `wgpu 30.0` dengan prioritas **Vulkan** di Linux (fallback GLES jika driver lama), satu GPU `Device`/`Queue` dan pipeline cache persisten.
- **UI Toolkit:** `egui 0.38.1` + `egui-wgpu` + `egui-winit` untuk chrome, panel kontrol, browser, inspector, dan dialog.
- **Custom WGSL Shaders (GPU Instanced Canvas):** Dipakai untuk semua elemen berfrekuensi update tinggi dan density tinggi agar frame time tetap rendah di 60–120 FPS:
  - Arrangement timeline clips & mipmap waveforms (`waveform_clip.wgsl`).
  - Piano roll grid & MIDI notes (instanced quads + velocity shading).
  - Automation envelopes & Bezier/linear curve editor.
  - Inline meter strips per track & Master (Peak/RMS/LUFS/True Peak + Spectrum/Spectrogram/Vectorscope/Oscilloscope dari `crates/render-engine`).
- **Identitas Visual & Ergonomi MiniMeters:**
  - Mengadopsi langsung 20 `ThemePalette` (`Direct`, `Ocular`, `LowContrast`, `GrowCold`, `CloudNone`, dll.) dan font offline `Ubuntu` + `Hack`.
  - **Layout Utama Ableton-Inspired (100% Rust):**
    - Top **Transport Bar** (Play/Stop/Record, BPM, Time Sig, Quantize, CPU/XRun/Latency meter, Toggle Arrangement/Session, Toggle MiniMeters Bar).
    - Left **Browser Panel** (Samples, Built-in Devices, CLAP/VST3/LV2, Presets, Theme).
    - Center **Arrangement / Session Canvas** (WGSL viewport dengan zoom/pan responsif + Mixer strips & inline peak meters).
    - Bottom **Device Chain / Clip Detail View** (scroll horizontal seperti Ableton Rack/Device chain, termasuk tab MiniMeters Master/Selected Track analyzer).
  - **Floating MiniMeters Companion Bar:** Mempertahankan mode *Mini Bar* frameless (`window-dock` Hyprland/layer-shell) untuk user multi-monitor.
- **Evaluasi Jujur Batasan `egui` & Mitigasi:**
  - Immediate-mode `egui` dapat membebani CPU bila digunakan untuk menggambar ribuan widget note/clip secara langsung.
  - **Mitigasi:** Semua canvas padat (timeline, piano roll, automation, meters) di-render lewat custom WGSL / instanced vertex buffer yang di-update *only-on-dirty*, sedangkan `egui` hanya mengelola kontrol interaksi, menu, dan layout panel (dengan opsi crate docking ringan atau split-pane manager khusus).

---

## 5. Arsitektur Thread, Data Flow & Usulan Layout Workspace

### 5.1 Diagram Arsitektur Thread & Data Flow

```mermaid
flowchart LR
    subgraph UI["UI / Main Thread (100% Rust)"]
        WIN["winit + egui Chrome"]
        WGPU["wgpu + WGSL Meters / Timeline"]
    end

    subgraph CTRL["Control & Project Thread (Rust)"]
        MODEL["Project Model + Undo/Redo"]
        COMP["Graph Compiler + PDC Solver"]
        IPC["Plugin Scan / Sandbox Manager"]
    end

    subgraph IO["Background Workers (Non-RT)"]
        DISK["Disk Streaming Worker (RAM Preload + SPSC)"]
        ANALYSIS["analysis-engine (Inline MiniMeters DSP)"]
        EXPORT["Offline Bounce Worker"]
    end

    subgraph RT["Real-Time Audio Path (Zero-Alloc, FTZ/DAZ)"]
        AUDIO_IO["PipeWire / ALSA Duplex Callback"]
        SCHED["Multicore DAG Scheduler (Rust)"]
        POOL["RT Worker Pool (Parallel Tracks)"]
        CPP["C++20 RT Kernels (Flat C ABI: Warp / SIMD / VST3)"]
    end

    WIN -->|"UI Commands"| MODEL
    MODEL --> COMP
    COMP -->|"Atomic Graph Swap"| SCHED
    SCHED -->|"Retired Graph"| MODEL
    DISK -->|"Lock-free Audio SPSC"| SCHED
    AUDIO_IO <--> SCHED
    SCHED <--> POOL
    SCHED -->|"Planar f32*, noexcept"| CPP
    POOL -->|"Planar f32*, noexcept"| CPP
    SCHED -->|"Lock-free Meter Tap SPSC"| ANALYSIS
    ANALYSIS -->|"Triple Buffer Snapshots"| WGPU
    MODEL -->|"Dirty Geometry / Overview"| WGPU
    CTRL -->|"Control FFI (cxx/C)"| IPC
    COMP -.->|"Same Process API"| EXPORT
```

### 5.2 Evolusi Layout Workspace (Tetap Menjaga Standalone Meter)

Semua crate baru tetap mematuhi aturan satu arah: **audio/DSP core tidak pernah bergantung ke `winit`, `wgpu`, `egui`, atau `apps/*`**.

```text
minimeters-craft/
├── apps/
│   ├── desktop/                 # [EXISTING] MiniMeters Craft standalone (tetap jalan!)
│   └── daw-desktop/             # [NEW] Executable DAW Linux (100% Rust UI)
├── crates/
│   ├── audio-core/              # [EXISTING+EXT] Format, planar buffer views, musical time, MIDI/event types
│   ├── audio-capture/           # [EXISTING] Loopback capture untuk standalone meter
│   ├── dsp-core/                # [EXISTING] FFT/STFT, windowing, kalibrasi, filters
│   ├── analysis-engine/         # [EXISTING] Inline meter tap worker + snapshot triple buffer
│   ├── render-engine/           # [EXISTING+EXT] Shared wgpu/WGSL meters + timeline/piano-roll primitives
│   ├── ui-framework/            # [EXISTING] ThemePalette, fonts, MiniMeters widgets
│   ├── app-config/              # [EXISTING] Config & atomic persistence
│   ├── window-dock/             # [EXISTING] Hyprland/layer-shell companion meter bar
│   ├── audio-ipc/               # [EXISTING] Framing IPC lokal (dasar plugin sandbox)
│   ├── plugin-bridge/           # [EXISTING] Bridge helper
│   ├── vst3-plugin/             # [EXISTING] Plugin output meter
│   ├── daw-model/               # [NEW] Track, Clip, Rack, Automation, TempoMap, Undo/Redo
│   ├── daw-audio-io/            # [NEW] PipeWire native, ALSA direct, JACK (opsional), fake test backend
│   ├── daw-midi/                # [NEW] ALSA Seq / PipeWire MIDI, MPE/UMP event normalization
│   ├── daw-engine/              # [NEW] DAG compiler, PDC solver, multicore RT scheduler, transport
│   ├── daw-disk/                # [NEW] Audio decoder, RAM preload, disk streaming SPSC, .peak cache
│   ├── daw-dsp-sys/             # [NEW] Flat C ABI + cxx control bindings ke native/ C++20
│   ├── daw-warp/                # [NEW] Safe Rust wrapper untuk signalsmith-stretch + Beats/Re-Pitch + transient map
│   ├── daw-plugin-host/         # [NEW] CLAP (clack-host), VST3 (C++ MIT SDK), LV2 (livi), sandbox IPC
│   └── daw-ui/                  # [NEW] Layout DAW Ableton-style (Transport, Browser, Arrangement, Session, Device Chain)
└── native/
    └── daw-dsp-cpp/             # [NEW] C++20 RT kernels (-fno-exceptions), signalsmith-stretch, Highway/xsimd, VST3 shim
```

---

## 6. Functional Requirements (FR)

| ID | Kebutuhan Fungsional | Prioritas / Fase | Kriteria Penerimaan (Acceptance Criteria) |
|---|---|---|---|
| FR-D01 | Duplex Audio I/O Linux (PipeWire native + ALSA direct + Fake offline backend) | P0 / M0–M1 | Mendukung 44.1/48/96 kHz, quantum 64–1024, mono/stereo/multi-bus; ganti device tanpa crash; status error jelas saat unplug. |
| FR-D02 | Compiled DAG Engine & Multicore Scheduler | P0 / M1 | Track seri berjalan kronologis; cabang independen berjalan paralel di RT worker pool; graph swap atomik tanpa drop/audio glitch saat edit routing ringan. |
| FR-D03 | Plugin Delay Compensation (PDC) otomatis | P0 / M1 | Tes impulse multi-branch (track 0 ms vs track lookahead 512 samples + sidechain) menghasilkan alignment **0 sample** pada Main bus. |
| FR-D04 | Hybrid Rust <-> C++20 FFI Boundary RT-safe | P0 / M0 | Fungsi `process()` flat C ABI (`extern "C"`, `noexcept`, planar aligned `f32*`); 0 allocation & 0 exception crossing; `ASan`/`UBSan` hijau di CI Linux. |
| FR-D05 | Dual Timebase, Tempo Map & Split-Block Loop | P0 / M2 | Loop playback dan tempo automation akurat pada batas sample; tidak ada drift antara beat playhead dan sample index dalam soak test 60 menit. |
| FR-D06 | Audio Clip Streaming & Waveform Mipmap | P0 / M2 | Awal clip di-preload ke RAM untuk trigger instan; streaming disk lewat worker thread SPSC; `.peak` mipmap merender waveform zoom ekstrem tanpa stutter. |
| FR-D07 | Built-in Device Chain & Utility Devices | P0 / M2 | Utility (Gain/Pan/Phase/Width), Parametric EQ, Compressor (dengan opsi lookahead) dapat disusun seri, di-reorder, & di-bypass. |
| FR-D08 | Inline MiniMeters Integration | P0 / M2–M3 | Setiap track/Main dapat mengirim tap audio lock-free ke `analysis-engine`; menampilkan Peak/RMS/LUFS serta Spectrum/Spectrogram/Vectorscope tanpa `pw-record`. |
| FR-D09 | UI 100% Rust Berbasis MiniMeters | P0 / M3 | Transport, Browser, Arrangement Timeline (WGSL instanced), Mixer strip, & Bottom Device Chain; reuse `ThemePalette`, font offline, & DPI scaling; `apps/desktop` tetap bisa di-build. |
| FR-D10 | MIDI I/O, Piano Roll & Basic Instrument | P1 / M4 | Input MIDI Linux sample-accurate; model internal mendukung MPE/per-note expression; piano roll WGSL + built-in subtractive synth/sampler berjalan real-time. |
| FR-D11 | Sample-Accurate Automation & Modulation | P1 / M4 | Envelope automation per parameter dikompensasi PDC; parameter smoothing mencegah zipper noise pada tes sweep step. |
| FR-D12 | Session View Core & Rack/Macro Abstraction | P1 / M4 | Slot clip launcher dengan quantized trigger (1 bar / beat); `Rack` dengan chain paralel & 16 macro knobs yang mengontrol parameter beberapa device. |
| FR-D13 | Warping Engine (C++ `signalsmith-stretch` + Beats/Re-Pitch) | P1 / M5 | Clip audio mengikuti perubahan tempo real-time via Warp Markers; transient detection offline; tidak ada allocation di RT thread saat stretch aktif. |
| FR-D14 | Plugin Hosting (CLAP, VST3, LV2) + Sandbox | P1 / M5 | Scan, load, save/restore state, process audio/MIDI & sample-accurate automation; crash pada plugin terisolasi tidak menjatuhkan proses DAW; GUI X11 berjalan di XWayland/Wayland. |
| FR-D15 | Project Save/Load, Undo/Redo & Autosave | P1 / M6 | Atomic write + migration version; Undo/Redo mencakup edit clip/track/device/automation; crash recovery memulihkan perubahan terakhir. |
| FR-D16 | Offline Bounce / Stem Export & Packaging | P2 / M6 | Export WAV/FLAC faster-than-realtime memakai graph engine yang sama (null test terhadap realtime render); artefak `.deb`/`.rpm`/`.pkg.tar.zst`. |

**Non-Goals Pondasi Awal (M0–M3):** Video track, surround/Dolby Atmos, kolaborasi cloud/AI, scripting embedded, plugin hosting proprietary AU/AAX, Windows/macOS parity penuh (meski arsitektur crate menjaga agar port lintas OS tetap mungkin).

---

## 7. Non-Functional Requirements (Target Awal — Belum Diukur)

| ID | Target | Kondisi Pengukuran |
|---|---|---|
| NFR-D01 | **0** heap allocation, **0** blocking mutex, **0** syscall file I/O, **0** logging pada RT callback (Rust maupun C++) | Allocator trap test + sanitizer + code review |
| NFR-D02 | Callback audio p99 < **60%** hardware quantum budget | 48 kHz, quantum 256 (5.33 ms -> < 3.2 ms), baseline 16 track (Utility + EQ + Comp) |
| NFR-D03 | **0 XRun** dalam 10 menit nominal run (desktop Linux idle wajar) | PipeWire quantum 256 @ 48 kHz; laporkan kernel, distro, CPU governor |
| NFR-D04 | Akurasi PDC = **0 sample error** | Tes impulse offline & loopback internal multi-branch |
| NFR-D05 | UI frame p95 ≤ **16.7 ms** (60 Hz) / ≤ **8.3 ms** (120 Hz target) | 32 clip waveform + live metering aktif + scroll/zoom |
| NFR-D06 | Idle CPU (transport berhenti, tanpa plugin berat) ≤ **5%** satu logical core | Window tampil, tidak berinteraksi 60 s |
| NFR-D07 | RSS stabil tanpa memory leak dalam 60 menit soak test | Loop playback + trigger clip + buka/tutup device |
| NFR-D08 | Determinisme audio: render offline & real-time identik dalam toleransi floating-point | Null test ≤ -120 dBFS untuk graph built-in tanpa PRNG |
| NFR-D09 | Offline-first & zero telemetry jaringan | Tidak ada koneksi jaringan saat runtime (kecuali Ableton Link opt-in di masa depan) |
| NFR-D10 | Build & license reproducible | `Cargo.lock`, pinned `rustc` + compiler C++/`cmake`, `cargo deny check` hijau |

---

## 8. Roadmap Bertahap (M0 – M6)

| Milestone | Deliverable Utama | Gate / Exit Criteria |
|---|---|---|
| **M0 — Foundation Spike** | Spike PipeWire/ALSA Linux, skeleton `daw-dsp-sys` + `native/daw-dsp-cpp` (`cc`/`cmake`, flat C ABI, `-fno-exceptions`), microbench FFI overhead, skeleton `apps/daw-desktop` me-reuse `render-engine` & `theme.rs` | `cargo test` hijau; CI Linux `ASan`/`UBSan` lulus pada FFI smoke; overhead panggilan FFI terukur; `apps/desktop` tidak regresi |
| **M1 — Real-Time Core & DAG** | `daw-engine` (planar arena, compiled DAG, RT worker pool, atomic swap, epoch drop, PDC solver), `daw-audio-io` (PipeWire + ALSA + Fake backend), FTZ/DAZ + RTKit | 0-alloc RT trap lulus; tes impulse PDC 0-sample; soak 10 menit 0 XRun dengan synth/tone generator internal |
| **M2 — Transport, Disk & Built-in Devices** | Dual timebase & Tempo Map, split-block loop, `daw-disk` (RAM preload + SPSC + `.peak`), Utility/EQ/Comp (lookahead), inline `analysis-engine` tap | Null test split-block & offline bounce; glitch-free clip trigger; meter inline cocok dengan kalibrasi [DSP_ENGINE.md](DSP_ENGINE.md) |
| **M3 — MiniMeters-Based DAW UI** | `daw-ui` (Transport, Browser, Arrangement WGSL, Mixer strips, bottom Device Chain), keyboard shortcuts & DPI scaling, companion `window-dock` bar | 60 FPS stabil saat zoom/pan + meter live; 20 tema `ThemePalette` bekerja; visual test grid/time/Hz akurat |
| **M4 — MIDI, Automation & Session Core** | `daw-midi`, internal MPE event model, piano roll WGSL, basic synth/sampler, PDC-compensated automation, Session View launcher + Rack/Macro 1–16 | Tes sweep parameter bebas zipper noise; quantized clip launch tepat pada batas beat; CPU budget terukur |
| **M5 — Warping C++ & Plugin Hosting** | Integrasi C++ `signalsmith-stretch` + Beats/Re-Pitch + warp markers; CLAP (`clack-host`), VST3 (C++ MIT SDK v3.8+), LV2 (`livi`); evaluasi out-of-process sandbox & X11/XWayland GUI | Tes stretch tanpa alloc di RT; crash plugin sandbox tidak mematikan DAW; plugin X11 GUI tampil di sesi Wayland |
| **M6 — Persistence, Polish & Packaging** | Undo/Redo penuh, save/load atomic + autosave recovery, stem export, profiling (`perf`/`tracy`), packaging Linux (`.deb`, `.rpm`, `.pkg.tar.zst` mengikuti `scripts/package-linux.sh`) | Soak test 60 menit stabil; `cargo deny`/SPDX/notices lengkap; hardware test matrix distro Linux |

*Estimasi durasi ditentukan setelah hasil spike M0 selesai; tidak ada tanggal rilis yang diasumsikan sebelum baseline terukur.*

---

## 9. Strategi Testing, Verifikasi & Benchmark

- **Deterministic Offline Harness:** Semua komponen `daw-engine`, `daw-warp`, dan built-in DSP wajib dapat dijalankan tanpa hardware audio memakai fake clock/backend.
  - Uji impulse multi-branch & sidechain untuk verifikasi PDC 0-sample.
  - Uji null test (selisih render split-block vs single-block ≤ `-120 dBFS`).
  - Uji NaN/Inf/denormal injection (sinyal ekstrem tidak boleh meracuni seluruh bus atau menaikkan CPU tak terkendali).
- **RT-Safety Enforcement:**
  - Rust: custom global allocator hook di integration test yang **panic** jika ada alloc/dealloc selama `process()`.
  - C++: override `operator new` / interpose `malloc` pada test harness RT + flag `-fno-exceptions`.
- **Sanitizer & Static Checks:** `cargo clippy -- -D warnings`, `cargo fmt --check`, `cargo deny check`, serta `ASan`, `UBSan`, `TSan` untuk `daw-dsp-sys` dan `daw-engine` (non-RT threading).
- **Linux Hardware Matrix:** Uji pada PipeWire quantum 64/128/256/512, USB audio interface real, unplug/replug device, Wayland (Hyprland/Sway/GNOME/KDE) dan X11/XWayland.
- **Benchmark:** Laporkan distribusi CPU per core (median/p95/p99), jitter wakeup RT thread, XRun count, waktu compile/swap graph, GPU pass ms, dan RSS/VRAM sesuai disiplin di [CPU_BENCHMARK.md](../benchmarks/CPU_BENCHMARK.md) & [GPU_BENCHMARK.md](../benchmarks/GPU_BENCHMARK.md).

---

## 10. Audit Lisensi Awal & Risiko

Policy [deny.toml](../../deny.toml) saat ini **hanya mengizinkan**: `MIT`, `Apache-2.0`, `Apache-2.0 WITH LLVM-exception`, `BSD-2-Clause`, `BSD-3-Clause`, `ISC`, `Zlib`, `Unicode-3.0`, `Unlicense` (ditambah exception font `epaint_default_fonts`).

| Komponen / Library Kandidat | Bahasa | Lisensi Terpublikasi | Status vs `deny.toml` |
|---|---|---|---|
| `pipewire`, `midir`, `rubato`, `livi` | Rust | `MIT` | **OK** (verifikasi versi exact di M0) |
| `alsa`, `jack`, `clack-host` | Rust | `MIT OR Apache-2.0` | **OK** |
| `signalsmith-stretch` | C++ | `MIT` | **OK** |
| `VST3 SDK` (v3.8+, sejak Okt 2025) | C++ | `MIT` (trademark terpisah) | **OK** (cek aturan merek Steinberg) |
| `lilv` (LV2 C library) | C | `ISC` | **OK** |
| `Google Highway` | C++ | `Apache-2.0 OR BSD-3-Clause` | **OK** |
| `xsimd` | C++ | `BSD-3-Clause` | **OK** |
| `symphonia` | Rust | `MPL-2.0` | **Perlu review** (weak copyleft file-level; butuh exception eksplisit jika dipakai) |
| `Bungee` | C++ | `MPL-2.0` | **Perlu review** (alternatif `signalsmith-stretch`) |
| `Rubber Band` | C++ | `GPLv2+` atau komersial | **Ditolak default** di policy permisif tanpa lisensi komersial / perubahan lisensi repo |
| `Ableton Link` | C++ | `GPLv2+` atau komersial | **Ditolak default** tanpa lisensi komersial / perubahan lisensi repo |

### Risiko Utama & Mitigasi

| Risiko | Dampak | Mitigasi |
|---|---|---|
| Plugin GUI X11 gagal tampil atau crash di Wayland | Tinggi | Rancang **out-of-process sandbox** + jendela XWayland/X11 terpisah; isolasi crash via shared-memory IPC. |
| Kompleksitas FFI C++ (UB, exception, ABI mismatch, build time) | Tinggi | Batasi C++ hanya di `native/daw-dsp-cpp/` di belakang flat C ABI `noexcept`; jalankan `ASan`/`UBSan` di CI Linux; dokumentasikan tool versions (`clang`/`gcc`, `cmake`). |
| Jitter audio pada desktop Linux non-RT kernel | Sedang–Tinggi | Prioritas RTKit + `mlockall` opsional + PipeWire quantum tuning; dokumentasikan kebutuhan kernel/config (`pipewire`, `rtkit`, `lowlatency`/PREEMPT) tanpa klaim keajaiban. |
| `egui` bottleneck untuk timeline/piano roll masif | Sedang | Render seluruh area padat (clip, waveform, note, automation, meters) di custom WGSL instanced pipeline; dirty-tracking ketat; batasi jumlah widget `egui` aktif. |
| Drift lisensi karena library audio C++ copyleft | Tinggi | Audit setiap library C/C++ bersama SBOM Rust (`cargo deny` + tracking manual folder `native/` di `THIRD_PARTY_NOTICES.md`). |
| Scope creep ("membangun seluruh Ableton sekaligus") | Tinggi | Kunci M0–M2 pada **headless/engine-first** (DAG, PDC, transport, disk, inline meters) sebelum membangun fitur Session/MIDI/plugin kompleks. |

---

## 11. Keputusan Terbuka (Perlu Konfirmasi Sebelum M0)

1. **Model Lisensi Produk:** Apakah DAW ini akan tetap **permisif / berpotensi komersial** (mempertahankan allow-list [deny.toml](../../deny.toml)), atau akan menjadi **open-source GPL** (yang membuka opsi `Rubber Band`, `Ableton Link`, dan library GPL lainnya)?
2. **Distro, Compositor & Hardware Uji Utama:** Distro Linux, versi kernel, desktop/compositor (mis. Hyprland/Wayland vs X11), dan audio interface fisik apa yang menjadi referensi benchmark M0–M1?
3. **Prioritas Workflow Awal:** Setelah fondasi engine (M1–M2), apakah UI pertama memprioritaskan **Arrangement View** atau **Session View**?
4. **Cakupan C++ Awal di M0:** Apakah C++20 mulai digunakan sejak M0 hanya untuk boundary FFI + `signalsmith-stretch`, atau juga untuk kernel DSP built-in (`Highway`/`xsimd`) dan host shim VST3?
5. **Nama Produk & Struktur Repo:** Tetap berada sebagai aplikasi tambahan (`apps/daw-desktop`) di dalam monorepo `minimeters-craft`, atau nantinya dipisah ke repository terpisah setelah M1 stabil?

---

## 12. Referensi Terkait

- [PRD.md](PRD.md) — PRD existing untuk MiniMeters Craft standalone audio meter
- [AUDIO_ENGINE.md](AUDIO_ENGINE.md) — Arsitektur audio capture & SPSC existing
- [DSP_ENGINE.md](DSP_ENGINE.md) — Kontrak analisis FFT/STFT & metering existing
- [RENDER_ENGINE.md](RENDER_ENGINE.md) — Arsitektur renderer `wgpu` + WGSL existing
- [ROOT_DIR.md](ROOT_DIR.md) — Layout workspace existing
- [MINIMETERS_TECHNICAL_ANALYSIS.md](../research/MINIMETERS_TECHNICAL_ANALYSIS.md) — Disiplin analisis publik
- [LICENSE_AUDIT.md](../dependencies/LICENSE_AUDIT.md) & [deny.toml](../../deny.toml) — Policy lisensi & gate CI
- Referensi publik eksternal:
  - Ableton Live multi-core & Delay Compensation docs: https://www.ableton.com/en/help/
  - VST3 SDK (MIT sejak v3.8, Okt 2025): https://github.com/steinbergmedia/vst3sdk
  - CLAP & `clack-host`: https://github.com/prokopyl/clack
  - LV2 `lilv` & `livi`: https://gitlab.com/lv2/lilv ; https://docs.rs/livi/
  - `signalsmith-stretch` (MIT): https://github.com/Signalsmith-Audio/signalsmith-stretch
  - `Google Highway` (Apache-2.0/BSD-3): https://github.com/google/highway
  - `pipewire-rs` (MIT): https://crates.io/crates/pipewire
