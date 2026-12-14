use focusgrow_core::gif_store::resolve_active_gif_path;
use focusgrow_core::{
    AmbientMode, AppConfig, PipStyle,
};
use focusgrow_gfx::{
    decode_image_file_progressive, upload_frame_bitmap, DecodedAnimation, GpuAnimation,
};
use std::path::Path;
use std::time::Instant;
use windows::core::BOOL;
use windows::Win32::Foundation::{
    HWND, LPARAM, RECT, WPARAM,
};
use windows::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, EnumWindows, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, IsIconic,
    IsWindow, IsWindowVisible, PostMessageW, SetForegroundWindow,
    ShowWindow, SwitchToThisWindow, SW_MINIMIZE, SW_RESTORE, SW_SHOW,
};

use crate::app_guard::inspect_window;
use crate::ytmpx::{
    send_media_key_fallback, MediaCommand, PlaybackState, YtmpxUpdate,
};
use super::state::{AppState, GifLoadMsg};
use super::WM_GIF_LOADED;

impl AppState {
    pub(super) fn load_active_gif(&mut self) {
        let gifs_dir = AppConfig::gifs_dir();
        let Some(path) = resolve_active_gif_path(&self.config, &gifs_dir) else {
            self.gif_load_gen = self.gif_load_gen.wrapping_add(1);
            self.pending_gif_path = None;
            self.loaded_gif_path = None;
            self.gpu_anim = None;
            self.frame_idx = 0;
            self.sync_gif_timer();
            return;
        };

        if self.config.ambient_mode != AmbientMode::Custom {
            self.sync_gif_timer();
            return;
        }

        self.load_gif_from_path(&path);
    }

    pub(super) fn load_gif_from_path(&mut self, path: &Path) {
        if self.pending_gif_path.as_deref() == Some(path)
            || (self.loaded_gif_path.as_deref() == Some(path) && self.gpu_anim.is_some())
        {
            self.sync_gif_timer();
            return;
        }

        self.gif_load_gen = self.gif_load_gen.wrapping_add(1);
        let gen = self.gif_load_gen;
        let path_owned = path.to_path_buf();
        self.pending_gif_path = Some(path_owned.clone());
        let tx = self.gif_tx.clone();
        let hwnd_raw = self.hwnd.0 as isize;
        self.status_hint = Some("Loading GIF...".to_string());

        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            let notify_main = || {
                if hwnd_raw != 0 {
                    unsafe {
                        let _ = PostMessageW(
                            Some(HWND(hwnd_raw as *mut _)),
                            WM_GIF_LOADED,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                }
            };
            let first_path = path_owned.clone();
            let first_tx = tx.clone();
            let res = decode_image_file_progressive(
                &path_owned,
                Some(|first_frame: DecodedAnimation| {
                    let _ = first_tx.send(GifLoadMsg::FirstFrame(
                        gen,
                        first_path.clone(),
                        first_frame,
                    ));
                    notify_main();
                }),
            );
            unsafe {
                CoUninitialize();
            }
            let _ = tx.send(GifLoadMsg::TailFrames(gen, path_owned, res));
            notify_main();
        });
    }

    pub(super) fn handle_gif_loaded(&mut self) {
        while let Ok(msg) = self.gif_rx.try_recv() {
            match msg {
                GifLoadMsg::FirstFrame(gen, path, first) => {
                    if gen != self.gif_load_gen {
                        continue;
                    }
                    if let Ok(anim) = GpuAnimation::from_decoded(&self.surface.d2d_context, &first) {
                        self.loaded_gif_path = Some(path);
                        self.gpu_anim = Some(anim);
                        self.frame_idx = 0;
                        self.status_hint = None;
                        self.sync_gif_timer();
                        self.request_redraw();
                    }
                }
                GifLoadMsg::TailFrames(gen, path, res) => {
                    if gen != self.gif_load_gen {
                        continue;
                    }
                    self.pending_gif_path = None;
                    let already_previewed = self.loaded_gif_path.as_ref() == Some(&path)
                        && self.gpu_anim.is_some();
                    match res {
                        Ok(tail) => {
                            if already_previewed {
                                if !tail.frames.is_empty() {
                                    if let Some(ref mut anim) = self.gpu_anim {
                                        if let Err(err) = anim.append_decoded(&self.surface.d2d_context, &tail) {
                                            self.status_hint = Some(format!("GIF error: {err}"));
                                        }
                                    }
                                }
                            } else {
                                match GpuAnimation::from_decoded(&self.surface.d2d_context, &tail) {
                                    Ok(anim) => {
                                        self.loaded_gif_path = Some(path);
                                        self.gpu_anim = Some(anim);
                                        self.frame_idx = 0;
                                        self.status_hint = None;
                                    }
                                    Err(err) => {
                                        self.loaded_gif_path = None;
                                        self.gpu_anim = None;
                                        self.frame_idx = 0;
                                        self.status_hint = Some(format!("GIF error: {err}"));
                                    }
                                }
                            }
                        }
                        Err(err) => {
                            if !already_previewed {
                                self.loaded_gif_path = None;
                                self.gpu_anim = None;
                                self.frame_idx = 0;
                                self.status_hint = Some(format!("GIF error: {err}"));
                            }
                        }
                    }
                    self.sync_gif_timer();
                    self.request_redraw();
                }
            }
        }
    }

    pub(super) fn handle_ytmpx_events(&mut self) {
        let updates: Vec<YtmpxUpdate> = if let Ok(mut q) = self.media_updates.lock() {
            q.drain(..).collect()
        } else {
            return;
        };

        let mut need_redraw = false;
        let mut need_vinyl_sync = false;

        for upd in updates {
            match upd {
                YtmpxUpdate::ConnectionChanged(conn) => {
                    self.ytmpx_connected = conn;
                    need_redraw = true;
                }
                YtmpxUpdate::TrackChanged { track, playback, from_smtc } => {
                    // If clearing track (track == None), only clear if the active track actually came from this source
                    if track.is_none() {
                        let is_current_from_smtc = self.track.as_ref().is_some_and(|t| t.art_url.starts_with("smtc://"));
                        if self.track.is_some() && from_smtc != is_current_from_smtc {
                            // Don't clear active track if an idle subsystem reported None
                            continue;
                        }
                    }

                    let prev_art = self.track.as_ref().map(|t| t.art_url.clone()).unwrap_or_default();
                    let prev_title = self.track.as_ref().map(|t| t.title.clone()).unwrap_or_default();
                    let prev_artist = self.track.as_ref().map(|t| t.artist.clone()).unwrap_or_default();
                    let next_art = track.as_ref().map(|t| t.art_url.clone()).unwrap_or_default();
                    let next_title = track.as_ref().map(|t| t.title.clone()).unwrap_or_default();
                    let next_artist = track.as_ref().map(|t| t.artist.clone()).unwrap_or_default();

                    let same_track = self.track.is_some()
                        && track.is_some()
                        && prev_title == next_title
                        && prev_artist == next_artist
                        && prev_art == next_art;

                    if !same_track {
                        if prev_title != next_title {
                            self.marquee_offset = 0.0;
                        }
                        self.track = track;
                        if self.track.is_none() || next_art.is_empty() {
                            self.cover_frame = None;
                            self.cover_bitmap = None;
                            self.cover_art_url = None;
                            self.cached_dynamic_accent = None;
                            if let Some(ref mut v) = self.peeking_vinyl {
                                v.set_cover_frame(None, false);
                            }
                        }
                    }

                    let track_presence_changed = prev_title.is_empty() != next_title.is_empty();
                    if track_presence_changed && self.config.pip_mode && self.config.pip_style == PipStyle::Capsule {
                        self.apply_pip_geometry();
                    }

                    let playback_changed = self.playback != playback;
                    self.playback = playback;
                    need_redraw = !same_track || playback_changed;
                    need_vinyl_sync = !same_track || playback_changed;
                }
                YtmpxUpdate::PlaybackChanged { playback, from_smtc } => {
                    let is_current_from_smtc = self.track.as_ref().is_some_and(|t| t.art_url.starts_with("smtc://"));
                    if self.track.is_none() || from_smtc == is_current_from_smtc {
                        let playback_changed = self.playback != playback;
                        self.playback = playback;
                        if playback == PlaybackState::Stopped {
                            let was_some = self.track.is_some();
                            self.track = None;
                            self.cover_frame = None;
                            self.cover_bitmap = None;
                            self.cover_art_url = None;
                            self.cached_dynamic_accent = None;
                            if let Some(ref mut v) = self.peeking_vinyl {
                                v.set_cover_frame(None, false);
                            }
                            if was_some && self.config.pip_mode && self.config.pip_style == PipStyle::Capsule {
                                self.apply_pip_geometry();
                            }
                        }
                        need_redraw = playback_changed;
                        need_vinyl_sync = playback_changed;
                    }
                }
                YtmpxUpdate::CoverLoaded { art_url, frame } => {
                    let matches_current = self
                        .track
                        .as_ref()
                        .is_some_and(|t| t.art_url == art_url || t.art_url.trim() == art_url.trim() || t.art_url.contains(&art_url) || art_url.contains(&t.art_url));
                    if !matches_current && self.track.is_none() {
                        continue;
                    }
                    if self.cover_art_url.as_deref() == Some(&art_url) && self.cover_bitmap.is_some() {
                        // Already loaded this exact cover; do not re-upload or trigger tuck animation
                        continue;
                    }
                    self.cover_art_url = Some(art_url.clone());
                    self.cover_frame = frame.clone();
                    self.cover_bitmap = frame
                        .as_ref()
                        .and_then(|f| upload_frame_bitmap(&self.surface.d2d_context, f).ok());
                    self.recompute_dynamic_accent();
                    let was_pip = self.config.pip_mode && self.config.pip_peeking_vinyl_enabled;
                    if let Some(ref mut vinyl) = self.peeking_vinyl {
                        vinyl.set_cover_frame(frame, was_pip);
                    }
                    need_redraw = true;
                    need_vinyl_sync = true;
                }
            }
        }

        if need_vinyl_sync {
            self.last_vinyl_tick = Instant::now();
            self.sync_vinyl_overlay();
        }
        if need_redraw {
            self.request_redraw();
        }
    }

    pub(super) fn send_media(&self, cmd: MediaCommand) {
        if let Some(ref track) = self.track {
            if track.art_url.starts_with("smtc://") {
                if let Some(ref smtc) = self.smtc {
                    smtc.send_command(cmd);
                    return;
                }
            }
        }
        if let Some(ref bridge) = self.ytmpx {
            bridge.send_command(cmd);
        } else {
            send_media_key_fallback(cmd);
        }
    }

    pub(super) fn activate_or_toggle_media_player(&self) {
        let is_spotify = self.track.as_ref().map(|t| {
            let s = t.source.to_lowercase();
            let e = t.exe_name.to_lowercase();
            s.contains("spotify") || e.contains("spotify")
        }).unwrap_or(false);

        let is_ytm = self.track.as_ref().map(|t| {
            let s = t.source.to_lowercase();
            let e = t.exe_name.to_lowercase();
            s.contains("tauri") || s.contains("ytm") || s.contains("youtube music")
                || e.contains("tauri") || e.contains("ytm") || e.contains("youtube music")
        }).unwrap_or(false);

        // 1. If YTMPX bridge is connected, send ToggleMusicWindow directly so Tauri YTM
        // handles native minimize-to-tray and restore cleanly without leaving a taskbar ghost.
        if !is_spotify {
            if let Some(ref bridge) = self.ytmpx {
                if bridge.is_connected() {
                    bridge.send_command(MediaCommand::ToggleMusicWindow);
                    return;
                }
            }
        }

        // 2. Direct matching for YouTube Music Tauri desktop app window
        if !is_spotify {
            if let Some(hwnd) = find_ytm_window() {
                bring_or_toggle_media_window(hwnd);
                return;
            }
            // If track is explicitly from Tauri/YTM desktop app, NEVER mistakenly focus a random browser window!
            if is_ytm {
                return;
            }
        }

        // 3. Spotify (Desktop / Web Player)
        if is_spotify {
            if let Some(hwnd) = find_spotify_window(self.track.as_ref().map(|t| t.title.as_str())) {
                bring_or_toggle_media_window(hwnd);
                return;
            }
        }
    }
}

// ==========================================
// WINDOW MINIMIZE / RESTORE HELPERS
// ==========================================
fn bring_or_toggle_media_window(hwnd: HWND) {
    unsafe {
        let fg = GetForegroundWindow();
        if fg == hwnd {
            // If already the foreground active window, minimize it!
            let _ = ShowWindow(hwnd, SW_MINIMIZE);
            return;
        }

        // Restore if minimized, or show if hidden
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        } else {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }

        let cur_thread = GetCurrentThreadId();
        let fg_thread = GetWindowThreadProcessId(fg, None);

        // Win32 Foreground lock bypass trick using AttachThreadInput
        if fg_thread != 0 && fg_thread != cur_thread {
            let _ = AttachThreadInput(cur_thread, fg_thread, true);
            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);
            let _ = SetFocus(Some(hwnd));
            let _ = AttachThreadInput(cur_thread, fg_thread, false);
        } else {
            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);
            let _ = SetFocus(Some(hwnd));
        }

        SwitchToThisWindow(hwnd, true);
    }
}

// ==========================================
// 1. YTM (TAURI DESKTOP / PWA) TOGGLE LOGIC
// ==========================================
fn find_ytm_window() -> Option<HWND> {
    let mut found: Option<HWND> = None;
    unsafe {
        let _ = EnumWindows(
            Some(enum_find_ytm_window),
            LPARAM(&mut found as *mut _ as isize),
        );
    }
    found
}

unsafe extern "system" fn enum_find_ytm_window(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if !IsWindow(Some(hwnd)).as_bool() {
        return BOOL(1);
    }

    if let Some(info) = inspect_window(hwnd) {
        let title = info.title.to_lowercase();
        let exe = info.exe_name.to_lowercase();

        // Never match web browsers when hunting for dedicated Tauri / YTM desktop window!
        let is_browser = exe.contains("chrome")
            || exe.contains("msedge")
            || exe.contains("brave")
            || exe.contains("firefox")
            || exe.contains("opera")
            || exe.contains("vivaldi");
        if is_browser {
            return BOOL(1);
        }

        // Ignore generic YouTube videos/podcasts explicitly
        if title.contains(" - youtube") && !title.contains("youtube music") {
            return BOOL(1);
        }

        let is_match = exe.contains("tauri")
            || exe.contains("youtube music")
            || exe.contains("ytm")
            || title.contains("youtube music");

        if is_match {
            let is_ico = IsIconic(hwnd).as_bool();
            let mut rc = RECT::default();
            let _ = GetWindowRect(hwnd, &mut rc);
            if is_ico || ((rc.right - rc.left) > 150 && (rc.bottom - rc.top) > 100) {
                let out = &mut *(lparam.0 as *mut Option<HWND>);
                *out = Some(hwnd);
                return BOOL(0);
            }
        }
    }
    BOOL(1)
}

// ==========================================
// 2. SPOTIFY (DESKTOP / WEB PLAYER) TOGGLE LOGIC
// ==========================================
struct SpotifyBrowserFindContext<'a> {
    found: Option<HWND>,
    track_title: Option<&'a str>,
    fallback_browser: Option<HWND>,
}

fn find_spotify_window(track_title: Option<&str>) -> Option<HWND> {
    let mut ctx = SpotifyBrowserFindContext {
        found: None,
        track_title,
        fallback_browser: None,
    };
    unsafe {
        let _ = EnumWindows(
            Some(enum_find_spotify_window),
            LPARAM(&mut ctx as *mut _ as isize),
        );
    }
    ctx.found.or(ctx.fallback_browser)
}

unsafe extern "system" fn enum_find_spotify_window(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if !IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() {
        return BOOL(1);
    }
    let mut rc = RECT::default();
    let _ = GetWindowRect(hwnd, &mut rc);
    if !IsIconic(hwnd).as_bool() && ((rc.right - rc.left) < 200 || (rc.bottom - rc.top) < 150) {
        return BOOL(1);
    }
    let ctx = &mut *(lparam.0 as *mut SpotifyBrowserFindContext<'_>);
    if let Some(info) = inspect_window(hwnd) {
        let title = info.title.to_lowercase();
        let exe = info.exe_name.to_lowercase();
        // Ignore generic YouTube videos/podcasts explicitly
        if title.contains(" - youtube") && !title.contains("youtube music") {
            return BOOL(1);
        }
        let is_browser = exe.contains("chrome")
            || exe.contains("msedge")
            || exe.contains("firefox")
            || exe.contains("brave")
            || exe.contains("opera")
            || exe.contains("vivaldi");

        let matches_spotify = title.contains("spotify") || exe.contains("spotify");
        let matches_track = ctx.track_title.map(|t| !t.is_empty() && title.contains(&t.to_lowercase())).unwrap_or(false);
        if matches_spotify || matches_track {
            ctx.found = Some(hwnd);
            return BOOL(0);
        }
        if is_browser && ctx.fallback_browser.is_none() {
            ctx.fallback_browser = Some(hwnd);
        }
    }
    BOOL(1)
}
