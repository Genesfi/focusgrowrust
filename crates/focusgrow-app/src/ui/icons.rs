use anyhow::Result;
use focusgrow_gfx::dcomp::{hex_color, rgba};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW,
    D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D_SIZE_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1Factory1, ID2D1PathGeometry1, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_SMALL,
    D2D1_ELLIPSE, D2D1_ROUNDED_RECT, D2D1_SWEEP_DIRECTION_CLOCKWISE,
};
use windows_numerics::{Matrix3x2, Vector2};

use super::primitives::{create_round_stroke_style, draw_rounded_card, pt};
use super::types::RectF;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum VectorIcon {
    Minimize,
    Maximize,
    Close,
    CloseSoft,
    PipPop,
    CapsulePill,
    PopOut,
    Target,
    Person,
    Clock,
    Headphones,
    Smartphone,
    #[allow(dead_code)]
    PictureFrame,
    Gear,
    BarChart,
    Pencil,
    Shield,
    Refresh,
    Search,
    ChevronUp,
    ChevronDown,
    PlayTri,
    PauseBars,
    StopSquare,
    SkipPrev,
    SkipNext,
    Keyboard,
    Flame,
    Cricket,
    CloudRain,
    CloudLightning,
    Wind,
    Waves,
    PulseWave,
    Moon,
    Sun,
    Sunrise,
    Ban,
    Globe,
    Palette,
    Bell,
    RingCircle,
    HourglassMini,
    BarsMini,
    DotsMini,
    OrbitMini,
}

fn draw_filled_triangle(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    p0: Vector2,
    p1: Vector2,
    p2: Vector2,
    brush: &windows::Win32::Graphics::Direct2D::ID2D1SolidColorBrush,
) -> Result<()> {
    let path: ID2D1PathGeometry1 = unsafe { factory.CreatePathGeometry() }?;
    let sink = unsafe { path.Open() }?;
    unsafe {
        sink.BeginFigure(p0, D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLine(p1);
        sink.AddLine(p2);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        dc.FillGeometry(&path, brush, None);
    }
    Ok(())
}

pub(super) fn draw_vector_icon(
    dc: &ID2D1DeviceContext,
    factory: Option<&ID2D1Factory1>,
    rect: RectF,
    icon: VectorIcon,
    color: D2D1_COLOR_F,
) -> Result<()> {
    let brush = unsafe { dc.CreateSolidColorBrush(&color, None) }?;
    let cx = rect.x + rect.w * 0.5;
    let cy = rect.y + rect.h * 0.5;
    let s = rect.w.min(rect.h);
    let r = (s * 0.255).max(2.6);
    let round_s: Option<windows::Win32::Graphics::Direct2D::ID2D1StrokeStyle> = factory
        .and_then(|fac| create_round_stroke_style(fac).ok())
        .and_then(|s| windows::core::Interface::cast(&s).ok());
    let stroke_opt = round_s.as_ref();

    unsafe {
        match icon {
            VectorIcon::Minimize => {
                dc.DrawLine(pt(cx - r, cy), pt(cx + r, cy), &brush, 1.55, stroke_opt);
            }
            VectorIcon::Maximize => {
                let rr = D2D1_ROUNDED_RECT {
                    rect: RectF { x: cx - r, y: cy - r, w: r * 2.0, h: r * 2.0 }.to_d2d(),
                    radiusX: 1.6,
                    radiusY: 1.6,
                };
                dc.DrawRoundedRectangle(&rr, &brush, 1.35, stroke_opt);
            }
            VectorIcon::Close | VectorIcon::CloseSoft => {
                let d = (r * 0.86).max(3.0);
                dc.DrawLine(pt(cx - d, cy - d), pt(cx + d, cy + d), &brush, 1.5, stroke_opt);
                dc.DrawLine(pt(cx + d, cy - d), pt(cx - d, cy + d), &brush, 1.5, stroke_opt);
            }
            VectorIcon::PopOut => {
                let bx = cx - r * 0.94;
                let by = cy - r * 0.62;
                let bw = r * 1.56;
                let bh = r * 1.56;
                if let Some(fac) = factory {
                    let path: ID2D1PathGeometry1 = fac.CreatePathGeometry()?;
                    let sink = path.Open()?;
                    sink.BeginFigure(pt(bx + bw * 0.45, by), D2D1_FIGURE_BEGIN_HOLLOW);
                    sink.AddLine(pt(bx + 1.5, by));
                    sink.AddLine(pt(bx, by + 1.5));
                    sink.AddLine(pt(bx, by + bh - 1.5));
                    sink.AddLine(pt(bx + 1.5, by + bh));
                    sink.AddLine(pt(bx + bw - 1.5, by + bh));
                    sink.AddLine(pt(bx + bw, by + bh - 1.5));
                    sink.AddLine(pt(bx + bw, by + bh * 0.55));
                    sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    sink.Close()?;
                    dc.DrawGeometry(&path, &brush, 1.4, stroke_opt);
                } else {
                    dc.DrawLine(pt(bx, by), pt(bx + bw * 0.45, by), &brush, 1.35, stroke_opt);
                    dc.DrawLine(pt(bx, by), pt(bx, by + bh), &brush, 1.35, stroke_opt);
                    dc.DrawLine(pt(bx, by + bh), pt(bx + bw, by + bh), &brush, 1.35, stroke_opt);
                    dc.DrawLine(pt(bx + bw, by + bh), pt(bx + bw, by + bh * 0.55), &brush, 1.35, stroke_opt);
                }
                let ax = cx + r * 0.96;
                let ay = cy - r * 0.96;
                dc.DrawLine(pt(cx - r * 0.12, cy + r * 0.12), pt(ax, ay), &brush, 1.4, stroke_opt);
                dc.DrawLine(pt(ax - r * 0.62, ay), pt(ax, ay), &brush, 1.4, stroke_opt);
                dc.DrawLine(pt(ax, ay), pt(ax, ay + r * 0.62), &brush, 1.4, stroke_opt);
            }
            VectorIcon::Target => {
                let r1 = (r * 1.0).max(4.4);
                let r2 = (r * 0.56).max(2.4);
                let r3 = (r * 0.22).max(1.1);
                dc.DrawEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: r1, radiusY: r1 }, &brush, 1.35, stroke_opt);
                dc.DrawEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: r2, radiusY: r2 }, &brush, 1.2, stroke_opt);
                dc.FillEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: r3, radiusY: r3 }, &brush);
            }
            VectorIcon::Person => {
                // Clean modern Posture / User silhouette: circle head with smooth rounded shoulder arc
                let rad = (r * 1.05).max(4.6);
                let head_r = rad * 0.44;
                let head_cy = cy - rad * 0.44;
                dc.DrawEllipse(
                    &D2D1_ELLIPSE {
                        point: pt(cx, head_cy),
                        radiusX: head_r,
                        radiusY: head_r,
                    },
                    &brush,
                    1.3,
                    stroke_opt,
                );
                let sh_w = rad * 0.88;
                let sh_h = rad * 0.72;
                let sh_y = cy + rad * 0.90;
                if let Some(fact) = factory {
                    if let Ok(path) = fact.CreatePathGeometry() {
                        if let Ok(sink) = path.Open() {
                            sink.BeginFigure(pt(cx - sh_w, sh_y), D2D1_FIGURE_BEGIN_HOLLOW);
                            sink.AddArc(&D2D1_ARC_SEGMENT {
                                point: pt(cx + sh_w, sh_y),
                                size: D2D_SIZE_F { width: sh_w, height: sh_h },
                                rotationAngle: 0.0,
                                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                                arcSize: D2D1_ARC_SIZE_SMALL,
                            });
                            sink.EndFigure(D2D1_FIGURE_END_OPEN);
                            let _ = sink.Close();
                            dc.DrawGeometry(&path, &brush, 1.3, stroke_opt);
                        }
                    }
                } else {
                    // Fallback smooth shoulder arch if factory not provided
                    let p0 = pt(cx - sh_w, sh_y);
                    let p1 = pt(cx - sh_w * 0.45, cy + rad * 0.20);
                    let p2 = pt(cx + sh_w * 0.45, cy + rad * 0.20);
                    let p3 = pt(cx + sh_w, sh_y);
                    dc.DrawLine(p0, p1, &brush, 1.3, stroke_opt);
                    dc.DrawLine(p1, p2, &brush, 1.3, stroke_opt);
                    dc.DrawLine(p2, p3, &brush, 1.3, stroke_opt);
                }
            }
            VectorIcon::Clock => {
                let rad = (r * 0.96).max(4.2);
                dc.DrawEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: rad, radiusY: rad }, &brush, 1.35, stroke_opt);
                dc.DrawLine(pt(cx, cy - rad * 0.52), pt(cx, cy + 0.2), &brush, 1.35, stroke_opt);
                dc.DrawLine(pt(cx, cy + 0.2), pt(cx + rad * 0.44, cy + rad * 0.24), &brush, 1.35, stroke_opt);
            }
            VectorIcon::PipPop => {
                let rr = D2D1_ROUNDED_RECT {
                    rect: RectF { x: cx - r * 1.12, y: cy - r * 0.88, w: r * 2.24, h: r * 1.76 }.to_d2d(),
                    radiusX: 2.0,
                    radiusY: 2.0,
                };
                dc.DrawRoundedRectangle(&rr, &brush, 1.35, stroke_opt);
                let inner = D2D1_ROUNDED_RECT {
                    rect: RectF { x: cx + r * 0.06, y: cy + r * 0.04, w: r * 0.86, h: r * 0.64 }.to_d2d(),
                    radiusX: 1.2,
                    radiusY: 1.2,
                };
                dc.FillRoundedRectangle(&inner, &brush);
            }
            VectorIcon::CapsulePill => {
                let pill_w = (r * 2.2).max(12.0);
                let pill_h = (r * 0.95).max(6.0);
                let rr = D2D1_ROUNDED_RECT {
                    rect: RectF { x: cx - pill_w * 0.5, y: cy - pill_h * 0.5, w: pill_w, h: pill_h }.to_d2d(),
                    radiusX: pill_h * 0.5,
                    radiusY: pill_h * 0.5,
                };
                dc.DrawRoundedRectangle(&rr, &brush, 1.35, stroke_opt);
                let dot_r = (pill_h * 0.28).max(1.5);
                dc.FillEllipse(&D2D1_ELLIPSE { point: pt(cx - pill_w * 0.5 + pill_h * 0.5, cy), radiusX: dot_r, radiusY: dot_r }, &brush);
            }
            VectorIcon::Headphones => {
                let arch_r = (r * 0.95).max(4.2);
                let arch_cy = cy + r * 0.14;
                if let Some(fac) = factory {
                    let path: ID2D1PathGeometry1 = fac.CreatePathGeometry()?;
                    let sink = path.Open()?;
                    sink.BeginFigure(pt(cx - arch_r, arch_cy + r * 0.12), D2D1_FIGURE_BEGIN_HOLLOW);
                    for i in 1..=16 {
                        let a = std::f32::consts::PI + (i as f32 / 16.0) * std::f32::consts::PI;
                        sink.AddLine(pt(cx + arch_r * a.cos(), arch_cy + arch_r * a.sin()));
                    }
                    sink.AddLine(pt(cx + arch_r, arch_cy + r * 0.12));
                    sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    sink.Close()?;
                    dc.DrawGeometry(&path, &brush, 1.45, stroke_opt);
                } else {
                    let steps = 12;
                    for i in 0..steps {
                        let a0 = std::f32::consts::PI + (i as f32 / steps as f32) * std::f32::consts::PI;
                        let a1 = std::f32::consts::PI + ((i + 1) as f32 / steps as f32) * std::f32::consts::PI;
                        dc.DrawLine(
                            pt(cx + arch_r * a0.cos(), arch_cy + arch_r * a0.sin()),
                            pt(cx + arch_r * a1.cos(), arch_cy + arch_r * a1.sin()),
                            &brush,
                            1.45,
                            stroke_opt,
                        );
                    }
                }
                let cup_w = (r * 0.46).max(2.4);
                let cup_h = (r * 0.88).max(4.5);
                let left_cup = D2D1_ROUNDED_RECT {
                    rect: RectF { x: cx - arch_r - 0.8, y: arch_cy - 0.3, w: cup_w, h: cup_h }.to_d2d(),
                    radiusX: 1.5,
                    radiusY: 1.5,
                };
                let right_cup = D2D1_ROUNDED_RECT {
                    rect: RectF { x: cx + arch_r - cup_w + 0.8, y: arch_cy - 0.3, w: cup_w, h: cup_h }.to_d2d(),
                    radiusX: 1.5,
                    radiusY: 1.5,
                };
                dc.DrawRoundedRectangle(&left_cup, &brush, 1.35, stroke_opt);
                dc.DrawRoundedRectangle(&right_cup, &brush, 1.35, stroke_opt);
            }
            VectorIcon::Smartphone => {
                let w_p = (r * 1.42).max(7.2);
                let h_p = (r * 2.15).max(10.5);
                let frame = D2D1_ROUNDED_RECT {
                    rect: RectF { x: cx - w_p * 0.5, y: cy - h_p * 0.5, w: w_p, h: h_p }.to_d2d(),
                    radiusX: 2.0,
                    radiusY: 2.0,
                };
                dc.DrawRoundedRectangle(&frame, &brush, 1.35, stroke_opt);
                dc.DrawLine(pt(cx - w_p * 0.20, cy - h_p * 0.32), pt(cx + w_p * 0.20, cy - h_p * 0.32), &brush, 1.15, stroke_opt);
                dc.FillEllipse(&D2D1_ELLIPSE { point: pt(cx, cy + h_p * 0.31), radiusX: 0.9, radiusY: 0.9 }, &brush);
            }
            VectorIcon::PictureFrame => {
                let rr = D2D1_ROUNDED_RECT {
                    rect: RectF { x: cx - r * 1.15, y: cy - r * 0.9, w: r * 2.3, h: r * 1.8 }.to_d2d(),
                    radiusX: 1.8,
                    radiusY: 1.8,
                };
                dc.DrawRoundedRectangle(&rr, &brush, 1.35, stroke_opt);
                dc.FillEllipse(&D2D1_ELLIPSE { point: pt(cx - r * 0.48, cy - r * 0.25), radiusX: 1.3, radiusY: 1.3 }, &brush);
                dc.DrawLine(pt(cx - r * 0.85, cy + r * 0.6), pt(cx - r * 0.1, cy - r * 0.05), &brush, 1.35, stroke_opt);
                dc.DrawLine(pt(cx - r * 0.1, cy - r * 0.05), pt(cx + r * 0.35, cy + r * 0.32), &brush, 1.35, stroke_opt);
                dc.DrawLine(pt(cx + r * 0.25, cy + r * 0.32), pt(cx + r * 0.78, cy - r * 0.18), &brush, 1.35, stroke_opt);
            }
            VectorIcon::Gear => {
                // Scalloped 8-tooth Lucide-style cog silhouette
                let r_outer = (r * 1.06).max(4.8);
                let r_valley = (r * 0.76).max(3.4);
                let inner = (r * 0.36).max(1.7);
                if let Some(fac) = factory {
                    let path: ID2D1PathGeometry1 = fac.CreatePathGeometry()?;
                    let sink = path.Open()?;
                    let teeth = 8usize;
                    let segs = teeth * 4;
                    for i in 0..=segs {
                        let step = i % 4;
                        let rad = if step == 0 || step == 1 { r_outer } else { r_valley };
                        let angle = (i as f32 / segs as f32) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                        let p = pt(cx + rad * angle.cos(), cy + rad * angle.sin());
                        if i == 0 {
                            sink.BeginFigure(p, D2D1_FIGURE_BEGIN_HOLLOW);
                        } else {
                            sink.AddLine(p);
                        }
                    }
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    sink.Close()?;
                    dc.DrawGeometry(&path, &brush, 1.35, stroke_opt);
                } else {
                    dc.DrawEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: r_valley, radiusY: r_valley }, &brush, 1.35, stroke_opt);
                    for k in 0..8 {
                        let a = (k as f32) * std::f32::consts::FRAC_PI_4;
                        dc.DrawLine(
                            pt(cx + (r_valley - 0.2) * a.cos(), cy + (r_valley - 0.2) * a.sin()),
                            pt(cx + r_outer * a.cos(), cy + r_outer * a.sin()),
                            &brush,
                            1.5,
                            stroke_opt,
                        );
                    }
                }
                dc.DrawEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: inner, radiusY: inner }, &brush, 1.3, stroke_opt);
            }
            VectorIcon::BarChart => {
                let x_gap = (r * 0.56).max(2.6);
                let base_y = cy + r * 0.85;
                dc.DrawLine(pt(cx - x_gap, base_y), pt(cx - x_gap, cy + r * 0.05), &brush, 1.8, stroke_opt);
                dc.DrawLine(pt(cx, base_y), pt(cx, cy - r * 0.88), &brush, 1.8, stroke_opt);
                dc.DrawLine(pt(cx + x_gap, base_y), pt(cx + x_gap, cy - r * 0.25), &brush, 1.8, stroke_opt);
            }
            VectorIcon::Pencil => {
                // Lucide square-pen Edit Note icon matching main_dashboard.png toolbar
                let bx = cx - r * 0.92;
                let by = cy - r * 0.72;
                let bw = r * 1.62;
                let bh = r * 1.62;
                dc.DrawLine(pt(bx, by), pt(bx + bw * 0.45, by), &brush, 1.35, stroke_opt);
                dc.DrawLine(pt(bx, by), pt(bx, by + bh), &brush, 1.35, stroke_opt);
                dc.DrawLine(pt(bx, by + bh), pt(bx + bw, by + bh), &brush, 1.35, stroke_opt);
                dc.DrawLine(pt(bx + bw, by + bh), pt(bx + bw, by + bh * 0.54), &brush, 1.35, stroke_opt);
                dc.DrawLine(pt(cx - r * 0.12, cy + r * 0.14), pt(cx + r * 0.94, cy - r * 0.92), &brush, 1.7, stroke_opt);
            }
            VectorIcon::Shield => {
                let sw = (r * 0.88).max(3.6);
                let sh = (r * 1.04).max(4.4);
                let top_y = cy - sh * 0.85;
                let mid_y = cy + sh * 0.04;
                let bot_y = cy + sh * 0.98;
                if let Some(fac) = factory {
                    let path: ID2D1PathGeometry1 = fac.CreatePathGeometry()?;
                    let sink = path.Open()?;
                    sink.BeginFigure(pt(cx, top_y), D2D1_FIGURE_BEGIN_HOLLOW);
                    sink.AddLine(pt(cx + sw, top_y + sh * 0.26));
                    sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: pt(cx + sw * 0.96, mid_y + sh * 0.34),
                        point2: pt(cx + sw * 0.35, bot_y - sh * 0.14),
                        point3: pt(cx, bot_y),
                    });
                    sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: pt(cx - sw * 0.35, bot_y - sh * 0.14),
                        point2: pt(cx - sw * 0.96, mid_y + sh * 0.34),
                        point3: pt(cx - sw, top_y + sh * 0.26),
                    });
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    sink.Close()?;
                    dc.DrawGeometry(&path, &brush, 1.35, stroke_opt);
                } else {
                    dc.DrawLine(pt(cx, top_y), pt(cx + sw, top_y + sh * 0.28), &brush, 1.35, stroke_opt);
                    dc.DrawLine(pt(cx + sw, top_y + sh * 0.28), pt(cx + sw * 0.82, mid_y), &brush, 1.35, stroke_opt);
                    dc.DrawLine(pt(cx + sw * 0.82, mid_y), pt(cx, bot_y), &brush, 1.35, stroke_opt);
                    dc.DrawLine(pt(cx, bot_y), pt(cx - sw * 0.82, mid_y), &brush, 1.35, stroke_opt);
                    dc.DrawLine(pt(cx - sw * 0.82, mid_y), pt(cx - sw, top_y + sh * 0.28), &brush, 1.35, stroke_opt);
                    dc.DrawLine(pt(cx - sw, top_y + sh * 0.28), pt(cx, top_y), &brush, 1.35, stroke_opt);
                }
            }
            VectorIcon::Refresh => {
                let rad = (r * 0.94).max(4.0);
                let start_deg = 25.0f32.to_radians();
                let sweep_deg = 285.0f32.to_radians();
                if let Some(fac) = factory {
                    let path: ID2D1PathGeometry1 = fac.CreatePathGeometry()?;
                    let sink = path.Open()?;
                    sink.BeginFigure(pt(cx + rad * start_deg.cos(), cy + rad * start_deg.sin()), D2D1_FIGURE_BEGIN_HOLLOW);
                    let steps = 20usize;
                    for i in 1..=steps {
                        let a = start_deg + (i as f32 / steps as f32) * sweep_deg;
                        sink.AddLine(pt(cx + rad * a.cos(), cy + rad * a.sin()));
                    }
                    sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    sink.Close()?;
                    dc.DrawGeometry(&path, &brush, 1.45, stroke_opt);
                } else {
                    let steps = 18usize;
                    for i in 0..steps {
                        let a0 = start_deg + (i as f32 / steps as f32) * sweep_deg;
                        let a1 = start_deg + ((i + 1) as f32 / steps as f32) * sweep_deg;
                        dc.DrawLine(pt(cx + rad * a0.cos(), cy + rad * a0.sin()), pt(cx + rad * a1.cos(), cy + rad * a1.sin()), &brush, 1.45, stroke_opt);
                    }
                }
                let end_a = start_deg + sweep_deg;
                let tx = cx + rad * end_a.cos();
                let ty = cy + rad * end_a.sin();
                let tip = pt(tx + 1.2, ty + 1.2);
                let wing1 = pt(tx - 0.6, ty - 3.2);
                let wing2 = pt(tx - 3.6, ty + 0.5);
                if let Some(fac) = factory {
                    draw_filled_triangle(dc, fac, tip, wing1, wing2, &brush)?;
                } else {
                    dc.DrawLine(tip, wing1, &brush, 1.45, stroke_opt);
                    dc.DrawLine(tip, wing2, &brush, 1.45, stroke_opt);
                }
            }
            VectorIcon::Search => {
                let rad = (r * 0.82).max(3.6);
                let gx = cx - 1.3;
                let gy = cy - 1.3;
                dc.DrawEllipse(&D2D1_ELLIPSE { point: pt(gx, gy), radiusX: rad, radiusY: rad }, &brush, 1.45, stroke_opt);
                let off = rad * 0.72;
                dc.DrawLine(pt(gx + off, gy + off), pt(cx + r * 1.05, cy + r * 1.05), &brush, 1.55, stroke_opt);
            }
            VectorIcon::ChevronUp => {
                let d = (r * 0.78).max(3.2);
                dc.DrawLine(pt(cx - d, cy + d * 0.45), pt(cx, cy - d * 0.45), &brush, 1.65, stroke_opt);
                dc.DrawLine(pt(cx, cy - d * 0.45), pt(cx + d, cy + d * 0.45), &brush, 1.65, stroke_opt);
            }
            VectorIcon::ChevronDown => {
                let d = (r * 0.78).max(3.2);
                dc.DrawLine(pt(cx - d, cy - d * 0.45), pt(cx, cy + d * 0.45), &brush, 1.65, stroke_opt);
                dc.DrawLine(pt(cx, cy + d * 0.45), pt(cx + d, cy - d * 0.45), &brush, 1.65, stroke_opt);
            }
            VectorIcon::PlayTri => {
                let hr = (s * 0.20).max(3.0);
                let wr = (s * 0.22).max(3.2);
                let x_l = cx - wr * 0.55;
                let x_r = cx + wr * 0.85;
                if let Some(fac) = factory {
                    draw_filled_triangle(dc, fac, pt(x_l, cy - hr), pt(x_r, cy), pt(x_l, cy + hr), &brush)?;
                } else {
                    dc.DrawLine(pt(x_l, cy - hr), pt(x_r, cy), &brush, 1.8, None);
                    dc.DrawLine(pt(x_r, cy), pt(x_l, cy + hr), &brush, 1.8, None);
                    dc.DrawLine(pt(x_l, cy + hr), pt(x_l, cy - hr), &brush, 1.8, None);
                }
            }
            VectorIcon::PauseBars => {
                let bar_w = (s * 0.088).clamp(1.8, 3.6);
                let bar_h = (s * 0.36).clamp(6.5, 14.0);
                let gap = (s * 0.08).clamp(1.6, 3.6);
                let l_bar = D2D1_ROUNDED_RECT {
                    rect: RectF { x: cx - gap * 0.5 - bar_w, y: cy - bar_h * 0.5, w: bar_w, h: bar_h }.to_d2d(),
                    radiusX: 0.8,
                    radiusY: 0.8,
                };
                let r_bar = D2D1_ROUNDED_RECT {
                    rect: RectF { x: cx + gap * 0.5, y: cy - bar_h * 0.5, w: bar_w, h: bar_h }.to_d2d(),
                    radiusX: 0.8,
                    radiusY: 0.8,
                };
                dc.FillRoundedRectangle(&l_bar, &brush);
                dc.FillRoundedRectangle(&r_bar, &brush);
            }
            VectorIcon::StopSquare => {
                let side = (s * 0.32).clamp(5.6, 12.0);
                let sq = D2D1_ROUNDED_RECT {
                    rect: RectF { x: cx - side * 0.5, y: cy - side * 0.5, w: side, h: side }.to_d2d(),
                    radiusX: 1.2,
                    radiusY: 1.2,
                };
                dc.FillRoundedRectangle(&sq, &brush);
            }
            VectorIcon::SkipPrev => {
                let h_r = (s * 0.17).clamp(2.6, 6.0);
                let bar_w = (s * 0.07).clamp(1.3, 2.2);
                let bar_x = cx - h_r * 1.15;
                let bar = D2D1_ROUNDED_RECT {
                    rect: RectF { x: bar_x, y: cy - h_r, w: bar_w, h: h_r * 2.0 }.to_d2d(),
                    radiusX: 0.5,
                    radiusY: 0.5,
                };
                dc.FillRoundedRectangle(&bar, &brush);
                let tip_x = bar_x + bar_w + 0.6;
                let base_x = cx + h_r * 1.05;
                if let Some(fac) = factory {
                    draw_filled_triangle(dc, fac, pt(base_x, cy - h_r), pt(tip_x, cy), pt(base_x, cy + h_r), &brush)?;
                }
            }
            VectorIcon::SkipNext => {
                let h_r = (s * 0.17).clamp(2.6, 6.0);
                let bar_w = (s * 0.07).clamp(1.3, 2.2);
                let bar_x = cx + h_r * 1.15 - bar_w;
                let bar = D2D1_ROUNDED_RECT {
                    rect: RectF { x: bar_x, y: cy - h_r, w: bar_w, h: h_r * 2.0 }.to_d2d(),
                    radiusX: 0.5,
                    radiusY: 0.5,
                };
                dc.FillRoundedRectangle(&bar, &brush);
                let base_x = cx - h_r * 1.05;
                let tip_x = bar_x - 0.6;
                if let Some(fac) = factory {
                    draw_filled_triangle(dc, fac, pt(base_x, cy - h_r), pt(tip_x, cy), pt(base_x, cy + h_r), &brush)?;
                }
            }
            VectorIcon::Keyboard => {
                let rr = D2D1_ROUNDED_RECT {
                    rect: RectF { x: cx - r * 1.25, y: cy - r * 0.78, w: r * 2.5, h: r * 1.56 }.to_d2d(),
                    radiusX: 2.0,
                    radiusY: 2.0,
                };
                dc.DrawRoundedRectangle(&rr, &brush, 1.35, stroke_opt);
                for kx in [-0.72f32, -0.24, 0.24, 0.72] {
                    dc.FillEllipse(&D2D1_ELLIPSE { point: pt(cx + r * kx, cy - r * 0.26), radiusX: 0.75, radiusY: 0.75 }, &brush);
                }
                dc.DrawLine(pt(cx - r * 0.65, cy + r * 0.34), pt(cx + r * 0.65, cy + r * 0.34), &brush, 1.3, stroke_opt);
            }
            VectorIcon::Flame => {
                let sx = r * 0.85;
                let sy = r * 1.08;
                if let Some(fac) = factory {
                    let path: ID2D1PathGeometry1 = fac.CreatePathGeometry()?;
                    let sink = path.Open()?;
                    sink.BeginFigure(pt(cx, cy - sy), D2D1_FIGURE_BEGIN_HOLLOW);
                    sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: pt(cx + sx * 1.15, cy - sy * 0.25),
                        point2: pt(cx + sx * 1.1, cy + sy * 0.85),
                        point3: pt(cx, cy + sy * 0.96),
                    });
                    sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: pt(cx - sx * 1.1, cy + sy * 0.85),
                        point2: pt(cx - sx * 1.05, cy - sy * 0.2),
                        point3: pt(cx, cy - sy),
                    });
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    sink.Close()?;
                    dc.DrawGeometry(&path, &brush, 1.4, stroke_opt);
                    dc.DrawLine(pt(cx - sx * 0.2, cy + sy * 0.55), pt(cx + sx * 0.15, cy + sy * 0.05), &brush, 1.25, stroke_opt);
                } else {
                    dc.DrawEllipse(&D2D1_ELLIPSE { point: pt(cx, cy + r * 0.2), radiusX: sx * 0.75, radiusY: sy * 0.78 }, &brush, 1.35, stroke_opt);
                }
            }
            VectorIcon::Cricket => {
                // Stylized acoustic cricket / bug silhouette
                dc.DrawEllipse(&D2D1_ELLIPSE { point: pt(cx, cy + r * 0.12), radiusX: r * 0.42, radiusY: r * 0.66 }, &brush, 1.3, stroke_opt);
                dc.DrawLine(pt(cx - r * 0.18, cy - r * 0.52), pt(cx - r * 0.52, cy - r * 0.96), &brush, 1.15, stroke_opt);
                dc.DrawLine(pt(cx + r * 0.18, cy - r * 0.52), pt(cx + r * 0.52, cy - r * 0.96), &brush, 1.15, stroke_opt);
                dc.DrawLine(pt(cx - r * 0.42, cy), pt(cx - r * 0.98, cy - r * 0.25), &brush, 1.2, stroke_opt);
                dc.DrawLine(pt(cx + r * 0.42, cy), pt(cx + r * 0.98, cy - r * 0.25), &brush, 1.2, stroke_opt);
                dc.DrawLine(pt(cx - r * 0.40, cy + r * 0.4), pt(cx - r * 0.95, cy + r * 0.78), &brush, 1.2, stroke_opt);
                dc.DrawLine(pt(cx + r * 0.40, cy + r * 0.4), pt(cx + r * 0.95, cy + r * 0.78), &brush, 1.2, stroke_opt);
            }
            VectorIcon::CloudRain => {
                let cw = r * 1.75;
                let ch = r * 0.78;
                let cloud = D2D1_ROUNDED_RECT {
                    rect: RectF { x: cx - cw * 0.5, y: cy - r * 0.68, w: cw, h: ch }.to_d2d(),
                    radiusX: ch * 0.48,
                    radiusY: ch * 0.48,
                };
                dc.DrawRoundedRectangle(&cloud, &brush, 1.3, stroke_opt);
                for dx in [-0.45f32, 0.0, 0.45] {
                    dc.DrawLine(pt(cx + r * dx, cy + r * 0.35), pt(cx + r * (dx - 0.14), cy + r * 0.88), &brush, 1.25, stroke_opt);
                }
            }
            VectorIcon::CloudLightning => {
                let cw = r * 1.75;
                let ch = r * 0.76;
                let cloud = D2D1_ROUNDED_RECT {
                    rect: RectF { x: cx - cw * 0.5, y: cy - r * 0.74, w: cw, h: ch }.to_d2d(),
                    radiusX: ch * 0.48,
                    radiusY: ch * 0.48,
                };
                dc.DrawRoundedRectangle(&cloud, &brush, 1.3, stroke_opt);
                dc.DrawLine(pt(cx + r * 0.14, cy + r * 0.08), pt(cx - r * 0.18, cy + r * 0.52), &brush, 1.35, stroke_opt);
                dc.DrawLine(pt(cx - r * 0.18, cy + r * 0.52), pt(cx + r * 0.16, cy + r * 0.52), &brush, 1.35, stroke_opt);
                dc.DrawLine(pt(cx + r * 0.16, cy + r * 0.52), pt(cx - r * 0.14, cy + r * 1.02), &brush, 1.35, stroke_opt);
            }
            VectorIcon::Wind => {
                for (dy, end_x) in [(-0.46f32, 0.85f32), (0.0, 1.05), (0.46, 0.65)] {
                    let py = cy + r * dy;
                    dc.DrawLine(pt(cx - r * 1.0, py), pt(cx + r * end_x, py), &brush, 1.35, stroke_opt);
                }
            }
            VectorIcon::Waves => {
                for row_y in [-0.36f32, 0.28] {
                    let py = cy + r * row_y;
                    let sx = r * 0.96;
                    if let Some(fac) = factory {
                        let path: ID2D1PathGeometry1 = fac.CreatePathGeometry()?;
                        let sink = path.Open()?;
                        sink.BeginFigure(pt(cx - sx, py), D2D1_FIGURE_BEGIN_HOLLOW);
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                            point1: pt(cx - sx * 0.35, py - r * 0.38),
                            point2: pt(cx + sx * 0.35, py + r * 0.38),
                            point3: pt(cx + sx, py),
                        });
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        sink.Close()?;
                        dc.DrawGeometry(&path, &brush, 1.35, stroke_opt);
                    } else {
                        dc.DrawLine(pt(cx - sx, py), pt(cx + sx, py), &brush, 1.35, stroke_opt);
                    }
                }
            }
            VectorIcon::PulseWave => {
                dc.DrawLine(pt(cx - r * 1.08, cy + r * 0.1), pt(cx - r * 0.45, cy + r * 0.1), &brush, 1.35, stroke_opt);
                dc.DrawLine(pt(cx - r * 0.45, cy + r * 0.1), pt(cx - r * 0.15, cy - r * 0.72), &brush, 1.35, stroke_opt);
                dc.DrawLine(pt(cx - r * 0.15, cy - r * 0.72), pt(cx + r * 0.20, cy + r * 0.72), &brush, 1.35, stroke_opt);
                dc.DrawLine(pt(cx + r * 0.20, cy + r * 0.72), pt(cx + r * 0.48, cy - r * 0.05), &brush, 1.35, stroke_opt);
                dc.DrawLine(pt(cx + r * 0.48, cy - r * 0.05), pt(cx + r * 1.08, cy - r * 0.05), &brush, 1.35, stroke_opt);
            }
            VectorIcon::Moon => {
                let rm = (r * 0.92).max(4.0);
                if let Some(fac) = factory {
                    let path: ID2D1PathGeometry1 = fac.CreatePathGeometry()?;
                    let sink = path.Open()?;
                    sink.BeginFigure(pt(cx + rm * 0.25, cy - rm * 0.92), D2D1_FIGURE_BEGIN_HOLLOW);
                    sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: pt(cx - rm * 1.1, cy - rm * 0.75),
                        point2: pt(cx - rm * 1.05, cy + rm * 0.95),
                        point3: pt(cx + rm * 0.78, cy + rm * 0.55),
                    });
                    sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: pt(cx - rm * 0.05, cy + rm * 0.55),
                        point2: pt(cx - rm * 0.18, cy - rm * 0.25),
                        point3: pt(cx + rm * 0.25, cy - rm * 0.92),
                    });
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    sink.Close()?;
                    dc.DrawGeometry(&path, &brush, 1.35, stroke_opt);
                } else {
                    dc.DrawEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: rm * 0.78, radiusY: rm * 0.78 }, &brush, 1.35, stroke_opt);
                }
            }
            VectorIcon::Sun => {
                // Classic radiant Sun (distinct from gear: compact core with clean gap & cardinal/diagonal rays)
                let r_core = (r * 0.33).max(1.8);
                dc.DrawEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: r_core, radiusY: r_core }, &brush, 1.2, stroke_opt);
                let r_in = r * 0.54;
                for i in 0..8 {
                    let angle = i as f32 * std::f32::consts::FRAC_PI_4;
                    let r_out = if i % 2 == 0 { r * 0.98 } else { r * 0.84 };
                    let cos = angle.cos();
                    let sin = angle.sin();
                    dc.DrawLine(
                        pt(cx + r_in * cos, cy + r_in * sin),
                        pt(cx + r_out * cos, cy + r_out * sin),
                        &brush,
                        1.15,
                        stroke_opt,
                    );
                }
            }
            VectorIcon::Sunrise => {
                // Morning sunrise: horizon baseline with rising sun dome and upward morning rays
                let horiz_y = cy + r * 0.38;
                dc.DrawLine(pt(cx - r * 0.92, horiz_y), pt(cx + r * 0.92, horiz_y), &brush, 1.25, stroke_opt);
                let r_dome = (r * 0.42).max(2.4);
                if let Some(fact) = factory {
                    if let Ok(path) = fact.CreatePathGeometry() {
                        if let Ok(sink) = path.Open() {
                            sink.BeginFigure(pt(cx - r_dome, horiz_y), D2D1_FIGURE_BEGIN_HOLLOW);
                            sink.AddArc(&D2D1_ARC_SEGMENT {
                                point: pt(cx + r_dome, horiz_y),
                                size: D2D_SIZE_F { width: r_dome, height: r_dome },
                                rotationAngle: 0.0,
                                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                                arcSize: D2D1_ARC_SIZE_SMALL,
                            });
                            sink.EndFigure(D2D1_FIGURE_END_OPEN);
                            let _ = sink.Close();
                            dc.DrawGeometry(&path, &brush, 1.25, stroke_opt);
                        }
                    }
                } else {
                    dc.DrawEllipse(&D2D1_ELLIPSE { point: pt(cx, horiz_y), radiusX: r_dome, radiusY: r_dome }, &brush, 1.25, stroke_opt);
                }
                // Radiating upward morning rays
                dc.DrawLine(pt(cx, cy - r * 0.15), pt(cx, cy - r * 0.86), &brush, 1.2, stroke_opt);
                dc.DrawLine(pt(cx - r * 0.36, cy + r * 0.02), pt(cx - r * 0.68, cy - r * 0.42), &brush, 1.2, stroke_opt);
                dc.DrawLine(pt(cx + r * 0.36, cy + r * 0.02), pt(cx + r * 0.68, cy - r * 0.42), &brush, 1.2, stroke_opt);
            }
            VectorIcon::Ban => {
                let rad = (r * 0.92).max(4.0);
                dc.DrawEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: rad, radiusY: rad }, &brush, 1.35, stroke_opt);
                let d = rad * 0.68;
                dc.DrawLine(pt(cx - d, cy - d), pt(cx + d, cy + d), &brush, 1.35, stroke_opt);
            }
            VectorIcon::Globe => {
                let rad = (r * 0.94).max(4.0);
                dc.DrawEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: rad, radiusY: rad }, &brush, 1.3, stroke_opt);
                dc.DrawEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: rad * 0.44, radiusY: rad }, &brush, 1.1, stroke_opt);
                dc.DrawLine(pt(cx - rad * 0.95, cy), pt(cx + rad * 0.95, cy), &brush, 1.15, stroke_opt);
            }
            VectorIcon::Palette => {
                let rad = (r * 0.96).max(4.2);
                dc.DrawEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: rad, radiusY: rad * 0.88 }, &brush, 1.3, stroke_opt);
                for (dx, dy) in [(-0.42f32, -0.18f32), (-0.05, -0.44), (0.36, -0.16), (0.18, 0.36)] {
                    dc.FillEllipse(&D2D1_ELLIPSE { point: pt(cx + rad * dx, cy + rad * dy), radiusX: 1.0, radiusY: 1.0 }, &brush);
                }
            }
            VectorIcon::Bell => {
                let bw = r * 0.82;
                let bh = r * 0.94;
                dc.DrawLine(pt(cx - bw * 0.72, cy - bh * 0.15), pt(cx - bw * 0.98, cy + bh * 0.48), &brush, 1.3, stroke_opt);
                dc.DrawLine(pt(cx + bw * 0.72, cy - bh * 0.15), pt(cx + bw * 0.98, cy + bh * 0.48), &brush, 1.3, stroke_opt);
                dc.DrawLine(pt(cx - bw * 0.98, cy + bh * 0.48), pt(cx + bw * 0.98, cy + bh * 0.48), &brush, 1.35, stroke_opt);
                dc.DrawEllipse(&D2D1_ELLIPSE { point: pt(cx, cy - bh * 0.25), radiusX: bw * 0.72, radiusY: bh * 0.56 }, &brush, 1.3, stroke_opt);
                dc.FillEllipse(&D2D1_ELLIPSE { point: pt(cx, cy + bh * 0.84), radiusX: 1.15, radiusY: 1.15 }, &brush);
            }
            VectorIcon::RingCircle => {
                let rad = (r * 0.88).max(3.8);
                dc.DrawEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: rad, radiusY: rad }, &brush, 1.5, stroke_opt);
            }
            VectorIcon::HourglassMini => {
                let hw = r * 0.76;
                let hh = r * 0.92;
                dc.DrawLine(pt(cx - hw, cy - hh), pt(cx + hw, cy - hh), &brush, 1.35, stroke_opt);
                dc.DrawLine(pt(cx - hw, cy + hh), pt(cx + hw, cy + hh), &brush, 1.35, stroke_opt);
                dc.DrawLine(pt(cx - hw, cy - hh), pt(cx + hw, cy + hh), &brush, 1.3, stroke_opt);
                dc.DrawLine(pt(cx + hw, cy - hh), pt(cx - hw, cy + hh), &brush, 1.3, stroke_opt);
            }
            VectorIcon::BarsMini => {
                for (dx, top) in [(-0.55f32, 0.25f32), (0.0, -0.55), (0.55, -0.15)] {
                    dc.DrawLine(pt(cx + r * dx, cy + r * 0.75), pt(cx + r * dx, cy + r * top), &brush, 1.65, stroke_opt);
                }
            }
            VectorIcon::DotsMini => {
                for dx in [-0.7f32, 0.0, 0.7] {
                    dc.FillEllipse(&D2D1_ELLIPSE { point: pt(cx + r * dx, cy), radiusX: 1.35, radiusY: 1.35 }, &brush);
                }
            }
            VectorIcon::OrbitMini => {
                dc.DrawEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: r * 0.96, radiusY: r * 0.45 }, &brush, 1.3, stroke_opt);
                dc.FillEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: 1.5, radiusY: 1.5 }, &brush);
            }
        }
    }
    Ok(())
}

pub(super) fn draw_vector_pill_fx(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    rect_opt: Option<RectF>,
    icon: VectorIcon,
    hovered: bool,
    active: bool,
    accent: &str,
) -> Result<()> {
    let Some(rect) = rect_opt else {
        return Ok(());
    };
    let is_close = icon == VectorIcon::Close;
    let fill = if active {
        hex_color(accent, 0.24)
    } else if hovered {
        if is_close { rgba(220, 53, 69, 0.85) } else { rgba(255, 255, 255, 0.14) }
    } else {
        rgba(0, 0, 0, 0.0)
    };
    let border = if active { hex_color(accent, 0.65) } else { rgba(0, 0, 0, 0.0) };
    if fill.a > 0.0 || border.a > 0.0 {
        draw_rounded_card(dc, rect, 7.0, fill, border, 1.0)?;
    }
    let fg = if active {
        hex_color(accent, 0.98)
    } else if hovered {
        rgba(255, 255, 255, 0.98)
    } else {
        rgba(218, 218, 228, 0.88)
    };
    draw_vector_icon(dc, Some(factory), rect, icon, fg)
}

pub(super) fn draw_rotated_vector_icon(
    dc: &ID2D1DeviceContext,
    factory: Option<&ID2D1Factory1>,
    rect: RectF,
    icon: VectorIcon,
    color: D2D1_COLOR_F,
    angle_deg: f32,
) -> Result<()> {
    if angle_deg.abs() <= 0.1 {
        return draw_vector_icon(dc, factory, rect, icon, color);
    }
    let center = pt(rect.x + rect.w * 0.5, rect.y + rect.h * 0.5);
    let mut prev = Matrix3x2::identity();
    unsafe {
        dc.GetTransform(&mut prev);
        dc.SetTransform(&(Matrix3x2::rotation_around(angle_deg, center) * prev));
    }
    let res = draw_vector_icon(dc, factory, rect, icon, color);
    unsafe {
        dc.SetTransform(&prev);
    }
    res
}

pub(super) fn draw_rotated_pill_fx(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    rect: RectF,
    icon: VectorIcon,
    hovered: bool,
    active: bool,
    accent: &str,
    angle_deg: f32,
) -> Result<()> {
    let fill = if active {
        hex_color(accent, 0.24)
    } else if hovered {
        rgba(255, 255, 255, 0.14)
    } else {
        rgba(0, 0, 0, 0.0)
    };
    let border = if active { hex_color(accent, 0.65) } else { rgba(0, 0, 0, 0.0) };
    if fill.a > 0.0 || border.a > 0.0 {
        draw_rounded_card(dc, rect, 7.0, fill, border, 1.0)?;
    }
    let fg = if active {
        hex_color(accent, 0.98)
    } else if hovered {
        rgba(255, 255, 255, 0.98)
    } else {
        rgba(218, 218, 228, 0.88)
    };
    draw_rotated_vector_icon(dc, Some(factory), rect, icon, fg, angle_deg)
}

#[allow(dead_code)]
pub(super) fn draw_icon_badge(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    rect: RectF,
    radius: f32,
    icon: VectorIcon,
    tint_hex: &str,
) -> Result<()> {
    draw_rounded_card(
        dc,
        rect,
        radius,
        hex_color(tint_hex, 0.14),
        hex_color(tint_hex, 0.36),
        1.0,
    )?;
    let pad = (rect.w.min(rect.h) * 0.22).clamp(3.0, 7.0);
    draw_vector_icon(
        dc,
        Some(factory),
        RectF {
            x: rect.x + pad,
            y: rect.y + pad,
            w: (rect.w - pad * 2.0).max(8.0),
            h: (rect.h - pad * 2.0).max(8.0),
        },
        icon,
        hex_color(tint_hex, 0.96),
    )
}

pub(super) fn draw_vector_pill(
    dc: &ID2D1DeviceContext,
    rect_opt: Option<RectF>,
    icon: VectorIcon,
    hovered: bool,
    active: bool,
    accent: &str,
) -> Result<()> {
    let Some(rect) = rect_opt else {
        return Ok(());
    };
    let is_close = icon == VectorIcon::Close;
    let fill = if active {
        hex_color(accent, 0.24)
    } else if hovered {
        if is_close { rgba(220, 53, 69, 0.85) } else { rgba(255, 255, 255, 0.14) }
    } else {
        rgba(0, 0, 0, 0.0)
    };
    let border = if active { hex_color(accent, 0.65) } else { rgba(0, 0, 0, 0.0) };
    if fill.a > 0.0 || border.a > 0.0 {
        draw_rounded_card(dc, rect, 7.0, fill, border, 1.0)?;
    }
    let fg = if active {
        hex_color(accent, 0.98)
    } else if hovered {
        rgba(255, 255, 255, 0.98)
    } else {
        rgba(218, 218, 228, 0.88)
    };
    draw_vector_icon(dc, None, rect, icon, fg)
}

pub(super) fn draw_vector_button(
    dc: &ID2D1DeviceContext,
    rect_opt: Option<RectF>,
    icon: VectorIcon,
    hovered: bool,
) -> Result<()> {
    let Some(rect) = rect_opt else {
        return Ok(());
    };
    let fill = if hovered { rgba(70, 70, 80, 0.95) } else { rgba(52, 52, 60, 0.90) };
    draw_rounded_card(dc, rect, 7.0, fill, rgba(255, 255, 255, 0.10), 1.0)?;
    draw_vector_icon(dc, None, rect, icon, rgba(242, 242, 248, 0.94))
}
