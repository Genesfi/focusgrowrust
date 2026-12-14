use anyhow::Result;
use focusgrow_core::{AmbientMode, GifDisplayMode, SessionPhase};
use focusgrow_gfx::dcomp::{hex_color, rgba};
use focusgrow_gfx::draw_vinyl_disc;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW,
    D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D_SIZE_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1Factory1, ID2D1Geometry, ID2D1PathGeometry1,
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_SMALL, D2D1_ELLIPSE,
    D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1, D2D1_ROUNDED_RECT,
    D2D1_SWEEP_DIRECTION_CLOCKWISE,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, DWRITE_FONT_WEIGHT_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER,
};
use windows_numerics::Matrix3x2;

use super::primitives::{
    create_round_stroke_style, draw_cover_bitmap_circle, draw_cover_bitmap_rounded,
    draw_progress_arc, draw_rounded_card, draw_text_outline, draw_text_outline_wrap, pt,
};
use super::types::{ControlId, RectF, RenderView, UiLayout};

pub(super) fn draw_backdrop_media(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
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
                let bmp = &anim.frames[view.gif_frame_index % anim.frames.len()].bitmap;
                if draw_full {
                    let bmp_alpha = if is_pip { (opacity * 0.92).clamp(0.25, 0.96) } else { opacity * 0.72 };
                    draw_cover_bitmap_rounded(dc, factory, bmp, area, radius, bmp_alpha)?;
                    draw_rounded_card(dc, area, radius, rgba(10, 10, 14, if is_pip { 0.14 } else { 0.44 }), rgba(0, 0, 0, 0.0), 0.0)?;
                } else if !is_pip && view.timer.phase() == SessionPhase::Idle {
                    // Subtle full backdrop when Dashboard is Idle so uploaded GIF is visible behind setup boxes
                    draw_cover_bitmap_rounded(dc, factory, bmp, area, radius, opacity * 0.42)?;
                    draw_rounded_card(dc, area, radius, rgba(16, 16, 20, 0.36), rgba(0, 0, 0, 0.0), 0.0)?;
                }
                return Ok(());
            }
        }
    }

    // 2. YT Music Vinyl Record backdrop (Full Panel Fill renders giant spinning vinyl disc behind gauge)
    if view.config.ambient_mode == AmbientMode::YtMusic {
        if draw_full {
            let rr_geo = unsafe {
                factory.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT {
                    rect: area.to_d2d(),
                    radiusX: radius,
                    radiusY: radius,
                })
            }?;
            let mask: ID2D1Geometry = rr_geo.into();
            let params = D2D1_LAYER_PARAMETERS1 {
                contentBounds: area.to_d2d(),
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
            let (vx, vy) = if !is_pip && view.timer.phase() == SessionPhase::Idle {
                (area.x + area.w * 0.5, area.y + area.h * 0.48)
            } else {
                (layout.gauge_cx, layout.gauge_cy)
            };
            let v_radius = (view.config.vinyl_size_px as f32 * 0.42).clamp(area.w * 0.44, area.h * 0.62);
            let _ = draw_vinyl_disc(
                dc,
                vx,
                vy,
                v_radius,
                view.in_card_vinyl_angle,
                view.cover_bitmap,
                view.config.show_vinyl_spindle,
                view.effective_accent,
            );
            let veil_a = if is_pip { 0.14 } else { 0.24 };
            draw_rounded_card(dc, area, radius, rgba(10, 10, 14, veil_a), rgba(0, 0, 0, 0.0), 0.0)?;
            unsafe {
                dc.PopLayer();
                drop(core::mem::ManuallyDrop::into_inner(params.geometricMask));
            }
        } else if let Some(cover) = view.cover_bitmap {
            let alpha = if is_pip { 0.45 } else { 0.24 };
            draw_cover_bitmap_rounded(dc, factory, cover, area, radius, alpha)?;
            draw_rounded_card(dc, area, radius, rgba(12, 12, 16, if is_pip { 0.34 } else { 0.52 }), rgba(0, 0, 0, 0.0), 0.0)?;
        }
    }

    let _ = layout;
    Ok(())
}

pub(super) fn draw_focus_ring(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    dwrite: &IDWriteFactory,
    layout: &UiLayout,
    view: &RenderView<'_>,
    is_pip: bool,
) -> Result<()> {
    let cx = layout.gauge_cx;
    let cy = layout.gauge_cy;
    let r = layout.gauge_radius;
    let draw_full = view.config.gif_display_mode == GifDisplayMode::Full;
    let has_full_media = (view.config.ambient_mode == AmbientMode::Custom && draw_full && view.gif_anim.is_some())
        || (view.config.ambient_mode == AmbientMode::YtMusic && view.cover_bitmap.is_some());
    let stroke_w = if is_pip { 4.8 } else { 9.5 };

    let arc_ratio = if view.timer.phase() == SessionPhase::Idle {
        1.0
    } else {
        view.timer.smooth_remaining_fraction(std::time::Instant::now()).clamp(0.0, 1.0)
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
                let bmp = &anim.frames[view.gif_frame_index % anim.frames.len()].bitmap;
                let inner_r = (r - stroke_w * 0.65).max(16.0);
                let opacity = (view.config.gif_opacity as f32 / 100.0).clamp(0.15, 1.0);
                draw_cover_bitmap_circle(dc, factory, bmp, cx, cy, inner_r, opacity)?;
            }
        }
    } else if view.config.ambient_mode == AmbientMode::YtMusic && !draw_full {
        let inner_r = (r - stroke_w * 0.7).max(16.0);
        let _ = draw_vinyl_disc(
            dc,
            cx,
            cy,
            inner_r,
            view.in_card_vinyl_angle,
            view.cover_bitmap,
            view.config.show_vinyl_spindle,
            view.effective_accent,
        );
    } else if view.config.ambient_mode == AmbientMode::Default {
        let inner_r = (r - stroke_w * 0.7).max(16.0);
        let base_b = unsafe { dc.CreateSolidColorBrush(&rgba(18, 20, 26, 0.72), None) }?;
        unsafe {
            dc.FillEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: inner_r, radiusY: inner_r }, &base_b);
        }
        let growth = if view.timer.phase() == SessionPhase::Resting {
            1.0
        } else if view.timer.phase() == SessionPhase::Idle {
            0.62
        } else {
            progress_ratio
        };
        draw_sprout_plant(dc, factory, cx, cy, inner_r * 0.94, growth, view.plant_sway_phase)?;
    }

    // Translucent frosted accent disc inside gauge matching WebView2 screenshots
    let is_wave = view.config.timer_theme == "wave";
    let is_hourglass = view.config.timer_theme == "hourglass";
    let disc_r = if is_wave { r } else { glass_r };
    if is_hourglass {
        // Hourglass has its own crisp tinted glass silhouette without outer dark disc
    } else if view.config.ambient_mode == AmbientMode::Default {
        let soft_tint = unsafe { dc.CreateSolidColorBrush(&hex_color(view.effective_accent, 0.08), None) }?;
        unsafe {
            dc.FillEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: disc_r, radiusY: disc_r }, &soft_tint);
        }
    } else if has_full_media {
        let base_alpha = if is_pip { 0.22 } else { 0.36 };
        let tint_alpha = if is_wave { 0.16 } else if is_pip { 0.16 } else { 0.14 };
        let base_veil = unsafe { dc.CreateSolidColorBrush(&rgba(16, 16, 20, base_alpha), None) }?;
        let accent_veil = unsafe { dc.CreateSolidColorBrush(&hex_color(view.effective_accent, tint_alpha), None) }?;
        unsafe {
            dc.FillEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: disc_r, radiusY: disc_r }, &base_veil);
            dc.FillEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: disc_r, radiusY: disc_r }, &accent_veil);
        }
    } else if is_pip {
        let tint_b = unsafe { dc.CreateSolidColorBrush(&hex_color(view.effective_accent, 0.22), None) }?;
        let base_b = unsafe { dc.CreateSolidColorBrush(&rgba(18, 18, 22, 0.56), None) }?;
        unsafe {
            dc.FillEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: disc_r, radiusY: disc_r }, &base_b);
            dc.FillEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: disc_r, radiusY: disc_r }, &tint_b);
        }
    } else {
        let glass_brush = unsafe { dc.CreateSolidColorBrush(&rgba(16, 16, 20, 0.54), None) }?;
        unsafe {
            dc.FillEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: disc_r, radiusY: disc_r }, &glass_brush);
        }
    }
    let arc_alpha = if is_pip && has_full_media { 0.88 } else { 0.96 };
    let ring_color = hex_color(view.effective_accent, arc_alpha);

    match view.config.timer_theme.as_str() {
        "wave" => {
            draw_wave_fill(dc, factory, cx, cy, disc_r, progress_ratio, view.wave_phase, view.effective_accent)?;
        }
        "hourglass" => {
            let flowing = view.timer.phase() != SessionPhase::Idle && view.timer.is_running();
            draw_hourglass_fill(dc, factory, cx, cy, r, progress_ratio, flowing, view.wave_phase, view.effective_accent)?;
        }
        "blocks" => {
            draw_blocks_ring(dc, factory, cx, cy, r, stroke_w, arc_ratio, ring_color)?;
        }
        "dots" => {
            draw_dots_ring(dc, cx, cy, r, stroke_w, arc_ratio, ring_color)?;
        }
        "orbit" => {
            let is_running = view.timer.phase() != SessionPhase::Idle && view.timer.is_running();
            draw_orbit_ring(
                dc,
                factory,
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
            let track_brush = unsafe { dc.CreateSolidColorBrush(&rgba(255, 255, 255, track_alpha), None) }?;
            unsafe {
                dc.DrawEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: r, radiusY: r }, &track_brush, stroke_w, None);
            }

            let tick_brush = unsafe { dc.CreateSolidColorBrush(&rgba(255, 255, 255, 0.16), None) }?;
            let tick_outer = r - stroke_w * 0.85;
            let tick_inner = tick_outer - if is_pip { 2.5 } else { 4.0 };
            unsafe {
                for k in 0..60 {
                    let a = (k as f32) * std::f32::consts::TAU / 60.0 - std::f32::consts::FRAC_PI_2;
                    let len = if k % 5 == 0 { tick_inner - 1.2 } else { tick_inner };
                    dc.DrawLine(
                        pt(cx + tick_outer * a.cos(), cy + tick_outer * a.sin()),
                        pt(cx + len * a.cos(), cy + len * a.sin()),
                        &tick_brush,
                        if k % 5 == 0 { 1.1 } else { 0.7 },
                        None,
                    );
                }
            }

            draw_progress_arc(dc, factory, cx, cy, r, stroke_w, arc_ratio, ring_color)?;
        }
    }

    // Bold countdown time with strong 4-way black outline + shadow matching WebView2
    // Stealth Mode hides digits on click and peeks back when hovering timer gauge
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

        // Vertically center the combined [digits + gap + sub_text] visual ink stack on cy
        let vis_t = time_size * 0.72;
        let vis_l = if two_line_sub { label_size * 2.35 } else { label_size * 0.74 };
        let stack_gap = if is_pip { (r * 0.10).clamp(3.0, 5.5) } else { 6.0 };
        let stack_top = cy - (vis_t + stack_gap + vis_l) * 0.5;
        let digits_cy = stack_top + vis_t * 0.5 - time_size * 0.06;
        let time_rect_h = time_size * 1.15;
        draw_text_outline(
            dc,
            dwrite,
            &time_str,
            RectF {
                x: cx - r,
                y: digits_cy - time_rect_h * 0.5,
                w: r * 2.0,
                h: time_rect_h,
            },
            time_size,
            DWRITE_FONT_WEIGHT_BOLD,
            rgba(255, 255, 255, 0.99),
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;

        let sub_cy = stack_top + vis_t + stack_gap + vis_l * 0.5 - label_size * 0.06;
        let sub_rect_h = if two_line_sub { label_size * 2.8 } else { (label_size * 1.6).max(11.0) };
        draw_text_outline_wrap(
            dc,
            dwrite,
            sub_text,
            RectF {
                x: cx - r * 0.85,
                y: sub_cy - sub_rect_h * 0.5,
                w: r * 1.7,
                h: sub_rect_h,
            },
            label_size,
            DWRITE_FONT_WEIGHT_BOLD,
            rgba(245, 245, 250, 0.96),
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
    } else if view.is_auto_paused {
        let label_size = if is_pip { (r * 0.145).clamp(6.8, 9.0) } else { 9.5 };
        draw_text_outline_wrap(
            dc,
            dwrite,
            "AUTO-PAUSED",
            RectF { x: cx - r * 0.85, y: cy - 8.0, w: r * 1.7, h: 16.0 },
            label_size,
            DWRITE_FONT_WEIGHT_BOLD,
            rgba(245, 245, 250, 0.96),
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
    }

    Ok(())
}

fn fill_clipped_wave_band(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    x0: f32,
    x1: f32,
    surface_y: f32,
    bottom_y: f32,
    amp: f32,
    cycles: f32,
    phase: f32,
    color: D2D1_COLOR_F,
) -> Result<()> {
    let path: ID2D1PathGeometry1 = unsafe { factory.CreatePathGeometry() }?;
    let sink = unsafe { path.Open() }?;
    let steps = 48usize;
    unsafe {
        sink.BeginFigure(pt(x0, bottom_y), D2D1_FIGURE_BEGIN_FILLED);
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let px = x0 + (x1 - x0) * t;
            let py = surface_y + (t * std::f32::consts::TAU * cycles - phase).sin() * amp;
            sink.AddLine(pt(px, py));
        }
        sink.AddLine(pt(x1, bottom_y));
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
    }
    let brush = unsafe { dc.CreateSolidColorBrush(&color, None) }?;
    unsafe {
        dc.FillGeometry(&path, &brush, None);
    }
    Ok(())
}

fn draw_wave_fill(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    cx: f32,
    cy: f32,
    radius: f32,
    fill_ratio: f32,
    phase: f32,
    accent: &str,
) -> Result<()> {
    let geo = unsafe {
        factory.CreateEllipseGeometry(&D2D1_ELLIPSE {
            point: pt(cx, cy),
            radiusX: radius,
            radiusY: radius,
        })
    }?;
    let bounds = RectF {
        x: cx - radius,
        y: cy - radius,
        w: radius * 2.0,
        h: radius * 2.0,
    };
    let mask: ID2D1Geometry = geo.into();
    let params = D2D1_LAYER_PARAMETERS1 {
        contentBounds: bounds.to_d2d(),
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

    let water_y = (cy + radius) - (radius * 2.0) * fill_ratio.clamp(0.02, 0.98);
    let amp = (radius * 0.07).clamp(3.2, 7.2);
    let x0 = cx - radius - 2.0;
    let x1 = cx + radius + 2.0;
    let bottom_y = cy + radius + 4.0;
    let p_back = (phase * 4.1 + 1.8).rem_euclid(std::f32::consts::TAU);
    let p_front = (phase * 2.8).rem_euclid(std::f32::consts::TAU);
    let _ = fill_clipped_wave_band(
        dc,
        factory,
        x0,
        x1,
        water_y,
        bottom_y,
        amp * 0.9,
        1.75,
        p_back,
        hex_color(accent, 0.40),
    );
    let _ = fill_clipped_wave_band(
        dc,
        factory,
        x0,
        x1,
        water_y,
        bottom_y,
        amp,
        1.5,
        p_front,
        hex_color(accent, 0.82),
    );

    unsafe {
        dc.PopLayer();
        drop(core::mem::ManuallyDrop::into_inner(params.geometricMask));
    }
    Ok(())
}

fn draw_hourglass_fill(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    cx: f32,
    cy: f32,
    radius: f32,
    progress_ratio: f32,
    flowing: bool,
    phase: f32,
    accent: &str,
) -> Result<()> {
    // Map WebView2 SVG [0..200] coordinates cleanly around (cx, cy) with 76 -> radius
    let s = radius / 76.0;
    let map = |vx: f32, vy: f32| pt(cx + (vx - 100.0) * s, cy + (vy - 100.0) * s);

    // 1. Glass bulb geometries matching ui/index.html lines 346-353
    let top_geo: ID2D1PathGeometry1 = unsafe { factory.CreatePathGeometry() }?;
    let ts = unsafe { top_geo.Open() }?;
    unsafe {
        ts.BeginFigure(map(50.0, 40.0), D2D1_FIGURE_BEGIN_FILLED);
        ts.AddLine(map(150.0, 40.0));
        ts.AddBezier(&D2D1_BEZIER_SEGMENT { point1: map(150.0, 40.0), point2: map(120.0, 100.0), point3: map(105.0, 100.0) });
        ts.AddLine(map(95.0, 100.0));
        ts.AddBezier(&D2D1_BEZIER_SEGMENT { point1: map(80.0, 100.0), point2: map(50.0, 40.0), point3: map(50.0, 40.0) });
        ts.EndFigure(D2D1_FIGURE_END_CLOSED);
        ts.Close()?;
    }

    let bot_geo: ID2D1PathGeometry1 = unsafe { factory.CreatePathGeometry() }?;
    let bs = unsafe { bot_geo.Open() }?;
    unsafe {
        bs.BeginFigure(map(95.0, 100.0), D2D1_FIGURE_BEGIN_FILLED);
        bs.AddLine(map(105.0, 100.0));
        bs.AddBezier(&D2D1_BEZIER_SEGMENT { point1: map(120.0, 100.0), point2: map(150.0, 160.0), point3: map(150.0, 160.0) });
        bs.AddLine(map(50.0, 160.0));
        bs.AddBezier(&D2D1_BEZIER_SEGMENT { point1: map(50.0, 160.0), point2: map(80.0, 100.0), point3: map(95.0, 100.0) });
        bs.EndFigure(D2D1_FIGURE_END_CLOSED);
        bs.Close()?;
    }

    // Glass interior tint
    let glass_bg = unsafe { dc.CreateSolidColorBrush(&rgba(12, 12, 16, 0.42), None) }?;
    unsafe {
        dc.FillGeometry(&top_geo, &glass_bg, None);
        dc.FillGeometry(&bot_geo, &glass_bg, None);
    }

    let p = progress_ratio.clamp(0.0, 1.0);
    let x0 = cx - 56.0 * s;
    let x1 = cx + 56.0 * s;
    let amp = (3.6 * s).clamp(2.0, 4.5);

    // 2. Top Sand draining from y=40 -> y=100
    let top_surface_vy = 40.0 + 60.0 * p;
    if p < 0.99 {
        let top_bounds = RectF {
            x: cx - 54.0 * s,
            y: cy - 62.0 * s,
            w: 108.0 * s,
            h: 64.0 * s,
        };
        let top_mask: ID2D1Geometry = top_geo.clone().into();
        let top_params = D2D1_LAYER_PARAMETERS1 {
            contentBounds: top_bounds.to_d2d(),
            geometricMask: core::mem::ManuallyDrop::new(Some(top_mask)),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: 1.0,
            opacityBrush: core::mem::ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        unsafe { dc.PushLayer(&top_params, None); }
        let sy = map(100.0, top_surface_vy).Y;
        let neck_y = map(100.0, 102.0).Y;
        let _ = fill_clipped_wave_band(dc, factory, x0, x1, sy, neck_y, amp * 0.85, 1.6, phase + 1.5, hex_color(accent, 0.36));
        let _ = fill_clipped_wave_band(dc, factory, x0, x1, sy, neck_y, amp, 1.4, phase, hex_color(accent, 0.90));
        unsafe {
            dc.PopLayer();
            drop(core::mem::ManuallyDrop::into_inner(top_params.geometricMask));
        }
    }

    // 3. Bottom Sand filling from y=160 -> y=100
    let bot_surface_vy = 160.0 - 60.0 * p;
    if p > 0.01 {
        let bot_bounds = RectF {
            x: cx - 54.0 * s,
            y: cy - 2.0 * s,
            w: 108.0 * s,
            h: 64.0 * s,
        };
        let bot_mask: ID2D1Geometry = bot_geo.clone().into();
        let bot_params = D2D1_LAYER_PARAMETERS1 {
            contentBounds: bot_bounds.to_d2d(),
            geometricMask: core::mem::ManuallyDrop::new(Some(bot_mask)),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: 1.0,
            opacityBrush: core::mem::ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        unsafe { dc.PushLayer(&bot_params, None); }
        let sy = map(100.0, bot_surface_vy).Y;
        let floor_y = map(100.0, 162.0).Y;
        let _ = fill_clipped_wave_band(dc, factory, x0, x1, sy, floor_y, amp * 0.85, 1.6, -phase + 1.2, hex_color(accent, 0.35));
        let _ = fill_clipped_wave_band(dc, factory, x0, x1, sy, floor_y, amp, 1.4, -phase, hex_color(accent, 0.88));
        unsafe {
            dc.PopLayer();
            drop(core::mem::ManuallyDrop::into_inner(bot_params.geometricMask));
        }
    }

    // 4. Flowing wave stream down from neck to bottom sand
    if flowing && p < 0.985 {
        let stream_b = unsafe { dc.CreateSolidColorBrush(&hex_color(accent, 0.88), None) }?;
        let end_y = map(100.0, bot_surface_vy.max(102.0)).Y;
        let start_y = map(100.0, 100.0).Y;
        let segs = 12usize;
        let path: ID2D1PathGeometry1 = unsafe { factory.CreatePathGeometry() }?;
        let ss = unsafe { path.Open() }?;
        unsafe {
            ss.BeginFigure(pt(cx, start_y), D2D1_FIGURE_BEGIN_HOLLOW);
            for i in 1..=segs {
                let t = i as f32 / segs as f32;
                let py = start_y + (end_y - start_y) * t;
                let wobble = (t * std::f32::consts::TAU * 2.0 - phase * 2.4).sin() * (1.4 * s);
                ss.AddLine(pt(cx + wobble, py));
            }
            ss.EndFigure(D2D1_FIGURE_END_OPEN);
            ss.Close()?;
            let style = create_round_stroke_style(factory)?;
            dc.DrawGeometry(&path, &stream_b, (2.2 * s).clamp(1.2, 2.8), &style);
        }
    }

    // 5. Crisp glass silhouette outline + top/bottom wooden/accent caps
    let frame_b = unsafe { dc.CreateSolidColorBrush(&hex_color(accent, 0.92), None) }?;
    let cap_rim_b = unsafe { dc.CreateSolidColorBrush(&rgba(255, 255, 255, 0.55), None) }?;
    unsafe {
        dc.DrawGeometry(&top_geo, &frame_b, (2.2 * s).max(1.4), None);
        dc.DrawGeometry(&bot_geo, &frame_b, (2.2 * s).max(1.4), None);
    }
    for cap_y in [34.0f32, 158.0f32] {
        let p0 = map(42.0, cap_y);
        let p1 = map(158.0, cap_y + 8.0);
        let cr = RectF { x: p0.X, y: p0.Y, w: p1.X - p0.X, h: p1.Y - p0.Y };
        let rr = D2D1_ROUNDED_RECT { rect: cr.to_d2d(), radiusX: 4.0 * s, radiusY: 4.0 * s };
        unsafe {
            dc.FillRoundedRectangle(&rr, &frame_b);
            dc.DrawRoundedRectangle(&rr, &cap_rim_b, (1.2 * s).max(0.8), None);
        }
    }

    Ok(())
}

fn draw_blocks_ring(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    cx: f32,
    cy: f32,
    r: f32,
    stroke_w: f32,
    ratio: f32,
    color: D2D1_COLOR_F,
) -> Result<()> {
    let total = 24usize;
    let lit = ((total as f32) * ratio).ceil() as usize;
    let track_brush = unsafe { dc.CreateSolidColorBrush(&rgba(255, 255, 255, 0.14), None) }?;
    let lit_brush = unsafe { dc.CreateSolidColorBrush(&color, None) }?;
    let step = std::f32::consts::TAU / total as f32;
    let gap = step * 0.28;
    for i in 0..total {
        let a0 = -std::f32::consts::FRAC_PI_2 + i as f32 * step + gap * 0.5;
        let a1 = -std::f32::consts::FRAC_PI_2 + (i + 1) as f32 * step - gap * 0.5;
        let p0 = pt(cx + r * a0.cos(), cy + r * a0.sin());
        let p1 = pt(cx + r * a1.cos(), cy + r * a1.sin());
        let path: ID2D1PathGeometry1 = unsafe { factory.CreatePathGeometry() }?;
        let sink = unsafe { path.Open() }?;
        unsafe {
            sink.BeginFigure(p0, D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: p1,
                size: D2D_SIZE_F { width: r, height: r },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: D2D1_ARC_SIZE_SMALL,
            });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close()?;
            let b = if i < lit { &lit_brush } else { &track_brush };
            dc.DrawGeometry(&path, b, stroke_w * 0.92, None);
        }
    }
    Ok(())
}

fn draw_dots_ring(
    dc: &ID2D1DeviceContext,
    cx: f32,
    cy: f32,
    r: f32,
    stroke_w: f32,
    ratio: f32,
    color: D2D1_COLOR_F,
) -> Result<()> {
    let total = 20usize;
    let lit = ((total as f32) * ratio).ceil() as usize;
    let track_brush = unsafe { dc.CreateSolidColorBrush(&rgba(255, 255, 255, 0.16), None) }?;
    let lit_brush = unsafe { dc.CreateSolidColorBrush(&color, None) }?;
    let dot_r = (stroke_w * 0.52).clamp(2.4, 5.2);
    unsafe {
        for i in 0..total {
            let a = -std::f32::consts::FRAC_PI_2 + (i as f32 / total as f32) * std::f32::consts::TAU;
            let b = if i < lit { &lit_brush } else { &track_brush };
            dc.FillEllipse(
                &D2D1_ELLIPSE { point: pt(cx + r * a.cos(), cy + r * a.sin()), radiusX: dot_r, radiusY: dot_r },
                b,
            );
        }
    }
    Ok(())
}

fn draw_orbit_ring(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    cx: f32,
    cy: f32,
    r: f32,
    ratio: f32,
    color: D2D1_COLOR_F,
    accent: &str,
    wave_phase: f32,
    is_running: bool,
    is_pip: bool,
) -> Result<()> {
    let orbit_w = if is_pip { 2.2 } else { 3.2 };

    // 1. Thin celestial orbit background track
    let track_brush = unsafe { dc.CreateSolidColorBrush(&rgba(255, 255, 255, 0.13), None) }?;
    unsafe {
        dc.DrawEllipse(
            &D2D1_ELLIPSE {
                point: pt(cx, cy),
                radiusX: r,
                radiusY: r,
            },
            &track_brush,
            orbit_w,
            None,
        );
    }

    // 2. Faint concentric orbital guide ring
    let guide_r = (r - orbit_w * 2.2).max(10.0);
    let guide_brush = unsafe { dc.CreateSolidColorBrush(&rgba(255, 255, 255, 0.05), None) }?;
    unsafe {
        dc.DrawEllipse(
            &D2D1_ELLIPSE {
                point: pt(cx, cy),
                radiusX: guide_r,
                radiusY: guide_r,
            },
            &guide_brush,
            0.8,
            None,
        );
    }

    // 3. Four subtle astronomical node markers at 12, 3, 6, 9 o'clock
    let node_brush = unsafe { dc.CreateSolidColorBrush(&rgba(255, 255, 255, 0.22), None) }?;
    let node_r = if is_pip { 1.2 } else { 1.6 };
    unsafe {
        for k in 0..4 {
            let a = -std::f32::consts::FRAC_PI_2 + (k as f32) * std::f32::consts::FRAC_PI_2;
            dc.FillEllipse(
                &D2D1_ELLIPSE {
                    point: pt(cx + r * a.cos(), cy + r * a.sin()),
                    radiusX: node_r,
                    radiusY: node_r,
                },
                &node_brush,
            );
        }
    }

    // 4. Progress Arc
    draw_progress_arc(dc, factory, cx, cy, r, orbit_w, ratio, color)?;

    // 5. Glowing Orbiting Planet / Particle
    let angle = if is_running {
        let clamped = ratio.clamp(0.0, 1.0);
        -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * clamped
    } else {
        if ratio >= 0.999 {
            -std::f32::consts::FRAC_PI_2 + (wave_phase * 0.35).sin() * 0.15
        } else {
            -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * ratio.clamp(0.0, 1.0)
        }
    };

    let px = cx + r * angle.cos();
    let py = cy + r * angle.sin();

    // Multi-layer particle glow
    let glow_outer_r = if is_pip { 6.0 } else { 8.8 };
    let glow_outer_b = unsafe { dc.CreateSolidColorBrush(&hex_color(accent, 0.28), None) }?;
    let glow_inner_r = if is_pip { 3.8 } else { 5.6 };
    let glow_inner_b = unsafe { dc.CreateSolidColorBrush(&hex_color(accent, 0.70), None) }?;
    let core_r = if is_pip { 2.2 } else { 3.4 };
    let core_b = unsafe { dc.CreateSolidColorBrush(&rgba(255, 255, 255, 0.98), None) }?;

    unsafe {
        dc.FillEllipse(
            &D2D1_ELLIPSE {
                point: pt(px, py),
                radiusX: glow_outer_r,
                radiusY: glow_outer_r,
            },
            &glow_outer_b,
        );
        dc.FillEllipse(
            &D2D1_ELLIPSE {
                point: pt(px, py),
                radiusX: glow_inner_r,
                radiusY: glow_inner_r,
            },
            &glow_inner_b,
        );
        dc.FillEllipse(
            &D2D1_ELLIPSE {
                point: pt(px, py),
                radiusX: core_r,
                radiusY: core_r,
            },
            &core_b,
        );
    }

    Ok(())
}

/// Renders the animated ceramic-pot Sprout Plant Growth illustration inside `[0..100]` space.
fn draw_sprout_plant(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    cx: f32,
    cy: f32,
    radius: f32,
    growth: f32,
    sway_phase: f32,
) -> Result<()> {
    let g = growth.clamp(0.0, 1.0);
    let scale = (radius * 2.0) / 104.0;
    let ox = cx - 50.0 * scale;
    let oy = cy - 51.0 * scale;
    let map = |vx: f32, vy: f32| pt(ox + vx * scale, oy + vy * scale);

    let breeze = sway_phase.sin() * 2.2;
    let sway_pt = |vx: f32, vy: f32| {
        let h_factor = ((60.0 - vy) / 52.0).clamp(0.0, 1.1);
        map(vx + breeze * h_factor * h_factor, vy)
    };

    // 1. Royal Blue Ceramic Pot + Cavity
    let pot_path: ID2D1PathGeometry1 = unsafe { factory.CreatePathGeometry() }?;
    let sink = unsafe { pot_path.Open() }?;
    unsafe {
        sink.BeginFigure(map(14.5, 60.0), D2D1_FIGURE_BEGIN_FILLED);
        sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: map(14.5, 85.0), point2: map(33.0, 95.0), point3: map(50.0, 95.0) });
        sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: map(67.0, 95.0), point2: map(85.5, 85.0), point3: map(85.5, 60.0) });
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
    }
    let pot_brush = unsafe { dc.CreateSolidColorBrush(&rgba(37, 99, 235, 0.96), None) }?;
    let rim_brush = unsafe { dc.CreateSolidColorBrush(&rgba(29, 78, 216, 0.98), None) }?;
    let soil_brush = unsafe { dc.CreateSolidColorBrush(&rgba(62, 39, 35, 0.96), None) }?;
    unsafe {
        dc.FillGeometry(&pot_path, &pot_brush, None);
        dc.FillEllipse(&D2D1_ELLIPSE { point: map(50.0, 60.0), radiusX: 35.5 * scale, radiusY: 6.2 * scale }, &rim_brush);
        dc.FillEllipse(&D2D1_ELLIPSE { point: map(50.0, 60.5), radiusX: 31.0 * scale, radiusY: 4.0 * scale }, &soil_brush);
    }

    // 2. Main Stem (Cubic curve 49,60 -> 49,46 -> 53,34 -> 48.5,12) clipped progressively by growth
    let stem_t = (g / 0.94).clamp(0.05, 1.0);
    let stem_path: ID2D1PathGeometry1 = unsafe { factory.CreatePathGeometry() }?;
    let ssink = unsafe { stem_path.Open() }?;
    let mut tip = sway_pt(49.0, 60.0);
    unsafe {
        ssink.BeginFigure(tip, D2D1_FIGURE_BEGIN_HOLLOW);
        let segs = 14usize;
        for i in 1..=segs {
            let t = stem_t * (i as f32 / segs as f32);
            let u = 1.0 - t;
            let sx = u * u * u * 49.0 + 3.0 * u * u * t * 49.0 + 3.0 * u * t * t * 53.0 + t * t * t * 48.5;
            let sy = u * u * u * 60.0 + 3.0 * u * u * t * 46.0 + 3.0 * u * t * t * 34.0 + t * t * t * 12.0;
            tip = sway_pt(sx, sy);
            ssink.AddLine(tip);
        }
        ssink.EndFigure(D2D1_FIGURE_END_OPEN);
        ssink.Close()?;
    }
    let stem_style = create_round_stroke_style(factory)?;
    let stem_brush = unsafe { dc.CreateSolidColorBrush(&rgba(22, 163, 74, 0.98), None) }?;
    unsafe {
        dc.DrawGeometry(&stem_path, &stem_brush, (3.4 * scale).max(1.8), &stem_style);
    }

    let light_leaf = unsafe { dc.CreateSolidColorBrush(&rgba(74, 222, 128, 0.96), None) }?;
    let dark_leaf = unsafe { dc.CreateSolidColorBrush(&rgba(22, 163, 74, 0.98), None) }?;

    // Helper: draw scaled leaf lobe from anchor `(ax, ay)`
    let draw_leaf = |ax: f32, ay: f32, grow: f32, p1: (f32, f32), p2: (f32, f32), tip_pt: (f32, f32), top_mid: (f32, f32), top_mid2: (f32, f32), bot_mid1: (f32, f32), bot_mid2: (f32, f32)| -> Result<()> {
        if grow <= 0.02 {
            return Ok(());
        }
        let s = grow.clamp(0.0, 1.0);
        let lerp_pt = |px: f32, py: f32| sway_pt(ax + (px - ax) * s, ay + (py - ay) * s);
        // Upper bright lamina
        let top_g: ID2D1PathGeometry1 = unsafe { factory.CreatePathGeometry() }?;
        let ts = unsafe { top_g.Open() }?;
        unsafe {
            ts.BeginFigure(sway_pt(ax, ay), D2D1_FIGURE_BEGIN_FILLED);
            ts.AddBezier(&D2D1_BEZIER_SEGMENT { point1: lerp_pt(p1.0, p1.1), point2: lerp_pt(p2.0, p2.1), point3: lerp_pt(tip_pt.0, tip_pt.1) });
            ts.AddBezier(&D2D1_BEZIER_SEGMENT { point1: lerp_pt(top_mid.0, top_mid.1), point2: lerp_pt(top_mid2.0, top_mid2.1), point3: sway_pt(ax, ay) });
            ts.EndFigure(D2D1_FIGURE_END_CLOSED);
            ts.Close()?;
            dc.FillGeometry(&top_g, &light_leaf, None);
        }
        // Lower shadow lamina
        let bot_g: ID2D1PathGeometry1 = unsafe { factory.CreatePathGeometry() }?;
        let bs = unsafe { bot_g.Open() }?;
        unsafe {
            bs.BeginFigure(sway_pt(ax, ay), D2D1_FIGURE_BEGIN_FILLED);
            bs.AddBezier(&D2D1_BEZIER_SEGMENT { point1: lerp_pt(top_mid2.0, top_mid2.1), point2: lerp_pt(top_mid.0, top_mid.1), point3: lerp_pt(tip_pt.0, tip_pt.1) });
            bs.AddBezier(&D2D1_BEZIER_SEGMENT { point1: lerp_pt(bot_mid1.0, bot_mid1.1), point2: lerp_pt(bot_mid2.0, bot_mid2.1), point3: sway_pt(ax, ay) });
            bs.EndFigure(D2D1_FIGURE_END_CLOSED);
            bs.Close()?;
            dc.FillGeometry(&bot_g, &dark_leaf, None);
        }
        Ok(())
    };

    // 3. Leaf Pair 1 (Left Organic, appears >= 0.30)
    draw_leaf(50.0, 43.0, (g - 0.28) / 0.16, (40.0, 33.0), (29.0, 32.0), (22.0, 35.0), (33.0, 39.0), (44.0, 42.0), (30.0, 46.0), (41.0, 47.0))?;
    // 4. Leaf Pair 2 (Middle Right, appears >= 0.48)
    draw_leaf(51.0, 35.0, (g - 0.48) / 0.16, (61.0, 25.0), (71.0, 24.0), (81.0, 27.0), (67.0, 30.0), (56.0, 34.0), (73.0, 38.0), (61.0, 39.0))?;
    // 5. Leaf Pair 3 (Top Right, appears >= 0.78)
    draw_leaf(49.0, 19.0, (g - 0.78) / 0.15, (59.0, 9.0), (72.0, 8.0), (81.0, 11.0), (66.0, 15.0), (54.0, 18.0), (73.0, 22.0), (60.0, 23.0))?;

    // 6. Top Crown Buds (>= 0.90)
    let bud_g = ((g - 0.88) / 0.10).clamp(0.0, 1.0);
    if bud_g > 0.02 {
        draw_leaf(48.5, 14.0, bud_g, (43.0, 11.0), (41.0, 6.5), (43.0, 4.0), (46.5, 6.0), (48.0, 9.5), (49.5, 7.5), (48.5, 11.0))?;
        draw_leaf(48.5, 13.5, bud_g, (48.0, 9.5), (50.5, 6.5), (53.0, 6.5), (53.5, 8.5), (52.0, 11.0), (55.5, 7.5), (54.5, 10.5))?;
    }

    // 7. Golden Crown Flower (Blooms at completion / rest)
    let bloom = ((g - 0.96) / 0.04).clamp(0.0, 1.0);
    if bloom > 0.05 {
        let fpt = sway_pt(48.5, 7.5);
        let halo_b = unsafe { dc.CreateSolidColorBrush(&rgba(245, 158, 11, 0.38 * bloom), None) }?;
        let petal_b = unsafe { dc.CreateSolidColorBrush(&rgba(251, 191, 36, 0.98 * bloom), None) }?;
        let core_b = unsafe { dc.CreateSolidColorBrush(&rgba(239, 68, 68, 0.98 * bloom), None) }?;
        unsafe {
            dc.FillEllipse(&D2D1_ELLIPSE { point: fpt, radiusX: 8.5 * scale * bloom, radiusY: 8.5 * scale * bloom }, &halo_b);
            dc.FillEllipse(&D2D1_ELLIPSE { point: fpt, radiusX: 4.8 * scale * bloom, radiusY: 4.8 * scale * bloom }, &petal_b);
            dc.FillEllipse(&D2D1_ELLIPSE { point: fpt, radiusX: 2.1 * scale * bloom, radiusY: 2.1 * scale * bloom }, &core_b);
        }
    }

    Ok(())
}
