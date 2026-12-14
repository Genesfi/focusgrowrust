use anyhow::Result;
use focusgrow_core::{
    AmbientMode, AppConfig, DailyStats,
    FocusTimer, GuardState,
    NeutralOverstayTracker, PersistedSession, PipStyle, PrayerManager, SessionPhase,
};
use focusgrow_gfx::{
    decode_image_bytes, upload_frame_bitmap,
    DCompSurface,
};
use std::collections::HashMap;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    HINSTANCE, HWND, LPARAM, LRESULT,
    POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateBitmap, CreateCompatibleDC, CreateDIBSection, CreateRoundRectRgn, DeleteDC,
    DeleteObject, ScreenToClient, SetWindowRgn, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, RGN_OR,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, CreateWindowExW, DefWindowProcW, DestroyWindow,
    DispatchMessageW, GetClientRect, GetMessageW,
    GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, IsIconic, IsWindowVisible, KillTimer, LoadCursorW, LoadImageW, PostMessageW, PostQuitMessage,
    RegisterClassExW, SendMessageW, SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, TranslateMessage, CREATESTRUCTW, GWLP_USERDATA, GWL_EXSTYLE,
    HICON, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTLEFT, HTNOWHERE, HTRIGHT,
    HTTOP, HTTOPLEFT, HTTOPRIGHT, HWND_NOTOPMOST, HWND_TOP, HWND_TOPMOST, ICONINFO, ICON_BIG,
    ICON_SMALL, IDC_ARROW, IMAGE_ICON, LR_DEFAULTSIZE, MINMAXINFO, MSG, PBT_APMRESUMEAUTOMATIC,
    PBT_APMRESUMESUSPEND, SC_MOVE, SM_CXSCREEN, SM_CXVIRTUALSCREEN, SM_CYSCREEN,
    SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SWP_FRAMECHANGED, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_RESTORE, SW_SHOW,
    WA_INACTIVE, WM_ACTIVATE, WM_CHAR, WM_CLOSE, WM_CREATE, WM_DESTROY, WM_DPICHANGED,
    WM_ENDSESSION, WM_ERASEBKGND, WM_EXITSIZEMOVE, WM_GETMINMAXINFO, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST, WM_PAINT, WM_POWERBROADCAST, WM_QUERYENDSESSION,
    WM_SETICON, WM_SIZE, WM_SYSCOMMAND, WM_TIMER, WM_WINDOWPOSCHANGED, WNDCLASSEXW,
    WS_EX_APPWINDOW, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::app_guard::{
    ForegroundHook, WM_FOREGROUND_APP,
};
use crate::health_hud::HealthHudWindow;
use crate::http_bridge::{HttpBridgeServer, WM_BRIDGE_EVENT};
use crate::overlay::{OverlayWindow, WM_OVERLAY_EVENT};
use crate::peeking_vinyl::{PeekingVinylWindow, WM_VINYL_COMMAND};
use crate::qr::{detect_lan_ipv4, encode_qr_v3_m};
use crate::smtc::SystemMediaBridge;
use crate::tray::{
    TrayIcon, IDM_TRAY_EXIT, IDM_TRAY_PAUSE, IDM_TRAY_RESTORE, IDM_TRAY_STOP,
    IDM_TRAY_TOGGLE_PIP, WM_TRAYICON,
};
use crate::ui::{
    blocked_apps_capacity, compute_layout, AppFilter, AppSort, ControlId, GuardTab, RectF, SettingsTab,
    StatsPeriod,
};
use crate::updater::{AppUpdater, WM_APP_UPDATE};
use crate::ytmpx::{
    MediaCommand, PlaybackState, YtmpxBridge,
    WM_YTMPX_EVENT,
};
use super::platform::local_date_and_hour;
use super::state::{AppState, AudioSlot, PrayerResumeAction};
use super::{
    APP_ICON_PNG, TIMER_DEFERRED_INIT_ID, TIMER_GIF_ID, TIMER_IDLE_HEARTBEAT_ID, TIMER_SEC_ID,
    TIMER_VINYL_ID, WM_GIF_LOADED, WM_PRAYER_LOC_EVENT,
};

impl AppState {
    pub(super) fn sync_sec_timer(&mut self) {
        let prayer_approaching = self.config.prayer_enabled
            && self.config.prayer_break_enabled
            && self.prayer_break_remaining == 0
            && (1..=10).contains(&self.next_prayer_secs);

        let should_run = self.timer.is_running()
            || self.block_countdown.is_some()
            || self.prayer_break_remaining > 0
            || prayer_approaching;
        if should_run == self.sec_timer_active {
            return;
        }
        unsafe {
            if should_run {
                SetTimer(Some(self.hwnd), TIMER_SEC_ID, 250, None);
            } else {
                let _ = KillTimer(Some(self.hwnd), TIMER_SEC_ID);
            }
        }
        self.sec_timer_active = should_run;
    }

    pub(super) fn assert_pip_topmost_above_overlay(&self) {
        if self.config.pip_mode && !self.hwnd.0.is_null() {
            unsafe {
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }

    pub(super) fn save_resized_bounds(&mut self, update_size: bool) {
        if unsafe { IsIconic(self.hwnd).as_bool() } {
            return;
        }
        let mut rc = RECT::default();
        if unsafe { GetWindowRect(self.hwnd, &mut rc) }.is_err() {
            return;
        }
        if rc.left <= -10_000 || rc.top <= -10_000 {
            return;
        }
        let scale = self.dpi_scale();
        let x = (rc.left as f32 / scale).round() as i32;
        let y = (rc.top as f32 / scale).round() as i32;
        let w = ((rc.right - rc.left) as f32 / scale).round() as i32;
        let h = ((rc.bottom - rc.top) as f32 / scale).round() as i32;
        if w <= 0 || h <= 0 {
            return;
        }
        if self.config.pip_mode {
            self.config.pip_x = Some(x);
            self.config.pip_y = Some(y);
            if update_size {
                if self.config.pip_style == PipStyle::Capsule {
                    self.config.pip_capsule_width = w.clamp(195, 520);
                    self.config.pip_capsule_height = h.max(68);
                } else {
                    self.config.pip_width = w.max(150);
                    self.config.pip_height = h.max(210);
                }
            }
        } else if !self.is_maximized {
            self.normal_rect_dip = (x, y, w, h);
            if update_size {
                self.config.dashboard_width = w;
                self.config.dashboard_height = h;
            }
        }
        self.config.sanitize();
        let _ = self.config.save();
    }

    pub(super) fn sync_gif_timer(&mut self) {
        let visible =
            unsafe { IsWindowVisible(self.hwnd).as_bool() && !IsIconic(self.hwnd).as_bool() };
        let desired_delay = if visible && self.config.ambient_mode == AmbientMode::Custom {
            self.gpu_anim
                .as_ref()
                .filter(|a| a.is_animated())
                .map(|a| a.frames[self.frame_idx % a.frames.len()].delay_ms.clamp(16, 5000))
        } else {
            None
        };
        if desired_delay == self.gif_timer_delay_ms {
            return;
        }
        unsafe {
            match desired_delay {
                Some(delay) => {
                    SetTimer(Some(self.hwnd), TIMER_GIF_ID, delay, None);
                }
                None => {
                    let _ = KillTimer(Some(self.hwnd), TIMER_GIF_ID);
                }
            }
        }
        self.gif_timer_delay_ms = desired_delay;
    }

    pub(super) fn sync_vinyl_overlay(&mut self) {
        let enabled = self.config.pip_peeking_vinyl_enabled && self.config.pip_mode && self.config.pip_style == PipStyle::Card;
        let has_track = self.track.is_some();
        let is_playing = self.playback == PlaybackState::Playing;
        let accent = self.effective_accent().to_string();
        if let Some(ref mut vinyl) = self.peeking_vinyl {
            vinyl.update_settings(
                enabled,
                has_track,
                is_playing,
                self.config.pip_peeking_vinyl_side,
                self.config.vinyl_size_px,
                self.config.vinyl_speed_sec,
                self.config.show_vinyl_spindle,
                &accent,
            );
        }
        self.sync_vinyl_timer();
    }

    pub(super) fn sync_vinyl_timer(&mut self) {
        let peeking_busy = self
            .peeking_vinyl
            .as_ref()
            .is_some_and(|v| v.is_animating());
        let main_visible =
            unsafe { IsWindowVisible(self.hwnd).as_bool() && !IsIconic(self.hwnd).as_bool() };
        let main_busy = main_visible
            && (self.in_card_vinyl_animating()
                || (self.config.ambient_mode == AmbientMode::Default && self.timer.is_running())
                || self.wave_or_hourglass_animating()
                || self.marquee_animating()
                || self.icon_spin_animating());
        let active = peeking_busy || main_busy;
        if active == self.vinyl_timer_active {
            return;
        }
        unsafe {
            if active {
                SetTimer(Some(self.hwnd), TIMER_VINYL_ID, 33, None);
            } else {
                let _ = KillTimer(Some(self.hwnd), TIMER_VINYL_ID);
            }
        }
        self.vinyl_timer_active = active;
    }

    pub(super) fn toggle_pip(&mut self) {
        self.last_pip_toggle = Instant::now();
        let mut rc = RECT::default();
        unsafe {
            let _ = GetWindowRect(self.hwnd, &mut rc);
        }
        let scale = self.dpi_scale();

        if !self.config.pip_mode {
            self.normal_rect_dip = (
                (rc.left as f32 / scale).round() as i32,
                (rc.top as f32 / scale).round() as i32,
                ((rc.right - rc.left) as f32 / scale).round() as i32,
                ((rc.bottom - rc.top) as f32 / scale).round() as i32,
            );
            self.config.pip_mode = true;
            self.is_maximized = false;
            self.show_pip_gif_drawer = false;

            let target_w = if self.config.pip_style == PipStyle::Capsule {
                self.dip_to_px(self.config.pip_capsule_width.clamp(195, 520))
            } else {
                self.dip_to_px(self.config.pip_width.max(150))
            };
            let target_h = if self.config.pip_style == PipStyle::Capsule {
                let cap_h = if self.track.is_some() { 68 } else { 42 };
                self.dip_to_px(cap_h)
            } else {
                self.dip_to_px(self.config.pip_height.max(210))
            };
            let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
            let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
            let (target_x, target_y) = clamp_window_pos_to_virtual_screen(
                self.config
                    .pip_x
                    .map(|x| self.dip_to_px(x))
                    .unwrap_or_else(|| (screen_w - target_w - 36).max(0)),
                self.config
                    .pip_y
                    .map(|y| self.dip_to_px(y))
                    .unwrap_or_else(|| (screen_h - target_h - 72).max(0)),
                target_w,
                target_h,
            );

            unsafe {
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    target_x,
                    target_y,
                    target_w,
                    target_h,
                    SWP_NOACTIVATE,
                );
            }
            self.apply_window_chrome();
        } else {
            self.config.pip_x = Some((rc.left as f32 / scale).round() as i32);
            self.config.pip_y = Some((rc.top as f32 / scale).round() as i32);
            if self.config.pip_style == PipStyle::Card {
                self.config.pip_width = (((rc.right - rc.left) as f32 / scale).round() as i32).max(150);
                self.config.pip_height = (((rc.bottom - rc.top) as f32 / scale).round() as i32).max(210);
            } else {
                self.config.pip_capsule_width = (((rc.right - rc.left) as f32 / scale).round() as i32).clamp(195, 520);
                self.config.pip_capsule_height = (((rc.bottom - rc.top) as f32 / scale).round() as i32).max(68);
            }
            self.config.pip_mode = false;
            self.show_pip_gif_drawer = false;

            let (nx, ny, nw, nh) = self.normal_rect_dip;
            self.apply_window_chrome();
            unsafe {
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_NOTOPMOST),
                    self.dip_to_px(nx),
                    self.dip_to_px(ny),
                    self.dip_to_px(nw),
                    self.dip_to_px(nh),
                    SWP_NOACTIVATE,
                );
            }
            self.refresh_running_apps();
        }

        let _ = self.config.save();
        self.sync_vinyl_overlay();
        self.request_redraw();
    }

    pub(super) fn toggle_pip_style(&mut self) {
        if !self.config.pip_mode {
            return;
        }
        self.config.pip_style = match self.config.pip_style {
            PipStyle::Card => PipStyle::Capsule,
            PipStyle::Capsule => PipStyle::Card,
        };
        let _ = self.config.save();
        self.apply_pip_geometry();
        self.sync_vinyl_overlay();
        self.request_redraw();
    }

    pub(super) fn apply_pip_geometry(&mut self) {
        if !self.config.pip_mode {
            return;
        }
        let target_w = if self.config.pip_style == PipStyle::Capsule {
            self.dip_to_px(self.config.pip_capsule_width.clamp(195, 520))
        } else {
            self.dip_to_px(self.config.pip_width.max(150))
        };
        let target_h = if self.config.pip_style == PipStyle::Capsule {
            let cap_h = if self.track.is_some() { 68 } else { 42 };
            self.dip_to_px(cap_h)
        } else {
            self.dip_to_px(self.config.pip_height.max(210))
        };
        let mut rc = RECT::default();
        unsafe {
            let _ = GetWindowRect(self.hwnd, &mut rc);
        }
        let (clamped_x, clamped_y) =
            clamp_window_pos_to_virtual_screen(rc.left, rc.top, target_w, target_h);
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                clamped_x,
                clamped_y,
                target_w,
                target_h,
                SWP_NOACTIVATE,
            );
        }
        let _ = self.surface.resize(target_w as u32, target_h as u32, self.surface.dpi);
        self.sync_capsule_region();
    }

    pub(super) fn sync_capsule_region(&self) {
        if !self.config.pip_mode || self.config.pip_style != PipStyle::Capsule {
            unsafe {
                let _ = SetWindowRgn(self.hwnd, None, true);
            }
            return;
        }
        let (w_dip, h_dip) = self.surface.dip_size();
        let scale = self.surface.dpi / 96.0;
        let pad_px = (2.0 * scale).round() as i32;
        let cap_w_px = ((w_dip - 4.0) * scale).round() as i32;
        let cap_h_px = (38.0 * scale).round() as i32;
        let radius_px = cap_h_px.max(1);

        unsafe {
            let cap_rgn = CreateRoundRectRgn(
                pad_px,
                pad_px,
                pad_px + cap_w_px,
                pad_px + cap_h_px,
                radius_px,
                radius_px,
            );
            if self.track.is_some() && h_dip >= 60.0 {
                let under_w_dip = if (w_dip - 4.0) < 235.0 {
                    124.0f32.min(w_dip - 10.0).max(60.0)
                } else {
                    136.0f32.min(w_dip - 16.0).max(60.0)
                };
                let under_w_px = (under_w_dip * scale).round() as i32;
                let under_x_px = pad_px + (cap_w_px - under_w_px) / 2;
                let under_y_px = pad_px + cap_h_px + (3.0 * scale).round() as i32;
                let under_h_px = (24.0 * scale).round() as i32;
                let under_rad = under_h_px.max(1);

                let under_rgn = CreateRoundRectRgn(
                    under_x_px,
                    under_y_px,
                    under_x_px + under_w_px,
                    under_y_px + under_h_px,
                    under_rad,
                    under_rad,
                );
                let combined = CreateRoundRectRgn(0, 0, 0, 0, 0, 0);
                CombineRgn(Some(combined), Some(cap_rgn), Some(under_rgn), RGN_OR);
                let _ = DeleteObject(cap_rgn.into());
                let _ = DeleteObject(under_rgn.into());
                let _ = SetWindowRgn(self.hwnd, Some(combined), true);
            } else {
                let _ = SetWindowRgn(self.hwnd, Some(cap_rgn), true);
            }
        }
    }

    pub(super) fn apply_window_chrome(&self) {
        unsafe {
            let mut ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) as u32;
            if self.config.pip_mode && self.config.hide_taskbar_in_pip {
                ex |= WS_EX_TOOLWINDOW.0;
                ex &= !WS_EX_APPWINDOW.0;
            } else {
                ex |= WS_EX_APPWINDOW.0;
                ex &= !WS_EX_TOOLWINDOW.0;
            }
            if self.config.pip_mode {
                ex |= WS_EX_TOPMOST.0;
            } else {
                ex &= !WS_EX_TOPMOST.0;
            }
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, ex as isize);
            let _ = SetWindowPos(
                self.hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED | SWP_NOACTIVATE,
            );
        }
    }
}

fn clamp_window_pos_to_virtual_screen(x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1);
        let max_x = (vx + vw - w).max(vx);
        let max_y = (vy + vh - h).max(vy);
        (x.clamp(vx, max_x), y.clamp(vy, max_y))
    }
}

fn create_hicon_from_png(png_bytes: &[u8]) -> Option<HICON> {
    let anim = decode_image_bytes(png_bytes).ok()?;
    let frame = anim.frames.first()?;
    let w = frame.width as i32;
    let h = frame.height as i32;
    if w <= 0 || h <= 0 || frame.pixels_pbgra.len() < (w * h * 4) as usize {
        return None;
    }
    unsafe {
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down BGRA
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let hdc = CreateCompatibleDC(None);
        let hbm_color = CreateDIBSection(Some(hdc), &bi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        let _ = DeleteDC(hdc);
        if !bits.is_null() {
            let dst = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
            dst.copy_from_slice(&frame.pixels_pbgra[..(w * h * 4) as usize]);
        }
        let mask_len = (((w + 15) / 16) * 2 * h) as usize;
        let mask_bits = vec![0u8; mask_len];
        let hbm_mask = CreateBitmap(w, h, 1, 1, Some(mask_bits.as_ptr() as *const _));
        let info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };
        let icon = CreateIconIndirect(&info).ok();
        let _ = DeleteObject(hbm_color.into());
        if !hbm_mask.0.is_null() {
            let _ = DeleteObject(hbm_mask.into());
        }
        icon
    }
}

pub(crate) fn run_app() -> Result<()> {
    let mut config = AppConfig::load();
    let hinstance: HINSTANCE = unsafe { GetModuleHandleW(None)? }.into();
    let class_name = w!("FocusGrowNativeWindow");
    let app_hicon = unsafe {
        LoadImageW(
            Some(hinstance),
            PCWSTR(1 as *const u16),
            IMAGE_ICON,
            0,
            0,
            LR_DEFAULTSIZE,
        )
        .ok()
        .map(|h| HICON(h.0))
        .or_else(|| create_hicon_from_png(APP_ICON_PNG))
    };

    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(wnd_proc),
        hInstance: hinstance,
        hIcon: app_hicon.unwrap_or_default(),
        hIconSm: app_hicon.unwrap_or_default(),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
        lpszClassName: class_name,
        ..Default::default()
    };
    unsafe {
        RegisterClassExW(&wc);
    }

    let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };

    let dash_w = config.dashboard_width.clamp(760, 1800);
    let dash_h = config.dashboard_height.clamp(520, 1200);
    let (init_w_dip, init_h_dip) = if config.pip_mode {
        if config.pip_style == PipStyle::Capsule {
            (config.pip_capsule_width.clamp(195, 520), config.pip_capsule_height.max(68))
        } else {
            (config.pip_width.max(150), config.pip_height.max(210))
        }
    } else {
        (dash_w, dash_h)
    };

    let ex_style = WS_EX_NOREDIRECTIONBITMAP
        | if config.pip_mode {
            WS_EX_TOPMOST
        } else {
            WS_EX_APPWINDOW
        };

    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            class_name,
            w!("FocusGrow"),
            WS_POPUP,
            0,
            0,
            init_w_dip,
            init_h_dip,
            None,
            None,
            Some(hinstance),
            None,
        )
    }?;

    let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96) as f32;
    let scale = dpi / 96.0;
    let px_w = (init_w_dip as f32 * scale).round() as i32;
    let px_h = (init_h_dip as f32 * scale).round() as i32;
    let (px_x, px_y) = if config.pip_mode {
        let raw_x = config
            .pip_x
            .map(|v| (v as f32 * scale).round() as i32)
            .unwrap_or_else(|| (screen_w - px_w - 36).max(0));
        let raw_y = config
            .pip_y
            .map(|v| (v as f32 * scale).round() as i32)
            .unwrap_or_else(|| (screen_h - px_h - 72).max(0));
        clamp_window_pos_to_virtual_screen(raw_x, raw_y, px_w, px_h)
    } else {
        clamp_window_pos_to_virtual_screen(
            ((screen_w - px_w) / 2).max(0),
            ((screen_h - px_h) / 2).max(0),
            px_w,
            px_h,
        )
    };

    let mut client = RECT::default();
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            None,
            px_x,
            px_y,
            px_w,
            px_h,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        let _ = GetClientRect(hwnd, &mut client);
    }

    let surface = DCompSurface::new(
        hwnd,
        (client.right - client.left).max(1) as u32,
        (client.bottom - client.top).max(1) as u32,
        dpi,
    )?;

    let app_icon_logo = decode_image_bytes(APP_ICON_PNG)
        .ok()
        .and_then(|anim| {
            anim.frames
                .first()
                .and_then(|f| upload_frame_bitmap(&surface.d2d_context, f).ok())
        });

    let (today, ..) = local_date_and_hour();
    let mut stats = DailyStats::load(&today);
    stats.recalculate_streaks(&today, config.daily_goal_minutes);
    let mut timer = FocusTimer::new(
        config.total_focus_minutes,
        config.focus_minutes,
        config.break_minutes,
        config.skip_breaks,
    );
    if let Some(saved) = PersistedSession::load() {
        let age_secs = PersistedSession::unix_now().saturating_sub(saved.saved_unix_secs);
        if saved.phase != "idle" && saved.remaining_sec > 0 && age_secs < 12 * 3600 {
            config.is_health_mode = saved.is_health_mode;
            timer.restore_session(&saved, Instant::now());
        } else {
            PersistedSession::clear();
        }
    }

    let tray = app_hicon.map(|ico| TrayIcon::create(hwnd, ico));
    let peeking_vinyl = PeekingVinylWindow::create(hwnd).ok();
    let health_hud = HealthHudWindow::create().ok();
    let overlay = OverlayWindow::new(hwnd, config.block_all_monitors).ok();
    let media_updates = Arc::new(Mutex::new(std::collections::VecDeque::new()));
    let ytmpx = if config.media_sync_enabled {
        Some(YtmpxBridge::start(hwnd, Arc::clone(&media_updates)))
    } else {
        None
    };
    let smtc = if config.spotify_sync_enabled {
        Some(SystemMediaBridge::start(hwnd, Arc::clone(&media_updates)))
    } else {
        None
    };
    let guard = GuardState::from_config(&config);
    let prayer_mgr = PrayerManager::with_offset(
        config.prayer_lat,
        config.prayer_lng,
        config.prayer_tz,
        config.prayer_offset_mins,
    );
    let http_bridge = Some(HttpBridgeServer::start(hwnd));
    let foreground_hook = ForegroundHook::install(hwnd);
    let lan_ip = detect_lan_ipv4();
    let bridge_port_init = http_bridge
        .as_ref()
        .map(|b| b.bound_port)
        .filter(|&p| p > 0)
        .unwrap_or(8766);
    let qr_matrix = encode_qr_v3_m(&format!("http://{lan_ip}:{bridge_port_init}"));
    let (gif_tx, gif_rx) = mpsc::channel();
    let (prayer_loc_tx, prayer_loc_rx) = mpsc::channel();
    let updater = AppUpdater::new(hwnd);
    updater.check_for_updates();

    let mut state = Box::new(AppState {
        hwnd,
        surface,
        config,
        timer,
        stats,
        guard,
        prayer_mgr,
        prayer_date: String::new(),
        prayer_times: Vec::new(),
        next_prayer_label: String::new(),
        next_prayer_name: String::new(),
        next_prayer_secs: u32::MAX,
        prayer_break_remaining: 0,
        active_prayer_break_name: String::new(),
        last_prayer_break_key: String::new(),
        last_prayer_dismissed_key: String::new(),
        last_prayer_adv_key: String::new(),
        prayer_resume_action: PrayerResumeAction::None,
        warned_5m_phase: None,
        warned_1m_phase: None,
        prev_phase: SessionPhase::Idle,
        health_finish_until: None,
        health_hud,
        overlay,
        http_bridge,
        foreground_hook,
        active_app: None,
        active_domain: String::new(),
        block_countdown: None,
        blocked_app_active: None,
        dismissed_blocked_hwnd: None,
        neutral_overstay: NeutralOverstayTracker::default(),
        is_auto_paused: false,
        gpu_anim: None,
        frame_idx: 0,
        cover_frame: None,
        cover_bitmap: None,
        cover_art_url: None,
        cached_dynamic_accent: None,
        track: None,
        playback: PlaybackState::Stopped,
        ytmpx_connected: false,
        ytmpx,
        smtc,
        media_updates,
        peeking_vinyl,
        guard_tab: GuardTab::BlockedApps,
        app_filter: AppFilter::All,
        app_sort: AppSort::LatestOpen,
        search_query: String::new(),
        search_focused: false,
        running_apps: Vec::new(),
        app_icons: HashMap::new(),
        app_icons_by_exe: HashMap::new(),
        app_icon_logo,
        tray,
        deferred_done: false,
        force_quit: false,
        app_scroll: 0,
        settings_tab: None,
        settings_scroll: 0.0,
        show_ambient_mixer: false,
        show_stats_modal: false,
        show_share_modal: false,
        share_yesterday: false,
        show_goal_modal: false,
        show_prayer_modal: false,
        prayer_search_query: String::new(),
        prayer_search_focused: false,
        site_input_query: String::new(),
        site_input_focused: false,
        site_scroll: 0,
        keyword_input_query: String::new(),
        keyword_input_focused: false,
        prayer_online_results: None,
        prayer_search_gen: 0,
        prayer_loc_busy: false,
        prayer_loc_status: None,
        prayer_loc_tx,
        prayer_loc_rx,
        stats_period: StatsPeriod::Today,
        heatmap_offset_months: 0,
        session_save_tick: 0,
        periodic_trim_tick: 0,
        prayer_view_idx: None,
        show_pip_gif_drawer: false,
        hovered: None,
        cursor_dip: None,
        dragging_slider: None,
        tracking_mouse_leave: false,
        is_maximized: false,
        in_card_vinyl_angle: 0.0,
        plant_sway_phase: 0.0,
        wave_phase: 0.0,
        marquee_offset: 0.0,
        completed_spin_until: None,
        guard_refresh_spin_until: None,
        last_vinyl_tick: Instant::now(),
        audio: AudioSlot(None),
        status_hint: None,
        num_edit_field: None,
        num_edit_buf: String::new(),
        num_edit_fresh: false,
        in_file_dialog: false,
        last_pip_toggle: Instant::now() - Duration::from_secs(5),
        normal_rect_dip: (
            ((screen_w - dash_w) / 2).max(0),
            ((screen_h - dash_h) / 2).max(0),
            dash_w,
            dash_h,
        ),
        is_closing: false,
        sec_timer_active: false,
        vinyl_timer_active: false,
        gif_timer_delay_ms: None,
        loaded_gif_path: None,
        pending_gif_path: None,
        gif_load_gen: 0,
        gif_tx,
        gif_rx,
        last_guard_tick: Instant::now(),
        lan_ip,
        qr_matrix,
        updater,
    });

    state.refresh_prayer_schedule();
    state.load_active_gif();
    state.apply_window_chrome();
    state.render_now();

    let pip_mode_init = state.config.pip_mode;
    let state_ptr = Box::into_raw(state);
    unsafe {
        if let Some(icon) = app_hicon {
            let _ = SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(LPARAM(icon.0 as isize)));
            let _ = SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(icon.0 as isize)));
        }
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
        SetTimer(Some(hwnd), TIMER_DEFERRED_INIT_ID, 15, None);
        SetTimer(Some(hwnd), TIMER_IDLE_HEARTBEAT_ID, 10_000, None);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let z_insert = if pip_mode_init { HWND_TOPMOST } else { HWND_TOP };
        let _ = SetWindowPos(hwnd, Some(z_insert), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
        let _ = SetForegroundWindow(hwnd);
    }

    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    Ok(())
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_CREATE {
        let _cs = lparam.0 as *const CREATESTRUCTW;
        return LRESULT(0);
    }

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *ptr;

    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let _ = windows::Win32::Graphics::Gdi::ValidateRect(Some(hwnd), None);
            state.render_now();
            LRESULT(0)
        }
        WM_SIZE => {
            let w_px = (lparam.0 & 0xFFFF) as u32;
            let h_px = ((lparam.0 >> 16) & 0xFFFF) as u32;
            let dpi = GetDpiForWindow(hwnd).max(96) as f32;
            if w_px > 0 && h_px > 0 {
                let _ = state.surface.resize(w_px, h_px, dpi);
                state.render_now();
            }
            if let Some(ref mut vinyl) = state.peeking_vinyl {
                vinyl.sync_bounds_and_zorder(false);
            }
            LRESULT(0)
        }
        WM_WINDOWPOSCHANGED => {
            if let Some(ref mut vinyl) = state.peeking_vinyl {
                vinyl.sync_bounds_and_zorder(false);
            }
            state.sync_capsule_region();
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_DPICHANGED => {
            let new_dpi = (wparam.0 & 0xFFFF) as f32;
            let suggested = &*(lparam.0 as *const RECT);
            let _ = SetWindowPos(
                hwnd,
                None,
                suggested.left,
                suggested.top,
                suggested.right - suggested.left,
                suggested.bottom - suggested.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            let _ = state.surface.resize(
                (suggested.right - suggested.left).max(1) as u32,
                (suggested.bottom - suggested.top).max(1) as u32,
                new_dpi,
            );
            state.render_now();
            state.sync_capsule_region();
            if let Some(ref mut vinyl) = state.peeking_vinyl {
                vinyl.sync_bounds_and_zorder(false);
            }
            LRESULT(0)
        }
        WM_GETMINMAXINFO => {
            let mmi = &mut *(lparam.0 as *mut MINMAXINFO);
            if state.config.pip_mode {
                if state.config.pip_style == PipStyle::Capsule {
                    let cap_h = if state.track.is_some() { 68 } else { 42 };
                    mmi.ptMinTrackSize.x = state.dip_to_px(195);
                    mmi.ptMinTrackSize.y = state.dip_to_px(cap_h);
                    mmi.ptMaxTrackSize.x = state.dip_to_px(520);
                    mmi.ptMaxTrackSize.y = state.dip_to_px(cap_h);
                } else {
                    mmi.ptMinTrackSize.x = state.dip_to_px(150);
                    mmi.ptMinTrackSize.y = state.dip_to_px(210);
                    mmi.ptMaxTrackSize.x = state.dip_to_px(440);
                    mmi.ptMaxTrackSize.y = state.dip_to_px(550);
                }
            } else {
                mmi.ptMinTrackSize.x = state.dip_to_px(760);
                mmi.ptMinTrackSize.y = state.dip_to_px(520);
            }
            LRESULT(0)
        }
        WM_NCHITTEST => {
            let sx = (lparam.0 & 0xFFFF) as i16 as i32;
            let sy = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut rc = RECT::default();
            let _ = GetWindowRect(hwnd, &mut rc);

            // In Capsule mode: allow horizontal resizing from borders, native dragging from body, and clicking buttons
            if state.config.pip_mode && state.config.pip_style == PipStyle::Capsule {
                let border = state.dip_to_px(7).max(5);
                let x_dip = state.px_to_dip(sx - rc.left);
                let y_dip = state.px_to_dip(sy - rc.top);
                let (w_dip, h_dip) = state.surface.dip_size();
                let layout = compute_layout(&state.layout_query(w_dip, h_dip));
                if let Some(hit) = layout.hit_test(x_dip, y_dip) {
                    if hit == ControlId::DragBar {
                        return LRESULT(HTCAPTION as isize);
                    }
                    return LRESULT(HTCLIENT as isize);
                }
                if y_dip <= 42.0 {
                    if sx < rc.left + border {
                        return LRESULT(HTLEFT as isize);
                    }
                    if sx >= rc.right - border {
                        return LRESULT(HTRIGHT as isize);
                    }
                }
                return LRESULT(HTNOWHERE as isize);
            }

            let border = state.dip_to_px(9).max(7);

            let left = sx < rc.left + border;
            let right = sx >= rc.right - border;
            let top = sy < rc.top + border;
            let bottom = sy >= rc.bottom - border;

            let hit = match (left, top, right, bottom) {
                (true, true, _, _) => HTTOPLEFT,
                (_, true, true, _) => HTTOPRIGHT,
                (true, _, _, true) => HTBOTTOMLEFT,
                (_, _, true, true) => HTBOTTOMRIGHT,
                (true, _, _, _) => HTLEFT,
                (_, _, true, _) => HTRIGHT,
                (_, true, _, _) => HTTOP,
                (_, _, _, true) => HTBOTTOM,
                _ => HTCLIENT,
            };
            LRESULT(hit as isize)
        }
        WM_EXITSIZEMOVE => {
            state.save_resized_bounds(true);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if !state.tracking_mouse_leave {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut tme);
                state.tracking_mouse_leave = true;
            }
            let x = state.px_to_dip((lparam.0 & 0xFFFF) as i16 as i32);
            let y = state.px_to_dip(((lparam.0 >> 16) & 0xFFFF) as i16 as i32);

            if state.dragging_slider.is_some() {
                state.update_slider_from_x(x);
                return LRESULT(0);
            }

            let (w_dip, h_dip) = state.surface.dip_size();
            let layout = compute_layout(&state.layout_query(w_dip, h_dip));
            let next_hover = layout.hit_test(x, y);
            let prev_cursor = state.cursor_dip;
            state.cursor_dip = Some((x, y));
            let track_chart_hover = state.show_stats_modal && !state.show_share_modal && prev_cursor != state.cursor_dip;
            if next_hover != state.hovered || track_chart_hover {
                state.hovered = next_hover;
                state.request_redraw();
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            state.tracking_mouse_leave = false;
            let had_cursor = state.cursor_dip.take().is_some();
            if state.hovered.is_some() || (had_cursor && state.show_stats_modal && !state.show_share_modal) {
                state.hovered = None;
                state.request_redraw();
            }
            LRESULT(0)
        }
        WM_ACTIVATE => {
            let active_state = (wparam.0 & 0xFFFF) as u32;
            let minimized = ((wparam.0 >> 16) & 0xFFFF) != 0;
            if active_state == WA_INACTIVE && !minimized {
                state.on_window_blur();
                state.handle_foreground_event();
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_LBUTTONDOWN => {
            let x = state.px_to_dip((lparam.0 & 0xFFFF) as i16 as i32);
            let y = state.px_to_dip(((lparam.0 >> 16) & 0xFFFF) as i16 as i32);
            let (w_dip, h_dip) = state.surface.dip_size();
            let layout = compute_layout(&state.layout_query(w_dip, h_dip));

            if let Some(hit_id) = layout.hit_test(x, y) {
                state.handle_click(hit_id, x);
            } else {
                state.commit_numeric_edit();
                if state.search_focused || state.prayer_search_focused {
                    state.search_focused = false;
                    state.prayer_search_focused = false;
                    state.request_redraw();
                }
                let _ = ReleaseCapture();
                let _ = PostMessageW(
                    Some(hwnd),
                    WM_SYSCOMMAND,
                    WPARAM((SC_MOVE | 0x0002) as usize),
                    LPARAM(0),
                );
            }
            LRESULT(0)
        }
        WM_CHAR => {
            let code = wparam.0 as u32;
            if let Some(c) = char::from_u32(code) {
                if state.num_edit_field.is_some() {
                    if code == 0x1B {
                        state.num_edit_field = None;
                        state.num_edit_buf.clear();
                        state.num_edit_fresh = false;
                        state.request_redraw();
                    } else if code == 0x0D || code == 0x09 {
                        state.commit_numeric_edit();
                    } else if code == 0x08 {
                        if state.num_edit_fresh {
                            state.num_edit_buf.clear();
                            state.num_edit_fresh = false;
                        } else {
                            state.num_edit_buf.pop();
                        }
                        state.request_redraw();
                    } else if c.is_ascii_digit() {
                        if state.num_edit_fresh {
                            state.num_edit_buf.clear();
                            state.num_edit_fresh = false;
                        }
                        if state.num_edit_buf.len() < 3 {
                            state.num_edit_buf.push(c);
                        }
                        state.request_redraw();
                    }
                    return LRESULT(0);
                }
                if code == 0x1B {
                    if state.show_share_modal {
                        state.show_share_modal = false;
                        state.request_redraw();
                    } else if state.show_prayer_modal {
                        state.show_prayer_modal = false;
                        state.prayer_search_focused = false;
                        state.request_redraw();
                    } else if state.settings_tab == Some(SettingsTab::Session)
                        && state.keyword_input_focused
                    {
                        state.keyword_input_focused = false;
                        state.request_redraw();
                    } else if state.settings_tab.is_some()
                        || state.show_ambient_mixer
                        || state.show_stats_modal
                        || state.show_goal_modal
                    {
                        state.settings_tab = None;
                        state.keyword_input_focused = false;
                        state.show_ambient_mixer = false;
                        state.show_stats_modal = false;
                        state.show_goal_modal = false;
                        state.sync_vinyl_timer();
                        state.request_redraw();
                    } else if state.search_focused || !state.search_query.is_empty() {
                        state.search_query.clear();
                        state.search_focused = false;
                        state.app_scroll = 0;
                        state.request_redraw();
                    } else if state.site_input_focused || !state.site_input_query.is_empty() {
                        state.site_input_query.clear();
                        state.site_input_focused = false;
                        state.request_redraw();
                    }
                } else if state.show_prayer_modal && state.prayer_search_focused {
                    if code == 0x0D {
                        state.start_online_city_search();
                    } else if code == 0x08 {
                        state.prayer_search_query.pop();
                        state.prayer_online_results = None;
                        state.prayer_loc_status = None;
                        state.request_redraw();
                    } else if !c.is_control() && state.prayer_search_query.chars().count() < 48 {
                        state.prayer_search_query.push(c);
                        state.prayer_online_results = None;
                        state.prayer_loc_status = None;
                        state.request_redraw();
                    }
                } else if !state.config.pip_mode
                    && state.settings_tab == Some(SettingsTab::Session)
                    && state.keyword_input_focused
                {
                    if code == 0x0D {
                        let q = state.keyword_input_query.clone();
                        state.add_productive_keywords(&q);
                    } else if code == 0x08 {
                        state.keyword_input_query.pop();
                        state.request_redraw();
                    } else if !c.is_control() && state.keyword_input_query.chars().count() < 64 {
                        state.keyword_input_query.push(c);
                        state.request_redraw();
                    }
                } else if !state.config.pip_mode
                    && state.settings_tab.is_none()
                    && !state.show_stats_modal
                    && !state.show_goal_modal
                    && !state.show_prayer_modal
                    && state.guard_tab == GuardTab::BlockedApps
                    && state.search_focused
                {
                    if code == 0x08 {
                        state.search_query.pop();
                        state.app_scroll = 0;
                        state.request_redraw();
                    } else if !c.is_control() && state.search_query.chars().count() < 48 {
                        state.search_query.push(c);
                        state.app_scroll = 0;
                        state.request_redraw();
                    }
                } else if !state.config.pip_mode
                    && state.settings_tab.is_none()
                    && !state.show_stats_modal
                    && !state.show_goal_modal
                    && !state.show_prayer_modal
                    && state.guard_tab == GuardTab::RestrictedSites
                    && state.site_input_focused
                {
                    if code == 0x0D {
                        let q = state.site_input_query.clone();
                        state.add_restricted_site(&q);
                    } else if code == 0x08 {
                        state.site_input_query.pop();
                        state.request_redraw();
                    } else if !c.is_control() && state.site_input_query.chars().count() < 64 {
                        state.site_input_query.push(c);
                        state.request_redraw();
                    }
                }
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            if !state.config.pip_mode {
                let mut pt = POINT {
                    x: (lparam.0 & 0xFFFF) as i16 as i32,
                    y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
                };
                let _ = ScreenToClient(hwnd, &mut pt);
                let x = state.px_to_dip(pt.x);
                let y = state.px_to_dip(pt.y);
                let (w_dip, h_dip) = state.surface.dip_size();
                let layout = compute_layout(&state.layout_query(w_dip, h_dip));
                let delta = ((wparam.0 >> 16) & 0xFFFF) as u16 as i16;

                // Priority 1: Check if cursor is hovering PRECISELY over a slider bar
                let slider_target = layout.hit_rects.iter().rev().find_map(|h| {
                    let is_slider = matches!(
                        h.id,
                        ControlId::OpacitySlider
                            | ControlId::VinylSpeedSlider
                            | ControlId::VinylSizeSlider
                            | ControlId::AmbientMasterSlider
                            | ControlId::AmbientTrackSlider(_)
                    );
                    if is_slider {
                        // Strict check: only trigger when cursor is directly over the slider
                        // with minimal vertical padding (+-2px) so it doesn't hijack page scrolling
                        let slider_hit = RectF {
                            x: h.rect.x - 2.0,
                            y: h.rect.y - 2.0,
                            w: h.rect.w + 4.0,
                            h: h.rect.h + 4.0,
                        };
                        if slider_hit.contains(x, y) {
                            Some(h.id)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                });

                if let Some(target) = slider_target {
                    if state.handle_slider_wheel(target, delta) {
                        return LRESULT(0);
                    }
                }

                if state.settings_tab.is_some() || state.show_ambient_mixer || state.show_stats_modal {
                    if layout.modal_body_rect.is_some_and(|r| r.contains(x, y))
                        && layout.settings_max_scroll > 0.0
                    {
                        let next = (state.settings_scroll - (delta as f32 / 120.0) * 44.0)
                            .clamp(0.0, layout.settings_max_scroll);
                        if (next - state.settings_scroll).abs() > 0.1 {
                            state.settings_scroll = next;
                            state.request_redraw();
                        }
                    }
                } else if state.guard_tab == GuardTab::BlockedApps
                    && layout.guard_list_rect.is_some_and(|r| r.contains(x, y))
                {
                    let cap = blocked_apps_capacity(h_dip);
                    let max_scroll = state.filtered_apps().len().saturating_sub(cap);
                    let prev = state.app_scroll;
                    if delta < 0 {
                        state.app_scroll = (state.app_scroll + 1).min(max_scroll);
                    } else if delta > 0 {
                        state.app_scroll = state.app_scroll.saturating_sub(1);
                    }
                    if state.app_scroll != prev {
                        state.request_redraw();
                    }
                } else if state.guard_tab == GuardTab::RestrictedSites {
                    let total = state.site_entries().len();
                    let max_scroll = (total / 2).saturating_sub(3);
                    let prev = state.site_scroll;
                    if delta < 0 {
                        state.site_scroll = (state.site_scroll + 1).min(max_scroll);
                    } else if delta > 0 {
                        state.site_scroll = state.site_scroll.saturating_sub(1);
                    }
                    if state.site_scroll != prev {
                        state.request_redraw();
                    }
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if state.dragging_slider.is_some() {
                state.dragging_slider = None;
                let _ = ReleaseCapture();
                let _ = state.config.save();
            }
            LRESULT(0)
        }
        WM_YTMPX_EVENT => {
            state.handle_ytmpx_events();
            LRESULT(0)
        }
        WM_FOREGROUND_APP => {
            state.handle_foreground_event();
            LRESULT(0)
        }
        WM_BRIDGE_EVENT => {
            state.handle_bridge_events();
            LRESULT(0)
        }
        WM_OVERLAY_EVENT => {
            state.handle_overlay_events();
            LRESULT(0)
        }
        WM_GIF_LOADED => {
            state.handle_gif_loaded();
            LRESULT(0)
        }
        WM_PRAYER_LOC_EVENT => {
            state.handle_prayer_loc_events();
            LRESULT(0)
        }
        WM_APP_UPDATE => {
            state.request_redraw();
            LRESULT(0)
        }
        WM_VINYL_COMMAND => {
            let cmd = match wparam.0 {
                0 => Some(MediaCommand::Prev),
                1 => Some(MediaCommand::PlayPause),
                2 => Some(MediaCommand::Next),
                3 => Some(MediaCommand::ToggleMusicWindow),
                4 => Some(MediaCommand::VolumeUp),
                5 => Some(MediaCommand::VolumeDown),
                _ => None,
            };
            if let Some(c) = cmd {
                state.send_media(c);
            }
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_DEFERRED_INIT_ID {
                let _ = KillTimer(Some(hwnd), TIMER_DEFERRED_INIT_ID);
                state.perform_deferred_init();
            } else if wparam.0 == TIMER_SEC_ID {
                state.on_second_tick();
            } else if wparam.0 == TIMER_IDLE_HEARTBEAT_ID {
                state.on_idle_heartbeat();
            } else if wparam.0 == TIMER_GIF_ID {
                let can_draw = IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool();
                if can_draw {
                    if let Some(anim) = &state.gpu_anim {
                        if anim.is_animated() {
                            state.frame_idx = (state.frame_idx + 1) % anim.frames.len();
                            state.request_redraw();
                        }
                    }
                }
                state.sync_gif_timer();
            } else if wparam.0 == TIMER_VINYL_ID {
                let now = Instant::now();
                let dt = now
                    .duration_since(state.last_vinyl_tick)
                    .as_secs_f32()
                    .clamp(0.0, 0.1);
                state.last_vinyl_tick = now;

                if let Some(ref mut vinyl) = state.peeking_vinyl {
                    vinyl.tick_and_render();
                }
                let mut need_render = false;
                if state.in_card_vinyl_animating() {
                    let deg_per_sec = 360.0 / state.config.vinyl_speed_sec.clamp(2.0, 24.0);
                    state.in_card_vinyl_angle =
                        (state.in_card_vinyl_angle + deg_per_sec * dt) % 360.0;
                    need_render = true;
                }
                if state.config.ambient_mode == AmbientMode::Default && state.timer.is_running() {
                    state.plant_sway_phase =
                        (state.plant_sway_phase + 2.2 * dt) % std::f32::consts::TAU;
                    need_render = true;
                }
                if state.wave_or_hourglass_animating() {
                    state.wave_phase = if state.wave_phase > 100_000.0 {
                        0.0
                    } else {
                        state.wave_phase + dt
                    };
                    need_render = true;
                }
                if state.marquee_animating() {
                    state.marquee_offset = (state.marquee_offset + 34.0 * dt) % 20000.0;
                    need_render = true;
                }
                if state.completed_spin_until.is_some() {
                    if state.completed_spin_until.is_some_and(|u| now >= u) {
                        state.completed_spin_until = None;
                    }
                    need_render = true;
                }
                if state.guard_refresh_spin_until.is_some() {
                    if state.guard_refresh_spin_until.is_some_and(|u| now >= u) {
                        state.guard_refresh_spin_until = None;
                    }
                    need_render = true;
                }
                if need_render && IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() {
                    state.render_now();
                }
                state.sync_vinyl_timer();
            }
            LRESULT(0)
        }
        WM_TRAYICON => {
            let ev = (lparam.0 & 0xFFFF) as u32;
            if ev == 0x0202 || ev == 0x0203 {
                if IsIconic(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                } else {
                    let _ = ShowWindow(hwnd, SW_SHOW);
                }
                let _ = SetForegroundWindow(hwnd);
                state.sync_vinyl_overlay();
                state.sync_gif_timer();
            } else if ev == 0x0205 {
                let is_pip = state.config.pip_mode;
                let is_active = state.timer.phase() != SessionPhase::Idle;
                let is_paused = state.timer.is_paused();
                let cmd = state
                    .tray
                    .as_ref()
                    .map(|t| t.show_context_menu(hwnd, is_pip, is_active, is_paused))
                    .unwrap_or(0);
                match cmd {
                    IDM_TRAY_RESTORE => {
                        if IsIconic(hwnd).as_bool() {
                            let _ = ShowWindow(hwnd, SW_RESTORE);
                        } else {
                            let _ = ShowWindow(hwnd, SW_SHOW);
                        }
                        let _ = SetForegroundWindow(hwnd);
                        state.sync_vinyl_overlay();
                        state.sync_gif_timer();
                    }
                    IDM_TRAY_TOGGLE_PIP => {
                        let _ = ShowWindow(hwnd, SW_SHOW);
                        state.toggle_pip();
                        state.sync_gif_timer();
                        let _ = SetForegroundWindow(hwnd);
                    }
                    IDM_TRAY_PAUSE => {
                        state.handle_click(ControlId::BtnPlayPause, 0.0);
                    }
                    IDM_TRAY_STOP => {
                        state.handle_click(ControlId::BtnReset, 0.0);
                    }
                    IDM_TRAY_EXIT => {
                        state.is_closing = true;
                        state.force_quit = true;
                        state.persist_session_now();
                        let _ = DestroyWindow(hwnd);
                    }
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_POWERBROADCAST => {
            if wparam.0 == PBT_APMRESUMEAUTOMATIC as usize
                || wparam.0 == PBT_APMRESUMESUSPEND as usize
            {
                let now = Instant::now();
                state.timer.refresh_tick_anchor(now);
                state.last_guard_tick = now;
                state.last_vinyl_tick = now;
                state.refresh_prayer_schedule();
                state.sync_overlays();
                state.sync_sec_timer();
                state.sync_vinyl_timer();
                state.sync_bridge_snapshot();
                state.request_redraw();
            }
            LRESULT(1)
        }
        WM_QUERYENDSESSION => LRESULT(1),
        WM_ENDSESSION => {
            if wparam.0 != 0 {
                state.is_closing = true;
                state.persist_session_now();
                state.save_resized_bounds(false);
                let _ = state.stats.save();
                let _ = state.config.save();
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            state.persist_session_now();
            if state.config.minimize_to_tray && !state.force_quit {
                let accent = state.effective_accent().to_string();
                let _ = ShowWindow(hwnd, SW_HIDE);
                if let Some(ref mut v) = state.peeking_vinyl {
                    v.update_settings(
                        false,
                        false,
                        false,
                        state.config.pip_peeking_vinyl_side,
                        state.config.vinyl_size_px,
                        state.config.vinyl_speed_sec,
                        state.config.show_vinyl_spindle,
                        &accent,
                    );
                }
            } else {
                state.is_closing = true;
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            state.is_closing = true;
            state.tray.take();
            state.persist_session_now();
            state.save_resized_bounds(false);
            let _ = state.stats.save();
            let _ = KillTimer(Some(hwnd), TIMER_SEC_ID);
            let _ = KillTimer(Some(hwnd), TIMER_GIF_ID);
            let _ = KillTimer(Some(hwnd), TIMER_VINYL_ID);
            let _ = KillTimer(Some(hwnd), TIMER_IDLE_HEARTBEAT_ID);
            let _ = KillTimer(Some(hwnd), TIMER_DEFERRED_INIT_ID);
            if let Some(ref vinyl) = state.peeking_vinyl {
                vinyl.destroy();
            }
            if let Some(ref hud) = state.health_hud {
                hud.destroy();
            }
            if let Some(ref mut ov) = state.overlay {
                ov.destroy();
            }
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(ptr));
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => {
            let _ = POINT::default();
            let _ = ScreenToClient;
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }
}
