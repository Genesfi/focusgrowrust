use anyhow::Result;
use focusgrow_gfx::dcomp::{hex_color, rgba};
use windows::Win32::Graphics::Direct2D::ID2D1DeviceContext;
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING,
};

use super::icons::{draw_vector_icon, draw_vector_pill, VectorIcon};
use super::layout::find_hit;
use super::primitives::{
    draw_rounded_card, draw_segment_button,
    draw_text_nowrap,
};
use super::types::{ControlId, RectF, RenderView, UiLayout};

pub(super) fn draw_goal_modal(
    dc: &ID2D1DeviceContext,
    dwrite: &IDWriteFactory,
    card: RectF,
    mr: RectF,
    layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    draw_rounded_card(dc, card, layout.card_radius, rgba(8, 8, 12, 0.72), rgba(0, 0, 0, 0.0), 0.0)?;
    draw_rounded_card(dc, mr, 14.0, rgba(28, 28, 32, 0.99), rgba(255, 255, 255, 0.12), 1.0)?;

    draw_vector_icon(
        dc,
        None,
        RectF { x: mr.x + 18.0, y: mr.y + 15.0, w: 18.0, h: 18.0 },
        VectorIcon::Target,
        hex_color(view.effective_accent, 0.96),
    )?;
    draw_text_nowrap(
        dc,
        dwrite,
        "Edit Daily Goals",
        RectF { x: mr.x + 42.0, y: mr.y + 11.0, w: mr.w - 90.0, h: 20.0 },
        14.5,
        DWRITE_FONT_WEIGHT_BOLD,
        rgba(248, 248, 252, 0.98),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    draw_text_nowrap(
        dc,
        dwrite,
        "Set your daily work target & posture break shield goal",
        RectF { x: mr.x + 42.0, y: mr.y + 30.0, w: mr.w - 90.0, h: 16.0 },
        10.5,
        DWRITE_FONT_WEIGHT_NORMAL,
        rgba(155, 155, 166, 0.90),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    draw_vector_pill(
        dc,
        find_hit(layout, ControlId::BtnCloseModal),
        VectorIcon::Close,
        view.hovered == Some(ControlId::BtnCloseModal),
        false,
        "#EF4444",
    )?;

    draw_text_nowrap(
        dc,
        dwrite,
        "Daily Focus Target",
        RectF { x: mr.x + 20.0, y: mr.y + 72.0, w: mr.w - 40.0, h: 18.0 },
        12.0,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        rgba(235, 235, 244, 0.96),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    draw_text_nowrap(
        dc,
        dwrite,
        "0.1h tolerance applies (e.g. 3.9h counts for a 4h goal)",
        RectF { x: mr.x + 20.0, y: mr.y + 91.0, w: mr.w - 40.0, h: 15.0 },
        10.2,
        DWRITE_FONT_WEIGHT_NORMAL,
        rgba(155, 155, 168, 0.88),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    let cur_goal_hrs = (view.config.daily_goal_minutes / 60).max(1);
    for h_val in [1u32, 2, 3, 4, 5, 6, 8] {
        let id = ControlId::BtnGoalHours(h_val);
        draw_segment_button(
            dc,
            dwrite,
            find_hit(layout, id),
            &format!("{h_val}h"),
            cur_goal_hrs == h_val,
            view.hovered == Some(id),
            view.effective_accent,
        )?;
    }

    draw_text_nowrap(
        dc,
        dwrite,
        "Daily Posture Stand Goal (Shield)",
        RectF { x: mr.x + 20.0, y: mr.y + 174.0, w: mr.w - 40.0, h: 18.0 },
        12.0,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        rgba(235, 235, 244, 0.96),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    draw_text_nowrap(
        dc,
        dwrite,
        "Completing this many posture breaks shields your work streak on rest days",
        RectF { x: mr.x + 20.0, y: mr.y + 193.0, w: mr.w - 40.0, h: 15.0 },
        10.2,
        DWRITE_FONT_WEIGHT_NORMAL,
        rgba(155, 155, 168, 0.88),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    let cur_stands = view.stats.health_daily_goal_breaks.max(1);
    for b_val in [2u32, 3, 4, 6, 8] {
        let id = ControlId::BtnHealthGoalBreaks(b_val);
        draw_segment_button(
            dc,
            dwrite,
            find_hit(layout, id),
            &format!("{b_val}x"),
            cur_stands == b_val,
            view.hovered == Some(id),
            "#10B981",
        )?;
    }

    if let Some(done_r) = find_hit(layout, ControlId::BtnCloseModal) {
        draw_segment_button(
            dc,
            dwrite,
            Some(done_r),
            "Done",
            true,
            view.hovered == Some(ControlId::BtnCloseModal),
            view.effective_accent,
        )?;
    }
    Ok(())
}

pub(super) fn draw_prayer_modal(
    dc: &ID2D1DeviceContext,
    dwrite: &IDWriteFactory,
    card: RectF,
    mr: RectF,
    layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    draw_rounded_card(dc, card, layout.card_radius, rgba(8, 8, 12, 0.76), rgba(0, 0, 0, 0.0), 0.0)?;
    draw_rounded_card(dc, mr, 14.0, rgba(24, 24, 29, 0.99), rgba(255, 255, 255, 0.13), 1.0)?;

    let accent = view.effective_accent;
    draw_text_nowrap(
        dc,
        dwrite,
        "Prayer Location & Auto GPS",
        RectF { x: mr.x + 20.0, y: mr.y + 13.0, w: mr.w - 165.0, h: 24.0 },
        14.5,
        DWRITE_FONT_WEIGHT_BOLD,
        rgba(248, 248, 252, 0.98),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;

    if let Some(gps_r) = find_hit(layout, ControlId::BtnPrayerAutoGps) {
        let gps_hov = view.hovered == Some(ControlId::BtnPrayerAutoGps);
        draw_rounded_card(
            dc,
            gps_r,
            8.0,
            if gps_hov { hex_color(accent, 0.24) } else { hex_color(accent, 0.14) },
            hex_color(accent, if gps_hov { 0.85 } else { 0.50 }),
            1.0,
        )?;
        draw_text_nowrap(
            dc,
            dwrite,
            if view.prayer_loc_busy { "Locating..." } else { "Auto GPS" },
            gps_r,
            10.2,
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

    if let Some(sr) = find_hit(layout, ControlId::BtnPrayerSearchBox) {
        draw_rounded_card(
            dc,
            sr,
            8.0,
            rgba(18, 18, 22, 0.96),
            if view.prayer_search_focused { hex_color(accent, 0.78) } else { rgba(255, 255, 255, 0.10) },
            1.0,
        )?;
        let (txt, col) = if view.prayer_search_query.is_empty() {
            ("Type city or area (e.g. Makassar, Padang Batung)...", rgba(140, 144, 156, 0.86))
        } else {
            (view.prayer_search_query, rgba(244, 246, 252, 0.98))
        };
        draw_text_nowrap(
            dc,
            dwrite,
            txt,
            RectF { x: sr.x + 10.0, y: sr.y, w: (sr.w - 38.0).max(60.0), h: sr.h },
            11.0,
            DWRITE_FONT_WEIGHT_NORMAL,
            col,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        if !view.prayer_search_query.is_empty() {
            draw_vector_pill(
                dc,
                find_hit(layout, ControlId::BtnPrayerSearchClear),
                VectorIcon::Close,
                view.hovered == Some(ControlId::BtnPrayerSearchClear),
                false,
                accent,
            )?;
        }
    }
    draw_segment_button(
        dc,
        dwrite,
        find_hit(layout, ControlId::BtnPrayerSearchOnline),
        "Search",
        true,
        view.hovered == Some(ControlId::BtnPrayerSearchOnline),
        accent,
    )?;

    if view.prayer_city_results.is_empty() {
        draw_text_nowrap(
            dc,
            dwrite,
            "No offline match. Click Search to lookup online via GPS/Map!",
            RectF { x: mr.x + 20.0, y: mr.y + 132.0, w: mr.w - 40.0, h: 24.0 },
            10.8,
            DWRITE_FONT_WEIGHT_NORMAL,
            rgba(165, 170, 182, 0.88),
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
    } else {
        for (i, city) in view.prayer_city_results.iter().take(6).enumerate() {
            let Some(row_r) = find_hit(layout, ControlId::BtnPrayerCityPick(i)) else {
                continue;
            };
            let is_cur = (city.lat - view.config.prayer_lat).abs() < 0.08
                && (city.lng - view.config.prayer_lng).abs() < 0.08;
            let hov = view.hovered == Some(ControlId::BtnPrayerCityPick(i));
            draw_rounded_card(
                dc,
                row_r,
                8.0,
                if is_cur { hex_color(accent, 0.16) } else if hov { rgba(48, 50, 60, 0.94) } else { rgba(32, 33, 40, 0.92) },
                if is_cur { hex_color(accent, 0.72) } else { rgba(255, 255, 255, 0.07) },
                1.0,
            )?;
            draw_text_nowrap(
                dc,
                dwrite,
                &city.name,
                RectF { x: row_r.x + 12.0, y: row_r.y + 2.0, w: row_r.w - 155.0, h: 17.0 },
                11.0,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                rgba(244, 246, 252, 0.97),
                DWRITE_TEXT_ALIGNMENT_LEADING,
            )?;
            draw_text_nowrap(
                dc,
                dwrite,
                &format!("Lat {:.4}, Lng {:.4}", city.lat, city.lng),
                RectF { x: row_r.x + 12.0, y: row_r.y + 18.0, w: row_r.w - 155.0, h: 14.0 },
                9.2,
                DWRITE_FONT_WEIGHT_NORMAL,
                rgba(155, 160, 175, 0.88),
                DWRITE_TEXT_ALIGNMENT_LEADING,
            )?;
            draw_text_nowrap(
                dc,
                dwrite,
                &format!("UTC{:+}", city.tz),
                RectF { x: row_r.x + row_r.w - 78.0, y: row_r.y + 8.0, w: 66.0, h: 18.0 },
                9.8,
                DWRITE_FONT_WEIGHT_BOLD,
                if is_cur { hex_color(accent, 0.98) } else { rgba(175, 180, 196, 0.9) },
                DWRITE_TEXT_ALIGNMENT_TRAILING,
            )?;
        }
    }

    // Active coordinates footer strip
    let foot_y = mr.y + mr.h - 40.0;
    let status_txt = view
        .prayer_loc_status
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            format!(
                "Active: Lat {:.4}, Lng {:.4} (UTC{:+})",
                view.config.prayer_lat, view.config.prayer_lng, view.config.prayer_tz
            )
        });
    draw_rounded_card(dc, RectF { x: mr.x + 18.0, y: foot_y, w: mr.w - 36.0, h: 28.0 }, 7.0, rgba(18, 19, 24, 0.94), rgba(255, 255, 255, 0.06), 1.0)?;
    draw_text_nowrap(
        dc,
        dwrite,
        &status_txt,
        RectF { x: mr.x + 28.0, y: foot_y + 4.0, w: mr.w - 56.0, h: 20.0 },
        10.0,
        DWRITE_FONT_WEIGHT_MEDIUM,
        hex_color(accent, 0.96),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    Ok(())
}
