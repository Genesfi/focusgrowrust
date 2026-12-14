use anyhow::Result;
use focusgrow_core::{FocusTimer, SessionPhase};
use focusgrow_gfx::dcomp::{
    create_text_format, create_text_format_single_line, hex_color, rgba,
};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_COLOR_F, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN, D2D_RECT_F, D2D_SIZE_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap1, ID2D1DeviceContext, ID2D1Factory1, ID2D1Geometry, ID2D1PathGeometry1,
    ID2D1StrokeStyle1, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE,
    D2D1_ARC_SIZE_SMALL, D2D1_CAP_STYLE_ROUND, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE,
    D2D1_INTERPOLATION_MODE_LINEAR, D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1,
    D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES1, D2D1_SWEEP_DIRECTION_CLOCKWISE,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_METRICS,
};
use windows_numerics::{Matrix3x2, Vector2};

use super::icons::{draw_vector_icon, VectorIcon};
use super::types::{ControlId, RectF, RenderView};

pub(super) fn pt(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

#[allow(dead_code)]
pub(super) fn draw_slider_track(dc: &ID2D1DeviceContext, rect: RectF, norm: f32, accent: &str) -> Result<()> {
    let cy = rect.y + rect.h * 0.5;
    let t = norm.clamp(0.0, 1.0);
    let track = D2D1_ROUNDED_RECT {
        rect: D2D_RECT_F { left: rect.x, top: cy - 3.0, right: rect.x + rect.w, bottom: cy + 3.0 },
        radiusX: 3.0,
        radiusY: 3.0,
    };
    let fill = D2D1_ROUNDED_RECT {
        rect: D2D_RECT_F {
            left: rect.x,
            top: cy - 3.0,
            right: (rect.x + rect.w * t).max(rect.x + 3.0),
            bottom: cy + 3.0,
        },
        radiusX: 3.0,
        radiusY: 3.0,
    };
    let bg_b = unsafe { dc.CreateSolidColorBrush(&rgba(60, 60, 70, 0.95), None) }?;
    let ac_b = unsafe { dc.CreateSolidColorBrush(&hex_color(accent, 0.96), None) }?;
    let knob_b = unsafe { dc.CreateSolidColorBrush(&rgba(255, 255, 255, 0.98), None) }?;
    unsafe {
        dc.FillRoundedRectangle(&track, &bg_b);
        dc.FillRoundedRectangle(&fill, &ac_b);
        dc.FillEllipse(&D2D1_ELLIPSE { point: pt(rect.x + rect.w * t, cy), radiusX: 6.0, radiusY: 6.0 }, &knob_b);
    }
    Ok(())
}

pub(super) fn draw_accent_stepper_row(
    dc: &ID2D1DeviceContext,
    dwrite: &IDWriteFactory,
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
    draw_rounded_card(dc, row, 9.0, rgba(34, 34, 38, 0.82), rgba(255, 255, 255, 0.08), 1.0)?;
    draw_text_nowrap(
        dc,
        dwrite,
        label,
        RectF { x: x + 12.0, y, w: (w - 154.0).max(60.0), h: 36.0 },
        12.0,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        rgba(232, 232, 240, 0.96),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    if let Some(mr) = minus_r {
        let fill = if hovered == Some(minus_id) { rgba(70, 70, 80, 0.96) } else { rgba(52, 52, 59, 0.94) };
        draw_rounded_card(dc, mr, 6.0, fill, rgba(255, 255, 255, 0.10), 1.0)?;
        draw_text_nowrap(dc, dwrite, "−", mr, 13.0, DWRITE_FONT_WEIGHT_BOLD, rgba(242, 242, 248, 0.96), DWRITE_TEXT_ALIGNMENT_CENTER)?;
    }
    if let Some(ir) = input_r {
        if is_editing {
            draw_rounded_card(dc, ir, 6.0, rgba(10, 12, 16, 0.58), hex_color(accent, 0.85), 1.2)?;
        } else if hovered == Some(input_id) {
            draw_rounded_card(dc, ir, 6.0, rgba(255, 255, 255, 0.06), rgba(255, 255, 255, 0.16), 1.0)?;
        }
        draw_text_nowrap(
            dc,
            dwrite,
            value_text,
            ir,
            14.2,
            DWRITE_FONT_WEIGHT_BOLD,
            hex_color(accent, 0.98),
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
        if let Some(pr) = plus_r {
            let unit_x = ir.x + ir.w + 2.0;
            let unit_w = (pr.x - unit_x - 2.0).max(20.0);
            draw_text_nowrap(
                dc,
                dwrite,
                "mins",
                RectF { x: unit_x, y, w: unit_w, h: 36.0 },
                11.0,
                DWRITE_FONT_WEIGHT_NORMAL,
                rgba(178, 178, 190, 0.88),
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
        }
    }
    if let Some(pr) = plus_r {
        let fill = if hovered == Some(plus_id) { rgba(70, 70, 80, 0.96) } else { rgba(52, 52, 59, 0.94) };
        draw_rounded_card(dc, pr, 6.0, fill, rgba(255, 255, 255, 0.10), 1.0)?;
        draw_text_nowrap(dc, dwrite, "+", pr, 13.0, DWRITE_FONT_WEIGHT_BOLD, rgba(242, 242, 248, 0.96), DWRITE_TEXT_ALIGNMENT_CENTER)?;
    }
    Ok(())
}

#[allow(dead_code)]
pub(super) fn draw_dashed_divider(dc: &ID2D1DeviceContext, x: f32, y: f32, w: f32) -> Result<()> {
    let brush = unsafe { dc.CreateSolidColorBrush(&rgba(255, 255, 255, 0.10), None) }?;
    let mut cur = x;
    unsafe {
        while cur < x + w {
            let end = (cur + 4.0).min(x + w);
            dc.DrawLine(pt(cur, y), pt(end, y), &brush, 1.0, None);
            cur += 8.0;
        }
    }
    Ok(())
}

#[allow(dead_code)]
pub(super) fn draw_setting_inline_row(
    dc: &ID2D1DeviceContext,
    dwrite: &IDWriteFactory,
    rect: RectF,
    title: &str,
    sub: Option<&str>,
    enabled: bool,
    hovered: bool,
    accent: &str,
) -> Result<()> {
    if hovered {
        draw_rounded_card(dc, rect, 7.0, rgba(255, 255, 255, 0.05), rgba(0, 0, 0, 0.0), 0.0)?;
    }
    let tw = (rect.w - 52.0).max(80.0);
    if let Some(sub_txt) = sub {
        draw_text_nowrap(dc, dwrite, title, RectF { x: rect.x + 2.0, y: rect.y + 4.0, w: tw, h: 17.0 }, 11.6, DWRITE_FONT_WEIGHT_SEMI_BOLD, rgba(242, 242, 248, 0.96), DWRITE_TEXT_ALIGNMENT_LEADING)?;
        draw_text_nowrap(dc, dwrite, sub_txt, RectF { x: rect.x + 2.0, y: rect.y + 21.0, w: tw, h: 15.0 }, 10.2, DWRITE_FONT_WEIGHT_NORMAL, rgba(161, 161, 170, 0.88), DWRITE_TEXT_ALIGNMENT_LEADING)?;
    } else {
        draw_text_nowrap(dc, dwrite, title, RectF { x: rect.x + 2.0, y: rect.y, w: tw, h: rect.h }, 11.6, DWRITE_FONT_WEIGHT_SEMI_BOLD, rgba(242, 242, 248, 0.96), DWRITE_TEXT_ALIGNMENT_LEADING)?;
    }
    draw_switch_pill(
        dc,
        RectF { x: rect.x + rect.w - 38.0, y: rect.y + (rect.h - 18.0) * 0.5, w: 34.0, h: 18.0 },
        enabled,
        accent,
    )
}

#[allow(dead_code)]
pub(super) fn draw_setting_card_row(
    dc: &ID2D1DeviceContext,
    dwrite: &IDWriteFactory,
    rect: RectF,
    title: &str,
    sub: &str,
    toggle: Option<bool>,
    badge: Option<&str>,
    hovered: bool,
    accent: &str,
) -> Result<()> {
    let fill = if hovered { rgba(48, 48, 54, 0.96) } else { rgba(38, 38, 42, 0.94) };
    let border = if toggle == Some(true) { hex_color(accent, 0.45) } else { rgba(255, 255, 255, 0.07) };
    draw_rounded_card(dc, rect, 10.0, fill, border, 1.0)?;
    let right_pad = if toggle.is_some() { 54.0 } else { 108.0 };
    let tw = (rect.w - 18.0 - right_pad).max(80.0);
    draw_text_nowrap(dc, dwrite, title, RectF { x: rect.x + 14.0, y: rect.y + 6.0, w: tw, h: 18.0 }, 12.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, rgba(244, 244, 250, 0.96), DWRITE_TEXT_ALIGNMENT_LEADING)?;
    draw_text_nowrap(dc, dwrite, sub, RectF { x: rect.x + 14.0, y: rect.y + 24.0, w: tw, h: 16.0 }, 10.3, DWRITE_FONT_WEIGHT_NORMAL, rgba(161, 161, 170, 0.88), DWRITE_TEXT_ALIGNMENT_LEADING)?;

    if let Some(enabled) = toggle {
        draw_switch_pill(
            dc,
            RectF { x: rect.x + rect.w - 48.0, y: rect.y + (rect.h - 18.0) * 0.5, w: 34.0, h: 18.0 },
            enabled,
            accent,
        )?;
    } else if let Some(btxt) = badge {
        let br = RectF { x: rect.x + rect.w - 102.0, y: rect.y + (rect.h - 26.0) * 0.5, w: 88.0, h: 26.0 };
        draw_rounded_card(dc, br, 7.0, hex_color(accent, 0.16), hex_color(accent, 0.55), 1.0)?;
        draw_text_nowrap(dc, dwrite, btxt, br, 10.8, DWRITE_FONT_WEIGHT_SEMI_BOLD, rgba(245, 245, 252, 0.96), DWRITE_TEXT_ALIGNMENT_CENTER)?;
    }
    Ok(())
}

// --- Shared drawing primitives ---

pub(super) fn draw_rounded_card(
    dc: &ID2D1DeviceContext,
    rect: RectF,
    radius: f32,
    fill: D2D1_COLOR_F,
    border: D2D1_COLOR_F,
    border_w: f32,
) -> Result<()> {
    let rr = D2D1_ROUNDED_RECT {
        rect: rect.to_d2d(),
        radiusX: radius,
        radiusY: radius,
    };
    let fill_brush = unsafe { dc.CreateSolidColorBrush(&fill, None) }?;
    unsafe {
        dc.FillRoundedRectangle(&rr, &fill_brush);
    }
    if border_w > 0.0 && border.a > 0.0 {
        let stroke_brush = unsafe { dc.CreateSolidColorBrush(&border, None) }?;
        unsafe {
            dc.DrawRoundedRectangle(&rr, &stroke_brush, border_w, None);
        }
    }
    Ok(())
}

pub(super) fn draw_neutral_segment_button(
    dc: &ID2D1DeviceContext,
    factory: Option<&ID2D1Factory1>,
    dwrite: &IDWriteFactory,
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
            rgba(56, 56, 64, 0.96),
            rgba(255, 255, 255, 0.12),
            rgba(246, 246, 250, 0.98),
        )
    } else if hovered {
        (
            rgba(40, 40, 46, 0.72),
            rgba(255, 255, 255, 0.06),
            rgba(232, 232, 240, 0.94),
        )
    } else {
        (rgba(0, 0, 0, 0.0), rgba(0, 0, 0, 0.0), rgba(164, 164, 174, 0.88))
    };
    if fill.a > 0.0 || border.a > 0.0 {
        draw_rounded_card(dc, rect, 7.0, fill, border, 1.0)?;
    }
    let weight = if active { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_MEDIUM };
    if let Some(ic) = icon {
        let tw = measure_text_width(dwrite, label, 11.4, weight);
        let icon_w = 13.0;
        let gap = 5.0;
        let start_x = rect.x + ((rect.w - (icon_w + gap + tw)).max(6.0)) * 0.5;
        draw_vector_icon(dc, factory, RectF { x: start_x, y: rect.y + (rect.h - 13.0) * 0.5, w: 13.0, h: 13.0 }, ic, fg)?;
        draw_text_nowrap(
            dc,
            dwrite,
            label,
            RectF { x: start_x + icon_w + gap, y: rect.y, w: (rect.x + rect.w - 4.0 - (start_x + icon_w + gap)).max(20.0), h: rect.h },
            11.4,
            weight,
            fg,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )
    } else {
        draw_text_nowrap(
            dc,
            dwrite,
            label,
            RectF { x: rect.x + 6.0, y: rect.y, w: (rect.w - 12.0).max(16.0), h: rect.h },
            11.4,
            weight,
            fg,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )
    }
}

#[allow(dead_code)]
pub(super) fn draw_guard_tab_pill_icon(
    dc: &ID2D1DeviceContext,
    factory: Option<&ID2D1Factory1>,
    dwrite: &IDWriteFactory,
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
            hex_color(accent, 0.96),
            rgba(255, 255, 255, 0.14),
            contrast_fg(accent),
        )
    } else if hovered {
        (
            rgba(52, 52, 60, 0.80),
            rgba(255, 255, 255, 0.08),
            rgba(236, 236, 244, 0.96),
        )
    } else {
        (rgba(0, 0, 0, 0.0), rgba(0, 0, 0, 0.0), rgba(182, 182, 192, 0.90))
    };
    if fill.a > 0.0 || border.a > 0.0 {
        draw_rounded_card(dc, rect, 7.0, fill, border, 1.0)?;
    }
    let weight = if active { DWRITE_FONT_WEIGHT_BOLD } else { DWRITE_FONT_WEIGHT_MEDIUM };
    if let Some(ic) = icon {
        let tw = measure_text_width(dwrite, label, 11.1, weight);
        let icon_w = 12.0;
        let gap = 5.0;
        let start_x = rect.x + ((rect.w - (icon_w + gap + tw)).max(6.0)) * 0.5;
        draw_vector_icon(
            dc,
            factory,
            RectF { x: start_x, y: rect.y + (rect.h - 12.0) * 0.5, w: 12.0, h: 12.0 },
            ic,
            fg,
        )?;
        draw_text_nowrap(
            dc,
            dwrite,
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
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )
    } else {
        draw_text_nowrap(
            dc,
            dwrite,
            label,
            RectF { x: rect.x + 6.0, y: rect.y, w: (rect.w - 12.0).max(16.0), h: rect.h },
            11.4,
            weight,
            fg,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )
    }
}

#[allow(dead_code)]
pub(super) fn draw_segment_button_icon(
    dc: &ID2D1DeviceContext,
    factory: Option<&ID2D1Factory1>,
    dwrite: &IDWriteFactory,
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
            hex_color(accent, 0.95),
            rgba(255, 255, 255, 0.12),
            contrast_fg(accent),
        )
    } else if hovered {
        (
            rgba(58, 58, 66, 0.92),
            rgba(255, 255, 255, 0.14),
            rgba(240, 240, 248, 0.95),
        )
    } else {
        (
            rgba(43, 43, 49, 0.88),
            rgba(255, 255, 255, 0.07),
            rgba(205, 205, 215, 0.90),
        )
    };
    draw_rounded_card(dc, rect, 8.0, fill, border, 1.0)?;
    let weight = if active { DWRITE_FONT_WEIGHT_BOLD } else { DWRITE_FONT_WEIGHT_MEDIUM };
    let font_sz = if icon.is_some() && rect.w < 135.0 { 10.6 } else { 11.2 };
    if let Some(ic) = icon {
        let tw = measure_text_width(dwrite, label, font_sz, weight);
        let icon_w = 11.5;
        let gap = 4.5;
        let start_x = rect.x + ((rect.w - (icon_w + gap + tw)).max(5.0)) * 0.5;
        draw_vector_icon(
            dc,
            factory,
            RectF { x: start_x, y: rect.y + (rect.h - 12.0) * 0.5, w: 12.0, h: 12.0 },
            ic,
            fg,
        )?;
        draw_text_nowrap(
            dc,
            dwrite,
            label,
            RectF {
                x: start_x + icon_w + gap,
                y: rect.y,
                w: (rect.x + rect.w - 4.0 - (start_x + icon_w + gap)).max(18.0),
                h: rect.h,
            },
            font_sz,
            weight,
            fg,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )
    } else {
        draw_text_nowrap(
            dc,
            dwrite,
            label,
            RectF { x: rect.x + 6.0, y: rect.y, w: (rect.w - 12.0).max(16.0), h: rect.h },
            font_sz,
            weight,
            fg,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )
    }
}

#[allow(dead_code)]
pub(super) fn draw_segment_button(
    dc: &ID2D1DeviceContext,
    dwrite: &IDWriteFactory,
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
            hex_color(accent, 0.95),
            rgba(255, 255, 255, 0.12),
            contrast_fg(accent),
        )
    } else if hovered {
        (
            rgba(58, 58, 66, 0.92),
            rgba(255, 255, 255, 0.14),
            rgba(240, 240, 248, 0.95),
        )
    } else {
        (
            rgba(43, 43, 49, 0.88),
            rgba(255, 255, 255, 0.07),
            rgba(205, 205, 215, 0.90),
        )
    };
    draw_rounded_card(dc, rect, 8.0, fill, border, 1.0)?;
    draw_text_nowrap(
        dc,
        dwrite,
        label,
        RectF { x: rect.x + 6.0, y: rect.y, w: (rect.w - 12.0).max(16.0), h: rect.h },
        11.5,
        if active { DWRITE_FONT_WEIGHT_BOLD } else { DWRITE_FONT_WEIGHT_MEDIUM },
        fg,
        DWRITE_TEXT_ALIGNMENT_CENTER,
    )
}

#[allow(dead_code)]
pub(super) fn draw_subtle_button(
    dc: &ID2D1DeviceContext,
    dwrite: &IDWriteFactory,
    rect_opt: Option<RectF>,
    label: &str,
    hovered: bool,
) -> Result<()> {
    let Some(rect) = rect_opt else {
        return Ok(());
    };
    let fill = if hovered { rgba(70, 70, 80, 0.95) } else { rgba(52, 52, 60, 0.90) };
    draw_rounded_card(dc, rect, 7.0, fill, rgba(255, 255, 255, 0.10), 1.0)?;
    draw_text_nowrap(
        dc,
        dwrite,
        label,
        RectF { x: rect.x + 6.0, y: rect.y, w: (rect.w - 12.0).max(12.0), h: rect.h },
        11.5,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        rgba(242, 242, 248, 0.94),
        DWRITE_TEXT_ALIGNMENT_CENTER,
    )
}

pub(super) fn draw_switch_pill(
    dc: &ID2D1DeviceContext,
    pill: RectF,
    enabled: bool,
    accent: &str,
) -> Result<()> {
    let pill_fill = if enabled { hex_color(accent, 0.95) } else { rgba(70, 70, 78, 0.95) };
    draw_rounded_card(dc, pill, pill.h * 0.5, pill_fill, rgba(255, 255, 255, 0.12), 0.5)?;
    let knob_r = (pill.h - 5.0).max(4.0) * 0.5;
    let cy = pill.y + pill.h * 0.5;
    let knob_x = if enabled { pill.x + pill.w - pill.h * 0.5 } else { pill.x + pill.h * 0.5 };
    let knob_brush = unsafe { dc.CreateSolidColorBrush(&rgba(255, 255, 255, 0.98), None) }?;
    unsafe {
        dc.FillEllipse(&D2D1_ELLIPSE { point: pt(knob_x, cy), radiusX: knob_r, radiusY: knob_r }, &knob_brush);
    }
    Ok(())
}

pub(super) fn format_completed_value(mins: u32, fmt: &str) -> String {
    match fmt {
        "decimal" => format!("{:.1} hours", mins as f32 / 60.0),
        "smart" if mins >= 60 => format!("{}h {}m", mins / 60, mins % 60),
        _ => format!("{mins} minutes"),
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

#[allow(dead_code)]
pub(super) fn draw_toggle_chip(
    dc: &ID2D1DeviceContext,
    dwrite: &IDWriteFactory,
    rect_opt: Option<RectF>,
    label: &str,
    enabled: bool,
    hovered: bool,
    accent: &str,
) -> Result<()> {
    let Some(r) = rect_opt else {
        return Ok(());
    };
    let bg = if hovered { rgba(55, 55, 64, 0.94) } else { rgba(42, 42, 49, 0.88) };
    let border = if enabled { hex_color(accent, 0.55) } else { rgba(255, 255, 255, 0.07) };
    draw_rounded_card(dc, r, 8.0, bg, border, 1.0)?;
    draw_text_nowrap(
        dc,
        dwrite,
        label,
        RectF { x: r.x + 10.0, y: r.y, w: (r.w - 50.0).max(36.0), h: r.h },
        11.2,
        DWRITE_FONT_WEIGHT_MEDIUM,
        rgba(236, 236, 244, 0.94),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;

    draw_switch_pill(
        dc,
        RectF { x: r.x + r.w - 42.0, y: r.y + (r.h - 18.0) * 0.5, w: 32.0, h: 18.0 },
        enabled,
        accent,
    )
}

pub(super) fn draw_icon_circle_button(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    rect_opt: Option<RectF>,
    icon: VectorIcon,
    fill: D2D1_COLOR_F,
    border: D2D1_COLOR_F,
    fg: D2D1_COLOR_F,
    hovered: bool,
) -> Result<()> {
    let Some(rect) = rect_opt else {
        return Ok(());
    };
    let cx = rect.x + rect.w * 0.5;
    let cy = rect.y + rect.h * 0.5;
    let r = rect.w.min(rect.h) * 0.5;
    let fill_adj = if hovered {
        D2D1_COLOR_F {
            r: (fill.r + 0.08).min(1.0),
            g: (fill.g + 0.08).min(1.0),
            b: (fill.b + 0.08).min(1.0),
            a: (fill.a + 0.08).min(1.0),
        }
    } else {
        fill
    };
    let brush = unsafe { dc.CreateSolidColorBrush(&fill_adj, None) }?;
    unsafe {
        dc.FillEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: r, radiusY: r }, &brush);
    }
    if border.a > 0.0 {
        let stroke = unsafe { dc.CreateSolidColorBrush(&border, None) }?;
        unsafe {
            dc.DrawEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: r, radiusY: r }, &stroke, 1.0, None);
        }
    }
    draw_vector_icon(dc, Some(factory), rect, icon, fg)
}

pub(super) fn draw_text_with_fmt(
    dc: &ID2D1DeviceContext,
    fmt: &windows::Win32::Graphics::DirectWrite::IDWriteTextFormat,
    text: &str,
    rect: RectF,
    color: D2D1_COLOR_F,
) -> Result<()> {
    let brush = unsafe { dc.CreateSolidColorBrush(&color, None) }?;
    let utf16: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        dc.DrawText(
            &utf16,
            fmt,
            &rect.to_d2d(),
            &brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }
    Ok(())
}

#[allow(dead_code)]
pub(super) fn draw_text(
    dc: &ID2D1DeviceContext,
    dwrite: &IDWriteFactory,
    text: &str,
    rect: RectF,
    size: f32,
    weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT,
    color: D2D1_COLOR_F,
    align: windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT,
) -> Result<()> {
    let fmt = create_text_format(dwrite, "Segoe UI", size, weight, align, DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
    draw_text_with_fmt(dc, &fmt, text, rect, color)
}

pub(super) fn draw_text_shadow(
    dc: &ID2D1DeviceContext,
    dwrite: &IDWriteFactory,
    text: &str,
    rect: RectF,
    size: f32,
    weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT,
    color: D2D1_COLOR_F,
    align: windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT,
) -> Result<()> {
    let fmt = create_text_format(dwrite, "Segoe UI", size, weight, align, DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
    let shadow = RectF { x: rect.x + 1.0, y: rect.y + 1.0, w: rect.w, h: rect.h };
    draw_text_with_fmt(dc, &fmt, text, shadow, rgba(0, 0, 0, 0.72 * color.a))?;
    draw_text_with_fmt(dc, &fmt, text, rect, color)
}

pub(super) fn draw_text_shadow_nowrap(
    dc: &ID2D1DeviceContext,
    dwrite: &IDWriteFactory,
    text: &str,
    rect: RectF,
    size: f32,
    weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT,
    color: D2D1_COLOR_F,
    align: windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT,
) -> Result<()> {
    let fmt = create_text_format_single_line(dwrite, "Segoe UI", size, weight, align, DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
    let shadow = RectF { x: rect.x + 1.0, y: rect.y + 1.0, w: rect.w, h: rect.h };
    draw_text_with_fmt(dc, &fmt, text, shadow, rgba(0, 0, 0, 0.72 * color.a))?;
    draw_text_with_fmt(dc, &fmt, text, rect, color)
}

pub(super) fn draw_text_outlined_fmt(
    dc: &ID2D1DeviceContext,
    fmt: &windows::Win32::Graphics::DirectWrite::IDWriteTextFormat,
    text: &str,
    rect: RectF,
    color: D2D1_COLOR_F,
) -> Result<()> {
    // Clean soft multi-pass drop shadow (replaces harsh 4-way black outline stroke)
    for (dx, dy, alpha) in [(0.0f32, 2.2f32, 0.28f32), (0.0, 1.1, 0.56)] {
        draw_text_with_fmt(
            dc,
            fmt,
            text,
            RectF { x: rect.x + dx, y: rect.y + dy, w: rect.w, h: rect.h },
            rgba(0, 0, 0, alpha * color.a),
        )?;
    }
    draw_text_with_fmt(dc, fmt, text, rect, color)
}

pub(super) fn draw_text_outline(
    dc: &ID2D1DeviceContext,
    dwrite: &IDWriteFactory,
    text: &str,
    rect: RectF,
    size: f32,
    weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT,
    color: D2D1_COLOR_F,
    align: windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT,
) -> Result<()> {
    let fmt = create_text_format_single_line(dwrite, "Segoe UI", size, weight, align, DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
    draw_text_outlined_fmt(dc, &fmt, text, rect, color)
}

pub(super) fn draw_text_outline_wrap(
    dc: &ID2D1DeviceContext,
    dwrite: &IDWriteFactory,
    text: &str,
    rect: RectF,
    size: f32,
    weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT,
    color: D2D1_COLOR_F,
    align: windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT,
) -> Result<()> {
    let fmt = create_text_format(dwrite, "Segoe UI", size, weight, align, DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
    draw_text_outlined_fmt(dc, &fmt, text, rect, color)
}

pub(super) fn measure_text_width(
    dwrite: &IDWriteFactory,
    text: &str,
    size: f32,
    weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT,
) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let Ok(fmt) = create_text_format_single_line(
        dwrite,
        "Segoe UI",
        size,
        weight,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    ) else {
        return text.chars().count() as f32 * size * 0.52;
    };
    let utf16: Vec<u16> = text.encode_utf16().collect();
    let Ok(tl) = (unsafe { dwrite.CreateTextLayout(&utf16, &fmt, 2000.0, size * 2.0) }) else {
        return text.chars().count() as f32 * size * 0.52;
    };
    let mut metrics = DWRITE_TEXT_METRICS::default();
    if unsafe { tl.GetMetrics(&mut metrics) }.is_ok() {
        metrics.widthIncludingTrailingWhitespace
    } else {
        text.chars().count() as f32 * size * 0.52
    }
}

pub(super) fn draw_text_nowrap(
    dc: &ID2D1DeviceContext,
    dwrite: &IDWriteFactory,
    text: &str,
    rect: RectF,
    size: f32,
    weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT,
    color: D2D1_COLOR_F,
    align: windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT,
) -> Result<()> {
    let fmt = create_text_format_single_line(
        dwrite,
        "Segoe UI",
        size,
        weight,
        align,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;
    draw_text_with_fmt(dc, &fmt, text, rect, color)
}

pub(super) fn draw_progress_arc(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    cx: f32,
    cy: f32,
    r: f32,
    stroke_w: f32,
    progress: f32,
    color: D2D1_COLOR_F,
) -> Result<()> {
    let clamped = progress.clamp(0.0, 1.0);
    if clamped <= 0.001 {
        return Ok(());
    }
    let brush = unsafe { dc.CreateSolidColorBrush(&color, None) }?;
    if clamped >= 0.999 {
        unsafe {
            dc.DrawEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: r, radiusY: r }, &brush, stroke_w, None);
        }
        return Ok(());
    }

    let start_angle = -std::f32::consts::FRAC_PI_2;
    let end_angle = start_angle + std::f32::consts::TAU * clamped;
    let start_pt = pt(cx + r * start_angle.cos(), cy + r * start_angle.sin());
    let end_pt = pt(cx + r * end_angle.cos(), cy + r * end_angle.sin());

    let path: ID2D1PathGeometry1 = unsafe { factory.CreatePathGeometry() }?;
    let sink = unsafe { path.Open() }?;
    unsafe {
        sink.BeginFigure(start_pt, D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddArc(&D2D1_ARC_SEGMENT {
            point: end_pt,
            size: D2D_SIZE_F { width: r, height: r },
            rotationAngle: 0.0,
            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
            arcSize: if clamped > 0.5 { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
        });
        sink.EndFigure(D2D1_FIGURE_END_OPEN);
        sink.Close()?;
    }

    let stroke_style = create_round_stroke_style(factory)?;
    unsafe {
        dc.DrawGeometry(&path, &brush, stroke_w, &stroke_style);
    }
    Ok(())
}

pub(super) fn create_round_stroke_style(factory: &ID2D1Factory1) -> Result<ID2D1StrokeStyle1> {
    let style: ID2D1StrokeStyle1 = unsafe {
        factory.CreateStrokeStyle(
            &D2D1_STROKE_STYLE_PROPERTIES1 {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                ..Default::default()
            },
            None,
        )
    }?;
    Ok(style)
}

pub(super) fn draw_cover_bitmap_rounded(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    bitmap: &ID2D1Bitmap1,
    rect: RectF,
    radius: f32,
    opacity: f32,
) -> Result<()> {
    let geo = unsafe {
        factory.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT {
            rect: rect.to_d2d(),
            radiusX: radius,
            radiusY: radius,
        })
    }?;
    let mask: ID2D1Geometry = geo.into();
    let params = D2D1_LAYER_PARAMETERS1 {
        contentBounds: rect.to_d2d(),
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
    draw_bitmap_cover_fit(dc, bitmap, rect, opacity);
    unsafe {
        dc.PopLayer();
        drop(core::mem::ManuallyDrop::into_inner(params.geometricMask));
    }
    Ok(())
}

pub(super) fn draw_cover_bitmap_circle(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    bitmap: &ID2D1Bitmap1,
    cx: f32,
    cy: f32,
    radius: f32,
    opacity: f32,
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
    draw_bitmap_cover_fit(dc, bitmap, bounds, opacity);
    unsafe {
        dc.PopLayer();
        drop(core::mem::ManuallyDrop::into_inner(params.geometricMask));
    }
    Ok(())
}

pub(super) fn draw_bitmap_cover_fit(dc: &ID2D1DeviceContext, bitmap: &ID2D1Bitmap1, dest: RectF, opacity: f32) {
    let size = unsafe { bitmap.GetSize() };
    if size.width <= 0.0 || size.height <= 0.0 || dest.w <= 0.0 || dest.h <= 0.0 {
        return;
    }
    let scale = (dest.w / size.width).max(dest.h / size.height);
    let src_w = dest.w / scale;
    let src_h = dest.h / scale;
    let src_x = (size.width - src_w) * 0.5;
    let src_y = (size.height - src_h) * 0.5;
    let src_rect = D2D_RECT_F {
        left: src_x,
        top: src_y,
        right: src_x + src_w,
        bottom: src_y + src_h,
    };
    unsafe {
        dc.DrawBitmap(
            bitmap,
            Some(&dest.to_d2d()),
            opacity,
            D2D1_INTERPOLATION_MODE_LINEAR,
            Some(&src_rect),
            None,
        );
    }
}


pub(super) fn contrast_fg(hex: &str) -> D2D1_COLOR_F {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() >= 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
        ) {
            let lum = (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) / 255.0;
            if lum > 0.56 {
                return rgba(18, 18, 22, 0.98);
            }
        }
    }
    rgba(255, 255, 255, 0.98)
}
