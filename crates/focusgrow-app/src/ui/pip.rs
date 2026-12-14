use anyhow::Result;
use focusgrow_core::{AmbientMode, FocusTimer, SessionPhase};
use focusgrow_gfx::dcomp::{create_text_format_single_line, hex_color, rgba};
use focusgrow_gfx::draw_vinyl_disc;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1Factory1, ID2D1Geometry, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_INTERPOLATION_MODE_LINEAR,
    D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_LINE_SPACING_METHOD_UNIFORM,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_METRICS, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows_numerics::Matrix3x2;

use crate::ytmpx::{PlaybackState, TrackInfo};

use super::icons::{
    draw_vector_pill, draw_vector_pill_fx, VectorIcon,
};
use super::layout::find_hit;
use super::primitives::{
    contrast_fg, draw_bitmap_cover_fit, draw_cover_bitmap_rounded,
    draw_icon_circle_button, draw_rounded_card,
    draw_text_shadow_nowrap, format_timer_subtitle, pt,
};
use super::timer_visuals::{draw_backdrop_media, draw_focus_ring};
use super::types::{ControlId, RectF, RenderView, UiLayout};

pub(super) fn render_pip_ui(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    dwrite: &IDWriteFactory,
    layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    let card = layout.card_rect;
    draw_rounded_card(dc, card, layout.card_radius, rgba(24, 24, 26, 0.98), rgba(255, 255, 255, 0.12), 1.0)?;

    // Full-bleed backdrop inside PiP card (GIF or YT Music album art)
    draw_backdrop_media(dc, factory, card, layout.card_radius, layout, view, true)?;

    // Compact header matching WebView2 PiP: "Focus period (X/Y)" + 3 icons (Style, Expand, Close)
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
        dc,
        dwrite,
        &header_title,
        RectF {
            x: card.x + text_margin_left,
            y: card.y + 4.0,
            w: text_w,
            h: 20.0,
        },
        header_size,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        rgba(248, 248, 252, 0.98),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;

    draw_vector_pill(dc, find_hit(layout, ControlId::BtnTogglePipStyle), VectorIcon::CapsulePill, view.hovered == Some(ControlId::BtnTogglePipStyle), false, "#93C5FD")?;
    draw_vector_pill(dc, find_hit(layout, ControlId::BtnTogglePip), VectorIcon::PopOut, view.hovered == Some(ControlId::BtnTogglePip), false, view.effective_accent)?;
    draw_vector_pill(dc, find_hit(layout, ControlId::BtnClose), VectorIcon::CloseSoft, view.hovered == Some(ControlId::BtnClose), false, "#D4D4D8")?;

    // Center circular gauge
    draw_focus_ring(dc, factory, dwrite, layout, view, true)?;

    // Primary playback controls + remaining duration
    draw_pip_controls(dc, factory, dwrite, layout, view)?;

    // Bottom music ticker pill
    if let Some(track) = view.track {
        let pill = RectF {
            x: card.x + 8.0,
            y: card.y + card.h - 36.0,
            w: (card.w - 16.0).max(110.0),
            h: 28.0,
        };
        draw_music_ticker_pill(dc, factory, dwrite, pill, layout, view, track)?;
    }

    Ok(())
}

pub(super) fn render_pip_capsule_ui(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    dwrite: &IDWriteFactory,
    layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    let capsule = layout.card_rect;
    let radius = capsule.h * 0.5;

    // 1. Background Glass Capsule
    draw_rounded_card(
        dc,
        capsule,
        radius,
        rgba(16, 16, 20, 0.94),
        rgba(255, 255, 255, 0.14),
        1.0,
    )?;

    // 1b. Subtle pomodoro progress outline around capsule
    let progress = if view.timer.phase() == SessionPhase::Idle {
        0.0
    } else {
        (1.0 - view.timer.smooth_remaining_fraction(std::time::Instant::now())).clamp(0.0, 1.0)
    };
    if progress > 0.001 && view.timer.phase() != SessionPhase::Idle {
        let prog_brush = unsafe { dc.CreateSolidColorBrush(&hex_color(view.effective_accent, 0.60), None) }?;
        let rr = D2D1_ROUNDED_RECT {
            rect: capsule.to_d2d(),
            radiusX: radius,
            radiusY: radius,
        };
        unsafe {
            dc.DrawRoundedRectangle(&rr, &prog_brush, 1.5, None);
        }
    }

    // 1c. YouTube Music Album Art Full-Capsule Background (Rotates smoothly like vinyl)
    if view.config.pip_capsule_album_bg {
        if let Some(cover) = view.cover_bitmap {
            let opacity = (view.config.pip_capsule_album_opacity as f32 / 100.0).clamp(0.05, 1.0);
            let cx = capsule.x + capsule.w * 0.5;
            let cy = capsule.y + capsule.h * 0.5;

            let geo = unsafe {
                factory.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT {
                    rect: capsule.to_d2d(),
                    radiusX: radius,
                    radiusY: radius,
                })
            };
            if let Ok(g) = geo {
                let mask: ID2D1Geometry = g.into();
                let params = D2D1_LAYER_PARAMETERS1 {
                    contentBounds: capsule.to_d2d(),
                    geometricMask: core::mem::ManuallyDrop::new(Some(mask)),
                    maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    maskTransform: Matrix3x2::identity(),
                    opacity: 1.0,
                    opacityBrush: core::mem::ManuallyDrop::new(None),
                    layerOptions: D2D1_LAYER_OPTIONS1_NONE,
                };
                unsafe {
                    dc.PushLayer(&params, None);
                }

                let bmp_size = unsafe { cover.GetSize() };
                if view.config.pip_capsule_album_spin {
                    let diag = (capsule.w * capsule.w + capsule.h * capsule.h).sqrt().max(capsule.w);
                    let art_s = diag * 1.08;
                    let art_rect = RectF {
                        x: cx - art_s * 0.5,
                        y: cy - art_s * 0.5,
                        w: art_s,
                        h: art_s,
                    };

                    // For spinning vinyl disc: take a 1:1 center-crop so non-square artwork
                    // (such as 16:9 YouTube video thumbnails) is never squished horizontally into the rotating disc.
                    let min_dim = bmp_size.width.min(bmp_size.height).max(1.0);
                    let src_x = (bmp_size.width - min_dim) * 0.5;
                    let src_y = (bmp_size.height - min_dim) * 0.5;
                    let src_rect = D2D_RECT_F {
                        left: src_x,
                        top: src_y,
                        right: src_x + min_dim,
                        bottom: src_y + min_dim,
                    };

                    let angle = view.in_card_vinyl_angle;
                    let mut prev = Matrix3x2::identity();
                    unsafe {
                        dc.GetTransform(&mut prev);
                        dc.SetTransform(&(Matrix3x2::rotation_around(angle, pt(cx, cy)) * prev));
                        dc.DrawBitmap(
                            cover,
                            Some(&art_rect.to_d2d()),
                            opacity,
                            D2D1_INTERPOLATION_MODE_LINEAR,
                            Some(&src_rect),
                            None,
                        );
                        dc.SetTransform(&prev);
                    }
                } else {
                    // Static background: cover-fit preserving original aspect ratio (16:9 YouTube widescreen or 1:1 album)
                    draw_bitmap_cover_fit(dc, cover, capsule, opacity);
                }

                // Soft dark wash so text, timer, and avatar remain crisp
                if let Ok(wash_brush) = unsafe { dc.CreateSolidColorBrush(&rgba(10, 10, 14, 0.35), None) } {
                    unsafe {
                        dc.FillRectangle(&capsule.to_d2d(), &wash_brush);
                    }
                }

                unsafe {
                    dc.PopLayer();
                    drop(core::mem::ManuallyDrop::into_inner(params.geometricMask));
                }
            }
        }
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
    if view.config.ambient_mode == AmbientMode::Custom {
        if let Some(anim) = view.gif_anim {
            if !anim.frames.is_empty() {
                let bmp = &anim.frames[view.gif_frame_index % anim.frames.len()].bitmap;
                draw_cover_bitmap_rounded(dc, factory, bmp, gif_r, avatar_radius, 1.0)?;
                drew_avatar = true;
            }
        }
    } else if view.config.ambient_mode == AmbientMode::YtMusic {
        let disc_cx = gif_r.x + avatar_radius;
        let disc_cy = gif_r.y + avatar_radius;
        let angle = view.in_card_vinyl_angle;
        if draw_vinyl_disc(
            dc,
            disc_cx,
            disc_cy,
            avatar_radius,
            angle,
            view.cover_bitmap,
            view.config.show_vinyl_spindle,
            view.effective_accent,
        ).is_ok() {
            drew_avatar = true;
        }
    }

    if !drew_avatar {
        if let Some(logo) = view.app_icon_logo {
            draw_cover_bitmap_rounded(dc, factory, logo, gif_r, avatar_radius, 1.0)?;
        } else {
            draw_rounded_card(dc, gif_r, avatar_radius, hex_color(view.effective_accent, 0.85), rgba(255, 255, 255, 0.2), 1.0)?;
        }
    }

    // Avatar outline ring
    let ring_color = hex_color(view.effective_accent, 0.80);
    let ring_brush = unsafe { dc.CreateSolidColorBrush(&ring_color, None) }?;
    unsafe {
        dc.DrawEllipse(
            &D2D1_ELLIPSE {
                point: pt(gif_r.x + avatar_radius, gif_r.y + avatar_radius),
                radiusX: avatar_radius,
                radiusY: avatar_radius,
            },
            &ring_brush,
            1.2,
            None,
        );
    }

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
        rgba(234, 179, 8, 0.98)
    } else {
        match view.timer.phase() {
            SessionPhase::Focusing => rgba(52, 211, 153, 0.98),
            SessionPhase::Resting => rgba(251, 146, 60, 0.98),
            SessionPhase::Idle => rgba(156, 163, 175, 0.80),
        }
    };
    let phase_brush = unsafe { dc.CreateSolidColorBrush(&phase_color, None) }?;
    unsafe {
        dc.FillEllipse(
            &D2D1_ELLIPSE {
                point: pt(timer_x + 1.0, capsule.y + capsule.h * 0.5),
                radiusX: 2.2,
                radiusY: 2.2,
            },
            &phase_brush,
        );
    }
    let timer_font_size = if is_compact { 11.5 } else { 12.5 };
    draw_text_shadow_nowrap(
        dc,
        dwrite,
        &timer_str,
        RectF { x: timer_x + 6.0, y: timer_r.y, w: timer_r.w - 6.0, h: timer_r.h },
        timer_font_size,
        DWRITE_FONT_WEIGHT_BOLD,
        rgba(248, 248, 252, 0.98),
        DWRITE_TEXT_ALIGNMENT_LEADING,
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
                dc,
                dwrite,
                &ticker_text,
                ticker_r,
                if is_compact { 9.5 } else { 10.0 },
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                hex_color(view.effective_accent, 0.95),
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
                dc,
                dwrite,
                phase_label,
                ticker_r,
                if is_compact { 9.5 } else { 10.0 },
                DWRITE_FONT_WEIGHT_MEDIUM,
                rgba(200, 200, 212, 0.85),
                DWRITE_TEXT_ALIGNMENT_LEADING,
            )?;
        }
    }

    // 5. Right Action Buttons on the Capsule
    let play_icon = if view.timer.is_running() {
        VectorIcon::PauseBars
    } else {
        VectorIcon::PlayTri
    };
    draw_vector_pill_fx(
        dc,
        factory,
        find_hit(layout, ControlId::BtnPlayPause),
        play_icon,
        view.hovered == Some(ControlId::BtnPlayPause),
        view.timer.is_running(),
        view.effective_accent,
    )?;

    draw_vector_pill_fx(
        dc,
        factory,
        find_hit(layout, ControlId::BtnTogglePipStyle),
        VectorIcon::CapsulePill,
        view.hovered == Some(ControlId::BtnTogglePipStyle),
        false,
        "#93C5FD",
    )?;

    draw_vector_pill_fx(
        dc,
        factory,
        find_hit(layout, ControlId::BtnTogglePip),
        VectorIcon::PopOut,
        view.hovered == Some(ControlId::BtnTogglePip),
        false,
        view.effective_accent,
    )?;

    draw_vector_pill_fx(
        dc,
        factory,
        find_hit(layout, ControlId::BtnClose),
        VectorIcon::CloseSoft,
        view.hovered == Some(ControlId::BtnClose),
        false,
        "#D4D4D8",
    )?;

    // 6. Floating Glass Under-Bar for Music Controls (only rendered when an active track is detected)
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
            dc,
            under_rect,
            under_h * 0.5,
            rgba(14, 14, 18, 0.82),
            rgba(255, 255, 255, 0.12),
            0.8,
        )?;

        let btn_bg = rgba(255, 255, 255, 0.08);
        let btn_border = rgba(255, 255, 255, 0.16);
        let btn_fg = rgba(255, 255, 255, 0.92);

        draw_icon_circle_button(
            dc,
            factory,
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
            dc,
            factory,
            find_hit(layout, ControlId::BtnMediaPlayPause),
            pp_icon,
            hex_color(view.effective_accent, 0.85),
            rgba(0, 0, 0, 0.0),
            contrast_fg(view.effective_accent),
            view.hovered == Some(ControlId::BtnMediaPlayPause),
        )?;

        draw_icon_circle_button(
            dc,
            factory,
            find_hit(layout, ControlId::BtnMediaNext),
            VectorIcon::SkipNext,
            btn_bg,
            btn_border,
            btn_fg,
            view.hovered == Some(ControlId::BtnMediaNext),
        )?;

        draw_icon_circle_button(
            dc,
            factory,
            find_hit(layout, ControlId::BtnMediaToggleWindow),
            VectorIcon::Headphones,
            btn_bg,
            btn_border,
            btn_fg,
            view.hovered == Some(ControlId::BtnMediaToggleWindow),
        )?;
    }

    Ok(())
}

fn draw_pip_controls(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    dwrite: &IDWriteFactory,
    layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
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
    if let Some(reset_r) = find_hit(layout, ControlId::BtnReset) {
        draw_icon_circle_button(
            dc,
            factory,
            Some(reset_r),
            VectorIcon::StopSquare,
            rgba(42, 42, 46, 0.92),
            rgba(255, 255, 255, 0.14),
            rgba(245, 245, 250, 0.96),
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
            hex_color(view.effective_accent, 0.98)
        } else {
            rgba(220, 220, 228, 0.92)
        };
        draw_text_shadow_nowrap(
            dc,
            dwrite,
            &subtitle,
            RectF {
                x: layout.card_rect.x + 6.0,
                y: pp_r.y + pp_r.h + 3.0,
                w: layout.card_rect.w - 12.0,
                h: 15.0,
            },
            sub_size,
            DWRITE_FONT_WEIGHT_MEDIUM,
            sub_col,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
    }
    Ok(())
}

pub(super) fn draw_music_ticker_pill(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    dwrite: &IDWriteFactory,
    pill: RectF,
    layout: &UiLayout,
    view: &RenderView<'_>,
    track: &TrackInfo,
) -> Result<()> {
    draw_rounded_card(
        dc,
        pill,
        6.0,
        rgba(20, 20, 22, 0.82),
        hex_color(view.effective_accent, 0.90),
        1.0,
    )?;

    let btn_bg = rgba(255, 255, 255, 0.11);
    let btn_border = rgba(255, 255, 255, 0.22);
    let btn_fg = rgba(255, 255, 255, 0.94);
    draw_icon_circle_button(dc, factory, find_hit(layout, ControlId::BtnMediaPrev), VectorIcon::SkipPrev, btn_bg, btn_border, btn_fg, view.hovered == Some(ControlId::BtnMediaPrev))?;
    let pp = if view.playback == PlaybackState::Playing { VectorIcon::PauseBars } else { VectorIcon::PlayTri };
    draw_icon_circle_button(dc, factory, find_hit(layout, ControlId::BtnMediaPlayPause), pp, btn_bg, btn_border, btn_fg, view.hovered == Some(ControlId::BtnMediaPlayPause))?;
    draw_icon_circle_button(dc, factory, find_hit(layout, ControlId::BtnMediaNext), VectorIcon::SkipNext, btn_bg, btn_border, btn_fg, view.hovered == Some(ControlId::BtnMediaNext))?;

    if let Some(txt_r) = find_hit(layout, ControlId::BtnMediaToggleWindow) {
        let label = track.ticker_text();
        draw_marquee_text(
            dc,
            dwrite,
            &label,
            txt_r,
            11.0,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            hex_color(view.effective_accent, 0.98),
            view.marquee_offset,
        )?;
    }

    Ok(())
}

pub(super) fn draw_marquee_text(
    dc: &ID2D1DeviceContext,
    dwrite: &IDWriteFactory,
    text: &str,
    rect: RectF,
    size: f32,
    weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT,
    color: D2D1_COLOR_F,
    offset_px: f32,
) -> Result<()> {
    let fmt = create_text_format_single_line(
        dwrite,
        "Segoe UI",
        size,
        weight,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;
    let _ = unsafe { fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP) };

    let wide: Vec<u16> = text.encode_utf16().collect();
    let tl = unsafe { dwrite.CreateTextLayout(&wide, &fmt, 4096.0, rect.h.max(16.0)) }?;
    // Lock uniform line spacing & baseline so mixed scripts (English, Japanese, CJK, symbols)
    // never cause vertical jitter or jumping baselines across different tracks.
    let _ = unsafe {
        tl.SetLineSpacing(
            DWRITE_LINE_SPACING_METHOD_UNIFORM,
            size * 1.30,
            size * 1.00,
        )
    };
    let mut metrics = DWRITE_TEXT_METRICS::default();
    unsafe {
        tl.GetMetrics(&mut metrics)?;
    }

    let text_w = metrics.widthIncludingTrailingWhitespace.max(metrics.width);
    let brush = unsafe { dc.CreateSolidColorBrush(&color, None) }?;
    unsafe {
        dc.PushAxisAlignedClip(&rect.to_d2d(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
    }

    if text_w <= rect.w {
        unsafe {
            dc.DrawTextLayout(pt(rect.x, rect.y), &tl, &brush, D2D1_DRAW_TEXT_OPTIONS_CLIP);
        }
    } else {
        let gap = 36.0f32;
        let cycle = (text_w + gap).max(1.0);
        let shift = offset_px % cycle;
        let x1 = rect.x - shift;
        let x2 = x1 + cycle;
        unsafe {
            dc.DrawTextLayout(pt(x1, rect.y), &tl, &brush, D2D1_DRAW_TEXT_OPTIONS_CLIP);
            if x2 < rect.x + rect.w {
                dc.DrawTextLayout(pt(x2, rect.y), &tl, &brush, D2D1_DRAW_TEXT_OPTIONS_CLIP);
            }
        }
    }

    unsafe {
        dc.PopAxisAlignedClip();
    }
    Ok(())
}
