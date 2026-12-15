mod ambient_mixer;
#[allow(dead_code)]
mod canvas_icons;
#[allow(dead_code)]
mod canvas_primitives;
#[cfg(windows)]
mod d2d_hooks;
mod dashboard;
mod guard_panel;
#[cfg(windows)]
#[allow(dead_code)]
mod icons;
mod layout;
mod modals;
mod pip;
#[cfg(windows)]
#[allow(dead_code)]
mod primitives;
mod settings;
mod share;
mod stats;
mod timer_visuals;
mod types;

#[cfg(test)]
mod tests;

use anyhow::Result;
use focusgrow_core::PipStyle;
use focusgrow_gfx::CanvasBackend;
#[cfg(windows)]
use focusgrow_gfx::D2DCanvas;
#[cfg(windows)]
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
#[cfg(windows)]
use windows::Win32::Graphics::Direct2D::{ID2D1DeviceContext, ID2D1Factory1};
#[cfg(windows)]
use windows::Win32::Graphics::DirectWrite::IDWriteFactory;

#[cfg(windows)]
use d2d_hooks::{render_dashboard_media_hook_d2d, render_pip_media_hook_d2d};

#[allow(unused_imports)]
pub use guard_panel::build_site_entries;
#[allow(unused_imports)]
pub use layout::{blocked_apps_capacity, compute_layout};
#[allow(unused_imports)]
pub use share::build_share_report_text;
#[cfg(windows)]
pub use share::export_share_card_png;
#[allow(unused_imports)]
pub use stats::period_app_breakdown;
#[allow(unused_imports)]
pub use types::{
    AppFilter, AppSort, CityEntry, ControlId, DayPeriod, GuardTab, LayoutQuery,
    NumericEditField, RectF, RenderView, RunningAppView, SettingsTab, StatsAppRow, StatsPeriod,
    UiLayout, ACCENT_PRESETS, CITY_PRESETS, COMMON_SITE_PRESETS, TIMER_THEMES,
};

use dashboard::render_dashboard_ui;
use pip::{render_pip_capsule_ui, render_pip_ui};

/// Cross-platform UI renderer targeting any `CanvasBackend` (`D2DCanvas` on Windows, `SkiaCanvas` on macOS).
#[allow(dead_code)]
pub fn render_ui_canvas(
    canvas: &mut dyn CanvasBackend,
    layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    if view.config.pip_mode {
        if view.config.pip_style == PipStyle::Capsule {
            render_pip_capsule_ui(canvas, &|_| Ok(false), layout, view)
        } else {
            render_pip_ui(canvas, &|_| Ok(false), layout, view)
        }
    } else {
        render_dashboard_ui(canvas, &|_| Ok(false), layout, view)
    }
}

#[cfg(windows)]
pub fn render_ui(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    dwrite: &IDWriteFactory,
    w: f32,
    h: f32,
    view: &RenderView<'_>,
) -> Result<UiLayout> {
    let site_rows = if view.config.pip_mode {
        0
    } else {
        build_site_entries(view).len()
    };
    let stats_app_rows = if view.show_stats_modal && !view.config.pip_mode {
        period_app_breakdown(view.stats, view.today_date, view.stats_period)
            .len()
            .min(8)
    } else {
        0
    };
    let layout = compute_layout(&LayoutQuery {
        w,
        h,
        config: view.config,
        guard_tab: view.guard_tab,
        visible_app_rows: view.running_apps.len(),
        site_rows,
        site_scroll: view.site_scroll,
        settings_tab: view.settings_tab,
        settings_scroll: view.settings_scroll,
        show_ambient_mixer: view.show_ambient_mixer,
        show_stats_modal: view.show_stats_modal,
        show_share_modal: view.show_share_modal,
        show_goal_modal: view.show_goal_modal,
        show_prayer_modal: view.show_prayer_modal,
        prayer_city_rows: view.prayer_city_results.len(),
        stats_app_rows,
        show_pip_drawer: view.show_pip_gif_drawer,
        has_track: view.track.is_some(),
        phase: view.timer.phase(),
    });

    unsafe {
        dc.Clear(Some(&D2D1_COLOR_F {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        }));
    }

    let mut canvas = D2DCanvas::new(dc, factory, dwrite, w, h);
    if view.config.pip_mode {
        let hook = |h| render_pip_media_hook_d2d(dc, factory, view, h);
        if view.config.pip_style == PipStyle::Capsule {
            render_pip_capsule_ui(&mut canvas, &hook, &layout, view)?;
        } else {
            render_pip_ui(&mut canvas, &hook, &layout, view)?;
        }
    } else {
        render_dashboard_ui(
            &mut canvas,
            &|h| render_dashboard_media_hook_d2d(dc, factory, view, h),
            &layout,
            view,
        )?;
    }

    Ok(layout)
}
