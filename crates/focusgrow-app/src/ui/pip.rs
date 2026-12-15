use anyhow::Result;
use focusgrow_core::{AmbientMode, FocusTimer, SessionPhase};
use focusgrow_gfx::{CanvasBackend, Color, FontWeight, Point, StrokeStyle, TextAlign};

use crate::ytmpx::{PlaybackState, TrackInfo};

use super::canvas_icons::{draw_icon_badge, draw_vector_pill};
use super::canvas_primitives::{
    draw_icon_circle_button, draw_rounded_card, draw_text_nowrap, draw_text_shadow_nowrap,
    format_timer_subtitle, to_rect,
};
use super::canvas_icons::VectorIcon;
use super::layout::find_hit;
use super::timer_visuals::{draw_backdrop_media, draw_focus_ring, TimerMediaHook};
use super::types::{ControlId, RectF, RenderView, UiLayout};

#[derive(Clone, Copy)]
pub(super) enum PipMediaHook {
    Timer(TimerMediaHook),
    CapsuleBg {
        capsule: RectF,
        radius: f32,
        opacity: f32,
        spin: bool,
        angle: f32,
    },
    AvatarGif {
        rect: RectF,
        radius: f32,
    },
    AvatarVinyl {
        cx: f32,
        cy: f32,
        radius: f32,
    },
    AvatarLogo {
        rect: RectF,
        radius: f32,
    },
}

pub(super) fn render_pip_ui(
    c: &mut dyn CanvasBackend,
    media_hook: &dyn Fn(PipMediaHook) -> Result<bool>,
    layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    let card = layout.card_rect;
    draw_rounded_card(
        c,
        card,
        layout.card_radius,
        Color::rgba(24, 24, 26, 0.98),
        Color::rgba(255, 255, 255, 0.12),
        1.0,
    )?;

    draw_backdrop_media(
        c,
        &|h| {
            let _ = media_hook(PipMediaHook::Timer(h))?;
            Ok(())
        },
        card,
        layout.card_radius,
        layout,
        view,
        true,
    )?;

    let is_compact_w = card.w < 175.0;
    let header_title = if view.timer.is_paused() {
        "Paused".to_string()
    } else {
        match view.timer.phase() {
            SessionPhase::Idle => "FocusGrow".to_string(),
            SessionPhase::Focusing => {
                let prefix = if view.config.is_health_mode {
                    "Active"
                } else if is_compact_w {
                    "Focus"
                } else {
                    "Focus period"
                };
                format!("{prefix} ({}/{})", view.timer.current_period(), view.timer.total_periods())
            }
            SessionPhase::Resting => {
                format!("Break ({}/{})", view.timer.current_period(), view.timer.total_periods())
            }
        }
    };
    let header_size = if is_compact_w { 9.0 } else if card.w < 215.0 { 9.5 } else { 10.6 };
    let text_margin_left = if is_compact_w { 8.0 } else { 10.0 };
    let right_pad = if is_compact_w { 6.0 } else { 8.0 };
    let btn_s = if is_compact_w { 16.0 } else { 18.0 };
    let btn_gap = if is_compact_w { 3.0 } else { 4.0 };
    let style_x = card.x + card.w - right_pad - btn_s * 3.0 - btn_gap * 2.0;
    let text_w = (style_x - (card.x + text_margin_left) - 4.0).max(40.0);

    draw_text_shadow_nowrap(
        c,
        &header_title,
        RectF {
            x: card.x + text_margin_left,
            y: card.y + 4.0,
            w: text_w,
            h: 20.0,
        },
        header_size,
        FontWeight::SemiBold,
        Color::rgba(248, 248, 252, 0.98),
        TextAlign::Leading,
    )?;

    draw_vector_pill(
        c,
        find_hit(layout, ControlId::BtnTogglePipStyle),
        VectorIcon::CapsulePill,
        view.hovered == Some(ControlId::BtnTogglePipStyle),
        false,
        "#93C5FD",
    )?;
    draw_vector_pill(
        c,
        find_hit(layout, ControlId::BtnTogglePip),
        VectorIcon::PopOut,
        view.hovered == Some(ControlId::BtnTogglePip),
        false,
        view.effective_accent,
    )?;
    draw_vector_pill(
        c,
        find_hit(layout, ControlId::BtnClose),
        VectorIcon::CloseSoft,
        view.hovered == Some(ControlId::BtnClose),
        false,
        "#D4D4D8",
    )?;

    draw_focus_ring(
        c,
        &|h| {
            let _ = media_hook(PipMediaHook::Timer(h))?;
            Ok(())
        },
        layout,
        view,
        true,
    )?;

    draw_pip_controls(c, layout, view)?;

    if let Some(track) = view.track {
        let pill = RectF {
            x: card.x + 8.0,
            y: card.y + card.h - 36.0,
            w: (card.w - 16.0).max(110.0),
            h: 28.0,
        };
        draw_music_ticker_pill(c, pill, layout, view, track)?;
    }

    Ok(())
}

pub(super) fn render_pip_capsule_ui(
    c: &mut dyn CanvasBackend,
    media_hook: &dyn Fn(PipMediaHook) -> Result<bool>,
    layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    let capsule = layout.card_rect;
    let radius = capsule.h * 0.5;

    // 1. Background Glass Capsule
    draw_rounded_card(
        c,
        capsule,
        radius,
        Color::rgba(16, 16, 20, 0.94),
        Color::rgba(255, 255, 255, 0.14),
        1.0,
    )?;

    // 1b. Subtle pomodoro progress outline around capsule
    let progress = if view.timer.phase() == SessionPhase::Idle {
        0.0
    } else {
        (1.0 - view.timer.smooth_remaining_fraction(std::time::Instant::now())).clamp(0.0, 1.0)
    };
    if progress > 0.001 && view.timer.phase() != SessionPhase::Idle {
        c.stroke_rounded_rect(
            to_rect(capsule),
            radius,
            Color::from_hex(view.effective_accent, 0.60),
            StrokeStyle::solid(1.5),
        )?;
    }

    // 1c. YouTube Music Album Art Full-Capsule Background
    if view.config.pip_capsule_album_bg && view.cover_bitmap.is_some() {
        let opacity = (view.config.pip_capsule_album_opacity as f32 / 100.0).clamp(0.05, 1.0);
        let _ = media_hook(PipMediaHook::CapsuleBg {
            capsule,
            radius,
            opacity,
            spin: view.config.pip_capsule_album_spin,
            angle: view.in_card_vinyl_angle,
        })?;
    }

    // 2. Mini Avatar GIF on the Left
    let is_compact = capsule.w < 235.0;
    let gif_s = if is_compact { 26.0 } else { 30.0 };
    let gif_r = RectF {
        x: capsule.x + 3.5,
        y: capsule.y + (capsule.h - gif_s) * 0.5,
        w: gif_s,
        h: gif_s,
    };
    let avatar_radius = gif_s * 0.5;

    let mut drew_avatar = false;
    if view.config.ambient_mode == AmbientMode::Custom
        && view.gif_anim.is_some_and(|a| !a.frames.is_empty())
    {
        drew_avatar = media_hook(PipMediaHook::AvatarGif {
            rect: gif_r,
            radius: avatar_radius,
        })?;
    } else if view.config.ambient_mode == AmbientMode::YtMusic {
        drew_avatar = media_hook(PipMediaHook::AvatarVinyl {
            cx: gif_r.x + avatar_radius,
            cy: gif_r.y + avatar_radius,
            radius: avatar_radius,
        })?;
    }

    if !drew_avatar && !media_hook(PipMediaHook::AvatarLogo {
        rect: gif_r,
        radius: avatar_radius,
    })? {
        draw_rounded_card(
            c,
            gif_r,
            avatar_radius,
            Color::from_hex(view.effective_accent, 0.85),
            Color::rgba(255, 255, 255, 0.2),
            1.0,
        )?;
    }

    // Avatar outline ring
    c.stroke_circle(
        Point::new(gif_r.x + avatar_radius, gif_r.y + avatar_radius),
        avatar_radius,
        Color::from_hex(view.effective_accent, 0.80),
        StrokeStyle::solid(1.2),
    )?;

    // 3. Timer Text & Phase Dot
    let peeking_stealth = view.config.stealth_hover_peek
        && view.hovered == Some(ControlId::BtnToggleStealthTimer);
    let timer_str = if view.config.stealth_active && !peeking_stealth {
        "••:••".to_string()
    } else {
        view.timer.formatted_time()
    };
    let timer_x = gif_r.x + gif_r.w + 4.0;
    let timer_w = if is_compact { 40.0 } else { 48.0 };
    let timer_r = RectF {
        x: timer_x,
        y: capsule.y + 4.0,
        w: timer_w,
        h: capsule.h - 8.0,
    };
    let phase_color = if view.timer.is_paused() {
        Color::rgba(234, 179, 8, 0.98)
    } else {
        match view.timer.phase() {
            SessionPhase::Focusing => Color::rgba(52, 211, 153, 0.98),
            SessionPhase::Resting => Color::rgba(251, 146, 60, 0.98),
            SessionPhase::Idle => Color::rgba(156, 163, 175, 0.80),
        }
    };
    c.fill_circle(
        Point::new(timer_x + 1.0, capsule.y + capsule.h * 0.5),
        2.2,
        phase_color,
    )?;
    let timer_font_size = if is_compact { 11.5 } else { 12.5 };
    draw_text_shadow_nowrap(
        c,
        &timer_str,
        RectF {
            x: timer_x + 6.0,
            y: timer_r.y,
            w: timer_r.w - 6.0,
            h: timer_r.h,
        },
        timer_font_size,
        FontWeight::Bold,
        Color::rgba(248, 248, 252, 0.98),
        TextAlign::Leading,
    )?;

    // 4. Middle Track Ticker or Phase Title
    let btn_s = if is_compact { 16.0 } else { 18.0 };
    let btn_gap = if is_compact { 2.0 } else { 3.0 };
    let btn_margin = if is_compact { 5.0 } else { 8.0 };
    let close_x = capsule.x + capsule.w - btn_margin - btn_s;
    let pop_x = close_x - btn_gap - btn_s;
    let style_x = pop_x - btn_gap - btn_s;
    let pp_x = style_x - btn_gap - btn_s;

    let ticker_x = timer_x + timer_r.w + 4.0;
    let ticker_w = (pp_x - 4.0 - ticker_x).max(0.0);
    let ticker_r = RectF {
        x: ticker_x,
        y: capsule.y + 4.0,
        w: ticker_w,
        h: capsule.h - 8.0,
    };

    if ticker_w > 12.0 {
        if let Some(track) = view.track {
            let ticker_text = format!("♪ {}", track.ticker_text());
            draw_marquee_text(
                c,
                &ticker_text,
                ticker_r,
                if is_compact { 9.5 } else { 10.0 },
                FontWeight::SemiBold,
                Color::from_hex(view.effective_accent, 0.95),
                view.marquee_offset,
            )?;
        } else {
            let phase_label = if view.timer.is_paused() {
                "Paused"
            } else {
                match view.timer.phase() {
                    SessionPhase::Idle => "FocusGrow",
                    SessionPhase::Focusing => "Focus Session",
                    SessionPhase::Resting => "Rest & Relax",
                }
            };
            draw_text_shadow_nowrap(
                c,
                phase_label,
                ticker_r,
                if is_compact { 9.5 } else { 10.0 },
                FontWeight::Medium,
                Color::rgba(200, 200, 212, 0.85),
                TextAlign::Leading,
            )?;
        }
    }

    // 5. Right Action Buttons on the Capsule
    let play_icon = if view.timer.is_running() {
        VectorIcon::PauseBars
    } else {
        VectorIcon::PlayTri
    };
    draw_vector_pill(
        c,
        find_hit(layout, ControlId::BtnPlayPause),
        play_icon,
        view.hovered == Some(ControlId::BtnPlayPause),
        view.timer.is_running(),
        view.effective_accent,
    )?;
    draw_vector_pill(
        c,
        find_hit(layout, ControlId::BtnTogglePipStyle),
        VectorIcon::CapsulePill,
        view.hovered == Some(ControlId::BtnTogglePipStyle),
        false,
        "#93C5FD",
    )?;
    draw_vector_pill(
        c,
        find_hit(layout, ControlId::BtnTogglePip),
        VectorIcon::PopOut,
        view.hovered == Some(ControlId::BtnTogglePip),
        false,
        view.effective_accent,
    )?;
    draw_vector_pill(
        c,
        find_hit(layout, ControlId::BtnClose),
        VectorIcon::CloseSoft,
        view.hovered == Some(ControlId::BtnClose),
        false,
        "#D4D4D8",
    )?;

    // 6. Floating Glass Under-Bar for Music Controls
    if view.track.is_some() {
        let under_h = 24.0;
        let under_y = capsule.y + capsule.h + 3.0;
        let under_w = 136.0f32.min(capsule.w - 12.0).max(60.0);
        let under_x = capsule.x + (capsule.w - under_w) * 0.5;
        let under_rect = RectF {
            x: under_x,
            y: under_y,
            w: under_w,
            h: under_h,
        };

        draw_rounded_card(
            c,
            under_rect,
            under_h * 0.5,
            Color::rgba(14, 14, 18, 0.82),
            Color::rgba(255, 255, 255, 0.12),
            0.8,
        )?;

        let btn_bg = Color::rgba(255, 255, 255, 0.08);
        let btn_border = Color::rgba(255, 255, 255, 0.16);
        let btn_fg = Color::rgba(255, 255, 255, 0.92);

        draw_icon_circle_button(
            c,
            find_hit(layout, ControlId::BtnMediaPrev),
            VectorIcon::SkipPrev,
            btn_bg,
            btn_border,
            btn_fg,
            view.hovered == Some(ControlId::BtnMediaPrev),
        )?;

        let pp_icon = if view.playback == PlaybackState::Playing {
            VectorIcon::PauseBars
        } else {
            VectorIcon::PlayTri
        };
        draw_icon_circle_button(
            c,
            find_hit(layout, ControlId::BtnMediaPlayPause),
            pp_icon,
            Color::from_hex(view.effective_accent, 0.85),
            Color::TRANSPARENT,
            Color::contrast_fg(view.effective_accent),
            view.hovered == Some(ControlId::BtnMediaPlayPause),
        )?;

        draw_icon_circle_button(
            c,
            find_hit(layout, ControlId::BtnMediaNext),
            VectorIcon::SkipNext,
            btn_bg,
            btn_border,
            btn_fg,
            view.hovered == Some(ControlId::BtnMediaNext),
        )?;

        draw_icon_circle_button(
            c,
            find_hit(layout, ControlId::BtnMediaToggleWindow),
            VectorIcon::Headphones,
            btn_bg,
            btn_border,
            btn_fg,
            view.hovered == Some(ControlId::BtnMediaToggleWindow),
        )?;
    }

    let _ = draw_icon_badge;
    Ok(())
}

fn draw_pip_controls(
    c: &mut dyn CanvasBackend,
    layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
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
        Color::TRANSPARENT,
        Color::contrast_fg(view.effective_accent),
        view.hovered == Some(ControlId::BtnPlayPause),
    )?;
    if let Some(reset_r) = find_hit(layout, ControlId::BtnReset) {
        draw_icon_circle_button(
            c,
            Some(reset_r),
            VectorIcon::StopSquare,
            Color::rgba(42, 42, 46, 0.92),
            Color::rgba(255, 255, 255, 0.14),
            Color::rgba(245, 245, 250, 0.96),
            view.hovered == Some(ControlId::BtnReset),
        )?;
    }

    if let Some(pp_r) = find_hit(layout, ControlId::BtnPlayPause) {
        let subtitle = if view.timer.phase() == SessionPhase::Idle {
            let total_str = FocusTimer::formatted_total_duration(view.timer.total_remaining_sec());
            format!("{total_str} total")
        } else {
            format_timer_subtitle(view)
        };
        let sub_size = if layout.card_rect.w < 215.0 { 8.6 } else { 9.5 };
        let sub_col = if view.hovered == Some(ControlId::BtnCycleTimerSubtitle) {
            Color::from_hex(view.effective_accent, 0.98)
        } else {
            Color::rgba(220, 220, 228, 0.92)
        };
        draw_text_shadow_nowrap(
            c,
            &subtitle,
            RectF {
                x: layout.card_rect.x + 6.0,
                y: pp_r.y + pp_r.h + 3.0,
                w: layout.card_rect.w - 12.0,
                h: 15.0,
            },
            sub_size,
            FontWeight::Medium,
            sub_col,
            TextAlign::Center,
        )?;
    }
    Ok(())
}

pub(super) fn draw_music_ticker_pill(
    c: &mut dyn CanvasBackend,
    pill: RectF,
    layout: &UiLayout,
    view: &RenderView<'_>,
    track: &TrackInfo,
) -> Result<()> {
    draw_rounded_card(
        c,
        pill,
        6.0,
        Color::rgba(20, 20, 22, 0.82),
        Color::from_hex(view.effective_accent, 0.90),
        1.0,
    )?;

    let btn_bg = Color::rgba(255, 255, 255, 0.11);
    let btn_border = Color::rgba(255, 255, 255, 0.22);
    let btn_fg = Color::rgba(255, 255, 255, 0.94);
    draw_icon_circle_button(
        c,
        find_hit(layout, ControlId::BtnMediaPrev),
        VectorIcon::SkipPrev,
        btn_bg,
        btn_border,
        btn_fg,
        view.hovered == Some(ControlId::BtnMediaPrev),
    )?;
    let pp = if view.playback == PlaybackState::Playing {
        VectorIcon::PauseBars
    } else {
        VectorIcon::PlayTri
    };
    draw_icon_circle_button(
        c,
        find_hit(layout, ControlId::BtnMediaPlayPause),
        pp,
        btn_bg,
        btn_border,
        btn_fg,
        view.hovered == Some(ControlId::BtnMediaPlayPause),
    )?;
    draw_icon_circle_button(
        c,
        find_hit(layout, ControlId::BtnMediaNext),
        VectorIcon::SkipNext,
        btn_bg,
        btn_border,
        btn_fg,
        view.hovered == Some(ControlId::BtnMediaNext),
    )?;

    if let Some(txt_r) = find_hit(layout, ControlId::BtnMediaToggleWindow) {
        let label = track.ticker_text();
        draw_marquee_text(
            c,
            &label,
            txt_r,
            11.0,
            FontWeight::SemiBold,
            Color::from_hex(view.effective_accent, 0.98),
            view.marquee_offset,
        )?;
    }

    Ok(())
}

pub(super) fn draw_marquee_text(
    c: &mut dyn CanvasBackend,
    text: &str,
    rect: RectF,
    size: f32,
    weight: FontWeight,
    color: Color,
    offset_px: f32,
) -> Result<()> {
    let text_w = c.measure_text(text, size, weight);
    c.push_clip_rect(to_rect(rect));

    if text_w <= rect.w {
        draw_text_nowrap(c, text, rect, size, weight, color, TextAlign::Leading)?;
    } else {
        let gap = 36.0f32;
        let cycle = (text_w + gap).max(1.0);
        let shift = offset_px % cycle;
        let x1 = rect.x - shift;
        let x2 = x1 + cycle;
        draw_text_nowrap(
            c,
            text,
            RectF {
                x: x1,
                y: rect.y,
                w: text_w + 8.0,
                h: rect.h,
            },
            size,
            weight,
            color,
            TextAlign::Leading,
        )?;
        if x2 < rect.x + rect.w {
            draw_text_nowrap(
                c,
                text,
                RectF {
                    x: x2,
                    y: rect.y,
                    w: text_w + 8.0,
                    h: rect.h,
                },
                size,
                weight,
                color,
                TextAlign::Leading,
            )?;
        }
    }

    c.pop_clip_rect();
    Ok(())
}
