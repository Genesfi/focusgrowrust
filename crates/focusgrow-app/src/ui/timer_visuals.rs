use anyhow::Result;
use focusgrow_core::{AmbientMode, GifDisplayMode, SessionPhase};
use focusgrow_gfx::{CanvasBackend, Color, FontWeight, PathSegment, Point, Rect, StrokeStyle, TextAlign};

use super::canvas_primitives::{
    draw_progress_arc, draw_rounded_card, draw_text_outline, draw_text_outline_wrap,
};
use super::types::{ControlId, RectF, RenderView, UiLayout};

#[derive(Clone, Copy)]
pub(super) enum TimerMediaHook {
    GifRect {
        rect: RectF,
        radius: f32,
        opacity: f32,
    },
    GifCircle {
        cx: f32,
        cy: f32,
        radius: f32,
        opacity: f32,
    },
    CoverRect {
        rect: RectF,
        radius: f32,
        opacity: f32,
    },
    VinylClipped {
        area: RectF,
        radius: f32,
        cx: f32,
        cy: f32,
        v_radius: f32,
    },
    VinylCircle {
        cx: f32,
        cy: f32,
        radius: f32,
    },
}

pub(super) fn draw_backdrop_media(
    c: &mut dyn CanvasBackend,
    media_hook: &dyn Fn(TimerMediaHook) -> Result<()>,
    area: RectF,
    radius: f32,
    layout: &UiLayout,
    view: &RenderView<'_>,
    is_pip: bool,
) -> Result<()> {
    let opacity = (view.config.gif_opacity as f32 / 100.0).clamp(0.15, 1.0);
    let draw_full = view.config.gif_display_mode == GifDisplayMode::Full;

    // 1. Custom GIF ambient backdrop
    if view.config.ambient_mode == AmbientMode::Custom {
        if let Some(anim) = view.gif_anim {
            if !anim.frames.is_empty() {
                if draw_full {
                    let bmp_alpha = if is_pip {
                        (opacity * 0.92).clamp(0.25, 0.96)
                    } else {
                        opacity * 0.72
                    };
                    media_hook(TimerMediaHook::GifRect {
                        rect: area,
                        radius,
                        opacity: bmp_alpha,
                    })?;
                    draw_rounded_card(
                        c,
                        area,
                        radius,
                        Color::rgba(10, 10, 14, if is_pip { 0.14 } else { 0.44 }),
                        Color::TRANSPARENT,
                        0.0,
                    )?;
                } else if !is_pip && view.timer.phase() == SessionPhase::Idle {
                    media_hook(TimerMediaHook::GifRect {
                        rect: area,
                        radius,
                        opacity: opacity * 0.42,
                    })?;
                    draw_rounded_card(
                        c,
                        area,
                        radius,
                        Color::rgba(16, 16, 20, 0.36),
                        Color::TRANSPARENT,
                        0.0,
                    )?;
                }
                return Ok(());
            }
        }
    }

    // 2. YT Music Vinyl Record backdrop
    if view.config.ambient_mode == AmbientMode::YtMusic {
        if draw_full {
            let (vx, vy) = if !is_pip && view.timer.phase() == SessionPhase::Idle {
                (area.x + area.w * 0.5, area.y + area.h * 0.48)
            } else {
                (layout.gauge_cx, layout.gauge_cy)
            };
            let v_radius =
                (view.config.vinyl_size_px as f32 * 0.42).clamp(area.w * 0.44, area.h * 0.62);
            media_hook(TimerMediaHook::VinylClipped {
                area,
                radius,
                cx: vx,
                cy: vy,
                v_radius,
            })?;
            let veil_a = if is_pip { 0.14 } else { 0.24 };
            draw_rounded_card(
                c,
                area,
                radius,
                Color::rgba(10, 10, 14, veil_a),
                Color::TRANSPARENT,
                0.0,
            )?;
        } else if view.cover_bitmap.is_some() {
            let alpha = if is_pip { 0.45 } else { 0.24 };
            media_hook(TimerMediaHook::CoverRect {
                rect: area,
                radius,
                opacity: alpha,
            })?;
            draw_rounded_card(
                c,
                area,
                radius,
                Color::rgba(12, 12, 16, if is_pip { 0.34 } else { 0.52 }),
                Color::TRANSPARENT,
                0.0,
            )?;
        }
    }

    Ok(())
}

pub(super) fn draw_focus_ring(
    c: &mut dyn CanvasBackend,
    media_hook: &dyn Fn(TimerMediaHook) -> Result<()>,
    layout: &UiLayout,
    view: &RenderView<'_>,
    is_pip: bool,
) -> Result<()> {
    let cx = layout.gauge_cx;
    let cy = layout.gauge_cy;
    let r = layout.gauge_radius;
    let draw_full = view.config.gif_display_mode == GifDisplayMode::Full;
    let has_full_media = (view.config.ambient_mode == AmbientMode::Custom
        && draw_full
        && view.gif_anim.is_some())
        || (view.config.ambient_mode == AmbientMode::YtMusic && view.cover_bitmap.is_some());
    let stroke_w = if is_pip { 4.8 } else { 9.5 };

    let arc_ratio = if view.timer.phase() == SessionPhase::Idle {
        1.0
    } else {
        view.timer
            .smooth_remaining_fraction(std::time::Instant::now())
            .clamp(0.0, 1.0)
    };
    let progress_ratio = if view.timer.phase() == SessionPhase::Idle {
        0.25
    } else {
        (1.0 - arc_ratio).clamp(0.0, 1.0)
    };
    let glass_r = (r - stroke_w * 0.6).max(16.0);

    // Optional circular GIF, YT Music vinyl, or Sprout Plant Growth backdrop inside ring
    if view.config.ambient_mode == AmbientMode::Custom
        && view.config.gif_display_mode == GifDisplayMode::Circle
    {
        if let Some(anim) = view.gif_anim {
            if !anim.frames.is_empty() {
                let inner_r = (r - stroke_w * 0.65).max(16.0);
                let opacity = (view.config.gif_opacity as f32 / 100.0).clamp(0.15, 1.0);
                media_hook(TimerMediaHook::GifCircle {
                    cx,
                    cy,
                    radius: inner_r,
                    opacity,
                })?;
            }
        }
    } else if view.config.ambient_mode == AmbientMode::YtMusic && !draw_full {
        let inner_r = (r - stroke_w * 0.7).max(16.0);
        media_hook(TimerMediaHook::VinylCircle {
            cx,
            cy,
            radius: inner_r,
        })?;
    } else if view.config.ambient_mode == AmbientMode::Default {
        let inner_r = (r - stroke_w * 0.7).max(16.0);
        c.fill_circle(Point::new(cx, cy), inner_r, Color::rgba(18, 20, 26, 0.72))?;
        let growth = if view.timer.phase() == SessionPhase::Resting {
            1.0
        } else if view.timer.phase() == SessionPhase::Idle {
            0.62
        } else {
            progress_ratio
        };
        draw_sprout_plant(c, cx, cy, inner_r * 0.94, growth, view.plant_sway_phase)?;
    }

    // Translucent frosted accent disc inside gauge
    let is_wave = view.config.timer_theme == "wave";
    let is_hourglass = view.config.timer_theme == "hourglass";
    let disc_r = if is_wave { r } else { glass_r };
    if is_hourglass {
        // Hourglass has its own crisp tinted glass silhouette without outer dark disc
    } else if view.config.ambient_mode == AmbientMode::Default {
        c.fill_circle(
            Point::new(cx, cy),
            disc_r,
            Color::from_hex(view.effective_accent, 0.08),
        )?;
    } else if has_full_media {
        let base_alpha = if is_pip { 0.22 } else { 0.36 };
        let tint_alpha = if is_wave { 0.16 } else if is_pip { 0.16 } else { 0.14 };
        c.fill_circle(
            Point::new(cx, cy),
            disc_r,
            Color::rgba(16, 16, 20, base_alpha),
        )?;
        c.fill_circle(
            Point::new(cx, cy),
            disc_r,
            Color::from_hex(view.effective_accent, tint_alpha),
        )?;
    } else if is_pip {
        c.fill_circle(Point::new(cx, cy), disc_r, Color::rgba(18, 18, 22, 0.56))?;
        c.fill_circle(
            Point::new(cx, cy),
            disc_r,
            Color::from_hex(view.effective_accent, 0.22),
        )?;
    } else {
        c.fill_circle(Point::new(cx, cy), disc_r, Color::rgba(16, 16, 20, 0.54))?;
    }

    let arc_alpha = if is_pip && has_full_media { 0.88 } else { 0.96 };
    let ring_color = Color::from_hex(view.effective_accent, arc_alpha);

    match view.config.timer_theme.as_str() {
        "wave" => {
            draw_wave_fill(
                c,
                cx,
                cy,
                disc_r,
                progress_ratio,
                view.wave_phase,
                view.effective_accent,
            )?;
        }
        "hourglass" => {
            let flowing = view.timer.phase() != SessionPhase::Idle && view.timer.is_running();
            draw_hourglass_fill(
                c,
                cx,
                cy,
                r,
                progress_ratio,
                flowing,
                view.wave_phase,
                view.effective_accent,
            )?;
        }
        "blocks" => {
            draw_blocks_ring(c, cx, cy, r, stroke_w, arc_ratio, ring_color)?;
        }
        "dots" => {
            draw_dots_ring(c, cx, cy, r, stroke_w, arc_ratio, ring_color)?;
        }
        "orbit" => {
            let is_running = view.timer.phase() != SessionPhase::Idle && view.timer.is_running();
            draw_orbit_ring(
                c,
                cx,
                cy,
                r,
                arc_ratio,
                ring_color,
                view.effective_accent,
                view.wave_phase,
                is_running,
                is_pip,
            )?;
        }
        _ => {
            let track_alpha = if is_pip && has_full_media { 0.14 } else { 0.16 };
            c.stroke_circle(
                Point::new(cx, cy),
                r,
                Color::rgba(255, 255, 255, track_alpha),
                StrokeStyle::solid(stroke_w),
            )?;

            let tick_col = Color::rgba(255, 255, 255, 0.16);
            let tick_outer = r - stroke_w * 0.85;
            let tick_inner = tick_outer - if is_pip { 2.5 } else { 4.0 };
            for k in 0..60 {
                let a = (k as f32) * std::f32::consts::TAU / 60.0 - std::f32::consts::FRAC_PI_2;
                let len = if k % 5 == 0 { tick_inner - 1.2 } else { tick_inner };
                c.draw_line(
                    Point::new(cx + tick_outer * a.cos(), cy + tick_outer * a.sin()),
                    Point::new(cx + len * a.cos(), cy + len * a.sin()),
                    tick_col,
                    StrokeStyle::solid(if k % 5 == 0 { 1.1 } else { 0.7 }),
                )?;
            }

            draw_progress_arc(c, cx, cy, r, stroke_w, arc_ratio, ring_color)?;
        }
    }

    // Bold countdown time with strong 4-way black outline
    let peeking_stealth = view.config.stealth_hover_peek
        && view.hovered == Some(ControlId::BtnToggleStealthTimer);
    let show_digits = !view.config.stealth_active || peeking_stealth;
    if show_digits {
        let time_str = view.timer.formatted_time();
        let time_size = if is_pip { (r * 0.46).clamp(16.0, 32.0) } else { 40.0 };
        let label_size = if is_pip { (r * 0.145).clamp(6.8, 9.0) } else { 9.5 };
        let two_line_sub = !is_pip && view.timer.phase() == SessionPhase::Resting;
        let sub_text = if view.is_auto_paused {
            "AUTO-PAUSED"
        } else if view.timer.phase() != SessionPhase::Idle && !view.timer.is_running() {
            "PAUSED"
        } else if view.timer.phase() == SessionPhase::Resting {
            if is_pip { "BREAK" } else { "RESTING & STEP\nOUTSIDE" }
        } else {
            "REMAINING"
        };

        let vis_t = time_size * 0.72;
        let vis_l = if two_line_sub { label_size * 2.35 } else { label_size * 0.74 };
        let stack_gap = if is_pip { (r * 0.10).clamp(3.0, 5.5) } else { 6.0 };
        let stack_top = cy - (vis_t + stack_gap + vis_l) * 0.5;
        let digits_cy = stack_top + vis_t * 0.5 - time_size * 0.06;
        let time_rect_h = time_size * 1.15;
        draw_text_outline(
            c,
            &time_str,
            RectF {
                x: cx - r,
                y: digits_cy - time_rect_h * 0.5,
                w: r * 2.0,
                h: time_rect_h,
            },
            time_size,
            FontWeight::Bold,
            Color::rgba(255, 255, 255, 0.99),
            TextAlign::Center,
        )?;

        let sub_cy = stack_top + vis_t + stack_gap + vis_l * 0.5 - label_size * 0.06;
        let sub_rect_h = if two_line_sub {
            label_size * 2.8
        } else {
            (label_size * 1.6).max(11.0)
        };
        draw_text_outline_wrap(
            c,
            sub_text,
            RectF {
                x: cx - r * 0.85,
                y: sub_cy - sub_rect_h * 0.5,
                w: r * 1.7,
                h: sub_rect_h,
            },
            label_size,
            FontWeight::Bold,
            Color::rgba(245, 245, 250, 0.96),
            TextAlign::Center,
        )?;
    } else if view.is_auto_paused {
        let label_size = if is_pip { (r * 0.145).clamp(6.8, 9.0) } else { 9.5 };
        draw_text_outline_wrap(
            c,
            "AUTO-PAUSED",
            RectF { x: cx - r * 0.85, y: cy - 8.0, w: r * 1.7, h: 16.0 },
            label_size,
            FontWeight::Bold,
            Color::rgba(245, 245, 250, 0.96),
            TextAlign::Center,
        )?;
    }

    Ok(())
}

fn fill_circle_wave_band(
    c: &mut dyn CanvasBackend,
    cx: f32,
    cy: f32,
    radius: f32,
    surface_y: f32,
    amp: f32,
    cycles: f32,
    phase: f32,
    color: Color,
) -> Result<()> {
    let steps = 48usize;
    let mut segs = Vec::with_capacity(steps * 2 + 4);
    let x0 = cx - radius;
    let x1 = cx + radius;
    let mut started = false;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let px = x0 + (x1 - x0) * t;
        let dx = px - cx;
        let half_h = (radius * radius - dx * dx).max(0.0).sqrt();
        let top_lim = cy - half_h;
        let bot_lim = cy + half_h;
        let raw_y = surface_y + (t * std::f32::consts::TAU * cycles - phase).sin() * amp;
        let py = raw_y.clamp(top_lim, bot_lim);
        let p = Point::new(px, py);
        if !started {
            segs.push(PathSegment::MoveTo(p));
            started = true;
        } else {
            segs.push(PathSegment::LineTo(p));
        }
    }
    for i in (0..=steps).rev() {
        let t = i as f32 / steps as f32;
        let px = x0 + (x1 - x0) * t;
        let dx = px - cx;
        let half_h = (radius * radius - dx * dx).max(0.0).sqrt();
        segs.push(PathSegment::LineTo(Point::new(px, cy + half_h)));
    }
    segs.push(PathSegment::Close);
    c.fill_path(&segs, color)
}

fn draw_wave_fill(
    c: &mut dyn CanvasBackend,
    cx: f32,
    cy: f32,
    radius: f32,
    fill_ratio: f32,
    phase: f32,
    accent: &str,
) -> Result<()> {
    let water_y = (cy + radius) - (radius * 2.0) * fill_ratio.clamp(0.02, 0.98);
    let amp = (radius * 0.07).clamp(3.2, 7.2);
    let p_back = (phase * 4.1 + 1.8).rem_euclid(std::f32::consts::TAU);
    let p_front = (phase * 2.8).rem_euclid(std::f32::consts::TAU);
    fill_circle_wave_band(
        c,
        cx,
        cy,
        radius,
        water_y,
        amp * 0.9,
        1.75,
        p_back,
        Color::from_hex(accent, 0.40),
    )?;
    fill_circle_wave_band(
        c,
        cx,
        cy,
        radius,
        water_y,
        amp,
        1.5,
        p_front,
        Color::from_hex(accent, 0.82),
    )
}

fn fill_trapezoid_wave(
    c: &mut dyn CanvasBackend,
    cx: f32,
    s: f32,
    cy: f32,
    y_top_vy: f32,
    y_bot_vy: f32,
    half_w_at_vy: impl Fn(f32) -> f32,
    amp_vy: f32,
    cycles: f32,
    phase: f32,
    color: Color,
) -> Result<()> {
    if y_bot_vy <= y_top_vy + 0.5 {
        return Ok(());
    }
    let steps = 28usize;
    let hw_top = half_w_at_vy(y_top_vy).max(1.0);
    let hw_bot = half_w_at_vy(y_bot_vy).max(1.0);
    let mut segs = Vec::with_capacity(steps + 5);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let vx = (100.0 - hw_top) + (hw_top * 2.0) * t;
        let vy = (y_top_vy + (t * std::f32::consts::TAU * cycles - phase).sin() * amp_vy)
            .clamp(40.0, 160.0);
        let p = Point::new(cx + (vx - 100.0) * s, cy + (vy - 100.0) * s);
        if i == 0 {
            segs.push(PathSegment::MoveTo(p));
        } else {
            segs.push(PathSegment::LineTo(p));
        }
    }
    segs.push(PathSegment::LineTo(Point::new(
        cx + hw_bot * s,
        cy + (y_bot_vy - 100.0) * s,
    )));
    segs.push(PathSegment::LineTo(Point::new(
        cx - hw_bot * s,
        cy + (y_bot_vy - 100.0) * s,
    )));
    segs.push(PathSegment::Close);
    c.fill_path(&segs, color)
}

fn draw_hourglass_fill(
    c: &mut dyn CanvasBackend,
    cx: f32,
    cy: f32,
    radius: f32,
    progress_ratio: f32,
    flowing: bool,
    phase: f32,
    accent: &str,
) -> Result<()> {
    let s = radius / 76.0;
    let map = |vx: f32, vy: f32| Point::new(cx + (vx - 100.0) * s, cy + (vy - 100.0) * s);

    let top_segs = [
        PathSegment::MoveTo(map(50.0, 40.0)),
        PathSegment::LineTo(map(150.0, 40.0)),
        PathSegment::CubicTo {
            c1: map(150.0, 40.0),
            c2: map(120.0, 100.0),
            to: map(105.0, 100.0),
        },
        PathSegment::LineTo(map(95.0, 100.0)),
        PathSegment::CubicTo {
            c1: map(80.0, 100.0),
            c2: map(50.0, 40.0),
            to: map(50.0, 40.0),
        },
        PathSegment::Close,
    ];
    let bot_segs = [
        PathSegment::MoveTo(map(95.0, 100.0)),
        PathSegment::LineTo(map(105.0, 100.0)),
        PathSegment::CubicTo {
            c1: map(120.0, 100.0),
            c2: map(150.0, 160.0),
            to: map(150.0, 160.0),
        },
        PathSegment::LineTo(map(50.0, 160.0)),
        PathSegment::CubicTo {
            c1: map(50.0, 160.0),
            c2: map(80.0, 100.0),
            to: map(95.0, 100.0),
        },
        PathSegment::Close,
    ];

    let glass_bg = Color::rgba(12, 12, 16, 0.42);
    c.fill_path(&top_segs, glass_bg)?;
    c.fill_path(&bot_segs, glass_bg)?;

    let p = progress_ratio.clamp(0.0, 1.0);
    let amp_vy = 2.6f32;

    // 2. Top Sand draining from y=40 -> y=100
    let top_surface_vy = 40.0 + 60.0 * p;
    if p < 0.99 {
        let top_hw = |vy: f32| {
            let t = ((vy - 40.0) / 60.0).clamp(0.0, 1.0);
            50.0 * (1.0 - t) + 5.0 * t
        };
        fill_trapezoid_wave(
            c,
            cx,
            s,
            cy,
            top_surface_vy,
            100.0,
            top_hw,
            amp_vy * 0.85,
            1.6,
            phase + 1.5,
            Color::from_hex(accent, 0.36),
        )?;
        fill_trapezoid_wave(
            c,
            cx,
            s,
            cy,
            top_surface_vy,
            100.0,
            top_hw,
            amp_vy,
            1.4,
            phase,
            Color::from_hex(accent, 0.90),
        )?;
    }

    // 3. Bottom Sand filling from y=160 -> y=100
    let bot_surface_vy = 160.0 - 60.0 * p;
    if p > 0.01 {
        let bot_hw = |vy: f32| {
            let t = ((vy - 100.0) / 60.0).clamp(0.0, 1.0);
            5.0 * (1.0 - t) + 50.0 * t
        };
        fill_trapezoid_wave(
            c,
            cx,
            s,
            cy,
            bot_surface_vy,
            160.0,
            bot_hw,
            amp_vy * 0.85,
            1.6,
            -phase + 1.2,
            Color::from_hex(accent, 0.35),
        )?;
        fill_trapezoid_wave(
            c,
            cx,
            s,
            cy,
            bot_surface_vy,
            160.0,
            bot_hw,
            amp_vy,
            1.4,
            -phase,
            Color::from_hex(accent, 0.88),
        )?;
    }

    // 4. Flowing wave stream down from neck to bottom sand
    if flowing && p < 0.985 {
        let end_y = map(100.0, bot_surface_vy.max(102.0)).y;
        let start_y = map(100.0, 100.0).y;
        let segs_cnt = 12usize;
        let mut stream_segs = Vec::with_capacity(segs_cnt + 1);
        stream_segs.push(PathSegment::MoveTo(Point::new(cx, start_y)));
        for i in 1..=segs_cnt {
            let t = i as f32 / segs_cnt as f32;
            let py = start_y + (end_y - start_y) * t;
            let wobble = (t * std::f32::consts::TAU * 2.0 - phase * 2.4).sin() * (1.4 * s);
            stream_segs.push(PathSegment::LineTo(Point::new(cx + wobble, py)));
        }
        c.stroke_path(
            &stream_segs,
            Color::from_hex(accent, 0.88),
            StrokeStyle::round((2.2 * s).clamp(1.2, 2.8)),
        )?;
    }

    // 5. Crisp glass silhouette outline + top/bottom caps
    let frame_col = Color::from_hex(accent, 0.92);
    let cap_rim_col = Color::rgba(255, 255, 255, 0.55);
    let stroke_w = (2.2 * s).max(1.4);
    c.stroke_path(&top_segs, frame_col, StrokeStyle::solid(stroke_w))?;
    c.stroke_path(&bot_segs, frame_col, StrokeStyle::solid(stroke_w))?;
    for cap_y in [34.0f32, 158.0f32] {
        let p0 = map(42.0, cap_y);
        let p1 = map(158.0, cap_y + 8.0);
        let cr = Rect::new(p0.x, p0.y, p1.x - p0.x, p1.y - p0.y);
        c.fill_rounded_rect(cr, 4.0 * s, frame_col)?;
        c.stroke_rounded_rect(
            cr,
            4.0 * s,
            cap_rim_col,
            StrokeStyle::solid((1.2 * s).max(0.8)),
        )?;
    }

    Ok(())
}

fn draw_blocks_ring(
    c: &mut dyn CanvasBackend,
    cx: f32,
    cy: f32,
    r: f32,
    stroke_w: f32,
    ratio: f32,
    color: Color,
) -> Result<()> {
    let total = 24usize;
    let lit = ((total as f32) * ratio).ceil() as usize;
    let track_col = Color::rgba(255, 255, 255, 0.14);
    let step_deg = 360.0 / total as f32;
    let gap_deg = step_deg * 0.28;
    for i in 0..total {
        let start_deg = i as f32 * step_deg + gap_deg * 0.5;
        let sweep_deg = step_deg - gap_deg;
        let col = if i < lit { color } else { track_col };
        c.draw_arc(
            Point::new(cx, cy),
            r,
            start_deg,
            sweep_deg,
            col,
            StrokeStyle::solid(stroke_w * 0.92),
        )?;
    }
    Ok(())
}

fn draw_dots_ring(
    c: &mut dyn CanvasBackend,
    cx: f32,
    cy: f32,
    r: f32,
    stroke_w: f32,
    ratio: f32,
    color: Color,
) -> Result<()> {
    let total = 20usize;
    let lit = ((total as f32) * ratio).ceil() as usize;
    let track_col = Color::rgba(255, 255, 255, 0.16);
    let dot_r = (stroke_w * 0.52).clamp(2.4, 5.2);
    for i in 0..total {
        let a = -std::f32::consts::FRAC_PI_2 + (i as f32 / total as f32) * std::f32::consts::TAU;
        let col = if i < lit { color } else { track_col };
        c.fill_circle(Point::new(cx + r * a.cos(), cy + r * a.sin()), dot_r, col)?;
    }
    Ok(())
}

fn draw_orbit_ring(
    c: &mut dyn CanvasBackend,
    cx: f32,
    cy: f32,
    r: f32,
    ratio: f32,
    color: Color,
    accent: &str,
    wave_phase: f32,
    is_running: bool,
    is_pip: bool,
) -> Result<()> {
    let orbit_w = if is_pip { 2.2 } else { 3.2 };

    c.stroke_circle(
        Point::new(cx, cy),
        r,
        Color::rgba(255, 255, 255, 0.13),
        StrokeStyle::solid(orbit_w),
    )?;

    let guide_r = (r - orbit_w * 2.2).max(10.0);
    c.stroke_circle(
        Point::new(cx, cy),
        guide_r,
        Color::rgba(255, 255, 255, 0.05),
        StrokeStyle::solid(0.8),
    )?;

    let node_col = Color::rgba(255, 255, 255, 0.22);
    let node_r = if is_pip { 1.2 } else { 1.6 };
    for k in 0..4 {
        let a = -std::f32::consts::FRAC_PI_2 + (k as f32) * std::f32::consts::FRAC_PI_2;
        c.fill_circle(Point::new(cx + r * a.cos(), cy + r * a.sin()), node_r, node_col)?;
    }

    draw_progress_arc(c, cx, cy, r, orbit_w, ratio, color)?;

    let angle = if is_running {
        -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * ratio.clamp(0.0, 1.0)
    } else if ratio >= 0.999 {
        -std::f32::consts::FRAC_PI_2 + (wave_phase * 0.35).sin() * 0.15
    } else {
        -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * ratio.clamp(0.0, 1.0)
    };

    let px = cx + r * angle.cos();
    let py = cy + r * angle.sin();
    let p = Point::new(px, py);

    c.fill_circle(
        p,
        if is_pip { 6.0 } else { 8.8 },
        Color::from_hex(accent, 0.28),
    )?;
    c.fill_circle(
        p,
        if is_pip { 3.8 } else { 5.6 },
        Color::from_hex(accent, 0.70),
    )?;
    c.fill_circle(
        p,
        if is_pip { 2.2 } else { 3.4 },
        Color::rgba(255, 255, 255, 0.98),
    )
}

/// Renders the animated ceramic-pot Sprout Plant Growth illustration inside `[0..100]` space.
fn draw_sprout_plant(
    c: &mut dyn CanvasBackend,
    cx: f32,
    cy: f32,
    radius: f32,
    progress: f32,
    sway_phase: f32,
) -> Result<()> {
    let scale = (radius * 2.0) / 100.0;
    let ox = cx - 50.0 * scale;
    let oy = cy - 48.0 * scale;
    let map = |vx: f32, vy: f32| Point::new(ox + vx * scale, oy + vy * scale);
    let p = progress.clamp(0.0, 1.0);
    let sway = sway_phase.sin() * (2.6 * (0.35 + 0.65 * p));

    // 1. Ceramic Pot
    let pot_segs = [
        PathSegment::MoveTo(map(14.5, 60.0)),
        PathSegment::CubicTo {
            c1: map(14.5, 85.0),
            c2: map(33.0, 95.0),
            to: map(50.0, 95.0),
        },
        PathSegment::CubicTo {
            c1: map(67.0, 95.0),
            c2: map(85.5, 85.0),
            to: map(85.5, 60.0),
        },
        PathSegment::Close,
    ];
    c.fill_path(&pot_segs, Color::rgba(37, 99, 235, 0.96))?;
    c.fill_circle(
        map(50.0, 60.0),
        35.5 * scale,
        Color::rgba(29, 78, 216, 0.98),
    )?;
    c.fill_circle(
        map(50.0, 60.5),
        31.0 * scale,
        Color::rgba(62, 39, 35, 0.96),
    )?;

    // 2. Curved Green Stem
    let stem_h = (6.0 + 36.0 * p.powf(0.85)).clamp(4.0, 42.0);
    let tip_vx = 50.0 + sway * 0.9;
    let tip_vy = 60.5 - stem_h;
    let tip = map(tip_vx, tip_vy);
    let stem_segs = [
        PathSegment::MoveTo(tip),
        PathSegment::CubicTo {
            c1: map(50.0 + sway * 0.5, 60.5 - stem_h * 0.55),
            c2: map(50.0 + sway * 0.2, 60.5 - stem_h * 0.25),
            to: map(50.0, 60.5),
        },
    ];
    c.stroke_path(
        &stem_segs,
        Color::rgba(22, 163, 74, 0.98),
        StrokeStyle::round((3.4 * scale).max(1.8)),
    )?;

    // 3. Left & Right Leaves + Optional Bloom
    let leaf_scale = (0.28 + 0.72 * ((p - 0.08) / 0.82).clamp(0.0, 1.0)).clamp(0.22, 1.0);
    let sway_pt = |vx: f32, vy: f32| -> Point {
        let lift = (60.5 - vy).max(0.0) / 42.0;
        map(vx + sway * lift, vy)
    };
    let light_leaf = Color::rgba(74, 222, 128, 0.96);
    let dark_leaf = Color::rgba(22, 163, 74, 0.98);

    for side in [-1.0f32, 1.0f32] {
        let ax = tip_vx;
        let ay = tip_vy + 3.0;
        let tip_lx = ax + side * 24.0 * leaf_scale;
        let tip_ly = ay - 14.0 * leaf_scale;
        let lerp_pt = |fx: f32, fy: f32| sway_pt(ax + side * fx * leaf_scale, ay + fy * leaf_scale);

        let top_segs = [
            PathSegment::MoveTo(sway_pt(ax, ay)),
            PathSegment::CubicTo {
                c1: lerp_pt(6.0, -14.0),
                c2: lerp_pt(18.0, -18.0),
                to: sway_pt(tip_lx, tip_ly),
            },
            PathSegment::CubicTo {
                c1: lerp_pt(16.0, -7.0),
                c2: lerp_pt(8.0, -2.0),
                to: sway_pt(ax, ay),
            },
            PathSegment::Close,
        ];
        c.fill_path(&top_segs, light_leaf)?;

        let bot_segs = [
            PathSegment::MoveTo(sway_pt(ax, ay)),
            PathSegment::CubicTo {
                c1: lerp_pt(8.0, -2.0),
                c2: lerp_pt(16.0, -7.0),
                to: sway_pt(tip_lx, tip_ly),
            },
            PathSegment::CubicTo {
                c1: lerp_pt(18.0, 2.0),
                c2: lerp_pt(9.0, 5.0),
                to: sway_pt(ax, ay),
            },
            PathSegment::Close,
        ];
        c.fill_path(&bot_segs, dark_leaf)?;
    }

    if p > 0.72 {
        let bloom = ((p - 0.72) / 0.28).clamp(0.0, 1.0);
        let fpt = map(tip_vx, tip_vy - 3.0 * bloom);
        c.fill_circle(fpt, 8.5 * scale * bloom, Color::rgba(245, 158, 11, 0.38 * bloom))?;
        c.fill_circle(fpt, 4.8 * scale * bloom, Color::rgba(251, 191, 36, 0.98 * bloom))?;
        c.fill_circle(fpt, 2.1 * scale * bloom, Color::rgba(239, 68, 68, 0.98 * bloom))?;
    }

    Ok(())
}
