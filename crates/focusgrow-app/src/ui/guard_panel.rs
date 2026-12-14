use anyhow::Result;
use focusgrow_gfx::dcomp::{hex_color, rgba};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1Factory1,
    D2D1_INTERPOLATION_MODE_LINEAR,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
};

use super::icons::{
    draw_rotated_pill_fx, draw_vector_icon, draw_vector_pill, VectorIcon,
};
use super::layout::{blocked_apps_capacity, find_hit};
use super::primitives::{
    draw_guard_tab_pill_icon, draw_rounded_card, draw_segment_button,
    draw_subtle_button, draw_switch_pill, draw_text_nowrap,
};
use super::types::{
    AppFilter, ControlId, GuardTab, RectF, RenderView, UiLayout, COMMON_SITE_PRESETS,
};

pub(super) fn draw_right_guard_card(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    dwrite: &IDWriteFactory,
    bot_card: RectF,
    layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    draw_guard_tab_pill_icon(
        dc,
        Some(factory),
        dwrite,
        find_hit(layout, ControlId::BtnGuardTabApps),
        "Blocked Apps",
        Some(VectorIcon::Ban),
        view.guard_tab == GuardTab::BlockedApps,
        view.hovered == Some(ControlId::BtnGuardTabApps),
        view.effective_accent,
    )?;
    draw_guard_tab_pill_icon(
        dc,
        Some(factory),
        dwrite,
        find_hit(layout, ControlId::BtnGuardTabSites),
        "Restricted Sites",
        Some(VectorIcon::Globe),
        view.guard_tab == GuardTab::RestrictedSites,
        view.hovered == Some(ControlId::BtnGuardTabSites),
        view.effective_accent,
    )?;
    draw_guard_tab_pill_icon(
        dc,
        Some(factory),
        dwrite,
        find_hit(layout, ControlId::BtnGuardTabPrayer),
        "Prayer Times",
        Some(VectorIcon::Moon),
        view.guard_tab == GuardTab::PrayerTimes,
        view.hovered == Some(ControlId::BtnGuardTabPrayer),
        view.effective_accent,
    )?;

    // Extension Sync badge + animated spin refresh icon matching main_dashboard.png
    if let Some(ref_r) = find_hit(layout, ControlId::BtnGuardRefreshApps) {
        let sync_r = RectF { x: ref_r.x - 98.0, y: ref_r.y + 2.0, w: 92.0, h: 22.0 };
        let synced = view.bridge_port > 0;
        draw_rounded_card(
            dc,
            sync_r,
            6.0,
            if synced { rgba(16, 185, 129, 0.12) } else { rgba(70, 70, 78, 0.35) },
            if synced { rgba(16, 185, 129, 0.45) } else { rgba(255, 255, 255, 0.12) },
            1.0,
        )?;
        draw_text_nowrap(
            dc,
            dwrite,
            if synced { "Extension Sync" } else { "Bridge Off" },
            sync_r,
            10.0,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            if synced { rgba(52, 211, 153, 0.96) } else { rgba(161, 161, 170, 0.9) },
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
        draw_rotated_pill_fx(
            dc,
            factory,
            ref_r,
            VectorIcon::Refresh,
            view.hovered == Some(ControlId::BtnGuardRefreshApps),
            false,
            view.effective_accent,
            view.guard_refresh_spin_deg,
        )?;
    }

    let content_rect = RectF {
        x: bot_card.x + 16.0,
        y: bot_card.y + 52.0,
        w: bot_card.w - 32.0,
        h: (bot_card.y + bot_card.h - (bot_card.y + 52.0) - 12.0).max(120.0),
    };

    match view.guard_tab {
        GuardTab::BlockedApps => draw_blocked_apps_tab(dc, dwrite, content_rect, layout, view)?,
        GuardTab::RestrictedSites => draw_restricted_sites_tab(dc, dwrite, content_rect, layout, view)?,
        GuardTab::PrayerTimes => draw_prayer_times_tab(dc, dwrite, content_rect, layout, view)?,
    }

    Ok(())
}

pub(super) fn app_monogram_color(exe_name: &str) -> (D2D1_COLOR_F, D2D1_COLOR_F) {
    let mut hash: u32 = 5381;
    for b in exe_name.bytes() {
        hash = ((hash << 5).wrapping_add(hash)).wrapping_add(b.to_ascii_lowercase() as u32);
    }
    let palette = [
        (rgba(16, 185, 129, 0.28), rgba(16, 185, 129, 0.75)), // Emerald Green
        (rgba(59, 130, 246, 0.28), rgba(59, 130, 246, 0.75)), // Blue
        (rgba(139, 92, 246, 0.28), rgba(139, 92, 246, 0.75)), // Violet
        (rgba(245, 158, 11, 0.28), rgba(245, 158, 11, 0.75)), // Amber
        (rgba(236, 72, 153, 0.28), rgba(236, 72, 153, 0.75)), // Pink
        (rgba(6, 182, 212, 0.28), rgba(6, 182, 212, 0.75)),   // Cyan
        (rgba(99, 102, 241, 0.28), rgba(99, 102, 241, 0.75)), // Indigo
        (rgba(239, 68, 68, 0.28), rgba(239, 68, 68, 0.75)),   // Red
    ];
    palette[(hash as usize) % palette.len()]
}

fn draw_blocked_apps_tab(
    dc: &ID2D1DeviceContext,
    dwrite: &IDWriteFactory,
    area: RectF,
    layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    draw_text_nowrap(
        dc,
        dwrite,
        "Checked applications or browser tabs will be blocked during focus sessions. Unchecked apps stay accessible.",
        RectF { x: area.x, y: area.y, w: area.w, h: 16.0 },
        10.2,
        DWRITE_FONT_WEIGHT_NORMAL,
        rgba(161, 161, 170, 0.9),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;

    // Interactive search box matching main_dashboard.png
    let search_bar = RectF { x: area.x, y: area.y + 20.0, w: area.w, h: 28.0 };
    let search_border = if view.search_focused {
        hex_color(view.effective_accent, 0.78)
    } else if view.hovered == Some(ControlId::BtnAppSearchBox) {
        rgba(255, 255, 255, 0.16)
    } else {
        rgba(255, 255, 255, 0.08)
    };
    draw_rounded_card(dc, search_bar, 7.0, rgba(22, 22, 25, 0.92), search_border, 1.0)?;
    draw_vector_icon(dc, None, RectF { x: search_bar.x + 8.0, y: search_bar.y + 6.0, w: 16.0, h: 16.0 }, VectorIcon::Search, rgba(161, 161, 170, 0.85))?;

    let (search_label, search_col) = if view.search_query.is_empty() {
        (
            if view.search_focused { "Type to filter running apps..." } else { "Search applications or browser tabs..." },
            rgba(135, 135, 146, 0.88),
        )
    } else {
        (view.search_query, rgba(244, 244, 250, 0.96))
    };
    draw_text_nowrap(
        dc,
        dwrite,
        search_label,
        RectF { x: search_bar.x + 30.0, y: search_bar.y, w: (search_bar.w - 60.0).max(60.0), h: search_bar.h },
        11.2,
        DWRITE_FONT_WEIGHT_NORMAL,
        search_col,
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    if !view.search_query.is_empty() {
        draw_vector_pill(dc, find_hit(layout, ControlId::BtnAppSearchClear), VectorIcon::Close, view.hovered == Some(ControlId::BtnAppSearchClear), false, view.effective_accent)?;
    }

    draw_segment_button(dc, dwrite, find_hit(layout, ControlId::BtnFilterAll), "All", view.app_filter == AppFilter::All, view.hovered == Some(ControlId::BtnFilterAll), view.effective_accent)?;
    draw_segment_button(dc, dwrite, find_hit(layout, ControlId::BtnFilterBlocked), "Blocked", view.app_filter == AppFilter::Blocked, view.hovered == Some(ControlId::BtnFilterBlocked), view.effective_accent)?;
    draw_segment_button(dc, dwrite, find_hit(layout, ControlId::BtnFilterAccessible), "Accessible", view.app_filter == AppFilter::Accessible, view.hovered == Some(ControlId::BtnFilterAccessible), view.effective_accent)?;

    // Sort pill on right matching main_dashboard.png ("Sort: Latest Open")
    if let Some(sort_r) = find_hit(layout, ControlId::BtnAppSort) {
        let hovered = view.hovered == Some(ControlId::BtnAppSort);
        draw_rounded_card(
            dc,
            sort_r,
            6.0,
            if hovered { rgba(52, 52, 60, 0.92) } else { rgba(32, 32, 37, 0.92) },
            rgba(255, 255, 255, 0.08),
            1.0,
        )?;
        draw_text_nowrap(
            dc,
            dwrite,
            &format!("Sort: {} ▾", view.app_sort.label()),
            RectF { x: sort_r.x + 6.0, y: sort_r.y, w: sort_r.w - 12.0, h: sort_r.h },
            10.2,
            DWRITE_FONT_WEIGHT_MEDIUM,
            rgba(210, 210, 220, 0.92),
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
    }

    if let Some(sec) = view.block_countdown_sec {
        draw_text_nowrap(
            dc,
            dwrite,
            &format!("Closing {} in {}s", view.active_exe, sec),
            RectF { x: area.x + 210.0, y: area.y + 58.0, w: (area.w - 350.0).max(40.0), h: 18.0 },
            10.0,
            DWRITE_FONT_WEIGHT_BOLD,
            rgba(248, 113, 113, 0.96),
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
    }

    if view.running_apps.is_empty() {
        draw_text_nowrap(
            dc,
            dwrite,
            "No matching applications. Click Refresh or clear search.",
            RectF { x: area.x, y: area.y + 114.0, w: area.w, h: 24.0 },
            11.5,
            DWRITE_FONT_WEIGHT_NORMAL,
            rgba(155, 155, 166, 0.8),
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
        return Ok(());
    }

    for (i, app) in view.running_apps.iter().enumerate() {
        let Some(row_r) = find_hit(layout, ControlId::GuardAppToggle(i)) else {
            continue;
        };
        let hovered = view.hovered == Some(ControlId::GuardAppToggle(i));
        let bg = if app.blocked {
            hex_color(view.effective_accent, 0.10)
        } else if hovered {
            rgba(48, 48, 56, 0.92)
        } else {
            rgba(26, 26, 30, 0.92)
        };
        let border = if app.blocked {
            hex_color(view.effective_accent, 0.55)
        } else {
            rgba(255, 255, 255, 0.06)
        };
        draw_rounded_card(dc, row_r, 8.0, bg, border, 1.0)?;

        // Real extracted app HICON bitmap (or rich monogram avatar)
        let icon_r = RectF { x: row_r.x + 10.0, y: row_r.y + (row_r.h - 23.0) * 0.5, w: 23.0, h: 23.0 };
        if let Some(bmp) = app.icon {
            unsafe {
                dc.DrawBitmap(bmp, Some(&icon_r.to_d2d()), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None);
            }
        } else {
            let (tile_bg, tile_border) = app_monogram_color(app.exe_name);
            draw_rounded_card(dc, icon_r, 6.0, tile_bg, tile_border, 1.0)?;
            let ch = app.exe_name.chars().find(|c| c.is_alphanumeric()).unwrap_or('A').to_ascii_uppercase().to_string();
            draw_text_nowrap(dc, dwrite, &ch, RectF { x: icon_r.x, y: icon_r.y - 0.5, w: icon_r.w, h: icon_r.h }, 11.0, DWRITE_FONT_WEIGHT_BOLD, rgba(255, 255, 255, 0.96), DWRITE_TEXT_ALIGNMENT_CENTER)?;
        }

        let tx = icon_r.x + 33.0;
        let tw = (row_r.w - 92.0).max(80.0);
        let text_top = row_r.y + (row_r.h - 31.0) * 0.5;
        draw_text_nowrap(
            dc,
            dwrite,
            if app.title.is_empty() { app.exe_name } else { app.title },
            RectF { x: tx, y: text_top, w: tw, h: 16.0 },
            11.2,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            rgba(240, 240, 246, 0.96),
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        draw_text_nowrap(
            dc,
            dwrite,
            app.exe_name,
            RectF { x: tx, y: text_top + 16.0, w: tw, h: 14.0 },
            9.8,
            DWRITE_FONT_WEIGHT_NORMAL,
            rgba(148, 148, 160, 0.88),
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;

        draw_switch_pill(
            dc,
            RectF { x: row_r.x + row_r.w - 44.0, y: row_r.y + (row_r.h - 18.0) * 0.5, w: 32.0, h: 18.0 },
            app.blocked,
            view.effective_accent,
        )?;
    }

    let cap = blocked_apps_capacity(layout.card_rect.h + 4.0);
    if view.total_matching_apps > cap {
        if let Some(list_r) = layout.guard_list_rect {
            let track = RectF { x: list_r.x + list_r.w - 3.5, y: list_r.y + 2.0, w: 3.5, h: (list_r.h - 4.0).max(20.0) };
            let max_scroll = view.total_matching_apps.saturating_sub(cap).max(1);
            let thumb_h = ((cap as f32 / view.total_matching_apps as f32) * track.h).clamp(24.0, track.h);
            let ratio = (view.app_scroll as f32 / max_scroll as f32).clamp(0.0, 1.0);
            let thumb_y = track.y + (track.h - thumb_h) * ratio;
            draw_rounded_card(dc, RectF { x: track.x, y: thumb_y, w: 3.5, h: thumb_h }, 2.0, rgba(255, 255, 255, 0.24), rgba(0, 0, 0, 0.0), 0.0)?;
        }
    }

    Ok(())
}

pub fn build_site_entries(view: &RenderView<'_>) -> Vec<String> {
    let mut entries: Vec<String> = COMMON_SITE_PRESETS.iter().map(|s| (*s).to_string()).collect();
    for s in &view.config.restricted_sites {
        if !entries.iter().any(|e| e.eq_ignore_ascii_case(s)) {
            entries.push(s.clone());
        }
    }
    entries
}

fn draw_restricted_sites_tab(
    dc: &ID2D1DeviceContext,
    dwrite: &IDWriteFactory,
    area: RectF,
    layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    let sub_line = if view.active_domain.is_empty() {
        "Websites checked below are synced to the FocusGrow browser extension (:8766).".to_string()
    } else {
        format!("Browser tab: {} (emergency passes active: {})", view.active_domain, view.active_pass_count)
    };
    draw_text_nowrap(
        dc,
        dwrite,
        &sub_line,
        RectF { x: area.x, y: area.y, w: area.w, h: 16.0 },
        10.2,
        DWRITE_FONT_WEIGHT_NORMAL,
        rgba(161, 161, 170, 0.9),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;

    // 1. Add Domain Input Bar + Button
    let bar_y = area.y + 18.0;
    let bar_h = 28.0;
    let add_btn_w = 68.0;
    let input_w = area.w - add_btn_w - 8.0;
    let input_r = RectF { x: area.x, y: bar_y, w: input_w, h: bar_h };
    let add_r = RectF { x: area.x + input_w + 8.0, y: bar_y, w: add_btn_w, h: bar_h };

    let input_border = if view.site_input_focused {
        hex_color(view.effective_accent, 0.78)
    } else if view.hovered == Some(ControlId::BtnSiteSearchBox) {
        rgba(255, 255, 255, 0.16)
    } else {
        rgba(255, 255, 255, 0.08)
    };
    draw_rounded_card(dc, input_r, 6.0, rgba(22, 22, 25, 0.92), input_border, 1.0)?;
    draw_vector_icon(dc, None, RectF { x: input_r.x + 8.0, y: input_r.y + 6.0, w: 16.0, h: 16.0 }, VectorIcon::Search, rgba(161, 161, 170, 0.85))?;

    let (label_text, label_col) = if view.site_input_query.is_empty() {
        (
            if view.site_input_focused { "Enter domain (e.g. netflix.com, twitch.tv)..." } else { "Add domain to block (e.g. netflix.com, twitch.tv)..." },
            rgba(135, 135, 146, 0.88),
        )
    } else {
        (view.site_input_query, rgba(244, 244, 250, 0.98))
    };
    draw_text_nowrap(
        dc,
        dwrite,
        label_text,
        RectF { x: input_r.x + 28.0, y: input_r.y, w: (input_r.w - 56.0).max(40.0), h: input_r.h },
        11.0,
        DWRITE_FONT_WEIGHT_NORMAL,
        label_col,
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;

    if !view.site_input_query.is_empty() {
        draw_vector_pill(dc, find_hit(layout, ControlId::BtnSiteClear), VectorIcon::Close, view.hovered == Some(ControlId::BtnSiteClear), false, view.effective_accent)?;
    }

    let add_hovered = view.hovered == Some(ControlId::BtnSiteAdd);
    draw_rounded_card(
        dc,
        add_r,
        6.0,
        if add_hovered { hex_color(view.effective_accent, 0.35) } else { hex_color(view.effective_accent, 0.22) },
        hex_color(view.effective_accent, 0.65),
        1.0,
    )?;
    draw_text_nowrap(
        dc,
        dwrite,
        "+ Add",
        add_r,
        11.2,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        rgba(255, 255, 255, 0.98),
        DWRITE_TEXT_ALIGNMENT_CENTER,
    )?;

    // 2. Grid of site cards
    let entries = build_site_entries(view);
    let grid_y = bar_y + bar_h + 8.0;
    let row_h = 32.0;
    let gap = 6.0;
    let bottom_reserved = 34.0;
    let max_avail_h = area.y + area.h - bottom_reserved - grid_y;
    let visible_rows = ((max_avail_h / (row_h + gap)).floor() as usize).max(1);
    let visible_cap = visible_rows * 2;
    let start_idx = (view.site_scroll * 2).min(entries.len().saturating_sub(visible_cap));

    for vis_i in 0..visible_cap {
        let i = start_idx + vis_i;
        if i >= entries.len() {
            break;
        }
        let domain = &entries[i];
        let Some(r) = find_hit(layout, ControlId::SitePresetToggle(i)) else {
            continue;
        };
        let active = view.config.restricted_sites.iter().any(|s| s.eq_ignore_ascii_case(domain));
        let hovered = view.hovered == Some(ControlId::SitePresetToggle(i));
        let bg = if active { hex_color(view.effective_accent, 0.14) } else if hovered { rgba(55, 55, 64, 0.9) } else { rgba(32, 32, 37, 0.9) };
        let border = if active { hex_color(view.effective_accent, 0.65) } else { rgba(255, 255, 255, 0.07) };
        draw_rounded_card(dc, r, 7.0, bg, border, 1.0)?;

        let is_custom = i >= COMMON_SITE_PRESETS.len();
        let text_max_w = if is_custom { r.w - 78.0 } else { r.w - 52.0 };
        draw_text_nowrap(
            dc,
            dwrite,
            domain,
            RectF { x: r.x + 10.0, y: r.y, w: text_max_w.max(30.0), h: r.h },
            11.2,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            rgba(238, 238, 246, 0.95),
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;

        if is_custom {
            if let Some(del_r) = find_hit(layout, ControlId::SiteCustomDelete(i)) {
                let del_hovered = view.hovered == Some(ControlId::SiteCustomDelete(i));
                draw_rounded_card(
                    dc,
                    del_r,
                    4.0,
                    if del_hovered { rgba(239, 68, 68, 0.3) } else { rgba(255, 255, 255, 0.05) },
                    if del_hovered { rgba(239, 68, 68, 0.6) } else { rgba(255, 255, 255, 0.08) },
                    1.0,
                )?;
                draw_text_nowrap(
                    dc,
                    dwrite,
                    "✕",
                    del_r,
                    9.5,
                    DWRITE_FONT_WEIGHT_BOLD,
                    if del_hovered { rgba(248, 113, 113, 0.98) } else { rgba(161, 161, 170, 0.8) },
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                )?;
            }
        }

        draw_switch_pill(
            dc,
            RectF { x: r.x + r.w - 38.0, y: r.y + (r.h - 16.0) * 0.5, w: 28.0, h: 16.0 },
            active,
            view.effective_accent,
        )?;
    }

    // 3. Bottom info & Clear Passes
    let active_count = view.config.restricted_sites.len();
    let info_text = format!("{active_count} domain{} restricted (synced to extension)", if active_count == 1 { "" } else { "s" });
    draw_text_nowrap(
        dc,
        dwrite,
        &info_text,
        RectF { x: area.x, y: area.y + area.h - 26.0, w: (area.w - 160.0).max(60.0), h: 20.0 },
        10.2,
        DWRITE_FONT_WEIGHT_MEDIUM,
        rgba(156, 163, 175, 0.9),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;

    draw_subtle_button(
        dc,
        dwrite,
        find_hit(layout, ControlId::BtnGuardClearPasses),
        &format!("Clear Passes ({})", view.active_pass_count),
        view.hovered == Some(ControlId::BtnGuardClearPasses),
    )?;

    Ok(())
}

fn draw_prayer_times_tab(
    dc: &ID2D1DeviceContext,
    dwrite: &IDWriteFactory,
    area: RectF,
    layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    let accent = view.effective_accent;

    // 1. Hero Header Card matching WebView2 Prayer Times UI
    let hero_r = RectF { x: area.x, y: area.y, w: area.w, h: 62.0 };
    draw_rounded_card(dc, hero_r, 12.0, rgba(40, 49, 59, 0.72), rgba(255, 255, 255, 0.08), 1.0)?;

    draw_text_nowrap(
        dc,
        dwrite,
        view.local_clock_text,
        RectF { x: hero_r.x + 16.0, y: hero_r.y + 7.0, w: (hero_r.w - 165.0).max(110.0), h: 28.0 },
        22.0,
        DWRITE_FONT_WEIGHT_BOLD,
        rgba(248, 248, 252, 0.98),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    draw_text_nowrap(
        dc,
        dwrite,
        view.local_date_text,
        RectF { x: hero_r.x + 16.0, y: hero_r.y + 37.0, w: (hero_r.w - 165.0).max(110.0), h: 16.0 },
        10.2,
        DWRITE_FONT_WEIGHT_NORMAL,
        rgba(165, 175, 188, 0.90),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;

    // Next / Selected Prayer Navigator (<  NEXT PRAYER  Name  HH:MM  >)
    let mut selected_idx = view.prayer_times.iter().position(|p| view.next_prayer_label.starts_with(p.name)).unwrap_or(0);
    let mut header_tag = "NEXT PRAYER";
    if let Some(custom_idx) = view.prayer_view_idx {
        if custom_idx < view.prayer_times.len() {
            if custom_idx != selected_idx {
                header_tag = "SCHEDULE";
            }
            selected_idx = custom_idx;
        }
    }
    let (p_name, p_time) = view
        .prayer_times
        .get(selected_idx)
        .map(|p| (p.name, p.formatted.as_str()))
        .unwrap_or(("Maghrib", "--:--"));

    if let Some(prev_r) = find_hit(layout, ControlId::BtnPrayerPrev) {
        draw_text_nowrap(
            dc,
            dwrite,
            "‹",
            prev_r,
            15.0,
            DWRITE_FONT_WEIGHT_BOLD,
            if view.hovered == Some(ControlId::BtnPrayerPrev) { rgba(255, 255, 255, 0.98) } else { rgba(165, 175, 188, 0.85) },
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
    }
    if let Some(next_r) = find_hit(layout, ControlId::BtnPrayerNext) {
        draw_text_nowrap(
            dc,
            dwrite,
            "›",
            next_r,
            15.0,
            DWRITE_FONT_WEIGHT_BOLD,
            if view.hovered == Some(ControlId::BtnPrayerNext) { rgba(255, 255, 255, 0.98) } else { rgba(165, 175, 188, 0.85) },
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
    }
    let info_box = RectF { x: hero_r.x + hero_r.w - 112.0, y: hero_r.y + 6.0, w: 80.0, h: 50.0 };
    draw_text_nowrap(dc, dwrite, header_tag, RectF { x: info_box.x, y: info_box.y, w: info_box.w, h: 13.0 }, 8.6, DWRITE_FONT_WEIGHT_SEMI_BOLD, hex_color(accent, 0.92), DWRITE_TEXT_ALIGNMENT_CENTER)?;
    draw_text_nowrap(dc, dwrite, p_name, RectF { x: info_box.x, y: info_box.y + 14.0, w: info_box.w, h: 19.0 }, 14.2, DWRITE_FONT_WEIGHT_BOLD, hex_color(accent, 0.98), DWRITE_TEXT_ALIGNMENT_CENTER)?;
    draw_text_nowrap(dc, dwrite, p_time, RectF { x: info_box.x, y: info_box.y + 34.0, w: info_box.w, h: 14.0 }, 10.8, DWRITE_FONT_WEIGHT_SEMI_BOLD, rgba(244, 244, 250, 0.96), DWRITE_TEXT_ALIGNMENT_CENTER)?;

    // 2. Settings Card (Enable Prayer Notifications | Auto Break | Notify before | Time Offset)
    let card_y = area.y + 68.0;
    let settings_card = RectF { x: area.x, y: card_y, w: area.w, h: 112.0 };
    draw_rounded_card(dc, settings_card, 12.0, rgba(34, 34, 38, 0.92), rgba(255, 255, 255, 0.06), 1.0)?;

    draw_text_nowrap(dc, dwrite, "Enable Prayer Notifications", RectF { x: area.x + 14.0, y: card_y + 9.0, w: area.w - 80.0, h: 20.0 }, 11.2, DWRITE_FONT_WEIGHT_SEMI_BOLD, rgba(240, 240, 248, 0.96), DWRITE_TEXT_ALIGNMENT_LEADING)?;
    draw_switch_pill(dc, RectF { x: area.x + area.w - 46.0, y: card_y + 10.0, w: 32.0, h: 18.0 }, view.config.prayer_enabled, accent)?;

    draw_text_nowrap(dc, dwrite, "Auto Break (Screen Block)", RectF { x: area.x + 14.0, y: card_y + 35.0, w: area.w - 80.0, h: 20.0 }, 11.2, DWRITE_FONT_WEIGHT_SEMI_BOLD, rgba(240, 240, 248, 0.96), DWRITE_TEXT_ALIGNMENT_LEADING)?;
    draw_switch_pill(dc, RectF { x: area.x + area.w - 46.0, y: card_y + 36.0, w: 32.0, h: 18.0 }, view.config.prayer_break_enabled, accent)?;

    draw_text_nowrap(dc, dwrite, "Notify before (mins)", RectF { x: area.x + 14.0, y: card_y + 60.0, w: area.w - 130.0, h: 20.0 }, 11.0, DWRITE_FONT_WEIGHT_NORMAL, rgba(215, 215, 226, 0.92), DWRITE_TEXT_ALIGNMENT_LEADING)?;
    if let Some(dr) = find_hit(layout, ControlId::BtnPrayerAdvanceDown) {
        let fill = if view.hovered == Some(ControlId::BtnPrayerAdvanceDown) { rgba(64, 64, 74, 0.95) } else { rgba(48, 48, 56, 0.92) };
        draw_rounded_card(dc, dr, 5.0, fill, rgba(255, 255, 255, 0.10), 1.0)?;
        draw_text_nowrap(dc, dwrite, "−", dr, 12.0, DWRITE_FONT_WEIGHT_BOLD, rgba(240, 240, 248, 0.95), DWRITE_TEXT_ALIGNMENT_CENTER)?;
    }
    let adv_pill = RectF { x: area.x + area.w - 78.0, y: card_y + 59.0, w: 38.0, h: 22.0 };
    draw_rounded_card(dc, adv_pill, 5.0, rgba(22, 22, 26, 0.92), rgba(255, 255, 255, 0.12), 1.0)?;
    draw_text_nowrap(dc, dwrite, &view.config.prayer_advance_mins.to_string(), adv_pill, 11.0, DWRITE_FONT_WEIGHT_BOLD, rgba(248, 248, 252, 0.96), DWRITE_TEXT_ALIGNMENT_CENTER)?;
    if let Some(ur) = find_hit(layout, ControlId::BtnPrayerAdvanceUp) {
        let fill = if view.hovered == Some(ControlId::BtnPrayerAdvanceUp) { rgba(64, 64, 74, 0.95) } else { rgba(48, 48, 56, 0.92) };
        draw_rounded_card(dc, ur, 5.0, fill, rgba(255, 255, 255, 0.10), 1.0)?;
        draw_text_nowrap(dc, dwrite, "+", ur, 12.0, DWRITE_FONT_WEIGHT_BOLD, rgba(240, 240, 248, 0.95), DWRITE_TEXT_ALIGNMENT_CENTER)?;
    }

    draw_text_nowrap(dc, dwrite, "Schedule Offset / Ihtiyat (mins)", RectF { x: area.x + 14.0, y: card_y + 86.0, w: area.w - 130.0, h: 20.0 }, 11.0, DWRITE_FONT_WEIGHT_NORMAL, rgba(215, 215, 226, 0.92), DWRITE_TEXT_ALIGNMENT_LEADING)?;
    if let Some(dr) = find_hit(layout, ControlId::BtnPrayerOffsetDown) {
        let fill = if view.hovered == Some(ControlId::BtnPrayerOffsetDown) { rgba(64, 64, 74, 0.95) } else { rgba(48, 48, 56, 0.92) };
        draw_rounded_card(dc, dr, 5.0, fill, rgba(255, 255, 255, 0.10), 1.0)?;
        draw_text_nowrap(dc, dwrite, "−", dr, 12.0, DWRITE_FONT_WEIGHT_BOLD, rgba(240, 240, 248, 0.95), DWRITE_TEXT_ALIGNMENT_CENTER)?;
    }
    let off_pill = RectF { x: area.x + area.w - 78.0, y: card_y + 85.0, w: 38.0, h: 22.0 };
    draw_rounded_card(dc, off_pill, 5.0, rgba(22, 22, 26, 0.92), rgba(255, 255, 255, 0.12), 1.0)?;
    let off_txt = if view.config.prayer_offset_mins == 0 {
        "0m".to_string()
    } else {
        format!("{:+}m", view.config.prayer_offset_mins)
    };
    draw_text_nowrap(dc, dwrite, &off_txt, off_pill, 10.6, DWRITE_FONT_WEIGHT_BOLD, rgba(248, 248, 252, 0.96), DWRITE_TEXT_ALIGNMENT_CENTER)?;
    if let Some(ur) = find_hit(layout, ControlId::BtnPrayerOffsetUp) {
        let fill = if view.hovered == Some(ControlId::BtnPrayerOffsetUp) { rgba(64, 64, 74, 0.95) } else { rgba(48, 48, 56, 0.92) };
        draw_rounded_card(dc, ur, 5.0, fill, rgba(255, 255, 255, 0.10), 1.0)?;
        draw_text_nowrap(dc, dwrite, "+", ur, 12.0, DWRITE_FONT_WEIGHT_BOLD, rgba(240, 240, 248, 0.95), DWRITE_TEXT_ALIGNMENT_CENTER)?;
    }

    // 3. Location Settings & Daily Schedule strip if vertical space allows
    let loc_y = card_y + 118.0;
    let avail_bot = (area.y + area.h - loc_y).max(0.0);
    if avail_bot >= 36.0 {
        let loc_h = avail_bot.min(72.0);
        let loc_card = RectF { x: area.x, y: loc_y, w: area.w, h: loc_h };
        draw_rounded_card(dc, loc_card, 12.0, rgba(34, 34, 38, 0.92), rgba(255, 255, 255, 0.06), 1.0)?;
        draw_text_nowrap(
            dc,
            dwrite,
            &format!(
                "Location  •  Lat {:.4}, Lng {:.4} (UTC{:+})",
                view.config.prayer_lat, view.config.prayer_lng, view.config.prayer_tz
            ),
            RectF { x: loc_card.x + 14.0, y: loc_card.y + 8.0, w: (loc_card.w - 140.0).max(80.0), h: 16.0 },
            10.2,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            rgba(182, 188, 200, 0.90),
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        draw_subtle_button(
            dc,
            dwrite,
            find_hit(layout, ControlId::BtnPrayerLocationCycle),
            "Change City ›",
            view.hovered == Some(ControlId::BtnPrayerLocationCycle),
        )?;
        if loc_h >= 60.0 && !view.prayer_times.is_empty() {
            let cnt = view.prayer_times.len().min(6);
            let sw = (loc_card.w - 28.0 - 5.0 * (cnt as f32 - 1.0)) / cnt as f32;
            for (idx, p) in view.prayer_times.iter().take(6).enumerate() {
                let chip = RectF {
                    x: loc_card.x + 14.0 + (sw + 5.0) * idx as f32,
                    y: loc_card.y + 29.0,
                    w: sw,
                    h: 26.0,
                };
                let active = idx == selected_idx;
                draw_rounded_card(
                    dc,
                    chip,
                    6.0,
                    if active { hex_color(accent, 0.18) } else { rgba(24, 24, 28, 0.85) },
                    if active { hex_color(accent, 0.65) } else { rgba(255, 255, 255, 0.06) },
                    1.0,
                )?;
                draw_text_nowrap(
                    dc,
                    dwrite,
                    &format!("{} {}", p.name, p.formatted),
                    chip,
                    8.8,
                    if active { DWRITE_FONT_WEIGHT_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL },
                    if active { hex_color(accent, 0.98) } else { rgba(190, 190, 202, 0.90) },
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                )?;
            }
        }
    }

    Ok(())
}
