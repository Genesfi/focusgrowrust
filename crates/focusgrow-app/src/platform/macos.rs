use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::Result;
use focusgrow_audio::AudioEngine;
use focusgrow_core::stats::prev_iso_date;
use focusgrow_core::{AppConfig, DailyStats, FocusTimer, PipStyle, SessionPhase};
use focusgrow_gfx::SkiaCanvas;
use softbuffer::{Context, Surface};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowAttributes, WindowId, WindowLevel};

use crate::http_bridge::{BridgeCommand, HttpBridgeServer};
use crate::platform::macos_guard::{
    active_foreground_app, close_app_gracefully, enumerate_running_apps,
    install_workspace_activation_hook, system_idle_seconds, MacForegroundAppInfo,
};
use crate::ui::{
    build_site_entries, compute_layout, period_app_breakdown, render_ui_canvas, AppFilter,
    AppSort, ControlId, DayPeriod, GuardTab, LayoutQuery, NumericEditField, RenderView,
    RunningAppView, SettingsTab, StatsPeriod, UiLayout,
};
use crate::updater::UpdateStatus;
use crate::ytmpx::PlaybackState;

pub fn run_app() -> Result<()> {
    let event_loop = EventLoop::<MacUserEvent>::with_user_event().build()?;
    let proxy = event_loop.create_proxy();
    let proxy_guard = proxy.clone();
    install_workspace_activation_hook(move || {
        let _ = proxy_guard.send_event(MacUserEvent::ForegroundAppChanged);
    });
    let proxy_bridge = proxy.clone();
    let http_bridge = HttpBridgeServer::start_with_notifier(Arc::new(move || {
        let _ = proxy_bridge.send_event(MacUserEvent::BridgeEvent);
    }));
    let mut app = MacApp::new(http_bridge);
    event_loop.run_app(&mut app)?;
    Ok(())
}

#[derive(Debug, Clone, Copy)]
enum MacUserEvent {
    ForegroundAppChanged,
    BridgeEvent,
}

fn approx_iso_date_utc() -> (String, usize) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let sec_of_day = secs.rem_euclid(86_400);
    let hour = (sec_of_day / 3600) as usize;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (format!("{:04}-{:02}-{:02}", y, m, d), hour)
}

struct MacApp {
    window: Option<Arc<Window>>,
    context: Option<Context<Arc<Window>>>,
    surface: Option<Surface<Arc<Window>, Arc<Window>>>,
    canvas: Option<SkiaCanvas>,
    config: AppConfig,
    timer: FocusTimer,
    stats: DailyStats,
    today_date: String,
    cur_hour: usize,
    audio: AudioEngine,
    hovered: Option<ControlId>,
    cursor_dip: Option<(f32, f32)>,
    guard_tab: GuardTab,
    app_filter: AppFilter,
    app_sort: AppSort,
    settings_tab: Option<SettingsTab>,
    settings_scroll: f32,
    show_ambient_mixer: bool,
    show_stats_modal: bool,
    show_share_modal: bool,
    share_yesterday: bool,
    show_goal_modal: bool,
    show_prayer_modal: bool,
    show_pip_gif_drawer: bool,
    stats_period: StatsPeriod,
    heatmap_offset_months: usize,
    site_scroll: usize,
    active_num_edit: Option<(NumericEditField, String)>,
    last_layout: Option<UiLayout>,
    last_tick: Instant,
    wave_phase: f32,
    plant_sway_phase: f32,
    running_apps: Vec<MacForegroundAppInfo>,
    active_exe: String,
    active_domain: String,
    http_bridge: HttpBridgeServer,
    update_status: UpdateStatus,
}

impl MacApp {
    fn new(http_bridge: HttpBridgeServer) -> Self {
        let config = AppConfig::load();
        let (today_date, cur_hour) = approx_iso_date_utc();
        let stats = DailyStats::load(&today_date);
        let timer = FocusTimer::new(
            config.total_focus_minutes,
            config.focus_minutes,
            config.break_minutes,
            config.skip_breaks,
        );
        let audio = AudioEngine::start(&config.ambient);
        let running_apps = enumerate_running_apps();
        Self {
            window: None,
            context: None,
            surface: None,
            canvas: None,
            config,
            timer,
            stats,
            today_date,
            cur_hour,
            audio,
            hovered: None,
            cursor_dip: None,
            guard_tab: GuardTab::BlockedApps,
            app_filter: AppFilter::All,
            app_sort: AppSort::LatestOpen,
            settings_tab: None,
            settings_scroll: 0.0,
            show_ambient_mixer: false,
            show_stats_modal: false,
            show_share_modal: false,
            share_yesterday: false,
            show_goal_modal: false,
            show_prayer_modal: false,
            show_pip_gif_drawer: false,
            stats_period: StatsPeriod::Today,
            heatmap_offset_months: 0,
            site_scroll: 0,
            active_num_edit: None,
            last_layout: None,
            last_tick: Instant::now(),
            wave_phase: 0.0,
            plant_sway_phase: 0.0,
            running_apps,
            active_exe: String::new(),
            active_domain: String::new(),
            http_bridge,
            update_status: UpdateStatus::Idle,
        }
    }

    fn sync_bridge_snapshot(&self) {
        let is_focusing_unpaused =
            self.timer.phase() == SessionPhase::Focusing && !self.timer.is_paused();
        let sites_json =
            serde_json::to_string(&self.config.restricted_sites).unwrap_or_else(|_| "[]".into());
        let state_json = serde_json::json!({
            "phase": format!("{:?}", self.timer.phase()),
            "isRunning": self.timer.is_running(),
            "remainingSec": self.timer.remaining_sec(),
        })
        .to_string();
        self.http_bridge.update_snapshot(
            sites_json,
            state_json,
            is_focusing_unpaused,
            self.config.restricted_sites.clone(),
            self.config.productive_browser_keywords.clone(),
            Vec::new(),
        );
    }

    fn refresh_running_apps(&mut self) {
        self.running_apps = enumerate_running_apps();
    }

    fn check_foreground_guard(&mut self) {
        let Some(fg) = active_foreground_app() else {
            return;
        };
        self.active_exe = fg.exe_name.clone();
        if self.timer.phase() == SessionPhase::Focusing && !self.config.is_health_mode {
            let low = fg.exe_name.to_ascii_lowercase();
            let is_blocked = self
                .config
                .blacklist_apps
                .iter()
                .any(|b| b.eq_ignore_ascii_case(&low));
            if is_blocked {
                let _ = close_app_gracefully(fg.pid);
            }
        }
    }

    fn desired_logical_size(&self) -> (f64, f64) {
        if self.config.pip_mode {
            if self.config.pip_style == PipStyle::Capsule {
                (320.0, 56.0)
            } else {
                (220.0, 285.0)
            }
        } else {
            (920.0, 610.0)
        }
    }

    fn sync_window_mode(&self) {
        if let Some(win) = &self.window {
            let (w, h) = self.desired_logical_size();
            let _ = win.request_inner_size(LogicalSize::new(w, h));
            win.set_window_level(if self.config.pip_mode {
                WindowLevel::AlwaysOnTop
            } else {
                WindowLevel::Normal
            });
            win.request_redraw();
        }
    }

    fn sync_idle_schedule(&mut self) {
        if self.timer.phase() == SessionPhase::Idle {
            self.timer.set_schedule(
                self.config.total_focus_minutes,
                self.config.focus_minutes,
                self.config.break_minutes,
                self.config.skip_breaks,
            );
        }
        let _ = self.config.save();
    }

    fn render_frame(&mut self) {
        let Some(win) = self.window.clone() else {
            return;
        };
        let scale = win.scale_factor() as f32;
        let phys = win.inner_size();
        if phys.width == 0 || phys.height == 0 {
            return;
        }
        let w_dip = phys.width as f32 / scale.max(0.5);
        let h_dip = phys.height as f32 / scale.max(0.5);

        let Some(surface) = self.surface.as_mut() else {
            return;
        };
        if let (Some(nw), Some(nh)) = (NonZeroU32::new(phys.width), NonZeroU32::new(phys.height)) {
            let _ = surface.resize(nw, nh);
        }

        let canvas = self.canvas.get_or_insert_with(|| {
            SkiaCanvas::new(w_dip, h_dip, scale).expect("SkiaCanvas init")
        });
        let _ = canvas.resize(w_dip, h_dip, scale);

        let yest_date = prev_iso_date(&self.today_date);
        let daily_completed_mins = self.stats.day_minutes(&self.today_date, &self.today_date);
        let yesterday_mins = self.stats.day_minutes(&yest_date, &self.today_date);
        let streak_days = self.stats.streak_days;
        let edit_ref = self.active_num_edit.as_ref().map(|(f, s)| (*f, s.as_str()));
        let running_views: Vec<RunningAppView<'_>> = self
            .running_apps
            .iter()
            .map(|a| {
                let low = a.exe_name.to_ascii_lowercase();
                let blocked = self
                    .config
                    .blacklist_apps
                    .iter()
                    .any(|b| b.eq_ignore_ascii_case(&low));
                RunningAppView {
                    exe_name: &a.exe_name,
                    title: &a.title,
                    blocked,
                }
            })
            .collect();
        let total_matching_apps = running_views.len();

        let view = RenderView {
            config: &self.config,
            timer: &self.timer,
            gif_frame_index: 0,
            plant_sway_phase: self.plant_sway_phase,
            wave_phase: self.wave_phase,
            marquee_offset: 0.0,
            ambient_playing: self.audio.is_playing(),
            ambient_muted: self.audio.is_master_muted(),
            in_card_vinyl_angle: 0.0,
            track: None,
            playback: PlaybackState::Stopped,
            ytmpx_connected: false,
            effective_accent: &self.config.accent_color,
            ends_at_text: "--:--",
            ends_at_period: DayPeriod::Afternoon,
            guard_tab: self.guard_tab,
            app_filter: self.app_filter,
            app_sort: self.app_sort,
            search_query: "",
            search_focused: false,
            running_apps: &running_views,
            app_scroll: 0,
            total_matching_apps,
            settings_tab: self.settings_tab,
            settings_scroll: self.settings_scroll,
            show_ambient_mixer: self.show_ambient_mixer,
            show_pip_gif_drawer: self.show_pip_gif_drawer,
            hovered: self.hovered,
            active_num_edit: edit_ref,
            status_hint: None,
            daily_completed_mins,
            yesterday_mins,
            streak_days,
            stats: &self.stats,
            today_date: &self.today_date,
            cur_hour: self.cur_hour,
            show_stats_modal: self.show_stats_modal,
            show_share_modal: self.show_share_modal,
            share_yesterday: self.share_yesterday,
            show_goal_modal: self.show_goal_modal,
            show_prayer_modal: self.show_prayer_modal,
            prayer_search_query: "",
            prayer_search_focused: false,
            prayer_city_results: &[],
            prayer_loc_busy: false,
            prayer_loc_status: None,
            stats_period: self.stats_period,
            heatmap_offset_months: self.heatmap_offset_months,
            stats_apps: &[],
            cursor_dip: self.cursor_dip,
            next_prayer_label: "",
            local_clock_text: "--:--",
            local_date_text: &self.today_date,
            prayer_view_idx: None,
            prayer_times: &[],
            bridge_port: self.http_bridge.bound_port,
            lan_ip: "127.0.0.1",
            qr_matrix: None,
            active_exe: &self.active_exe,
            active_domain: &self.active_domain,
            active_pass_count: 0,
            site_input_focused: false,
            site_input_query: "",
            site_scroll: self.site_scroll,
            keyword_input_focused: false,
            keyword_input_query: "",
            block_countdown_sec: None,
            is_auto_paused: false,
            completed_spin_deg: 0.0,
            guard_refresh_spin_deg: 0.0,
            update_status: &self.update_status,
        };

        let site_rows = if self.config.pip_mode {
            0
        } else {
            build_site_entries(&view).len()
        };
        let stats_app_rows = if self.show_stats_modal && !self.config.pip_mode {
            period_app_breakdown(&self.stats, &self.today_date, self.stats_period)
                .len()
                .min(8)
        } else {
            0
        };

        let layout = compute_layout(&LayoutQuery {
            w: w_dip,
            h: h_dip,
            config: &self.config,
            guard_tab: self.guard_tab,
            visible_app_rows: running_views.len(),
            site_rows,
            site_scroll: self.site_scroll,
            settings_tab: self.settings_tab,
            settings_scroll: self.settings_scroll,
            show_ambient_mixer: self.show_ambient_mixer,
            show_stats_modal: self.show_stats_modal,
            show_share_modal: self.show_share_modal,
            show_goal_modal: self.show_goal_modal,
            show_prayer_modal: self.show_prayer_modal,
            prayer_city_rows: 0,
            stats_app_rows,
            show_pip_drawer: self.show_pip_gif_drawer,
            has_track: false,
            phase: self.timer.phase(),
        });

        let _ = render_ui_canvas(canvas, &layout, &view);
        self.last_layout = Some(layout);

        if let Ok(mut buffer) = surface.buffer_mut() {
            let rgba = canvas.as_rgba_bytes();
            let (cw, ch) = canvas.pixel_size();
            let len = (cw as usize * ch as usize).min(buffer.len()).min(rgba.len() / 4);
            for i in 0..len {
                let p = i * 4;
                let r = rgba[p] as u32;
                let g = rgba[p + 1] as u32;
                let b = rgba[p + 2] as u32;
                let a = rgba[p + 3] as u32;
                buffer[i] = (a << 24) | (r << 16) | (g << 8) | b;
            }
            let _ = buffer.present();
        }
    }

    fn handle_click(&mut self, event_loop: &ActiveEventLoop, id: Option<ControlId>) {
        let Some(ctrl) = id else {
            if let Some(win) = &self.window {
                let _ = win.drag_window();
            }
            return;
        };
        match ctrl {
            ControlId::BtnClose => event_loop.exit(),
            ControlId::BtnMinimize => {
                if let Some(win) = &self.window {
                    win.set_minimized(true);
                }
            }
            ControlId::BtnMaximizeRestore => {
                if let Some(win) = &self.window {
                    win.set_maximized(!win.is_maximized());
                }
            }
            ControlId::BtnTogglePip => {
                self.config.pip_mode = !self.config.pip_mode;
                let _ = self.config.save();
                self.sync_window_mode();
            }
            ControlId::BtnPlayPause => {
                let now = Instant::now();
                if self.timer.phase() == SessionPhase::Idle {
                    self.timer.start(now);
                } else {
                    self.timer.toggle_pause(now);
                }
            }
            ControlId::BtnReset => {
                self.timer.stop();
            }
            ControlId::BtnModeFocus => {
                self.config.is_health_mode = false;
                let _ = self.config.save();
            }
            ControlId::BtnModeHealth => {
                self.config.is_health_mode = true;
                let _ = self.config.save();
            }
            ControlId::BtnTotalUp => {
                self.config.total_focus_minutes = (self.config.total_focus_minutes + 15).min(720);
                self.sync_idle_schedule();
            }
            ControlId::BtnTotalDown => {
                self.config.total_focus_minutes = self.config.total_focus_minutes.saturating_sub(15).max(15);
                self.sync_idle_schedule();
            }
            ControlId::BtnChunkUp => {
                self.config.focus_minutes = (self.config.focus_minutes + 5).min(180);
                self.sync_idle_schedule();
            }
            ControlId::BtnChunkDown => {
                self.config.focus_minutes = self.config.focus_minutes.saturating_sub(5).max(5);
                self.sync_idle_schedule();
            }
            ControlId::BtnBreakUp => {
                self.config.break_minutes = (self.config.break_minutes + 1).min(60);
                self.sync_idle_schedule();
            }
            ControlId::BtnBreakDown => {
                self.config.break_minutes = self.config.break_minutes.saturating_sub(1).max(1);
                self.sync_idle_schedule();
            }
            ControlId::BtnToggleSkipBreaks => {
                self.config.skip_breaks = !self.config.skip_breaks;
                self.sync_idle_schedule();
            }
            ControlId::BtnGuardTabApps => {
                self.guard_tab = GuardTab::BlockedApps;
                self.refresh_running_apps();
            }
            ControlId::BtnGuardRefreshApps => self.refresh_running_apps(),
            ControlId::GuardAppToggle(idx) => {
                if let Some(app) = self.running_apps.get(idx) {
                    let low = app.exe_name.to_ascii_lowercase();
                    if let Some(pos) = self
                        .config
                        .blacklist_apps
                        .iter()
                        .position(|b| b.eq_ignore_ascii_case(&low))
                    {
                        self.config.blacklist_apps.remove(pos);
                    } else {
                        self.config.blacklist_apps.push(low);
                    }
                    let _ = self.config.save();
                }
            }
            ControlId::BtnGuardTabSites => self.guard_tab = GuardTab::RestrictedSites,
            ControlId::BtnGuardTabPrayer => self.guard_tab = GuardTab::PrayerTimes,
            ControlId::BtnTopToolbarSound => {
                self.show_ambient_mixer = !self.show_ambient_mixer;
                self.settings_tab = None;
                self.show_stats_modal = false;
                self.show_goal_modal = false;
            }
            ControlId::BtnTopToolbarAppearance => {
                self.settings_tab = if self.settings_tab.is_some() {
                    None
                } else {
                    Some(SettingsTab::Appearance)
                };
                self.show_ambient_mixer = false;
                self.show_stats_modal = false;
                self.show_goal_modal = false;
            }
            ControlId::BtnOpenStats => {
                self.show_stats_modal = !self.show_stats_modal;
                self.settings_tab = None;
                self.show_ambient_mixer = false;
                self.show_goal_modal = false;
            }
            ControlId::BtnEditGoal => {
                self.show_goal_modal = !self.show_goal_modal;
                self.settings_tab = None;
                self.show_ambient_mixer = false;
                self.show_stats_modal = false;
            }
            ControlId::BtnCloseModal => {
                self.settings_tab = None;
                self.show_ambient_mixer = false;
                self.show_stats_modal = false;
                self.show_share_modal = false;
                self.show_goal_modal = false;
                self.show_prayer_modal = false;
            }
            _ => {}
        }
        if let Some(win) = &self.window {
            win.request_redraw();
        }
    }
}

impl ApplicationHandler<MacUserEvent> for MacApp {
    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: MacUserEvent) {
        match event {
            MacUserEvent::ForegroundAppChanged => {
                self.check_foreground_guard();
                self.sync_bridge_snapshot();
                if let Some(win) = &self.window {
                    win.request_redraw();
                }
            }
            MacUserEvent::BridgeEvent => {
                for cmd in self.http_bridge.drain_commands() {
                    if let BridgeCommand::ActiveTab { domain, .. } = cmd {
                        self.active_domain = domain;
                    }
                }
                self.sync_bridge_snapshot();
                if let Some(win) = &self.window {
                    win.request_redraw();
                }
            }
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let (w, h) = self.desired_logical_size();
        let attrs = WindowAttributes::default()
            .with_title("FocusGrow")
            .with_inner_size(LogicalSize::new(w, h))
            .with_decorations(false)
            .with_transparent(true)
            .with_window_level(if self.config.pip_mode {
                WindowLevel::AlwaysOnTop
            } else {
                WindowLevel::Normal
            });
        let win = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("failed to create winit window"),
        );
        let ctx = Context::new(win.clone()).expect("failed to create softbuffer context");
        let surface = Surface::new(&ctx, win.clone()).expect("failed to create softbuffer surface");
        win.request_redraw();
        self.window = Some(win);
        self.context = Some(ctx);
        self.surface = Some(surface);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => self.render_frame(),
            WindowEvent::Resized(_) => {
                if let Some(win) = &self.window {
                    win.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(win) = &self.window {
                    let scale = win.scale_factor() as f32;
                    let x = position.x as f32 / scale.max(0.5);
                    let y = position.y as f32 / scale.max(0.5);
                    self.cursor_dip = Some((x, y));
                    let new_hov = self.last_layout.as_ref().and_then(|l| l.hit_test(x, y));
                    if new_hov != self.hovered {
                        self.hovered = new_hov;
                        win.request_redraw();
                    }
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                let id = self.hovered;
                self.handle_click(event_loop, id);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y * 28.0,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32,
                };
                if self.settings_tab.is_some() {
                    let max_s = self
                        .last_layout
                        .as_ref()
                        .map(|l| l.settings_max_scroll)
                        .unwrap_or(0.0);
                    self.settings_scroll = (self.settings_scroll - dy).clamp(0.0, max_s);
                    if let Some(win) = &self.window {
                        win.request_redraw();
                    }
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        if now.duration_since(self.last_tick) >= Duration::from_millis(200) {
            self.last_tick = now;
            if self.timer.is_running() {
                if system_idle_seconds() < 300 {
                    let tick = self.timer.tick(now);
                    if tick.changed && self.timer.phase() == SessionPhase::Focusing {
                        self.stats.record_focus_second(&self.today_date);
                    }
                    if tick.phase_completed.is_some() {
                        self.audio.play_notification(&self.config.focus_sound, None);
                    }
                } else {
                    self.timer.refresh_tick_anchor(now);
                }
                self.wave_phase = (self.wave_phase + 0.08) % std::f32::consts::TAU;
                self.plant_sway_phase = (self.plant_sway_phase + 0.05) % std::f32::consts::TAU;
                if let Some(win) = &self.window {
                    win.request_redraw();
                }
            }
        }
        let next_wake = if self.timer.is_running() {
            now + Duration::from_millis(200)
        } else {
            now + Duration::from_secs(1)
        };
        event_loop.set_control_flow(ControlFlow::WaitUntil(next_wake));
    }
}
