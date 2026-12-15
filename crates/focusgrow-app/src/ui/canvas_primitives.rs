use anyhow::Result;
use focusgrow_core::{FocusTimer, SessionPhase};
use focusgrow_gfx::{
    CanvasBackend, Color, FontWeight, Point, Rect, StrokeStyle, TextAlign, TextStyle,
};

use super::canvas_icons::draw_vector_icon;
use super::icons::VectorIcon;
use super::types::{ControlId, RectF, RenderView};

#[inline]
pub(super) fn to_rect(r: RectF) -> Rect {
    Rect::new(r.x, r.y, r.w, r.h)
}

pub(super) fn draw_rounded_card(
    c: &mut dyn CanvasBackend,
    rect: RectF,
    radius: f32,
    fill: Color,
    border: Color,
    border_w: f32,
) -> Result<()> {
    let r = to_rect(rect);
    c.fill_rounded_rect(r, radius, fill)?;
    if border_w > 0.0 && border.a > 0.0 {
        c.stroke_rounded_rect(r, radius, border, StrokeStyle::solid(border_w))?;
    }
    Ok(())
}

pub(super) fn draw_slider_track(
    c: &mut dyn CanvasBackend,
    rect: RectF,
    norm: f32,
    accent: &str,
) -> Result<()> {
    let cy = rect.y + rect.h * 0.5;
    let t = norm.clamp(0.0, 1.0);
    c.fill_rounded_rect(
        Rect::new(rect.x, cy - 3.0, rect.w, 6.0),
        3.0,
        Color::rgba(60, 60, 70, 0.95),
    )?;
    let fill_w = (rect.w * t).max(3.0).min(rect.w.max(3.0));
    c.fill_rounded_rect(
        Rect::new(rect.x, cy - 3.0, fill_w, 6.0),
        3.0,
        Color::from_hex(accent, 0.96),
    )?;
    c.fill_circle(
        Point::new(rect.x + rect.w * t, cy),
        6.0,
        Color::rgba(255, 255, 255, 0.98),
    )
}

pub(super) fn draw_dashed_divider(
    c: &mut dyn CanvasBackend,
    x: f32,
    y: f32,
    w: f32,
) -> Result<()> {
    c.draw_line(
        Point::new(x, y),
        Point::new(x + w, y),
        Color::rgba(255, 255, 255, 0.10),
        StrokeStyle {
            width: 1.0,
            round_cap: false,
            dash: Some((4.0, 4.0)),
        },
    )
}

pub(super) fn draw_switch_pill(
    c: &mut dyn CanvasBackend,
    pill: RectF,
    enabled: bool,
    accent: &str,
) -> Result<()> {
    let pill_fill = if enabled {
        Color::from_hex(accent, 0.95)
    } else {
        Color::rgba(70, 70, 78, 0.95)
    };
    draw_rounded_card(
        c,
        pill,
        pill.h * 0.5,
        pill_fill,
        Color::rgba(255, 255, 255, 0.12),
        0.5,
    )?;
    let knob_r = (pill.h - 5.0).max(4.0) * 0.5;
    let cy = pill.y + pill.h * 0.5;
    let knob_x = if enabled {
        pill.x + pill.w - pill.h * 0.5
    } else {
        pill.x + pill.h * 0.5
    };
    c.fill_circle(Point::new(knob_x, cy), knob_r, Color::rgba(255, 255, 255, 0.98))
}

pub(super) fn draw_text(
    c: &mut dyn CanvasBackend,
    text: &str,
    rect: RectF,
    size: f32,
    weight: FontWeight,
    color: Color,
    align: TextAlign,
) -> Result<()> {
    c.draw_text(text, to_rect(rect), TextStyle::wrapped(size, weight, align), color)
}

pub(super) fn draw_text_nowrap(
    c: &mut dyn CanvasBackend,
    text: &str,
    rect: RectF,
    size: f32,
    weight: FontWeight,
    color: Color,
    align: TextAlign,
) -> Result<()> {
    c.draw_text(text, to_rect(rect), TextStyle::new(size, weight, align), color)
}

pub(super) fn draw_text_shadow(
    c: &mut dyn CanvasBackend,
    text: &str,
    rect: RectF,
    size: f32,
    weight: FontWeight,
    color: Color,
    align: TextAlign,
) -> Result<()> {
    let shadow_rect = RectF {
        x: rect.x + 1.0,
        y: rect.y + 1.0,
        w: rect.w,
        h: rect.h,
    };
    draw_text(
        c,
        text,
        shadow_rect,
        size,
        weight,
        Color::rgba(0, 0, 0, 0.72 * color.a),
        align,
    )?;
    draw_text(c, text, rect, size, weight, color, align)
}

pub(super) fn draw_text_shadow_nowrap(
    c: &mut dyn CanvasBackend,
    text: &str,
    rect: RectF,
    size: f32,
    weight: FontWeight,
    color: Color,
    align: TextAlign,
) -> Result<()> {
    let shadow_rect = RectF {
        x: rect.x + 1.0,
        y: rect.y + 1.0,
        w: rect.w,
        h: rect.h,
    };
    draw_text_nowrap(
        c,
        text,
        shadow_rect,
        size,
        weight,
        Color::rgba(0, 0, 0, 0.72 * color.a),
        align,
    )?;
    draw_text_nowrap(c, text, rect, size, weight, color, align)
}

pub(super) fn draw_text_outline(
    c: &mut dyn CanvasBackend,
    text: &str,
    rect: RectF,
    size: f32,
    weight: FontWeight,
    color: Color,
    align: TextAlign,
) -> Result<()> {
    let outline_c = Color::rgba(0, 0, 0, 0.72 * color.a);
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        draw_text_nowrap(
            c,
            text,
            RectF {
                x: rect.x + dx,
                y: rect.y + dy,
                w: rect.w,
                h: rect.h,
            },
            size,
            weight,
            outline_c,
            align,
        )?;
    }
    draw_text_nowrap(c, text, rect, size, weight, color, align)
}

pub(super) fn draw_text_outline_wrap(
    c: &mut dyn CanvasBackend,
    text: &str,
    rect: RectF,
    size: f32,
    weight: FontWeight,
    color: Color,
    align: TextAlign,
) -> Result<()> {
    let outline_c = Color::rgba(0, 0, 0, 0.72 * color.a);
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        draw_text(
            c,
            text,
            RectF {
                x: rect.x + dx,
                y: rect.y + dy,
                w: rect.w,
                h: rect.h,
            },
            size,
            weight,
            outline_c,
            align,
        )?;
    }
    draw_text(c, text, rect, size, weight, color, align)
}

pub(super) fn draw_segment_button(
    c: &mut dyn CanvasBackend,
    rect_opt: Option<RectF>,
    label: &str,
    active: bool,
    hovered: bool,
    accent: &str,
) -> Result<()> {
    let Some(rect) = rect_opt else {
        return Ok(());
    };
    let (fill, border, fg) = if active {
        (
            Color::from_hex(accent, 0.95),
            Color::rgba(255, 255, 255, 0.12),
            Color::contrast_fg(accent),
        )
    } else if hovered {
        (
            Color::rgba(58, 58, 66, 0.92),
            Color::rgba(255, 255, 255, 0.14),
            Color::rgba(240, 240, 248, 0.95),
        )
    } else {
        (
            Color::rgba(43, 43, 49, 0.88),
            Color::rgba(255, 255, 255, 0.07),
            Color::rgba(205, 205, 215, 0.90),
        )
    };
    draw_rounded_card(c, rect, 8.0, fill, border, 1.0)?;
    draw_text_nowrap(
        c,
        label,
        RectF {
            x: rect.x + 6.0,
            y: rect.y,
            w: (rect.w - 12.0).max(16.0),
            h: rect.h,
        },
        11.5,
        if active { FontWeight::Bold } else { FontWeight::Medium },
        fg,
        TextAlign::Center,
    )
}

pub(super) fn draw_guard_tab_pill_icon(
    c: &mut dyn CanvasBackend,
    rect_opt: Option<RectF>,
    label: &str,
    icon: Option<VectorIcon>,
    active: bool,
    hovered: bool,
    accent: &str,
) -> Result<()> {
    let Some(rect) = rect_opt else {
        return Ok(());
    };
    let (fill, border, fg) = if active {
        (
            Color::from_hex(accent, 0.96),
            Color::rgba(255, 255, 255, 0.14),
            Color::contrast_fg(accent),
        )
    } else if hovered {
        (
            Color::rgba(52, 52, 60, 0.80),
            Color::rgba(255, 255, 255, 0.08),
            Color::rgba(236, 236, 244, 0.96),
        )
    } else {
        (
            Color::TRANSPARENT,
            Color::TRANSPARENT,
            Color::rgba(182, 182, 192, 0.90),
        )
    };
    if fill.a > 0.0 || border.a > 0.0 {
        draw_rounded_card(c, rect, 7.0, fill, border, 1.0)?;
    }
    let weight = if active {
        FontWeight::Bold
    } else {
        FontWeight::Medium
    };
    if let Some(ic) = icon {
        let tw = c.measure_text(label, 11.1, weight);
        let icon_w = 12.0;
        let gap = 5.0;
        let start_x = rect.x + ((rect.w - (icon_w + gap + tw)).max(6.0)) * 0.5;
        draw_vector_icon(
            c,
            RectF {
                x: start_x,
                y: rect.y + (rect.h - 12.0) * 0.5,
                w: 12.0,
                h: 12.0,
            },
            ic,
            fg,
        )?;
        draw_text_nowrap(
            c,
            label,
            RectF {
                x: start_x + icon_w + gap,
                y: rect.y,
                w: (rect.x + rect.w - 4.0 - (start_x + icon_w + gap)).max(20.0),
                h: rect.h,
            },
            11.1,
            weight,
            fg,
            TextAlign::Leading,
        )
    } else {
        draw_text_nowrap(
            c,
            label,
            RectF {
                x: rect.x + 6.0,
                y: rect.y,
                w: (rect.w - 12.0).max(16.0),
                h: rect.h,
            },
            11.4,
            weight,
            fg,
            TextAlign::Center,
        )
    }
}

pub(super) fn draw_segment_button_icon(
    c: &mut dyn CanvasBackend,
    rect_opt: Option<RectF>,
    label: &str,
    icon: Option<VectorIcon>,
    active: bool,
    hovered: bool,
    accent: &str,
) -> Result<()> {
    let Some(rect) = rect_opt else {
        return Ok(());
    };
    let (fill, border, fg) = if active {
        (
            Color::from_hex(accent, 0.95),
            Color::rgba(255, 255, 255, 0.12),
            Color::contrast_fg(accent),
        )
    } else if hovered {
        (
            Color::rgba(58, 58, 66, 0.92),
            Color::rgba(255, 255, 255, 0.14),
            Color::rgba(240, 240, 248, 0.95),
        )
    } else {
        (
            Color::rgba(43, 43, 49, 0.88),
            Color::rgba(255, 255, 255, 0.07),
            Color::rgba(205, 205, 215, 0.90),
        )
    };
    draw_rounded_card(c, rect, 8.0, fill, border, 1.0)?;
    let weight = if active {
        FontWeight::Bold
    } else {
        FontWeight::Medium
    };
    if let Some(ic) = icon {
        let tw = c.measure_text(label, 11.1, weight);
        let icon_w = 12.0;
        let gap = 5.0;
        let start_x = rect.x + ((rect.w - (icon_w + gap + tw)).max(6.0)) * 0.5;
        draw_vector_icon(
            c,
            RectF {
                x: start_x,
                y: rect.y + (rect.h - 12.0) * 0.5,
                w: 12.0,
                h: 12.0,
            },
            ic,
            fg,
        )?;
        draw_text_nowrap(
            c,
            label,
            RectF {
                x: start_x + icon_w + gap,
                y: rect.y,
                w: (rect.x + rect.w - 4.0 - (start_x + icon_w + gap)).max(20.0),
                h: rect.h,
            },
            11.1,
            weight,
            fg,
            TextAlign::Leading,
        )
    } else {
        draw_text_nowrap(
            c,
            label,
            RectF {
                x: rect.x + 6.0,
                y: rect.y,
                w: (rect.w - 12.0).max(16.0),
                h: rect.h,
            },
            11.5,
            weight,
            fg,
            TextAlign::Center,
        )
    }
}

pub(super) fn draw_subtle_button(
    c: &mut dyn CanvasBackend,
    rect_opt: Option<RectF>,
    label: &str,
    hovered: bool,
) -> Result<()> {
    let Some(rect) = rect_opt else {
        return Ok(());
    };
    let fill = if hovered {
        Color::rgba(70, 70, 80, 0.95)
    } else {
        Color::rgba(52, 52, 60, 0.90)
    };
    draw_rounded_card(c, rect, 7.0, fill, Color::rgba(255, 255, 255, 0.10), 1.0)?;
    draw_text_nowrap(
        c,
        label,
        RectF {
            x: rect.x + 6.0,
            y: rect.y,
            w: (rect.w - 12.0).max(12.0),
            h: rect.h,
        },
        11.5,
        FontWeight::SemiBold,
        Color::rgba(242, 242, 248, 0.94),
        TextAlign::Center,
    )
}

pub(super) fn draw_toggle_chip(
    c: &mut dyn CanvasBackend,
    rect_opt: Option<RectF>,
    label: &str,
    enabled: bool,
    hovered: bool,
    accent: &str,
) -> Result<()> {
    let Some(r) = rect_opt else {
        return Ok(());
    };
    let bg = if hovered {
        Color::rgba(55, 55, 64, 0.94)
    } else {
        Color::rgba(42, 42, 49, 0.88)
    };
    let border = if enabled {
        Color::from_hex(accent, 0.55)
    } else {
        Color::rgba(255, 255, 255, 0.07)
    };
    draw_rounded_card(c, r, 8.0, bg, border, 1.0)?;
    draw_text_nowrap(
        c,
        label,
        RectF {
            x: r.x + 10.0,
            y: r.y,
            w: (r.w - 50.0).max(36.0),
            h: r.h,
        },
        11.2,
        FontWeight::Medium,
        Color::rgba(236, 236, 244, 0.94),
        TextAlign::Leading,
    )?;
    draw_switch_pill(
        c,
        RectF {
            x: r.x + r.w - 42.0,
            y: r.y + (r.h - 18.0) * 0.5,
            w: 32.0,
            h: 18.0,
        },
        enabled,
        accent,
    )
}

pub(super) fn draw_setting_inline_row(
    c: &mut dyn CanvasBackend,
    rect: RectF,
    title: &str,
    sub: Option<&str>,
    enabled: bool,
    hovered: bool,
    accent: &str,
) -> Result<()> {
    if hovered {
        draw_rounded_card(
            c,
            rect,
            7.0,
            Color::rgba(255, 255, 255, 0.05),
            Color::TRANSPARENT,
            0.0,
        )?;
    }
    let tw = (rect.w - 52.0).max(80.0);
    if let Some(sub_txt) = sub {
        draw_text_nowrap(
            c,
            title,
            RectF { x: rect.x + 2.0, y: rect.y + 4.0, w: tw, h: 17.0 },
            11.6,
            FontWeight::SemiBold,
            Color::rgba(242, 242, 248, 0.96),
            TextAlign::Leading,
        )?;
        draw_text_nowrap(
            c,
            sub_txt,
            RectF { x: rect.x + 2.0, y: rect.y + 21.0, w: tw, h: 15.0 },
            10.2,
            FontWeight::Normal,
            Color::rgba(161, 161, 170, 0.88),
            TextAlign::Leading,
        )?;
    } else {
        draw_text_nowrap(
            c,
            title,
            RectF { x: rect.x + 2.0, y: rect.y, w: tw, h: rect.h },
            11.6,
            FontWeight::SemiBold,
            Color::rgba(242, 242, 248, 0.96),
            TextAlign::Leading,
        )?;
    }
    draw_switch_pill(
        c,
        RectF {
            x: rect.x + rect.w - 38.0,
            y: rect.y + (rect.h - 18.0) * 0.5,
            w: 34.0,
            h: 18.0,
        },
        enabled,
        accent,
    )
}

pub(super) fn draw_setting_card_row(
    c: &mut dyn CanvasBackend,
    rect: RectF,
    title: &str,
    sub: &str,
    toggle: Option<bool>,
    badge: Option<&str>,
    hovered: bool,
    accent: &str,
) -> Result<()> {
    let fill = if hovered {
        Color::rgba(48, 48, 54, 0.96)
    } else {
        Color::rgba(38, 38, 42, 0.94)
    };
    let border = if toggle == Some(true) {
        Color::from_hex(accent, 0.45)
    } else {
        Color::rgba(255, 255, 255, 0.07)
    };
    draw_rounded_card(c, rect, 10.0, fill, border, 1.0)?;
    let right_pad = if toggle.is_some() { 54.0 } else { 108.0 };
    let tw = (rect.w - 18.0 - right_pad).max(80.0);
    draw_text_nowrap(
        c,
        title,
        RectF { x: rect.x + 14.0, y: rect.y + 6.0, w: tw, h: 18.0 },
        12.0,
        FontWeight::SemiBold,
        Color::rgba(244, 244, 250, 0.96),
        TextAlign::Leading,
    )?;
    draw_text_nowrap(
        c,
        sub,
        RectF { x: rect.x + 14.0, y: rect.y + 24.0, w: tw, h: 16.0 },
        10.3,
        FontWeight::Normal,
        Color::rgba(161, 161, 170, 0.88),
        TextAlign::Leading,
    )?;

    if let Some(enabled) = toggle {
        draw_switch_pill(
            c,
            RectF {
                x: rect.x + rect.w - 48.0,
                y: rect.y + (rect.h - 18.0) * 0.5,
                w: 34.0,
                h: 18.0,
            },
            enabled,
            accent,
        )?;
    } else if let Some(btxt) = badge {
        let br = RectF {
            x: rect.x + rect.w - 102.0,
            y: rect.y + (rect.h - 26.0) * 0.5,
            w: 88.0,
            h: 26.0,
        };
        draw_rounded_card(
            c,
            br,
            7.0,
            Color::from_hex(accent, 0.16),
            Color::from_hex(accent, 0.55),
            1.0,
        )?;
        draw_text_nowrap(
            c,
            btxt,
            br,
            10.8,
            FontWeight::SemiBold,
            Color::rgba(245, 245, 252, 0.96),
            TextAlign::Center,
        )?;
    }
    Ok(())
}

pub(super) fn draw_accent_stepper_row(
    c: &mut dyn CanvasBackend,
    x: f32,
    y: f32,
    w: f32,
    label: &str,
    value_text: &str,
    minus_r: Option<RectF>,
    input_r: Option<RectF>,
    plus_r: Option<RectF>,
    hovered: Option<ControlId>,
    minus_id: ControlId,
    input_id: ControlId,
    plus_id: ControlId,
    is_editing: bool,
    accent: &str,
) -> Result<()> {
    let row = RectF { x, y, w, h: 36.0 };
    draw_rounded_card(
        c,
        row,
        9.0,
        Color::rgba(34, 34, 38, 0.82),
        Color::rgba(255, 255, 255, 0.08),
        1.0,
    )?;
    draw_text_nowrap(
        c,
        label,
        RectF {
            x: x + 12.0,
            y,
            w: (w - 154.0).max(60.0),
            h: 36.0,
        },
        12.0,
        FontWeight::SemiBold,
        Color::rgba(232, 232, 240, 0.96),
        TextAlign::Leading,
    )?;
    if let Some(mr) = minus_r {
        let fill = if hovered == Some(minus_id) {
            Color::rgba(70, 70, 80, 0.96)
        } else {
            Color::rgba(52, 52, 59, 0.94)
        };
        draw_rounded_card(c, mr, 6.0, fill, Color::rgba(255, 255, 255, 0.10), 1.0)?;
        draw_text_nowrap(
            c,
            "−",
            mr,
            13.0,
            FontWeight::Bold,
            Color::rgba(242, 242, 248, 0.96),
            TextAlign::Center,
        )?;
    }
    if let Some(ir) = input_r {
        if is_editing {
            draw_rounded_card(
                c,
                ir,
                6.0,
                Color::rgba(10, 12, 16, 0.58),
                Color::from_hex(accent, 0.85),
                1.2,
            )?;
        } else if hovered == Some(input_id) {
            draw_rounded_card(
                c,
                ir,
                6.0,
                Color::rgba(255, 255, 255, 0.06),
                Color::rgba(255, 255, 255, 0.16),
                1.0,
            )?;
        }
        draw_text_nowrap(
            c,
            value_text,
            ir,
            14.2,
            FontWeight::Bold,
            Color::from_hex(accent, 0.98),
            TextAlign::Center,
        )?;
        if let Some(pr) = plus_r {
            let unit_x = ir.x + ir.w + 2.0;
            let unit_w = (pr.x - unit_x - 2.0).max(20.0);
            draw_text_nowrap(
                c,
                "mins",
                RectF { x: unit_x, y, w: unit_w, h: 36.0 },
                11.0,
                FontWeight::Normal,
                Color::rgba(178, 178, 190, 0.88),
                TextAlign::Center,
            )?;
        }
    }
    if let Some(pr) = plus_r {
        let fill = if hovered == Some(plus_id) {
            Color::rgba(70, 70, 80, 0.96)
        } else {
            Color::rgba(52, 52, 59, 0.94)
        };
        draw_rounded_card(c, pr, 6.0, fill, Color::rgba(255, 255, 255, 0.10), 1.0)?;
        draw_text_nowrap(
            c,
            "+",
            pr,
            13.0,
            FontWeight::Bold,
            Color::rgba(242, 242, 248, 0.96),
            TextAlign::Center,
        )?;
    }
    Ok(())
}

pub(super) fn draw_icon_circle_button(
    c: &mut dyn CanvasBackend,
    rect_opt: Option<RectF>,
    icon: VectorIcon,
    fill: Color,
    border: Color,
    fg: Color,
    hovered: bool,
) -> Result<()> {
    let Some(rect) = rect_opt else {
        return Ok(());
    };
    let actual_fill = if hovered {
        Color {
            r: (fill.r + 0.08).min(1.0),
            g: (fill.g + 0.08).min(1.0),
            b: (fill.b + 0.08).min(1.0),
            a: (fill.a + 0.10).min(1.0),
        }
    } else {
        fill
    };
    let radius = rect.w.min(rect.h) * 0.5;
    draw_rounded_card(c, rect, radius, actual_fill, border, if border.a > 0.0 { 1.0 } else { 0.0 })?;
    draw_vector_icon(c, rect, icon, fg)
}

pub(super) fn draw_progress_arc(
    c: &mut dyn CanvasBackend,
    cx: f32,
    cy: f32,
    r: f32,
    stroke_w: f32,
    progress: f32,
    color: Color,
) -> Result<()> {
    let clamped = progress.clamp(0.0, 1.0);
    if clamped <= 0.001 {
        return Ok(());
    }
    if clamped >= 0.999 {
        return c.stroke_circle(Point::new(cx, cy), r, color, StrokeStyle::round(stroke_w));
    }
    c.draw_arc(
        Point::new(cx, cy),
        r,
        0.0,
        360.0 * clamped,
        color,
        StrokeStyle::round(stroke_w),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use focusgrow_gfx::SkiaCanvas;

    #[test]
    fn canvas_primitives_render_cleanly_on_skia() {
        let mut canvas = SkiaCanvas::new(360.0, 240.0, 1.0).unwrap();
        canvas.clear(Color::rgba(18, 18, 22, 1.0));

        draw_setting_card_row(
            &mut canvas,
            RectF { x: 12.0, y: 12.0, w: 336.0, h: 52.0 },
            "Posture Shield",
            "Remind every 25 minutes",
            Some(true),
            None,
            false,
            "#60CDFF",
        )
        .unwrap();
        draw_slider_track(
            &mut canvas,
            RectF { x: 16.0, y: 80.0, w: 200.0, h: 16.0 },
            0.65,
            "#60CDFF",
        )
        .unwrap();
        draw_segment_button(
            &mut canvas,
            Some(RectF { x: 16.0, y: 112.0, w: 110.0, h: 30.0 }),
            "Focus",
            true,
            false,
            "#60CDFF",
        )
        .unwrap();
        draw_progress_arc(&mut canvas, 280.0, 140.0, 36.0, 5.0, 0.75, Color::from_hex("#60CDFF", 1.0))
            .unwrap();

        assert!(canvas.as_rgba_bytes().iter().any(|&b| b > 30));
    }
}

pub(super) fn format_timer_subtitle(view: &RenderView<'_>) -> String {
    match view.config.timer_subtitle_mode.as_str() {
        "finishtime" => {
            let left = view.timer.total_periods().saturating_sub(view.timer.current_period());
            if left > 0 {
                let s = if left == 1 { "" } else { "s" };
                format!("Ends at {} • {} period{} left", view.ends_at_text, left, s)
            } else {
                format!("Ends at {} • Final period", view.ends_at_text)
            }
        }
        "totalrem" => {
            let total_str = FocusTimer::formatted_total_duration(view.timer.total_remaining_sec());
            format!("{total_str} total remaining")
        }
        _ => {
            let rem_sec = view.timer.remaining_sec();
            let cur = view.timer.current_period();
            let tot = view.timer.total_periods();
            match view.timer.phase() {
                SessionPhase::Resting => {
                    if rem_sec <= 60 && rem_sec > 0 {
                        format!("Break ends in {rem_sec}s")
                    } else {
                        let m = rem_sec.div_ceil(60);
                        let s = if m == 1 { "" } else { "s" };
                        format!("Break ends in {m} min{s}")
                    }
                }
                SessionPhase::Focusing => {
                    let has_more_breaks = cur < tot && !view.config.skip_breaks;
                    if has_more_breaks {
                        if rem_sec <= 600 {
                            if rem_sec <= 60 && rem_sec > 0 {
                                format!("Break in {rem_sec}s")
                            } else {
                                let m = rem_sec.div_ceil(60);
                                let s = if m == 1 { "" } else { "s" };
                                format!("Break in {m} min{s}")
                            }
                        } else if view.config.is_health_mode {
                            "Posture Guard active".to_string()
                        } else {
                            "Stay focused".to_string()
                        }
                    } else if view.config.skip_breaks && cur < tot {
                        if rem_sec <= 600 {
                            if rem_sec <= 60 && rem_sec > 0 {
                                format!("Next period in {rem_sec}s")
                            } else {
                                let m = rem_sec.div_ceil(60);
                                let s = if m == 1 { "" } else { "s" };
                                format!("Next period in {m} min{s}")
                            }
                        } else {
                            format!("Continuous focus ({cur}/{tot})")
                        }
                    } else if rem_sec <= 600 {
                        if rem_sec <= 60 && rem_sec > 0 {
                            format!("Final stretch ({rem_sec}s)")
                        } else {
                            let m = rem_sec.div_ceil(60);
                            format!("Final period ({m}m left)")
                        }
                    } else if view.config.is_health_mode {
                        "Final posture interval".to_string()
                    } else {
                        "Final focus period".to_string()
                    }
                }
                SessionPhase::Idle => "Focus session".to_string(),
            }
        }
    }
}

pub(super) fn format_completed_value(mins: u32, fmt: &str) -> String {
    match fmt {
        "decimal" => format!("{:.1} hours", mins as f32 / 60.0),
        "smart" if mins >= 60 => format!("{}h {}m", mins / 60, mins % 60),
        _ => format!("{mins} minutes"),
    }
}

pub(super) fn draw_neutral_segment_button(
    c: &mut dyn CanvasBackend,
    rect_opt: Option<RectF>,
    label: &str,
    icon: Option<VectorIcon>,
    active: bool,
    hovered: bool,
) -> Result<()> {
    let Some(rect) = rect_opt else {
        return Ok(());
    };
    let (fill, border, fg) = if active {
        (
            Color::rgba(56, 56, 64, 0.96),
            Color::rgba(255, 255, 255, 0.12),
            Color::rgba(246, 246, 250, 0.98),
        )
    } else if hovered {
        (
            Color::rgba(40, 40, 46, 0.72),
            Color::rgba(255, 255, 255, 0.06),
            Color::rgba(232, 232, 240, 0.94),
        )
    } else {
        (
            Color::rgba(0, 0, 0, 0.0),
            Color::rgba(0, 0, 0, 0.0),
            Color::rgba(164, 164, 174, 0.88),
        )
    };
    if fill.a > 0.0 || border.a > 0.0 {
        draw_rounded_card(c, rect, 7.0, fill, border, 1.0)?;
    }
    let weight = if active {
        FontWeight::SemiBold
    } else {
        FontWeight::Medium
    };
    if let Some(ic) = icon {
        let tw = c.measure_text(label, 11.4, weight);
        let icon_w = 13.0;
        let gap = 5.0;
        let start_x = rect.x + ((rect.w - (icon_w + gap + tw)).max(6.0)) * 0.5;
        draw_vector_icon(
            c,
            RectF {
                x: start_x,
                y: rect.y + (rect.h - 13.0) * 0.5,
                w: 13.0,
                h: 13.0,
            },
            ic,
            fg,
        )?;
        draw_text_nowrap(
            c,
            label,
            RectF {
                x: start_x + icon_w + gap,
                y: rect.y,
                w: (rect.x + rect.w - 4.0 - (start_x + icon_w + gap)).max(20.0),
                h: rect.h,
            },
            11.4,
            weight,
            fg,
            TextAlign::Leading,
        )
    } else {
        draw_text_nowrap(
            c,
            label,
            RectF {
                x: rect.x + 6.0,
                y: rect.y,
                w: (rect.w - 12.0).max(16.0),
                h: rect.h,
            },
            11.4,
            weight,
            fg,
            TextAlign::Center,
        )
    }
}
