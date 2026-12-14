use anyhow::Result;
use focusgrow_audio::{AMBIENT_PRESETS, AMBIENT_TRACKS};
use focusgrow_gfx::dcomp::{hex_color, rgba};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1Factory1, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING,
};

use super::icons::{draw_icon_badge, draw_vector_pill_fx, VectorIcon};
use super::layout::{ambient_mixer_layout, find_hit};
use super::primitives::{
    draw_rounded_card, draw_segment_button_icon, draw_slider_track,
    draw_subtle_button, draw_switch_pill, draw_text_nowrap,
};
use super::types::{ControlId, RectF, RenderView, UiLayout};

pub(super) fn draw_ambient_mixer_modal(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory1,
    dwrite: &IDWriteFactory,
    card: RectF,
    mr: RectF,
    layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    let accent = view.effective_accent;
    let dim_brush = unsafe { dc.CreateSolidColorBrush(&rgba(0, 0, 0, 0.58), None) }?;
    let dim_r = D2D1_ROUNDED_RECT {
        rect: card.to_d2d(),
        radiusX: layout.card_radius,
        radiusY: layout.card_radius,
    };
    unsafe {
        dc.FillRoundedRectangle(&dim_r, &dim_brush);
    }

    draw_rounded_card(dc, mr, 16.0, rgba(24, 24, 28, 0.99), rgba(255, 255, 255, 0.11), 1.0)?;

    draw_icon_badge(
        dc,
        factory,
        RectF { x: mr.x + 18.0, y: mr.y + 13.0, w: 30.0, h: 30.0 },
        9.0,
        VectorIcon::Headphones,
        accent,
    )?;
    draw_text_nowrap(
        dc,
        dwrite,
        "Focus Soundscape Mixer",
        RectF { x: mr.x + 56.0, y: mr.y + 12.0, w: mr.w - 106.0, h: 20.0 },
        14.5,
        DWRITE_FONT_WEIGHT_BOLD,
        rgba(248, 248, 252, 0.98),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    draw_text_nowrap(
        dc,
        dwrite,
        "Pure Procedural Native Audio • 100% Offline Synthesis",
        RectF { x: mr.x + 56.0, y: mr.y + 31.0, w: mr.w - 106.0, h: 16.0 },
        10.2,
        DWRITE_FONT_WEIGHT_NORMAL,
        rgba(155, 155, 166, 0.90),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    draw_vector_pill_fx(
        dc,
        factory,
        find_hit(layout, ControlId::BtnCloseModal),
        VectorIcon::Close,
        view.hovered == Some(ControlId::BtnCloseModal),
        false,
        "#EF4444",
    )?;

    let body = layout.modal_body_rect.unwrap_or(RectF {
        x: mr.x + 18.0,
        y: mr.y + 62.0,
        w: mr.w - 36.0,
        h: mr.h - 76.0,
    });
    let ml = ambient_mixer_layout(body, view.settings_scroll);

    unsafe {
        dc.PushAxisAlignedClip(&body.to_d2d(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
    }

    let (master_label, master_icon) = if view.ambient_playing && !view.ambient_muted {
        ("Audio Active", VectorIcon::PauseBars)
    } else if view.ambient_muted {
        ("Muted", VectorIcon::Bell)
    } else {
        ("Start Audio", VectorIcon::PlayTri)
    };
    draw_segment_button_icon(
        dc,
        Some(factory),
        dwrite,
        Some(ml.master_toggle),
        master_label,
        Some(master_icon),
        view.ambient_playing && !view.ambient_muted,
        view.hovered == Some(ControlId::BtnAmbientMasterToggle),
        accent,
    )?;
    draw_text_nowrap(
        dc,
        dwrite,
        "Master:",
        RectF { x: ml.master_slider.x - 56.0, y: ml.master_slider.y - 1.0, w: 50.0, h: 18.0 },
        11.0,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        rgba(205, 205, 215, 0.92),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    draw_slider_track(dc, ml.master_slider, view.config.ambient.master_volume as f32 / 100.0, accent)?;
    draw_text_nowrap(
        dc,
        dwrite,
        &format!("{}%", view.config.ambient.master_volume),
        RectF { x: ml.master_slider.x + ml.master_slider.w + 4.0, y: ml.master_slider.y - 1.0, w: 38.0, h: 18.0 },
        10.8,
        DWRITE_FONT_WEIGHT_BOLD,
        rgba(240, 240, 248, 0.95),
        DWRITE_TEXT_ALIGNMENT_TRAILING,
    )?;
    draw_subtle_button(
        dc,
        dwrite,
        Some(ml.mute_all),
        if view.ambient_muted { "Unmute" } else { "Mute All" },
        view.hovered == Some(ControlId::BtnAmbientMuteAll),
    )?;

    draw_text_nowrap(
        dc,
        dwrite,
        "Presets:",
        RectF { x: body.x, y: ml.master_toggle.y + 38.0, w: 120.0, h: 16.0 },
        10.5,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        rgba(175, 175, 186, 0.90),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    let preset_icons = [
        VectorIcon::Moon,
        VectorIcon::Flame,
        VectorIcon::CloudRain,
        VectorIcon::CloudLightning,
        VectorIcon::Keyboard,
        VectorIcon::PulseWave,
        VectorIcon::Waves,
        VectorIcon::Clock,
    ];
    for (i, preset) in AMBIENT_PRESETS.iter().enumerate() {
        let active = view.config.ambient.active_preset == preset.id;
        let p_icon = preset_icons.get(i).copied();
        draw_segment_button_icon(
            dc,
            Some(factory),
            dwrite,
            Some(ml.preset_rects[i]),
            preset.name,
            p_icon,
            active,
            view.hovered == Some(ControlId::BtnAmbientPreset(i)),
            accent,
        )?;
    }

    for slot in 0..2 {
        let preset_id = format!("custom_{}", slot + 1);
        let default_name = format!("Custom {}", slot + 1);
        let name = view
            .config
            .ambient
            .custom_presets
            .get(slot)
            .map(|p| p.name.as_str())
            .unwrap_or(&default_name);
        let active = view.config.ambient.active_preset == preset_id;
        draw_segment_button_icon(
            dc,
            Some(factory),
            dwrite,
            Some(ml.custom_rects[slot]),
            name,
            Some(VectorIcon::Headphones),
            active,
            view.hovered == Some(ControlId::BtnCustomPreset(slot)),
            accent,
        )?;
    }

    let track_styles: [(&str, VectorIcon); 11] = [
        ("#38BDF8", VectorIcon::Keyboard),
        ("#F59E0B", VectorIcon::Flame),
        ("#10B981", VectorIcon::Cricket),
        ("#60A5FA", VectorIcon::CloudRain),
        ("#818CF8", VectorIcon::CloudLightning),
        ("#22D3EE", VectorIcon::Wind),
        ("#FB923C", VectorIcon::Clock),
        ("#F472B6", VectorIcon::Person),
        ("#EC4899", VectorIcon::Person),
        ("#2DD4BF", VectorIcon::Waves),
        ("#A78BFA", VectorIcon::PulseWave),
    ];
    for (i, meta) in AMBIENT_TRACKS.iter().enumerate() {
        let cr = ml.track_cards[i];
        let tr = view.config.ambient.track(meta.id);
        let (badge_hex, track_icon) = track_styles.get(i).copied().unwrap_or((accent, VectorIcon::Bell));
        let border = if tr.active { hex_color(accent, 0.65) } else { rgba(255, 255, 255, 0.06) };
        let bg = if tr.active { rgba(40, 44, 52, 0.96) } else { rgba(28, 28, 33, 0.92) };
        draw_rounded_card(dc, cr.card, 10.0, bg, border, 1.0)?;

        let badge_r = RectF { x: cr.card.x + 10.0, y: cr.card.y + 8.0, w: 30.0, h: 30.0 };
        draw_icon_badge(dc, factory, badge_r, 8.0, track_icon, badge_hex)?;

        draw_text_nowrap(
            dc,
            dwrite,
            meta.name,
            RectF { x: cr.card.x + 48.0, y: cr.card.y + 7.0, w: cr.card.w - 102.0, h: 16.0 },
            11.2,
            DWRITE_FONT_WEIGHT_BOLD,
            rgba(244, 244, 250, 0.96),
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        draw_text_nowrap(
            dc,
            dwrite,
            meta.desc,
            RectF { x: cr.card.x + 48.0, y: cr.card.y + 23.0, w: cr.card.w - 102.0, h: 14.0 },
            9.3,
            DWRITE_FONT_WEIGHT_NORMAL,
            rgba(161, 161, 170, 0.85),
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        draw_switch_pill(dc, cr.toggle, tr.active, accent)?;
        draw_slider_track(dc, cr.slider, tr.volume as f32 / 100.0, accent)?;
        draw_text_nowrap(
            dc,
            dwrite,
            &format!("{}%", tr.volume),
            RectF { x: cr.slider.x + cr.slider.w + 6.0, y: cr.slider.y - 1.0, w: 36.0, h: 16.0 },
            10.2,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            rgba(218, 218, 228, 0.92),
            DWRITE_TEXT_ALIGNMENT_TRAILING,
        )?;
    }

    draw_rounded_card(
        dc,
        ml.auto_play_row,
        10.0,
        if view.hovered == Some(ControlId::BtnAmbientAutoPlay) { rgba(46, 46, 54, 0.96) } else { rgba(32, 32, 38, 0.92) },
        rgba(255, 255, 255, 0.08),
        1.0,
    )?;
    draw_text_nowrap(
        dc,
        dwrite,
        "Auto-play ambient sounds when Focus Session starts",
        RectF { x: ml.auto_play_row.x + 12.0, y: ml.auto_play_row.y, w: ml.auto_play_row.w - 72.0, h: ml.auto_play_row.h },
        11.0,
        DWRITE_FONT_WEIGHT_MEDIUM,
        rgba(232, 232, 242, 0.94),
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    draw_switch_pill(dc, ml.auto_play_toggle, view.config.ambient.auto_play, accent)?;

    unsafe {
        dc.PopAxisAlignedClip();
    }

    if layout.settings_max_scroll > 0.0 {
        let track = RectF { x: body.x + body.w - 4.0, y: body.y + 2.0, w: 4.0, h: (body.h - 4.0).max(20.0) };
        let thumb_h = (track.h * (body.h / (body.h + layout.settings_max_scroll))).clamp(28.0, track.h);
        let ratio = (view.settings_scroll / layout.settings_max_scroll).clamp(0.0, 1.0);
        let thumb_y = track.y + (track.h - thumb_h) * ratio;
        draw_rounded_card(dc, track, 2.0, rgba(255, 255, 255, 0.06), rgba(0, 0, 0, 0.0), 0.0)?;
        draw_rounded_card(dc, RectF { x: track.x, y: thumb_y, w: track.w, h: thumb_h }, 2.0, rgba(160, 160, 175, 0.45), rgba(0, 0, 0, 0.0), 0.0)?;
    }

    Ok(())
}
