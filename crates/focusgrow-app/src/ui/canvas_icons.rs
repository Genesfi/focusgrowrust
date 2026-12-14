use anyhow::Result;
use focusgrow_gfx::{CanvasBackend, Color, PathSegment, Point, Rect, StrokeStyle};

use super::canvas_primitives::draw_rounded_card;
use super::icons::VectorIcon;
use super::types::RectF;

pub(super) fn draw_vector_icon(
    c: &mut dyn CanvasBackend,
    rect: RectF,
    icon: VectorIcon,
    color: Color,
) -> Result<()> {
    let cx = rect.x + rect.w * 0.5;
    let cy = rect.y + rect.h * 0.5;
    let s = rect.w.min(rect.h);
    let r = (s * 0.255).max(2.6);

    match icon {
        VectorIcon::Minimize => {
            c.draw_line(
                Point::new(cx - r, cy),
                Point::new(cx + r, cy),
                color,
                StrokeStyle::round(1.55),
            )?;
        }
        VectorIcon::Maximize => {
            c.stroke_rounded_rect(
                Rect::new(cx - r, cy - r, r * 2.0, r * 2.0),
                1.6,
                color,
                StrokeStyle::round(1.35),
            )?;
        }
        VectorIcon::Close | VectorIcon::CloseSoft => {
            let d = (r * 0.86).max(3.0);
            c.draw_line(
                Point::new(cx - d, cy - d),
                Point::new(cx + d, cy + d),
                color,
                StrokeStyle::round(1.5),
            )?;
            c.draw_line(
                Point::new(cx + d, cy - d),
                Point::new(cx - d, cy + d),
                color,
                StrokeStyle::round(1.5),
            )?;
        }
        VectorIcon::Target => {
            let r1 = (r * 1.0).max(4.4);
            let r2 = (r * 0.56).max(2.4);
            let r3 = (r * 0.22).max(1.1);
            c.stroke_circle(Point::new(cx, cy), r1, color, StrokeStyle::round(1.35))?;
            c.stroke_circle(Point::new(cx, cy), r2, color, StrokeStyle::round(1.2))?;
            c.fill_circle(Point::new(cx, cy), r3, color)?;
        }
        VectorIcon::ChevronUp => {
            let dx = (r * 0.88).max(3.0);
            let dy = (r * 0.44).max(1.8);
            c.stroke_path(
                &[
                    PathSegment::MoveTo(Point::new(cx - dx, cy + dy)),
                    PathSegment::LineTo(Point::new(cx, cy - dy)),
                    PathSegment::LineTo(Point::new(cx + dx, cy + dy)),
                ],
                color,
                StrokeStyle::round(1.6),
            )?;
        }
        VectorIcon::ChevronDown => {
            let dx = (r * 0.88).max(3.0);
            let dy = (r * 0.44).max(1.8);
            c.stroke_path(
                &[
                    PathSegment::MoveTo(Point::new(cx - dx, cy - dy)),
                    PathSegment::LineTo(Point::new(cx, cy + dy)),
                    PathSegment::LineTo(Point::new(cx + dx, cy - dy)),
                ],
                color,
                StrokeStyle::round(1.6),
            )?;
        }
        VectorIcon::PlayTri => {
            let h_r = (s * 0.20).clamp(3.2, 7.2);
            c.fill_path(
                &[
                    PathSegment::MoveTo(Point::new(cx - h_r * 0.52, cy - h_r)),
                    PathSegment::LineTo(Point::new(cx + h_r * 1.05, cy)),
                    PathSegment::LineTo(Point::new(cx - h_r * 0.52, cy + h_r)),
                    PathSegment::Close,
                ],
                color,
            )?;
        }
        VectorIcon::PauseBars => {
            let bw = (s * 0.08).clamp(1.8, 3.0);
            let bh = (s * 0.36).clamp(6.8, 13.0);
            let gap = (s * 0.09).clamp(1.8, 3.2);
            c.fill_rounded_rect(
                Rect::new(cx - gap * 0.5 - bw, cy - bh * 0.5, bw, bh),
                0.8,
                color,
            )?;
            c.fill_rounded_rect(
                Rect::new(cx + gap * 0.5, cy - bh * 0.5, bw, bh),
                0.8,
                color,
            )?;
        }
        VectorIcon::StopSquare => {
            let side = (s * 0.34).clamp(6.2, 11.5);
            c.fill_rounded_rect(
                Rect::new(cx - side * 0.5, cy - side * 0.5, side, side),
                1.2,
                color,
            )?;
        }
        VectorIcon::Ban => {
            let rad = (r * 0.92).max(4.0);
            c.stroke_circle(Point::new(cx, cy), rad, color, StrokeStyle::round(1.35))?;
            let d = rad * 0.68;
            c.draw_line(
                Point::new(cx - d, cy - d),
                Point::new(cx + d, cy + d),
                color,
                StrokeStyle::round(1.35),
            )?;
        }
        VectorIcon::Clock => {
            let rad = (r * 0.96).max(4.2);
            c.stroke_circle(Point::new(cx, cy), rad, color, StrokeStyle::round(1.35))?;
            c.draw_line(
                Point::new(cx, cy),
                Point::new(cx, cy - rad * 0.55),
                color,
                StrokeStyle::round(1.3),
            )?;
            c.draw_line(
                Point::new(cx, cy),
                Point::new(cx + rad * 0.48, cy + rad * 0.15),
                color,
                StrokeStyle::round(1.3),
            )?;
        }
        VectorIcon::Search => {
            let rad = (r * 0.72).max(3.2);
            let gcx = cx - r * 0.18;
            let gcy = cy - r * 0.18;
            c.stroke_circle(Point::new(gcx, gcy), rad, color, StrokeStyle::round(1.35))?;
            c.draw_line(
                Point::new(gcx + rad * 0.72, gcy + rad * 0.72),
                Point::new(cx + r * 0.96, cy + r * 0.96),
                color,
                StrokeStyle::round(1.5),
            )?;
        }
        VectorIcon::Headphones => {
            let arch_r = (r * 0.95).max(4.2);
            let arch_cy = cy + r * 0.14;
            c.draw_arc(
                Point::new(cx, arch_cy),
                arch_r,
                -90.0,
                180.0,
                color,
                StrokeStyle::round(1.45),
            )?;
            let cup_w = (r * 0.44).max(2.0);
            let cup_h = (r * 0.76).max(3.2);
            c.fill_rounded_rect(
                Rect::new(cx - arch_r - cup_w * 0.25, arch_cy - cup_h * 0.15, cup_w, cup_h),
                1.4,
                color,
            )?;
            c.fill_rounded_rect(
                Rect::new(cx + arch_r - cup_w * 0.75, arch_cy - cup_h * 0.15, cup_w, cup_h),
                1.4,
                color,
            )?;
        }
        VectorIcon::Keyboard => {
            c.stroke_rounded_rect(
                Rect::new(cx - r * 1.25, cy - r * 0.78, r * 2.5, r * 1.56),
                2.0,
                color,
                StrokeStyle::round(1.35),
            )?;
            for kx in [-0.72f32, -0.24, 0.24, 0.72] {
                c.fill_circle(Point::new(cx + r * kx, cy - r * 0.26), 0.75, color)?;
            }
            c.draw_line(
                Point::new(cx - r * 0.65, cy + r * 0.34),
                Point::new(cx + r * 0.65, cy + r * 0.34),
                color,
                StrokeStyle::round(1.3),
            )?;
        }
        VectorIcon::Flame => {
            let sx = r * 0.85;
            let sy = r * 1.08;
            c.stroke_path(
                &[
                    PathSegment::MoveTo(Point::new(cx, cy - sy)),
                    PathSegment::CubicTo {
                        c1: Point::new(cx + sx * 1.15, cy - sy * 0.25),
                        c2: Point::new(cx + sx * 1.1, cy + sy * 0.85),
                        to: Point::new(cx, cy + sy * 0.96),
                    },
                    PathSegment::CubicTo {
                        c1: Point::new(cx - sx * 1.1, cy + sy * 0.85),
                        c2: Point::new(cx - sx * 1.05, cy - sy * 0.2),
                        to: Point::new(cx, cy - sy),
                    },
                ],
                color,
                StrokeStyle::round(1.35),
            )?;
        }
        VectorIcon::Cricket => {
            c.stroke_circle(Point::new(cx, cy + r * 0.12), r * 0.52, color, StrokeStyle::round(1.3))?;
            c.draw_line(
                Point::new(cx - r * 0.18, cy - r * 0.52),
                Point::new(cx - r * 0.52, cy - r * 0.96),
                color,
                StrokeStyle::round(1.15),
            )?;
            c.draw_line(
                Point::new(cx + r * 0.18, cy - r * 0.52),
                Point::new(cx + r * 0.52, cy - r * 0.96),
                color,
                StrokeStyle::round(1.15),
            )?;
        }
        VectorIcon::CloudRain => {
            let cw = r * 1.9;
            let ch = r * 0.88;
            c.stroke_rounded_rect(
                Rect::new(cx - cw * 0.5, cy - r * 0.74, cw, ch),
                ch * 0.48,
                color,
                StrokeStyle::round(1.3),
            )?;
            for dx in [-0.45f32, 0.0, 0.45] {
                c.draw_line(
                    Point::new(cx + r * dx, cy + r * 0.36),
                    Point::new(cx + r * (dx - 0.14), cy + r * 0.88),
                    color,
                    StrokeStyle::round(1.3),
                )?;
            }
        }
        VectorIcon::CloudLightning => {
            let cw = r * 1.9;
            let ch = r * 0.84;
            c.stroke_rounded_rect(
                Rect::new(cx - cw * 0.5, cy - r * 0.74, cw, ch),
                ch * 0.48,
                color,
                StrokeStyle::round(1.3),
            )?;
            c.stroke_path(
                &[
                    PathSegment::MoveTo(Point::new(cx + r * 0.14, cy + r * 0.08)),
                    PathSegment::LineTo(Point::new(cx - r * 0.18, cy + r * 0.52)),
                    PathSegment::LineTo(Point::new(cx + r * 0.16, cy + r * 0.52)),
                    PathSegment::LineTo(Point::new(cx - r * 0.14, cy + r * 1.02)),
                ],
                color,
                StrokeStyle::round(1.35),
            )?;
        }
        VectorIcon::Wind => {
            for (dy, end_x) in [(-0.46f32, 0.85f32), (0.0, 1.05), (0.46, 0.65)] {
                let py = cy + r * dy;
                c.draw_line(
                    Point::new(cx - r * 1.0, py),
                    Point::new(cx + r * end_x, py),
                    color,
                    StrokeStyle::round(1.35),
                )?;
            }
        }
        VectorIcon::Waves => {
            for row_y in [-0.36f32, 0.28] {
                let py = cy + r * row_y;
                let sx = r * 0.96;
                c.stroke_path(
                    &[
                        PathSegment::MoveTo(Point::new(cx - sx, py)),
                        PathSegment::CubicTo {
                            c1: Point::new(cx - sx * 0.35, py - r * 0.38),
                            c2: Point::new(cx + sx * 0.35, py + r * 0.38),
                            to: Point::new(cx + sx, py),
                        },
                    ],
                    color,
                    StrokeStyle::round(1.35),
                )?;
            }
        }
        VectorIcon::PulseWave => {
            c.stroke_path(
                &[
                    PathSegment::MoveTo(Point::new(cx - r * 1.08, cy + r * 0.1)),
                    PathSegment::LineTo(Point::new(cx - r * 0.45, cy + r * 0.1)),
                    PathSegment::LineTo(Point::new(cx - r * 0.15, cy - r * 0.72)),
                    PathSegment::LineTo(Point::new(cx + r * 0.20, cy + r * 0.72)),
                    PathSegment::LineTo(Point::new(cx + r * 0.48, cy - r * 0.05)),
                    PathSegment::LineTo(Point::new(cx + r * 1.08, cy - r * 0.05)),
                ],
                color,
                StrokeStyle::round(1.35),
            )?;
        }
        VectorIcon::Moon => {
            let rm = (r * 0.92).max(4.0);
            c.stroke_path(
                &[
                    PathSegment::MoveTo(Point::new(cx + rm * 0.25, cy - rm * 0.92)),
                    PathSegment::CubicTo {
                        c1: Point::new(cx - rm * 1.1, cy - rm * 0.75),
                        c2: Point::new(cx - rm * 1.0, cy + rm * 0.95),
                        to: Point::new(cx + rm * 0.55, cy + rm * 0.85),
                    },
                    PathSegment::CubicTo {
                        c1: Point::new(cx - rm * 0.25, cy + rm * 0.55),
                        c2: Point::new(cx - rm * 0.3, cy - rm * 0.45),
                        to: Point::new(cx + rm * 0.25, cy - rm * 0.92),
                    },
                ],
                color,
                StrokeStyle::round(1.35),
            )?;
        }
        VectorIcon::Bell => {
            let rad = (r * 0.75).max(3.2);
            c.draw_arc(Point::new(cx, cy), rad, -90.0, 180.0, color, StrokeStyle::round(1.35))?;
            c.draw_line(
                Point::new(cx - rad * 1.15, cy + rad * 0.55),
                Point::new(cx + rad * 1.15, cy + rad * 0.55),
                color,
                StrokeStyle::round(1.35),
            )?;
            c.fill_circle(Point::new(cx, cy + rad * 0.92), 1.3, color)?;
        }
        VectorIcon::Globe => {
            let rad = (r * 0.94).max(4.0);
            c.stroke_circle(Point::new(cx, cy), rad, color, StrokeStyle::round(1.3))?;
            c.draw_line(
                Point::new(cx - rad * 0.95, cy),
                Point::new(cx + rad * 0.95, cy),
                color,
                StrokeStyle::round(1.15),
            )?;
            c.draw_line(
                Point::new(cx, cy - rad * 0.95),
                Point::new(cx, cy + rad * 0.95),
                color,
                StrokeStyle::round(1.1),
            )?;
        }
        VectorIcon::Refresh => {
            let rad = (r * 0.88).max(3.8);
            c.draw_arc(Point::new(cx, cy), rad, 30.0, 280.0, color, StrokeStyle::round(1.4))?;
            let a = (310.0 - 90.0f32).to_radians();
            let tip = Point::new(cx + rad * a.cos(), cy + rad * a.sin());
            c.fill_circle(tip, 1.5, color)?;
        }
        VectorIcon::SkipPrev => {
            let h_r = (s * 0.17).clamp(2.6, 6.0);
            let bar_w = (s * 0.07).clamp(1.3, 2.2);
            let bar_x = cx - h_r * 1.15;
            c.fill_rounded_rect(Rect::new(bar_x, cy - h_r, bar_w, h_r * 2.0), 0.5, color)?;
            let tip_x = bar_x + bar_w + 0.6;
            let base_x = cx + h_r * 1.05;
            c.fill_path(
                &[
                    PathSegment::MoveTo(Point::new(base_x, cy - h_r)),
                    PathSegment::LineTo(Point::new(tip_x, cy)),
                    PathSegment::LineTo(Point::new(base_x, cy + h_r)),
                    PathSegment::Close,
                ],
                color,
            )?;
        }
        VectorIcon::SkipNext => {
            let h_r = (s * 0.17).clamp(2.6, 6.0);
            let bar_w = (s * 0.07).clamp(1.3, 2.2);
            let bar_x = cx + h_r * 1.15 - bar_w;
            c.fill_rounded_rect(Rect::new(bar_x, cy - h_r, bar_w, h_r * 2.0), 0.5, color)?;
            let base_x = cx - h_r * 1.05;
            let tip_x = bar_x - 0.6;
            c.fill_path(
                &[
                    PathSegment::MoveTo(Point::new(base_x, cy - h_r)),
                    PathSegment::LineTo(Point::new(tip_x, cy)),
                    PathSegment::LineTo(Point::new(base_x, cy + h_r)),
                    PathSegment::Close,
                ],
                color,
            )?;
        }
        VectorIcon::Gear => {
            let r_outer = (r * 1.06).max(4.8);
            let inner = (r * 0.36).max(1.7);
            c.stroke_circle(Point::new(cx, cy), r_outer * 0.78, color, StrokeStyle::round(1.6))?;
            for i in 0..8 {
                let a = (i as f32 / 8.0) * std::f32::consts::TAU;
                c.draw_line(
                    Point::new(cx + r_outer * 0.72 * a.cos(), cy + r_outer * 0.72 * a.sin()),
                    Point::new(cx + r_outer * 1.02 * a.cos(), cy + r_outer * 1.02 * a.sin()),
                    color,
                    StrokeStyle::round(1.5),
                )?;
            }
            c.stroke_circle(Point::new(cx, cy), inner, color, StrokeStyle::round(1.2))?;
        }
        VectorIcon::Palette => {
            let rad = (r * 0.96).max(4.2);
            c.stroke_circle(Point::new(cx, cy), rad, color, StrokeStyle::round(1.3))?;
            for (dx, dy) in [(-0.35, -0.2), (0.05, -0.4), (0.4, -0.05)] {
                c.fill_circle(Point::new(cx + rad * dx, cy + rad * dy), 1.2, color)?;
            }
        }
        VectorIcon::Smartphone => {
            let w = (r * 1.35).max(5.5);
            let h = (r * 2.15).max(8.5);
            c.stroke_rounded_rect(
                Rect::new(cx - w * 0.5, cy - h * 0.5, w, h),
                1.8,
                color,
                StrokeStyle::round(1.35),
            )?;
            c.fill_circle(Point::new(cx, cy + h * 0.32), 0.9, color)?;
        }
        VectorIcon::PipPop => {
            let w = r * 2.1;
            let h = r * 1.65;
            c.stroke_rounded_rect(
                Rect::new(cx - w * 0.5, cy - h * 0.5, w, h),
                1.8,
                color,
                StrokeStyle::round(1.3),
            )?;
            c.fill_rounded_rect(
                Rect::new(cx + w * 0.04, cy + h * 0.02, w * 0.38, h * 0.34),
                1.0,
                color,
            )?;
        }
        VectorIcon::RingCircle => {
            c.stroke_circle(Point::new(cx, cy), (r * 0.9).max(3.6), color, StrokeStyle::round(1.5))?;
        }
        VectorIcon::HourglassMini => {
            let dx = r * 0.72;
            let dy = r * 0.85;
            c.draw_line(Point::new(cx - dx, cy - dy), Point::new(cx + dx, cy - dy), color, StrokeStyle::round(1.35))?;
            c.draw_line(Point::new(cx - dx, cy + dy), Point::new(cx + dx, cy + dy), color, StrokeStyle::round(1.35))?;
            c.draw_line(Point::new(cx - dx * 0.85, cy - dy), Point::new(cx + dx * 0.85, cy + dy), color, StrokeStyle::round(1.2))?;
            c.draw_line(Point::new(cx + dx * 0.85, cy - dy), Point::new(cx - dx * 0.85, cy + dy), color, StrokeStyle::round(1.2))?;
        }
        VectorIcon::BarsMini => {
            for (dx, h_fac) in [(-0.55f32, 0.55f32), (0.0, 0.95), (0.55, 0.70)] {
                let bh = r * 1.6 * h_fac;
                c.fill_rounded_rect(
                    Rect::new(cx + r * dx - 1.0, cy + r * 0.8 - bh, 2.0, bh),
                    0.8,
                    color,
                )?;
            }
        }
        VectorIcon::DotsMini => {
            for i in 0..6 {
                let a = (i as f32 / 6.0) * std::f32::consts::TAU;
                c.fill_circle(
                    Point::new(cx + r * 0.82 * a.cos(), cy + r * 0.82 * a.sin()),
                    1.3,
                    color,
                )?;
            }
        }
        VectorIcon::OrbitMini => {
            c.stroke_circle(Point::new(cx, cy), r * 0.85, color, StrokeStyle::round(1.1))?;
            c.fill_circle(Point::new(cx + r * 0.85, cy), 1.6, color)?;
            c.fill_circle(Point::new(cx, cy), 1.8, color)?;
        }
        VectorIcon::BarChart => {
            for (dx, h_fac) in [(-0.58f32, 0.48f32), (0.0, 0.92), (0.58, 0.68)] {
                let bh = r * 1.65 * h_fac;
                c.fill_rounded_rect(
                    Rect::new(cx + r * dx - 1.2, cy + r * 0.85 - bh, 2.4, bh),
                    0.8,
                    color,
                )?;
            }
        }
        VectorIcon::CapsulePill => {
            let pw = (r * 2.15).max(8.0);
            let ph = (r * 1.15).max(4.5);
            c.stroke_rounded_rect(
                Rect::new(cx - pw * 0.5, cy - ph * 0.5, pw, ph),
                ph * 0.5,
                color,
                StrokeStyle::round(1.35),
            )?;
            c.fill_circle(Point::new(cx - pw * 0.22, cy), 1.2, color)?;
        }
        VectorIcon::PopOut => {
            let bx = cx - r * 0.94;
            let by = cy - r * 0.94;
            let bw = r * 1.88;
            c.stroke_rounded_rect(
                Rect::new(bx, by, bw, bw),
                1.6,
                color,
                StrokeStyle::round(1.3),
            )?;
            c.draw_line(
                Point::new(cx - r * 0.1, cy + r * 0.1),
                Point::new(cx + r * 0.9, cy - r * 0.9),
                color,
                StrokeStyle::round(1.35),
            )?;
        }
        VectorIcon::Person => {
            let rad = (r * 1.05).max(4.6);
            c.stroke_circle(
                Point::new(cx, cy - rad * 0.44),
                rad * 0.44,
                color,
                StrokeStyle::round(1.3),
            )?;
            c.draw_arc(
                Point::new(cx, cy + rad * 0.85),
                rad * 0.85,
                -70.0,
                140.0,
                color,
                StrokeStyle::round(1.3),
            )?;
        }
        _ => {
            c.stroke_circle(Point::new(cx, cy), r * 0.85, color, StrokeStyle::round(1.3))?;
        }
    }
    Ok(())
}

pub(super) fn draw_vector_pill_fx(
    c: &mut dyn CanvasBackend,
    rect: RectF,
    icon: VectorIcon,
    hovered: bool,
    active: bool,
    accent: &str,
) -> Result<()> {
    draw_vector_pill(c, Some(rect), icon, hovered, active, accent)
}

pub(super) fn draw_icon_badge(
    c: &mut dyn CanvasBackend,
    rect: RectF,
    radius: f32,
    icon: VectorIcon,
    tint_hex: &str,
) -> Result<()> {
    draw_rounded_card(
        c,
        rect,
        radius,
        Color::from_hex(tint_hex, 0.14),
        Color::from_hex(tint_hex, 0.36),
        1.0,
    )?;
    let pad = (rect.w.min(rect.h) * 0.16).max(3.0);
    let inner = RectF {
        x: rect.x + pad,
        y: rect.y + pad,
        w: (rect.w - pad * 2.0).max(8.0),
        h: (rect.h - pad * 2.0).max(8.0),
    };
    draw_vector_icon(c, inner, icon, Color::from_hex(tint_hex, 0.96))
}

pub(super) fn draw_vector_pill(
    c: &mut dyn CanvasBackend,
    rect_opt: Option<RectF>,
    icon: VectorIcon,
    hovered: bool,
    active: bool,
    accent: &str,
) -> Result<()> {
    let Some(rect) = rect_opt else {
        return Ok(());
    };
    let fill = if active {
        Color::from_hex(accent, 0.24)
    } else if hovered {
        Color::rgba(62, 62, 72, 0.92)
    } else {
        Color::rgba(44, 44, 52, 0.80)
    };
    let border = if active {
        Color::from_hex(accent, 0.65)
    } else {
        Color::rgba(255, 255, 255, 0.09)
    };
    let fg = if active {
        Color::from_hex(accent, 0.98)
    } else {
        Color::rgba(240, 240, 248, 0.94)
    };
    draw_rounded_card(c, rect, 7.0, fill, border, 1.0)?;
    draw_vector_icon(c, rect, icon, fg)
}
