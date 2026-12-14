use focusgrow_gfx::upload_frame_bitmap;
use std::time::Instant;
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::System::SystemInformation::GetLocalTime;

use crate::app_guard::{
    extract_app_icon_frame, load_icon_cache, record_known_app_path, resolve_app_exe_path,
    save_icon_cache,
};
use crate::ui::{
    blocked_apps_capacity,
    period_app_breakdown, render_ui, DayPeriod,
    LayoutQuery, RenderView, RunningAppView, StatsAppRow,
};
use super::platform::{local_clock_and_date, local_date_and_hour};
use super::state::AppState;

impl AppState {
    pub(super) fn layout_query(&self, w: f32, h: f32) -> LayoutQuery<'_> {
        let cap = blocked_apps_capacity(h);
        let filtered_len = self.filtered_apps().len();
        let start = self.app_scroll.min(filtered_len.saturating_sub(cap));
        let visible_app_rows = filtered_len.saturating_sub(start).min(cap);
        let (today, ..) = local_date_and_hour();
        let stats_app_rows = if self.show_stats_modal {
            period_app_breakdown(&self.stats, &today, self.stats_period)
                .len()
                .min(12)
        } else {
            0
        };
        let prayer_city_rows = if self.show_prayer_modal {
            self.filtered_prayer_cities().len()
        } else {
            0
        };
        LayoutQuery {
            w,
            h,
            config: &self.config,
            guard_tab: self.guard_tab,
            visible_app_rows,
            site_rows: self.site_entries().len(),
            site_scroll: self.site_scroll,
            settings_tab: self.settings_tab,
            settings_scroll: self.settings_scroll,
            show_ambient_mixer: self.show_ambient_mixer,
            show_stats_modal: self.show_stats_modal,
            show_share_modal: self.show_share_modal,
            show_goal_modal: self.show_goal_modal,
            show_prayer_modal: self.show_prayer_modal,
            prayer_city_rows,
            stats_app_rows,
            show_pip_drawer: self.show_pip_gif_drawer,
            has_track: self.track.is_some(),
            phase: self.timer.phase(),
        }
    }

    pub(super) fn request_redraw(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    pub(super) fn render_now(&self) {
        let (ends_at, ends_at_period) = self.ends_at_label();
        let (local_clock_text, local_date_text) = local_clock_and_date();
        let st = unsafe { GetLocalTime() };
        let today_date = format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay);
        let cur_hour = st.wHour as usize;
        let active_exe = self
            .active_app
            .as_ref()
            .map(|a| a.exe_name.as_str())
            .unwrap_or("");
        let active_pass_count = self
            .guard
            .restricted_sites
            .iter()
            .filter(|s| s.pass_remaining_sec > 0)
            .count();
        let bridge_port = self.http_bridge.as_ref().map(|b| b.bound_port).unwrap_or(0);

        let (visible_apps, start, total_matching_apps) = if self.config.pip_mode {
            (Vec::new(), 0, 0)
        } else {
            let (_, h_dip) = self.surface.dip_size();
            let cap = blocked_apps_capacity(h_dip);
            let all_apps = self.filtered_apps();
            let total_matching_apps = all_apps.len();
            let start = self.app_scroll.min(total_matching_apps.saturating_sub(cap));
            let visible_apps: Vec<RunningAppView<'_>> = all_apps
                .into_iter()
                .skip(start)
                .take(cap)
                .map(|(exe_name, title, blocked, icon)| RunningAppView {
                    exe_name,
                    title,
                    blocked,
                    icon,
                })
                .collect();
            (visible_apps, start, total_matching_apps)
        };

        let stats_raw = if self.show_stats_modal && !self.config.pip_mode {
            period_app_breakdown(&self.stats, &today_date, self.stats_period)
        } else {
            Vec::new()
        };
        let stats_apps = if self.config.pip_mode {
            Vec::new()
        } else {
            self.build_stats_apps(&stats_raw)
        };

        self.with_render_view(&visible_apps, start, total_matching_apps, &stats_apps, &today_date, cur_hour, &ends_at, ends_at_period, &local_clock_text, &local_date_text, active_exe, active_pass_count, bridge_port, |view| {
            if let Err(err) = self.surface.render(|dc, factory, dwrite, w, h| {
                render_ui(dc, factory, dwrite, w, h, view)?;
                Ok(())
            }) {
                eprintln!("[FocusGrow] render error: {err:?}");
            }
        });
    }

    pub(super) fn ensure_stats_icons(&mut self) {
        let (today_date, ..) = local_date_and_hour();
        let stats_raw = period_app_breakdown(&self.stats, &today_date, self.stats_period);
        for (exe, _) in stats_raw {
            let low = exe.to_ascii_lowercase();
            if low.is_empty() || low == "focusgrow.exe" || low == "focusgrow-app.exe" || self.app_icons_by_exe.contains_key(&low) {
                continue;
            }
            // 1. Try disk cache
            if let Some(frame) = load_icon_cache(&low) {
                if let Ok(bmp) = upload_frame_bitmap(&self.surface.d2d_context, &frame) {
                    self.app_icons_by_exe.insert(low.clone(), bmp);
                    continue;
                }
            }
            // 2. Try resolving on-disk executable path (WindowsApps, App Paths, Program Files, Office)
            if let Some(path) = resolve_app_exe_path(&exe) {
                record_known_app_path(&exe, &path);
                if let Some(frame) = extract_app_icon_frame(0, &path) {
                    save_icon_cache(&low, &frame);
                    if let Ok(bmp) = upload_frame_bitmap(&self.surface.d2d_context, &frame) {
                        self.app_icons_by_exe.insert(low, bmp);
                    }
                }
            }
        }
    }

    pub(super) fn build_stats_apps<'a>(&'a self, stats_raw: &'a [(String, u32)]) -> Vec<StatsAppRow<'a>> {
        stats_raw
            .iter()
            .take(12)
            .map(|(exe, secs)| {
                let low = exe.to_ascii_lowercase();
                let icon = if low == "focusgrow.exe" || low == "focusgrow-app.exe" {
                    self.app_icon_logo.as_ref()
                } else {
                    self.app_icons_by_exe.get(&low)
                };
                StatsAppRow {
                    exe_name: exe.as_str(),
                    secs: *secs,
                    category: self.config.app_category(exe),
                    is_blocked: self.is_exe_in_blacklist(exe),
                    icon,
                }
            })
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn with_render_view<R, F: FnOnce(&RenderView<'_>) -> R>(
        &self,
        visible_apps: &[RunningAppView<'_>],
        app_scroll: usize,
        total_matching_apps: usize,
        stats_apps: &[StatsAppRow<'_>],
        today_date: &str,
        cur_hour: usize,
        ends_at: &str,
        ends_at_period: DayPeriod,
        local_clock_text: &str,
        local_date_text: &str,
        active_exe: &str,
        active_pass_count: usize,
        bridge_port: u16,
        f: F,
    ) -> R {
        let prayer_cities = if self.show_prayer_modal {
            self.filtered_prayer_cities()
        } else {
            Vec::new()
        };
        let spin_now = Instant::now();
        let completed_spin_deg = Self::spin_deg_until(self.completed_spin_until, spin_now);
        let guard_refresh_spin_deg = Self::spin_deg_until(self.guard_refresh_spin_until, spin_now);
        let update_status = self.updater.get_status();
        let view = RenderView {
            config: &self.config,
            timer: &self.timer,
            app_icon_logo: self.app_icon_logo.as_ref(),
            gif_anim: self.gpu_anim.as_ref(),
            gif_frame_index: self.frame_idx,
            plant_sway_phase: self.plant_sway_phase,
            wave_phase: self.wave_phase,
            marquee_offset: self.marquee_offset,
            ambient_playing: self.audio.is_playing(),
            ambient_muted: self.audio.is_master_muted(),
            cover_bitmap: self.cover_bitmap.as_ref(),
            in_card_vinyl_angle: self.in_card_vinyl_angle,
            track: self.track.as_ref(),
            playback: self.playback,
            ytmpx_connected: self.ytmpx.as_ref().is_some_and(|b| b.is_connected()) || self.ytmpx_connected,
            effective_accent: self.effective_accent(),
            ends_at_text: ends_at,
            ends_at_period,
            guard_tab: self.guard_tab,
            app_filter: self.app_filter,
            app_sort: self.app_sort,
            search_query: &self.search_query,
            search_focused: self.search_focused,
            running_apps: visible_apps,
            app_scroll,
            total_matching_apps,
            settings_tab: self.settings_tab,
            settings_scroll: self.settings_scroll,
            show_ambient_mixer: self.show_ambient_mixer,
            show_pip_gif_drawer: self.show_pip_gif_drawer,
            hovered: self.hovered,
            active_num_edit: self
                .num_edit_field
                .map(|fld| (fld, self.num_edit_buf.as_str())),
            status_hint: self.status_hint.as_deref(),
            daily_completed_mins: self.stats.completed_minutes_today,
            yesterday_mins: self.stats.yesterday_minutes,
            streak_days: self.stats.streak_days,
            stats: &self.stats,
            today_date,
            cur_hour,
            show_stats_modal: self.show_stats_modal,
            show_share_modal: self.show_share_modal,
            share_yesterday: self.share_yesterday,
            show_goal_modal: self.show_goal_modal,
            show_prayer_modal: self.show_prayer_modal,
            prayer_search_query: &self.prayer_search_query,
            prayer_search_focused: self.prayer_search_focused,
            prayer_city_results: &prayer_cities,
            prayer_loc_busy: self.prayer_loc_busy,
            prayer_loc_status: self.prayer_loc_status.as_deref(),
            stats_period: self.stats_period,
            heatmap_offset_months: self.heatmap_offset_months,
            stats_apps,
            app_icons_map: &self.app_icons_by_exe,
            cursor_dip: self.cursor_dip,
            next_prayer_label: &self.next_prayer_label,
            local_clock_text,
            local_date_text,
            prayer_view_idx: self.prayer_view_idx,
            prayer_times: &self.prayer_times,
            bridge_port,
            lan_ip: &self.lan_ip,
            qr_matrix: self.qr_matrix.as_ref(),
            active_exe,
            active_domain: &self.active_domain,
            active_pass_count,
            site_input_focused: self.site_input_focused,
            site_input_query: &self.site_input_query,
            site_scroll: self.site_scroll,
            keyword_input_focused: self.keyword_input_focused,
            keyword_input_query: &self.keyword_input_query,
            block_countdown_sec: self.block_countdown.map(|(_, s)| s),
            is_auto_paused: self.is_auto_paused,
            completed_spin_deg,
            guard_refresh_spin_deg,
            update_status: &update_status,
        };
        f(&view)
    }

    pub(super) fn run_with_minimal_view<R, F: FnOnce(&RenderView<'_>) -> R>(&self, f: F) -> R {
        let st = unsafe { GetLocalTime() };
        let today_date = format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay);
        let cur_hour = st.wHour as usize;
        let (local_clock_text, local_date_text) = local_clock_and_date();
        let (ends_at, ends_at_period) = self.ends_at_label();
        let bridge_port = self.http_bridge.as_ref().map(|b| b.bound_port).unwrap_or(0);
        self.with_render_view(
            &[],
            0,
            0,
            &[],
            &today_date,
            cur_hour,
            &ends_at,
            ends_at_period,
            &local_clock_text,
            &local_date_text,
            "",
            0,
            bridge_port,
            f,
        )
    }
}
