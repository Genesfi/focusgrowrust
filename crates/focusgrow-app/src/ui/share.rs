use std::path::Path;

use anyhow::{Context, Result};
use focusgrow_core::stats::{format_full_date_label, prev_iso_date};
use focusgrow_gfx::dcomp::{hex_color, rgba};
use windows::core::HSTRING;
use windows::Win32::Foundation::GENERIC_WRITE;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1Factory1, D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
    D2D1_BITMAP_OPTIONS_CPU_READ, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_ELLIPSE, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_MAP_OPTIONS_READ,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat32bppBGRA,
    IWICImagingFactory, WICBitmapEncoderNoCache,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

use super::icons::{draw_vector_pill, VectorIcon};
use super::layout::find_hit;
use super::primitives::{
    draw_rounded_card, draw_segment_button,
    draw_subtle_button, draw_text_nowrap, measure_text_width,
    pt,
};
use super::stats::format_secs_compact;
use super::types::{ControlId, RectF, RenderView, UiLayout};

struct ShareCardSummary {
    date_label: String,
    total_secs: u32,
    eff_pct: u32,
    goal_pct: u32,
    goal_hours: f32,
    streak_days: u32,
    window_str: String,
    top_apps: Vec<(String, u32)>,
}

fn compute_share_summary(view: &RenderView<'_>, yesterday: bool) -> ShareCardSummary {
    let target_date = if yesterday {
        prev_iso_date(view.today_date)
    } else {
        view.today_date.to_string()
    };
    let mut apps: Vec<(String, u32)> = view
        .stats
        .app_history
        .get(&target_date)
        .map(|m| m.iter().filter(|(_, &s)| s > 0).map(|(k, &v)| (k.clone(), v)).collect())
        .unwrap_or_default();
    apps.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let app_secs_total: u32 = apps.iter().map(|(_, s)| *s).sum();
    let day_mins = view.stats.day_minutes(&target_date, view.today_date);
    let total_secs = app_secs_total.max(day_mins * 60);

    let mut prod_secs = 0u64;
    let mut neutral_secs = 0u64;
    for (exe, secs) in &apps {
        let cat = view.config.app_category(exe);
        if cat == "productive" {
            prod_secs += *secs as u64;
        } else if cat == "neutral" {
            neutral_secs += *secs as u64;
        }
    }
    let eff_pct = if app_secs_total > 0 {
        (((prod_secs as f64 + neutral_secs as f64 * 0.5) / app_secs_total as f64) * 100.0)
            .round()
            .min(100.0) as u32
    } else {
        100
    };

    let goal_mins = view.config.daily_goal_minutes.max(1);
    let total_mins = (total_secs / 60).max(day_mins);
    let goal_pct = ((total_mins as f32 / goal_mins as f32) * 100.0).round().min(100.0) as u32;
    let window_str = view
        .stats
        .work_windows
        .get(&target_date)
        .filter(|(a, b)| !a.is_empty() && !b.is_empty())
        .map(|(a, b)| format!("{a} — {b}"))
        .unwrap_or_else(|| {
            if yesterday {
                "No logged session".to_string()
            } else {
                "Active session".to_string()
            }
        });

    ShareCardSummary {
        date_label: format_full_date_label(&target_date),
        total_secs,
        eff_pct,
        goal_pct,
        goal_hours: goal_mins as f32 / 60.0,
        streak_days: view.streak_days,
        window_str,
        top_apps: apps.into_iter().take(3).collect(),
    }
}

pub fn build_share_report_text(view: &RenderView<'_>, yesterday: bool) -> String {
    let s = compute_share_summary(view, yesterday);
    let mut app_lines = String::new();
    for (idx, (exe, secs)) in s.top_apps.iter().enumerate() {
        let pct = if s.total_secs > 0 {
            ((*secs as f32 / s.total_secs as f32) * 100.0).round() as u32
        } else {
            0
        };
        app_lines.push_str(&format!("\n  {}. {} — {} ({}%)", idx + 1, exe, format_secs_compact(*secs), pct));
    }
    if app_lines.is_empty() {
        app_lines = "\n  No focus apps logged yet.".to_string();
    }
    format!(
        "FocusGrow Productivity Report — {}\nTotal Focus: {}\nFocus Score: {}% | Goal Met: {}% ({:.1} hrs)\nStreak: {} Days\nActive Window: {}\nTop Applications:{}\n\n#StayFocused #FocusGrow",
        s.date_label,
        format_secs_compact(s.total_secs),
        s.eff_pct,
        s.goal_pct,
        s.goal_hours,
        s.streak_days,
        s.window_str,
        app_lines
    )
}

fn draw_share_card_content(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    dwrite: &IDWriteFactory,
    card_r: RectF,
    view: &RenderView<'_>,
    summary: &ShareCardSummary,
) -> Result<()> {
    let accent = view.effective_accent;
    draw_rounded_card(dc, card_r, 14.0, rgba(14, 18, 28, 1.0), hex_color(accent, 0.35), 1.2)?;

    // Ambient neon corner glows
    let glow_tr = unsafe { dc.CreateSolidColorBrush(&hex_color(accent, 0.14), None) }?;
    let glow_bl = unsafe { dc.CreateSolidColorBrush(&rgba(16, 185, 129, 0.12), None) }?;
    unsafe {
        dc.FillEllipse(&D2D1_ELLIPSE { point: pt(card_r.x + card_r.w - 40.0, card_r.y + 36.0), radiusX: 84.0, radiusY: 54.0 }, &glow_tr);
        dc.FillEllipse(&D2D1_ELLIPSE { point: pt(card_r.x + 52.0, card_r.y + card_r.h - 32.0), radiusX: 90.0, radiusY: 54.0 }, &glow_bl);
    }

    let pad = 20.0;
    let inner_w = card_r.w - pad * 2.0;

    // Header: logo + FocusGrow / Daily Focus Intelligence + Date Pill
    if let Some(logo) = view.app_icon_logo {
        let lr = RectF { x: card_r.x + pad, y: card_r.y + 18.0, w: 26.0, h: 26.0 };
        unsafe {
            dc.DrawBitmap(logo, Some(&lr.to_d2d()), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None);
        }
    }
    draw_text_nowrap(dc, dwrite, "FocusGrow", RectF { x: card_r.x + pad + 34.0, y: card_r.y + 15.0, w: 140.0, h: 18.0 }, 13.5, DWRITE_FONT_WEIGHT_BOLD, rgba(246, 248, 255, 0.98), DWRITE_TEXT_ALIGNMENT_LEADING)?;
    draw_text_nowrap(dc, dwrite, "Daily Focus Intelligence", RectF { x: card_r.x + pad + 34.0, y: card_r.y + 32.0, w: 160.0, h: 14.0 }, 9.6, DWRITE_FONT_WEIGHT_NORMAL, rgba(160, 170, 188, 0.9), DWRITE_TEXT_ALIGNMENT_LEADING)?;

    let day_tag = if view.share_yesterday {
        format!("Yesterday  •  {}", summary.date_label)
    } else {
        summary.date_label.clone()
    };
    let pill_w = (measure_text_width(dwrite, &day_tag, 9.8, DWRITE_FONT_WEIGHT_SEMI_BOLD) + 22.0).clamp(110.0, 210.0);
    let date_pill = RectF { x: card_r.x + card_r.w - pad - pill_w, y: card_r.y + 18.0, w: pill_w, h: 24.0 };
    draw_rounded_card(dc, date_pill, 12.0, rgba(30, 36, 52, 0.95), hex_color(accent, 0.45), 1.0)?;
    draw_text_nowrap(dc, dwrite, &day_tag, date_pill, 9.8, DWRITE_FONT_WEIGHT_SEMI_BOLD, hex_color(accent, 0.98), DWRITE_TEXT_ALIGNMENT_CENTER)?;

    // Hero Time + Score/Streak Badges
    let hero_y = card_r.y + 62.0;
    draw_text_nowrap(dc, dwrite, "TOTAL FOCUS TIME", RectF { x: card_r.x + pad, y: hero_y, w: 160.0, h: 13.0 }, 9.2, DWRITE_FONT_WEIGHT_BOLD, rgba(148, 160, 180, 0.88), DWRITE_TEXT_ALIGNMENT_LEADING)?;
    let hero_time = if summary.total_secs > 0 {
        format_secs_compact(summary.total_secs)
    } else {
        "0m".to_string()
    };
    draw_text_nowrap(dc, dwrite, &hero_time, RectF { x: card_r.x + pad, y: hero_y + 14.0, w: 220.0, h: 36.0 }, 29.0, DWRITE_FONT_WEIGHT_BOLD, rgba(248, 250, 255, 0.99), DWRITE_TEXT_ALIGNMENT_LEADING)?;

    let b1 = RectF { x: card_r.x + card_r.w - pad - 150.0, y: hero_y + 2.0, w: 150.0, h: 22.0 };
    let b2 = RectF { x: card_r.x + card_r.w - pad - 150.0, y: hero_y + 28.0, w: 150.0, h: 22.0 };
    draw_rounded_card(dc, b1, 11.0, rgba(16, 185, 129, 0.14), rgba(52, 211, 153, 0.45), 1.0)?;
    draw_text_nowrap(dc, dwrite, &format!("{}% Focus Score", summary.eff_pct), b1, 9.8, DWRITE_FONT_WEIGHT_SEMI_BOLD, rgba(52, 211, 153, 0.98), DWRITE_TEXT_ALIGNMENT_CENTER)?;
    draw_rounded_card(dc, b2, 11.0, rgba(245, 158, 11, 0.14), rgba(251, 191, 36, 0.45), 1.0)?;
    draw_text_nowrap(dc, dwrite, &format!("{} Days Streak", summary.streak_days), b2, 9.8, DWRITE_FONT_WEIGHT_SEMI_BOLD, rgba(251, 191, 36, 0.98), DWRITE_TEXT_ALIGNMENT_CENTER)?;

    // Goal Progress & Work Window Box
    let prog_y = hero_y + 62.0;
    let prog_box = RectF { x: card_r.x + pad, y: prog_y, w: inner_w, h: 46.0 };
    draw_rounded_card(dc, prog_box, 9.0, rgba(24, 30, 44, 0.92), rgba(255, 255, 255, 0.08), 1.0)?;
    draw_text_nowrap(
        dc,
        dwrite,
        &format!("Goal Met: {}% ({:.1} hrs)", summary.goal_pct, summary.goal_hours),
        RectF { x: prog_box.x + 12.0, y: prog_box.y + 6.0, w: inner_w * 0.48, h: 15.0 },
        9.6,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        rgba(232, 236, 246, 0.95),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    draw_text_nowrap(
        dc,
        dwrite,
        &format!("Window: {}", summary.window_str),
        RectF { x: prog_box.x + inner_w * 0.48, y: prog_box.y + 6.0, w: inner_w * 0.52 - 12.0, h: 15.0 },
        9.4,
        DWRITE_FONT_WEIGHT_NORMAL,
        rgba(165, 175, 192, 0.90),
        DWRITE_TEXT_ALIGNMENT_TRAILING,
    )?;
    let bar_r = RectF { x: prog_box.x + 12.0, y: prog_box.y + 27.0, w: inner_w - 24.0, h: 8.0 };
    draw_rounded_card(dc, bar_r, 4.0, rgba(38, 45, 62, 0.95), rgba(0, 0, 0, 0.0), 0.0)?;
    let fill_w = (bar_r.w * (summary.goal_pct as f32 / 100.0)).max(if summary.goal_pct > 0 { 8.0 } else { 0.0 });
    if fill_w > 0.0 {
        draw_rounded_card(dc, RectF { x: bar_r.x, y: bar_r.y, w: fill_w, h: bar_r.h }, 4.0, hex_color(accent, 0.96), rgba(0, 0, 0, 0.0), 0.0)?;
    }

    // Top 3 Focus Applications
    let apps_y = prog_y + 58.0;
    draw_text_nowrap(dc, dwrite, "TOP FOCUS APPLICATIONS", RectF { x: card_r.x + pad, y: apps_y, w: 220.0, h: 14.0 }, 9.2, DWRITE_FONT_WEIGHT_BOLD, rgba(148, 160, 180, 0.88), DWRITE_TEXT_ALIGNMENT_LEADING)?;
    if summary.top_apps.is_empty() {
        let er = RectF { x: card_r.x + pad, y: apps_y + 20.0, w: inner_w, h: 36.0 };
        draw_rounded_card(dc, er, 8.0, rgba(24, 30, 44, 0.88), rgba(255, 255, 255, 0.06), 1.0)?;
        draw_text_nowrap(dc, dwrite, "No focus applications recorded for this day.", er, 10.0, DWRITE_FONT_WEIGHT_NORMAL, rgba(155, 165, 182, 0.86), DWRITE_TEXT_ALIGNMENT_CENTER)?;
    } else {
        for (i, (exe, secs)) in summary.top_apps.iter().take(3).enumerate() {
            let ry = apps_y + 18.0 + i as f32 * 32.0;
            let row = RectF { x: card_r.x + pad, y: ry, w: inner_w, h: 27.0 };
            draw_rounded_card(dc, row, 7.0, rgba(24, 30, 44, 0.92), rgba(255, 255, 255, 0.06), 1.0)?;
            let ico_r = RectF { x: row.x + 8.0, y: row.y + 5.5, w: 16.0, h: 16.0 };
            let low = exe.to_ascii_lowercase();
            let icon_bmp = if low == "focusgrow.exe" || low == "focusgrow-app.exe" {
                view.app_icon_logo
            } else {
                view.app_icons_map.get(&low)
            };
            if let Some(bmp) = icon_bmp {
                unsafe {
                    dc.DrawBitmap(bmp, Some(&ico_r.to_d2d()), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None);
                }
            } else {
                draw_rounded_card(dc, ico_r, 4.0, rgba(56, 62, 78, 0.92), rgba(255, 255, 255, 0.12), 0.5)?;
            }
            draw_text_nowrap(dc, dwrite, exe, RectF { x: row.x + 30.0, y: row.y + 4.0, w: row.w - 140.0, h: 19.0 }, 10.4, DWRITE_FONT_WEIGHT_SEMI_BOLD, rgba(242, 246, 254, 0.96), DWRITE_TEXT_ALIGNMENT_LEADING)?;
            let pct = if summary.total_secs > 0 {
                ((*secs as f32 / summary.total_secs as f32) * 100.0).round() as u32
            } else {
                0
            };
            draw_text_nowrap(
                dc,
                dwrite,
                &format!("{} ({}%)", format_secs_compact(*secs), pct),
                RectF { x: row.x + row.w - 116.0, y: row.y + 4.0, w: 106.0, h: 19.0 },
                10.0,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                hex_color(accent, 0.98),
                DWRITE_TEXT_ALIGNMENT_TRAILING,
            )?;
        }
    }

    // Footer quote & tag
    let foot_y = card_r.y + card_r.h - 28.0;
    draw_rounded_card(dc, RectF { x: card_r.x + pad, y: foot_y - 6.0, w: inner_w, h: 1.0 }, 0.5, rgba(255, 255, 255, 0.08), rgba(0, 0, 0, 0.0), 0.0)?;
    draw_text_nowrap(dc, dwrite, "\"Deep focus creates masterpiece results.\"", RectF { x: card_r.x + pad, y: foot_y, w: inner_w * 0.64, h: 16.0 }, 9.2, DWRITE_FONT_WEIGHT_NORMAL, rgba(162, 172, 190, 0.88), DWRITE_TEXT_ALIGNMENT_LEADING)?;
    draw_text_nowrap(dc, dwrite, "FocusGrow OS • Windows", RectF { x: card_r.x + pad + inner_w * 0.64, y: foot_y, w: inner_w * 0.36, h: 16.0 }, 9.2, DWRITE_FONT_WEIGHT_SEMI_BOLD, rgba(148, 160, 180, 0.9), DWRITE_TEXT_ALIGNMENT_TRAILING)?;

    let _ = factory;
    Ok(())
}

pub(super) fn draw_share_modal(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    dwrite: &IDWriteFactory,
    card: RectF,
    mr: RectF,
    layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    draw_rounded_card(dc, card, layout.card_radius, rgba(8, 8, 12, 0.78), rgba(0, 0, 0, 0.0), 0.0)?;
    draw_rounded_card(dc, mr, 14.0, rgba(22, 24, 30, 0.99), rgba(255, 255, 255, 0.14), 1.0)?;

    let accent = view.effective_accent;
    draw_text_nowrap(
        dc,
        dwrite,
        "Share Performance Card",
        RectF { x: mr.x + 20.0, y: mr.y + 13.0, w: mr.w - 230.0, h: 24.0 },
        14.5,
        DWRITE_FONT_WEIGHT_BOLD,
        rgba(248, 248, 252, 0.98),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;

    draw_segment_button(
        dc,
        dwrite,
        find_hit(layout, ControlId::BtnShareDayToday),
        "Today",
        !view.share_yesterday,
        view.hovered == Some(ControlId::BtnShareDayToday),
        accent,
    )?;
    draw_segment_button(
        dc,
        dwrite,
        find_hit(layout, ControlId::BtnShareDayYesterday),
        "Yesterday",
        view.share_yesterday,
        view.hovered == Some(ControlId::BtnShareDayYesterday),
        accent,
    )?;
    draw_vector_pill(
        dc,
        find_hit(layout, ControlId::BtnCloseModal),
        VectorIcon::Close,
        view.hovered == Some(ControlId::BtnCloseModal),
        false,
        "#EF4444",
    )?;

    let preview_r = RectF {
        x: mr.x + 18.0,
        y: mr.y + 52.0,
        w: mr.w - 36.0,
        h: (mr.h - 110.0).max(280.0),
    };
    let summary = compute_share_summary(view, view.share_yesterday);
    draw_share_card_content(dc, factory, dwrite, preview_r, view, &summary)?;

    draw_subtle_button(
        dc,
        dwrite,
        find_hit(layout, ControlId::BtnShareCopyText),
        "Copy Text Report",
        view.hovered == Some(ControlId::BtnShareCopyText),
    )?;
    draw_subtle_button(
        dc,
        dwrite,
        find_hit(layout, ControlId::BtnShareCopyImage),
        "Copy Card Image",
        view.hovered == Some(ControlId::BtnShareCopyImage),
    )?;
    draw_segment_button(
        dc,
        dwrite,
        find_hit(layout, ControlId::BtnShareSavePng),
        "Save PNG",
        true,
        view.hovered == Some(ControlId::BtnShareSavePng),
        accent,
    )?;
    Ok(())
}

/// Renders the Share Performance Card cleanly to an 800x520 PNG image via Direct2D offscreen target + WIC PNG encoder.
pub fn export_share_card_png(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    dwrite: &IDWriteFactory,
    view: &RenderView<'_>,
    out_path: &Path,
) -> Result<()> {
    let w = 800u32;
    let h = 520u32;
    let props_target = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
        colorContext: Default::default(),
    };
    let props_read = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        colorContext: Default::default(),
    };
    let size = D2D_SIZE_U { width: w, height: h };
    let target_bmp = unsafe { dc.CreateBitmap(size, None, 0, &props_target) }
        .context("CreateBitmap(TARGET) for share card failed")?;
    let read_bmp = unsafe { dc.CreateBitmap(size, None, 0, &props_read) }
        .context("CreateBitmap(CPU_READ) for share card failed")?;

    let prev_target = unsafe { dc.GetTarget() }.ok();
    let mut prev_dx = 96.0f32;
    let mut prev_dy = 96.0f32;
    unsafe {
        dc.GetDpi(&mut prev_dx, &mut prev_dy);
        dc.SetTarget(&target_bmp);
        dc.SetDpi(96.0, 96.0);
        dc.BeginDraw();
        dc.Clear(Some(&rgba(10, 14, 22, 1.0)));
    }
    let summary = compute_share_summary(view, view.share_yesterday);
    let draw_res = draw_share_card_content(
        dc,
        factory,
        dwrite,
        RectF { x: 16.0, y: 16.0, w: w as f32 - 32.0, h: h as f32 - 32.0 },
        view,
        &summary,
    );
    let end_res = unsafe { dc.EndDraw(None, None) };
    unsafe {
        dc.SetTarget(prev_target.as_ref());
        dc.SetDpi(prev_dx, prev_dy);
    }
    draw_res?;
    end_res.context("Offscreen Share Card EndDraw failed")?;

    unsafe { read_bmp.CopyFromBitmap(None, &target_bmp, None) }
        .context("CopyFromBitmap for share card failed")?;
    let mapped = unsafe { read_bmp.Map(D2D1_MAP_OPTIONS_READ) }
        .context("Map(CPU_READ) for share card failed")?;
    let row_bytes = (w * 4) as usize;
    let mut pixels = vec![0u8; row_bytes * h as usize];
    for row in 0..h as usize {
        unsafe {
            let src_ptr = mapped.bits.add(row * mapped.pitch as usize);
            std::ptr::copy_nonoverlapping(src_ptr, pixels.as_mut_ptr().add(row * row_bytes), row_bytes);
        }
    }
    unsafe {
        let _ = read_bmp.Unmap();
    }

    let wic: IWICImagingFactory =
        unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
            .context("WIC factory creation failed")?;
    let stream = unsafe { wic.CreateStream() }.context("WIC CreateStream failed")?;
    unsafe {
        stream.InitializeFromFilename(&HSTRING::from(out_path.as_os_str()), GENERIC_WRITE.0)
    }
    .context("WIC stream InitializeFromFilename failed")?;
    let encoder = unsafe { wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null()) }
        .context("WIC CreateEncoder(PNG) failed")?;
    unsafe { encoder.Initialize(&stream, WICBitmapEncoderNoCache) }
        .context("WIC encoder Initialize failed")?;
    let mut frame = None;
    let mut bag = None;
    unsafe { encoder.CreateNewFrame(&mut frame, &mut bag) }.context("WIC CreateNewFrame failed")?;
    let frame = frame.context("WIC frame is None")?;
    unsafe {
        frame.Initialize(bag.as_ref())?;
        frame.SetSize(w, h)?;
        let mut fmt = GUID_WICPixelFormat32bppBGRA;
        frame.SetPixelFormat(&mut fmt)?;
        frame.WritePixels(h, w * 4, &pixels)?;
        frame.Commit()?;
        encoder.Commit()?;
    }
    Ok(())
}
