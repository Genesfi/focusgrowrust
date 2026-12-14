use anyhow::Result;
use focusgrow_core::{FocusTimer, SessionPhase};
use focusgrow_gfx::dcomp::{hex_color, rgba};
use focusgrow_gfx::{draw_vinyl_disc, D2DCanvas};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1Factory1, D2D1_ELLIPSE, D2D1_INTERPOLATION_MODE_LINEAR,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
};

use super::ambient_mixer::draw_ambient_mixer_modal;
use super::d2d_hooks::render_timer_media_hook_d2d;
use super::guard_panel::draw_right_guard_card;
use super::icons::{
    draw_rotated_pill_fx, draw_rotated_vector_icon, draw_vector_button, draw_vector_icon,
    draw_vector_pill, draw_vector_pill_fx, VectorIcon,
};
use super::layout::find_hit;
use super::modals::{draw_goal_modal, draw_prayer_modal};
use super::pip::draw_music_ticker_pill;
use super::primitives::{
    contrast_fg, draw_accent_stepper_row, draw_cover_bitmap_circle, draw_cover_bitmap_rounded,
    draw_icon_circle_button, draw_neutral_segment_button, draw_progress_arc, draw_rounded_card, draw_text_nowrap,
    draw_text_shadow, draw_text_shadow_nowrap, format_completed_value,
    format_timer_subtitle, measure_text_width, pt,
};
use super::settings::{draw_settings_modal, SettingsMediaHook};
use super::share::{draw_share_modal, ShareIconTarget};
use super::stats::draw_stats_modal;
use super::timer_visuals::{draw_backdrop_media, draw_focus_ring};
use super::types::{
    ControlId, DayPeriod, NumericEditField, RectF, RenderView, SettingsTab, UiLayout,
};

pub(super) fn render_dashboard_ui(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    dwrite: &IDWriteFactory,
    layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    let card = layout.card_rect;
    draw_rounded_card(dc, card, layout.card_radius, rgba(24, 24, 24, 0.99), rgba(255, 255, 255, 0.08), 1.0)?;

    // Titlebar real app icon + FocusGrow title
    if let Some(logo) = view.app_icon_logo {
        let icon_r = RectF { x: card.x + 14.0, y: card.y + 9.0, w: 18.0, h: 18.0 };
        unsafe {
            dc.DrawBitmap(logo, Some(&icon_r.to_d2d()), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None);
        }
    } else {
        let dot_brush = unsafe { dc.CreateSolidColorBrush(&hex_color(view.effective_accent, 0.95), None) }?;
        unsafe {
            dc.FillEllipse(&D2D1_ELLIPSE { point: pt(card.x + 22.0, card.y + 18.0), radiusX: 5.5, radiusY: 5.5 }, &dot_brush);
        }
    }
    draw_text_nowrap(
        dc,
        dwrite,
        "FocusGrow",
        RectF { x: card.x + 38.0, y: card.y + 7.0, w: 120.0, h: 22.0 },
        13.0,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        rgba(244, 244, 248, 0.96),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;

    draw_vector_pill(dc, find_hit(layout, ControlId::BtnMinimize), VectorIcon::Minimize, view.hovered == Some(ControlId::BtnMinimize), false, view.effective_accent)?;
    draw_vector_pill(dc, find_hit(layout, ControlId::BtnMaximizeRestore), VectorIcon::Maximize, view.hovered == Some(ControlId::BtnMaximizeRestore), false, view.effective_accent)?;
    draw_vector_pill(dc, find_hit(layout, ControlId::BtnClose), VectorIcon::Close, view.hovered == Some(ControlId::BtnClose), false, "#EF4444")?;

    // Left Card
    if let Some(left) = layout.left_card_rect {
        draw_rounded_card(dc, left, 12.0, rgba(36, 36, 38, 0.96), rgba(255, 255, 255, 0.08), 1.0)?;
        let mut canvas = D2DCanvas::new(dc, factory, dwrite, left.x + left.w, left.y + left.h);
        draw_backdrop_media(
            &mut canvas,
            &|h| render_timer_media_hook_d2d(dc, factory, view, h),
            left,
            12.0,
            layout,
            view,
            false,
        )?;
        draw_left_focus_card(dc, factory, dwrite, left, layout, view)?;
    }

    // Right Top & Bottom Cards
    if let Some(left) = layout.left_card_rect {
        let rx = left.x + left.w + 14.0;
        let rw = (card.x + card.w - 16.0 - rx).max(320.0);
        let top_card = RectF { x: rx, y: left.y, w: rw, h: 228.0 };
        draw_rounded_card(dc, top_card, 12.0, rgba(36, 36, 38, 0.96), rgba(255, 255, 255, 0.08), 1.0)?;
        draw_daily_progress_card(dc, factory, dwrite, top_card, layout, view)?;

        let bot_y = top_card.y + top_card.h + 14.0;
        let bot_card = RectF {
            x: rx,
            y: bot_y,
            w: rw,
            h: (left.y + left.h - bot_y).max(210.0),
        };
        draw_rounded_card(dc, bot_card, 12.0, rgba(36, 36, 38, 0.96), rgba(255, 255, 255, 0.08), 1.0)?;
        let mut canvas = D2DCanvas::new(dc, factory, dwrite, layout.card_rect.w, layout.card_rect.h);
        draw_right_guard_card(&mut canvas, bot_card, layout, view, &|idx, icon_r| {
            if let Some(bmp) = view.running_apps.get(idx).and_then(|a| a.icon) {
                unsafe {
                    dc.DrawBitmap(
                        bmp,
                        Some(&icon_r.to_d2d()),
                        1.0,
                        D2D1_INTERPOLATION_MODE_LINEAR,
                        None,
                        None,
                    );
                }
                Ok(true)
            } else {
                Ok(false)
            }
        })?;
    }

    // Optional Settings & Preferences, Soundscape Mixer, Edit Goal, or Focus Statistics modal
    if let (Some(tab), Some(mr)) = (view.settings_tab, layout.modal_rect) {
        let mut canvas = D2DCanvas::new(dc, factory, dwrite, layout.card_rect.w, layout.card_rect.h);
        draw_settings_modal(
            &mut canvas,
            &|hook| match hook {
                SettingsMediaHook::GifThumb { rect, circle, opacity } => {
                    if let Some(anim) = view.gif_anim {
                        if let Some(frame) = anim.frames.get(view.gif_frame_index % anim.frames.len().max(1)) {
                            if circle {
                                draw_cover_bitmap_circle(
                                    dc,
                                    factory,
                                    &frame.bitmap,
                                    rect.x + rect.w * 0.5,
                                    rect.y + rect.h * 0.5,
                                    rect.w * 0.5,
                                    opacity,
                                )?;
                            } else {
                                draw_cover_bitmap_rounded(dc, factory, &frame.bitmap, rect, 8.0, opacity)?;
                            }
                        }
                    }
                    Ok(())
                }
                SettingsMediaHook::VinylDisc { cx, cy, radius } => draw_vinyl_disc(
                    dc,
                    cx,
                    cy,
                    radius,
                    view.in_card_vinyl_angle,
                    view.cover_bitmap,
                    view.config.show_vinyl_spindle,
                    view.effective_accent,
                ),
            },
            card,
            mr,
            layout,
            view,
            tab,
        )?;
    } else if view.show_ambient_mixer {
        if let Some(mr) = layout.modal_rect {
            let mut canvas = D2DCanvas::new(dc, factory, dwrite, layout.card_rect.w, layout.card_rect.h);
            draw_ambient_mixer_modal(&mut canvas, card, mr, layout, view)?;
        }
    } else if view.show_goal_modal {
        if let Some(mr) = layout.modal_rect {
            let mut canvas = D2DCanvas::new(dc, factory, dwrite, layout.card_rect.w, layout.card_rect.h);
            draw_goal_modal(&mut canvas, card, mr, layout, view)?;
        }
    } else if view.show_share_modal {
        if let Some(mr) = layout.modal_rect {
            let mut canvas = D2DCanvas::new(dc, factory, dwrite, layout.card_rect.w, layout.card_rect.h);
            draw_share_modal(
                &mut canvas,
                &|target, ico_r| {
                    let bmp = match target {
                        ShareIconTarget::Logo => view.app_icon_logo,
                        ShareIconTarget::App(exe) => {
                            let low = exe.to_ascii_lowercase();
                            if low == "focusgrow.exe" || low == "focusgrow-app.exe" {
                                view.app_icon_logo
                            } else {
                                view.app_icons_map.get(&low)
                            }
                        }
                    };
                    if let Some(b) = bmp {
                        unsafe {
                            dc.DrawBitmap(
                                b,
                                Some(&ico_r.to_d2d()),
                                1.0,
                                D2D1_INTERPOLATION_MODE_LINEAR,
                                None,
                                None,
                            );
                        }
                        Ok(true)
                    } else {
                        Ok(false)
                    }
                },
                card,
                mr,
                layout,
                view,
            )?;
        }
    } else if view.show_stats_modal {
        if let Some(mr) = layout.modal_rect {
            let mut canvas = D2DCanvas::new(dc, factory, dwrite, layout.card_rect.w, layout.card_rect.h);
            draw_stats_modal(
                &mut canvas,
                &|exe, ico_r| {
                    let low = exe.to_ascii_lowercase();
                    let bmp = if low == "focusgrow.exe" || low == "focusgrow-app.exe" {
                        view.app_icon_logo
                    } else {
                        view.app_icons_map.get(&low)
                    };
                    if let Some(b) = bmp {
                        unsafe {
                            dc.DrawBitmap(
                                b,
                                Some(&ico_r.to_d2d()),
                                1.0,
                                D2D1_INTERPOLATION_MODE_LINEAR,
                                None,
                                None,
                            );
                        }
                        Ok(true)
                    } else {
                        Ok(false)
                    }
                },
                card,
                mr,
                layout,
                view,
            )?;
        }
    } else if view.show_prayer_modal {
        if let Some(mr) = layout.modal_rect {
            let mut canvas = D2DCanvas::new(dc, factory, dwrite, layout.card_rect.w, layout.card_rect.h);
            draw_prayer_modal(&mut canvas, card, mr, layout, view)?;
        }
    }

    Ok(())
}

fn draw_left_focus_card(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    dwrite: &IDWriteFactory,
    left: RectF,
    layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    let header = match view.timer.phase() {
        SessionPhase::Idle => "Get ready to focus".to_string(),
        SessionPhase::Focusing => view.timer.period_header_label(),
        SessionPhase::Resting => {
            if view.config.is_health_mode {
                "Posture Break".to_string()
            } else {
                "Mandatory Break".to_string()
            }
        }
    };
    draw_text_shadow_nowrap(
        dc,
        dwrite,
        &header,
        RectF { x: left.x + 16.0, y: left.y + 13.0, w: left.w - 56.0, h: 24.0 },
        16.5,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        rgba(248, 248, 252, 0.98),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;

    draw_vector_pill(
        dc,
        find_hit(layout, ControlId::BtnTogglePip),
        VectorIcon::PopOut,
        view.hovered == Some(ControlId::BtnTogglePip),
        false,
        view.effective_accent,
    )?;

    if view.timer.phase() == SessionPhase::Idle {
        let lx = left.x + 16.0;
        let lw = left.w - 32.0;
        let mode_track = RectF { x: lx, y: left.y + 48.0, w: lw, h: 34.0 };
        draw_rounded_card(dc, mode_track, 9.0, rgba(22, 22, 25, 0.88), rgba(255, 255, 255, 0.08), 1.0)?;

        draw_neutral_segment_button(
            dc,
            Some(factory),
            dwrite,
            find_hit(layout, ControlId::BtnModeFocus),
            "Productive Focus",
            Some(VectorIcon::Target),
            !view.config.is_health_mode,
            view.hovered == Some(ControlId::BtnModeFocus),
        )?;
        draw_neutral_segment_button(
            dc,
            Some(factory),
            dwrite,
            find_hit(layout, ControlId::BtnModeHealth),
            "Posture Guard",
            Some(VectorIcon::Person),
            view.config.is_health_mode,
            view.hovered == Some(ControlId::BtnModeHealth),
        )?;

        let sub = if view.config.is_health_mode {
            "Periodic posture, eye & hydration reminders keep your body energized while working."
        } else {
            "We'll block unallowed applications during each session. For longer sessions, we'll enforce short breaks so you can recharge."
        };
        draw_text_shadow(
            dc,
            dwrite,
            sub,
            RectF { x: lx, y: mode_track.y + 38.0, w: lw, h: 42.0 },
            10.8,
            DWRITE_FONT_WEIGHT_NORMAL,
            rgba(218, 218, 226, 0.92),
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;

        let ticker_reserve = if let Some(track) = view.track {
            let pill = RectF { x: lx, y: mode_track.y + 84.0, w: lw, h: 28.0 };
            let mut canvas = D2DCanvas::new(dc, factory, dwrite, pill.x + pill.w, pill.y + pill.h);
            draw_music_ticker_pill(&mut canvas, pill, layout, view, track)?;
            36.0
        } else {
            0.0
        };

        // Big inset stepper box matching main_dashboard.png ("360 mins focus")
        let step_y = mode_track.y + 84.0 + ticker_reserve;
        let step_h = if view.track.is_some() && left.h < 515.0 { 78.0 } else { 88.0 };
        let step_box = RectF { x: lx, y: step_y, w: lw, h: step_h };
        draw_rounded_card(dc, step_box, 10.0, rgba(30, 30, 34, 0.84), rgba(255, 255, 255, 0.10), 1.0)?;

        let editing_total = view.active_num_edit.filter(|(f, _)| *f == NumericEditField::TotalMins);
        let total_text = if let Some((_, buf)) = editing_total {
            buf.to_string()
        } else {
            view.config.total_focus_minutes.to_string()
        };
        if let Some(in_r) = find_hit(layout, ControlId::InputTotalMins) {
            if editing_total.is_some() {
                draw_rounded_card(
                    dc,
                    in_r,
                    8.0,
                    rgba(10, 12, 16, 0.55),
                    hex_color(view.effective_accent, 0.85),
                    1.3,
                )?;
            } else if view.hovered == Some(ControlId::InputTotalMins) {
                draw_rounded_card(
                    dc,
                    in_r,
                    8.0,
                    rgba(255, 255, 255, 0.06),
                    rgba(255, 255, 255, 0.16),
                    1.0,
                )?;
            }
            let font_sz = if total_text.len() >= 4 { 38.0 } else if step_h < 82.0 { 42.0 } else { 46.0 };
            let shown = if editing_total.is_some() {
                format!("{total_text}|")
            } else {
                total_text
            };
            draw_text_nowrap(
                dc,
                dwrite,
                &shown,
                in_r,
                font_sz,
                DWRITE_FONT_WEIGHT_BOLD,
                rgba(255, 255, 255, 0.98),
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
            draw_text_nowrap(
                dc,
                dwrite,
                if view.config.is_health_mode { "mins guard" } else { "mins focus" },
                RectF {
                    x: in_r.x + in_r.w + 8.0,
                    y: in_r.y + in_r.h * 0.30,
                    w: (step_box.w - in_r.w - 78.0).max(56.0),
                    h: 26.0,
                },
                12.5,
                DWRITE_FONT_WEIGHT_MEDIUM,
                rgba(195, 195, 206, 0.88),
                DWRITE_TEXT_ALIGNMENT_LEADING,
            )?;
        }

        draw_vector_button(dc, find_hit(layout, ControlId::BtnTotalUp), VectorIcon::ChevronUp, view.hovered == Some(ControlId::BtnTotalUp))?;
        draw_vector_button(dc, find_hit(layout, ControlId::BtnTotalDown), VectorIcon::ChevronDown, view.hovered == Some(ControlId::BtnTotalDown))?;

        // Inline duration rows matching main_dashboard.png
        let row1_y = step_box.y + step_box.h + 10.0;
        let editing_period = view.active_num_edit.filter(|(f, _)| *f == NumericEditField::PeriodMins);
        let period_text = if let Some((_, buf)) = editing_period {
            format!("{buf}|")
        } else {
            view.config.focus_minutes.to_string()
        };
        draw_accent_stepper_row(
            dc,
            dwrite,
            lx,
            row1_y,
            lw,
            "Focus period length",
            &period_text,
            find_hit(layout, ControlId::BtnChunkDown),
            find_hit(layout, ControlId::InputPeriodMins),
            find_hit(layout, ControlId::BtnChunkUp),
            view.hovered,
            ControlId::BtnChunkDown,
            ControlId::InputPeriodMins,
            ControlId::BtnChunkUp,
            editing_period.is_some(),
            view.effective_accent,
        )?;

        let row2_y = row1_y + 40.0;
        let editing_break = view.active_num_edit.filter(|(f, _)| *f == NumericEditField::BreakMins);
        let break_text = if let Some((_, buf)) = editing_break {
            format!("{buf}|")
        } else {
            view.config.break_minutes.to_string()
        };
        draw_accent_stepper_row(
            dc,
            dwrite,
            lx,
            row2_y,
            lw,
            "Break duration",
            &break_text,
            find_hit(layout, ControlId::BtnBreakDown),
            find_hit(layout, ControlId::InputBreakMins),
            find_hit(layout, ControlId::BtnBreakUp),
            view.hovered,
            ControlId::BtnBreakDown,
            ControlId::InputBreakMins,
            ControlId::BtnBreakUp,
            editing_break.is_some(),
            view.effective_accent,
        )?;

        let break_cnt = view.timer.planned_break_count();
        let periods = view.timer.planned_periods();
        let summary_1 = if view.config.skip_breaks || break_cnt == 0 {
            format!("Continuous focus ({periods} periods, no breaks)")
        } else {
            format!(
                "You'll have {break_cnt} breaks ({} mins each) across {periods} focus periods ({} mins each)",
                view.config.break_minutes, view.config.focus_minutes
            )
        };
        let total_str = FocusTimer::formatted_total_duration(view.timer.total_remaining_sec());

        let sum_y = row2_y + 41.0;
        draw_text_shadow(
            dc,
            dwrite,
            &summary_1,
            RectF { x: lx + 4.0, y: sum_y, w: lw - 8.0, h: 30.0 },
            10.5,
            DWRITE_FONT_WEIGHT_NORMAL,
            rgba(208, 208, 218, 0.90),
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
        // Measured centered pill: adaptive icon & colors based on finish time of day (Morning/Afternoon/Night)
        let end_y = sum_y + 33.0;
        let pre_str = "Ends at ";
        let mid_str = view.ends_at_text;
        let post_str = format!(" • {total_str} total");
        let w_pre = measure_text_width(dwrite, pre_str, 10.6, DWRITE_FONT_WEIGHT_NORMAL);
        let w_mid = measure_text_width(dwrite, mid_str, 10.6, DWRITE_FONT_WEIGHT_BOLD);
        let w_post = measure_text_width(dwrite, &post_str, 10.6, DWRITE_FONT_WEIGHT_NORMAL);
        let icon_w = 15.0;
        let total_content_w = icon_w + w_pre + w_mid + w_post;
        let pill_w = (total_content_w + 26.0).clamp(170.0, lw);
        let (icon, icon_col, pill_bg, pill_border, mid_col) = match view.ends_at_period {
            DayPeriod::Morning => (
                VectorIcon::Sunrise,
                rgba(249, 115, 22, 0.98), // Sunrise Warm Coral/Amber #f97316
                rgba(245, 158, 11, 0.12),
                rgba(245, 158, 11, 0.32),
                rgba(251, 191, 36, 0.98), // Golden Sunrise #fbbf24
            ),
            DayPeriod::Afternoon => (
                VectorIcon::Sun,
                rgba(234, 179, 8, 0.98), // Radiant Sun Gold #eab308
                rgba(234, 179, 8, 0.12),
                rgba(234, 179, 8, 0.32),
                rgba(250, 204, 21, 0.98), // Vivid Sunshine Yellow #facc15
            ),
            DayPeriod::Night => (
                VectorIcon::Moon,
                rgba(192, 132, 252, 0.98), // Lavender/purple #c084fc
                rgba(168, 85, 247, 0.14),
                rgba(168, 85, 247, 0.35),
                rgba(216, 180, 254, 0.98), // Soft violet #d8b4fe
            ),
        };
        let pill_r = RectF { x: lx + (lw - pill_w) * 0.5, y: end_y - 1.0, w: pill_w, h: 22.0 };
        draw_rounded_card(dc, pill_r, 11.0, pill_bg, pill_border, 1.0)?;

        let mut cx_t = pill_r.x + (pill_r.w - total_content_w) * 0.5;
        draw_vector_icon(
            dc,
            Some(factory),
            RectF { x: cx_t - 1.0, y: pill_r.y + 4.5, w: 13.0, h: 13.0 },
            icon,
            icon_col,
        )?;
        cx_t += icon_w;
        draw_text_nowrap(
            dc,
            dwrite,
            pre_str,
            RectF { x: cx_t, y: pill_r.y, w: w_pre + 2.0, h: pill_r.h },
            10.6,
            DWRITE_FONT_WEIGHT_NORMAL,
            rgba(205, 205, 215, 0.90),
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        cx_t += w_pre;
        draw_text_nowrap(
            dc,
            dwrite,
            mid_str,
            RectF { x: cx_t, y: pill_r.y - 0.8, w: w_mid + 2.0, h: pill_r.h },
            10.6,
            DWRITE_FONT_WEIGHT_BOLD,
            mid_col,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        cx_t += w_mid;
        draw_text_nowrap(
            dc,
            dwrite,
            &post_str,
            RectF { x: cx_t, y: pill_r.y, w: w_post + 4.0, h: pill_r.h },
            10.6,
            DWRITE_FONT_WEIGHT_NORMAL,
            rgba(205, 205, 215, 0.90),
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;

        // Centered Skip breaks checkbox matching main_dashboard.png
        if let Some(chk_rect) = find_hit(layout, ControlId::BtnToggleSkipBreaks) {
            let box_r = RectF { x: chk_rect.x + 10.0, y: chk_rect.y + 3.0, w: 18.0, h: 18.0 };
            let box_fill = if view.config.skip_breaks {
                hex_color(view.effective_accent, 0.95)
            } else {
                rgba(46, 46, 52, 0.9)
            };
            draw_rounded_card(dc, box_r, 5.0, box_fill, rgba(255, 255, 255, 0.25), 1.0)?;
            if view.config.skip_breaks {
                draw_text_nowrap(
                    dc,
                    dwrite,
                    "✓",
                    box_r,
                    12.0,
                    DWRITE_FONT_WEIGHT_BOLD,
                    contrast_fg(view.effective_accent),
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                )?;
            }
            draw_text_nowrap(
                dc,
                dwrite,
                "Skip breaks",
                RectF { x: box_r.x + 26.0, y: chk_rect.y, w: chk_rect.w - 30.0, h: chk_rect.h },
                12.5,
                DWRITE_FONT_WEIGHT_MEDIUM,
                rgba(225, 225, 232, 0.92),
                DWRITE_TEXT_ALIGNMENT_LEADING,
            )?;
        }

        if let Some(cta) = find_hit(layout, ControlId::BtnPlayPause) {
            let hover_alpha = if view.hovered == Some(ControlId::BtnPlayPause) { 1.0 } else { 0.94 };
            draw_rounded_card(
                dc,
                cta,
                10.0,
                hex_color(view.effective_accent, hover_alpha),
                rgba(255, 255, 255, 0.14),
                1.0,
            )?;
            draw_text_nowrap(
                dc,
                dwrite,
                "▶   Start focus session",
                cta,
                13.5,
                DWRITE_FONT_WEIGHT_BOLD,
                contrast_fg(view.effective_accent),
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
        }
    } else {
        let mut canvas = D2DCanvas::new(dc, factory, dwrite, left.x + left.w, left.y + left.h);
        draw_focus_ring(
            &mut canvas,
            &|h| render_timer_media_hook_d2d(dc, factory, view, h),
            layout,
            view,
            false,
        )?;

        let play_icon = if view.timer.is_running() { VectorIcon::PauseBars } else { VectorIcon::PlayTri };
        draw_icon_circle_button(
            dc,
            factory,
            find_hit(layout, ControlId::BtnPlayPause),
            play_icon,
            hex_color(view.effective_accent, 0.96),
            rgba(0, 0, 0, 0.0),
            contrast_fg(view.effective_accent),
            view.hovered == Some(ControlId::BtnPlayPause),
        )?;
        draw_icon_circle_button(
            dc,
            factory,
            find_hit(layout, ControlId::BtnReset),
            VectorIcon::StopSquare,
            rgba(48, 48, 54, 0.94),
            rgba(255, 255, 255, 0.14),
            rgba(244, 244, 248, 0.95),
            view.hovered == Some(ControlId::BtnReset),
        )?;

        if let Some(pp_r) = find_hit(layout, ControlId::BtnPlayPause) {
            let sub_line = format_timer_subtitle(view);
            let sub_col = if view.hovered == Some(ControlId::BtnCycleTimerSubtitle) {
                hex_color(view.effective_accent, 0.98)
            } else {
                rgba(225, 225, 235, 0.90)
            };
            draw_text_shadow_nowrap(
                dc,
                dwrite,
                &sub_line,
                RectF {
                    x: left.x + 12.0,
                    y: pp_r.y + pp_r.h + 10.0,
                    w: left.w - 24.0,
                    h: 20.0,
                },
                11.5,
                DWRITE_FONT_WEIGHT_MEDIUM,
                sub_col,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
        }
        if let Some(track) = view.track {
            let pill = RectF {
                x: left.x + 12.0,
                y: left.y + left.h - 40.0,
                w: (left.w - 24.0).max(140.0),
                h: 28.0,
            };
            let mut canvas = D2DCanvas::new(dc, factory, dwrite, pill.x + pill.w, pill.y + pill.h);
            draw_music_ticker_pill(&mut canvas, pill, layout, view, track)?;
        }
    }

    Ok(())
}

fn draw_daily_progress_card(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    dwrite: &IDWriteFactory,
    top_card: RectF,
    layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    draw_text_nowrap(
        dc,
        dwrite,
        "Daily progress",
        RectF { x: top_card.x + 16.0, y: top_card.y + 13.0, w: 180.0, h: 22.0 },
        15.0,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        rgba(245, 245, 248, 0.96),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;

    let sound_active = view.show_ambient_mixer || (view.ambient_playing && !view.ambient_muted);
    draw_vector_pill_fx(dc, factory, find_hit(layout, ControlId::BtnTopToolbarSound), VectorIcon::Headphones, view.hovered == Some(ControlId::BtnTopToolbarSound), sound_active, view.effective_accent)?;
    draw_vector_pill_fx(dc, factory, find_hit(layout, ControlId::BtnTopToolbarMusic), VectorIcon::Smartphone, view.hovered == Some(ControlId::BtnTopToolbarMusic), view.settings_tab == Some(SettingsTab::MobileSync), "#10B981")?;
    draw_vector_pill_fx(dc, factory, find_hit(layout, ControlId::BtnTopToolbarPip), VectorIcon::PipPop, view.hovered == Some(ControlId::BtnTopToolbarPip), view.config.auto_pip_on_blur, "#38BDF8")?;
    if let Some(gear_r) = find_hit(layout, ControlId::BtnTopToolbarAppearance) {
        let gear_active = view.settings_tab == Some(SettingsTab::Appearance);
        let gear_hov = view.hovered == Some(ControlId::BtnTopToolbarAppearance);
        let gear_deg = if gear_active { 45.0 } else if gear_hov { 22.0 } else { 0.0 };
        draw_rotated_pill_fx(dc, factory, gear_r, VectorIcon::Gear, gear_hov, gear_active, view.effective_accent, gear_deg)?;
    }
    draw_vector_pill_fx(dc, factory, find_hit(layout, ControlId::BtnOpenStats), VectorIcon::BarChart, view.hovered == Some(ControlId::BtnOpenStats), view.show_stats_modal, view.effective_accent)?;
    draw_vector_pill_fx(dc, factory, find_hit(layout, ControlId::BtnEditGoal), VectorIcon::Pencil, view.hovered == Some(ControlId::BtnEditGoal), view.show_goal_modal, view.effective_accent)?;

    let cy = top_card.y + 84.0;
    let col_w = (top_card.w - 32.0) / 3.0;
    let left_x = top_card.x + 16.0;
    let mid_x = left_x + col_w;
    let right_x = mid_x + col_w;

    // Yesterday stat
    let (yest_val, yest_unit) = if view.yesterday_mins >= 60 {
        (format!("{:.1}", view.yesterday_mins as f32 / 60.0), "hours")
    } else {
        (view.yesterday_mins.to_string(), "minutes")
    };
    draw_text_nowrap(dc, dwrite, "Yesterday", RectF { x: left_x, y: cy - 28.0, w: col_w, h: 18.0 }, 11.5, DWRITE_FONT_WEIGHT_NORMAL, rgba(161, 161, 170, 0.9), DWRITE_TEXT_ALIGNMENT_CENTER)?;
    draw_text_nowrap(dc, dwrite, &yest_val, RectF { x: left_x, y: cy - 8.0, w: col_w, h: 32.0 }, 24.0, DWRITE_FONT_WEIGHT_BOLD, rgba(245, 245, 248, 0.96), DWRITE_TEXT_ALIGNMENT_CENTER)?;
    draw_text_nowrap(dc, dwrite, yest_unit, RectF { x: left_x, y: cy + 24.0, w: col_w, h: 16.0 }, 11.5, DWRITE_FONT_WEIGHT_NORMAL, rgba(161, 161, 170, 0.85), DWRITE_TEXT_ALIGNMENT_CENTER)?;

    // Center Daily Goal ring (clickable to open Edit Goal) + Dual-Layer Multi-Tier Lap System
    let goal_cx = mid_x + col_w * 0.5;
    let goal_r = 46.0f32;
    let goal_hover = view.hovered == Some(ControlId::BtnEditGoal);
    let goal_mins = view.config.daily_goal_minutes.max(1);
    let daily_ratio = view.daily_completed_mins as f32 / goal_mins as f32;

    const LAP_COLORS: [&str; 5] = [
        "#22C55E", // Lap 2 (1.0x..2.0x): Emerald Green
        "#EC4899", // Lap 3 (2.0x..3.0x): Neon Pink
        "#EAB308", // Lap 4 (3.0x..4.0x): Amber Gold
        "#EF4444", // Lap 5 (4.0x..5.0x): Crimson Flame
        "#38BDF8", // Lap 6+ (5.0x+): Electric Blue
    ];

    let (track_col, fill_col, goal_prog, mult_badge) = if daily_ratio < 1.0 {
        let base = if goal_hover { rgba(78, 78, 90, 0.92) } else { rgba(60, 60, 68, 0.85) };
        let fill = hex_color(view.effective_accent, 0.92);
        let prog = daily_ratio.max(view.timer.elapsed_fraction() * 0.15).clamp(0.03, 1.0);
        (base, fill, prog, None)
    } else {
        let full_laps = daily_ratio.floor() as usize;
        let lap_frac = daily_ratio - full_laps as f32;
        let tier_idx = (full_laps - 1) % LAP_COLORS.len();
        let active_hex = LAP_COLORS[tier_idx];
        let base_hex = if full_laps == 1 {
            view.effective_accent
        } else {
            LAP_COLORS[(full_laps - 2) % LAP_COLORS.len()]
        };
        let fill_ratio = if lap_frac < 0.005 { 1.0 } else { lap_frac.clamp(0.03, 1.0) };
        let badge_txt = if daily_ratio >= 10.0 {
            format!("{:.0}x", daily_ratio)
        } else {
            format!("{:.1}x", daily_ratio)
        };
        (
            hex_color(base_hex, if goal_hover { 0.82 } else { 0.62 }),
            hex_color(active_hex, 0.98),
            fill_ratio,
            Some((badge_txt, active_hex)),
        )
    };

    let track_brush = unsafe { dc.CreateSolidColorBrush(&track_col, None) }?;
    unsafe {
        dc.DrawEllipse(&D2D1_ELLIPSE { point: pt(goal_cx, cy), radiusX: goal_r, radiusY: goal_r }, &track_brush, 7.5, None);
    }
    draw_progress_arc(dc, factory, goal_cx, cy, goal_r, 7.5, goal_prog, fill_col)?;
    let (goal_num, goal_unit) = if goal_mins >= 60 {
        (format!("{}", goal_mins / 60), "hour".to_string())
    } else {
        (format!("{}", goal_mins), "mins".to_string())
    };
    draw_text_nowrap(dc, dwrite, "Daily goal", RectF { x: mid_x, y: cy - 26.0, w: col_w, h: 15.0 }, 10.5, DWRITE_FONT_WEIGHT_NORMAL, rgba(175, 175, 184, 0.9), DWRITE_TEXT_ALIGNMENT_CENTER)?;
    draw_text_nowrap(dc, dwrite, &goal_num, RectF { x: mid_x, y: cy - 9.0, w: col_w, h: 24.0 }, 20.0, DWRITE_FONT_WEIGHT_BOLD, rgba(245, 245, 248, 0.96), DWRITE_TEXT_ALIGNMENT_CENTER)?;
    draw_text_nowrap(dc, dwrite, &goal_unit, RectF { x: mid_x, y: cy + 14.0, w: col_w, h: 14.0 }, 10.5, DWRITE_FONT_WEIGHT_NORMAL, rgba(175, 175, 184, 0.9), DWRITE_TEXT_ALIGNMENT_CENTER)?;
    if let Some((badge_txt, badge_hex)) = mult_badge {
        let br = RectF { x: goal_cx - 18.0, y: cy + goal_r - 9.0, w: 36.0, h: 16.0 };
        draw_rounded_card(dc, br, 8.0, rgba(16, 17, 22, 0.96), hex_color(badge_hex, 0.92), 1.1)?;
        draw_text_nowrap(dc, dwrite, &badge_txt, br, 9.2, DWRITE_FONT_WEIGHT_BOLD, hex_color(badge_hex, 0.98), DWRITE_TEXT_ALIGNMENT_CENTER)?;
    }

    // Streak stat (+ emerald Shield badge when posture goal shielded)
    let is_shielded = view.stats.is_shielded_today();
    if is_shielded {
        let tw = measure_text_width(dwrite, "Streak", 11.5, DWRITE_FONT_WEIGHT_NORMAL);
        let sx = right_x + (col_w - (tw + 15.0)) * 0.5;
        draw_text_nowrap(dc, dwrite, "Streak", RectF { x: sx, y: cy - 28.0, w: tw + 2.0, h: 18.0 }, 11.5, DWRITE_FONT_WEIGHT_NORMAL, rgba(161, 161, 170, 0.9), DWRITE_TEXT_ALIGNMENT_LEADING)?;
        draw_vector_icon(dc, Some(factory), RectF { x: sx + tw + 3.0, y: cy - 25.0, w: 12.0, h: 12.0 }, VectorIcon::Shield, rgba(52, 211, 153, 0.96))?;
    } else {
        draw_text_nowrap(dc, dwrite, "Streak", RectF { x: right_x, y: cy - 28.0, w: col_w, h: 18.0 }, 11.5, DWRITE_FONT_WEIGHT_NORMAL, rgba(161, 161, 170, 0.9), DWRITE_TEXT_ALIGNMENT_CENTER)?;
    }
    draw_text_nowrap(dc, dwrite, &view.streak_days.to_string(), RectF { x: right_x, y: cy - 8.0, w: col_w, h: 32.0 }, 24.0, DWRITE_FONT_WEIGHT_BOLD, rgba(245, 245, 248, 0.96), DWRITE_TEXT_ALIGNMENT_CENTER)?;
    let (streak_sub, streak_sub_size, streak_sub_col) = if is_shielded {
        ("days (shielded)", 10.5, rgba(52, 211, 153, 0.92))
    } else if view.stats.focus_freeze_used_yesterday {
        ("days (frozen)", 10.5, rgba(56, 189, 248, 0.94))
    } else if view.stats.focus_freeze_ready {
        ("days (1 freeze)", 10.2, rgba(125, 211, 252, 0.92))
    } else {
        ("days", 11.5, rgba(161, 161, 170, 0.85))
    };
    draw_text_nowrap(
        dc,
        dwrite,
        streak_sub,
        RectF { x: right_x, y: cy + 24.0, w: col_w, h: 16.0 },
        streak_sub_size,
        DWRITE_FONT_WEIGHT_NORMAL,
        streak_sub_col,
        DWRITE_TEXT_ALIGNMENT_CENTER,
    )?;

    // Completed status line matching main_dashboard.png ("Completed: <accent>value</accent> ↻")
    let comp_pre = "Completed: ";
    let comp_val = format_completed_value(view.daily_completed_mins, &view.config.completed_time_format);
    let w_cp = measure_text_width(dwrite, comp_pre, 11.5, DWRITE_FONT_WEIGHT_NORMAL);
    let w_cv = measure_text_width(dwrite, &comp_val, 11.5, DWRITE_FONT_WEIGHT_BOLD);
    let icon_gap = 15.0;
    let comp_x = top_card.x + (top_card.w - (w_cp + w_cv + icon_gap)) * 0.5;
    let comp_hover = view.hovered == Some(ControlId::BtnToggleCompletedFormat);
    draw_text_nowrap(
        dc,
        dwrite,
        comp_pre,
        RectF { x: comp_x, y: top_card.y + 146.0, w: w_cp + 2.0, h: 18.0 },
        11.5,
        DWRITE_FONT_WEIGHT_NORMAL,
        if comp_hover { rgba(220, 220, 232, 0.98) } else { rgba(175, 175, 185, 0.9) },
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    draw_text_nowrap(
        dc,
        dwrite,
        &comp_val,
        RectF { x: comp_x + w_cp, y: top_card.y + 146.0, w: w_cv + 4.0, h: 18.0 },
        11.5,
        DWRITE_FONT_WEIGHT_BOLD,
        hex_color(view.effective_accent, 0.98),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    draw_rotated_vector_icon(
        dc,
        Some(factory),
        RectF { x: comp_x + w_cp + w_cv + 4.0, y: top_card.y + 149.0, w: 12.0, h: 12.0 },
        VectorIcon::Refresh,
        if comp_hover { hex_color(view.effective_accent, 0.98) } else { rgba(145, 145, 158, 0.85) },
        view.completed_spin_deg,
    )?;

    // Bottom Posture Habit green bar matching main_dashboard.png & SHIELD ACTIVE badge
    let habit_r = RectF {
        x: top_card.x + 16.0,
        y: top_card.y + top_card.h - 52.0,
        w: top_card.w - 32.0,
        h: 38.0,
    };
    draw_rounded_card(dc, habit_r, 9.0, rgba(16, 185, 129, 0.08), rgba(16, 185, 129, 0.25), 1.0)?;
    draw_vector_icon(
        dc,
        Some(factory),
        RectF { x: habit_r.x + 11.0, y: habit_r.y + 12.0, w: 14.0, h: 14.0 },
        VectorIcon::Person,
        rgba(52, 211, 153, 0.96),
    )?;
    let habit_title_x = habit_r.x + 30.0;
    let habit_title_w = measure_text_width(dwrite, "Posture Habit", 11.5, DWRITE_FONT_WEIGHT_SEMI_BOLD);
    draw_text_nowrap(
        dc,
        dwrite,
        "Posture Habit",
        RectF { x: habit_title_x, y: habit_r.y + 4.0, w: habit_title_w + 4.0, h: 16.0 },
        11.5,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        rgba(235, 248, 242, 0.96),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    if is_shielded {
        let shield_pill = RectF {
            x: habit_title_x + habit_title_w + 8.0,
            y: habit_r.y + 4.5,
            w: 78.0,
            h: 15.0,
        };
        draw_rounded_card(dc, shield_pill, 4.0, rgba(16, 185, 129, 0.16), rgba(16, 185, 129, 0.45), 1.0)?;
        draw_text_nowrap(
            dc,
            dwrite,
            "SHIELD ACTIVE",
            shield_pill,
            8.2,
            DWRITE_FONT_WEIGHT_BOLD,
            rgba(52, 211, 153, 0.98),
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
    }
    let stands_done = view.stats.health_completed_breaks_today;
    let stands_goal = view.stats.health_daily_goal_breaks.max(1);
    let habit_sub = if !view.next_prayer_label.is_empty() {
        format!("{stands_done} / {stands_goal} stands today  •  {}", view.next_prayer_label)
    } else {
        format!("{stands_done} / {stands_goal} stands today")
    };
    draw_text_nowrap(
        dc,
        dwrite,
        &habit_sub,
        RectF { x: habit_title_x, y: habit_r.y + 19.0, w: habit_r.w - 118.0, h: 14.0 },
        10.0,
        DWRITE_FONT_WEIGHT_NORMAL,
        rgba(156, 175, 168, 0.9),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    let badge_r = RectF { x: habit_r.x + habit_r.w - 82.0, y: habit_r.y + 8.0, w: 70.0, h: 22.0 };
    draw_rounded_card(dc, badge_r, 11.0, rgba(16, 185, 129, 0.16), rgba(16, 185, 129, 0.45), 1.0)?;
    draw_vector_icon(
        dc,
        Some(factory),
        RectF { x: badge_r.x + 8.0, y: badge_r.y + 5.0, w: 12.0, h: 12.0 },
        VectorIcon::Shield,
        rgba(52, 211, 153, 0.96),
    )?;
    draw_text_nowrap(
        dc,
        dwrite,
        &format!("{} days", view.stats.health_streak_days),
        RectF { x: badge_r.x + 21.0, y: badge_r.y, w: badge_r.w - 25.0, h: badge_r.h },
        10.2,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        rgba(52, 211, 153, 0.96),
        DWRITE_TEXT_ALIGNMENT_CENTER,
    )?;

    Ok(())
}
