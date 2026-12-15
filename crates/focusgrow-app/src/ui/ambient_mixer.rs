use anyhow::Result;
use focusgrow_audio::{AMBIENT_PRESETS, AMBIENT_TRACKS};
use focusgrow_gfx::{CanvasBackend, Color, FontWeight, TextAlign};

use super::canvas_icons::{draw_icon_badge, draw_vector_pill};
use super::canvas_primitives::{
    draw_rounded_card, draw_segment_button_icon, draw_slider_track, draw_subtle_button,
    draw_switch_pill, draw_text_nowrap, to_rect,
};
use super::canvas_icons::VectorIcon;
use super::layout::{ambient_mixer_layout, find_hit};
use super::types::{ControlId, RectF, RenderView, UiLayout};

pub(super) fn draw_ambient_mixer_modal(
    c: &mut dyn CanvasBackend,
    card: RectF,
    mr: RectF,
    layout: &UiLayout,
    view: &RenderView<'_>,
) -> Result<()> {
    let accent = view.effective_accent;
    draw_rounded_card(
        c,
        card,
        layout.card_radius,
        Color::rgba(0, 0, 0, 0.58),
        Color::TRANSPARENT,
        0.0,
    )?;

    draw_rounded_card(
        c,
        mr,
        16.0,
        Color::rgba(24, 24, 28, 0.99),
        Color::rgba(255, 255, 255, 0.11),
        1.0,
    )?;

    draw_icon_badge(
        c,
        RectF { x: mr.x + 18.0, y: mr.y + 13.0, w: 30.0, h: 30.0 },
        9.0,
        VectorIcon::Headphones,
        accent,
    )?;
    draw_text_nowrap(
        c,
        "Focus Soundscape Mixer",
        RectF { x: mr.x + 56.0, y: mr.y + 12.0, w: mr.w - 106.0, h: 20.0 },
        14.5,
        FontWeight::Bold,
        Color::rgba(248, 248, 252, 0.98),
        TextAlign::Leading,
    )?;
    draw_text_nowrap(
        c,
        "Pure Procedural Native Audio • 100% Offline Synthesis",
        RectF { x: mr.x + 56.0, y: mr.y + 31.0, w: mr.w - 106.0, h: 16.0 },
        10.2,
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

    let body = layout.modal_body_rect.unwrap_or(RectF {
        x: mr.x + 18.0,
        y: mr.y + 62.0,
        w: mr.w - 36.0,
        h: mr.h - 76.0,
    });
    let ml = ambient_mixer_layout(body, view.settings_scroll);

    c.push_clip_rect(to_rect(body));

    let (master_label, master_icon) = if view.ambient_playing && !view.ambient_muted {
        ("Audio Active", VectorIcon::PauseBars)
    } else if view.ambient_muted {
        ("Muted", VectorIcon::Bell)
    } else {
        ("Start Audio", VectorIcon::PlayTri)
    };
    draw_segment_button_icon(
        c,
        Some(ml.master_toggle),
        master_label,
        Some(master_icon),
        view.ambient_playing && !view.ambient_muted,
        view.hovered == Some(ControlId::BtnAmbientMasterToggle),
        accent,
    )?;
    draw_text_nowrap(
        c,
        "Master:",
        RectF { x: ml.master_slider.x - 56.0, y: ml.master_slider.y - 1.0, w: 50.0, h: 18.0 },
        11.0,
        FontWeight::SemiBold,
        Color::rgba(205, 205, 215, 0.92),
        TextAlign::Leading,
    )?;
    draw_slider_track(
        c,
        ml.master_slider,
        view.config.ambient.master_volume as f32 / 100.0,
        accent,
    )?;
    draw_text_nowrap(
        c,
        &format!("{}%", view.config.ambient.master_volume),
        RectF {
            x: ml.master_slider.x + ml.master_slider.w + 4.0,
            y: ml.master_slider.y - 1.0,
            w: 38.0,
            h: 18.0,
        },
        10.8,
        FontWeight::Bold,
        Color::rgba(240, 240, 248, 0.95),
        TextAlign::Trailing,
    )?;
    draw_subtle_button(
        c,
        Some(ml.mute_all),
        if view.ambient_muted { "Unmute" } else { "Mute All" },
        view.hovered == Some(ControlId::BtnAmbientMuteAll),
    )?;

    draw_text_nowrap(
        c,
        "Presets:",
        RectF { x: body.x, y: ml.master_toggle.y + 38.0, w: 120.0, h: 16.0 },
        10.5,
        FontWeight::SemiBold,
        Color::rgba(175, 175, 186, 0.90),
        TextAlign::Leading,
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
            c,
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
            c,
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
        let (badge_hex, track_icon) = track_styles
            .get(i)
            .copied()
            .unwrap_or((accent, VectorIcon::Bell));
        let border = if tr.active {
            Color::from_hex(accent, 0.65)
        } else {
            Color::rgba(255, 255, 255, 0.06)
        };
        let bg = if tr.active {
            Color::rgba(40, 44, 52, 0.96)
        } else {
            Color::rgba(28, 28, 33, 0.92)
        };
        draw_rounded_card(c, cr.card, 10.0, bg, border, 1.0)?;

        let badge_r = RectF { x: cr.card.x + 10.0, y: cr.card.y + 8.0, w: 30.0, h: 30.0 };
        draw_icon_badge(c, badge_r, 8.0, track_icon, badge_hex)?;

        draw_text_nowrap(
            c,
            meta.name,
            RectF { x: cr.card.x + 48.0, y: cr.card.y + 7.0, w: cr.card.w - 102.0, h: 16.0 },
            11.2,
            FontWeight::Bold,
            Color::rgba(244, 244, 250, 0.96),
            TextAlign::Leading,
        )?;
        draw_text_nowrap(
            c,
            meta.desc,
            RectF { x: cr.card.x + 48.0, y: cr.card.y + 23.0, w: cr.card.w - 102.0, h: 14.0 },
            9.3,
            FontWeight::Normal,
            Color::rgba(161, 161, 170, 0.85),
            TextAlign::Leading,
        )?;
        draw_switch_pill(c, cr.toggle, tr.active, accent)?;
        draw_slider_track(c, cr.slider, tr.volume as f32 / 100.0, accent)?;
        draw_text_nowrap(
            c,
            &format!("{}%", tr.volume),
            RectF { x: cr.slider.x + cr.slider.w + 6.0, y: cr.slider.y - 1.0, w: 36.0, h: 16.0 },
            10.2,
            FontWeight::SemiBold,
            Color::rgba(218, 218, 228, 0.92),
            TextAlign::Trailing,
        )?;
    }

    draw_rounded_card(
        c,
        ml.auto_play_row,
        10.0,
        if view.hovered == Some(ControlId::BtnAmbientAutoPlay) {
            Color::rgba(46, 46, 54, 0.96)
        } else {
            Color::rgba(32, 32, 38, 0.92)
        },
        Color::rgba(255, 255, 255, 0.08),
        1.0,
    )?;
    draw_text_nowrap(
        c,
        "Auto-play ambient sounds when Focus Session starts",
        RectF {
            x: ml.auto_play_row.x + 12.0,
            y: ml.auto_play_row.y,
            w: ml.auto_play_row.w - 72.0,
            h: ml.auto_play_row.h,
        },
        11.0,
        FontWeight::Medium,
        Color::rgba(232, 232, 242, 0.94),
        TextAlign::Leading,
    )?;
    draw_switch_pill(c, ml.auto_play_toggle, view.config.ambient.auto_play, accent)?;

    c.pop_clip_rect();
    Ok(())
}
