use anyhow::Result;
use focusgrow_gfx::draw_vinyl_disc;
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1Factory1, ID2D1Geometry, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_INTERPOLATION_MODE_LINEAR, D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1,
    D2D1_ROUNDED_RECT,
};
use windows_numerics::Matrix3x2;

use super::dashboard::DashboardMediaHook;
use super::pip::PipMediaHook;
use super::primitives::{draw_bitmap_cover_fit, draw_cover_bitmap_circle, draw_cover_bitmap_rounded};
use super::settings::SettingsMediaHook;
use super::share::ShareIconTarget;
use super::timer_visuals::TimerMediaHook;
use super::types::{RectF, RenderView};

pub(super) fn render_timer_media_hook_d2d(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    view: &RenderView<'_>,
    hook: TimerMediaHook,
) -> Result<()> {
    match hook {
        TimerMediaHook::GifRect {
            rect,
            radius,
            opacity,
        } => {
            if let Some(anim) = view.gif_anim {
                if !anim.frames.is_empty() {
                    let frame = &anim.frames[view.gif_frame_index % anim.frames.len()];
                    draw_cover_bitmap_rounded(dc, factory, &frame.bitmap, rect, radius, opacity)?;
                }
            }
        }
        TimerMediaHook::GifCircle {
            cx,
            cy,
            radius,
            opacity,
        } => {
            if let Some(anim) = view.gif_anim {
                if !anim.frames.is_empty() {
                    let frame = &anim.frames[view.gif_frame_index % anim.frames.len()];
                    draw_cover_bitmap_circle(dc, factory, &frame.bitmap, cx, cy, radius, opacity)?;
                }
            }
        }
        TimerMediaHook::CoverRect {
            rect,
            radius,
            opacity,
        } => {
            if let Some(bmp) = view.cover_bitmap {
                draw_cover_bitmap_rounded(dc, factory, bmp, rect, radius, opacity)?;
            }
        }
        TimerMediaHook::VinylClipped {
            area,
            radius,
            cx,
            cy,
            v_radius,
        } => {
            let geo = unsafe {
                factory.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT {
                    rect: area.to_d2d(),
                    radiusX: radius,
                    radiusY: radius,
                })
            }?;
            let mask: ID2D1Geometry = geo.into();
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
            let res = draw_vinyl_disc(
                dc,
                cx,
                cy,
                v_radius,
                view.in_card_vinyl_angle,
                view.cover_bitmap,
                true,
                view.effective_accent,
            );
            unsafe {
                dc.PopLayer();
                drop(core::mem::ManuallyDrop::into_inner(params.geometricMask));
            }
            res?;
        }
        TimerMediaHook::VinylCircle { cx, cy, radius } => {
            draw_vinyl_disc(
                dc,
                cx,
                cy,
                radius,
                view.in_card_vinyl_angle,
                view.cover_bitmap,
                true,
                view.effective_accent,
            )?;
        }
    }
    Ok(())
}

pub(super) fn render_pip_media_hook_d2d(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    view: &RenderView<'_>,
    hook: PipMediaHook,
) -> Result<bool> {
    match hook {
        PipMediaHook::Timer(timer_hook) => {
            render_timer_media_hook_d2d(dc, factory, view, timer_hook)?;
            Ok(true)
        }
        PipMediaHook::CapsuleBg {
            capsule,
            radius,
            opacity,
            spin,
            angle,
        } => {
            if let Some(bmp) = view.cover_bitmap {
                if spin {
                    let geo = unsafe {
                        factory.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT {
                            rect: capsule.to_d2d(),
                            radiusX: radius,
                            radiusY: radius,
                        })
                    }?;
                    let mask: ID2D1Geometry = geo.into();
                    let params = D2D1_LAYER_PARAMETERS1 {
                        contentBounds: capsule.to_d2d(),
                        geometricMask: core::mem::ManuallyDrop::new(Some(mask)),
                        maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                        maskTransform: Matrix3x2::identity(),
                        opacity: 1.0,
                        opacityBrush: core::mem::ManuallyDrop::new(None),
                        layerOptions: D2D1_LAYER_OPTIONS1_NONE,
                    };
                    let cx = capsule.x + capsule.w * 0.5;
                    let cy = capsule.y + capsule.h * 0.5;
                    let diag = (capsule.w * capsule.w + capsule.h * capsule.h).sqrt();
                    let square = RectF {
                        x: cx - diag * 0.5,
                        y: cy - diag * 0.5,
                        w: diag,
                        h: diag,
                    };
                    unsafe {
                        dc.PushLayer(&params, None);
                        let m = Matrix3x2::translation(-cx, -cy)
                            * Matrix3x2::rotation(angle.to_radians())
                            * Matrix3x2::translation(cx, cy);
                        dc.SetTransform(&m);
                    }
                    draw_bitmap_cover_fit(dc, bmp, square, opacity);
                    unsafe {
                        dc.SetTransform(&Matrix3x2::identity());
                        dc.PopLayer();
                        drop(core::mem::ManuallyDrop::into_inner(params.geometricMask));
                    }
                } else {
                    draw_cover_bitmap_rounded(dc, factory, bmp, capsule, radius, opacity)?;
                }
                return Ok(true);
            } else if let Some(anim) = view.gif_anim {
                if !anim.frames.is_empty() {
                    let frame = &anim.frames[view.gif_frame_index % anim.frames.len()];
                    draw_cover_bitmap_rounded(dc, factory, &frame.bitmap, capsule, radius, opacity)?;
                    return Ok(true);
                }
            }
            Ok(false)
        }
        PipMediaHook::AvatarGif { rect, radius } => {
            if let Some(anim) = view.gif_anim {
                if !anim.frames.is_empty() {
                    let frame = &anim.frames[view.gif_frame_index % anim.frames.len()];
                    draw_cover_bitmap_rounded(dc, factory, &frame.bitmap, rect, radius, 1.0)?;
                    return Ok(true);
                }
            }
            Ok(false)
        }
        PipMediaHook::AvatarVinyl { cx, cy, radius } => {
            draw_vinyl_disc(
                dc,
                cx,
                cy,
                radius,
                view.in_card_vinyl_angle,
                view.cover_bitmap,
                true,
                view.effective_accent,
            )?;
            Ok(true)
        }
        PipMediaHook::AvatarLogo { rect, radius } => {
            if let Some(logo) = view.app_icon_logo {
                draw_cover_bitmap_rounded(dc, factory, logo, rect, radius, 1.0)?;
                return Ok(true);
            }
            Ok(false)
        }
    }
}

pub(super) fn render_dashboard_media_hook_d2d(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    view: &RenderView<'_>,
    hook: DashboardMediaHook<'_>,
) -> Result<bool> {
    match hook {
        DashboardMediaHook::Timer(h) => {
            render_timer_media_hook_d2d(dc, factory, view, h)?;
            Ok(true)
        }
        DashboardMediaHook::TitleLogo(icon_r) => {
            if let Some(logo) = view.app_icon_logo {
                unsafe {
                    dc.DrawBitmap(
                        logo,
                        Some(&icon_r.to_d2d()),
                        1.0,
                        D2D1_INTERPOLATION_MODE_LINEAR,
                        None,
                        None,
                    );
                }
                Ok(true)
            } else {
                Ok(false)
            }
        }
        DashboardMediaHook::RunningAppIcon { idx, rect } => {
            if let Some(bmp) = view.running_apps.get(idx).and_then(|a| a.icon) {
                unsafe {
                    dc.DrawBitmap(
                        bmp,
                        Some(&rect.to_d2d()),
                        1.0,
                        D2D1_INTERPOLATION_MODE_LINEAR,
                        None,
                        None,
                    );
                }
                Ok(true)
            } else {
                Ok(false)
            }
        }
        DashboardMediaHook::Settings(s_hook) => {
            match s_hook {
                SettingsMediaHook::GifThumb {
                    rect,
                    circle,
                    opacity,
                } => {
                    if let Some(anim) = view.gif_anim {
                        if let Some(frame) = anim.frames.get(view.gif_frame_index % anim.frames.len().max(1)) {
                            if circle {
                                draw_cover_bitmap_circle(
                                    dc,
                                    factory,
                                    &frame.bitmap,
                                    rect.x + rect.w * 0.5,
                                    rect.y + rect.h * 0.5,
                                    rect.w * 0.5,
                                    opacity,
                                )?;
                            } else {
                                draw_cover_bitmap_rounded(dc, factory, &frame.bitmap, rect, 8.0, opacity)?;
                            }
                        }
                    }
                }
                SettingsMediaHook::VinylDisc { cx, cy, radius } => {
                    draw_vinyl_disc(
                        dc,
                        cx,
                        cy,
                        radius,
                        view.in_card_vinyl_angle,
                        view.cover_bitmap,
                        view.config.show_vinyl_spindle,
                        view.effective_accent,
                    )?;
                }
            }
            Ok(true)
        }
        DashboardMediaHook::ShareIcon { target, rect } => {
            let bmp = match target {
                ShareIconTarget::Logo => view.app_icon_logo,
                ShareIconTarget::App(exe) => {
                    let low = exe.to_ascii_lowercase();
                    if low == "focusgrow.exe" || low == "focusgrow-app.exe" {
                        view.app_icon_logo
                    } else {
                        view.app_icons_map.get(&low)
                    }
                }
            };
            if let Some(b) = bmp {
                unsafe {
                    dc.DrawBitmap(
                        b,
                        Some(&rect.to_d2d()),
                        1.0,
                        D2D1_INTERPOLATION_MODE_LINEAR,
                        None,
                        None,
                    );
                }
                Ok(true)
            } else {
                Ok(false)
            }
        }
        DashboardMediaHook::StatsIcon { exe, rect } => {
            let low = exe.to_ascii_lowercase();
            let bmp = if low == "focusgrow.exe" || low == "focusgrow-app.exe" {
                view.app_icon_logo
            } else {
                view.app_icons_map.get(&low)
            };
            if let Some(b) = bmp {
                unsafe {
                    dc.DrawBitmap(
                        b,
                        Some(&rect.to_d2d()),
                        1.0,
                        D2D1_INTERPOLATION_MODE_LINEAR,
                        None,
                        None,
                    );
                }
                Ok(true)
            } else {
                Ok(false)
            }
        }
    }
}
