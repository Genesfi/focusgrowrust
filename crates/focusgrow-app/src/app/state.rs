use anyhow::Result;
use focusgrow_audio::AudioEngine;
use focusgrow_core::{
    AmbientMode, AppConfig, DailyStats,
    FocusTimer, GuardState, NamedPrayer,
    NeutralOverstayTracker, PersistedSession, PipStyle, PrayerManager, SessionPhase,
};
use focusgrow_gfx::{
    extract_album_accent,
    DCompSurface, DecodedAnimation, DecodedFrame, GpuAnimation,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::{
    IsIconic, IsWindowVisible,
};

use crate::app_guard::{
    ForegroundAppInfo, ForegroundHook,
};
use crate::file_dialog;
use crate::health_hud::HealthHudWindow;
use crate::http_bridge::HttpBridgeServer;
use crate::overlay::OverlayWindow;
use crate::peeking_vinyl::PeekingVinylWindow;
use crate::qr::QrMatrix;
use crate::smtc::SystemMediaBridge;
use crate::tray::TrayIcon;
use crate::ui::{
    AppFilter, AppSort, CityEntry, ControlId, DayPeriod, GuardTab, NumericEditField, SettingsTab,
    StatsPeriod, COMMON_SITE_PRESETS,
};
use crate::updater::AppUpdater;
use crate::ytmpx::{
    PlaybackState, TrackInfo, YtmpxBridge, YtmpxUpdate,
};
use super::platform::compute_end_time;

pub(super) enum PrayerLocMsg {
    GpsResult(std::result::Result<(f64, f64, i32, String), String>),
    CitySearchResult(u64, std::result::Result<Vec<CityEntry>, String>),
}

pub(super) enum GifLoadMsg {
    FirstFrame(u64, PathBuf, DecodedAnimation),
    TailFrames(u64, PathBuf, Result<DecodedAnimation>),
}

#[derive(Debug, Clone, Copy)]
pub(super) enum DragSlider {
    Opacity,
    VinylSpeed,
    VinylSize,
    AmbientMaster,
    AmbientTrack(usize),
}

pub(super) struct AudioSlot(pub(super) Option<AudioEngine>);

impl AudioSlot {
    pub(super) fn ensure(&mut self, cfg: &focusgrow_core::AmbientConfig) -> &mut AudioEngine {
        self.0.get_or_insert_with(|| AudioEngine::start(cfg))
    }
    pub(super) fn is_playing(&self) -> bool {
        self.0.as_ref().is_some_and(|a| a.is_playing())
    }
    pub(super) fn is_master_muted(&self) -> bool {
        self.0.as_ref().is_some_and(|a| a.is_master_muted())
    }
    pub(super) fn set_playing(&mut self, playing: bool, cfg: &focusgrow_core::AmbientConfig) {
        self.ensure(cfg).set_playing(playing, cfg);
    }
    pub(super) fn toggle_playing(&mut self, cfg: &focusgrow_core::AmbientConfig) {
        self.ensure(cfg).toggle_playing(cfg);
    }
    pub(super) fn set_master_muted(&mut self, muted: bool, cfg: &focusgrow_core::AmbientConfig) {
        self.ensure(cfg).set_master_muted(muted, cfg);
    }
    pub(super) fn sync(&mut self, cfg: &focusgrow_core::AmbientConfig) {
        self.ensure(cfg).sync(cfg);
    }
    pub(super) fn play_notification(&mut self, sound_id: &str, custom_path: Option<&str>) {
        self.0
            .get_or_insert_with(|| AudioEngine::start(&Default::default()))
            .play_notification(sound_id, custom_path);
    }
    pub(super) fn play_countdown_pip(&mut self, secs_left: u8) {
        self.0
            .get_or_insert_with(|| AudioEngine::start(&Default::default()))
            .play_countdown_pip(secs_left);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) enum PrayerResumeAction {
    #[default]
    None,
    FreshFocus,
    ResumeCurrent,
}

pub(super) struct AppState {
    pub(super) hwnd: HWND,
    pub(super) surface: DCompSurface,
    pub(super) config: AppConfig,
    pub(super) timer: FocusTimer,
    pub(super) stats: DailyStats,
    pub(super) guard: GuardState,
    pub(super) prayer_mgr: PrayerManager,
    pub(super) prayer_date: String,
    pub(super) prayer_times: Vec<NamedPrayer>,
    pub(super) next_prayer_label: String,
    pub(super) next_prayer_name: String,
    pub(super) next_prayer_secs: u32,
    pub(super) prayer_break_remaining: u32,
    pub(super) active_prayer_break_name: String,
    pub(super) last_prayer_break_key: String,
    pub(super) last_prayer_dismissed_key: String,
    pub(super) last_prayer_adv_key: String,
    pub(super) prayer_resume_action: PrayerResumeAction,
    pub(super) warned_5m_phase: Option<(SessionPhase, u32)>,
    pub(super) warned_1m_phase: Option<(SessionPhase, u32)>,
    pub(super) prev_phase: SessionPhase,
    pub(super) health_finish_until: Option<Instant>,
    pub(super) health_hud: Option<Box<HealthHudWindow>>,
    pub(super) overlay: Option<OverlayWindow>,
    pub(super) http_bridge: Option<HttpBridgeServer>,
    #[allow(dead_code)]
    pub(super) foreground_hook: Option<ForegroundHook>,
    pub(super) active_app: Option<ForegroundAppInfo>,
    pub(super) active_domain: String,
    pub(super) block_countdown: Option<(isize, u8)>,
    pub(super) blocked_app_active: Option<String>,
    pub(super) dismissed_blocked_hwnd: Option<isize>,
    pub(super) neutral_overstay: NeutralOverstayTracker,
    pub(super) is_auto_paused: bool,
    pub(super) gpu_anim: Option<GpuAnimation>,
    pub(super) frame_idx: usize,
    pub(super) cover_frame: Option<DecodedFrame>,
    pub(super) cover_bitmap: Option<ID2D1Bitmap1>,
    pub(super) cover_art_url: Option<String>,
    pub(super) cached_dynamic_accent: Option<String>,
    pub(super) track: Option<TrackInfo>,
    pub(super) playback: PlaybackState,
    pub(super) ytmpx_connected: bool,
    pub(super) ytmpx: Option<YtmpxBridge>,
    pub(super) smtc: Option<SystemMediaBridge>,
    pub(super) media_updates: Arc<Mutex<std::collections::VecDeque<YtmpxUpdate>>>,
    pub(super) peeking_vinyl: Option<Box<PeekingVinylWindow>>,
    pub(super) guard_tab: GuardTab,
    pub(super) app_filter: AppFilter,
    pub(super) app_sort: AppSort,
    pub(super) search_query: String,
    pub(super) search_focused: bool,
    pub(super) running_apps: Vec<ForegroundAppInfo>,
    pub(super) app_icons: HashMap<String, ID2D1Bitmap1>,
    pub(super) app_icons_by_exe: HashMap<String, ID2D1Bitmap1>,
    pub(super) app_icon_logo: Option<ID2D1Bitmap1>,
    pub(super) tray: Option<TrayIcon>,
    pub(super) deferred_done: bool,
    pub(super) force_quit: bool,
    pub(super) app_scroll: usize,
    pub(super) settings_tab: Option<SettingsTab>,
    pub(super) settings_scroll: f32,
    pub(super) show_ambient_mixer: bool,
    pub(super) show_stats_modal: bool,
    pub(super) show_share_modal: bool,
    pub(super) share_yesterday: bool,
    pub(super) show_goal_modal: bool,
    pub(super) show_prayer_modal: bool,
    pub(super) prayer_search_query: String,
    pub(super) prayer_search_focused: bool,
    pub(super) site_input_query: String,
    pub(super) site_input_focused: bool,
    pub(super) site_scroll: usize,
    pub(super) keyword_input_query: String,
    pub(super) keyword_input_focused: bool,
    pub(super) prayer_online_results: Option<Vec<CityEntry>>,
    pub(super) prayer_search_gen: u64,
    pub(super) prayer_loc_busy: bool,
    pub(super) prayer_loc_status: Option<String>,
    pub(super) prayer_loc_tx: mpsc::Sender<PrayerLocMsg>,
    pub(super) prayer_loc_rx: mpsc::Receiver<PrayerLocMsg>,
    pub(super) stats_period: StatsPeriod,
    pub(super) heatmap_offset_months: usize,
    pub(super) session_save_tick: u8,
    pub(super) periodic_trim_tick: u8,
    pub(super) prayer_view_idx: Option<usize>,
    pub(super) show_pip_gif_drawer: bool,
    pub(super) hovered: Option<ControlId>,
    pub(super) cursor_dip: Option<(f32, f32)>,
    pub(super) dragging_slider: Option<DragSlider>,
    pub(super) tracking_mouse_leave: bool,
    pub(super) is_maximized: bool,
    pub(super) in_card_vinyl_angle: f32,
    pub(super) plant_sway_phase: f32,
    pub(super) wave_phase: f32,
    pub(super) marquee_offset: f32,
    pub(super) completed_spin_until: Option<Instant>,
    pub(super) guard_refresh_spin_until: Option<Instant>,
    pub(super) last_vinyl_tick: Instant,
    pub(super) audio: AudioSlot,
    pub(super) status_hint: Option<String>,
    pub(super) num_edit_field: Option<NumericEditField>,
    pub(super) num_edit_buf: String,
    pub(super) num_edit_fresh: bool,
    pub(super) in_file_dialog: bool,
    pub(super) last_pip_toggle: Instant,
    pub(super) normal_rect_dip: (i32, i32, i32, i32),
    pub(super) is_closing: bool,
    pub(super) sec_timer_active: bool,
    pub(super) vinyl_timer_active: bool,
    pub(super) gif_timer_delay_ms: Option<u32>,
    pub(super) loaded_gif_path: Option<PathBuf>,
    pub(super) pending_gif_path: Option<PathBuf>,
    pub(super) gif_load_gen: u64,
    pub(super) gif_tx: mpsc::Sender<GifLoadMsg>,
    pub(super) gif_rx: mpsc::Receiver<GifLoadMsg>,
    pub(super) last_guard_tick: Instant,
    pub(super) lan_ip: String,
    pub(super) qr_matrix: Option<QrMatrix>,
    pub(super) updater: AppUpdater,
}

impl AppState {
    pub(super) fn dpi_scale(&self) -> f32 {
        self.surface.dpi.max(96.0) / 96.0
    }

    pub(super) fn px_to_dip(&self, px: i32) -> f32 {
        px as f32 / self.dpi_scale()
    }

    pub(super) fn dip_to_px(&self, dip: i32) -> i32 {
        (dip as f32 * self.dpi_scale()).round() as i32
    }

    pub(super) fn effective_accent(&self) -> &str {
        if self.timer.phase() == SessionPhase::Resting {
            return "#F59E0B";
        }
        if self.config.dynamic_album_enabled && self.track.is_some() {
            if let Some(ref hex) = self.cached_dynamic_accent {
                return hex.as_str();
            }
        }
        self.config.accent_color.as_str()
    }

    pub(super) fn recompute_dynamic_accent(&mut self) {
        self.cached_dynamic_accent = self
            .cover_frame
            .as_ref()
            .map(|frame| extract_album_accent(frame, self.config.use_complementary_color));
    }

    pub(super) fn ends_at_label(&self) -> (String, DayPeriod) {
        let st = unsafe { GetLocalTime() };
        compute_end_time(
            st.wHour as u32,
            st.wMinute as u32,
            st.wSecond as u32,
            self.timer.total_remaining_sec(),
        )
    }

    pub(super) fn persist_session_now(&self) {
        if let Some(s) = self.timer.export_session(self.config.is_health_mode) {
            let _ = s.save();
        } else {
            PersistedSession::clear();
        }
    }

    pub(super) fn notify_windows(&mut self, title: &str, body: &str) {
        if self.config.notifications_enabled {
            if let Some(ref mut tray) = self.tray {
                tray.show_notification(title, body);
            }
        }
    }

    pub(super) fn in_card_vinyl_animating(&self) -> bool {
        self.playback == PlaybackState::Playing
            && self.track.is_some()
            && (self.config.ambient_mode == AmbientMode::YtMusic
                || (self.config.pip_mode && self.config.pip_style == PipStyle::Capsule && self.config.pip_capsule_album_bg && self.config.pip_capsule_album_spin)
                || (!self.config.pip_mode && self.settings_tab == Some(SettingsTab::MobileSync)))
    }

    pub(super) fn wave_or_hourglass_animating(&self) -> bool {
        self.timer.is_running()
            && (self.config.timer_theme == "wave"
                || self.config.timer_theme == "hourglass"
                || self.config.timer_theme == "orbit")
    }

    pub(super) fn marquee_animating(&self) -> bool {
        self.track.is_some() && self.settings_tab.is_none() && self.playback == PlaybackState::Playing
    }

    pub(super) fn icon_spin_animating(&self) -> bool {
        let now = Instant::now();
        self.completed_spin_until.is_some_and(|u| now < u)
            || self.guard_refresh_spin_until.is_some_and(|u| now < u)
    }

    pub(super) fn spin_deg_until(until: Option<Instant>, now: Instant) -> f32 {
        const SPIN_MS: f32 = 450.0;
        let Some(end) = until else {
            return 0.0;
        };
        if now >= end {
            return 0.0;
        }
        let rem_ms = end.duration_since(now).as_secs_f32() * 1000.0;
        let t = (1.0 - rem_ms / SPIN_MS).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - t).powi(3);
        eased * 360.0
    }

    pub(super) fn sync_schedule_to_timer(&mut self) {
        self.timer.set_schedule(
            self.config.total_focus_minutes,
            self.config.focus_minutes,
            self.config.break_minutes,
            self.config.skip_breaks,
        );
    }

    pub(super) fn is_exe_in_blacklist(&self, exe: &str) -> bool {
        self.config
            .blacklist_apps
            .iter()
            .any(|b| b.eq_ignore_ascii_case(exe))
    }

    pub(super) fn site_entries(&self) -> Vec<String> {
        let mut entries: Vec<String> = COMMON_SITE_PRESETS.iter().map(|s| (*s).to_string()).collect();
        for s in &self.config.restricted_sites {
            if !entries.iter().any(|e| e.eq_ignore_ascii_case(s)) {
                entries.push(s.clone());
            }
        }
        entries
    }

    pub(super) fn add_restricted_site(&mut self, raw: &str) {
        let domain = sanitize_domain(raw);
        if domain.is_empty() || !domain.contains('.') {
            self.status_hint = Some("Please enter a valid domain (e.g. netflix.com)".to_string());
            return;
        }
        if self.config.restricted_sites.iter().any(|d| d.eq_ignore_ascii_case(&domain)) {
            self.status_hint = Some(format!("{domain} is already in restricted sites"));
            return;
        }
        self.config.restricted_sites.push(domain.clone());
        self.guard.sync_from_config(&self.config);
        let _ = self.config.save();
        self.sync_bridge_snapshot();
        self.status_hint = Some(format!("Restricted {domain} (synced to extension)"));
        self.site_input_query.clear();
        self.site_input_focused = false;
        self.request_redraw();
    }

    pub(super) fn add_productive_keywords(&mut self, raw: &str) {
        let mut added = 0usize;
        for part in raw.split([',', '\n', '\r']) {
            let kw = part.trim().to_ascii_lowercase();
            if kw.is_empty() || kw.chars().count() > 64 {
                continue;
            }
            if !self
                .config
                .productive_browser_keywords
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(&kw))
            {
                self.config.productive_browser_keywords.push(kw);
                added += 1;
            }
        }
        if added == 0 {
            self.status_hint = Some("Enter a new keyword or domain (e.g. mv, tutorial, pinterest.com)".to_string());
            self.request_redraw();
            return;
        }
        self.config.sanitize();
        let _ = self.config.save();
        self.sync_bridge_snapshot();
        self.sync_overlays();
        self.status_hint = Some(format!(
            "Added {added} productive browser keyword{}",
            if added == 1 { "" } else { "s" }
        ));
        self.keyword_input_query.clear();
        self.keyword_input_focused = false;
        self.request_redraw();
    }

    pub(super) fn commit_numeric_edit(&mut self) {
        let Some(field) = self.num_edit_field.take() else {
            return;
        };
        let buf = std::mem::take(&mut self.num_edit_buf);
        self.num_edit_fresh = false;
        if let Ok(val) = buf.trim().parse::<u32>() {
            match field {
                NumericEditField::TotalMins => {
                    self.config.total_focus_minutes = val.clamp(1, 720);
                }
                NumericEditField::PeriodMins => {
                    self.config.focus_minutes = val.clamp(1, 180);
                }
                NumericEditField::BreakMins => {
                    self.config.break_minutes = val.clamp(1, 60);
                }
            }
            self.config.sanitize();
            self.sync_schedule_to_timer();
            let _ = self.config.save();
        }
        self.request_redraw();
    }

    pub(super) fn on_window_blur(&mut self) {
        if self.config.pip_mode
            || !self.config.auto_pip_on_blur
            || self.is_closing
            || self.in_file_dialog
            || self.timer.phase() != SessionPhase::Focusing
            || self.last_pip_toggle.elapsed() < Duration::from_millis(350)
        {
            return;
        }
        if unsafe { IsIconic(self.hwnd).as_bool() || !IsWindowVisible(self.hwnd).as_bool() } {
            return;
        }
        self.settings_tab = None;
        self.show_ambient_mixer = false;
        self.show_prayer_modal = false;
        self.prayer_search_focused = false;
        self.sync_vinyl_timer();
        self.toggle_pip();
    }

    pub(super) fn import_custom_audio(&mut self, slot: &str) {
        self.in_file_dialog = true;
        let picked = file_dialog::pick_audio_file();
        self.in_file_dialog = false;
        if let Ok(Some(src_path)) = picked {
            // Stop any currently playing audio so file handles are released
            focusgrow_audio::stop_custom_audio();

            let orig_name = src_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("custom_audio.wav")
                .to_string();
            let sounds_dir = AppConfig::sounds_dir();
            if std::fs::create_dir_all(&sounds_dir).is_ok() {
                let ext = src_path.extension().and_then(|e| e.to_str()).unwrap_or("wav");
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis())
                    .unwrap_or(0);
                let dest = sounds_dir.join(format!("{slot}_{stamp}.{ext}"));
                match std::fs::copy(&src_path, &dest) {
                    Ok(_) => {
                        let dest_str = dest.to_string_lossy().to_string();
                        let prev_path = match slot {
                            "focus" => self.config.custom_focus_audio_path.take(),
                            "break" => self.config.custom_break_audio_path.take(),
                            _ => self.config.custom_warning_audio_path.take(),
                        };
                        if let Some(prev) = prev_path {
                            let _ = std::fs::remove_file(prev);
                        }

                        match slot {
                            "focus" => {
                                self.config.custom_focus_audio_path = Some(dest_str);
                                self.config.custom_focus_audio_name = Some(orig_name.clone());
                                self.config.focus_sound = "custom".to_string();
                            }
                            "break" => {
                                self.config.custom_break_audio_path = Some(dest_str);
                                self.config.custom_break_audio_name = Some(orig_name.clone());
                                self.config.break_sound = "custom".to_string();
                            }
                            _ => {
                                self.config.custom_warning_audio_path = Some(dest_str);
                                self.config.custom_warning_audio_name = Some(orig_name.clone());
                                self.config.warning_sound = "custom".to_string();
                            }
                        }
                        let _ = self.config.save();
                        self.status_hint = Some(format!("Loaded custom audio: {orig_name}"));
                    }
                    Err(err) => {
                        self.status_hint = Some(format!("Audio import failed: {err}"));
                    }
                }
            }
            self.request_redraw();
        }
    }
}

pub(super) fn sanitize_domain(raw: &str) -> String {
    let mut s = raw.trim().to_lowercase();
    if let Some(pos) = s.find("://") {
        s = s[pos + 3..].to_string();
    }
    if let Some(stripped) = s.strip_prefix("www.") {
        s = stripped.to_string();
    }
    if let Some(pos) = s.find('/') {
        s = s[..pos].to_string();
    }
    if let Some(pos) = s.find(':') {
        s = s[..pos].to_string();
    }
    s.trim().to_string()
}
