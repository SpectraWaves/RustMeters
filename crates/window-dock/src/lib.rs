//! Reserve a monitor edge using Windows shell appbar services or Hyprland IPC + layer-shell.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Center,
    FullWidth,
}

#[cfg(windows)]
mod native {
    use super::Anchor;
    use std::{
        mem::size_of,
        time::{Duration, Instant},
    };
    use windows_sys::Win32::{
        Foundation::HWND,
        Graphics::Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
        },
        UI::{Shell::*, WindowsAndMessaging::*},
    };
    use winit::{
        raw_window_handle::{HasWindowHandle, RawWindowHandle},
        window::Window,
    };

    #[derive(Default)]
    pub struct Dock {
        hwnd: Option<HWND>,
        last: Option<([i32; 4], bool, u32)>,
        rect: Option<[i32; 4]>,
        check: Option<Instant>,
        paused: bool,
    }
    impl Dock {
        pub fn set_paused(&mut self, paused: bool) {
            self.paused = paused;
        }
        pub fn ensure_floating(&mut self, _keep_pinned: bool) -> Result<bool, String> {
            Ok(false)
        }
        pub fn release(&mut self) {
            if let Some(hwnd) = self.hwnd.take() {
                let mut data = APPBARDATA {
                    cbSize: size_of::<APPBARDATA>() as u32,
                    hWnd: hwnd,
                    ..Default::default()
                };
                // SAFETY: the window is alive and data has the documented size.
                unsafe {
                    SHAppBarMessage(ABM_REMOVE, &mut data);
                }
            }
            self.last = None;
            self.rect = None;
            self.check = None;
            self.paused = false;
        }
        pub fn release_keep_floating(&mut self, _keep_pinned: bool) {
            self.release();
        }
        pub fn release_restore(&mut self) {
            self.release();
        }
        pub fn reposition_floating(
            &mut self,
            _anchor: Anchor,
            _width_px: u32,
            _height_px: u32,
            _keep_pinned: bool,
        ) -> Result<bool, String> {
            Ok(false)
        }
        pub fn move_to_monitor(
            &mut self,
            _monitor_name: Option<&str>,
            _width_px: u32,
            _height_px: u32,
            _keep_pinned: bool,
        ) -> Result<bool, String> {
            Ok(false)
        }
        #[allow(clippy::too_many_arguments)]
        pub fn sync(
            &mut self,
            window: &Window,
            enabled: bool,
            bottom: bool,
            height: u32,
            visible: u32,
            _target_monitor: Option<&str>,
            _move_seq: u64,
        ) -> Result<(), String> {
            if !enabled {
                self.release();
                return Ok(());
            }
            if self.paused {
                return Ok(());
            }
            let RawWindowHandle::Win32(handle) =
                window.window_handle().map_err(|e| e.to_string())?.as_raw()
            else {
                return Ok(());
            };
            let hwnd = handle.hwnd.get() as HWND;
            if self.hwnd.is_some_and(|old| old != hwnd) {
                self.release();
            }
            let mut data = APPBARDATA {
                cbSize: size_of::<APPBARDATA>() as u32,
                hWnd: hwnd,
                uEdge: if bottom { ABE_BOTTOM } else { ABE_TOP },
                ..Default::default()
            };
            // SAFETY: all structs are initialized to their API sizes, the HWND
            // comes from a live winit Window, and calls run on its UI thread.
            unsafe {
                if self.hwnd.is_none() {
                    data.uCallbackMessage =
                        RegisterWindowMessageW(windows_sys::w!("RustMeters.AppBar"));
                    if SHAppBarMessage(ABM_NEW, &mut data) == 0 {
                        return Err("Windows could not reserve screen space".into());
                    }
                    self.hwnd = Some(hwnd);
                }
                let mut monitor = MONITORINFO {
                    cbSize: size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(
                    MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST),
                    &mut monitor,
                ) == 0
                {
                    self.release();
                    return Err("Cannot read dock monitor".into());
                }
                let m = monitor.rcMonitor;
                let height = height.clamp(24, ((m.bottom - m.top) / 2).max(24) as u32);
                let visible_height = visible.clamp(height, (m.bottom - m.top).max(24) as u32);
                let key = ([m.left, m.top, m.right, m.bottom], bottom, height);
                let actual = window.outer_position().ok();
                let size = window.inner_size();
                let desired_y = self.rect.map(|r| {
                    if bottom {
                        r[3] - visible_height as i32
                    } else {
                        r[1]
                    }
                });
                let pos_ok = self.rect.zip(desired_y).is_some_and(|(r, dy)| {
                    actual.is_some_and(|p| p.x == r[0] && p.y == dy)
                        && size.width == (r[2] - r[0]) as u32
                        && size.height == visible_height
                });
                if self.last == Some(key)
                    && pos_ok
                    && self
                        .check
                        .is_some_and(|t| t.elapsed() < Duration::from_secs(1))
                {
                    return Ok(());
                }
                self.check = Some(Instant::now());
                data.rc = m;
                SHAppBarMessage(ABM_QUERYPOS, &mut data);
                if bottom {
                    data.rc.top = data.rc.bottom - height as i32;
                } else {
                    data.rc.bottom = data.rc.top + height as i32;
                }
                // Do not broadcast a new work area on every repaint.
                let current = self.last;
                let target = data.rc;
                let changed = current != Some(key)
                    || self.rect != Some([target.left, target.top, target.right, target.bottom]);
                if changed {
                    SHAppBarMessage(ABM_SETPOS, &mut data);
                    self.last = Some(key);
                    let r = data.rc;
                    self.rect = Some([r.left, r.top, r.right, r.bottom]);
                }
                let r = if changed { data.rc } else { target };
                // Settings may extend below the reserved strip without shrinking the DAW.
                let y = if bottom {
                    r.bottom - visible_height as i32
                } else {
                    r.top
                };
                if actual.is_none_or(|p| p.x != r.left || p.y != y)
                    || size.width != (r.right - r.left) as u32
                    || size.height != visible_height
                {
                    SetWindowPos(
                        hwnd,
                        std::ptr::null_mut(),
                        r.left,
                        y,
                        r.right - r.left,
                        visible_height as i32,
                        SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                    SHAppBarMessage(ABM_WINDOWPOSCHANGED, &mut data);
                }
            }
            Ok(())
        }
    }
    impl Drop for Dock {
        fn drop(&mut self) {
            self.release();
        }
    }
}
#[cfg(windows)]
pub use native::Dock;

#[cfg(not(any(windows, target_os = "linux")))]
#[derive(Default)]
pub struct Dock;
#[cfg(not(any(windows, target_os = "linux")))]
impl Dock {
    pub fn set_paused(&mut self, _: bool) {}
    pub fn ensure_floating(&mut self, _: bool) -> Result<bool, String> {
        Ok(false)
    }
    pub fn release(&mut self) {}
    pub fn release_keep_floating(&mut self, _: bool) {}
    pub fn release_restore(&mut self) {}
    pub fn reposition_floating(
        &mut self,
        _: Anchor,
        _: u32,
        _: u32,
        _: bool,
    ) -> Result<bool, String> {
        Ok(false)
    }
    pub fn move_to_monitor(
        &mut self,
        _: Option<&str>,
        _: u32,
        _: u32,
        _: bool,
    ) -> Result<bool, String> {
        Ok(false)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn sync(
        &mut self,
        _: &winit::window::Window,
        enabled: bool,
        _: bool,
        _: u32,
        _: u32,
        _: Option<&str>,
        _: u64,
    ) -> Result<(), String> {
        if enabled {
            Err("Screen reservation is currently supported on Windows".into())
        } else {
            Ok(())
        }
    }
}

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::Dock;
