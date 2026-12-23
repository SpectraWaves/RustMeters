use serde::{Deserialize, Serialize};

/// DPI scaling strategy across displays from 800x600 up to 4K/8K monitors & TVs.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DpiMode {
    /// Follows OS Per-Monitor DPI v2 and applies smart readability bounds for
    /// unscaled 4K/8K displays and very compact 800x600 monitors.
    #[default]
    Auto,
    /// Strictly 1:1 with the OS reported display scale factor.
    OsNative,
    /// Living-room / studio-wall TV readability (+35% scale, safely bounded).
    Tv,
    /// User-specified target effective DPI scale (`ui_scale`, 50%..400%).
    Custom,
}

impl DpiMode {
    pub const ALL: [Self; 4] = [Self::Auto, Self::OsNative, Self::Tv, Self::Custom];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::OsNative => "OS Native",
            Self::Tv => "TV / Large",
            Self::Custom => "Custom",
        }
    }
}

/// Standard monitor / laptop / TV resolution classes from SVGA 800x600 to 8K UHD.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayClass {
    /// 800x600, 1024x600, small utility screens.
    Compact,
    /// 1280x720, 1280x800, 1366x768 laptops & HD displays.
    Hd,
    /// 1440x900, 1600x900, 1680x1050 laptops & monitors.
    HdPlus,
    /// 1920x1080, 1920x1200 FHD laptops, monitors & TVs.
    Fhd,
    /// 2560x1440, 2560x1600, 3440x1440 QHD/2K & ultrawide monitors.
    Qhd,
    /// 3840x2160, 4096x2160 4K UHD monitors & TVs.
    Uhd4k,
    /// 5120x2880 (5K), 6016x3384 (6K) studio monitors.
    Retina5k6k,
    /// 7680x4320 8K UHD monitors & TVs.
    Uhd8k,
}

impl DisplayClass {
    pub fn classify(phys_width: u32, phys_height: u32) -> Self {
        let long = phys_width.max(phys_height);
        let short = phys_width.min(phys_height);
        if long >= 6800 || short >= 4000 {
            Self::Uhd8k
        } else if long >= 4800 || short >= 2700 {
            Self::Retina5k6k
        } else if long >= 3600 || short >= 2000 {
            Self::Uhd4k
        } else if long >= 2400 || short >= 1350 {
            Self::Qhd
        } else if long >= 1800 || short >= 1050 {
            Self::Fhd
        } else if long >= 1400 || short >= 860 {
            Self::HdPlus
        } else if long >= 1150 || short >= 680 {
            Self::Hd
        } else {
            Self::Compact
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Compact => "SVGA / Compact",
            Self::Hd => "HD / Laptop",
            Self::HdPlus => "HD+ Laptop",
            Self::Fhd => "1080p FHD",
            Self::Qhd => "1440p QHD",
            Self::Uhd4k => "4K UHD",
            Self::Retina5k6k => "5K / 6K",
            Self::Uhd8k => "8K UHD",
        }
    }
}

/// Physical monitor geometry & OS scale snapshot (platform-independent for testing).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorInfo {
    pub phys_width: u32,
    pub phys_height: u32,
    pub os_scale: f32,
    pub origin_x: i32,
    pub origin_y: i32,
}

impl Default for MonitorInfo {
    fn default() -> Self {
        Self {
            phys_width: 1920,
            phys_height: 1080,
            os_scale: 1.0,
            origin_x: 0,
            origin_y: 0,
        }
    }
}

impl MonitorInfo {
    pub const fn new(phys_width: u32, phys_height: u32, os_scale: f32) -> Self {
        Self {
            phys_width,
            phys_height,
            os_scale,
            origin_x: 0,
            origin_y: 0,
        }
    }

    /// Resolve effective DPI scale, egui zoom factor, and safe logical work area
    /// for any display from 800x600 through 8K (7680x4320).
    pub fn resolve(self, mode: DpiMode, custom_scale: f32) -> ResolvedDpi {
        let phys_w = self.phys_width.max(320);
        let phys_h = self.phys_height.max(240);
        let os_scale = if self.os_scale.is_finite() {
            self.os_scale.clamp(0.5, 6.0)
        } else {
            1.0
        };
        let class = DisplayClass::classify(phys_w, phys_h);

        let raw_effective = match mode {
            DpiMode::OsNative => os_scale,
            DpiMode::Auto => {
                // Honor OS DPI scaling; apply readability floor on unscaled 4K/5K/8K displays
                // so text is never microscopic when Windows leaves 4K/8K at 100% scale.
                let min_auto = match class {
                    DisplayClass::Uhd8k => 2.5,
                    DisplayClass::Retina5k6k => 2.0,
                    DisplayClass::Uhd4k => 1.5,
                    _ => 1.0,
                };
                // On very compact screens (e.g. 800x600 @ 125% OS scale = 640x480),
                // avoid crowding the UI below 760x540 logical space when possible.
                if class == DisplayClass::Compact {
                    os_scale.min(1.0)
                } else {
                    os_scale.max(min_auto)
                }
            }
            DpiMode::Tv => {
                let tv_floor = match class {
                    DisplayClass::Uhd8k => 4.0,
                    DisplayClass::Retina5k6k => 3.0,
                    DisplayClass::Uhd4k => 2.25,
                    DisplayClass::Qhd => 1.75,
                    DisplayClass::Fhd => 1.35,
                    _ => 1.0,
                };
                (os_scale * 1.35).max(tv_floor)
            }
            DpiMode::Custom => {
                if custom_scale.is_finite() {
                    custom_scale.clamp(0.5, 4.0)
                } else {
                    os_scale
                }
            }
        };

        // Safety cap so even at extreme DPI (or TV mode on small displays) we retain
        // a usable logical canvas (at least 560x420 in Auto/TV, 400x300 in Custom).
        let max_safe_w = (phys_w as f32 / 560.0).max(1.0);
        let max_safe_h = (phys_h as f32 / 420.0).max(1.0);
        let max_safe = max_safe_w.min(max_safe_h).clamp(1.0, 5.0);
        let max_custom = (phys_w as f32 / 400.0)
            .min(phys_h as f32 / 300.0)
            .clamp(1.0, 4.0);
        let effective_scale = match mode {
            DpiMode::Custom => raw_effective.clamp(0.5, max_custom),
            _ => raw_effective.clamp(0.75, max_safe),
        };
        let egui_zoom = (effective_scale / os_scale).clamp(0.35, 5.0);

        let logical_width = phys_w as f32 / effective_scale;
        let logical_height = phys_h as f32 / effective_scale;
        let taskbar_logical = (44.0_f32).min(logical_height * 0.12);
        let work_width = logical_width;
        let work_height = (logical_height - taskbar_logical).max(200.0);

        ResolvedDpi {
            class,
            phys_width: phys_w,
            phys_height: phys_h,
            origin_x: self.origin_x,
            origin_y: self.origin_y,
            os_scale,
            effective_scale,
            egui_zoom,
            logical_width,
            logical_height,
            work_width,
            work_height,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedDpi {
    pub class: DisplayClass,
    pub phys_width: u32,
    pub phys_height: u32,
    pub origin_x: i32,
    pub origin_y: i32,
    pub os_scale: f32,
    /// Total physical pixels per logical UI point (`os_scale * egui_zoom`).
    pub effective_scale: f32,
    /// Factor passed to `egui::Context::set_zoom_factor`.
    pub egui_zoom: f32,
    pub logical_width: f32,
    pub logical_height: f32,
    pub work_width: f32,
    pub work_height: f32,
}

impl Default for ResolvedDpi {
    fn default() -> Self {
        MonitorInfo::default().resolve(DpiMode::Auto, 1.0)
    }
}

impl ResolvedDpi {
    pub const MIN_BAR_W: u32 = 320;
    pub const MIN_BAR_H: u32 = 48;
    pub const MIN_STUDIO_W: u32 = 480;
    pub const MIN_STUDIO_H: u32 = 360;

    /// Convert logical UI points to physical surface pixels.
    pub fn to_physical(self, ui_w: u32, ui_h: u32, max_tex: u32) -> (u32, u32) {
        let cap = max_tex.max(1024);
        let pw = ((ui_w as f32 * self.effective_scale).round() as u32).clamp(1, cap);
        let ph = ((ui_h as f32 * self.effective_scale).round() as u32).clamp(1, cap);
        (pw, ph)
    }

    /// Convert physical surface pixels back to logical UI points.
    pub fn to_ui_points(self, phys_w: u32, phys_h: u32) -> (u32, u32) {
        let uw = ((phys_w as f32 / self.effective_scale).round() as u32).max(1);
        let uh = ((phys_h as f32 / self.effective_scale).round() as u32).max(1);
        (uw, uh)
    }

    pub fn taskbar_px(self) -> i32 {
        ((self.logical_height - self.work_height) * self.effective_scale).round() as i32
    }

    /// Full monitor width in logical UI points (100% of active monitor width).
    pub fn full_bar_width(self) -> u32 {
        (self.logical_width.round() as u32).clamp(1, 16384)
    }

    /// Convert full-width bar height into exact physical pixels, pinning width to
    /// the exact monitor `phys_width` so fractional DPIs (125%, 150%, 175%) never
    /// leave a 1-2px gap on the screen edge.
    pub fn full_width_bar_physical(self, ui_h: u32, max_tex: u32) -> (u32, u32) {
        let cap = max_tex.max(1024);
        let pw = self.phys_width.clamp(1, cap);
        let ph = ((ui_h as f32 * self.effective_scale).round() as u32)
            .clamp(1, self.phys_height.min(cap));
        (pw, ph)
    }

    /// Clamp a desired bar width to this monitor's work area. A desired width
    /// of `0` means "unset" (fresh/default settings) and resolves to the full
    /// monitor width, matching [`Self::recommended_bar_size`]. Any other value
    /// is the user's own resized width and is preserved (dynamic resize).
    fn clamp_bar_width(self, desired_w: u32) -> u32 {
        // Round (not floor) so a full-width bar is exactly `full_bar_width()`
        // even when the logical width is fractional (e.g. 800px @ 135%).
        let cap_w = (self.work_width.round() as u32).max(Self::MIN_BAR_W);
        let min_w = Self::MIN_BAR_W.min(cap_w);
        let wanted_w = if desired_w == 0 {
            self.full_bar_width()
        } else {
            desired_w
        };
        wanted_w.clamp(min_w, cap_w)
    }

    /// Recommended frameless meter bar size in logical UI points for this display.
    /// This is only the *default* size (first run, Factory Defaults, and the
    /// explicit Auto-Fit/FitMonitor actions): full monitor width. It is not a
    /// lock — free-form window resizing stores its own width/height and
    /// [`Self::fit_compact_bar`] preserves them.
    pub fn recommended_bar_size(self) -> (u32, u32) {
        let target_h = match self.class {
            DisplayClass::Compact => 96,
            DisplayClass::Hd => 118,
            DisplayClass::HdPlus => 128,
            DisplayClass::Fhd => 136,
            DisplayClass::Qhd => 144,
            DisplayClass::Uhd4k => 144,
            DisplayClass::Retina5k6k => 148,
            DisplayClass::Uhd8k => 152,
        };
        self.fit_compact_bar(self.full_bar_width(), target_h)
    }

    /// Clamp the compact bar to the work area while preserving the user's
    /// freely resized width/height (`desired_w == 0` means unset → full width).
    pub fn fit_compact_bar(self, desired_w: u32, desired_h: u32) -> (u32, u32) {
        let cap_h = (self.work_height.floor() as u32).max(Self::MIN_BAR_H);
        let min_h = Self::MIN_BAR_H.min(cap_h);
        (
            self.clamp_bar_width(desired_w),
            desired_h.clamp(min_h, cap_h),
        )
    }

    /// Compute expanded window size `(win_w, win_h)` when Settings drawer is open,
    /// preserving the user's resized width while never exceeding vertical work area.
    pub fn fit_expanded_drawer(self, desired_w: u32, strip_h: u32) -> (u32, u32) {
        let cap_h = (self.work_height - 8.0).floor().max(160.0) as u32;
        let top_h = strip_h.min((cap_h / 3).max(Self::MIN_BAR_H.min(cap_h)));
        let drawer_h: u32 = if cap_h < 470 {
            cap_h.saturating_sub(top_h)
        } else {
            365
        };
        let target_h = (top_h + drawer_h).clamp(cap_h.min(260), cap_h);
        (self.clamp_bar_width(desired_w), target_h)
    }

    /// Clamp Studio window size to fit inside this monitor (even 800x600).
    pub fn fit_studio_window(self, desired_w: u32, desired_h: u32) -> (u32, u32) {
        let cap_w = (self.work_width - 12.0).floor().max(240.0) as u32;
        let cap_h = (self.work_height - 12.0).floor().max(200.0) as u32;
        let min_w = Self::MIN_STUDIO_W.min(cap_w);
        let min_h = Self::MIN_STUDIO_H.min(cap_h);
        (desired_w.clamp(min_w, cap_w), desired_h.clamp(min_h, cap_h))
    }

    /// Human-readable status summary shown in Settings -> Display & DPI.
    pub fn summary(self) -> String {
        format!(
            "{}x{} ({}) · OS {:.0}% · UI {:.0}%",
            self.phys_width,
            self.phys_height,
            self.class.label(),
            self.os_scale * 100.0,
            self.effective_scale * 100.0,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_all_resolutions_from_800x600_to_8k_cleanly() {
        let cases = [
            // (w, h, os_scale, expected_class)
            (800, 600, 1.0, DisplayClass::Compact),
            (800, 600, 1.25, DisplayClass::Compact),
            (1024, 600, 1.0, DisplayClass::Compact),
            (1280, 720, 1.0, DisplayClass::Hd),
            (1280, 720, 1.25, DisplayClass::Hd),
            (1366, 768, 1.0, DisplayClass::Hd),
            (1440, 900, 1.0, DisplayClass::HdPlus),
            (1600, 900, 1.0, DisplayClass::HdPlus),
            (1920, 1080, 1.0, DisplayClass::Fhd),
            (1920, 1080, 1.25, DisplayClass::Fhd),
            (1920, 1080, 1.5, DisplayClass::Fhd),
            (2560, 1440, 1.0, DisplayClass::Qhd),
            (2560, 1440, 1.25, DisplayClass::Qhd),
            (3840, 2160, 1.0, DisplayClass::Uhd4k),
            (3840, 2160, 1.5, DisplayClass::Uhd4k),
            (3840, 2160, 2.0, DisplayClass::Uhd4k),
            (5120, 2880, 2.0, DisplayClass::Retina5k6k),
            (7680, 4320, 1.0, DisplayClass::Uhd8k),
            (7680, 4320, 3.0, DisplayClass::Uhd8k),
            (7680, 4320, 4.0, DisplayClass::Uhd8k),
        ];

        for (w, h, os_scale, expected) in cases {
            let mon = MonitorInfo::new(w, h, os_scale);
            for mode in DpiMode::ALL {
                let d = mon.resolve(mode, 2.0);
                assert_eq!(d.class, expected, "case {w}x{h}@{os_scale}");
                assert!(d.effective_scale >= 0.5 && d.effective_scale <= 5.0);
                assert!(d.egui_zoom > 0.3 && d.egui_zoom <= 5.0);

                // The recommended (default) bar spans exact full monitor width and fits height.
                let (bw, bh) = d.recommended_bar_size();
                let (pbw, pbh) = d.full_width_bar_physical(bh, 16384);
                assert_eq!(pbw, w, "bar width {pbw} must match monitor width {w}");
                assert!(pbh <= h, "bar height {pbh} exceeds {h} in {mode:?}");
                assert_eq!(bw, d.full_bar_width());

                // Expanded drawer at the default width also spans the full monitor and fits height.
                let (ew, eh) = d.fit_expanded_drawer(bw, bh);
                let (pew, peh) = d.full_width_bar_physical(eh, 16384);
                assert_eq!(pew, w, "drawer width {pew} must match monitor width {w}");
                assert!(peh <= h, "drawer height {peh} exceeds {h} in {mode:?}");
                assert_eq!(ew, d.full_bar_width());

                // Studio mode always fits inside monitor physical bounds.
                let (sw, sh) = d.fit_studio_window(1280, 720);
                let (psw, psh) = d.to_physical(sw, sh, 16384);
                assert!(
                    psw <= w && psh <= h,
                    "studio {psw}x{psh} exceeds {w}x{h} in {mode:?}"
                );
            }
        }
    }

    #[test]
    fn unscaled_4k_and_8k_get_readability_floor_without_double_scaling() {
        let uhd4k_unscaled = MonitorInfo::new(3840, 2160, 1.0).resolve(DpiMode::Auto, 1.0);
        assert_eq!(uhd4k_unscaled.effective_scale, 1.5);
        assert_eq!(uhd4k_unscaled.egui_zoom, 1.5);

        let uhd4k_os200 = MonitorInfo::new(3840, 2160, 2.0).resolve(DpiMode::Auto, 1.0);
        assert_eq!(uhd4k_os200.effective_scale, 2.0);
        assert_eq!(uhd4k_os200.egui_zoom, 1.0);

        let uhd8k_unscaled = MonitorInfo::new(7680, 4320, 1.0).resolve(DpiMode::Auto, 1.0);
        assert_eq!(uhd8k_unscaled.effective_scale, 2.5);

        let uhd8k_tv = MonitorInfo::new(7680, 4320, 2.0).resolve(DpiMode::Tv, 1.0);
        assert_eq!(uhd8k_tv.effective_scale, 4.0);
    }

    #[test]
    fn bar_resize_is_dynamic_not_locked_to_full_width_or_height() {
        let d = MonitorInfo::new(1920, 1080, 1.0).resolve(DpiMode::Auto, 1.0);

        // A user-resized compact bar keeps its own width and height.
        assert_eq!(d.fit_compact_bar(800, 200), (800, 200));
        assert_eq!(d.fit_expanded_drawer(800, 200).0, 800);

        // Unset width (0, fresh defaults) still defaults to the full monitor width.
        assert_eq!(d.fit_compact_bar(0, 136).0, d.full_bar_width());
        assert_eq!(d.fit_expanded_drawer(0, 136).0, d.full_bar_width());

        // Sizes are only clamped to the work area / minimums, never snapped
        // back to full width or a fixed fraction of the screen height.
        assert_eq!(
            d.fit_compact_bar(99_999, 99_999),
            (d.work_width as u32, d.work_height as u32)
        );
        assert_eq!(
            d.fit_compact_bar(10, 10),
            (ResolvedDpi::MIN_BAR_W, ResolvedDpi::MIN_BAR_H)
        );

        // On a small monitor a full-width bar is clamped to that work area.
        let small = MonitorInfo::new(800, 600, 1.0).resolve(DpiMode::Auto, 1.0);
        assert_eq!(small.fit_compact_bar(800, 200), (800, 200));
        assert_eq!(small.fit_compact_bar(1920, 200).0, small.work_width as u32);
    }
}
