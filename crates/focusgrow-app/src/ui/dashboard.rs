use anyhow::Result;
use focusgrow_core::{FocusTimer, SessionPhase};
use focusgrow_gfx::{
    CanvasBackend, Color, FontWeight, Point, StrokeStyle, TextAlign,
};

use super::ambient_mixer::draw_ambient_mixer_modal;
use super::canvas_icons::{
    draw_rotated_pill_fx, draw_rotated_vector_icon, draw_vector_button, draw_vector_icon,
    draw_vector_pill, draw_vector_pill_fx,
};
use super::canvas_primitives::{
    draw_accent_stepper_row, draw_icon_circle_button, draw_neutral_segment_button,
    draw_progress_arc, draw_rounded_card, draw_text_nowrap, draw_text_shadow,
    draw_text_shadow_nowrap, format_completed_value, format_timer_subtitle,
};
use super::guard_panel::draw_right_guard_card;
use super::icons::VectorIcon;
use super::layout::find_hit;
use super::modals::{draw_goal_modal, draw_prayer_modal};
use super::pip::draw_music_ticker_pill;
use super::settings::{draw_settings_modal, SettingsMediaHook};
use super::share::{draw_share_modal, ShareIconTarget};
use super::stats::draw_stats_modal;
use super::timer_visuals::{draw_backdrop_media, draw_focus_ring, TimerMediaHook};
use super::types::{
    ControlId, DayPeriod, NumericEditField, RectF, RenderView, SettingsTab, UiLayout,
};

pub(super) enum DashboardMediaHook<'a> {
    Timer(TimerMediaHook),
    TitleLogo(RectF),
    RunningAppIcon { idx: usize, rect: RectF },
    Settings(SettingsMediaHook),
    ShareIcon { target: ShareIconTarget<'a>, rect: RectF },
    StatsIcon { exe: &'a str, rect: RectF },
}

pub(super) fn render_dashboard_ui(
    c: &mut dyn CanvasBackend,
    media_hook: &dyn Fn(DashboardMediaHook<'_>) -> Result<bool>,
    layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    let card = layout.card_rect;
    draw_rounded_card(
        c,
        card,
        layout.card_radius,
        Color::rgba(24, 24, 24, 0.99),
        Color::rgba(255, 255, 255, 0.08),
        1.0,
    )?;

    // Titlebar real app icon + FocusGrow title
    let icon_r = RectF {
        x: card.x + 14.0,
        y: card.y + 9.0,
        w: 18.0,
        h: 18.0,
    };
    if !media_hook(DashboardMediaHook::TitleLogo(icon_r))? {
        c.fill_circle(
            Point::new(card.x + 22.0, card.y + 18.0),
            5.5,
            Color::from_hex(view.effective_accent, 0.95),
        )?;
    }
    draw_text_nowrap(
        c,
        "FocusGrow",
        RectF {
            x: card.x + 38.0,
            y: card.y + 7.0,
            w: 120.0,
            h: 22.0,
        },
        13.0,
        FontWeight::SemiBold,
        Color::rgba(244, 244, 248, 0.96),
        TextAlign::Leading,
    )?;

    draw_vector_pill(
        c,
        find_hit(layout, ControlId::BtnMinimize),
        VectorIcon::Minimize,
        view.hovered == Some(ControlId::BtnMinimize),
        false,
        view.effective_accent,
    )?;
    draw_vector_pill(
        c,
        find_hit(layout, ControlId::BtnMaximizeRestore),
        VectorIcon::Maximize,
        view.hovered == Some(ControlId::BtnMaximizeRestore),
        false,
        view.effective_accent,
    )?;
    draw_vector_pill(
        c,
        find_hit(layout, ControlId::BtnClose),
        VectorIcon::Close,
        view.hovered == Some(ControlId::BtnClose),
        false,
        "#EF4444",
    )?;

    // Left Card
    if let Some(left) = layout.left_card_rect {
        draw_rounded_card(
            c,
            left,
            12.0,
            Color::rgba(36, 36, 38, 0.96),
            Color::rgba(255, 255, 255, 0.08),
            1.0,
        )?;
        draw_backdrop_media(
            c,
            &|h| {
                let _ = media_hook(DashboardMediaHook::Timer(h))?;
                Ok(())
            },
            left,
            12.0,
            layout,
            view,
            false,
        )?;
        draw_left_focus_card(c, media_hook, left, layout, view)?;
    }

    // Right Top & Bottom Cards
    if let Some(left) = layout.left_card_rect {
        let rx = left.x + left.w + 14.0;
        let rw = (card.x + card.w - 16.0 - rx).max(320.0);
        let top_card = RectF {
            x: rx,
            y: left.y,
            w: rw,
            h: 228.0,
        };
        draw_rounded_card(
            c,
            top_card,
            12.0,
            Color::rgba(36, 36, 38, 0.96),
            Color::rgba(255, 255, 255, 0.08),
            1.0,
        )?;
        draw_daily_progress_card(c, top_card, layout, view)?;

        let bot_y = top_card.y + top_card.h + 14.0;
        let bot_card = RectF {
            x: rx,
            y: bot_y,
            w: rw,
            h: (left.y + left.h - bot_y).max(210.0),
        };
        draw_rounded_card(
            c,
            bot_card,
            12.0,
            Color::rgba(36, 36, 38, 0.96),
            Color::rgba(255, 255, 255, 0.08),
            1.0,
        )?;
        draw_right_guard_card(c, bot_card, layout, view, &|idx, icon_r| {
            media_hook(DashboardMediaHook::RunningAppIcon { idx, rect: icon_r })
        })?;
    }

    // Optional Settings & Preferences, Soundscape Mixer, Edit Goal, or Focus Statistics modal
    if let (Some(tab), Some(mr)) = (view.settings_tab, layout.modal_rect) {
        draw_settings_modal(
            c,
            &|hook| {
                let _ = media_hook(DashboardMediaHook::Settings(hook))?;
                Ok(())
            },
            card,
            mr,
            layout,
            view,
            tab,
        )?;
    } else if view.show_ambient_mixer {
        if let Some(mr) = layout.modal_rect {
            draw_ambient_mixer_modal(c, card, mr, layout, view)?;
        }
    } else if view.show_goal_modal {
        if let Some(mr) = layout.modal_rect {
            draw_goal_modal(c, card, mr, layout, view)?;
        }
    } else if view.show_share_modal {
        if let Some(mr) = layout.modal_rect {
            draw_share_modal(
                c,
                &|target, ico_r| media_hook(DashboardMediaHook::ShareIcon { target, rect: ico_r }),
                card,
                mr,
                layout,
                view,
            )?;
        }
    } else if view.show_stats_modal {
        if let Some(mr) = layout.modal_rect {
            draw_stats_modal(
                c,
                &|exe, ico_r| media_hook(DashboardMediaHook::StatsIcon { exe, rect: ico_r }),
                card,
                mr,
                layout,
                view,
            )?;
        }
    } else if view.show_prayer_modal {
        if let Some(mr) = layout.modal_rect {
            draw_prayer_modal(c, card, mr, layout, view)?;
        }
    }

    Ok(())
}

fn draw_left_focus_card(
    c: &mut dyn CanvasBackend,
    media_hook: &dyn Fn(DashboardMediaHook<'_>) -> Result<bool>,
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
        c,
        &header,
        RectF {
            x: left.x + 16.0,
            y: left.y + 13.0,
            w: left.w - 56.0,
            h: 24.0,
        },
        16.5,
        FontWeight::SemiBold,
        Color::rgba(248, 248, 252, 0.98),
        TextAlign::Leading,
    )?;

    draw_vector_pill(
        c,
        find_hit(layout, ControlId::BtnTogglePip),
        VectorIcon::PopOut,
        view.hovered == Some(ControlId::BtnTogglePip),
        false,
        view.effective_accent,
    )?;

    if view.timer.phase() == SessionPhase::Idle {
        let lx = left.x + 16.0;
        let lw = left.w - 32.0;
        let mode_track = RectF {
            x: lx,
            y: left.y + 48.0,
            w: lw,
            h: 34.0,
        };
        draw_rounded_card(
            c,
            mode_track,
            9.0,
            Color::rgba(22, 22, 25, 0.88),
            Color::rgba(255, 255, 255, 0.08),
            1.0,
        )?;

        draw_neutral_segment_button(
            c,
            find_hit(layout, ControlId::BtnModeFocus),
            "Productive Focus",
            Some(VectorIcon::Target),
            !view.config.is_health_mode,
            view.hovered == Some(ControlId::BtnModeFocus),
        )?;
        draw_neutral_segment_button(
            c,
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
            c,
            sub,
            RectF {
                x: lx,
                y: mode_track.y + 38.0,
                w: lw,
                h: 42.0,
            },
            10.8,
            FontWeight::Normal,
            Color::rgba(218, 218, 226, 0.92),
            TextAlign::Leading,
        )?;

        let ticker_reserve = if let Some(track) = view.track {
            let pill = RectF {
                x: lx,
                y: mode_track.y + 84.0,
                w: lw,
                h: 28.0,
            };
            draw_music_ticker_pill(c, pill, layout, view, track)?;
            36.0
        } else {
            0.0
        };

        // Big inset stepper box matching main_dashboard.png ("360 mins focus")
        let step_y = mode_track.y + 84.0 + ticker_reserve;
        let step_h = if view.track.is_some() && left.h < 515.0 {
            78.0
        } else {
            88.0
        };
        let step_box = RectF {
            x: lx,
            y: step_y,
            w: lw,
            h: step_h,
        };
        draw_rounded_card(
            c,
            step_box,
            10.0,
            Color::rgba(30, 30, 34, 0.84),
            Color::rgba(255, 255, 255, 0.10),
            1.0,
        )?;

        let editing_total = view
            .active_num_edit
            .filter(|(f, _)| *f == NumericEditField::TotalMins);
        let total_text = if let Some((_, buf)) = editing_total {
            buf.to_string()
        } else {
            view.config.total_focus_minutes.to_string()
        };
        if let Some(in_r) = find_hit(layout, ControlId::InputTotalMins) {
            if editing_total.is_some() {
                draw_rounded_card(
                    c,
                    in_r,
                    8.0,
                    Color::rgba(10, 12, 16, 0.55),
                    Color::from_hex(view.effective_accent, 0.85),
                    1.3,
                )?;
            } else if view.hovered == Some(ControlId::InputTotalMins) {
                draw_rounded_card(
                    c,
                    in_r,
                    8.0,
                    Color::rgba(255, 255, 255, 0.06),
                    Color::rgba(255, 255, 255, 0.16),
                    1.0,
                )?;
            }
            let font_sz = if total_text.len() >= 4 {
                38.0
            } else if step_h < 82.0 {
                42.0
            } else {
                46.0
            };
            let shown = if editing_total.is_some() {
                format!("{total_text}|")
            } else {
                total_text
            };
            draw_text_nowrap(
                c,
                &shown,
                in_r,
                font_sz,
                FontWeight::Bold,
                Color::rgba(255, 255, 255, 0.98),
                TextAlign::Center,
            )?;
            draw_text_nowrap(
                c,
                if view.config.is_health_mode {
                    "mins guard"
                } else {
                    "mins focus"
                },
                RectF {
                    x: in_r.x + in_r.w + 8.0,
                    y: in_r.y + in_r.h * 0.30,
                    w: (step_box.w - in_r.w - 78.0).max(56.0),
                    h: 26.0,
                },
                12.5,
                FontWeight::Medium,
                Color::rgba(195, 195, 206, 0.88),
                TextAlign::Leading,
            )?;
        }

        draw_vector_button(
            c,
            find_hit(layout, ControlId::BtnTotalUp),
            VectorIcon::ChevronUp,
            view.hovered == Some(ControlId::BtnTotalUp),
        )?;
        draw_vector_button(
            c,
            find_hit(layout, ControlId::BtnTotalDown),
            VectorIcon::ChevronDown,
            view.hovered == Some(ControlId::BtnTotalDown),
        )?;

        // Inline duration rows matching main_dashboard.png
        let row1_y = step_box.y + step_box.h + 10.0;
        let editing_period = view
            .active_num_edit
            .filter(|(f, _)| *f == NumericEditField::PeriodMins);
        let period_text = if let Some((_, buf)) = editing_period {
            format!("{buf}|")
        } else {
            view.config.focus_minutes.to_string()
        };
        draw_accent_stepper_row(
            c,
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
        let editing_break = view
            .active_num_edit
            .filter(|(f, _)| *f == NumericEditField::BreakMins);
        let break_text = if let Some((_, buf)) = editing_break {
            format!("{buf}|")
        } else {
            view.config.break_minutes.to_string()
        };
        draw_accent_stepper_row(
            c,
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
            c,
            &summary_1,
            RectF {
                x: lx + 4.0,
                y: sum_y,
                w: lw - 8.0,
                h: 30.0,
            },
            10.5,
            FontWeight::Normal,
            Color::rgba(208, 208, 218, 0.90),
            TextAlign::Center,
        )?;
        // Measured centered pill: adaptive icon & colors based on finish time of day (Morning/Afternoon/Night)
        let end_y = sum_y + 33.0;
        let pre_str = "Ends at ";
        let mid_str = view.ends_at_text;
        let post_str = format!(" • {total_str} total");
        let w_pre = c.measure_text(pre_str, 10.6, FontWeight::Normal);
        let w_mid = c.measure_text(mid_str, 10.6, FontWeight::Bold);
        let w_post = c.measure_text(&post_str, 10.6, FontWeight::Normal);
        let icon_w = 15.0;
        let total_content_w = icon_w + w_pre + w_mid + w_post;
        let pill_w = (total_content_w + 26.0).clamp(170.0, lw);
        let (icon, icon_col, pill_bg, pill_border, mid_col) = match view.ends_at_period {
            DayPeriod::Morning => (
                VectorIcon::Sunrise,
                Color::rgba(249, 115, 22, 0.98),
                Color::rgba(245, 158, 11, 0.12),
                Color::rgba(245, 158, 11, 0.32),
                Color::rgba(251, 191, 36, 0.98),
            ),
            DayPeriod::Afternoon => (
                VectorIcon::Sun,
                Color::rgba(234, 179, 8, 0.98),
                Color::rgba(234, 179, 8, 0.12),
                Color::rgba(234, 179, 8, 0.32),
                Color::rgba(250, 204, 21, 0.98),
            ),
            DayPeriod::Night => (
                VectorIcon::Moon,
                Color::rgba(192, 132, 252, 0.98),
                Color::rgba(168, 85, 247, 0.14),
                Color::rgba(168, 85, 247, 0.35),
                Color::rgba(216, 180, 254, 0.98),
            ),
        };
        let pill_r = RectF {
            x: lx + (lw - pill_w) * 0.5,
            y: end_y - 1.0,
            w: pill_w,
            h: 22.0,
        };
        draw_rounded_card(c, pill_r, 11.0, pill_bg, pill_border, 1.0)?;

        let mut cx_t = pill_r.x + (pill_r.w - total_content_w) * 0.5;
        draw_vector_icon(
            c,
            RectF {
                x: cx_t - 1.0,
                y: pill_r.y + 4.5,
                w: 13.0,
                h: 13.0,
            },
            icon,
            icon_col,
        )?;
        cx_t += icon_w;
        draw_text_nowrap(
            c,
            pre_str,
            RectF {
                x: cx_t,
                y: pill_r.y,
                w: w_pre + 2.0,
                h: pill_r.h,
            },
            10.6,
            FontWeight::Normal,
            Color::rgba(205, 205, 215, 0.90),
            TextAlign::Leading,
        )?;
        cx_t += w_pre;
        draw_text_nowrap(
            c,
            mid_str,
            RectF {
                x: cx_t,
                y: pill_r.y - 0.8,
                w: w_mid + 2.0,
                h: pill_r.h,
            },
            10.6,
            FontWeight::Bold,
            mid_col,
            TextAlign::Leading,
        )?;
        cx_t += w_mid;
        draw_text_nowrap(
            c,
            &post_str,
            RectF {
                x: cx_t,
                y: pill_r.y,
                w: w_post + 4.0,
                h: pill_r.h,
            },
            10.6,
            FontWeight::Normal,
            Color::rgba(205, 205, 215, 0.90),
            TextAlign::Leading,
        )?;

        // Centered Skip breaks checkbox matching main_dashboard.png
        if let Some(chk_rect) = find_hit(layout, ControlId::BtnToggleSkipBreaks) {
            let box_r = RectF {
                x: chk_rect.x + 10.0,
                y: chk_rect.y + 3.0,
                w: 18.0,
                h: 18.0,
            };
            let box_fill = if view.config.skip_breaks {
                Color::from_hex(view.effective_accent, 0.95)
            } else {
                Color::rgba(46, 46, 52, 0.9)
            };
            draw_rounded_card(c, box_r, 5.0, box_fill, Color::rgba(255, 255, 255, 0.25), 1.0)?;
            if view.config.skip_breaks {
                draw_text_nowrap(
                    c,
                    "✓",
                    box_r,
                    12.0,
                    FontWeight::Bold,
                    Color::contrast_fg(view.effective_accent),
                    TextAlign::Center,
                )?;
            }
            draw_text_nowrap(
                c,
                "Skip breaks",
                RectF {
                    x: box_r.x + 26.0,
                    y: chk_rect.y,
                    w: chk_rect.w - 30.0,
                    h: chk_rect.h,
                },
                12.5,
                FontWeight::Medium,
                Color::rgba(225, 225, 232, 0.92),
                TextAlign::Leading,
            )?;
        }

        if let Some(cta) = find_hit(layout, ControlId::BtnPlayPause) {
            let hover_alpha = if view.hovered == Some(ControlId::BtnPlayPause) {
                1.0
            } else {
                0.94
            };
            draw_rounded_card(
                c,
                cta,
                10.0,
                Color::from_hex(view.effective_accent, hover_alpha),
                Color::rgba(255, 255, 255, 0.14),
                1.0,
            )?;
            draw_text_nowrap(
                c,
                "▶   Start focus session",
                cta,
                13.5,
                FontWeight::Bold,
                Color::contrast_fg(view.effective_accent),
                TextAlign::Center,
            )?;
        }
    } else {
        draw_focus_ring(
            c,
            &|h| {
                let _ = media_hook(DashboardMediaHook::Timer(h))?;
                Ok(())
            },
            layout,
            view,
            false,
        )?;

        let play_icon = if view.timer.is_running() {
            VectorIcon::PauseBars
        } else {
            VectorIcon::PlayTri
        };
        draw_icon_circle_button(
            c,
            find_hit(layout, ControlId::BtnPlayPause),
            play_icon,
            Color::from_hex(view.effective_accent, 0.96),
            Color::rgba(0, 0, 0, 0.0),
            Color::contrast_fg(view.effective_accent),
            view.hovered == Some(ControlId::BtnPlayPause),
        )?;
        draw_icon_circle_button(
            c,
            find_hit(layout, ControlId::BtnReset),
            VectorIcon::StopSquare,
            Color::rgba(48, 48, 54, 0.94),
            Color::rgba(255, 255, 255, 0.14),
            Color::rgba(244, 244, 248, 0.95),
            view.hovered == Some(ControlId::BtnReset),
        )?;

        if let Some(pp_r) = find_hit(layout, ControlId::BtnPlayPause) {
            let sub_line = format_timer_subtitle(view);
            let sub_col = if view.hovered == Some(ControlId::BtnCycleTimerSubtitle) {
                Color::from_hex(view.effective_accent, 0.98)
            } else {
                Color::rgba(225, 225, 235, 0.90)
            };
            draw_text_shadow_nowrap(
                c,
                &sub_line,
                RectF {
                    x: left.x + 12.0,
                    y: pp_r.y + pp_r.h + 10.0,
                    w: left.w - 24.0,
                    h: 20.0,
                },
                11.5,
                FontWeight::Medium,
                sub_col,
                TextAlign::Center,
            )?;
        }
        if let Some(track) = view.track {
            let pill = RectF {
                x: left.x + 12.0,
                y: left.y + left.h - 40.0,
                w: (left.w - 24.0).max(140.0),
                h: 28.0,
            };
            draw_music_ticker_pill(c, pill, layout, view, track)?;
        }
    }

    Ok(())
}

fn draw_daily_progress_card(
    c: &mut dyn CanvasBackend,
    top_card: RectF,
    layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    draw_text_nowrap(
        c,
        "Daily progress",
        RectF {
            x: top_card.x + 16.0,
            y: top_card.y + 13.0,
            w: 180.0,
            h: 22.0,
        },
        15.0,
        FontWeight::SemiBold,
        Color::rgba(245, 245, 248, 0.96),
        TextAlign::Leading,
    )?;

    let sound_active = view.show_ambient_mixer || (view.ambient_playing && !view.ambient_muted);
    if let Some(r) = find_hit(layout, ControlId::BtnTopToolbarSound) {
        draw_vector_pill_fx(
            c,
            r,
            VectorIcon::Headphones,
            view.hovered == Some(ControlId::BtnTopToolbarSound),
            sound_active,
            view.effective_accent,
        )?;
    }
    if let Some(r) = find_hit(layout, ControlId::BtnTopToolbarMusic) {
        draw_vector_pill_fx(
            c,
            r,
            VectorIcon::Smartphone,
            view.hovered == Some(ControlId::BtnTopToolbarMusic),
            view.settings_tab == Some(SettingsTab::MobileSync),
            "#10B981",
        )?;
    }
    if let Some(r) = find_hit(layout, ControlId::BtnTopToolbarPip) {
        draw_vector_pill_fx(
            c,
            r,
            VectorIcon::PipPop,
            view.hovered == Some(ControlId::BtnTopToolbarPip),
            view.config.auto_pip_on_blur,
            "#38BDF8",
        )?;
    }
    if let Some(gear_r) = find_hit(layout, ControlId::BtnTopToolbarAppearance) {
        let gear_active = view.settings_tab == Some(SettingsTab::Appearance);
        let gear_hov = view.hovered == Some(ControlId::BtnTopToolbarAppearance);
        let gear_deg = if gear_active {
            45.0
        } else if gear_hov {
            22.0
        } else {
            0.0
        };
        draw_rotated_pill_fx(
            c,
            gear_r,
            VectorIcon::Gear,
            gear_hov,
            gear_active,
            view.effective_accent,
            gear_deg,
        )?;
    }
    if let Some(r) = find_hit(layout, ControlId::BtnOpenStats) {
        draw_vector_pill_fx(
            c,
            r,
            VectorIcon::BarChart,
            view.hovered == Some(ControlId::BtnOpenStats),
            view.show_stats_modal,
            view.effective_accent,
        )?;
    }
    if let Some(r) = find_hit(layout, ControlId::BtnEditGoal) {
        draw_vector_pill_fx(
            c,
            r,
            VectorIcon::Pencil,
            view.hovered == Some(ControlId::BtnEditGoal),
            view.show_goal_modal,
            view.effective_accent,
        )?;
    }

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
    draw_text_nowrap(
        c,
        "Yesterday",
        RectF {
            x: left_x,
            y: cy - 28.0,
            w: col_w,
            h: 18.0,
        },
        11.5,
        FontWeight::Normal,
        Color::rgba(161, 161, 170, 0.9),
        TextAlign::Center,
    )?;
    draw_text_nowrap(
        c,
        &yest_val,
        RectF {
            x: left_x,
            y: cy - 8.0,
            w: col_w,
            h: 32.0,
        },
        24.0,
        FontWeight::Bold,
        Color::rgba(245, 245, 248, 0.96),
        TextAlign::Center,
    )?;
    draw_text_nowrap(
        c,
        yest_unit,
        RectF {
            x: left_x,
            y: cy + 24.0,
            w: col_w,
            h: 16.0,
        },
        11.5,
        FontWeight::Normal,
        Color::rgba(161, 161, 170, 0.85),
        TextAlign::Center,
    )?;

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
        let base = if goal_hover {
            Color::rgba(78, 78, 90, 0.92)
        } else {
            Color::rgba(60, 60, 68, 0.85)
        };
        let fill = Color::from_hex(view.effective_accent, 0.92);
        let prog = daily_ratio
            .max(view.timer.elapsed_fraction() * 0.15)
            .clamp(0.03, 1.0);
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
        let fill_ratio = if lap_frac < 0.005 {
            1.0
        } else {
            lap_frac.clamp(0.03, 1.0)
        };
        let badge_txt = if daily_ratio >= 10.0 {
            format!("{:.0}x", daily_ratio)
        } else {
            format!("{:.1}x", daily_ratio)
        };
        (
            Color::from_hex(base_hex, if goal_hover { 0.82 } else { 0.62 }),
            Color::from_hex(active_hex, 0.98),
            fill_ratio,
            Some((badge_txt, active_hex)),
        )
    };

    c.stroke_circle(
        Point::new(goal_cx, cy),
        goal_r,
        track_col,
        StrokeStyle::solid(7.5),
    )?;
    draw_progress_arc(c, goal_cx, cy, goal_r, 7.5, goal_prog, fill_col)?;
    let (goal_num, goal_unit) = if goal_mins >= 60 {
        (format!("{}", goal_mins / 60), "hour".to_string())
    } else {
        (format!("{}", goal_mins), "mins".to_string())
    };
    draw_text_nowrap(
        c,
        "Daily goal",
        RectF {
            x: mid_x,
            y: cy - 26.0,
            w: col_w,
            h: 15.0,
        },
        10.5,
        FontWeight::Normal,
        Color::rgba(175, 175, 184, 0.9),
        TextAlign::Center,
    )?;
    draw_text_nowrap(
        c,
        &goal_num,
        RectF {
            x: mid_x,
            y: cy - 9.0,
            w: col_w,
            h: 24.0,
        },
        20.0,
        FontWeight::Bold,
        Color::rgba(245, 245, 248, 0.96),
        TextAlign::Center,
    )?;
    draw_text_nowrap(
        c,
        &goal_unit,
        RectF {
            x: mid_x,
            y: cy + 14.0,
            w: col_w,
            h: 14.0,
        },
        10.5,
        FontWeight::Normal,
        Color::rgba(175, 175, 184, 0.9),
        TextAlign::Center,
    )?;
    if let Some((badge_txt, badge_hex)) = mult_badge {
        let br = RectF {
            x: goal_cx - 18.0,
            y: cy + goal_r - 9.0,
            w: 36.0,
            h: 16.0,
        };
        draw_rounded_card(
            c,
            br,
            8.0,
            Color::rgba(16, 17, 22, 0.96),
            Color::from_hex(badge_hex, 0.92),
            1.1,
        )?;
        draw_text_nowrap(
            c,
            &badge_txt,
            br,
            9.2,
            FontWeight::Bold,
            Color::from_hex(badge_hex, 0.98),
            TextAlign::Center,
        )?;
    }

    // Streak stat (+ emerald Shield badge when posture goal shielded)
    let is_shielded = view.stats.is_shielded_today();
    if is_shielded {
        let tw = c.measure_text("Streak", 11.5, FontWeight::Normal);
        let sx = right_x + (col_w - (tw + 15.0)) * 0.5;
        draw_text_nowrap(
            c,
            "Streak",
            RectF {
                x: sx,
                y: cy - 28.0,
                w: tw + 2.0,
                h: 18.0,
            },
            11.5,
            FontWeight::Normal,
            Color::rgba(161, 161, 170, 0.9),
            TextAlign::Leading,
        )?;
        draw_vector_icon(
            c,
            RectF {
                x: sx + tw + 3.0,
                y: cy - 25.0,
                w: 12.0,
                h: 12.0,
            },
            VectorIcon::Shield,
            Color::rgba(52, 211, 153, 0.96),
        )?;
    } else {
        draw_text_nowrap(
            c,
            "Streak",
            RectF {
                x: right_x,
                y: cy - 28.0,
                w: col_w,
                h: 18.0,
            },
            11.5,
            FontWeight::Normal,
            Color::rgba(161, 161, 170, 0.9),
            TextAlign::Center,
        )?;
    }
    draw_text_nowrap(
        c,
        &view.streak_days.to_string(),
        RectF {
            x: right_x,
            y: cy - 8.0,
            w: col_w,
            h: 32.0,
        },
        24.0,
        FontWeight::Bold,
        Color::rgba(245, 245, 248, 0.96),
        TextAlign::Center,
    )?;
    let (streak_sub, streak_sub_size, streak_sub_col) = if is_shielded {
        ("days (shielded)", 10.5, Color::rgba(52, 211, 153, 0.92))
    } else if view.stats.focus_freeze_used_yesterday {
        ("days (frozen)", 10.5, Color::rgba(56, 189, 248, 0.94))
    } else if view.stats.focus_freeze_ready {
        ("days (1 freeze)", 10.2, Color::rgba(125, 211, 252, 0.92))
    } else {
        ("days", 11.5, Color::rgba(161, 161, 170, 0.85))
    };
    draw_text_nowrap(
        c,
        streak_sub,
        RectF {
            x: right_x,
            y: cy + 24.0,
            w: col_w,
            h: 16.0,
        },
        streak_sub_size,
        FontWeight::Normal,
        streak_sub_col,
        TextAlign::Center,
    )?;

    // Completed status line matching main_dashboard.png ("Completed: <accent>value</accent> ↻")
    let comp_pre = "Completed: ";
    let comp_val = format_completed_value(
        view.daily_completed_mins,
        &view.config.completed_time_format,
    );
    let w_cp = c.measure_text(comp_pre, 11.5, FontWeight::Normal);
    let w_cv = c.measure_text(&comp_val, 11.5, FontWeight::Bold);
    let icon_gap = 15.0;
    let comp_x = top_card.x + (top_card.w - (w_cp + w_cv + icon_gap)) * 0.5;
    let comp_hover = view.hovered == Some(ControlId::BtnToggleCompletedFormat);
    draw_text_nowrap(
        c,
        comp_pre,
        RectF {
            x: comp_x,
            y: top_card.y + 146.0,
            w: w_cp + 2.0,
            h: 18.0,
        },
        11.5,
        FontWeight::Normal,
        if comp_hover {
            Color::rgba(220, 220, 232, 0.98)
        } else {
            Color::rgba(175, 175, 185, 0.9)
        },
        TextAlign::Leading,
    )?;
    draw_text_nowrap(
        c,
        &comp_val,
        RectF {
            x: comp_x + w_cp,
            y: top_card.y + 146.0,
            w: w_cv + 4.0,
            h: 18.0,
        },
        11.5,
        FontWeight::Bold,
        Color::from_hex(view.effective_accent, 0.98),
        TextAlign::Leading,
    )?;
    draw_rotated_vector_icon(
        c,
        RectF {
            x: comp_x + w_cp + w_cv + 4.0,
            y: top_card.y + 149.0,
            w: 12.0,
            h: 12.0,
        },
        VectorIcon::Refresh,
        if comp_hover {
            Color::from_hex(view.effective_accent, 0.98)
        } else {
            Color::rgba(145, 145, 158, 0.85)
        },
        view.completed_spin_deg,
    )?;

    // Bottom Posture Habit green bar matching main_dashboard.png & SHIELD ACTIVE badge
    let habit_r = RectF {
        x: top_card.x + 16.0,
        y: top_card.y + top_card.h - 52.0,
        w: top_card.w - 32.0,
        h: 38.0,
    };
    draw_rounded_card(
        c,
        habit_r,
        9.0,
        Color::rgba(16, 185, 129, 0.08),
        Color::rgba(16, 185, 129, 0.25),
        1.0,
    )?;
    draw_vector_icon(
        c,
        RectF {
            x: habit_r.x + 11.0,
            y: habit_r.y + 12.0,
            w: 14.0,
            h: 14.0,
        },
        VectorIcon::Person,
        Color::rgba(52, 211, 153, 0.96),
    )?;
    let habit_title_x = habit_r.x + 30.0;
    let habit_title_w = c.measure_text("Posture Habit", 11.5, FontWeight::SemiBold);
    draw_text_nowrap(
        c,
        "Posture Habit",
        RectF {
            x: habit_title_x,
            y: habit_r.y + 4.0,
            w: habit_title_w + 4.0,
            h: 16.0,
        },
        11.5,
        FontWeight::SemiBold,
        Color::rgba(235, 248, 242, 0.96),
        TextAlign::Leading,
    )?;
    if is_shielded {
        let shield_pill = RectF {
            x: habit_title_x + habit_title_w + 8.0,
            y: habit_r.y + 4.5,
            w: 78.0,
            h: 15.0,
        };
        draw_rounded_card(
            c,
            shield_pill,
            4.0,
            Color::rgba(16, 185, 129, 0.16),
            Color::rgba(16, 185, 129, 0.45),
            1.0,
        )?;
        draw_text_nowrap(
            c,
            "SHIELD ACTIVE",
            shield_pill,
            8.2,
            FontWeight::Bold,
            Color::rgba(52, 211, 153, 0.98),
            TextAlign::Center,
        )?;
    }
    let stands_done = view.stats.health_completed_breaks_today;
    let stands_goal = view.stats.health_daily_goal_breaks.max(1);
    let habit_sub = if !view.next_prayer_label.is_empty() {
        format!(
            "{stands_done} / {stands_goal} stands today  •  {}",
            view.next_prayer_label
        )
    } else {
        format!("{stands_done} / {stands_goal} stands today")
    };
    draw_text_nowrap(
        c,
        &habit_sub,
        RectF {
            x: habit_title_x,
            y: habit_r.y + 19.0,
            w: habit_r.w - 118.0,
            h: 14.0,
        },
        10.0,
        FontWeight::Normal,
        Color::rgba(156, 175, 168, 0.9),
        TextAlign::Leading,
    )?;
    let badge_r = RectF {
        x: habit_r.x + habit_r.w - 82.0,
        y: habit_r.y + 8.0,
        w: 70.0,
        h: 22.0,
    };
    draw_rounded_card(
        c,
        badge_r,
        11.0,
        Color::rgba(16, 185, 129, 0.16),
        Color::rgba(16, 185, 129, 0.45),
        1.0,
    )?;
    draw_vector_icon(
        c,
        RectF {
            x: badge_r.x + 8.0,
            y: badge_r.y + 5.0,
            w: 12.0,
            h: 12.0,
        },
        VectorIcon::Shield,
        Color::rgba(52, 211, 153, 0.96),
    )?;
    draw_text_nowrap(
        c,
        &format!("{} days", view.stats.health_streak_days),
        RectF {
            x: badge_r.x + 21.0,
            y: badge_r.y,
            w: badge_r.w - 25.0,
            h: badge_r.h,
        },
        10.2,
        FontWeight::SemiBold,
        Color::rgba(52, 211, 153, 0.96),
        TextAlign::Center,
    )?;

    Ok(())
}
