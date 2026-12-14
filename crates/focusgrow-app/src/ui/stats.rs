use anyhow::Result;
use focusgrow_core::stats::{
    date_month_year, format_full_date_label, month_short, next_iso_date, prev_iso_date,
    weekday_index, weekday_short,
};
use focusgrow_core::DailyStats;
use focusgrow_gfx::dcomp::{hex_color, rgba};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW,
    D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1Factory1, ID2D1PathGeometry1, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_ELLIPSE, D2D1_INTERPOLATION_MODE_LINEAR,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING,
};
use windows_numerics::Vector2;

use super::guard_panel::app_monogram_color;
use super::icons::{draw_vector_icon, draw_vector_pill, VectorIcon};
use super::layout::find_hit;
use super::primitives::{
    contrast_fg, draw_rounded_card, draw_segment_button,
    draw_subtle_button, draw_text_nowrap, measure_text_width,
    pt,
};
use super::types::{ControlId, RectF, RenderView, StatsPeriod, UiLayout};

pub fn period_app_breakdown(
    stats: &DailyStats,
    today_date: &str,
    period: StatsPeriod,
) -> Vec<(String, u32)> {
    let mut totals: std::collections::BTreeMap<String, u32> = std::collections::BTreeMap::new();
    let mut cur = period.end_date(today_date);
    for _ in 0..period.days() {
        if let Some(map) = stats.app_history.get(&cur) {
            for (exe, &secs) in map {
                if secs > 0 {
                    *totals.entry(exe.clone()).or_insert(0) += secs;
                }
            }
        }
        cur = prev_iso_date(&cur);
    }
    let mut list: Vec<(String, u32)> = totals.into_iter().collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    list
}

pub(super) fn format_secs_compact(secs: u32) -> String {
    let mins = secs / 60;
    if mins >= 60 {
        format!("{}h {}m", mins / 60, mins % 60)
    } else if mins >= 1 {
        format!("{mins}m")
    } else {
        format!("{secs}s")
    }
}

pub(super) fn evaluate_chronotype(hourly_mins: &[u32; 24], peak_hour: usize, total_mins: u32) -> (&'static str, D2D1_COLOR_F, String) {
    if total_mins == 0 {
        return (
            "Awaiting Data",
            rgba(165, 170, 184, 0.9),
            "Start focus sessions throughout the day to calculate your peak productivity curve.".to_string(),
        );
    }
    let morning: u32 = hourly_mins[5..12].iter().sum();
    let afternoon: u32 = hourly_mins[12..18].iter().sum();
    let night: u32 = hourly_mins[18..24].iter().sum();
    let eff = (morning + afternoon + night + hourly_mins[0..5].iter().sum::<u32>()).max(1);
    let solid_morn = morning >= 25 || (morning as f32 / eff as f32) >= 0.15;
    let solid_aft = afternoon >= 35 || (afternoon as f32 / eff as f32) >= 0.20;
    let solid_night = night >= 35 || (night as f32 / eff as f32) >= 0.20;
    let p_end = (peak_hour + 2) % 24;
    if total_mins >= 240 && solid_morn && (solid_aft || solid_night) {
        (
            "All-Day Focus Titan",
            rgba(251, 191, 36, 0.98),
            format!("Marathon deep worker maintaining endurance from morning into evening, peaking around {:02}:00 — {:02}:00.", peak_hour, p_end),
        )
    } else if (5..12).contains(&peak_hour) {
        (
            "Early Bird Champion",
            rgba(251, 191, 36, 0.98),
            format!("Prime focus peaks during fresh morning hours ({:02}:00 — {:02}:00).", peak_hour, p_end),
        )
    } else if (12..18).contains(&peak_hour) {
        (
            "Afternoon Flow Master",
            rgba(245, 158, 11, 0.98),
            format!("Unlocks strongest deep work momentum during afternoon hours ({:02}:00 — {:02}:00).", peak_hour, p_end),
        )
    } else if (18..=23).contains(&peak_hour) {
        (
            "Night Owl Coder",
            rgba(192, 132, 252, 0.98),
            format!("Achieves effortless flow state in late evenings and night hours ({:02}:00 — {:02}:00).", peak_hour, p_end),
        )
    } else {
        (
            "Midnight Hacker",
            rgba(167, 139, 250, 0.98),
            format!("Late night specialist thriving in zero-distraction quiet hours ({:02}:00 — {:02}:00).", peak_hour, p_end),
        )
    }
}

pub(super) fn draw_stats_modal(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    dwrite: &IDWriteFactory,
    card: RectF,
    mr: RectF,
    layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    draw_rounded_card(dc, card, layout.card_radius, rgba(8, 8, 12, 0.72), rgba(0, 0, 0, 0.0), 0.0)?;
    draw_rounded_card(dc, mr, 14.0, rgba(24, 24, 28, 0.99), rgba(255, 255, 255, 0.12), 1.0)?;

    let accent = view.effective_accent;
    draw_vector_icon(
        dc,
        None,
        RectF { x: mr.x + 18.0, y: mr.y + 15.0, w: 18.0, h: 18.0 },
        VectorIcon::BarChart,
        hex_color(accent, 0.98),
    )?;
    draw_text_nowrap(
        dc,
        dwrite,
        "Focus Statistics & App Usage Analytics",
        RectF { x: mr.x + 42.0, y: mr.y + 12.0, w: mr.w - 200.0, h: 22.0 },
        14.5,
        DWRITE_FONT_WEIGHT_BOLD,
        rgba(248, 248, 252, 0.98),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    if let Some(share_r) = find_hit(layout, ControlId::BtnOpenShareCard) {
        let share_hov = view.hovered == Some(ControlId::BtnOpenShareCard);
        draw_rounded_card(
            dc,
            share_r,
            8.0,
            if share_hov { hex_color(accent, 0.24) } else { hex_color(accent, 0.14) },
            hex_color(accent, if share_hov { 0.85 } else { 0.50 }),
            1.0,
        )?;
        draw_text_nowrap(
            dc,
            dwrite,
            "Share Card",
            share_r,
            10.5,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            rgba(242, 248, 255, 0.98),
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
    }
    draw_vector_pill(
        dc,
        find_hit(layout, ControlId::BtnCloseModal),
        VectorIcon::Close,
        view.hovered == Some(ControlId::BtnCloseModal),
        false,
        "#EF4444",
    )?;

    let tab_bar = RectF { x: mr.x + 18.0, y: mr.y + 52.0, w: mr.w - 36.0, h: 32.0 };
    draw_rounded_card(dc, tab_bar, 9.0, rgba(30, 30, 36, 0.94), rgba(255, 255, 255, 0.06), 1.0)?;
    for p in [
        StatsPeriod::Today,
        StatsPeriod::Yesterday,
        StatsPeriod::Week,
        StatsPeriod::Month,
        StatsPeriod::Quarter,
    ] {
        let id = ControlId::BtnStatsPeriod(p);
        draw_segment_button(
            dc,
            dwrite,
            find_hit(layout, id),
            p.label(),
            view.stats_period == p,
            view.hovered == Some(id),
            accent,
        )?;
    }

    let Some(mc) = layout.modal_body_rect else {
        return Ok(());
    };
    unsafe {
        dc.PushAxisAlignedClip(&mc.to_d2d(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
    }

    let w = (mc.w - 10.0).max(240.0);
    let y0 = mc.y - view.settings_scroll;

    // Aggregate metrics across selected StatsPeriod
    let days_count = view.stats_period.days();
    let end_date = view.stats_period.end_date(view.today_date);
    let mut period_focus_mins = 0u32;
    let mut period_ignored = 0u32;
    let mut earliest_date = end_date.clone();
    let mut cur = end_date.clone();
    for d_idx in 0..days_count {
        let m = view.stats.day_minutes(&cur, view.today_date);
        period_focus_mins += m;
        period_ignored += view.stats.ignored_nudges.get(&cur).copied().unwrap_or(0);
        if d_idx + 1 == days_count {
            earliest_date = cur.clone();
        }
        cur = prev_iso_date(&cur);
    }
    let goal_mins = view.config.daily_goal_minutes.max(1);
    let target_goal_mins = goal_mins * days_count as u32;
    let goal_pct = ((period_focus_mins as f32 / target_goal_mins.max(1) as f32) * 100.0).round() as u32;

    let mut prod_secs = 0u64;
    let mut neutral_secs = 0u64;
    let mut total_app_secs = 0u64;
    for app in view.stats_apps {
        let s = app.secs as u64;
        total_app_secs += s;
        match app.category {
            "productive" => prod_secs += s,
            "neutral" => neutral_secs += s,
            _ => {}
        }
    }
    let eff_pct = if total_app_secs > 0 {
        (((prod_secs as f64 + neutral_secs as f64 * 0.5) / total_app_secs as f64) * 100.0)
            .round()
            .min(100.0) as u32
    } else {
        100
    };
    let eff_col = if eff_pct >= 80 {
        rgba(52, 211, 153, 0.98)
    } else if eff_pct >= 50 {
        rgba(96, 205, 255, 0.98)
    } else {
        rgba(248, 113, 113, 0.98)
    };
    let (win_title, win_val, win_sub) = if matches!(view.stats_period, StatsPeriod::Today | StatsPeriod::Yesterday) {
        let wv = view
            .stats
            .work_windows
            .get(&end_date)
            .filter(|(a, b)| !a.is_empty() && !b.is_empty())
            .map(|(a, b)| format!("{a} — {b}"))
            .unwrap_or_else(|| {
                if view.stats_period == StatsPeriod::Yesterday {
                    "No session".to_string()
                } else {
                    "Not started".to_string()
                }
            });
        (
            "WORK WINDOW",
            wv,
            if view.stats_period == StatsPeriod::Yesterday {
                format_full_date_label(&end_date)
            } else {
                "Active hours".to_string()
            },
        )
    } else {
        (
            "TIMEFRAME",
            format!("{} — {}", date_month_year(&earliest_date), date_month_year(&end_date)),
            format!("{days_count} days span"),
        )
    };
    let stands_done = view.stats.health_completed_breaks_today;
    let stands_goal = view.stats.health_daily_goal_breaks.max(1);
    let focus_label = if period_focus_mins >= 60 {
        format!("{}h {}m", period_focus_mins / 60, period_focus_mins % 60)
    } else {
        format!("{}m", period_focus_mins)
    };
    let kpis = [
        ("TOTAL FOCUS", focus_label, "Active duration".to_string(), rgba(244, 244, 250, 0.98)),
        ("EFFICIENCY", format!("{eff_pct}%"), "Productivity".to_string(), eff_col),
        ("GOAL PROGRESS", format!("{goal_pct}%"), format!("Target: {} hr", target_goal_mins / 60), rgba(244, 244, 250, 0.98)),
        (win_title, win_val, win_sub, hex_color(accent, 0.98)),
        (
            "FOCUS STREAK",
            format!("{} Days", view.streak_days),
            if view.stats.is_shielded_today() {
                "Shielded via Posture".to_string()
            } else if view.stats.focus_freeze_used_yesterday {
                "Protected by Freeze".to_string()
            } else if view.stats.focus_freeze_ready {
                "Freeze ready (1/1)".to_string()
            } else {
                format!(
                    "Freeze {}/{} days",
                    view.stats.focus_freeze_progress,
                    focusgrow_core::DailyStats::STREAK_FREEZE_EARN_DAYS
                )
            },
            rgba(244, 244, 250, 0.98),
        ),
        (
            "POSTURE STREAK",
            format!("{} Days", view.stats.health_streak_days),
            format!("Posture habit ({stands_done}/{stands_goal})"),
            rgba(52, 211, 153, 0.98),
        ),
        (
            "DISTRACTIONS",
            format!("{period_ignored}x"),
            "Ignored Nudges".to_string(),
            if period_ignored == 0 { rgba(52, 211, 153, 0.98) } else { rgba(251, 146, 60, 0.98) },
        ),
    ];

    // 1. 7-Card Single-Row KPI Strip (matching analytics_heatmap.png)
    let kpi_gap = 7.0;
    let kpi_w = (w - kpi_gap * 6.0) / 7.0;
    let kpi_h = 68.0;
    for (idx, (title, val, sub, val_col)) in kpis.iter().enumerate() {
        let kr = RectF {
            x: mc.x + (kpi_w + kpi_gap) * idx as f32,
            y: y0,
            w: kpi_w,
            h: kpi_h,
        };
        draw_rounded_card(dc, kr, 8.0, rgba(32, 32, 37, 0.94), rgba(255, 255, 255, 0.06), 1.0)?;
        draw_text_nowrap(dc, dwrite, title, RectF { x: kr.x + 4.0, y: kr.y + 7.0, w: kr.w - 8.0, h: 12.0 }, 7.6, DWRITE_FONT_WEIGHT_SEMI_BOLD, rgba(142, 146, 160, 0.92), DWRITE_TEXT_ALIGNMENT_CENTER)?;
        draw_text_nowrap(
            dc,
            dwrite,
            val,
            RectF { x: kr.x + 4.0, y: kr.y + 22.0, w: kr.w - 8.0, h: 24.0 },
            if idx == 3 && val.len() > 11 { 9.2 } else { 14.5 },
            DWRITE_FONT_WEIGHT_BOLD,
            *val_col,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
        draw_text_nowrap(dc, dwrite, sub, RectF { x: kr.x + 4.0, y: kr.y + 48.0, w: kr.w - 8.0, h: 13.0 }, 8.0, DWRITE_FONT_WEIGHT_NORMAL, rgba(142, 146, 160, 0.85), DWRITE_TEXT_ALIGNMENT_CENTER)?;
    }

    // 2. Goal Progress Card
    let y1 = y0 + kpi_h + 10.0;
    let goal_card = RectF { x: mc.x, y: y1, w, h: 62.0 };
    draw_rounded_card(dc, goal_card, 8.0, rgba(32, 32, 37, 0.94), rgba(255, 255, 255, 0.06), 1.0)?;
    draw_text_nowrap(dc, dwrite, "Goal Progress", RectF { x: goal_card.x + 14.0, y: goal_card.y + 8.0, w: 180.0, h: 16.0 }, 11.2, DWRITE_FONT_WEIGHT_SEMI_BOLD, rgba(242, 242, 248, 0.96), DWRITE_TEXT_ALIGNMENT_LEADING)?;
    draw_text_nowrap(
        dc,
        dwrite,
        &format!("{:.1} hrs ({})", target_goal_mins as f32 / 60.0, view.stats_period.label().to_lowercase()),
        RectF { x: goal_card.x + goal_card.w - 190.0, y: goal_card.y + 8.0, w: 176.0, h: 16.0 },
        10.2,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        rgba(232, 232, 240, 0.94),
        DWRITE_TEXT_ALIGNMENT_TRAILING,
    )?;
    let bar_bg = RectF { x: goal_card.x + 14.0, y: goal_card.y + 29.0, w: goal_card.w - 28.0, h: 7.0 };
    draw_rounded_card(dc, bar_bg, 3.5, rgba(48, 48, 56, 0.92), rgba(255, 255, 255, 0.05), 0.5)?;
    let fill_w = (bar_bg.w * (period_focus_mins as f32 / target_goal_mins.max(1) as f32).clamp(0.0, 1.0)).max(6.0);
    draw_rounded_card(dc, RectF { x: bar_bg.x, y: bar_bg.y, w: fill_w, h: bar_bg.h }, 3.5, hex_color(accent, 0.96), rgba(0, 0, 0, 0.0), 0.0)?;
    let rem_mins = target_goal_mins.saturating_sub(period_focus_mins);
    let rem_str = if rem_mins > 0 {
        format!("{:.1} hrs remaining", rem_mins as f32 / 60.0)
    } else {
        "Goal Met!".to_string()
    };
    draw_text_nowrap(dc, dwrite, &rem_str, RectF { x: goal_card.x + goal_card.w - 170.0, y: goal_card.y + 40.0, w: 156.0, h: 15.0 }, 9.4, DWRITE_FONT_WEIGHT_NORMAL, rgba(162, 166, 180, 0.90), DWRITE_TEXT_ALIGNMENT_TRAILING)?;

    // 3. 7-Day Activity Trend Bar Chart (dark track containers + bottom fill bars matching analytics_heatmap.png)
    let y2 = y1 + 62.0 + 12.0;
    draw_text_nowrap(dc, dwrite, "7-Day Activity Trend", RectF { x: mc.x + 2.0, y: y2, w: 200.0, h: 18.0 }, 11.8, DWRITE_FONT_WEIGHT_SEMI_BOLD, rgba(242, 242, 248, 0.96), DWRITE_TEXT_ALIGNMENT_LEADING)?;
    let trend_card = RectF { x: mc.x, y: y2 + 24.0, w, h: 134.0 };
    draw_rounded_card(dc, trend_card, 8.0, rgba(30, 30, 34, 0.94), rgba(255, 255, 255, 0.06), 1.0)?;

    let mut week_days = Vec::with_capacity(7);
    let mut cd = view.today_date.to_string();
    for _ in 0..7 {
        week_days.push((cd.clone(), view.stats.day_minutes(&cd, view.today_date)));
        cd = prev_iso_date(&cd);
    }
    week_days.reverse();
    let max_bar_mins = week_days.iter().map(|(_, m)| *m).max().unwrap_or(goal_mins).max(goal_mins).max(60) as f32;
    let slot_gap = 10.0;
    let slot_area_x = trend_card.x + 14.0;
    let slot_area_w = trend_card.w - 28.0;
    let slot_w = (slot_area_w - slot_gap * 6.0) / 7.0;
    let bar_top = trend_card.y + 12.0;
    let bar_h_max = 94.0;
    for (idx, (date_s, mins)) in week_days.iter().enumerate() {
        let sx = slot_area_x + (slot_w + slot_gap) * idx as f32;
        let track_r = RectF { x: sx, y: bar_top, w: slot_w, h: bar_h_max };
        draw_rounded_card(dc, track_r, 5.0, rgba(44, 44, 49, 0.72), rgba(0, 0, 0, 0.0), 0.0)?;
        if *mins > 0 {
            let bh = ((*mins as f32 / max_bar_mins) * bar_h_max).max(16.0);
            let by = bar_top + bar_h_max - bh;
            let met = DailyStats::is_goal_met_with_tolerance(*mins, goal_mins);
            let bar_col = if met { hex_color(accent, 0.96) } else { rgba(110, 114, 126, 0.88) };
            draw_rounded_card(dc, RectF { x: sx, y: by, w: slot_w, h: bh }, 5.0, bar_col, rgba(0, 0, 0, 0.0), 0.0)?;
            draw_text_nowrap(
                dc,
                dwrite,
                &format!("{mins}m"),
                RectF { x: sx + 2.0, y: by + 2.0, w: slot_w - 4.0, h: 15.0 },
                8.8,
                DWRITE_FONT_WEIGHT_BOLD,
                contrast_fg(if met { accent } else { "#6E727E" }),
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
        }
        let lbl = if idx == 6 { "Today" } else { weekday_short(date_s) };
        draw_text_nowrap(
            dc,
            dwrite,
            lbl,
            RectF { x: sx, y: bar_top + bar_h_max + 5.0, w: slot_w, h: 15.0 },
            9.2,
            DWRITE_FONT_WEIGHT_MEDIUM,
            rgba(160, 165, 178, 0.92),
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
    }

    // 4. 34-Week GitHub-style Contribution Activity Heatmap (matching analytics_heatmap.png)
    let y3 = y2 + 158.0 + 12.0;
    let cols = 34usize;
    let dow_today = weekday_index(view.today_date); // 0=Sun..6=Sat
    let mut end_sat = view.today_date.to_string();
    for _ in 0..(6 - dow_today) {
        end_sat = next_iso_date(&end_sat);
    }
    for _ in 0..(view.heatmap_offset_months * 84) {
        end_sat = prev_iso_date(&end_sat);
    }
    let total_cells = cols * 7;
    let mut cell_dates = vec![String::new(); total_cells];
    let mut cell_mins = vec![0u32; total_cells];
    let mut hcur = end_sat.clone();
    let mut heat_total_mins = 0u32;
    let mut heat_active_days = 0u32;
    for i in (0..total_cells).rev() {
        let m = view.stats.day_minutes(&hcur, view.today_date);
        heat_total_mins += m;
        if m > 0 {
            heat_active_days += 1;
        }
        cell_dates[i] = hcur.clone();
        cell_mins[i] = m;
        hcur = prev_iso_date(&hcur);
    }
    let start_date_str = cell_dates.first().cloned().unwrap_or_default();

    draw_text_nowrap(
        dc,
        dwrite,
        &format!(
            "{:.1} hours focused in 34 weeks ({} active days)",
            heat_total_mins as f32 / 60.0,
            heat_active_days
        ),
        RectF { x: mc.x + 2.0, y: y3 + 2.0, w: 360.0, h: 18.0 },
        11.2,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        rgba(242, 242, 248, 0.96),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    draw_subtle_button(dc, dwrite, find_hit(layout, ControlId::BtnHeatmapPrev), "‹", view.hovered == Some(ControlId::BtnHeatmapPrev))?;
    draw_subtle_button(dc, dwrite, find_hit(layout, ControlId::BtnHeatmapNext), "›", view.hovered == Some(ControlId::BtnHeatmapNext))?;
    draw_text_nowrap(
        dc,
        dwrite,
        &format!("{} — {}", date_month_year(&start_date_str), date_month_year(&end_sat)),
        RectF { x: mc.x + w - 134.0, y: y3 + 2.0, w: 108.0, h: 20.0 },
        9.4,
        DWRITE_FONT_WEIGHT_MEDIUM,
        rgba(175, 180, 194, 0.92),
        DWRITE_TEXT_ALIGNMENT_CENTER,
    )?;

    let heat_card = RectF { x: mc.x, y: y3 + 26.0, w, h: 146.0 };
    draw_rounded_card(dc, heat_card, 8.0, rgba(22, 22, 26, 0.94), rgba(255, 255, 255, 0.06), 1.0)?;

    let label_left = 34.0;
    let grid_x0 = heat_card.x + label_left + 8.0;
    let grid_w = (heat_card.w - label_left - 22.0).max(200.0);
    let col_step = grid_w / cols as f32;
    let cell_s = (col_step * 0.68).clamp(8.0, 13.0);
    let row_step = cell_s + 3.0;
    let gy0 = heat_card.y + 24.0;

    let cursor_in_mc = view.cursor_dip.filter(|&(cx, cy)| mc.contains(cx, cy));
    let mut hovered_heat: Option<(String, u32, RectF)> = None;
    let mut last_mon = "";
    for c in 0..cols {
        let top_date = &cell_dates[c * 7];
        let m_lbl = month_short(top_date);
        if m_lbl != last_mon {
            last_mon = m_lbl;
            draw_text_nowrap(
                dc,
                dwrite,
                m_lbl,
                RectF { x: grid_x0 + c as f32 * col_step, y: heat_card.y + 6.0, w: 32.0, h: 14.0 },
                8.6,
                DWRITE_FONT_WEIGHT_NORMAL,
                rgba(155, 160, 174, 0.88),
                DWRITE_TEXT_ALIGNMENT_LEADING,
            )?;
        }
        for r in 0..7 {
            let mins = cell_mins[c * 7 + r];
            let cell_r = RectF {
                x: grid_x0 + c as f32 * col_step,
                y: gy0 + r as f32 * row_step,
                w: cell_s,
                h: cell_s,
            };
            let hit_r = RectF {
                x: cell_r.x - 1.5,
                y: cell_r.y - 1.5,
                w: col_step,
                h: row_step,
            };
            let is_cell_hov = cursor_in_mc.is_some_and(|(cx, cy)| hit_r.contains(cx, cy));
            if is_cell_hov {
                hovered_heat = Some((cell_dates[c * 7 + r].clone(), mins, cell_r));
            }
            let fill = if mins == 0 {
                rgba(42, 42, 48, 0.78)
            } else if mins >= goal_mins || mins >= 120 {
                hex_color(accent, 0.98)
            } else if mins >= 60 {
                hex_color(accent, 0.72)
            } else if mins >= 30 {
                hex_color(accent, 0.46)
            } else {
                hex_color(accent, 0.24)
            };
            draw_rounded_card(
                dc,
                cell_r,
                2.5,
                fill,
                if is_cell_hov { rgba(248, 250, 255, 0.92) } else { rgba(255, 255, 255, 0.04) },
                if is_cell_hov { 1.4 } else { 0.5 },
            )?;
        }
    }
    for (r, d_lbl) in [(1, "Mon"), (3, "Wed"), (5, "Fri")] {
        draw_text_nowrap(
            dc,
            dwrite,
            d_lbl,
            RectF { x: heat_card.x + 10.0, y: gy0 + r as f32 * row_step - 1.0, w: 26.0, h: cell_s + 2.0 },
            8.4,
            DWRITE_FONT_WEIGHT_NORMAL,
            rgba(150, 155, 168, 0.86),
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
    }
    let leg_y = gy0 + 7.0 * row_step + 4.0;
    let leg_x = heat_card.x + heat_card.w - 130.0;
    draw_text_nowrap(dc, dwrite, "Less", RectF { x: leg_x, y: leg_y, w: 28.0, h: 12.0 }, 8.4, DWRITE_FONT_WEIGHT_NORMAL, rgba(150, 155, 168, 0.85), DWRITE_TEXT_ALIGNMENT_LEADING)?;
    for (li, col) in [
        rgba(42, 42, 48, 0.78),
        hex_color(accent, 0.24),
        hex_color(accent, 0.46),
        hex_color(accent, 0.72),
        hex_color(accent, 0.98),
    ]
    .into_iter()
    .enumerate()
    {
        draw_rounded_card(dc, RectF { x: leg_x + 28.0 + li as f32 * 13.0, y: leg_y + 1.0, w: 10.0, h: 10.0 }, 2.0, col, rgba(0, 0, 0, 0.0), 0.0)?;
    }
    draw_text_nowrap(dc, dwrite, "More", RectF { x: leg_x + 95.0, y: leg_y, w: 32.0, h: 12.0 }, 8.4, DWRITE_FONT_WEIGHT_NORMAL, rgba(150, 155, 168, 0.85), DWRITE_TEXT_ALIGNMENT_LEADING)?;

    // 5. 24-Hour Productivity Flow Smooth Curve (matching productivity_flow_breakdown.png)
    let y4 = y3 + 172.0 + 14.0;
    let mut hourly_secs = [0u32; 24];
    let mut h_cursor = end_date.clone();
    for _ in 0..days_count {
        if let Some(arr) = view.stats.hourly_history.get(&h_cursor) {
            for (h_i, &v) in arr.iter().enumerate() {
                hourly_secs[h_i] += v;
            }
        }
        h_cursor = prev_iso_date(&h_cursor);
    }
    let mut hourly_mins = [0u32; 24];
    for i in 0..24 {
        hourly_mins[i] = if hourly_secs[i] > 0 { (hourly_secs[i] / 60).max(1) } else { 0 };
    }
    let mut best_win_h = 0usize;
    let mut best_win_sum = 0u32;
    for h in 0..24 {
        let sum = hourly_mins[h] + hourly_mins[(h + 1) % 24];
        if sum > best_win_sum {
            best_win_sum = sum;
            best_win_h = h;
        }
    }
    let total_flow_mins: u32 = hourly_mins.iter().sum();
    let (persona, p_col, insight_text) = evaluate_chronotype(&hourly_mins, best_win_h, total_flow_mins);

    draw_text_nowrap(
        dc,
        dwrite,
        &format!("24-Hour Productivity Flow  •  {}", view.stats_period.label()),
        RectF { x: mc.x + 2.0, y: y4 + 2.0, w: 340.0, h: 18.0 },
        11.6,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        rgba(242, 242, 248, 0.96),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    let with_alpha = |c: D2D1_COLOR_F, a: f32| D2D1_COLOR_F { a, ..c };
    let badge_w = (measure_text_width(dwrite, persona, 9.8, DWRITE_FONT_WEIGHT_SEMI_BOLD) + 26.0).clamp(110.0, 210.0);
    let badge_r = RectF { x: mc.x + w - badge_w, y: y4, w: badge_w, h: 22.0 };
    draw_rounded_card(dc, badge_r, 11.0, with_alpha(p_col, 0.14), with_alpha(p_col, 0.45), 1.0)?;
    draw_text_nowrap(dc, dwrite, persona, badge_r, 9.8, DWRITE_FONT_WEIGHT_SEMI_BOLD, p_col, DWRITE_TEXT_ALIGNMENT_CENTER)?;

    let flow_card = RectF { x: mc.x, y: y4 + 28.0, w, h: 150.0 };
    draw_rounded_card(dc, flow_card, 8.0, rgba(22, 22, 26, 0.94), rgba(255, 255, 255, 0.06), 1.0)?;
    let f_area = RectF { x: flow_card.x + 20.0, y: flow_card.y + 18.0, w: flow_card.w - 40.0, h: 78.0 };
    let max_hs = (*hourly_secs.iter().max().unwrap_or(&60)).max(60) as f32;
    let pts: Vec<Vector2> = (0..24)
        .map(|h| {
            let x = f_area.x + (h as f32 / 23.0) * f_area.w;
            let y = f_area.y + f_area.h - (hourly_secs[h] as f32 / max_hs) * (f_area.h - 10.0);
            pt(x, y)
        })
        .collect();

    // Build smooth cubic Bezier curve through all 24 points
    let flow_fill = unsafe { dc.CreateSolidColorBrush(&hex_color(accent, 0.18), None) }?;
    let flow_stroke = unsafe { dc.CreateSolidColorBrush(&hex_color(accent, 0.96), None) }?;
    let area_geo: ID2D1PathGeometry1 = unsafe { factory.CreatePathGeometry() }?;
    let line_geo: ID2D1PathGeometry1 = unsafe { factory.CreatePathGeometry() }?;
    let a_sink = unsafe { area_geo.Open() }?;
    let l_sink = unsafe { line_geo.Open() }?;
    unsafe {
        a_sink.BeginFigure(pt(f_area.x, f_area.y + f_area.h), D2D1_FIGURE_BEGIN_FILLED);
        a_sink.AddLine(pts[0]);
        l_sink.BeginFigure(pts[0], D2D1_FIGURE_BEGIN_HOLLOW);
        for i in 0..(pts.len() - 1) {
            let p0 = if i == 0 { pts[0] } else { pts[i - 1] };
            let p1 = pts[i];
            let p2 = pts[i + 1];
            let p3 = if i + 2 < pts.len() { pts[i + 2] } else { pts[i + 1] };
            let c1 = pt(p1.X + (p2.X - p0.X) / 6.0, (p1.Y + (p2.Y - p0.Y) / 6.0).min(f_area.y + f_area.h));
            let c2 = pt(p2.X - (p3.X - p1.X) / 6.0, (p2.Y - (p3.Y - p1.Y) / 6.0).min(f_area.y + f_area.h));
            let seg = D2D1_BEZIER_SEGMENT { point1: c1, point2: c2, point3: p2 };
            a_sink.AddBezier(&seg);
            l_sink.AddBezier(&seg);
        }
        a_sink.AddLine(pt(f_area.x + f_area.w, f_area.y + f_area.h));
        a_sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        l_sink.EndFigure(D2D1_FIGURE_END_OPEN);
        a_sink.Close()?;
        l_sink.Close()?;
        dc.FillGeometry(&area_geo, &flow_fill, None);
        dc.DrawGeometry(&line_geo, &flow_stroke, 2.2, None);
    }

    let (peak_idx, &peak_sec_val) = hourly_secs.iter().enumerate().max_by_key(|&(_, s)| s).unwrap_or((view.cur_hour.min(23), &0));
    if peak_sec_val > 0 {
        let pk = pts[peak_idx];
        let halo_b = unsafe { dc.CreateSolidColorBrush(&hex_color(accent, 0.28), None) }?;
        let dot_b = unsafe { dc.CreateSolidColorBrush(&rgba(245, 250, 255, 0.98), None) }?;
        unsafe {
            dc.FillEllipse(&D2D1_ELLIPSE { point: pk, radiusX: 8.5, radiusY: 8.5 }, &halo_b);
            dc.DrawEllipse(&D2D1_ELLIPSE { point: pk, radiusX: 4.5, radiusY: 4.5 }, &flow_stroke, 2.0, None);
            dc.FillEllipse(&D2D1_ELLIPSE { point: pk, radiusX: 3.0, radiusY: 3.0 }, &dot_b);
        }
    }

    let flow_hover_rect = RectF {
        x: f_area.x - 8.0,
        y: f_area.y - 8.0,
        w: f_area.w + 16.0,
        h: f_area.h + 18.0,
    };
    let hovered_flow: Option<(usize, u32, Vector2)> = cursor_in_mc
        .filter(|&(cx, cy)| flow_hover_rect.contains(cx, cy))
        .map(|(cx, _)| {
            let h_idx = (((cx - f_area.x) / f_area.w.max(1.0)) * 23.0)
                .round()
                .clamp(0.0, 23.0) as usize;
            (h_idx, hourly_secs[h_idx], pts[h_idx])
        });
    if let Some((_, _, hp)) = hovered_flow {
        let guide_b = unsafe { dc.CreateSolidColorBrush(&rgba(255, 255, 255, 0.22), None) }?;
        let h_halo = unsafe { dc.CreateSolidColorBrush(&hex_color(accent, 0.36), None) }?;
        let h_dot = unsafe { dc.CreateSolidColorBrush(&rgba(255, 255, 255, 0.98), None) }?;
        unsafe {
            dc.DrawLine(pt(hp.X, f_area.y), pt(hp.X, f_area.y + f_area.h), &guide_b, 1.0, None);
            dc.FillEllipse(&D2D1_ELLIPSE { point: hp, radiusX: 8.0, radiusY: 8.0 }, &h_halo);
            dc.FillEllipse(&D2D1_ELLIPSE { point: hp, radiusX: 4.0, radiusY: 4.0 }, &h_dot);
        }
    }

    for (idx, lbl) in [(0, "00:00"), (4, "04:00"), (8, "08:00"), (12, "12:00"), (16, "16:00"), (20, "20:00"), (23, "24:00")] {
        let lx = (f_area.x + (idx as f32 / 23.0) * f_area.w - 18.0).clamp(flow_card.x + 4.0, flow_card.x + flow_card.w - 40.0);
        draw_text_nowrap(dc, dwrite, lbl, RectF { x: lx, y: f_area.y + f_area.h + 4.0, w: 36.0, h: 14.0 }, 8.6, DWRITE_FONT_WEIGHT_NORMAL, rgba(155, 160, 174, 0.88), DWRITE_TEXT_ALIGNMENT_CENTER)?;
    }
    draw_text_nowrap(
        dc,
        dwrite,
        &insight_text,
        RectF { x: flow_card.x + 14.0, y: flow_card.y + flow_card.h - 24.0, w: flow_card.w - 28.0, h: 16.0 },
        9.4,
        DWRITE_FONT_WEIGHT_NORMAL,
        rgba(182, 188, 200, 0.92),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;

    // 6. Application & Tool Breakdown (real icons, clickable PRODUCTIVE/NEUTRAL/DISTRACTING pills, Ranked by focus time)
    let y5 = y4 + 178.0 + 14.0;
    draw_text_nowrap(dc, dwrite, "Application & Tool Breakdown", RectF { x: mc.x + 2.0, y: y5 + 2.0, w: 260.0, h: 18.0 }, 11.8, DWRITE_FONT_WEIGHT_SEMI_BOLD, rgba(242, 242, 248, 0.96), DWRITE_TEXT_ALIGNMENT_LEADING)?;
    draw_text_nowrap(dc, dwrite, "Ranked by focus time (click category to switch)", RectF { x: mc.x + w - 280.0, y: y5 + 3.0, w: 278.0, h: 16.0 }, 9.4, DWRITE_FONT_WEIGHT_NORMAL, rgba(150, 155, 168, 0.88), DWRITE_TEXT_ALIGNMENT_TRAILING)?;

    let shown = view.stats_apps.len().min(12);
    let total_secs_all: u32 = view.stats_apps.iter().map(|a| a.secs).sum::<u32>().max(1);
    let max_app_secs: u32 = view.stats_apps.first().map(|a| a.secs).unwrap_or(1).max(1);
    if shown == 0 {
        let empty_card = RectF { x: mc.x, y: y5 + 32.0, w, h: 46.0 };
        draw_rounded_card(dc, empty_card, 8.0, rgba(32, 32, 37, 0.94), rgba(255, 255, 255, 0.06), 1.0)?;
        draw_text_nowrap(dc, dwrite, "No tracked app usage recorded in this period yet.", RectF { x: empty_card.x + 14.0, y: empty_card.y + 12.0, w: empty_card.w - 28.0, h: 22.0 }, 10.6, DWRITE_FONT_WEIGHT_NORMAL, rgba(155, 160, 174, 0.85), DWRITE_TEXT_ALIGNMENT_LEADING)?;
    } else {
        for (i, app) in view.stats_apps.iter().take(12).enumerate() {
            let row_y = y5 + 32.0 + i as f32 * 54.0;
            let row_card = RectF { x: mc.x, y: row_y, w, h: 46.0 };
            draw_rounded_card(dc, row_card, 8.0, rgba(32, 32, 37, 0.94), rgba(255, 255, 255, 0.06), 1.0)?;

            // App Icon (real extracted bitmap or colorful monogram avatar)
            let ico_s = 20.0;
            let ico_r = RectF { x: row_card.x + 12.0, y: row_card.y + 7.0, w: ico_s, h: ico_s };
            if let Some(bmp) = app.icon {
                unsafe {
                    dc.DrawBitmap(bmp, Some(&ico_r.to_d2d()), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None);
                }
            } else {
                let (c_bg, c_border) = app_monogram_color(app.exe_name);
                let tile_bg = windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F {
                    r: c_bg.r,
                    g: c_bg.g,
                    b: c_bg.b,
                    a: c_bg.a,
                };
                let tile_border = windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F {
                    r: c_border.r,
                    g: c_border.g,
                    b: c_border.b,
                    a: c_border.a,
                };
                draw_rounded_card(dc, ico_r, 5.0, tile_bg, tile_border, 1.0)?;
                let initial = app.exe_name.chars().find(|c| c.is_alphanumeric()).unwrap_or('A').to_ascii_uppercase().to_string();
                draw_text_nowrap(
                    dc,
                    dwrite,
                    &initial,
                    RectF { x: ico_r.x, y: ico_r.y - 0.5, w: ico_r.w, h: ico_r.h },
                    10.5,
                    DWRITE_FONT_WEIGHT_BOLD,
                    rgba(255, 255, 255, 0.96),
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                )?;
            }

            let exe_w = measure_text_width(dwrite, app.exe_name, 11.2, DWRITE_FONT_WEIGHT_SEMI_BOLD).min(w - 300.0);
            draw_text_nowrap(
                dc,
                dwrite,
                app.exe_name,
                RectF { x: row_card.x + 36.0, y: row_card.y + 7.0, w: exe_w + 6.0, h: 18.0 },
                11.2,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                rgba(244, 244, 250, 0.96),
                DWRITE_TEXT_ALIGNMENT_LEADING,
            )?;

            // Clickable Category Pill (● PRODUCTIVE / ● NEUTRAL / ● DISTRACTING)
            let (cat_col, cat_bg, cat_lbl) = match app.category {
                "productive" => (rgba(52, 211, 153, 0.98), rgba(16, 185, 129, 0.14), "PRODUCTIVE"),
                "distracting" => (rgba(248, 113, 113, 0.98), rgba(239, 68, 68, 0.14), "DISTRACTING"),
                _ => (rgba(251, 191, 36, 0.98), rgba(245, 158, 11, 0.14), "NEUTRAL"),
            };
            let cat_hovered = view.hovered == Some(ControlId::BtnCycleAppCategory(i));
            let pill_w = if app.category == "neutral" { 74.0 } else { 88.0 };
            let pill_r = RectF {
                x: row_card.x + 36.0 + exe_w + 10.0,
                y: row_card.y + 8.0,
                w: pill_w,
                h: 17.0,
            };
            draw_rounded_card(
                dc,
                pill_r,
                8.5,
                if cat_hovered { with_alpha(cat_col, 0.24) } else { cat_bg },
                with_alpha(cat_col, if cat_hovered { 0.85 } else { 0.45 }),
                1.0,
            )?;
            let dot_b = unsafe { dc.CreateSolidColorBrush(&cat_col, None) }?;
            unsafe {
                dc.FillEllipse(&D2D1_ELLIPSE { point: pt(pill_r.x + 8.0, pill_r.y + 8.5), radiusX: 2.6, radiusY: 2.6 }, &dot_b);
            }
            draw_text_nowrap(
                dc,
                dwrite,
                cat_lbl,
                RectF { x: pill_r.x + 13.0, y: pill_r.y, w: pill_r.w - 16.0, h: pill_r.h },
                8.2,
                DWRITE_FONT_WEIGHT_BOLD,
                cat_col,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;

            // Time + share % + Block button
            let share_pct = (app.secs as f32 / total_secs_all as f32 * 100.0).round();
            draw_text_nowrap(
                dc,
                dwrite,
                &format!("{} ({:.0}%)", format_secs_compact(app.secs), share_pct),
                RectF { x: row_card.x + row_card.w - 182.0, y: row_card.y + 8.0, w: 96.0, h: 17.0 },
                10.2,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                hex_color(accent, 0.96),
                DWRITE_TEXT_ALIGNMENT_TRAILING,
            )?;
            let btn_id = ControlId::BtnBlockAppFromStats(i);
            draw_segment_button(
                dc,
                dwrite,
                find_hit(layout, btn_id),
                if app.is_blocked { "Blocked" } else { "Block" },
                app.is_blocked,
                view.hovered == Some(btn_id),
                if app.is_blocked { "#EF4444" } else { accent },
            )?;

            // Full-width bottom progress bar
            let rel = app.secs as f32 / max_app_secs as f32;
            let prog_bg = RectF { x: row_card.x + 12.0, y: row_card.y + 34.0, w: row_card.w - 24.0, h: 4.5 };
            draw_rounded_card(dc, prog_bg, 2.2, rgba(20, 20, 26, 0.92), rgba(0, 0, 0, 0.0), 0.0)?;
            draw_rounded_card(
                dc,
                RectF { x: prog_bg.x, y: prog_bg.y, w: (prog_bg.w * rel).max(6.0), h: prog_bg.h },
                2.2,
                hex_color(accent, 0.94),
                rgba(0, 0, 0, 0.0),
                0.0,
            )?;
        }
    }

    // Floating hover tooltip on Contribution Activity heatmap square
    if let Some((date_s, mins, cell_r)) = hovered_heat {
        let hrs = mins as f32 / 60.0;
        let line1 = format_full_date_label(&date_s);
        let line2 = if mins > 0 {
            format!("{hrs:.1} hrs  ({})", format_secs_compact(mins * 60))
        } else {
            "0.0 hrs  (No focus logged)".to_string()
        };
        let tw = measure_text_width(dwrite, &line1, 10.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)
            .max(measure_text_width(dwrite, &line2, 9.8, DWRITE_FONT_WEIGHT_NORMAL))
            + 20.0;
        let th = 42.0;
        let tx = (cell_r.x + cell_r.w * 0.5 - tw * 0.5).clamp(mc.x + 4.0, mc.x + mc.w - tw - 4.0);
        let ty = if cell_r.y - th - 6.0 >= mc.y + 2.0 {
            cell_r.y - th - 6.0
        } else {
            (cell_r.y + cell_r.h + 6.0).min(mc.y + mc.h - th - 2.0)
        };
        let tip = RectF { x: tx, y: ty, w: tw, h: th };
        draw_rounded_card(dc, tip, 8.0, rgba(16, 17, 22, 0.97), hex_color(accent, 0.65), 1.0)?;
        draw_text_nowrap(dc, dwrite, &line1, RectF { x: tip.x + 10.0, y: tip.y + 5.0, w: tip.w - 20.0, h: 15.0 }, 10.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, rgba(244, 246, 252, 0.98), DWRITE_TEXT_ALIGNMENT_LEADING)?;
        draw_text_nowrap(dc, dwrite, &line2, RectF { x: tip.x + 10.0, y: tip.y + 21.0, w: tip.w - 20.0, h: 15.0 }, 9.8, DWRITE_FONT_WEIGHT_BOLD, if mins > 0 { hex_color(accent, 0.98) } else { rgba(160, 165, 178, 0.88) }, DWRITE_TEXT_ALIGNMENT_LEADING)?;
    }

    // Floating hover tooltip on 24-Hour Productivity Flow curve (with small focused app icons!)
    if let Some((h_idx, h_secs, hp)) = hovered_flow {
        let top_apps = view.stats.period_hourly_apps(&end_date, days_count, h_idx);
        let shown_apps: Vec<&(String, u32)> = top_apps.iter().take(4).collect();
        let row_cnt = shown_apps.len().max(1);
        let tw = 224.0;
        let th = 32.0 + row_cnt as f32 * 20.0 + 6.0;
        let tx = if hp.X + 14.0 + tw <= mc.x + mc.w - 4.0 {
            hp.X + 14.0
        } else {
            (hp.X - tw - 14.0).max(mc.x + 4.0)
        };
        let ty = (hp.Y - th * 0.5).clamp(mc.y + 4.0, mc.y + mc.h - th - 4.0);
        let tip = RectF { x: tx, y: ty, w: tw, h: th };
        draw_rounded_card(dc, tip, 9.0, rgba(16, 17, 22, 0.97), hex_color(accent, 0.72), 1.0)?;

        let next_h = (h_idx + 1) % 24;
        draw_text_nowrap(
            dc,
            dwrite,
            &format!("{:02}:00 — {:02}:00", h_idx, next_h),
            RectF { x: tip.x + 10.0, y: tip.y + 6.0, w: 110.0, h: 16.0 },
            10.2,
            DWRITE_FONT_WEIGHT_BOLD,
            rgba(244, 246, 252, 0.98),
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        draw_text_nowrap(
            dc,
            dwrite,
            &format_secs_compact(h_secs),
            RectF { x: tip.x + tip.w - 86.0, y: tip.y + 6.0, w: 76.0, h: 16.0 },
            10.2,
            DWRITE_FONT_WEIGHT_BOLD,
            hex_color(accent, 0.98),
            DWRITE_TEXT_ALIGNMENT_TRAILING,
        )?;
        draw_rounded_card(dc, RectF { x: tip.x + 10.0, y: tip.y + 25.0, w: tip.w - 20.0, h: 1.0 }, 0.5, rgba(255, 255, 255, 0.08), rgba(0, 0, 0, 0.0), 0.0)?;

        if shown_apps.is_empty() {
            let empty_msg = if h_secs > 0 {
                "No per-hour app details saved"
            } else {
                "No focus activity this hour"
            };
            draw_text_nowrap(
                dc,
                dwrite,
                empty_msg,
                RectF { x: tip.x + 10.0, y: tip.y + 30.0, w: tip.w - 20.0, h: 18.0 },
                9.5,
                DWRITE_FONT_WEIGHT_NORMAL,
                rgba(155, 160, 175, 0.88),
                DWRITE_TEXT_ALIGNMENT_LEADING,
            )?;
        } else {
            for (ai, (exe, a_secs)) in shown_apps.iter().enumerate() {
                let ry = tip.y + 30.0 + ai as f32 * 20.0;
                let ico_r = RectF { x: tip.x + 10.0, y: ry + 2.0, w: 14.0, h: 14.0 };
                let low = exe.to_ascii_lowercase();
                let icon_bmp = if low == "focusgrow.exe" || low == "focusgrow-app.exe" {
                    view.app_icon_logo
                } else {
                    view.app_icons_map.get(&low)
                };
                if let Some(bmp) = icon_bmp {
                    unsafe {
                        dc.DrawBitmap(bmp, Some(&ico_r.to_d2d()), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None);
                    }
                } else {
                    draw_rounded_card(dc, ico_r, 3.0, rgba(58, 60, 72, 0.92), rgba(255, 255, 255, 0.14), 0.5)?;
                    let ch = exe.chars().next().unwrap_or('A').to_ascii_uppercase().to_string();
                    draw_text_nowrap(dc, dwrite, &ch, ico_r, 8.2, DWRITE_FONT_WEIGHT_BOLD, rgba(236, 238, 246, 0.94), DWRITE_TEXT_ALIGNMENT_CENTER)?;
                }
                draw_text_nowrap(
                    dc,
                    dwrite,
                    exe,
                    RectF { x: tip.x + 29.0, y: ry + 1.0, w: tip.w - 92.0, h: 16.0 },
                    9.8,
                    DWRITE_FONT_WEIGHT_MEDIUM,
                    rgba(232, 235, 244, 0.95),
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                )?;
                draw_text_nowrap(
                    dc,
                    dwrite,
                    &format_secs_compact(*a_secs),
                    RectF { x: tip.x + tip.w - 64.0, y: ry + 1.0, w: 54.0, h: 16.0 },
                    9.4,
                    DWRITE_FONT_WEIGHT_SEMI_BOLD,
                    rgba(170, 176, 190, 0.92),
                    DWRITE_TEXT_ALIGNMENT_TRAILING,
                )?;
            }
        }
    }

    unsafe {
        dc.PopAxisAlignedClip();
    }
    Ok(())
}
