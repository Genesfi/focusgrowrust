use anyhow::Result;
use focusgrow_audio::sound_style_label;
use focusgrow_core::{AmbientMode, GifDisplayMode, PipStyle, VinylSide};
use focusgrow_gfx::{CanvasBackend, Color, FontWeight, Point, Rect, TextAlign};

use crate::ytmpx::PlaybackState;

use super::canvas_icons::{draw_icon_badge, draw_vector_icon, draw_vector_pill};
use super::canvas_primitives::{
    draw_dashed_divider, draw_rounded_card, draw_segment_button, draw_setting_card_row,
    draw_setting_inline_row, draw_slider_track, draw_subtle_button, draw_switch_pill, draw_text,
    draw_text_nowrap, to_rect,
};
use super::canvas_icons::VectorIcon;
use super::layout::{appearance_cards, find_hit, session_keywords_layout, sound_tab_layout};
use super::types::{
    ControlId, RectF, RenderView, SettingsTab, UiLayout, ACCENT_PRESETS, TIMER_THEMES,
};

#[derive(Clone, Copy)]
pub(super) enum SettingsMediaHook {
    GifThumb {
        rect: RectF,
        circle: bool,
        opacity: f32,
    },
    VinylDisc {
        cx: f32,
        cy: f32,
        radius: f32,
    },
}
pub(super) fn draw_settings_modal(
    c: &mut dyn CanvasBackend,
    media_hook: &dyn Fn(SettingsMediaHook) -> Result<()>,
    card: RectF,
    mr: RectF,
    layout: &UiLayout,
    view: &RenderView<'_>,
    tab: SettingsTab,
) -> Result<()> {
    // Dim backdrop behind modal dialog
    draw_rounded_card(c, card, layout.card_radius, Color::rgba(8, 8, 12, 0.72), Color::rgba(0, 0, 0, 0.0), 0.0)?;
    draw_rounded_card(c, mr, 14.0, Color::rgba(28, 28, 32, 0.99), Color::rgba(255, 255, 255, 0.12), 1.0)?;

    // Header matching settings_appearance.png: glowing Gear icon badge + Settings & Preferences + subtitle
    draw_icon_badge(
        c,
        RectF { x: mr.x + 18.0, y: mr.y + 13.0, w: 30.0, h: 30.0 },
        9.0,
        VectorIcon::Gear,
        view.effective_accent,
    )?;
    draw_text_nowrap(
        c,
        "Settings & Preferences",
        RectF { x: mr.x + 56.0, y: mr.y + 11.0, w: mr.w - 106.0, h: 20.0 },
        14.5,
        FontWeight::Bold,
        Color::rgba(248, 248, 252, 0.98),
        TextAlign::Leading,
    )?;
    draw_text_nowrap(
        c,
        "Configure timer rules, audio alerts, PiP window, and appearance",
        RectF { x: mr.x + 56.0, y: mr.y + 30.0, w: mr.w - 106.0, h: 16.0 },
        10.5,
        FontWeight::Normal,
        Color::rgba(155, 155, 166, 0.90),
        TextAlign::Leading,
    )?;
    draw_vector_pill(
        c,
        find_hit(layout, ControlId::BtnCloseModal),
        VectorIcon::Close,
        view.hovered == Some(ControlId::BtnCloseModal),
        false,
        "#EF4444",
    )?;

    // 6-tab segmented bar matching settings_appearance.png
    let tab_bar = RectF { x: mr.x + 18.0, y: mr.y + 58.0, w: mr.w - 36.0, h: 32.0 };
    draw_rounded_card(c, tab_bar, 10.0, Color::rgba(19, 19, 22, 0.96), Color::rgba(255, 255, 255, 0.06), 1.0)?;
    let tabs = [
        (SettingsTab::Appearance, "Appearance", VectorIcon::Palette),
        (SettingsTab::Session, "Session", VectorIcon::Clock),
        (SettingsTab::PipMode, "PiP Mode", VectorIcon::PipPop),
        (SettingsTab::Sound, "Sound", VectorIcon::Bell),
        (SettingsTab::MobileSync, "Mobile Sync", VectorIcon::Smartphone),
        (SettingsTab::System, "System", VectorIcon::Gear),
    ];
    for (t, label, icon) in tabs {
        let Some(tr) = find_hit(layout, ControlId::BtnSettingsTab(t)) else { continue; };
        let active = tab == t;
        let hov = view.hovered == Some(ControlId::BtnSettingsTab(t));
        let (fill, border, fg) = if active {
            (Color::from_hex(view.effective_accent, 0.95), Color::rgba(255, 255, 255, 0.14), Color::contrast_fg(view.effective_accent))
        } else if hov {
            (Color::rgba(52, 52, 60, 0.85), Color::rgba(255, 255, 255, 0.08), Color::rgba(240, 240, 248, 0.96))
        } else {
            (Color::rgba(0, 0, 0, 0.0), Color::rgba(0, 0, 0, 0.0), Color::rgba(186, 186, 198, 0.90))
        };
        if fill.a > 0.0 || border.a > 0.0 {
            draw_rounded_card(c, tr, 7.0, fill, border, 1.0)?;
        }
        let wt = if active { FontWeight::Bold } else { FontWeight::Medium };
        let tw = c.measure_text(label, 10.5, wt);
        let sx = tr.x + ((tr.w - (12.0 + 4.0 + tw)).max(4.0)) * 0.5;
        draw_vector_icon(c, RectF { x: sx, y: tr.y + (tr.h - 12.0) * 0.5, w: 12.0, h: 12.0 }, icon, fg)?;
        draw_text_nowrap(
        c,
            label,
            RectF { x: sx + 16.0, y: tr.y, w: (tr.x + tr.w - 3.0 - (sx + 16.0)).max(16.0), h: tr.h },
            10.5,
            wt,
            fg,
            TextAlign::Leading,
        )?;
    }

    let Some(body) = layout.modal_body_rect else {
        return Ok(());
    };

    c.push_clip_rect(to_rect(body));
    let body_res = match tab {
        SettingsTab::Appearance => draw_settings_appearance(c, media_hook, body, layout, view),
        SettingsTab::Session => draw_settings_session(c, body, layout, view),
        SettingsTab::PipMode => draw_settings_pip(c, body, layout, view),
        SettingsTab::Sound => draw_settings_sound(c, body, layout, view),
        SettingsTab::MobileSync => draw_settings_mobile(c, media_hook, body, layout, view),
        SettingsTab::System => draw_settings_system(c, body, layout, view),
    };
    c.pop_clip_rect();
    body_res?;

    // Slim Fluent scrollbar thumb on right edge when scrollable
    if layout.settings_max_scroll > 1.0 {
        let track = RectF { x: body.x + body.w - 4.0, y: body.y + 2.0, w: 4.0, h: body.h - 4.0 };
        draw_rounded_card(c, track, 2.0, Color::rgba(255, 255, 255, 0.06), Color::rgba(0, 0, 0, 0.0), 0.0)?;
        let total_h = body.h + layout.settings_max_scroll;
        let thumb_h = ((body.h / total_h) * track.h).clamp(28.0, track.h);
        let ratio = (view.settings_scroll / layout.settings_max_scroll).clamp(0.0, 1.0);
        let thumb_y = track.y + (track.h - thumb_h) * ratio;
        draw_rounded_card(c, RectF { x: track.x, y: thumb_y, w: 4.0, h: thumb_h }, 2.0, Color::rgba(255, 255, 255, 0.28), Color::rgba(0, 0, 0, 0.0), 0.0)?;
    }

    Ok(())
}

fn draw_settings_appearance(
    c: &mut dyn CanvasBackend,
    media_hook: &dyn Fn(SettingsMediaHook) -> Result<()>,
    body: RectF,
    layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    let cards = appearance_cards(body, view.config, view.settings_scroll);

    // --- Section 1: Timer Ring Theme ---
    draw_rounded_card(c, cards.sec1, 12.0, Color::rgba(36, 36, 40, 0.94), Color::rgba(255, 255, 255, 0.07), 1.0)?;
    let p1x = cards.sec1.x + 14.0;
    let p1w = cards.sec1.w - 28.0;
    draw_text_nowrap(c, "Timer Ring Theme", RectF { x: p1x, y: cards.sec1.y + 12.0, w: p1w, h: 18.0 }, 12.8, FontWeight::Bold, Color::rgba(246, 246, 252, 0.98), TextAlign::Leading)?;
    draw_text_nowrap(c, "Choose a visual animation style for the circular focus timer:", RectF { x: p1x, y: cards.sec1.y + 31.0, w: p1w, h: 15.0 }, 10.5, FontWeight::Normal, Color::rgba(161, 161, 170, 0.88), TextAlign::Leading)?;

    let chip_w = (p1w - 16.0) / 3.0;
    let mut y = cards.sec1.y + 52.0;
    let theme_icons = [
        VectorIcon::RingCircle,
        VectorIcon::HourglassMini,
        VectorIcon::Waves,
        VectorIcon::BarsMini,
        VectorIcon::DotsMini,
        VectorIcon::OrbitMini,
    ];
    for (i, (key, label)) in TIMER_THEMES.iter().enumerate() {
        let col = (i % 3) as f32;
        let row = (i / 3) as f32;
        let r = RectF { x: p1x + (chip_w + 8.0) * col, y: y + row * 38.0, w: chip_w, h: 32.0 };
        let active = view.config.timer_theme.eq_ignore_ascii_case(key);
        let hovered = view.hovered == Some(ControlId::BtnRingTheme(i));
        let bg = if active { Color::from_hex(view.effective_accent, 0.14) } else if hovered { Color::rgba(56, 56, 64, 0.92) } else { Color::rgba(46, 46, 52, 0.88) };
        let border = if active { Color::from_hex(view.effective_accent, 0.92) } else { Color::rgba(255, 255, 255, 0.07) };
        draw_rounded_card(c, r, 8.0, bg, border, 1.0)?;
        let wt = if active { FontWeight::Bold } else { FontWeight::Medium };
        let fg = if active { Color::from_hex(view.effective_accent, 0.98) } else { Color::rgba(244, 244, 250, 0.96) };
        let tw = c.measure_text(label, 11.0, wt);
        let sx = r.x + ((r.w - (13.0 + 6.0 + tw)).max(6.0)) * 0.5;
        let ic = theme_icons.get(i).copied().unwrap_or(VectorIcon::RingCircle);
        draw_vector_icon(c, RectF { x: sx, y: r.y + (r.h - 13.0) * 0.5, w: 13.0, h: 13.0 }, ic, fg)?;
        draw_text_nowrap(c, label, RectF { x: sx + 19.0, y: r.y, w: (r.x + r.w - 4.0 - (sx + 19.0)).max(20.0), h: r.h }, 11.0, wt, Color::rgba(244, 244, 250, 0.96), TextAlign::Leading)?;
    }
    y += 78.0;
    draw_dashed_divider(c, p1x, y, p1w)?;
    y += 4.0;
    if view.config.timer_theme == "hourglass" {
        draw_setting_inline_row(c, RectF { x: p1x, y, w: p1w, h: 36.0 }, "Auto-Rotate Hourglass Every 5s", None, view.config.auto_rotate_hourglass, view.hovered == Some(ControlId::BtnToggleHourglassRotate), view.effective_accent)?;
        y += 38.0;
        draw_dashed_divider(c, p1x, y - 2.0, p1w)?;
    }
    draw_setting_inline_row(
        c,
        RectF { x: p1x, y, w: p1w, h: 40.0 },
        "Stealth Mode (Click Timer to Toggle)",
        Some("Hide countdown timer digits to avoid clock-watching anxiety"),
        view.config.stealth_active,
        view.hovered == Some(ControlId::BtnToggleStealthTimer),
        view.effective_accent,
    )?;
    y += 42.0;
    draw_dashed_divider(c, p1x, y - 2.0, p1w)?;
    draw_setting_inline_row(
        c,
        RectF { x: p1x, y, w: p1w, h: 40.0 },
        "Hover to Peek Digits",
        Some("Temporarily fade in hidden countdown digits on mouse hover"),
        view.config.stealth_hover_peek,
        view.hovered == Some(ControlId::BtnToggleStealthPeek),
        view.effective_accent,
    )?;

    // --- Section 2: Accent Color Palette ---
    draw_rounded_card(c, cards.sec2, 12.0, Color::rgba(36, 36, 40, 0.94), Color::rgba(255, 255, 255, 0.07), 1.0)?;
    let p2x = cards.sec2.x + 14.0;
    let p2w = cards.sec2.w - 28.0;
    draw_text_nowrap(c, "Accent Color Palette", RectF { x: p2x, y: cards.sec2.y + 12.0, w: p2w - 110.0, h: 18.0 }, 12.8, FontWeight::Bold, Color::rgba(246, 246, 252, 0.98), TextAlign::Leading)?;
    let synced_badge = view.config.dynamic_album_enabled && view.track.is_some();
    let badge_r = RectF { x: p2x + p2w - 98.0, y: cards.sec2.y + 11.0, w: 98.0, h: 22.0 };
    draw_rounded_card(c, badge_r, 11.0, if synced_badge { Color::from_hex(view.effective_accent, 0.16) } else { Color::rgba(48, 48, 56, 0.85) }, if synced_badge { Color::from_hex(view.effective_accent, 0.65) } else { Color::rgba(255, 255, 255, 0.1) }, 1.0)?;
    draw_text_nowrap(c, if synced_badge { "♫ Track Synced" } else { "Manual Preset" }, badge_r, 10.0, FontWeight::SemiBold, if synced_badge { Color::from_hex(view.effective_accent, 0.96) } else { Color::rgba(175, 175, 186, 0.9) }, TextAlign::Center)?;
    draw_text_nowrap(c, "Default UI accent color used across gauges, highlights, and buttons:", RectF { x: p2x, y: cards.sec2.y + 31.0, w: p2w, h: 15.0 }, 10.5, FontWeight::Normal, Color::rgba(161, 161, 170, 0.88), TextAlign::Leading)?;

    let sw_w = (p2w - 30.0) / 6.0;
    let sw_y = cards.sec2.y + 54.0;
    for (i, (name, hex)) in ACCENT_PRESETS.iter().enumerate() {
        let r = RectF { x: p2x + (sw_w + 6.0) * i as f32, y: sw_y, w: sw_w, h: 32.0 };
        let selected = view.config.accent_color.eq_ignore_ascii_case(hex);
        let hovered = view.hovered == Some(ControlId::AccentPreset(i));
        let bg = if selected { Color::from_hex(hex, 0.16) } else if hovered { Color::rgba(56, 56, 64, 0.92) } else { Color::rgba(44, 44, 50, 0.88) };
        let border = if selected { Color::from_hex(hex, 0.95) } else { Color::rgba(255, 255, 255, 0.08) };
        draw_rounded_card(c, r, 8.0, bg, border, 1.0)?;
        // Left vertical accent pill + colored dot matching settings_appearance.png
        draw_rounded_card(c, RectF { x: r.x, y: r.y + 2.0, w: 3.5, h: r.h - 4.0 }, 2.0, Color::from_hex(hex, 0.98), Color::rgba(0, 0, 0, 0.0), 0.0)?;
        c.fill_circle(Point::new(r.x + 14.0, r.y + r.h * 0.5), 4.5, Color::from_hex(hex, 0.98))?;
        draw_text_nowrap(c, name, RectF { x: r.x + 22.0, y: r.y, w: (r.w - 25.0).max(20.0), h: r.h }, 10.5, if selected { FontWeight::Bold } else { FontWeight::Medium }, Color::rgba(235, 235, 245, 0.95), TextAlign::Leading)?;
    }

    draw_dashed_divider(c, p2x, sw_y + 40.0, p2w)?;
    draw_setting_inline_row(
        c,
        RectF { x: p2x, y: sw_y + 44.0, w: p2w, h: 42.0 },
        "Dynamic Album Accent Sync",
        Some("Extracts accent palette from album art in real-time"),
        view.config.dynamic_album_enabled,
        view.hovered == Some(ControlId::BtnToggleDynamicAlbum),
        view.effective_accent,
    )?;
    draw_dashed_divider(c, p2x, sw_y + 89.0, p2w)?;
    draw_setting_inline_row(
        c,
        RectF { x: p2x, y: sw_y + 92.0, w: p2w, h: 42.0 },
        "High-Contrast Complementary Accent",
        Some("Generates contrasting gauge & background colors"),
        view.config.use_complementary_color,
        view.hovered == Some(ControlId::BtnToggleComplementary),
        view.effective_accent,
    )?;
    draw_dashed_divider(c, p2x, sw_y + 137.0, p2w)?;
    draw_setting_inline_row(
        c,
        RectF { x: p2x, y: sw_y + 140.0, w: p2w, h: 42.0 },
        "Browser Music Sync (:8765)",
        Some("Runs built-in WebSocket server for YT Music & extensions"),
        view.config.media_sync_enabled,
        view.hovered == Some(ControlId::BtnToggleMediaSync),
        view.effective_accent,
    )?;
    draw_dashed_divider(c, p2x, sw_y + 185.0, p2w)?;
    draw_setting_inline_row(
        c,
        RectF { x: p2x, y: sw_y + 188.0, w: p2w, h: 42.0 },
        "Spotify & Desktop Media Sync",
        Some("Syncs desktop Spotify and Windows system media player"),
        view.config.spotify_sync_enabled,
        view.hovered == Some(ControlId::BtnToggleSpotifySync),
        view.effective_accent,
    )?;

    // --- Section 3: Mode-specific Timer Ambient Backdrop ---
    draw_rounded_card(c, cards.sec3, 12.0, Color::rgba(36, 36, 40, 0.94), Color::rgba(255, 255, 255, 0.07), 1.0)?;
    let p3x = cards.sec3.x + 14.0;
    let p3w = cards.sec3.w - 28.0;
    draw_text_nowrap(c, "Timer Ambient Backdrop", RectF { x: p3x, y: cards.sec3.y + 12.0, w: p3w, h: 18.0 }, 12.8, FontWeight::Bold, Color::rgba(246, 246, 252, 0.98), TextAlign::Leading)?;
    draw_text_nowrap(c, "Visual theme displayed inside or behind the focus card:", RectF { x: p3x, y: cards.sec3.y + 31.0, w: p3w, h: 15.0 }, 10.5, FontWeight::Normal, Color::rgba(161, 161, 170, 0.88), TextAlign::Leading)?;

    let mut y3 = cards.sec3.y + 52.0;
    let seg3 = (p3w - 12.0) / 3.0;
    let amb = [
        (ControlId::BtnAmbientDefault, "Default Plant Sprout", view.config.ambient_mode == AmbientMode::Default),
        (ControlId::BtnAmbientYtMusic, "YT Music Vinyl", view.config.ambient_mode == AmbientMode::YtMusic),
        (ControlId::BtnAmbientCustom, "Custom GIF / File...", view.config.ambient_mode == AmbientMode::Custom),
    ];
    for (i, (id, label, active)) in amb.into_iter().enumerate() {
        draw_segment_button(c, Some(RectF { x: p3x + (seg3 + 6.0) * i as f32, y: y3, w: seg3, h: 30.0 }), label, active, view.hovered == Some(id), view.effective_accent)?;
    }
    y3 += 40.0;

    match view.config.ambient_mode {
        AmbientMode::Default => {
            let badge = RectF { x: p3x, y: y3, w: p3w, h: 48.0 };
            draw_rounded_card(c, badge, 8.0, Color::rgba(16, 185, 129, 0.08), Color::rgba(52, 211, 153, 0.28), 1.0)?;
            draw_text(
        c,
                "Plant Growth: Sprout will grow and blossom dynamically in real-time as your focus session progresses.",
                RectF { x: badge.x + 12.0, y: badge.y + 8.0, w: badge.w - 24.0, h: 32.0 },
                10.8,
                FontWeight::Medium,
                Color::rgba(167, 243, 208, 0.94),
                TextAlign::Leading,
            )?;
        }
        AmbientMode::YtMusic => {
            draw_text_nowrap(c, "GIF Display Style:", RectF { x: p3x, y: y3, w: p3w, h: 15.0 }, 10.8, FontWeight::Normal, Color::rgba(168, 168, 178, 0.9), TextAlign::Leading)?;
            let mw = (p3w - 10.0) * 0.5;
            draw_segment_button(c, Some(RectF { x: p3x, y: y3 + 18.0, w: mw, h: 30.0 }), "Circle Inner Ring", view.config.gif_display_mode == GifDisplayMode::Circle, view.hovered == Some(ControlId::BtnGifCircle), view.effective_accent)?;
            draw_segment_button(c, Some(RectF { x: p3x + mw + 10.0, y: y3 + 18.0, w: mw, h: 30.0 }), "Full Panel Fill", view.config.gif_display_mode == GifDisplayMode::Full, view.hovered == Some(ControlId::BtnGifFull), view.effective_accent)?;
            y3 += 58.0;

            draw_text_nowrap(c, "Vinyl Rotation Speed:", RectF { x: p3x, y: y3, w: p3w * 0.6, h: 15.0 }, 10.8, FontWeight::Normal, Color::rgba(168, 168, 178, 0.9), TextAlign::Leading)?;
            draw_text_nowrap(c, &format!("{:.0}s", view.config.vinyl_speed_sec), RectF { x: p3x + p3w * 0.6, y: y3, w: p3w * 0.4, h: 15.0 }, 11.0, FontWeight::Bold, Color::from_hex(view.effective_accent, 0.98), TextAlign::Trailing)?;
            draw_slider_track(c, RectF { x: p3x, y: y3 + 18.0, w: p3w, h: 16.0 }, ((view.config.vinyl_speed_sec - 1.0) / 29.0).clamp(0.0, 1.0), view.effective_accent)?;
            y3 += 40.0;
            let sw = (p3w - 18.0) / 4.0;
            for (i, (spd, lbl)) in [(3.0f32, "Fast (3s)"), (6.0, "Normal (6s)"), (10.0, "Slow (10s)"), (16.0, "Relaxed (16s)")].into_iter().enumerate() {
                let active = (view.config.vinyl_speed_sec - spd).abs() < 0.6;
                draw_segment_button(c, Some(RectF { x: p3x + (sw + 6.0) * i as f32, y: y3, w: sw, h: 26.0 }), lbl, active, view.hovered == Some(ControlId::BtnVinylSpeedPreset(i)), view.effective_accent)?;
            }
            y3 += 36.0;

            draw_text_nowrap(c, "Vinyl Disc Size:", RectF { x: p3x, y: y3, w: p3w * 0.6, h: 15.0 }, 10.8, FontWeight::Normal, Color::rgba(168, 168, 178, 0.9), TextAlign::Leading)?;
            draw_text_nowrap(c, &format!("{}px", view.config.vinyl_size_px), RectF { x: p3x + p3w * 0.6, y: y3, w: p3w * 0.4, h: 15.0 }, 11.0, FontWeight::Bold, Color::from_hex(view.effective_accent, 0.98), TextAlign::Trailing)?;
            draw_slider_track(c, RectF { x: p3x, y: y3 + 18.0, w: p3w, h: 16.0 }, ((view.config.vinyl_size_px as f32 - 120.0) / (850.0 - 120.0)).clamp(0.0, 1.0), view.effective_accent)?;
            y3 += 40.0;
            let zw = (p3w - 12.0) / 3.0;
            for (i, (sz, lbl)) in [(150i32, "Small (150px)"), (340, "Medium (340px)"), (680, "Full Panel (680px)")].into_iter().enumerate() {
                let active = (view.config.vinyl_size_px - sz).abs() <= 15;
                draw_segment_button(c, Some(RectF { x: p3x + (zw + 6.0) * i as f32, y: y3, w: zw, h: 26.0 }), lbl, active, view.hovered == Some(ControlId::BtnVinylSizePreset(i)), view.effective_accent)?;
            }
            y3 += 34.0;
            draw_setting_inline_row(c, RectF { x: p3x, y: y3, w: p3w, h: 36.0 }, "Show Center Spindle (White Disc)", None, view.config.show_vinyl_spindle, view.hovered == Some(ControlId::BtnToggleVinylSpindle), view.effective_accent)?;
        }
        AmbientMode::Custom => {
            draw_text_nowrap(c, "Recent GIFs (Max 5):", RectF { x: p3x, y: y3, w: p3w - 205.0, h: 18.0 }, 10.8, FontWeight::Normal, Color::rgba(168, 168, 178, 0.9), TextAlign::Leading)?;
            draw_subtle_button(c, Some(RectF { x: p3x + p3w - 196.0, y: y3 - 2.0, w: 96.0, h: 22.0 }), "+ Upload New", view.hovered == Some(ControlId::BtnUploadGif))?;
            draw_subtle_button(c, Some(RectF { x: p3x + p3w - 94.0, y: y3 - 2.0, w: 94.0, h: 22.0 }), "Clear history", view.hovered == Some(ControlId::BtnClearRecentGifs))?;
            y3 += 24.0;

            if view.config.recent_gifs.is_empty() {
                draw_text_nowrap(c, "No custom GIF uploaded yet", RectF { x: p3x, y: y3, w: p3w, h: 24.0 }, 10.8, FontWeight::Normal, Color::rgba(148, 148, 158, 0.85), TextAlign::Leading)?;
                y3 += 30.0;
            } else {
                for (i, item) in view.config.recent_gifs.iter().take(5).enumerate() {
                    let active = view.config.custom_gif_id.as_deref() == Some(item.id.as_str());
                    let rr = RectF { x: p3x, y: y3, w: p3w - 28.0, h: 26.0 };
                    draw_rounded_card(c, rr, 6.0, if active { Color::from_hex(view.effective_accent, 0.20) } else { Color::rgba(44, 44, 50, 0.88) }, if active { Color::from_hex(view.effective_accent, 0.72) } else { Color::rgba(255, 255, 255, 0.06) }, 1.0)?;
                    draw_text_nowrap(c, &item.name, RectF { x: rr.x + 8.0, y: rr.y, w: rr.w - 16.0, h: rr.h }, 11.0, if active { FontWeight::SemiBold } else { FontWeight::Normal }, Color::rgba(240, 240, 246, 0.95), TextAlign::Leading)?;
                    draw_subtle_button(c, Some(RectF { x: p3x + p3w - 24.0, y: y3 + 2.0, w: 22.0, h: 22.0 }), "×", view.hovered == Some(ControlId::RecentGifDelete(i)))?;
                    y3 += 30.0;
                }
            }

            y3 += 8.0;
            draw_text_nowrap(c, "GIF Display Style:", RectF { x: p3x, y: y3, w: p3w, h: 15.0 }, 10.8, FontWeight::Normal, Color::rgba(168, 168, 178, 0.9), TextAlign::Leading)?;
            let mw = (p3w - 10.0) * 0.5;
            draw_segment_button(c, Some(RectF { x: p3x, y: y3 + 18.0, w: mw, h: 30.0 }), "Circle Inner Ring", view.config.gif_display_mode == GifDisplayMode::Circle, view.hovered == Some(ControlId::BtnGifCircle), view.effective_accent)?;
            draw_segment_button(c, Some(RectF { x: p3x + mw + 10.0, y: y3 + 18.0, w: mw, h: 30.0 }), "Full Panel Fill", view.config.gif_display_mode == GifDisplayMode::Full, view.hovered == Some(ControlId::BtnGifFull), view.effective_accent)?;
            y3 += 56.0;

            let thumb_size = 72.0f32;
            let thumb_r = RectF { x: p3x + (p3w - thumb_size) * 0.5, y: y3, w: thumb_size, h: thumb_size };
            if view.gif_anim.is_some() {
                let opacity = (view.config.gif_opacity as f32 / 100.0).clamp(0.15, 1.0);
                let is_circle = view.config.gif_display_mode == GifDisplayMode::Circle;
                media_hook(SettingsMediaHook::GifThumb { rect: thumb_r, circle: is_circle, opacity })?;
                if is_circle {
                    c.stroke_circle(Point::new(thumb_r.x + thumb_size * 0.5, thumb_r.y + thumb_size * 0.5), thumb_size * 0.5, Color::from_hex(view.effective_accent, 0.95), focusgrow_gfx::StrokeStyle::solid(2.0))?;
                } else {
                    draw_rounded_card(c, thumb_r, 8.0, Color::TRANSPARENT, Color::from_hex(view.effective_accent, 0.95), 2.0)?;
                }
            } else {
                draw_rounded_card(c, thumb_r, 8.0, Color::rgba(38, 38, 44, 0.9), Color::from_hex(view.effective_accent, 0.5), 1.5)?;
                draw_text_nowrap(c, "GIF", thumb_r, 12.0, FontWeight::Bold, Color::rgba(161, 161, 170, 0.8), TextAlign::Center)?;
            }
            let active_gif_label = if view.config.custom_gif_name.is_empty() {
                "Click + Upload New to load GIF"
            } else {
                view.config.custom_gif_name.as_str()
            };
            draw_text_nowrap(c, active_gif_label, RectF { x: p3x, y: y3 + 76.0, w: p3w, h: 16.0 }, 11.0, FontWeight::Medium, Color::from_hex(view.effective_accent, 0.98), TextAlign::Center)?;
            y3 += 100.0;

            draw_text_nowrap(c, &format!("GIF Opacity: {}%", view.config.gif_opacity), RectF { x: p3x, y: y3, w: p3w, h: 16.0 }, 11.0, FontWeight::Medium, Color::rgba(210, 210, 220, 0.92), TextAlign::Leading)?;
            if let Some(slider) = layout.opacity_slider_rect {
                let ratio = ((view.config.gif_opacity as f32 - 15.0) / 85.0).clamp(0.0, 1.0);
                draw_slider_track(c, slider, ratio, view.effective_accent)?;
            }
        }
    }

    Ok(())
}

fn draw_settings_session(
    c: &mut dyn CanvasBackend,
    body: RectF,
    _layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    let w = (body.w - 10.0).max(200.0);
    let mut y = body.y - view.settings_scroll;

    let mut rows: Vec<(ControlId, &str, &str, Option<bool>, Option<String>)> = Vec::new();
    rows.push((
        ControlId::BtnToggleAutoPause,
        "Auto-pause on Inactivity",
        "Pauses focus timer if no keyboard or mouse activity is detected",
        Some(view.config.auto_pause_enabled),
        None,
    ));
    if view.config.auto_pause_enabled {
        rows.push((
            ControlId::BtnAutoPauseThreshold,
            "Inactivity Threshold",
            "Click to cycle time before auto-pausing active session",
            None,
            Some(format!("{}s", view.config.auto_pause_sec)),
        ));
    }
    rows.push((
        ControlId::BtnToggleNeutralOverstay,
        "Neutral App Overstay Guard",
        "Nudges you when spending too long in browsers or neutral apps",
        Some(view.config.neutral_overstay_enabled),
        None,
    ));
    if view.config.neutral_overstay_enabled {
        rows.push((
            ControlId::BtnNeutralThreshold,
            "Reminder Interval",
            "Frequency of neutral app check-in reminders (click to cycle)",
            None,
            Some(format!("{}m", view.config.neutral_overstay_mins)),
        ));
        rows.push((
            ControlId::BtnToggleNeutralSoftblock,
            "Soft-Block on 2x Overstay",
            "Shows dismissable refocus overlay at 2x interval",
            Some(view.config.neutral_softblock_enabled),
            None,
        ));
    }
    rows.push((
        ControlId::BtnToggleAutoClose,
        "Auto-Close Blocked Apps",
        "Gracefully closes forbidden apps after 5s warning during focus",
        Some(view.config.auto_close_blocked_apps),
        None,
    ));
    rows.push((
        ControlId::BtnToggleBlockAllMonitors,
        "Block All Monitors",
        "Cover all displays when restricted (OFF: active monitor only)",
        Some(view.config.block_all_monitors),
        None,
    ));

    for (id, title, sub, toggle, badge) in rows {
        draw_setting_card_row(
        c,
            RectF { x: body.x, y, w, h: 48.0 },
            title,
            sub,
            toggle,
            badge.as_deref(),
            view.hovered == Some(id),
            view.effective_accent,
        )?;
        y += 54.0;

        if id == ControlId::BtnToggleNeutralSoftblock && view.config.neutral_overstay_enabled {
            let kw_lay = session_keywords_layout(
                body.x,
                y,
                w,
                &view.config.productive_browser_keywords,
            );
            draw_rounded_card(
        c,
                kw_lay.card,
                10.0,
                Color::rgba(255, 255, 255, 0.04),
                Color::rgba(255, 255, 255, 0.08),
                1.0,
            )?;
            draw_text_nowrap(
        c,
                "Productive Browser Keywords",
                RectF {
                    x: kw_lay.card.x + 12.0,
                    y: kw_lay.card.y + 10.0,
                    w: (kw_lay.card.w - 124.0).max(120.0),
                    h: 18.0,
                },
                11.8,
                FontWeight::SemiBold,
                Color::rgba(244, 244, 250, 0.96),
                TextAlign::Leading,
            )?;
            draw_text_nowrap(
        c,
                "Tabs matching these URL/title keywords (e.g. tutorial, mv, pinterest.com, tbm=isch) stay productive",
                RectF {
                    x: kw_lay.card.x + 12.0,
                    y: kw_lay.card.y + 28.0,
                    w: (kw_lay.card.w - 24.0).max(120.0),
                    h: 16.0,
                },
                9.6,
                FontWeight::Normal,
                Color::rgba(161, 161, 170, 0.9),
                TextAlign::Leading,
            )?;

            let reset_hov = view.hovered == Some(ControlId::BtnNeutralKeywordReset);
            draw_rounded_card(
        c,
                kw_lay.reset_btn,
                6.0,
                if reset_hov { Color::rgba(255, 255, 255, 0.14) } else { Color::rgba(255, 255, 255, 0.06) },
                Color::rgba(255, 255, 255, 0.14),
                1.0,
            )?;
            draw_text_nowrap(
        c,
                "Reset Defaults",
                kw_lay.reset_btn,
                9.5,
                FontWeight::Medium,
                Color::rgba(220, 224, 234, 0.92),
                TextAlign::Center,
            )?;

            let input_border = if view.keyword_input_focused {
                Color::from_hex(view.effective_accent, 0.80)
            } else if view.hovered == Some(ControlId::BtnNeutralKeywordBox) {
                Color::rgba(255, 255, 255, 0.18)
            } else {
                Color::rgba(255, 255, 255, 0.09)
            };
            draw_rounded_card(c, kw_lay.input, 6.0, Color::rgba(20, 20, 24, 0.92), input_border, 1.0)?;
            let (kw_txt, kw_col) = if view.keyword_input_query.is_empty() {
                (
                    if view.keyword_input_focused {
                        "Type keyword or domain (e.g. mv, tutorial, pinterest.com)..."
                    } else {
                        "Add productive keyword or domain (comma-separated ok)..."
                    },
                    Color::rgba(135, 135, 146, 0.88),
                )
            } else {
                (view.keyword_input_query, Color::rgba(244, 244, 250, 0.98))
            };
            draw_text_nowrap(
        c,
                kw_txt,
                RectF {
                    x: kw_lay.input.x + 10.0,
                    y: kw_lay.input.y,
                    w: (kw_lay.input.w - 34.0).max(40.0),
                    h: kw_lay.input.h,
                },
                10.5,
                FontWeight::Normal,
                kw_col,
                TextAlign::Leading,
            )?;
            if !view.keyword_input_query.is_empty() {
                let clr_hov = view.hovered == Some(ControlId::BtnNeutralKeywordClear);
                draw_rounded_card(
        c,
                    kw_lay.clear_btn,
                    4.0,
                    if clr_hov { Color::rgba(255, 255, 255, 0.16) } else { Color::rgba(255, 255, 255, 0.06) },
                    Color::rgba(255, 255, 255, 0.0),
                    0.0,
                )?;
                draw_text_nowrap(
        c,
                    "×",
                    kw_lay.clear_btn,
                    11.5,
                    FontWeight::Bold,
                    Color::rgba(220, 224, 234, 0.9),
                    TextAlign::Center,
                )?;
            }

            let add_hov = view.hovered == Some(ControlId::BtnNeutralKeywordAdd);
            draw_rounded_card(
        c,
                kw_lay.add_btn,
                6.0,
                if add_hov { Color::from_hex(view.effective_accent, 0.36) } else { Color::from_hex(view.effective_accent, 0.22) },
                Color::from_hex(view.effective_accent, 0.68),
                1.0,
            )?;
            draw_text_nowrap(
        c,
                "+ Add",
                kw_lay.add_btn,
                10.5,
                FontWeight::SemiBold,
                Color::rgba(255, 255, 255, 0.98),
                TextAlign::Center,
            )?;

            if kw_lay.chips.is_empty() {
                draw_text_nowrap(
        c,
                    "No keywords configured — neutral browser tabs follow normal timer",
                    RectF {
                        x: kw_lay.card.x + 12.0,
                        y: kw_lay.input.y + 36.0,
                        w: (kw_lay.card.w - 24.0).max(120.0),
                        h: 20.0,
                    },
                    10.0,
                    FontWeight::Normal,
                    Color::rgba(145, 145, 158, 0.85),
                    TextAlign::Leading,
                )?;
            } else {
                for (idx, chip_r) in kw_lay.chips {
                    let Some(kw) = view.config.productive_browser_keywords.get(idx) else {
                        continue;
                    };
                    let hov = view.hovered == Some(ControlId::BtnNeutralKeywordRemove(idx));
                    draw_rounded_card(
        c,
                        chip_r,
                        6.0,
                        if hov { Color::rgba(248, 113, 113, 0.22) } else { Color::from_hex(view.effective_accent, 0.14) },
                        if hov { Color::rgba(248, 113, 113, 0.65) } else { Color::from_hex(view.effective_accent, 0.42) },
                        1.0,
                    )?;
                    draw_text_nowrap(
        c,
                        kw,
                        RectF {
                            x: chip_r.x + 8.0,
                            y: chip_r.y,
                            w: (chip_r.w - 22.0).max(16.0),
                            h: chip_r.h,
                        },
                        10.0,
                        FontWeight::Medium,
                        Color::rgba(244, 244, 250, 0.95),
                        TextAlign::Leading,
                    )?;
                    draw_text_nowrap(
        c,
                        "×",
                        RectF {
                            x: chip_r.x + chip_r.w - 16.0,
                            y: chip_r.y,
                            w: 12.0,
                            h: chip_r.h,
                        },
                        10.5,
                        FontWeight::Bold,
                        if hov { Color::rgba(254, 202, 202, 0.98) } else { Color::rgba(190, 195, 210, 0.8) },
                        TextAlign::Center,
                    )?;
                }
            }
            y += kw_lay.block_h;
        }
    }
    Ok(())
}

fn draw_settings_pip(
    c: &mut dyn CanvasBackend,
    body: RectF,
    _layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    let w = (body.w - 10.0).max(200.0);
    let mut y = body.y - view.settings_scroll;

    draw_text_nowrap(c, "PiP Window Format", RectF { x: body.x, y, w, h: 16.0 }, 11.5, FontWeight::SemiBold, Color::rgba(225, 225, 236, 0.94), TextAlign::Leading)?;
    let sw_mode = (w - 10.0) * 0.5;
    draw_segment_button(c, Some(RectF { x: body.x, y: y + 20.0, w: sw_mode, h: 30.0 }), "Standard Card", view.config.pip_style == PipStyle::Card, view.hovered == Some(ControlId::BtnPipStyleCard), view.effective_accent)?;
    draw_segment_button(c, Some(RectF { x: body.x + sw_mode + 10.0, y: y + 20.0, w: sw_mode, h: 30.0 }), "Dynamic Capsule", view.config.pip_style == PipStyle::Capsule, view.hovered == Some(ControlId::BtnPipStyleCapsule), view.effective_accent)?;
    y += 60.0;

    if view.config.pip_style == PipStyle::Capsule {
        draw_setting_card_row(
        c,
            RectF { x: body.x, y, w, h: 48.0 },
            "Center Album Artwork",
            "Display YouTube Music album art in the middle of the capsule",
            Some(view.config.pip_capsule_album_bg),
            None,
            view.hovered == Some(ControlId::BtnToggleCapsuleAlbumBg),
            view.effective_accent,
        )?;
        y += 54.0;

        if view.config.pip_capsule_album_bg {
            draw_setting_card_row(
        c,
                RectF { x: body.x, y, w, h: 48.0 },
                "Spinning Disc (Vinyl Effect)",
                "Smoothly rotate album art like a spinning vinyl disc",
                Some(view.config.pip_capsule_album_spin),
                None,
                view.hovered == Some(ControlId::BtnToggleCapsuleAlbumSpin),
                view.effective_accent,
            )?;
            y += 54.0;

            draw_setting_card_row(
        c,
                RectF { x: body.x, y, w, h: 48.0 },
                "Album Art Transparency",
                "Adjust background artwork opacity (click to cycle)",
                None,
                Some(&format!("{}%", view.config.pip_capsule_album_opacity)),
                view.hovered == Some(ControlId::BtnCapsuleAlbumOpacity),
                view.effective_accent,
            )?;
            y += 54.0;
        }
    }

    let rows = [
        (ControlId::BtnToggleAutoPip, "Auto-PIP on Session Start", "Automatically transforms into floating PiP when focus session begins", view.config.auto_pip),
        (ControlId::BtnToggleAutoPipBlur, "Auto-PIP on Blur (Click Outside)", "Switches to floating PiP when window loses focus during a session", view.config.auto_pip_on_blur),
        (ControlId::BtnToggleHideTaskbarInPip, "Hide Taskbar Icon in PiP", "Keep your Windows taskbar ultra-clean while in PiP mini mode", view.config.hide_taskbar_in_pip),
    ];
    for (id, title, sub, enabled) in rows {
        draw_setting_card_row(c, RectF { x: body.x, y, w, h: 48.0 }, title, sub, Some(enabled), None, view.hovered == Some(id), view.effective_accent)?;
        y += 54.0;
    }

    if view.config.pip_style == PipStyle::Card {
        draw_setting_card_row(
        c,
            RectF { x: body.x, y, w, h: 48.0 },
            "Peeking Vinyl in PiP Mode",
            "Spinning vinyl sleeve smoothly pokes out behind the floating card",
            Some(view.config.pip_peeking_vinyl_enabled),
            None,
            view.hovered == Some(ControlId::BtnTogglePeekingVinyl),
            view.effective_accent,
        )?;
        y += 54.0;

        draw_text_nowrap(c, "Vinyl Peeking Side", RectF { x: body.x, y, w, h: 16.0 }, 11.5, FontWeight::SemiBold, Color::rgba(225, 225, 236, 0.94), TextAlign::Leading)?;
        let sw = (w - 10.0) * 0.5;
        draw_segment_button(c, Some(RectF { x: body.x, y: y + 20.0, w: sw, h: 30.0 }), "Left", view.config.pip_peeking_vinyl_side == VinylSide::Left, view.hovered == Some(ControlId::BtnVinylSideLeft), view.effective_accent)?;
        draw_segment_button(c, Some(RectF { x: body.x + sw + 10.0, y: y + 20.0, w: sw, h: 30.0 }), "Right", view.config.pip_peeking_vinyl_side == VinylSide::Right, view.hovered == Some(ControlId::BtnVinylSideRight), view.effective_accent)?;
    }
    Ok(())
}

fn draw_settings_sound(
    c: &mut dyn CanvasBackend,
    body: RectF,
    _layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    let sl = sound_tab_layout(body, view.config, view.settings_scroll);
    let accent = view.effective_accent;

    draw_text_nowrap(
        c,
        "NOTIFICATIONS",
        RectF { x: body.x, y: sl.notif_hdr_y, w: body.w - 16.0, h: 16.0 },
        10.2,
        FontWeight::Bold,
        Color::from_hex(accent, 0.96),
        TextAlign::Leading,
    )?;
    draw_setting_card_row(
        c,
        sl.notif_row,
        "Desktop Toast Notifications",
        "Show Windows system notifications on timer starts, breaks, and finishes",
        Some(view.config.notifications_enabled),
        None,
        view.hovered == Some(ControlId::BtnToggleNotifications),
        accent,
    )?;

    draw_text_nowrap(
        c,
        "FOCUS & BREAK SOUND EFFECTS",
        RectF { x: body.x, y: sl.effects_hdr_y, w: body.w - 16.0, h: 16.0 },
        10.2,
        FontWeight::Bold,
        Color::from_hex(accent, 0.96),
        TextAlign::Leading,
    )?;

    let sound_cards = [
        (
            "Work / Focus Sound",
            "Plays when a focus period begins",
            view.config.focus_sound.as_str(),
            view.config.custom_focus_audio_name.as_deref().or_else(|| {
                view.config.custom_focus_audio_path.as_deref().and_then(|p| std::path::Path::new(p).file_name()?.to_str())
            }),
            sl.alert_focus,
            ControlId::BtnFocusSoundCycle,
            ControlId::BtnFocusSoundTest,
            ControlId::BtnFocusSoundUpload,
        ),
        (
            "Break Session Sound",
            "Plays when break time begins",
            view.config.break_sound.as_str(),
            view.config.custom_break_audio_name.as_deref().or_else(|| {
                view.config.custom_break_audio_path.as_deref().and_then(|p| std::path::Path::new(p).file_name()?.to_str())
            }),
            sl.alert_break,
            ControlId::BtnBreakSoundCycle,
            ControlId::BtnBreakSoundTest,
            ControlId::BtnBreakSoundUpload,
        ),
        (
            "Reminder / Warning Sound",
            "Plays 60s before break or focus begins",
            view.config.warning_sound.as_str(),
            view.config.custom_warning_audio_name.as_deref().or_else(|| {
                view.config.custom_warning_audio_path.as_deref().and_then(|p| std::path::Path::new(p).file_name()?.to_str())
            }),
            sl.alert_warn,
            ControlId::BtnWarningSoundCycle,
            ControlId::BtnWarningSoundTest,
            ControlId::BtnWarningSoundUpload,
        ),
    ];

    for (title, sub, style, custom_name, rects, cid_cycle, cid_test, cid_upload) in sound_cards {
        draw_rounded_card(c, rects.card, 10.0, Color::rgba(34, 34, 38, 0.92), Color::rgba(255, 255, 255, 0.06), 1.0)?;
        let text_w = (rects.cycle.x - rects.card.x - 18.0).max(80.0);
        draw_text_nowrap(
        c,
            title,
            RectF { x: rects.card.x + 14.0, y: rects.card.y + 8.0, w: text_w, h: 18.0 },
            12.0,
            FontWeight::SemiBold,
            Color::rgba(244, 244, 250, 0.96),
            TextAlign::Leading,
        )?;
        draw_text_nowrap(
        c,
            sub,
            RectF { x: rects.card.x + 14.0, y: rects.card.y + 27.0, w: text_w, h: 15.0 },
            10.0,
            FontWeight::Normal,
            Color::rgba(155, 155, 168, 0.88),
            TextAlign::Leading,
        )?;

        let drop_fill = if view.hovered == Some(cid_cycle) { Color::rgba(56, 56, 65, 0.95) } else { Color::rgba(44, 44, 51, 0.95) };
        draw_rounded_card(c, rects.cycle, 6.0, drop_fill, Color::rgba(255, 255, 255, 0.10), 1.0)?;
        draw_text_nowrap(
        c,
            &format!("{}  ▾", sound_style_label(style)),
            RectF { x: rects.cycle.x + 8.0, y: rects.cycle.y, w: rects.cycle.w - 16.0, h: rects.cycle.h },
            10.8,
            FontWeight::Medium,
            Color::rgba(240, 240, 248, 0.95),
            TextAlign::Center,
        )?;
        draw_subtle_button(c, Some(rects.test), "▶", view.hovered == Some(cid_test))?;

        if let (Some(sr), Some(ub)) = (rects.sub_card, rects.upload_btn) {
            draw_rounded_card(c, sr, 8.0, Color::rgba(30, 30, 34, 0.88), Color::rgba(255, 255, 255, 0.05), 1.0)?;
            draw_subtle_button(c, Some(ub), "Select File", view.hovered == Some(cid_upload))?;
            let fname = custom_name.unwrap_or("No file chosen");
            draw_text_nowrap(
        c,
                fname,
                RectF { x: ub.x + ub.w + 10.0, y: sr.y, w: (sr.x + sr.w - 14.0 - (ub.x + ub.w + 10.0)).max(60.0), h: sr.h },
                10.5,
                FontWeight::Medium,
                Color::from_hex(accent, 0.96),
                TextAlign::Trailing,
            )?;
        }
    }

    // Bottom Card: Transition Countdown Chime
    draw_rounded_card(c, sl.countdown_card, 10.0, Color::rgba(34, 34, 38, 0.92), Color::rgba(255, 255, 255, 0.06), 1.0)?;
    let cd_text_w = (sl.countdown_secs.x - sl.countdown_card.x - 18.0).max(80.0);
    draw_text_nowrap(
        c,
        "Transition Countdown Chime",
        RectF { x: sl.countdown_card.x + 14.0, y: sl.countdown_card.y + 9.0, w: cd_text_w, h: 18.0 },
        11.8,
        FontWeight::SemiBold,
        Color::rgba(244, 244, 250, 0.96),
        TextAlign::Leading,
    )?;
    draw_text(
        c,
        "Audio countdown before Focus, Break & Prayer locks",
        RectF { x: sl.countdown_card.x + 14.0, y: sl.countdown_card.y + 26.0, w: cd_text_w, h: 26.0 },
        9.6,
        FontWeight::Normal,
        Color::rgba(155, 155, 168, 0.88),
        TextAlign::Leading,
    )?;

    let secs_fill = if view.hovered == Some(ControlId::BtnCycleCountdownSecs) { Color::rgba(56, 56, 65, 0.95) } else { Color::rgba(44, 44, 51, 0.95) };
    draw_rounded_card(c, sl.countdown_secs, 6.0, secs_fill, Color::rgba(255, 255, 255, 0.10), 1.0)?;
    draw_text_nowrap(
        c,
        &format!("{} Seconds  ▾", view.config.countdown_duration_secs),
        sl.countdown_secs,
        10.2,
        FontWeight::Medium,
        Color::rgba(240, 240, 248, 0.95),
        TextAlign::Center,
    )?;

    let style_fill = if view.hovered == Some(ControlId::BtnCycleCountdownStyle) { Color::rgba(56, 56, 65, 0.95) } else { Color::rgba(44, 44, 51, 0.95) };
    draw_rounded_card(c, sl.countdown_style, 6.0, style_fill, Color::rgba(255, 255, 255, 0.10), 1.0)?;
    let cd_style_label = if view.config.countdown_sound_style == "digital" { "Digital Pip  ▾" } else { "Zen Chime  ▾" };
    draw_text_nowrap(
        c,
        cd_style_label,
        sl.countdown_style,
        10.2,
        FontWeight::Medium,
        Color::rgba(240, 240, 248, 0.95),
        TextAlign::Center,
    )?;
    draw_switch_pill(c, sl.countdown_toggle, view.config.countdown_sound_enabled, accent)?;

    Ok(())
}

fn draw_settings_mobile(
    c: &mut dyn CanvasBackend,
    media_hook: &dyn Fn(SettingsMediaHook) -> Result<()>,
    body: RectF,
    layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    let w = (body.w - 10.0).max(200.0);
    let y0 = body.y - view.settings_scroll;
    let accent = view.effective_accent;

    // 1. YTMPX Live Player Card (crisp vector controls + synced badge)
    draw_rounded_card(c, RectF { x: body.x, y: y0, w, h: 150.0 }, 12.0, Color::rgba(34, 34, 40, 0.94), Color::rgba(255, 255, 255, 0.08), 1.0)?;
    media_hook(SettingsMediaHook::VinylDisc { cx: body.x + 74.0, cy: y0 + 75.0, radius: 52.0 })?;

    let ix = body.x + 148.0;
    let iw = (w - 162.0).max(140.0);
    let (conn, conn_col, conn_bg) = if let Some(ref tr) = view.track {
        if tr.art_url.starts_with("smtc://") {
            let label = if tr.source.to_lowercase().contains("spotify-web") {
                "● Spotify Web Synced"
            } else if tr.source.to_lowercase().contains("spotify") {
                "● Spotify Desktop Synced"
            } else {
                "● System Media Synced"
            };
            (label, Color::rgba(52, 211, 153, 0.98), Color::rgba(16, 185, 129, 0.12))
        } else {
            ("● Browser / YT Music Synced (:8765)", Color::rgba(52, 211, 153, 0.98), Color::rgba(16, 185, 129, 0.12))
        }
    } else if view.ytmpx_connected {
        ("● WebSocket Active (:8765)", Color::rgba(52, 211, 153, 0.98), Color::rgba(16, 185, 129, 0.12))
    } else {
        ("○ Waiting for Media (Spotify / YT Music :8765)", Color::rgba(161, 161, 170, 0.88), Color::rgba(48, 48, 56, 0.72))
    };
    let conn_pill = RectF { x: ix, y: y0 + 12.0, w: (c.measure_text(conn, 10.2, FontWeight::SemiBold) + 18.0).min(iw), h: 20.0 };
    let conn_border = Color { r: conn_col.r, g: conn_col.g, b: conn_col.b, a: 0.35 };
    draw_rounded_card(c, conn_pill, 10.0, conn_bg, conn_border, 1.0)?;
    draw_text_nowrap(c, conn, conn_pill, 10.2, FontWeight::SemiBold, conn_col, TextAlign::Center)?;

    let title = view.track.map(|t| t.title.as_str()).unwrap_or("No active track detected");
    let artist = view.track.map(|t| t.artist.as_str()).unwrap_or("Play Spotify or YouTube Music to sync vinyl & accent");
    draw_text_nowrap(c, title, RectF { x: ix, y: y0 + 40.0, w: iw, h: 22.0 }, 14.5, FontWeight::Bold, Color::rgba(248, 248, 252, 0.98), TextAlign::Leading)?;
    draw_text_nowrap(c, artist, RectF { x: ix, y: y0 + 64.0, w: iw, h: 18.0 }, 11.2, FontWeight::Normal, Color::rgba(175, 175, 186, 0.92), TextAlign::Leading)?;

    let btn_y = y0 + 102.0;
    let bs = 36.0;
    for (id, icon, is_primary) in [
        (ControlId::BtnMediaPrev, VectorIcon::SkipPrev, false),
        (
            ControlId::BtnMediaPlayPause,
            if view.playback == PlaybackState::Playing { VectorIcon::PauseBars } else { VectorIcon::PlayTri },
            true,
        ),
        (ControlId::BtnMediaNext, VectorIcon::SkipNext, false),
    ] {
        let Some(r) = find_hit(layout, id) else { continue; };
        let hov = view.hovered == Some(id);
        let fill = if is_primary {
            Color::from_hex(accent, if hov { 1.0 } else { 0.95 })
        } else if hov {
            Color::rgba(68, 68, 78, 0.96)
        } else {
            Color::rgba(48, 48, 56, 0.94)
        };
        let fg = if is_primary { Color::contrast_fg(accent) } else { Color::rgba(244, 244, 248, 0.96) };
        draw_rounded_card(c, r, bs * 0.5, fill, Color::rgba(255, 255, 255, 0.10), 1.0)?;
        draw_vector_icon(c, r, icon, fg)?;
    }
    draw_subtle_button(c, find_hit(layout, ControlId::BtnMediaToggleWindow), "Open Player", view.hovered == Some(ControlId::BtnMediaToggleWindow))?;

    // 2. Connect FocusGrow Android App (QR Code + LAN HTTP Bridge)
    let qr_card = RectF { x: body.x, y: y0 + 162.0, w, h: 198.0 };
    draw_rounded_card(c, qr_card, 12.0, Color::rgba(34, 34, 40, 0.94), Color::rgba(255, 255, 255, 0.08), 1.0)?;

    let qr_box = RectF { x: qr_card.x + 16.0, y: qr_card.y + 18.0, w: 146.0, h: 146.0 };
    draw_rounded_card(c, qr_box, 12.0, Color::rgba(255, 255, 255, 0.98), Color::rgba(255, 255, 255, 0.2), 1.0)?;
    if let Some(qr) = view.qr_matrix {
        let pad = 11.0;
        let mod_s = (qr_box.w - pad * 2.0) / qr.size as f32;
        let dark = Color::rgba(16, 18, 24, 0.98);
        for r in 0..qr.size {
            for col in 0..qr.size {
                if qr.get(r, col) {
                    c.fill_rounded_rect(Rect::new(qr_box.x + pad + col as f32 * mod_s, qr_box.y + pad + r as f32 * mod_s, mod_s + 0.15, mod_s + 0.15), 0.0, dark)?;
                }
            }
        }
    }
    draw_text_nowrap(c, "SCAN WITH PHONE", RectF { x: qr_box.x, y: qr_box.y + qr_box.h + 6.0, w: qr_box.w, h: 14.0 }, 8.8, FontWeight::Bold, Color::rgba(155, 160, 174, 0.88), TextAlign::Center)?;

    let rx = qr_card.x + 180.0;
    let rw = (w - 196.0).max(140.0);
    draw_text_nowrap(c, "Connect FocusGrow Android App", RectF { x: rx, y: qr_card.y + 16.0, w: rw, h: 20.0 }, 13.0, FontWeight::Bold, Color::rgba(246, 246, 252, 0.98), TextAlign::Leading)?;
    draw_text_nowrap(c, "Scan QR from FocusGrow Android (Settings → Scan QR)", RectF { x: rx, y: qr_card.y + 38.0, w: rw, h: 16.0 }, 10.4, FontWeight::Normal, Color::from_hex(accent, 0.96), TextAlign::Leading)?;

    let port = if view.bridge_port > 0 { view.bridge_port } else { 8766 };
    let ip_badge = format!("PC IP: {}  (Port {})", view.lan_ip, port);
    let ip_r = RectF { x: rx, y: qr_card.y + 62.0, w: (c.measure_text(&ip_badge, 10.6, FontWeight::SemiBold) + 22.0).min(rw), h: 24.0 };
    draw_rounded_card(c, ip_r, 12.0, Color::rgba(16, 185, 129, 0.12), Color::rgba(16, 185, 129, 0.38), 1.0)?;
    draw_text_nowrap(c, &ip_badge, ip_r, 10.6, FontWeight::SemiBold, Color::rgba(52, 211, 153, 0.98), TextAlign::Center)?;

    let bridge_status = if view.bridge_port > 0 {
        format!("• Mobile & Browser Bridge active  ({} site passes)\n• Limit: Up to 2 Mobile Devices simultaneously on Wi-Fi", view.active_pass_count)
    } else {
        "• HTTP Bridge initializing on LAN...".to_string()
    };
    draw_text(c, &bridge_status, RectF { x: rx, y: qr_card.y + 94.0, w: rw, h: 40.0 }, 10.2, FontWeight::Normal, Color::rgba(175, 178, 190, 0.92), TextAlign::Leading)?;

    draw_subtle_button(c, find_hit(layout, ControlId::BtnCopyMobileUrl), "Copy URL", view.hovered == Some(ControlId::BtnCopyMobileUrl))?;
    draw_segment_button(c, find_hit(layout, ControlId::BtnOpenMobileUrl), "Open Web Remote", true, view.hovered == Some(ControlId::BtnOpenMobileUrl), accent)?;
    let _ = btn_y;
    Ok(())
}

fn draw_settings_system(
    c: &mut dyn CanvasBackend,
    body: RectF,
    _layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    let w = (body.w - 10.0).max(200.0);
    let mut y = body.y - view.settings_scroll;

    // Software Update Card Row
    let (upd_title, upd_sub, upd_btn, upd_col) = match view.update_status {
        crate::updater::UpdateStatus::Idle => (
            format!("FocusGrow v{}", env!("CARGO_PKG_VERSION")),
            "Click to check for the latest releases on GitHub".to_string(),
            "Check Update",
            view.effective_accent,
        ),
        crate::updater::UpdateStatus::Checking => (
            format!("FocusGrow v{}", env!("CARGO_PKG_VERSION")),
            "Checking for updates from GitHub...".to_string(),
            "Checking...",
            "#60A5FA",
        ),
        crate::updater::UpdateStatus::UpToDate { current } => (
            format!("FocusGrow v{}", current),
            "You are using the latest version of FocusGrow".to_string(),
            "Up to Date",
            "#10B981",
        ),
        crate::updater::UpdateStatus::Available { latest, changelog, .. } => (
            format!("New Update Available: v{}", latest),
            changelog.clone(),
            "Download Update",
            "#34D399",
        ),
        crate::updater::UpdateStatus::Downloading { latest } => (
            format!("Downloading v{}...", latest),
            "Downloading installer in background, please wait...".to_string(),
            "Downloading...",
            "#60A5FA",
        ),
        crate::updater::UpdateStatus::ReadyToInstall { latest, .. } => (
            format!("Ready to Install v{}", latest),
            "Installer downloaded. Click to install and restart FocusGrow".to_string(),
            "Install & Restart",
            "#10B981",
        ),
        crate::updater::UpdateStatus::Error(err) => (
            format!("FocusGrow v{}", env!("CARGO_PKG_VERSION")),
            err.clone(),
            "Retry",
            "#F87171",
        ),
    };

    draw_setting_card_row(
        c,
        RectF { x: body.x, y, w, h: 48.0 },
        &upd_title,
        &upd_sub,
        None,
        Some(upd_btn),
        view.hovered == Some(ControlId::BtnCheckUpdate),
        upd_col,
    )?;
    y += 54.0;

    draw_setting_card_row(c, RectF { x: body.x, y, w, h: 48.0 }, "Minimize to System Tray on Close", "Keep FocusGrow running in background when closed", Some(view.config.minimize_to_tray), None, view.hovered == Some(ControlId::BtnToggleMinimizeTray), view.effective_accent)?;
    y += 54.0;
    let lang = if view.config.app_language.eq_ignore_ascii_case("id") { "Bahasa Indonesia" } else { "English" };
    draw_setting_card_row(c, RectF { x: body.x, y, w, h: 48.0 }, "App Language / Bahasa", "Select preferred interface language (click to switch)", None, Some(lang), view.hovered == Some(ControlId::BtnToggleLanguage), view.effective_accent)?;
    y += 54.0;
    draw_setting_card_row(c, RectF { x: body.x, y, w, h: 48.0 }, "Reset Today's Progress", "Clear completed focus minutes for today back to 0", None, Some("Reset"), view.hovered == Some(ControlId::BtnSysResetToday), "#FB923C")?;
    y += 54.0;
    draw_setting_card_row(c, RectF { x: body.x, y, w, h: 48.0 }, "Clear Blocked Apps List", "Remove all applications currently in the blacklist", None, Some("Clear All"), view.hovered == Some(ControlId::BtnSysClearApps), "#F87171")?;
    y += 54.0;
    draw_setting_card_row(c, RectF { x: body.x, y, w, h: 48.0 }, "Cleanup GIF Storage Cache", "Clear all cached recent GIFs from local storage", None, Some("Cleanup"), view.hovered == Some(ControlId::BtnSysClearGifs), view.effective_accent)?;
    Ok(())
}
