use focusgrow_core::{
    auto_migrate_webview2, NeutralOverstayEvent, PrayerManager, SessionPhase, TickResult,
};
use focusgrow_gfx::upload_frame_bitmap;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow,
    IsWindow, IsWindowVisible,
};

use crate::app_guard::{
    close_window_gracefully,
    load_all_cached_icons, system_idle_seconds,
};
use crate::qr::{detect_lan_ipv4, encode_qr_v3_m};
use crate::ui::GuardTab;
use super::platform::{local_date_and_hour, prev_date_str, trim_working_set};
use super::state::AppState;

impl AppState {
    pub(super) fn on_idle_heartbeat(&mut self) {
        let (today, ..) = local_date_and_hour();
        let mut changed = self.stats.rollover_if_needed(&today);
        if changed {
            self.stats
                .recalculate_streaks(&today, self.config.daily_goal_minutes);
            let _ = self.stats.save();
        }
        let prev_label = self.next_prayer_label.clone();
        self.refresh_prayer_schedule();
        if self.next_prayer_label != prev_label {
            changed = true;
        }
        if self.guard_tab == GuardTab::PrayerTimes && !self.config.pip_mode {
            changed = true;
        }
        let prev_prayer_rem = self.prayer_break_remaining;
        self.sync_overlays();
        self.sync_sec_timer();
        if self.prayer_break_remaining != prev_prayer_rem {
            changed = true;
        }
        if !self.timer.is_running() {
            self.sync_bridge_snapshot();
        }
        if changed {
            self.request_redraw();
        }
    }

    pub(super) fn perform_deferred_init(&mut self) {
        if self.deferred_done {
            return;
        }
        self.deferred_done = true;

        let (today, y, m, d, _) = local_date_and_hour();
        let yesterday = prev_date_str(y, m, d);
        if !self.config.webview2_migrated {
            if auto_migrate_webview2(&today, &yesterday, &mut self.config, &mut self.stats).is_ok()
            {
                self.stats
                    .recalculate_streaks(&today, self.config.daily_goal_minutes);
                let _ = self.config.save();
                let _ = self.stats.save();
                self.guard.sync_from_config(&self.config);
                if let Some(ref mut ov) = self.overlay {
                    ov.set_block_all_monitors(self.config.block_all_monitors);
                }
                self.prayer_mgr = PrayerManager::with_offset(
                    self.config.prayer_lat,
                    self.config.prayer_lng,
                    self.config.prayer_tz,
                    self.config.prayer_offset_mins,
                );
                if self.timer.phase() == SessionPhase::Idle {
                    self.sync_schedule_to_timer();
                }
            }
        } else if self.stats.history.is_empty()
            || (self.stats.health_history.is_empty() && self.stats.work_windows.is_empty())
        {
            let mut scratch_cfg = self.config.clone();
            if auto_migrate_webview2(&today, &yesterday, &mut scratch_cfg, &mut self.stats).is_ok()
            {
                if self.config.app_categories.is_empty() && !scratch_cfg.app_categories.is_empty() {
                    self.config.app_categories = scratch_cfg.app_categories;
                    let _ = self.config.save();
                }
                self.stats
                    .recalculate_streaks(&today, self.config.daily_goal_minutes);
                let _ = self.stats.save();
            }
        }

        let _ = self.audio.ensure(&self.config.ambient);
        if self.timer.is_running()
            && self.config.ambient.enabled
            && self.config.ambient.auto_play
            && !self.audio.is_playing()
        {
            self.audio.set_playing(true, &self.config.ambient);
        }

        self.refresh_prayer_schedule();
        for (exe_low, frame) in load_all_cached_icons() {
            if !self.app_icons_by_exe.contains_key(&exe_low) {
                if let Ok(bmp) = upload_frame_bitmap(&self.surface.d2d_context, &frame) {
                    self.app_icons_by_exe.insert(exe_low, bmp);
                }
            }
        }
        let bridge_port = self
            .http_bridge
            .as_ref()
            .map(|b| b.bound_port)
            .filter(|&p| p > 0)
            .unwrap_or(8766);
        self.lan_ip = detect_lan_ipv4();
        self.qr_matrix = encode_qr_v3_m(&format!("http://{}:{bridge_port}", self.lan_ip));
        if !self.config.pip_mode {
            self.refresh_running_apps();
        }
        self.load_active_gif();
        self.timer.refresh_tick_anchor(Instant::now());
        self.sync_overlays();
        self.sync_vinyl_overlay();
        self.sync_sec_timer();
        self.sync_vinyl_timer();
        self.sync_bridge_snapshot();
        self.request_redraw();
    }

    pub(super) fn on_second_tick(&mut self) {
        if let Some(ref mut ov) = self.overlay {
            ov.set_pip_mode(self.config.pip_mode);
            if ov.is_visible() && !self.config.block_all_monitors {
                ov.tick_follow_active_monitor();
            }
        }
        if self.config.pip_mode && self.overlay.as_ref().is_some_and(|ov| ov.is_visible()) {
            self.assert_pip_topmost_above_overlay();
        }
        let now = Instant::now();
        let st = unsafe { GetLocalTime() };
        let today = format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay);
        let cur_hour_idx = st.wHour as usize;
        let rolled = self.stats.rollover_if_needed(&today);
        if rolled {
            self.stats
                .recalculate_streaks(&today, self.config.daily_goal_minutes);
            let _ = self.stats.save();
        }

        // Fallback OS foreground polling so elevated launchers/games missed by SetWinEventHook
        // are always detected within 1s, or cleaned up when closed.
        let fg = unsafe { GetForegroundWindow() };
        let active_dead = self.active_app.as_ref().is_some_and(|a| {
            let hwnd = HWND(a.hwnd_raw as *mut _);
            unsafe { !IsWindow(Some(hwnd)).as_bool() || !IsWindowVisible(hwnd).as_bool() }
        });
        if active_dead
            || (!fg.0.is_null()
                && !self.overlay.as_ref().is_some_and(|ov| ov.is_overlay_hwnd(fg))
                && self.active_app.as_ref().map(|a| a.hwnd_raw) != Some(fg.0 as isize))
        {
            self.handle_foreground_event();
        }

        // Idle auto-pause guard when focusing actively
        if self.config.auto_pause_enabled
            && self.timer.phase() == SessionPhase::Focusing
            && self.timer.is_running()
            && system_idle_seconds() >= self.config.auto_pause_sec
        {
            self.timer.toggle_pause(now);
            self.is_auto_paused = true;
            self.block_countdown = None;
            self.persist_session_now();
            self.sync_overlays();
            self.sync_sec_timer();
            self.sync_bridge_snapshot();
            self.request_redraw();
            return;
        }

        let was_running = self.timer.is_running();
        let res = if self.prayer_break_remaining > 0 {
            TickResult {
                changed: false,
                phase_completed: None,
            }
        } else {
            self.timer.tick(now)
        };
        if let Some(completed_phase) = res.phase_completed {
            self.warned_5m_phase = None;
            self.warned_1m_phase = None;
            if completed_phase == SessionPhase::Resting
                && (self.config.is_health_mode || !self.config.skip_breaks)
            {
                self.stats
                    .record_health_stand(&today, self.config.daily_goal_minutes);
                let _ = self.stats.save();
            }
            if self.config.notifications_enabled {
                if completed_phase == SessionPhase::Focusing {
                    if self.timer.phase() == SessionPhase::Focusing {
                        self.audio.play_notification(
                            &self.config.focus_sound,
                            self.config.custom_focus_audio_path.as_deref(),
                        );
                        let cur = self.timer.current_period();
                        let tot = self.timer.total_periods();
                        let completed_num = cur.saturating_sub(1).max(1);
                        let chunk = self.config.focus_minutes;
                        self.notify_windows(
                            &format!("Focus Period {cur} of {tot}"),
                            &format!(
                                "Period {completed_num} done ({chunk} min)! Switching directly to period {cur}."
                            ),
                        );
                    } else {
                        self.audio.play_notification(
                            &self.config.break_sound,
                            self.config.custom_break_audio_path.as_deref(),
                        );
                        if self.timer.phase() == SessionPhase::Resting {
                            if self.config.is_health_mode {
                                self.notify_windows(
                                    "Time to Stand & Stretch!",
                                    "Session period completed! Stand up, stretch, and hydrate.",
                                );
                            } else {
                                self.notify_windows(
                                    "Time to Rest",
                                    "Focus period done! Step away from your computer for a break.",
                                );
                            }
                        } else if self.timer.phase() == SessionPhase::Idle {
                            self.notify_windows(
                                "Session Completed",
                                "Great job! Focus session completed successfully.",
                            );
                        }
                    }
                } else if completed_phase == SessionPhase::Resting {
                    self.audio.play_notification(
                        &self.config.focus_sound,
                        self.config.custom_focus_audio_path.as_deref(),
                    );
                    if self.timer.phase() == SessionPhase::Focusing {
                        self.notify_windows(
                            if self.config.is_health_mode {
                                "Posture Guard Active"
                            } else {
                                "Focus Mode Active"
                            },
                            "Break finished! Ready for your next focus period.",
                        );
                    }
                }
            }
            if self.timer.phase() == SessionPhase::Idle && self.audio.is_playing() {
                self.audio.set_playing(false, &self.config.ambient);
            }
            self.persist_session_now();
        } else if res.changed {
            if was_running && self.timer.is_running() {
                let phase_key = (self.timer.phase(), self.timer.current_period());
                let rem = self.timer.remaining_sec();
                let phase_total = self.timer.total_phase_sec();
                if phase_total > 300 && rem == 300 && self.warned_5m_phase != Some(phase_key) {
                    self.warned_5m_phase = Some(phase_key);
                    let (title, body) = match self.timer.phase() {
                        SessionPhase::Resting => (
                            "Break Ending in 5 Minutes",
                            "5 minutes left before the next focus period begins.",
                        ),
                        _ if self.config.skip_breaks
                            && self.timer.current_period() < self.timer.total_periods() =>
                        (
                            "Next Period in 5 Minutes",
                            "5 minutes left before switching to the next focus period.",
                        ),
                        _ => (
                            "Break in 5 Minutes",
                            "5 minutes left in this focus period. Prepare for your break.",
                        ),
                    };
                    self.notify_windows(title, body);
                    if self.config.notifications_enabled {
                        self.audio.play_notification(
                            &self.config.warning_sound,
                            self.config.custom_warning_audio_path.as_deref(),
                        );
                    }
                }
                let warn_sec = if phase_total <= 60 { 30 } else { 60 };
                if rem == warn_sec && self.warned_1m_phase != Some(phase_key) {
                    self.warned_1m_phase = Some(phase_key);
                    let label = if warn_sec == 30 { "30 seconds" } else { "1 minute" };
                    let (title, body) = match self.timer.phase() {
                        SessionPhase::Resting => (
                            "Break Warning",
                            format!("{label} left of break! Prepare to resume."),
                        ),
                        _ if self.config.skip_breaks
                            && self.timer.current_period() < self.timer.total_periods() =>
                        (
                            "Period Switching Soon",
                            format!("{label} left before switching to the next focus period!"),
                        ),
                        _ => (
                            if self.config.is_health_mode {
                                "Session Break Warning"
                            } else {
                                "Period Warning"
                            },
                            format!("{label} left of focus period!"),
                        ),
                    };
                    self.notify_windows(title, &body);
                    if self.config.notifications_enabled {
                        self.audio.play_notification(
                            &self.config.warning_sound,
                            self.config.custom_warning_audio_path.as_deref(),
                        );
                    }
                }
            }
            if self.config.countdown_sound_enabled
                && was_running
                && self.timer.is_running()
                && (1..=self.config.countdown_duration_secs as u32)
                    .contains(&self.timer.remaining_sec())
            {
                self.audio
                    .play_countdown_pip(self.timer.remaining_sec() as u8);
            }
        }

        let sec_step = if self.timer.is_running() && self.prayer_break_remaining == 0 {
            if res.changed || res.phase_completed.is_some() {
                self.last_guard_tick = now;
                true
            } else {
                false
            }
        } else if self.last_guard_tick.elapsed() >= Duration::from_secs(1) {
            self.last_guard_tick = now;
            true
        } else {
            false
        };

        let mut redraw = res.changed || res.phase_completed.is_some() || rolled;
        if sec_step {
            if self.timer.phase() == SessionPhase::Focusing
                && self.timer.is_running()
                && !self.config.is_health_mode
            {
                let active_exe = self
                    .active_app
                    .as_ref()
                    .map(|a| a.exe_name.as_str())
                    .unwrap_or("");
                if self.stats.record_focus_second_full(
                    &today,
                    cur_hour_idx,
                    st.wMinute as usize,
                    active_exe,
                    self.config.daily_goal_minutes,
                ) {
                    let _ = self.stats.save();
                }
            }

            let in_productive_focus = self.timer.phase() == SessionPhase::Focusing
                && self.timer.is_running()
                && !self.config.is_health_mode;
            let active_exe = self
                .active_app
                .as_ref()
                .map(|a| a.exe_name.as_str())
                .unwrap_or("");
            let active_title = if self.guard.active_title.is_empty() {
                self.active_app
                    .as_ref()
                    .map(|a| a.title.as_str())
                    .unwrap_or("")
            } else {
                &self.guard.active_title
            };
            match self
                .neutral_overstay
                .tick_one_second_with_browser_context(
                    in_productive_focus,
                    &self.config,
                    active_exe,
                    &self.guard.active_url,
                    &self.guard.active_domain,
                    active_title,
                )
            {
                NeutralOverstayEvent::CheckIn1x { app, mins } => {
                    self.stats.record_ignored_nudge(&today);
                    let _ = self.stats.save();
                    self.notify_windows(
                        "Neutral App Check-in",
                        &format!(
                            "You've been on {app} for {mins}m during Focus mode. Ready to return to work?"
                        ),
                    );
                    if self.config.notifications_enabled {
                        self.audio.play_notification(
                            &self.config.warning_sound,
                            self.config.custom_warning_audio_path.as_deref(),
                        );
                    }
                    redraw = true;
                }
                NeutralOverstayEvent::SoftBlock2x { app, mins } => {
                    self.stats.record_ignored_nudge(&today);
                    let _ = self.stats.save();
                    self.notify_windows(
                        "Time to Refocus",
                        &format!(
                            "{mins}m on {app} during Focus mode. Returning to your workspace!"
                        ),
                    );
                    if self.config.notifications_enabled {
                        self.audio.play_notification(
                            &self.config.warning_sound,
                            self.config.custom_warning_audio_path.as_deref(),
                        );
                    }
                    redraw = true;
                }
                NeutralOverstayEvent::Recovered => {
                    self.status_hint = Some("Focus restored! 2m sustained work completed.".to_string());
                    self.notify_windows(
                        "Focus Restored",
                        "Great job! 2 minutes of sustained focus completed. Neutral app access restored.",
                    );
                    if self.config.notifications_enabled {
                        self.audio.play_notification(
                            &self.config.focus_sound,
                            self.config.custom_focus_audio_path.as_deref(),
                        );
                    }
                    redraw = true;
                }
                NeutralOverstayEvent::None => {}
            }

            if self.timer.phase() != SessionPhase::Idle {
                self.session_save_tick = (self.session_save_tick + 1) % 5;
                if self.session_save_tick == 0 {
                    self.persist_session_now();
                }
            }
            self.periodic_trim_tick = (self.periodic_trim_tick + 1) % 60;
            if self.periodic_trim_tick == 0 {
                trim_working_set();
            }

            self.guard.tick_passes_one_second();

            // Blocked app 5s countdown enforcement (terminates launchers/games; falls back to FocusBlock if protected)
            if let Some((hwnd_raw, rem)) = self.block_countdown {
                if self.timer.phase() != SessionPhase::Focusing
                    || !self.timer.is_running()
                    || !self.config.auto_close_blocked_apps
                {
                    self.block_countdown = None;
                    redraw = true;
                } else if rem <= 1 {
                    let closed = close_window_gracefully(hwnd_raw);
                    let name = self
                        .active_app
                        .as_ref()
                        .map(|a| a.exe_name.clone())
                        .unwrap_or_else(|| "distracting app".to_string());
                    self.block_countdown = None;
                    let hwnd = HWND(hwnd_raw as *mut _);
                    let still_alive = unsafe { IsWindow(Some(hwnd)).as_bool() && IsWindowVisible(hwnd).as_bool() };
                    if !still_alive || closed {
                        self.status_hint = Some(format!("Closed blocked app: {name}"));
                        self.blocked_app_active = None;
                        self.active_app = None;
                    } else {
                        self.blocked_app_active = Some(name.clone());
                        self.status_hint = Some(format!("Blocking overlay active for {name}"));
                    }
                    redraw = true;
                } else {
                    self.block_countdown = Some((hwnd_raw, rem - 1));
                    redraw = true;
                }
            }

            if self.prayer_break_remaining > 0 {
                redraw = true;
            }
            if self.guard_tab == GuardTab::PrayerTimes && !self.config.pip_mode {
                redraw = true;
            }
            self.refresh_prayer_schedule();
            if self.config.prayer_enabled
                && self.prayer_break_remaining == 0
                && self.next_prayer_secs > 0
                && self.next_prayer_secs <= self.config.prayer_advance_mins * 60
                && !self.next_prayer_name.is_empty()
            {
                let adv_key = format!("adv:{}:{}", self.prayer_date, self.next_prayer_name);
                if self.last_prayer_adv_key != adv_key {
                    self.last_prayer_adv_key = adv_key;
                    let pname = self.next_prayer_name.clone();
                    let mins = ((self.next_prayer_secs + 59) / 60).max(1);
                    self.notify_windows(
                        "Pengingat Sholat",
                        &format!("Waktu {pname} sekitar {mins} menit lagi."),
                    );
                    if self.config.notifications_enabled {
                        self.audio.play_notification(
                            &self.config.warning_sound,
                            self.config.custom_warning_audio_path.as_deref(),
                        );
                    }
                }
            }

            // 5-second countdown chime & visual update before Prayer Break
            if self.config.prayer_enabled
                && self.config.prayer_break_enabled
                && self.prayer_break_remaining == 0
                && (1..=5).contains(&self.next_prayer_secs)
                && !self.next_prayer_name.is_empty()
            {
                if self.config.countdown_sound_enabled {
                    self.audio.play_countdown_pip(self.next_prayer_secs as u8);
                }
                redraw = true;
            }
        }
        if sec_step || redraw {
            self.sync_overlays();
            self.sync_sec_timer();
            self.sync_bridge_snapshot();
        }
        if redraw {
            self.request_redraw();
        }
    }
}
