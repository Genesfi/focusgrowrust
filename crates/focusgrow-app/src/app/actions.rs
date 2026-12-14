use focusgrow_audio::{next_sound_style, AMBIENT_PRESETS, AMBIENT_TRACKS};
use focusgrow_core::gif_store::{
    import_gif_into_store, remove_recent_gif, select_recent_gif,
};
use focusgrow_core::{
    default_productive_browser_keywords, AmbientMode, AppConfig, GifDisplayMode, PersistedSession, PipStyle, SessionPhase,
    VinylSide,
};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{
    LPARAM, WPARAM,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, PostMessageW,
    ShowWindow, SC_MOVE, SW_HIDE, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, WM_SYSCOMMAND,
};

use crate::file_dialog;
use crate::smtc::SystemMediaBridge;
use crate::ui::{
    blocked_apps_capacity, build_share_report_text, compute_layout, export_share_card_png,
    period_app_breakdown, AppFilter, ControlId, GuardTab, NumericEditField, SettingsTab,
    StatsPeriod, ACCENT_PRESETS, TIMER_THEMES,
};
use crate::updater::{AppUpdater, UpdateStatus};
use crate::ytmpx::{
    MediaCommand, YtmpxBridge,
};
use super::platform::{
    copy_image_file_to_clipboard, copy_text_to_clipboard, local_date_and_hour, trim_working_set,
};
use super::state::{AppState, DragSlider};

impl AppState {
    pub(super) fn update_slider_from_x(&mut self, x_dip: f32) {
        let Some(which) = self.dragging_slider else {
            return;
        };
        let (w_dip, h_dip) = self.surface.dip_size();
        let layout = compute_layout(&self.layout_query(w_dip, h_dip));
        match which {
            DragSlider::Opacity => {
                if let Some(slider) = layout.opacity_slider_rect {
                    let norm = ((x_dip - slider.x) / slider.w.max(1.0)).clamp(0.0, 1.0);
                    let next = (15.0 + norm * 85.0).round() as u8;
                    if next != self.config.gif_opacity {
                        self.config.gif_opacity = next;
                        self.render_now();
                    }
                }
            }
            DragSlider::VinylSpeed => {
                if let Some(slider) = layout.hit_rects.iter().rev().find(|h| h.id == ControlId::VinylSpeedSlider).map(|h| h.rect) {
                    let norm = ((x_dip - slider.x) / slider.w.max(1.0)).clamp(0.0, 1.0);
                    let next = (1.0 + norm * 29.0).round();
                    if (next - self.config.vinyl_speed_sec).abs() > 0.1 {
                        self.config.vinyl_speed_sec = next;
                        self.sync_vinyl_overlay();
                        self.render_now();
                    }
                }
            }
            DragSlider::VinylSize => {
                if let Some(slider) = layout.hit_rects.iter().rev().find(|h| h.id == ControlId::VinylSizeSlider).map(|h| h.rect) {
                    let norm = ((x_dip - slider.x) / slider.w.max(1.0)).clamp(0.0, 1.0);
                    let steps = ((norm * (850.0 - 120.0)) / 10.0).round() * 10.0;
                    let next = (120 + steps as i32).clamp(120, 850);
                    if next != self.config.vinyl_size_px {
                        self.config.vinyl_size_px = next;
                        self.sync_vinyl_overlay();
                        self.render_now();
                    }
                }
            }
            DragSlider::AmbientMaster => {
                if let Some(slider) = layout.hit_rects.iter().rev().find(|h| h.id == ControlId::AmbientMasterSlider).map(|h| h.rect) {
                    let norm = ((x_dip - slider.x) / slider.w.max(1.0)).clamp(0.0, 1.0);
                    let next = (norm * 100.0).round() as u8;
                    if next != self.config.ambient.master_volume {
                        self.config.ambient.master_volume = next;
                        self.audio.sync(&self.config.ambient);
                        self.render_now();
                    }
                }
            }
            DragSlider::AmbientTrack(idx) => {
                if let Some(slider) = layout.hit_rects.iter().rev().find(|h| h.id == ControlId::AmbientTrackSlider(idx)).map(|h| h.rect) {
                    if let Some(meta) = AMBIENT_TRACKS.get(idx) {
                        let norm = ((x_dip - slider.x) / slider.w.max(1.0)).clamp(0.0, 1.0);
                        let next = (norm * 100.0).round() as u8;
                        if let Some(tr) = self.config.ambient.track_mut(meta.id) {
                            if next != tr.volume {
                                tr.volume = next;
                                let slot = if self.config.ambient.active_preset == "custom_2" { 1 } else { 0 };
                                self.config.ambient.save_current_as_custom(slot);
                                self.audio.sync(&self.config.ambient);
                                self.render_now();
                            }
                        }
                    }
                }
            }
        }
    }

    pub(super) fn handle_slider_wheel(&mut self, id: ControlId, delta: i16) -> bool {
        let steps = delta as f32 / 120.0;
        match id {
            ControlId::OpacitySlider => {
                let change = (steps * 5.0).round() as i32;
                let next = (self.config.gif_opacity as i32 + change).clamp(15, 100) as u8;
                if next != self.config.gif_opacity {
                    self.config.gif_opacity = next;
                    let _ = self.config.save();
                    self.render_now();
                }
                true
            }
            ControlId::VinylSpeedSlider => {
                let change = (steps * 1.0).round();
                let next = (self.config.vinyl_speed_sec + change).clamp(1.0, 30.0);
                if (next - self.config.vinyl_speed_sec).abs() > 0.05 {
                    self.config.vinyl_speed_sec = next;
                    let _ = self.config.save();
                    self.sync_vinyl_overlay();
                    self.render_now();
                }
                true
            }
            ControlId::VinylSizeSlider => {
                let change = (steps * 20.0).round() as i32;
                let next = (self.config.vinyl_size_px + change).clamp(120, 850);
                if next != self.config.vinyl_size_px {
                    self.config.vinyl_size_px = next;
                    let _ = self.config.save();
                    self.sync_vinyl_overlay();
                    self.render_now();
                }
                true
            }
            ControlId::AmbientMasterSlider => {
                let change = (steps * 5.0).round() as i32;
                let next = (self.config.ambient.master_volume as i32 + change).clamp(0, 100) as u8;
                if next != self.config.ambient.master_volume {
                    self.config.ambient.master_volume = next;
                    let _ = self.config.save();
                    self.audio.sync(&self.config.ambient);
                    self.render_now();
                }
                true
            }
            ControlId::AmbientTrackSlider(idx) => {
                if let Some(meta) = AMBIENT_TRACKS.get(idx) {
                    if let Some(tr) = self.config.ambient.track_mut(meta.id) {
                        let change = (steps * 5.0).round() as i32;
                        let next = (tr.volume as i32 + change).clamp(0, 100) as u8;
                        if next != tr.volume {
                            tr.volume = next;
                            let slot = if self.config.ambient.active_preset == "custom_2" { 1 } else { 0 };
                            self.config.ambient.save_current_as_custom(slot);
                            let _ = self.config.save();
                            self.audio.sync(&self.config.ambient);
                            self.render_now();
                        }
                    }
                }
                true
            }
            _ => false,
        }
    }

    pub(super) fn handle_click(&mut self, id: ControlId, x_dip: f32) {
        let now = Instant::now();
        if id != ControlId::BtnAppSearchBox && self.search_focused {
            self.search_focused = false;
        }
        if id != ControlId::BtnSiteSearchBox && id != ControlId::BtnSiteAdd && id != ControlId::BtnSiteClear && self.site_input_focused {
            self.site_input_focused = false;
        }
        if id != ControlId::BtnNeutralKeywordBox
            && id != ControlId::BtnNeutralKeywordAdd
            && id != ControlId::BtnNeutralKeywordClear
            && self.keyword_input_focused
        {
            self.keyword_input_focused = false;
        }
        let target_num = match id {
            ControlId::InputTotalMins => Some(NumericEditField::TotalMins),
            ControlId::InputPeriodMins => Some(NumericEditField::PeriodMins),
            ControlId::InputBreakMins => Some(NumericEditField::BreakMins),
            _ => None,
        };
        if self.num_edit_field != target_num {
            self.commit_numeric_edit();
        }
        match id {
            ControlId::DragBar => unsafe {
                let _ = ReleaseCapture();
                let _ = PostMessageW(
                    Some(self.hwnd),
                    WM_SYSCOMMAND,
                    WPARAM((SC_MOVE | 0x0002) as usize),
                    LPARAM(0),
                );
            },
            ControlId::BtnMinimize => unsafe {
                let _ = ShowWindow(self.hwnd, SW_MINIMIZE);
            },
            ControlId::BtnMaximizeRestore => {
                if !self.config.pip_mode {
                    unsafe {
                        let cmd = if self.is_maximized { SW_RESTORE } else { SW_MAXIMIZE };
                        let _ = ShowWindow(self.hwnd, cmd);
                    }
                    self.is_maximized = !self.is_maximized;
                }
            }
            ControlId::BtnClose => {
                self.persist_session_now();
                if self.config.minimize_to_tray {
                    let accent = self.effective_accent().to_string();
                    unsafe {
                        let _ = ShowWindow(self.hwnd, SW_HIDE);
                    }
                    if let Some(ref mut v) = self.peeking_vinyl {
                        v.update_settings(
                            false,
                            false,
                            false,
                            self.config.pip_peeking_vinyl_side,
                            self.config.vinyl_size_px,
                            self.config.vinyl_speed_sec,
                            self.config.show_vinyl_spindle,
                            &accent,
                        );
                    }
                } else {
                    self.is_closing = true;
                    self.force_quit = true;
                    unsafe {
                        let _ = DestroyWindow(self.hwnd);
                    }
                }
            }
            ControlId::BtnTogglePip => self.toggle_pip(),
            ControlId::BtnTogglePipStyle => self.toggle_pip_style(),
            ControlId::BtnPipStyleCard => {
                if self.config.pip_style != PipStyle::Card {
                    self.config.pip_style = PipStyle::Card;
                    let _ = self.config.save();
                    if self.config.pip_mode {
                        self.apply_pip_geometry();
                        self.sync_vinyl_overlay();
                    }
                    self.request_redraw();
                }
            }
            ControlId::BtnPipStyleCapsule => {
                if self.config.pip_style != PipStyle::Capsule {
                    self.config.pip_style = PipStyle::Capsule;
                    let _ = self.config.save();
                    if self.config.pip_mode {
                        self.apply_pip_geometry();
                        self.sync_vinyl_overlay();
                    }
                    self.request_redraw();
                }
            }
            ControlId::BtnToggleCapsuleAlbumBg => {
                self.config.pip_capsule_album_bg = !self.config.pip_capsule_album_bg;
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnToggleCapsuleAlbumSpin => {
                self.config.pip_capsule_album_spin = !self.config.pip_capsule_album_spin;
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnCapsuleAlbumOpacity => {
                self.config.pip_capsule_album_opacity = match self.config.pip_capsule_album_opacity {
                    0..=25 => 35,
                    26..=40 => 50,
                    41..=65 => 75,
                    66..=85 => 100,
                    _ => 20,
                };
                self.config.sanitize();
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnTopToolbarPip => {
                self.config.auto_pip_on_blur = !self.config.auto_pip_on_blur;
                self.status_hint = None;
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::InputTotalMins => {
                self.num_edit_field = Some(NumericEditField::TotalMins);
                self.num_edit_buf = self.config.total_focus_minutes.to_string();
                self.num_edit_fresh = true;
                self.request_redraw();
            }
            ControlId::InputPeriodMins => {
                self.num_edit_field = Some(NumericEditField::PeriodMins);
                self.num_edit_buf = self.config.focus_minutes.to_string();
                self.num_edit_fresh = true;
                self.request_redraw();
            }
            ControlId::InputBreakMins => {
                self.num_edit_field = Some(NumericEditField::BreakMins);
                self.num_edit_buf = self.config.break_minutes.to_string();
                self.num_edit_fresh = true;
                self.request_redraw();
            }
            ControlId::BtnTopToolbarSound => {
                self.show_ambient_mixer = !self.show_ambient_mixer;
                if self.show_ambient_mixer {
                    self.settings_tab = None;
                    self.show_stats_modal = false;
                    self.show_share_modal = false;
                    self.show_goal_modal = false;
                    self.show_prayer_modal = false;
                    self.prayer_search_focused = false;
                    self.settings_scroll = 0.0;
                }
                self.sync_vinyl_timer();
                self.request_redraw();
            }
            ControlId::BtnOpenStats => {
                self.show_stats_modal = !self.show_stats_modal;
                self.show_share_modal = false;
                if self.show_stats_modal {
                    self.settings_tab = None;
                    self.show_ambient_mixer = false;
                    self.show_goal_modal = false;
                    self.show_prayer_modal = false;
                    self.prayer_search_focused = false;
                    self.settings_scroll = 0.0;
                    self.ensure_stats_icons();
                }
                self.sync_vinyl_timer();
                self.request_redraw();
            }
            ControlId::BtnOpenShareCard => {
                self.share_yesterday = self.stats_period == StatsPeriod::Yesterday;
                self.ensure_stats_icons();
                self.show_share_modal = true;
                self.request_redraw();
            }
            ControlId::BtnShareDayToday => {
                self.share_yesterday = false;
                self.request_redraw();
            }
            ControlId::BtnShareDayYesterday => {
                self.share_yesterday = true;
                self.request_redraw();
            }
            ControlId::BtnShareCopyText => {
                let txt = self.run_with_minimal_view(|v| build_share_report_text(v, self.share_yesterday));
                if copy_text_to_clipboard(&txt) {
                    self.status_hint = Some("Copied Share Report text to clipboard!".to_string());
                } else {
                    self.status_hint = Some("Failed to copy report text".to_string());
                }
                self.request_redraw();
            }
            ControlId::BtnShareCopyImage => {
                let tmp_png = std::env::temp_dir().join("focusgrow_share_card.png");
                let res = self.run_with_minimal_view(|v| {
                    export_share_card_png(
                        &self.surface.d2d_context,
                        &self.surface.d2d_factory,
                        &self.surface.dwrite_factory,
                        v,
                        &tmp_png,
                    )
                });
                match res {
                    Ok(()) if copy_image_file_to_clipboard(&tmp_png) => {
                        self.status_hint = Some("Share Card image copied to clipboard!".to_string());
                    }
                    Ok(()) => {
                        self.status_hint = Some("Failed copying image to clipboard".to_string());
                    }
                    Err(err) => {
                        self.status_hint = Some(format!("Share Card error: {err}"));
                    }
                }
                self.request_redraw();
            }
            ControlId::BtnShareSavePng => {
                let (today, ..) = local_date_and_hour();
                let target_date = if self.share_yesterday {
                    focusgrow_core::stats::prev_iso_date(&today)
                } else {
                    today
                };
                let default_name = format!("FocusGrow_Report_{target_date}.png");
                self.in_file_dialog = true;
                let picked = file_dialog::save_png_file(&default_name);
                self.in_file_dialog = false;
                if let Ok(Some(out_path)) = picked {
                    let res = self.run_with_minimal_view(|v| {
                        export_share_card_png(
                            &self.surface.d2d_context,
                            &self.surface.d2d_factory,
                            &self.surface.dwrite_factory,
                            v,
                            &out_path,
                        )
                    });
                    match res {
                        Ok(()) => {
                            self.status_hint = Some(format!("Saved PNG: {}", out_path.display()));
                        }
                        Err(err) => {
                            self.status_hint = Some(format!("Save PNG error: {err}"));
                        }
                    }
                    self.request_redraw();
                }
            }
            ControlId::BtnEditGoal => {
                self.show_goal_modal = !self.show_goal_modal;
                if self.show_goal_modal {
                    self.settings_tab = None;
                    self.show_ambient_mixer = false;
                    self.show_stats_modal = false;
                    self.show_share_modal = false;
                    self.show_prayer_modal = false;
                    self.prayer_search_focused = false;
                }
                self.sync_vinyl_timer();
                self.request_redraw();
            }
            ControlId::BtnGoalHours(hrs) => {
                self.config.daily_goal_minutes = (hrs * 60).clamp(60, 720);
                let (today, ..) = local_date_and_hour();
                self.stats
                    .recalculate_streaks(&today, self.config.daily_goal_minutes);
                let _ = self.config.save();
                let _ = self.stats.save();
                self.request_redraw();
            }
            ControlId::BtnHealthGoalBreaks(breaks) => {
                self.stats.health_daily_goal_breaks = breaks.clamp(1, 20);
                let (today, ..) = local_date_and_hour();
                self.stats
                    .recalculate_streaks(&today, self.config.daily_goal_minutes);
                let _ = self.stats.save();
                self.request_redraw();
            }
            ControlId::BtnStatsPeriod(p) => {
                self.stats_period = p;
                self.settings_scroll = 0.0;
                self.ensure_stats_icons();
                self.request_redraw();
            }
            ControlId::BtnHeatmapPrev => {
                self.heatmap_offset_months = (self.heatmap_offset_months + 1).min(12);
                self.request_redraw();
            }
            ControlId::BtnHeatmapNext => {
                self.heatmap_offset_months = self.heatmap_offset_months.saturating_sub(1);
                self.request_redraw();
            }
            ControlId::BtnBlockAppFromStats(idx) => {
                let (today, ..) = local_date_and_hour();
                let apps = period_app_breakdown(&self.stats, &today, self.stats_period);
                if let Some((exe_owned, _)) = apps.get(idx) {
                    if let Some(pos) = self
                        .config
                        .blacklist_apps
                        .iter()
                        .position(|b| b.eq_ignore_ascii_case(exe_owned))
                    {
                        self.config.blacklist_apps.remove(pos);
                        self.status_hint = Some(format!("Unblocked {exe_owned}"));
                    } else if !exe_owned.eq_ignore_ascii_case("focusgrow-app.exe") {
                        self.config.blacklist_apps.push(exe_owned.clone());
                        self.status_hint = Some(format!("Blocked {exe_owned}"));
                    }
                    self.guard.sync_from_config(&self.config);
                    let _ = self.config.save();
                    self.evaluate_foreground_guard();
                    self.sync_bridge_snapshot();
                    self.request_redraw();
                }
            }
            ControlId::BtnCycleAppCategory(idx) => {
                let (today, ..) = local_date_and_hour();
                let apps = period_app_breakdown(&self.stats, &today, self.stats_period);
                if let Some((exe_owned, _)) = apps.get(idx) {
                    let next = self.config.cycle_app_category(exe_owned);
                    let _ = self.config.save();
                    self.status_hint = Some(format!("{exe_owned} set to {}", next.to_uppercase()));
                    self.request_redraw();
                }
            }
            ControlId::BtnModeFocus => {
                self.config.is_health_mode = false;
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnModeHealth => {
                self.config.is_health_mode = true;
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnTotalUp => {
                let step = self.config.focus_minutes.max(1);
                let cur = self.config.total_focus_minutes;
                let next = if cur < step {
                    let delta = if cur < 5 { 1 } else { 5 };
                    (cur + delta).min(step)
                } else {
                    let candidate = (cur / step) * step + step;
                    candidate.min(720)
                };
                self.config.total_focus_minutes = next.clamp(1, 720);
                self.config.sanitize();
                self.sync_schedule_to_timer();
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnTotalDown => {
                let step = self.config.focus_minutes.max(1);
                let cur = self.config.total_focus_minutes;
                let next = if cur <= step {
                    if cur <= 5 {
                        cur.saturating_sub(1)
                    } else {
                        cur.saturating_sub(5)
                    }
                } else {
                    let mut prev = ((cur + step - 1) / step) * step - step;
                    if prev >= cur {
                        prev = prev.saturating_sub(step);
                    }
                    prev.max(step)
                };
                self.config.total_focus_minutes = next.clamp(1, 720);
                self.config.sanitize();
                self.sync_schedule_to_timer();
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnChunkUp => {
                let cur = self.config.focus_minutes;
                let next = if cur < 5 { cur + 1 } else { cur + 5 };
                self.config.focus_minutes = next.clamp(1, 180);
                self.config.sanitize();
                self.sync_schedule_to_timer();
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnChunkDown => {
                let cur = self.config.focus_minutes;
                let next = if cur <= 5 { cur.saturating_sub(1) } else { cur.saturating_sub(5) };
                self.config.focus_minutes = next.clamp(1, 180);
                self.config.sanitize();
                self.sync_schedule_to_timer();
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnBreakUp => {
                let cur = self.config.break_minutes;
                let next = if cur < 5 { cur + 1 } else { cur + 5 };
                self.config.break_minutes = next.clamp(1, 60);
                self.config.sanitize();
                self.sync_schedule_to_timer();
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnBreakDown => {
                let cur = self.config.break_minutes;
                let next = if cur <= 5 { cur.saturating_sub(1) } else { cur.saturating_sub(5) };
                self.config.break_minutes = next.clamp(1, 60);
                self.config.sanitize();
                self.sync_schedule_to_timer();
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnToggleSkipBreaks => {
                self.config.skip_breaks = !self.config.skip_breaks;
                self.sync_schedule_to_timer();
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnPlayPause => {
                let starting_idle = self.timer.phase() == SessionPhase::Idle;
                self.is_auto_paused = false;
                self.status_hint = None;
                self.timer.toggle_pause(now);
                if starting_idle {
                    self.warned_5m_phase = None;
                    self.warned_1m_phase = None;
                    if self.config.notifications_enabled {
                        self.audio.play_notification(
                            &self.config.focus_sound,
                            self.config.custom_focus_audio_path.as_deref(),
                        );
                    }
                    if self.config.is_health_mode {
                        self.notify_windows(
                            "Posture Guard Started",
                            "Session started! Relax your shoulders and maintain good posture.",
                        );
                    } else {
                        self.notify_windows(
                            "Focus Mode Started",
                            &format!(
                                "Session started! Period 1 of {}. Stay focused!",
                                self.timer.total_periods().max(1)
                            ),
                        );
                    }
                }
                if starting_idle && self.config.auto_pip && !self.config.pip_mode {
                    self.toggle_pip();
                }
                if starting_idle
                    && self.timer.is_running()
                    && self.config.ambient.enabled
                    && self.config.ambient.auto_play
                    && !self.audio.is_playing()
                {
                    self.audio.set_playing(true, &self.config.ambient);
                }
                self.evaluate_foreground_guard();
                self.persist_session_now();
                self.sync_overlays();
                self.sync_vinyl_timer();
                self.sync_sec_timer();
                self.sync_bridge_snapshot();
                self.request_redraw();
            }
            ControlId::BtnReset => {
                self.is_auto_paused = false;
                self.block_countdown = None;
                self.timer.stop();
                PersistedSession::clear();
                self.guard.reset_session_passes();
                if self.audio.is_playing() {
                    self.audio.set_playing(false, &self.config.ambient);
                }
                self.sync_overlays();
                self.sync_vinyl_timer();
                self.sync_sec_timer();
                self.sync_bridge_snapshot();
                self.request_redraw();
            }
            ControlId::BtnSkip => {
                self.is_auto_paused = false;
                self.block_countdown = None;
                self.timer.skip_phase(now);
                self.evaluate_foreground_guard();
                self.persist_session_now();
                self.sync_overlays();
                self.sync_sec_timer();
                self.sync_bridge_snapshot();
                self.request_redraw();
            }
            ControlId::BtnTopToolbarGif => {
                if self.settings_tab == Some(SettingsTab::Appearance) && self.settings_scroll > 240.0 {
                    self.settings_tab = None;
                } else {
                    self.settings_tab = Some(SettingsTab::Appearance);
                    self.settings_scroll = 385.0;
                }
                self.sync_vinyl_timer();
                self.request_redraw();
            }
            ControlId::BtnTopToolbarAppearance => {
                self.show_ambient_mixer = false;
                self.show_stats_modal = false;
                self.show_share_modal = false;
                self.show_goal_modal = false;
                self.show_prayer_modal = false;
                self.prayer_search_focused = false;
                if self.settings_tab.is_some() {
                    self.settings_tab = None;
                } else {
                    let tab = SettingsTab::from_key(&self.config.last_settings_tab);
                    self.settings_tab = Some(tab);
                    self.settings_scroll = 0.0;
                }
                self.last_vinyl_tick = Instant::now();
                self.sync_vinyl_timer();
                self.request_redraw();
            }
            ControlId::BtnTopToolbarMusic => {
                self.show_ambient_mixer = false;
                self.show_stats_modal = false;
                self.show_share_modal = false;
                self.show_goal_modal = false;
                self.show_prayer_modal = false;
                self.prayer_search_focused = false;
                if self.settings_tab == Some(SettingsTab::MobileSync) {
                    self.settings_tab = None;
                } else {
                    self.settings_tab = Some(SettingsTab::MobileSync);
                    self.config.last_settings_tab = SettingsTab::MobileSync.key().to_string();
                    let _ = self.config.save();
                    self.settings_scroll = 0.0;
                }
                self.last_vinyl_tick = Instant::now();
                self.sync_vinyl_timer();
                self.request_redraw();
            }
            ControlId::BtnSettingsTab(tab) => {
                self.show_ambient_mixer = false;
                self.show_stats_modal = false;
                self.show_share_modal = false;
                self.show_goal_modal = false;
                self.show_prayer_modal = false;
                self.prayer_search_focused = false;
                self.settings_tab = Some(tab);
                self.config.last_settings_tab = tab.key().to_string();
                let _ = self.config.save();
                self.settings_scroll = 0.0;
                self.last_vinyl_tick = Instant::now();
                self.sync_vinyl_timer();
                self.request_redraw();
            }
            ControlId::BtnCloseModal | ControlId::ModalBackdrop => {
                if self.show_share_modal {
                    self.show_share_modal = false;
                } else if self.show_prayer_modal {
                    self.show_prayer_modal = false;
                    self.prayer_search_focused = false;
                } else {
                    self.settings_tab = None;
                    self.show_ambient_mixer = false;
                    self.show_stats_modal = false;
                    self.show_goal_modal = false;
                }
                self.sync_vinyl_timer();
                self.request_redraw();
            }
            ControlId::ModalSurface => {}
            ControlId::BtnGuardTabApps => {
                self.guard_tab = GuardTab::BlockedApps;
                self.app_scroll = 0;
                self.site_input_focused = false;
                if !self.config.pip_mode {
            self.refresh_running_apps();
        }
                self.request_redraw();
            }
            ControlId::BtnGuardTabSites => {
                self.guard_tab = GuardTab::RestrictedSites;
                self.site_scroll = 0;
                self.site_input_focused = false;
                self.request_redraw();
            }
            ControlId::BtnGuardTabPrayer => {
                self.guard_tab = GuardTab::PrayerTimes;
                self.site_input_focused = false;
                self.refresh_prayer_schedule();
                self.request_redraw();
            }
            ControlId::BtnGuardRefreshApps => {
                self.guard_refresh_spin_until = Some(Instant::now() + Duration::from_millis(450));
                self.sync_vinyl_timer();
                if !self.config.pip_mode {
            self.refresh_running_apps();
        }
                self.request_redraw();
            }
            ControlId::BtnFilterAll => {
                self.app_filter = AppFilter::All;
                self.app_scroll = 0;
                self.request_redraw();
            }
            ControlId::BtnFilterBlocked => {
                self.app_filter = AppFilter::Blocked;
                self.app_scroll = 0;
                self.request_redraw();
            }
            ControlId::BtnFilterAccessible => {
                self.app_filter = AppFilter::Accessible;
                self.app_scroll = 0;
                self.request_redraw();
            }
            ControlId::BtnAppSearchBox => {
                self.search_focused = true;
                self.request_redraw();
            }
            ControlId::BtnAppSearchClear => {
                self.search_query.clear();
                self.app_scroll = 0;
                self.request_redraw();
            }
            ControlId::BtnAppSort => {
                self.app_sort = self.app_sort.next();
                self.app_scroll = 0;
                self.request_redraw();
            }
            ControlId::BtnRingTheme(idx) => {
                if let Some((key, _)) = TIMER_THEMES.get(idx) {
                    self.config.timer_theme = (*key).to_string();
                    let _ = self.config.save();
                    self.sync_vinyl_timer();
                    self.request_redraw();
                }
            }
            ControlId::BtnToggleHourglassRotate => {
                self.config.auto_rotate_hourglass = !self.config.auto_rotate_hourglass;
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnToggleStealthPeek => {
                self.config.stealth_hover_peek = !self.config.stealth_hover_peek;
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnAmbientDefault => {
                self.config.ambient_mode = AmbientMode::Default;
                let _ = self.config.save();
                self.gpu_anim = None;
                self.loaded_gif_path = None;
                trim_working_set();
                self.load_active_gif();
                self.sync_vinyl_timer();
                self.request_redraw();
            }
            ControlId::BtnAmbientYtMusic => {
                self.config.ambient_mode = AmbientMode::YtMusic;
                let _ = self.config.save();
                self.gpu_anim = None;
                self.loaded_gif_path = None;
                trim_working_set();
                self.load_active_gif();
                self.last_vinyl_tick = Instant::now();
                self.sync_vinyl_timer();
                self.request_redraw();
            }
            ControlId::BtnAmbientCustom => {
                self.config.ambient_mode = AmbientMode::Custom;
                let _ = self.config.save();
                self.load_active_gif();
                self.sync_vinyl_timer();
                self.request_redraw();
            }
            ControlId::BtnUploadGif => {
                self.in_file_dialog = true;
                let picked = file_dialog::pick_image_file();
                self.in_file_dialog = false;
                if let Ok(Some(src_path)) = picked {
                    let gifs_dir = AppConfig::gifs_dir();
                    match import_gif_into_store(&src_path, &gifs_dir, &mut self.config) {
                        Ok(dest_path) => {
                            let _ = self.config.save();
                            self.load_gif_from_path(&dest_path);
                        }
                        Err(err) => {
                            self.status_hint = Some(format!("Import error: {err}"));
                        }
                    }
                    self.request_redraw();
                }
            }
            ControlId::BtnGifCircle => {
                self.config.gif_display_mode = GifDisplayMode::Circle;
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnGifFull => {
                self.config.gif_display_mode = GifDisplayMode::Full;
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::OpacitySlider => {
                self.dragging_slider = Some(DragSlider::Opacity);
                unsafe {
                    SetCapture(self.hwnd);
                }
                self.update_slider_from_x(x_dip);
            }
            ControlId::RecentGifSelect(idx) => {
                if let Some(item) = self.config.recent_gifs.get(idx).cloned() {
                    let gifs_dir = AppConfig::gifs_dir();
                    if select_recent_gif(&item.id, &gifs_dir, &mut self.config).is_some() {
                        let _ = self.config.save();
                        self.load_active_gif();
                        self.request_redraw();
                    }
                }
            }
            ControlId::RecentGifDelete(idx) => {
                if let Some(item) = self.config.recent_gifs.get(idx).cloned() {
                    let gifs_dir = AppConfig::gifs_dir();
                    remove_recent_gif(&item.id, &gifs_dir, &mut self.config);
                    let _ = self.config.save();
                    self.load_active_gif();
                    self.request_redraw();
                }
            }
            ControlId::BtnClearRecentGifs => {
                let gifs_dir = AppConfig::gifs_dir();
                for item in self.config.recent_gifs.clone() {
                    remove_recent_gif(&item.id, &gifs_dir, &mut self.config);
                }
                let _ = self.config.save();
                self.load_active_gif();
                self.request_redraw();
            }
            ControlId::VinylSpeedSlider => {
                self.dragging_slider = Some(DragSlider::VinylSpeed);
                unsafe {
                    SetCapture(self.hwnd);
                }
                self.update_slider_from_x(x_dip);
            }
            ControlId::VinylSizeSlider => {
                self.dragging_slider = Some(DragSlider::VinylSize);
                unsafe {
                    SetCapture(self.hwnd);
                }
                self.update_slider_from_x(x_dip);
            }
            ControlId::BtnVinylSpeedPreset(idx) => {
                if let Some(speed) = [3.0f32, 6.0, 10.0, 16.0].get(idx) {
                    self.config.vinyl_speed_sec = *speed;
                    let _ = self.config.save();
                    self.sync_vinyl_overlay();
                    self.request_redraw();
                }
            }
            ControlId::BtnVinylSizePreset(idx) => {
                if let Some(sz) = [150i32, 340, 680].get(idx) {
                    self.config.vinyl_size_px = *sz;
                    let _ = self.config.save();
                    self.sync_vinyl_overlay();
                    self.request_redraw();
                }
            }
            ControlId::AccentPreset(idx) => {
                if let Some((_, hex)) = ACCENT_PRESETS.get(idx) {
                    self.config.accent_color = (*hex).to_string();
                    let _ = self.config.save();
                    self.sync_vinyl_overlay();
                    self.request_redraw();
                }
            }
            ControlId::BtnToggleDynamicAlbum => {
                self.config.dynamic_album_enabled = !self.config.dynamic_album_enabled;
                self.recompute_dynamic_accent();
                let _ = self.config.save();
                self.sync_vinyl_overlay();
                self.request_redraw();
            }
            ControlId::BtnToggleStealthTimer => {
                self.config.stealth_active = !self.config.stealth_active;
                let _ = self.config.save();
                self.status_hint = Some(if self.config.stealth_active {
                    "Stealth Mode ON (hover timer to peek)".to_string()
                } else {
                    "Stealth Mode OFF".to_string()
                });
                self.request_redraw();
            }
            ControlId::BtnToggleComplementary => {
                self.config.use_complementary_color = !self.config.use_complementary_color;
                self.recompute_dynamic_accent();
                let _ = self.config.save();
                self.sync_vinyl_overlay();
                self.request_redraw();
            }
            ControlId::BtnToggleMediaSync => {
                self.config.media_sync_enabled = !self.config.media_sync_enabled;
                let _ = self.config.save();
                if self.config.media_sync_enabled {
                    if self.ytmpx.is_none() {
                        self.ytmpx = Some(YtmpxBridge::start(self.hwnd, Arc::clone(&self.media_updates)));
                    }
                } else {
                    self.ytmpx = None;
                    self.ytmpx_connected = false;
                }
                self.status_hint = Some(if self.config.media_sync_enabled {
                    "Browser Media Sync (:8765) Enabled".to_string()
                } else {
                    "Browser Media Sync Disabled".to_string()
                });
                self.request_redraw();
            }
            ControlId::BtnToggleSpotifySync => {
                self.config.spotify_sync_enabled = !self.config.spotify_sync_enabled;
                let _ = self.config.save();
                if self.config.spotify_sync_enabled {
                    if self.smtc.is_none() {
                        self.smtc = Some(SystemMediaBridge::start(self.hwnd, Arc::clone(&self.media_updates)));
                    }
                } else {
                    self.smtc = None;
                }
                self.status_hint = Some(if self.config.spotify_sync_enabled {
                    "Spotify & Desktop Media Sync Enabled".to_string()
                } else {
                    "Spotify & Desktop Media Sync Disabled".to_string()
                });
                self.request_redraw();
            }
            ControlId::BtnTogglePeekingVinyl => {
                self.config.pip_peeking_vinyl_enabled = !self.config.pip_peeking_vinyl_enabled;
                let _ = self.config.save();
                self.sync_vinyl_overlay();
                self.request_redraw();
            }
            ControlId::BtnToggleVinylSpindle => {
                self.config.show_vinyl_spindle = !self.config.show_vinyl_spindle;
                let _ = self.config.save();
                self.sync_vinyl_overlay();
                self.request_redraw();
            }
            ControlId::BtnToggleHideTaskbarInPip => {
                self.config.hide_taskbar_in_pip = !self.config.hide_taskbar_in_pip;
                let _ = self.config.save();
                self.apply_window_chrome();
                self.request_redraw();
            }
            ControlId::BtnVinylSideLeft => {
                self.config.pip_peeking_vinyl_side = VinylSide::Left;
                let _ = self.config.save();
                self.sync_vinyl_overlay();
                self.request_redraw();
            }
            ControlId::BtnVinylSideRight => {
                self.config.pip_peeking_vinyl_side = VinylSide::Right;
                let _ = self.config.save();
                self.sync_vinyl_overlay();
                self.request_redraw();
            }
            ControlId::BtnVinylSpeedDown => {
                self.config.vinyl_speed_sec = (self.config.vinyl_speed_sec - 1.0).clamp(1.0, 30.0);
                let _ = self.config.save();
                self.sync_vinyl_overlay();
                self.request_redraw();
            }
            ControlId::BtnVinylSpeedUp => {
                self.config.vinyl_speed_sec = (self.config.vinyl_speed_sec + 1.0).clamp(1.0, 30.0);
                let _ = self.config.save();
                self.sync_vinyl_overlay();
                self.request_redraw();
            }
            ControlId::BtnVinylSizeDown => {
                self.config.vinyl_size_px = (self.config.vinyl_size_px - 20).clamp(120, 850);
                let _ = self.config.save();
                self.sync_vinyl_overlay();
                self.request_redraw();
            }
            ControlId::BtnVinylSizeUp => {
                self.config.vinyl_size_px = (self.config.vinyl_size_px + 20).clamp(120, 850);
                let _ = self.config.save();
                self.sync_vinyl_overlay();
                self.request_redraw();
            }
            ControlId::BtnMediaPrev => self.send_media(MediaCommand::Prev),
            ControlId::BtnMediaPlayPause => self.send_media(MediaCommand::PlayPause),
            ControlId::BtnMediaNext => self.send_media(MediaCommand::Next),
            ControlId::BtnMediaToggleWindow => self.activate_or_toggle_media_player(),
            ControlId::BtnCopyMobileUrl => {
                let port = self
                    .http_bridge
                    .as_ref()
                    .map(|b| b.bound_port)
                    .filter(|&p| p > 0)
                    .unwrap_or(8766);
                let ip = if self.lan_ip.is_empty() {
                    "127.0.0.1"
                } else {
                    self.lan_ip.as_str()
                };
                let url = format!("http://{ip}:{port}");
                if copy_text_to_clipboard(&url) {
                    self.status_hint = Some(format!("Copied URL: {url}"));
                } else {
                    self.status_hint = Some(format!("Mobile URL: {url}"));
                }
                self.request_redraw();
            }
            ControlId::BtnOpenMobileUrl => {
                let port = self
                    .http_bridge
                    .as_ref()
                    .map(|b| b.bound_port)
                    .filter(|&p| p > 0)
                    .unwrap_or(8766);
                let ip = if self.lan_ip.is_empty() {
                    "127.0.0.1"
                } else {
                    self.lan_ip.as_str()
                };
                let url = format!("http://{ip}:{port}");
                let _ = std::process::Command::new("explorer.exe").arg(&url).spawn();
                self.status_hint = Some(format!("Opened {url}"));
                self.request_redraw();
            }
            ControlId::BtnTogglePrayerEnabled => {
                self.config.prayer_enabled = !self.config.prayer_enabled;
                self.refresh_prayer_schedule();
                let _ = self.config.save();
                self.sync_bridge_snapshot();
                self.request_redraw();
            }
            ControlId::BtnToggleAutoPause => {
                self.config.auto_pause_enabled = !self.config.auto_pause_enabled;
                if !self.config.auto_pause_enabled {
                    self.is_auto_paused = false;
                }
                let _ = self.config.save();
                self.sync_bridge_snapshot();
                self.request_redraw();
            }
            ControlId::BtnToggleAutoClose => {
                self.config.auto_close_blocked_apps = !self.config.auto_close_blocked_apps;
                self.evaluate_foreground_guard();
                let _ = self.config.save();
                self.sync_bridge_snapshot();
                self.request_redraw();
            }
            ControlId::BtnAutoPauseThreshold => {
                self.config.auto_pause_sec = match self.config.auto_pause_sec {
                    0..=20 => 30,
                    21..=45 => 60,
                    46..=90 => 120,
                    _ => 15,
                };
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnToggleNeutralOverstay => {
                self.config.neutral_overstay_enabled = !self.config.neutral_overstay_enabled;
                if !self.config.neutral_overstay_enabled {
                    self.neutral_overstay.reset();
                    self.sync_overlays();
                }
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnNeutralThreshold => {
                self.config.neutral_overstay_mins = match self.config.neutral_overstay_mins {
                    0..=2 => 5,
                    3..=7 => 10,
                    8..=12 => 15,
                    13..=22 => 30,
                    23..=38 => 45,
                    39..=52 => 60,
                    _ => 2,
                };
                self.config.sanitize();
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnToggleNeutralSoftblock => {
                self.config.neutral_softblock_enabled = !self.config.neutral_softblock_enabled;
                if !self.config.neutral_softblock_enabled {
                    self.neutral_overstay.softblock_active = false;
                    self.neutral_overstay.softblock_app = None;
                    self.sync_overlays();
                }
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnNeutralKeywordBox => {
                self.keyword_input_focused = true;
                self.request_redraw();
            }
            ControlId::BtnNeutralKeywordClear => {
                self.keyword_input_query.clear();
                self.request_redraw();
            }
            ControlId::BtnNeutralKeywordAdd => {
                let q = self.keyword_input_query.clone();
                self.add_productive_keywords(&q);
            }
            ControlId::BtnNeutralKeywordReset => {
                self.config.productive_browser_keywords = default_productive_browser_keywords();
                self.config.sanitize();
                let _ = self.config.save();
                self.sync_bridge_snapshot();
                self.sync_overlays();
                self.status_hint = Some("Restored default productive browser keywords".to_string());
                self.request_redraw();
            }
            ControlId::BtnNeutralKeywordRemove(idx) => {
                if idx < self.config.productive_browser_keywords.len() {
                    let removed = self.config.productive_browser_keywords.remove(idx);
                    let _ = self.config.save();
                    self.sync_bridge_snapshot();
                    self.sync_overlays();
                    self.status_hint = Some(format!("Removed keyword: {removed}"));
                    self.request_redraw();
                }
            }
            ControlId::BtnToggleBlockAllMonitors => {
                self.config.block_all_monitors = !self.config.block_all_monitors;
                if let Some(ref mut ov) = self.overlay {
                    ov.set_block_all_monitors(self.config.block_all_monitors);
                }
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnToggleAutoPip => {
                self.config.auto_pip = !self.config.auto_pip;
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnToggleAutoPipBlur => {
                self.config.auto_pip_on_blur = !self.config.auto_pip_on_blur;
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnToggleNotifications => {
                self.config.notifications_enabled = !self.config.notifications_enabled;
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnToggleCountdownSound => {
                self.config.countdown_sound_enabled = !self.config.countdown_sound_enabled;
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnCycleCountdownSecs => {
                self.config.countdown_duration_secs = match self.config.countdown_duration_secs {
                    3 => 5,
                    5 => 10,
                    _ => 3,
                };
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnCycleCountdownStyle => {
                self.config.countdown_sound_style = if self.config.countdown_sound_style == "digital" {
                    "zen".to_string()
                } else {
                    "digital".to_string()
                };
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnCycleTimerSubtitle => {
                self.config.timer_subtitle_mode = match self.config.timer_subtitle_mode.as_str() {
                    "countdown" => "finishtime".to_string(),
                    "finishtime" => "totalrem".to_string(),
                    _ => "countdown".to_string(),
                };
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnToggleCompletedFormat => {
                self.config.completed_time_format = match self.config.completed_time_format.as_str() {
                    "smart" => "decimal".to_string(),
                    "decimal" => "minutes".to_string(),
                    _ => "smart".to_string(),
                };
                self.completed_spin_until = Some(Instant::now() + Duration::from_millis(450));
                self.sync_vinyl_timer();
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnPrayerPrev => {
                let len = self.prayer_times.len();
                if len > 0 {
                    let cur = self.prayer_view_idx.unwrap_or_else(|| {
                        self.prayer_times
                            .iter()
                            .position(|p| self.next_prayer_label.starts_with(p.name))
                            .unwrap_or(0)
                    });
                    self.prayer_view_idx = Some(if cur == 0 { len - 1 } else { cur - 1 });
                    self.request_redraw();
                }
            }
            ControlId::BtnPrayerNext => {
                let len = self.prayer_times.len();
                if len > 0 {
                    let cur = self.prayer_view_idx.unwrap_or_else(|| {
                        self.prayer_times
                            .iter()
                            .position(|p| self.next_prayer_label.starts_with(p.name))
                            .unwrap_or(0)
                    });
                    self.prayer_view_idx = Some((cur + 1) % len);
                    self.request_redraw();
                }
            }
            ControlId::BtnTogglePrayerBreak => {
                self.config.prayer_break_enabled = !self.config.prayer_break_enabled;
                let _ = self.config.save();
                self.sync_bridge_snapshot();
                self.request_redraw();
            }
            ControlId::BtnPrayerAdvanceDown => {
                self.config.prayer_advance_mins = self.config.prayer_advance_mins.saturating_sub(1).max(1);
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnPrayerAdvanceUp => {
                self.config.prayer_advance_mins = (self.config.prayer_advance_mins + 1).min(30);
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnPrayerOffsetDown => {
                self.config.prayer_offset_mins = (self.config.prayer_offset_mins - 1).clamp(-15, 15);
                let _ = self.config.save();
                self.rebuild_prayer_mgr();
                self.sync_overlays();
                self.sync_sec_timer();
                self.request_redraw();
            }
            ControlId::BtnPrayerOffsetUp => {
                self.config.prayer_offset_mins = (self.config.prayer_offset_mins + 1).clamp(-15, 15);
                let _ = self.config.save();
                self.rebuild_prayer_mgr();
                self.sync_overlays();
                self.sync_sec_timer();
                self.request_redraw();
            }
            ControlId::BtnPrayerLocationCycle => {
                self.settings_tab = None;
                self.show_ambient_mixer = false;
                self.show_stats_modal = false;
                self.show_share_modal = false;
                self.show_goal_modal = false;
                self.show_prayer_modal = true;
                self.prayer_search_focused = true;
                self.prayer_online_results = None;
                self.prayer_loc_status = None;
                self.sync_vinyl_timer();
                self.request_redraw();
            }
            ControlId::BtnPrayerAutoGps => {
                self.start_auto_gps_lookup();
            }
            ControlId::BtnPrayerSearchBox => {
                self.prayer_search_focused = true;
                self.request_redraw();
            }
            ControlId::BtnPrayerSearchClear => {
                self.prayer_search_query.clear();
                self.prayer_online_results = None;
                self.prayer_loc_status = None;
                self.prayer_search_focused = true;
                self.request_redraw();
            }
            ControlId::BtnPrayerSearchOnline => {
                self.start_online_city_search();
            }
            ControlId::BtnPrayerCityPick(idx) => {
                let cities = self.filtered_prayer_cities();
                if let Some(c) = cities.get(idx) {
                    self.apply_prayer_location(c.lat, c.lng, c.tz, &c.name);
                    self.show_prayer_modal = false;
                    self.prayer_search_focused = false;
                    self.sync_vinyl_timer();
                    self.request_redraw();
                }
            }
            ControlId::BtnFocusSoundCycle => {
                self.config.focus_sound = next_sound_style(&self.config.focus_sound);
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnFocusSoundTest => {
                self.audio.play_notification(
                    &self.config.focus_sound,
                    self.config.custom_focus_audio_path.as_deref(),
                );
            }
            ControlId::BtnFocusSoundUpload => self.import_custom_audio("focus"),
            ControlId::BtnBreakSoundCycle => {
                self.config.break_sound = next_sound_style(&self.config.break_sound);
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnBreakSoundTest => {
                self.audio.play_notification(
                    &self.config.break_sound,
                    self.config.custom_break_audio_path.as_deref(),
                );
            }
            ControlId::BtnBreakSoundUpload => self.import_custom_audio("break"),
            ControlId::BtnWarningSoundCycle => {
                self.config.warning_sound = next_sound_style(&self.config.warning_sound);
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnWarningSoundTest => {
                self.audio.play_notification(
                    &self.config.warning_sound,
                    self.config.custom_warning_audio_path.as_deref(),
                );
            }
            ControlId::BtnWarningSoundUpload => self.import_custom_audio("warning"),
            ControlId::BtnAmbientMasterToggle => {
                self.audio.toggle_playing(&self.config.ambient);
                self.request_redraw();
            }
            ControlId::BtnAmbientMuteAll => {
                let next_mute = !self.audio.is_master_muted();
                self.audio.set_master_muted(next_mute, &self.config.ambient);
                self.request_redraw();
            }
            ControlId::BtnAmbientAutoPlay => {
                self.config.ambient.auto_play = !self.config.ambient.auto_play;
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::AmbientMasterSlider => {
                self.dragging_slider = Some(DragSlider::AmbientMaster);
                unsafe {
                    SetCapture(self.hwnd);
                }
                self.update_slider_from_x(x_dip);
            }
            ControlId::BtnAmbientPreset(idx) => {
                if let Some(preset) = AMBIENT_PRESETS.get(idx) {
                    self.config.ambient.apply_preset(preset.id);
                    if !self.audio.is_playing() {
                        self.audio.set_playing(true, &self.config.ambient);
                    } else {
                        self.audio.sync(&self.config.ambient);
                    }
                    let _ = self.config.save();
                    self.request_redraw();
                }
            }
            ControlId::BtnCustomPreset(slot) => {
                let preset_id = format!("custom_{}", slot + 1);
                if self.config.ambient.apply_preset(&preset_id) {
                    if !self.audio.is_playing() {
                        self.audio.set_playing(true, &self.config.ambient);
                    } else {
                        self.audio.sync(&self.config.ambient);
                    }
                    let _ = self.config.save();
                    self.request_redraw();
                }
            }
            ControlId::BtnAmbientTrackToggle(idx) => {
                if let Some(meta) = AMBIENT_TRACKS.get(idx) {
                    if let Some(tr) = self.config.ambient.track_mut(meta.id) {
                        tr.active = !tr.active;
                    }
                    let slot = if self.config.ambient.active_preset == "custom_2" { 1 } else { 0 };
                    self.config.ambient.save_current_as_custom(slot);
                    if !self.audio.is_playing() {
                        self.audio.set_playing(true, &self.config.ambient);
                    } else {
                        self.audio.sync(&self.config.ambient);
                    }
                    let _ = self.config.save();
                    self.request_redraw();
                }
            }
            ControlId::AmbientTrackSlider(idx) => {
                self.dragging_slider = Some(DragSlider::AmbientTrack(idx));
                unsafe {
                    SetCapture(self.hwnd);
                }
                self.update_slider_from_x(x_dip);
            }
            ControlId::BtnToggleMinimizeTray => {
                self.config.minimize_to_tray = !self.config.minimize_to_tray;
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnToggleLanguage => {
                self.config.app_language = if self.config.app_language.eq_ignore_ascii_case("id") {
                    "en".to_string()
                } else {
                    "id".to_string()
                };
                let _ = self.config.save();
                self.request_redraw();
            }
            ControlId::BtnSysResetToday => {
                self.stats.completed_minutes_today = 0;
                self.stats.health_completed_breaks_today = 0;
                let (today, ..) = local_date_and_hour();
                self.stats
                    .recalculate_streaks(&today, self.config.daily_goal_minutes);
                let _ = self.stats.save();
                self.status_hint = Some("Today's focus progress reset".to_string());
                self.request_redraw();
            }
            ControlId::BtnSysClearApps => {
                self.config.blacklist_apps.clear();
                self.guard.sync_from_config(&self.config);
                let _ = self.config.save();
                self.evaluate_foreground_guard();
                self.sync_bridge_snapshot();
                self.status_hint = Some("Cleared blocked apps list".to_string());
                self.request_redraw();
            }
            ControlId::BtnSysClearGifs => {
                let gifs_dir = AppConfig::gifs_dir();
                for item in self.config.recent_gifs.clone() {
                    remove_recent_gif(&item.id, &gifs_dir, &mut self.config);
                }
                let _ = self.config.save();
                self.load_active_gif();
                self.status_hint = Some("Cleaned GIF storage cache".to_string());
                self.request_redraw();
            }
            ControlId::BtnCheckUpdate => {
                match self.updater.get_status() {
                    UpdateStatus::Idle | UpdateStatus::UpToDate { .. } | UpdateStatus::Error(_) => {
                        self.status_hint = Some("Checking GitHub for updates...".to_string());
                        self.updater.check_for_updates();
                        self.request_redraw();
                    }
                    UpdateStatus::Available { installer_url, latest, .. } => {
                        self.status_hint = Some(format!("Downloading FocusGrow v{}...", latest));
                        self.updater.start_download(installer_url, latest);
                        self.request_redraw();
                    }
                    UpdateStatus::ReadyToInstall { installer_path, .. } => {
                        AppUpdater::launch_installer(&installer_path);
                    }
                    _ => {}
                }
            }
            ControlId::GuardAppToggle(vis_idx) => {
                let (_, h_dip) = self.surface.dip_size();
                let cap = blocked_apps_capacity(h_dip);
                let all_apps = self.filtered_apps();
                let start = self.app_scroll.min(all_apps.len().saturating_sub(cap));
                if let Some((exe, _, _, _)) = all_apps.get(start + vis_idx) {
                    let exe_owned = (*exe).to_string();
                    if let Some(pos) = self
                        .config
                        .blacklist_apps
                        .iter()
                        .position(|b| b.eq_ignore_ascii_case(&exe_owned))
                    {
                        self.config.blacklist_apps.remove(pos);
                        self.status_hint = Some(format!("Unblocked {exe_owned}"));
                    } else if !exe_owned.eq_ignore_ascii_case("focusgrow-app.exe") {
                        self.config.blacklist_apps.push(exe_owned.clone());
                        self.status_hint = Some(format!("Blocked {exe_owned}"));
                    }
                    self.guard.sync_from_config(&self.config);
                    let _ = self.config.save();
                    self.evaluate_foreground_guard();
                    self.sync_bridge_snapshot();
                    self.request_redraw();
                }
            }
            ControlId::BtnSiteSearchBox => {
                self.site_input_focused = true;
                self.request_redraw();
            }
            ControlId::BtnSiteClear => {
                self.site_input_query.clear();
                self.request_redraw();
            }
            ControlId::BtnSiteAdd => {
                let q = self.site_input_query.clone();
                self.add_restricted_site(&q);
            }
            ControlId::SiteCustomDelete(idx) => {
                let entries = self.site_entries();
                if let Some(domain) = entries.get(idx) {
                    let d_clean = domain.clone();
                    self.config.restricted_sites.retain(|s| !s.eq_ignore_ascii_case(&d_clean));
                    self.guard.sync_from_config(&self.config);
                    let _ = self.config.save();
                    self.sync_bridge_snapshot();
                    self.status_hint = Some(format!("Removed {d_clean}"));
                    self.request_redraw();
                }
            }
            ControlId::SitePresetToggle(idx) => {
                let entries = self.site_entries();
                if let Some(domain) = entries.get(idx) {
                    if let Some(pos) = self
                        .config
                        .restricted_sites
                        .iter()
                        .position(|s| s.eq_ignore_ascii_case(domain))
                    {
                        self.config.restricted_sites.remove(pos);
                        self.status_hint = Some(format!("Allowed {domain}"));
                    } else {
                        self.config.restricted_sites.push(domain.clone());
                        self.status_hint = Some(format!("Restricted {domain}"));
                    }
                    self.guard.sync_from_config(&self.config);
                    let _ = self.config.save();
                    self.sync_bridge_snapshot();
                    self.request_redraw();
                }
            }
            ControlId::BtnGuardClearPasses => {
                self.guard.reset_session_passes();
                self.sync_bridge_snapshot();
                self.status_hint = Some("Cleared active site passes".to_string());
                self.request_redraw();
            }
        }
    }
}
