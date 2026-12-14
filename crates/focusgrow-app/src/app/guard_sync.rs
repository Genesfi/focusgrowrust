use focusgrow_core::SessionPhase;
use focusgrow_gfx::upload_frame_bitmap;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow,
    IsWindow, IsWindowVisible,
};

use crate::app_guard::{
    enumerate_running_apps, extract_app_icon_frame, inspect_window, record_known_app_path,
    save_icon_cache,
};
use crate::http_bridge::BridgeCommand;
use crate::overlay::{OverlayAction, OverlayMode};
use crate::ui::{
    AppFilter, AppSort, GuardTab,
};
use super::platform::local_date_and_hour;
use super::state::{AppState, PrayerResumeAction};

impl AppState {
    pub(super) fn on_prayer_break_ended(&mut self) {
        let now = Instant::now();
        match self.prayer_resume_action {
            PrayerResumeAction::FreshFocus => {
                self.timer.advance_to_next_focus_period(now);
                self.persist_session_now();
                self.status_hint = Some("Prayer completed. Started fresh focus period!".to_string());
                if self.config.notifications_enabled {
                    self.audio.play_notification(
                        &self.config.focus_sound,
                        self.config.custom_focus_audio_path.as_deref(),
                    );
                    self.notify_windows(
                        "Prayer Break Completed",
                        "Starting a fresh focus session now. Let's do great work!",
                    );
                }
            }
            PrayerResumeAction::ResumeCurrent => {
                if self.timer.is_paused() {
                    self.timer.toggle_pause(now);
                }
                self.persist_session_now();
                self.status_hint = Some("Prayer completed. Resumed focus session.".to_string());
                if self.config.notifications_enabled {
                    self.audio.play_notification(
                        &self.config.focus_sound,
                        self.config.custom_focus_audio_path.as_deref(),
                    );
                    self.notify_windows(
                        "Prayer Break Completed",
                        "Welcome back! Resuming your focus session.",
                    );
                }
            }
            PrayerResumeAction::None => {}
        }
        self.prayer_resume_action = PrayerResumeAction::None;
        self.sync_overlays();
        self.sync_sec_timer();
        self.sync_bridge_snapshot();
        self.request_redraw();
    }

    pub(super) fn sync_overlays(&mut self) {
        let now = Instant::now();
        let phase = self.timer.phase();
        let running = self.timer.is_running();

        // Detect end of a Posture Break (Resting -> Focusing) to show celebration pill.
        if self.prev_phase == SessionPhase::Resting
            && phase == SessionPhase::Focusing
            && self.config.is_health_mode
        {
            if let Some(ref mut hud) = self.health_hud {
                hud.show_health_finished();
                self.health_finish_until = Some(now + Duration::from_secs(5));
            }
        }
        self.prev_phase = phase;

        // Wall-clock 15-minute prayer break enforcement: cannot be bypassed by closing & reopening.
        if self.config.prayer_enabled && self.config.prayer_break_enabled {
            let (today, year, month, day, cur_hour) = local_date_and_hour();
            if let Some((pname, rem_secs)) =
                self.prayer_mgr.active_prayer_window(year, month, day, cur_hour, 900)
            {
                let key = format!("{today}:{pname}");
                if self.last_prayer_dismissed_key == key {
                    self.prayer_break_remaining = 0;
                    self.active_prayer_break_name.clear();
                } else {
                    self.active_prayer_break_name = pname.to_string();
                    self.prayer_break_remaining = rem_secs;
                    if self.last_prayer_break_key != key {
                        self.last_prayer_break_key = key;
                        if self.config.notifications_enabled {
                            self.audio.play_notification(
                                &self.config.warning_sound,
                                self.config.custom_warning_audio_path.as_deref(),
                            );
                        }

                        // Smart Prayer Transition:
                        let cur_phase = self.timer.phase();
                        if self.timer.is_running() {
                            let rem = self.timer.remaining_sec();
                            if cur_phase == SessionPhase::Resting {
                                // Rest break is absorbed by the 15-minute prayer break.
                                // After prayer break ends, start a fresh focus session!
                                self.prayer_resume_action = PrayerResumeAction::FreshFocus;
                            } else if cur_phase == SessionPhase::Focusing {
                                if rem <= 10 * 60 {
                                    // Awkward remaining focus <= 10 mins:
                                    // Complete current period and start fresh focus after prayer!
                                    self.prayer_resume_action = PrayerResumeAction::FreshFocus;
                                } else {
                                    // Substantial focus remaining (> 10 mins):
                                    // Safe pause, resume current period after prayer.
                                    self.prayer_resume_action = PrayerResumeAction::ResumeCurrent;
                                }
                            }
                            if !self.timer.is_paused() {
                                self.timer.toggle_pause(now);
                            }
                        }
                    }
                }
            } else {
                if self.prayer_break_remaining > 0 {
                    self.prayer_break_remaining = 0;
                    self.on_prayer_break_ended();
                }
                self.active_prayer_break_name.clear();
            }
        } else {
            if self.prayer_break_remaining > 0 {
                self.prayer_break_remaining = 0;
                self.on_prayer_break_ended();
            }
            self.active_prayer_break_name.clear();
        }

        // 1. Dynamic Island Health HUD: ONLY in Posture Guard (`is_health_mode == true`)!
        // Productive Focus uses fullscreen block overlays rather than floating capsules.
        let hud_finished_active = self.health_finish_until.is_some_and(|until| now < until);
        if !hud_finished_active {
            self.health_finish_until = None;
        }
        if let Some(ref mut hud) = self.health_hud {
            if self.config.is_health_mode && self.prayer_break_remaining > 0 {
                self.health_finish_until = None;
                let label = if !self.active_prayer_break_name.is_empty() {
                    self.active_prayer_break_name.as_str()
                } else if !self.next_prayer_name.is_empty() {
                    self.next_prayer_name.as_str()
                } else {
                    "Prayer"
                };
                hud.show_active_prayer_break(label, self.prayer_break_remaining);
            } else if phase == SessionPhase::Resting && self.config.is_health_mode && running {
                self.health_finish_until = None;
                hud.show_health_countdown(self.timer.remaining_sec());
            } else if self.config.is_health_mode
                && self.config.prayer_enabled
                && self.prayer_break_remaining == 0
                && self.next_prayer_secs > 0
                && self.next_prayer_secs <= self.config.prayer_advance_mins * 60
                && !self.next_prayer_name.is_empty()
            {
                self.health_finish_until = None;
                hud.show_upcoming_prayer(&self.next_prayer_name, self.next_prayer_secs);
            } else if !hud_finished_active && hud.is_visible() {
                hud.hide();
            }
        }

        // 2. Fullscreen Overlay priority: PrayerBreak (in Productive Focus) > AutoCloseWarning > FocusBlock > RestBreak
        if let Some(ref mut ov) = self.overlay {
            ov.set_pip_mode(self.config.pip_mode);
            if self.prayer_break_remaining > 0 && !self.config.is_health_mode {
                let label = if !self.active_prayer_break_name.is_empty() {
                    self.active_prayer_break_name.as_str()
                } else if !self.next_prayer_name.is_empty() {
                    self.next_prayer_name.as_str()
                } else {
                    "Prayer"
                };
                ov.show(OverlayMode::PrayerBreak, self.prayer_break_remaining, label, 0);
            } else if let Some((_, rem)) = self.block_countdown {
                let app_label = self
                    .active_app
                    .as_ref()
                    .map(|a| a.exe_name.as_str())
                    .unwrap_or("Blocked App");
                ov.show(OverlayMode::AutoCloseWarning, rem as u32, app_label, 0);
            } else if let Some(ref app_label) = self.blocked_app_active {
                ov.show(OverlayMode::FocusBlock, self.timer.remaining_sec(), app_label, 0);
            } else if self.neutral_overstay.should_show_overlay_with_browser_context(
                phase == SessionPhase::Focusing && running && !self.config.is_health_mode,
                &self.config,
                self.active_app
                    .as_ref()
                    .map(|a| a.exe_name.as_str())
                    .unwrap_or(""),
                &self.guard.active_url,
                &self.guard.active_domain,
                if self.guard.active_title.is_empty() {
                    self.active_app
                        .as_ref()
                        .map(|a| a.title.as_str())
                        .unwrap_or("")
                } else {
                    &self.guard.active_title
                },
            ) {
                let fallback_exe = self
                    .active_app
                    .as_ref()
                    .map(|a| a.exe_name.as_str())
                    .unwrap_or("");
                let app_label = self
                    .neutral_overstay
                    .softblock_app
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(fallback_exe);
                ov.show(
                    OverlayMode::NeutralOverstayBlock,
                    self.timer.remaining_sec(),
                    app_label,
                    self.neutral_overstay.snoozes_remaining(),
                );
            } else if phase == SessionPhase::Resting && running && !self.config.is_health_mode {
                ov.show(OverlayMode::RestBreak, self.timer.remaining_sec(), "Rest", 0);
            } else if ov.is_visible() {
                ov.hide();
            }
        }

        if self.config.pip_mode && self.overlay.as_ref().is_some_and(|ov| ov.is_visible()) {
            self.assert_pip_topmost_above_overlay();
        }
    }

    pub(super) fn handle_overlay_events(&mut self) {
        let actions = if let Some(ref ov) = self.overlay {
            ov.drain_actions()
        } else {
            return;
        };
        let mut changed = false;
        for act in actions {
            match act {
                OverlayAction::Dismissed => {
                    if self.prayer_break_remaining > 0 {
                        self.prayer_break_remaining = 0;
                        self.last_prayer_dismissed_key = self.last_prayer_break_key.clone();
                        self.on_prayer_break_ended();
                    }
                    if self.blocked_app_active.take().is_some() {
                        self.dismissed_blocked_hwnd = self.active_app.as_ref().map(|a| a.hwnd_raw);
                    }
                    if self.neutral_overstay.softblock_active {
                        if self.neutral_overstay.dismiss_softblock() {
                            let left = self.neutral_overstay.snoozes_remaining();
                            self.status_hint = Some(format!(
                                "Neutral soft-block snoozed for 5m ({left} snooze{} left)",
                                if left == 1 { "" } else { "s" }
                            ));
                        }
                    }
                    changed = true;
                }
                OverlayAction::GrantPass { domain, minutes } => {
                    if self.guard.grant_temporary_pass(&domain, minutes) {
                        self.status_hint = Some(format!("Granted {minutes}m pass for {domain}"));
                        changed = true;
                    }
                }
            }
        }
        if changed {
            self.sync_overlays();
            self.sync_bridge_snapshot();
            self.request_redraw();
        }
    }

    pub(super) fn sync_bridge_snapshot(&self) {
        let Some(ref bridge) = self.http_bridge else {
            return;
        };
        let (today, year, month, day, cur_hour) = local_date_and_hour();
        let state_json = self.guard.build_state_json(
            &self.config,
            &self.timer,
            &self.stats,
            &today,
            year,
            month,
            day,
            cur_hour,
            self.is_auto_paused,
        );
        let restricted_json =
            serde_json::to_string(&self.config.restricted_sites).unwrap_or_else(|_| "[]".into());
        let is_focusing_unpaused =
            self.timer.phase() == SessionPhase::Focusing && self.timer.is_running();
        let restricted_domains: Vec<String> = self
            .guard
            .restricted_sites
            .iter()
            .map(|s| s.domain.to_lowercase())
            .collect();
        let active_pass_domains: Vec<(String, u32)> = self
            .guard
            .restricted_sites
            .iter()
            .filter(|s| s.pass_remaining_sec > 0)
            .map(|s| (s.domain.to_lowercase(), s.pass_remaining_sec))
            .collect();
        bridge.update_snapshot(
            restricted_json,
            state_json,
            is_focusing_unpaused,
            restricted_domains,
            self.config.productive_browser_keywords.clone(),
            active_pass_domains,
        );
    }

    pub(super) fn evaluate_foreground_guard(&mut self) {
        let should_guard = self.timer.phase() == SessionPhase::Focusing
            && self.timer.is_running()
            && !self.config.is_health_mode;
        if !should_guard {
            self.block_countdown = None;
            self.blocked_app_active = None;
            self.dismissed_blocked_hwnd = None;
            return;
        }
        let Some(ref info) = self.active_app else {
            self.block_countdown = None;
            self.blocked_app_active = None;
            self.dismissed_blocked_hwnd = None;
            return;
        };
        let hwnd = HWND(info.hwnd_raw as *mut _);
        let win_alive = unsafe { IsWindow(Some(hwnd)).as_bool() && IsWindowVisible(hwnd).as_bool() };
        if !win_alive {
            self.block_countdown = None;
            self.blocked_app_active = None;
            self.active_app = None;
            self.dismissed_blocked_hwnd = None;
            self.sync_sec_timer();
            return;
        }
        if self
            .guard
            .is_app_blacklisted(&info.exe_name, &info.title, &self.timer)
        {
            if self.config.auto_close_blocked_apps {
                self.blocked_app_active = None;
                let same_win = self
                    .block_countdown
                    .is_some_and(|(hwnd_raw, _)| hwnd_raw == info.hwnd_raw);
                if !same_win {
                    self.block_countdown = Some((info.hwnd_raw, 5));
                }
            } else {
                self.block_countdown = None;
                if self.dismissed_blocked_hwnd == Some(info.hwnd_raw) {
                    self.blocked_app_active = None;
                } else {
                    self.blocked_app_active = Some(info.exe_name.clone());
                }
            }
        } else {
            self.block_countdown = None;
            self.blocked_app_active = None;
            if info.hwnd_raw != self.hwnd.0 as isize {
                self.dismissed_blocked_hwnd = None;
            }
        }
        self.sync_sec_timer();
    }

    pub(super) fn handle_foreground_event(&mut self) {
        let fg = unsafe { GetForegroundWindow() };
        if self.overlay.as_ref().is_some_and(|ov| ov.is_overlay_hwnd(fg)) {
            if self.config.pip_mode {
                self.assert_pip_topmost_above_overlay();
            }
            return;
        }
        if let Some(info) = inspect_window(fg) {
            let exe_low = info.exe_name.to_ascii_lowercase();
            if !info.exe_path.is_empty() {
                record_known_app_path(&info.exe_name, &info.exe_path);
            }
            if !exe_low.is_empty() && !self.app_icons_by_exe.contains_key(&exe_low) {
                if let Some(frame) = extract_app_icon_frame(info.hwnd_raw, &info.exe_path) {
                    save_icon_cache(&exe_low, &frame);
                    if let Ok(bmp) = upload_frame_bitmap(&self.surface.d2d_context, &frame) {
                        self.app_icons_by_exe.insert(exe_low, bmp);
                    }
                }
            }
            let prev_exe = self.guard.active_exe.clone();
            if focusgrow_core::is_browser_exe(&info.exe_name)
                && focusgrow_core::is_browser_exe(&prev_exe)
                && !prev_exe.eq_ignore_ascii_case(&info.exe_name)
            {
                self.guard.active_url.clear();
                self.guard.active_domain.clear();
                self.active_domain.clear();
            }
            self.guard.active_exe = info.exe_name.clone();
            self.guard.active_title = info.title.clone();
            self.active_app = Some(info);
        } else {
            self.guard.active_exe.clear();
            self.guard.active_title.clear();
            self.active_app = None;
        }
        self.evaluate_foreground_guard();
        self.sync_overlays();
        self.sync_bridge_snapshot();
        if self.guard_tab == GuardTab::BlockedApps {
            if !self.config.pip_mode {
            self.refresh_running_apps();
        }
        }
        if self.guard_tab == GuardTab::BlockedApps
            || self.guard_tab == GuardTab::PrayerTimes
            || self.block_countdown.is_some()
        {
            self.request_redraw();
        }
    }

    pub(super) fn handle_bridge_events(&mut self) {
        let cmds = if let Some(ref bridge) = self.http_bridge {
            bridge.drain_commands()
        } else {
            return;
        };
        let mut changed = false;
        for cmd in cmds {
            match cmd {
                BridgeCommand::GrantPass { domain, minutes } => {
                    if self.guard.grant_temporary_pass(&domain, minutes) {
                        self.status_hint = Some(format!("Granted {minutes}m pass for {domain}"));
                        changed = true;
                    }
                }
                BridgeCommand::ActiveTab { url, domain, title } => {
                    if self.guard.active_url != url {
                        self.guard.active_url = url;
                        changed = true;
                    }
                    if !title.is_empty() && self.guard.active_title != title {
                        self.guard.active_title = title;
                        changed = true;
                    }
                    if !domain.is_empty() && self.active_domain != domain {
                        self.guard.active_domain = domain.clone();
                        self.active_domain = domain;
                        if let Some(ref mut ov) = self.overlay {
                            ov.clear_dismissed_domain();
                        }
                        changed = true;
                    }
                }
            }
        }
        if changed {
            self.sync_overlays();
            self.sync_bridge_snapshot();
            self.request_redraw();
        }
    }

    pub(super) fn refresh_running_apps(&mut self) {
        let apps = enumerate_running_apps();
        for app in &apps {
            let key = if app.exe_path.is_empty() {
                app.exe_name.to_ascii_lowercase()
            } else {
                app.exe_path.to_ascii_lowercase()
            };
            let exe_low = app.exe_name.to_ascii_lowercase();
            if !app.exe_path.is_empty() {
                record_known_app_path(&app.exe_name, &app.exe_path);
            }
            let need_key = !self.app_icons.contains_key(&key);
            let need_exe = !exe_low.is_empty() && !self.app_icons_by_exe.contains_key(&exe_low);
            if need_key || need_exe {
                if let Some(frame) = extract_app_icon_frame(app.hwnd_raw, &app.exe_path) {
                    save_icon_cache(&exe_low, &frame);
                    if need_key {
                        if let Ok(bmp) = upload_frame_bitmap(&self.surface.d2d_context, &frame) {
                            self.app_icons.insert(key, bmp);
                        }
                    }
                    if need_exe {
                        if let Ok(bmp) = upload_frame_bitmap(&self.surface.d2d_context, &frame) {
                            self.app_icons_by_exe.insert(exe_low, bmp);
                        }
                    }
                }
            }
        }
        self.running_apps = apps;
        let max_scroll = self.filtered_apps().len().saturating_sub(4);
        if self.app_scroll > max_scroll {
            self.app_scroll = max_scroll;
        }
    }

    pub(super) fn filtered_apps(&self) -> Vec<(&str, &str, bool, Option<&ID2D1Bitmap1>)> {
        let query = self.search_query.trim().to_ascii_lowercase();
        let mut items: Vec<(&str, &str, bool, Option<&ID2D1Bitmap1>)> = Vec::new();
        for app in &self.running_apps {
            let blocked = self.is_exe_in_blacklist(&app.exe_name);
            let include = match self.app_filter {
                AppFilter::All => true,
                AppFilter::Blocked => blocked,
                AppFilter::Accessible => !blocked,
            };
            let matches_query = query.is_empty()
                || app.exe_name.to_ascii_lowercase().contains(&query)
                || app.title.to_ascii_lowercase().contains(&query);
            if include && matches_query {
                let bmp = if !app.exe_path.is_empty() {
                    self.app_icons.get(&app.exe_path.to_ascii_lowercase())
                } else {
                    self.app_icons.get(&app.exe_name.to_ascii_lowercase())
                };
                items.push((&app.exe_name, &app.title, blocked, bmp));
            }
        }
        if self.app_filter != AppFilter::Accessible {
            for b in &self.config.blacklist_apps {
                let already = self
                    .running_apps
                    .iter()
                    .any(|a| a.exe_name.eq_ignore_ascii_case(b));
                let matches_query =
                    query.is_empty() || b.to_ascii_lowercase().contains(&query);
                if !already && matches_query {
                    items.push((b.as_str(), "Not currently running", true, None));
                }
            }
        }
        match self.app_sort {
            AppSort::LatestOpen => {}
            AppSort::NameAsc => items.sort_by(|a, b| {
                a.0.to_ascii_lowercase()
                    .cmp(&b.0.to_ascii_lowercase())
                    .then_with(|| a.1.to_ascii_lowercase().cmp(&b.1.to_ascii_lowercase()))
            }),
            AppSort::BlockedFirst => items.sort_by(|a, b| {
                b.2.cmp(&a.2)
                    .then_with(|| a.0.to_ascii_lowercase().cmp(&b.0.to_ascii_lowercase()))
            }),
        }
        items
    }
}
