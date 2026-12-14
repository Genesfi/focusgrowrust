use focusgrow_audio::{AMBIENT_PRESETS, AMBIENT_TRACKS};
use focusgrow_core::{AmbientMode, AppConfig, PipStyle, SessionPhase};

use super::types::{
    ControlId, GuardTab, HitRect, LayoutQuery, RectF, SettingsTab, StatsPeriod, UiLayout,
    ACCENT_PRESETS, COMMON_SITE_PRESETS, TIMER_THEMES,
};

pub fn compute_layout(q: &LayoutQuery<'_>) -> UiLayout {
    if q.config.pip_mode {
        if q.config.pip_style == PipStyle::Capsule {
            compute_pip_capsule_layout(q.w, q.h, q.config, q.has_track, q.phase)
        } else {
            compute_pip_layout(q.w, q.h, q.config, q.show_pip_drawer, q.has_track, q.phase)
        }
    } else {
        compute_dashboard_layout(q)
    }
}

fn compute_pip_capsule_layout(
    w: f32,
    _h: f32,
    _config: &AppConfig,
    has_track: bool,
    _phase: SessionPhase,
) -> UiLayout {
    let mut hits = Vec::new();
    let pad = 2.0f32;
    let capsule_h = 38.0;
    let capsule_w = (w - pad * 2.0).max(120.0);
    let capsule_x = pad;
    let capsule_y = pad;
    let capsule_rect = RectF {
        x: capsule_x,
        y: capsule_y,
        w: capsule_w,
        h: capsule_h,
    };

    let is_compact = capsule_w < 235.0;
    let btn_s = if is_compact { 16.0 } else { 18.0 };
    let btn_gap = if is_compact { 2.0 } else { 3.0 };
    let btn_margin = if is_compact { 5.0 } else { 8.0 };
    let btn_y = capsule_rect.y + (capsule_h - btn_s) * 0.5;

    let close_x = capsule_rect.x + capsule_rect.w - btn_margin - btn_s;
    let pop_x = close_x - btn_gap - btn_s;
    let style_x = pop_x - btn_gap - btn_s;
    let pp_x = style_x - btn_gap - btn_s;

    // Draggable area: the entire capsule body from left up to the action buttons
    let drag_w = (pp_x - 3.0 - capsule_rect.x).max(20.0);
    hits.push(HitRect {
        id: ControlId::DragBar,
        rect: RectF {
            x: capsule_rect.x,
            y: capsule_rect.y,
            w: drag_w,
            h: capsule_h,
        },
    });

    // Stealth Mode toggle on timer digits in PiP capsule
    let gif_s = if is_compact { 26.0 } else { 30.0 };
    let timer_x = capsule_rect.x + 3.5 + gif_s + 4.0;
    let timer_w = if is_compact { 40.0 } else { 48.0 };
    hits.push(HitRect {
        id: ControlId::BtnToggleStealthTimer,
        rect: RectF {
            x: timer_x,
            y: capsule_rect.y + 4.0,
            w: timer_w,
            h: capsule_h - 8.0,
        },
    });

    // 4 Action buttons on the right of the capsule
    hits.push(HitRect {
        id: ControlId::BtnClose,
        rect: RectF { x: close_x, y: btn_y, w: btn_s, h: btn_s },
    });
    hits.push(HitRect {
        id: ControlId::BtnTogglePip,
        rect: RectF { x: pop_x, y: btn_y, w: btn_s, h: btn_s },
    });
    hits.push(HitRect {
        id: ControlId::BtnTogglePipStyle,
        rect: RectF { x: style_x, y: btn_y, w: btn_s, h: btn_s },
    });
    hits.push(HitRect {
        id: ControlId::BtnPlayPause,
        rect: RectF { x: pp_x, y: btn_y, w: btn_s, h: btn_s },
    });

    // Floating Glass Under-Bar for Music Controls (only visible when an active track is detected)
    if has_track {
        let under_h = 24.0;
        let under_y = capsule_rect.y + capsule_h + 3.0;
        let under_w = if is_compact {
            124.0f32.min(capsule_w - 6.0).max(60.0)
        } else {
            136.0f32.min(capsule_w - 12.0).max(60.0)
        };
        let under_x = capsule_rect.x + (capsule_w - under_w) * 0.5;
        let btn_under_y = under_y + (under_h - 20.0) * 0.5;
        let slot_w = under_w / 4.0;

        let b_prev_w = if is_compact { 24.0 } else { 26.0 };
        let b_pp_w = if is_compact { 28.0 } else { 32.0 };
        let b_next_w = if is_compact { 24.0 } else { 26.0 };
        let b_win_w = if is_compact { 24.0 } else { 28.0 };

        hits.push(HitRect {
            id: ControlId::BtnMediaPrev,
            rect: RectF { x: under_x + (slot_w - b_prev_w) * 0.5, y: btn_under_y, w: b_prev_w, h: 20.0 },
        });
        hits.push(HitRect {
            id: ControlId::BtnMediaPlayPause,
            rect: RectF { x: under_x + slot_w + (slot_w - b_pp_w) * 0.5, y: btn_under_y, w: b_pp_w, h: 20.0 },
        });
        hits.push(HitRect {
            id: ControlId::BtnMediaNext,
            rect: RectF { x: under_x + slot_w * 2.0 + (slot_w - b_next_w) * 0.5, y: btn_under_y, w: b_next_w, h: 20.0 },
        });
        hits.push(HitRect {
            id: ControlId::BtnMediaToggleWindow,
            rect: RectF { x: under_x + slot_w * 3.0 + (slot_w - b_win_w) * 0.5, y: btn_under_y, w: b_win_w, h: 20.0 },
        });
    }

    UiLayout {
        card_rect: capsule_rect,
        card_radius: capsule_h * 0.5,
        drag_rect: capsule_rect,
        gauge_cx: capsule_rect.x + 19.0,
        gauge_cy: capsule_rect.y + 19.0,
        gauge_radius: 15.0,
        left_card_rect: Some(capsule_rect),
        guard_list_rect: None,
        modal_rect: None,
        modal_body_rect: None,
        settings_max_scroll: 0.0,
        opacity_slider_rect: None,
        hit_rects: hits,
    }
}

fn compute_pip_layout(
    w: f32,
    h: f32,
    _config: &AppConfig,
    _show_pip_drawer: bool,
    has_track: bool,
    phase: SessionPhase,
) -> UiLayout {
    let mut hits = Vec::new();
    let pad = 2.0f32;
    let card_rect = RectF {
        x: pad,
        y: pad,
        w: (w - pad * 2.0).max(146.0),
        h: (h - pad * 2.0).max(206.0),
    };

    // Match WebView2 compact PiP header: title + 3 tiny icons (Style, Pop-out & Close)
    let header_h = 26.0;
    let is_compact_w = card_rect.w < 175.0;
    let btn_s = if is_compact_w { 16.0 } else { 18.0 };
    let btn_gap = if is_compact_w { 3.0 } else { 4.0 };
    let right_pad = if is_compact_w { 6.0 } else { 8.0 };
    let btn_y = card_rect.y + if is_compact_w { 5.5 } else { 5.0 };
    let close_x = card_rect.x + card_rect.w - right_pad - btn_s;
    let pip_x = close_x - btn_gap - btn_s;
    let style_x = pip_x - btn_gap - btn_s;

    let drag_rect = RectF {
        x: card_rect.x,
        y: card_rect.y,
        w: (style_x - card_rect.x - 4.0).max(40.0),
        h: header_h,
    };
    hits.push(HitRect {
        id: ControlId::DragBar,
        rect: drag_rect,
    });
    hits.push(HitRect {
        id: ControlId::BtnTogglePipStyle,
        rect: RectF { x: style_x, y: btn_y, w: btn_s, h: btn_s },
    });
    hits.push(HitRect {
        id: ControlId::BtnTogglePip,
        rect: RectF { x: pip_x, y: btn_y, w: btn_s, h: btn_s },
    });
    hits.push(HitRect {
        id: ControlId::BtnClose,
        rect: RectF { x: close_x, y: btn_y, w: btn_s, h: btn_s },
    });

    let ticker_h = if has_track { 28.0 } else { 0.0 };
    let bottom_pad = 8.0;
    let ticker_y = card_rect.y + card_rect.h - bottom_pad - ticker_h;

    let controls_h = (card_rect.w * 0.165).clamp(28.0, 38.0);
    let remaining_text_h = 15.0;
    let controls_y = if has_track {
        ticker_y - remaining_text_h - 6.0 - controls_h
    } else {
        card_rect.y + card_rect.h - 14.0 - controls_h - remaining_text_h
    };

    let gauge_top = card_rect.y + header_h + 2.0;
    let gauge_bottom = (controls_y - 6.0).max(gauge_top + 76.0);
    let avail_h = gauge_bottom - gauge_top;
    let avail_w = card_rect.w - 22.0;
    let gauge_radius = (avail_h.min(avail_w) * 0.44).clamp(36.0, 82.0);
    let gauge_cx = card_rect.x + card_rect.w * 0.5;
    let gauge_cy = gauge_top + avail_h * 0.5;
    let stealth_r = (gauge_radius * 0.78).max(26.0);
    hits.push(HitRect {
        id: ControlId::BtnToggleStealthTimer,
        rect: RectF {
            x: gauge_cx - stealth_r,
            y: gauge_cy - stealth_r,
            w: stealth_r * 2.0,
            h: stealth_r * 2.0,
        },
    });

    let show_secondary = phase != SessionPhase::Idle;
    if show_secondary {
        let gap = (card_rect.w * 0.045).clamp(7.0, 12.0);
        let total_bw = controls_h * 2.0 + gap;
        let start_bx = gauge_cx - total_bw * 0.5;
        hits.push(HitRect {
            id: ControlId::BtnPlayPause,
            rect: RectF { x: start_bx, y: controls_y, w: controls_h, h: controls_h },
        });
        hits.push(HitRect {
            id: ControlId::BtnReset,
            rect: RectF { x: start_bx + controls_h + gap, y: controls_y, w: controls_h, h: controls_h },
        });
        hits.push(HitRect {
            id: ControlId::BtnCycleTimerSubtitle,
            rect: RectF { x: card_rect.x + 8.0, y: controls_y + controls_h + 2.0, w: card_rect.w - 16.0, h: 16.0 },
        });
    } else {
        hits.push(HitRect {
            id: ControlId::BtnPlayPause,
            rect: RectF {
                x: gauge_cx - controls_h * 0.5,
                y: controls_y,
                w: controls_h,
                h: controls_h,
            },
        });
    }

    if has_track {
        let pill_r = RectF {
            x: card_rect.x + 8.0,
            y: ticker_y,
            w: (card_rect.w - 16.0).max(110.0),
            h: ticker_h,
        };
        push_ticker_hits(pill_r, &mut hits);
    }

    UiLayout {
        card_rect,
        card_radius: 12.0,
        drag_rect,
        gauge_cx,
        gauge_cy,
        gauge_radius,
        left_card_rect: Some(card_rect),
        guard_list_rect: None,
        modal_rect: None,
        modal_body_rect: None,
        settings_max_scroll: 0.0,
        opacity_slider_rect: None,
        hit_rects: hits,
    }
}

fn compute_dashboard_layout(q: &LayoutQuery<'_>) -> UiLayout {
    let mut hits = Vec::new();
    let pad = 2.0f32;
    let card_rect = RectF {
        x: pad,
        y: pad,
        w: (q.w - pad * 2.0).max(600.0),
        h: (q.h - pad * 2.0).max(460.0),
    };

    // Custom titlebar
    let title_h = 36.0;
    let cap_w = 32.0;
    let cap_h = 26.0;
    let cap_y = card_rect.y + 5.0;
    let close_x = card_rect.x + card_rect.w - 10.0 - cap_w;
    let max_x = close_x - 4.0 - cap_w;
    let min_x = max_x - 4.0 - cap_w;
    let drag_rect = RectF {
        x: card_rect.x,
        y: card_rect.y,
        w: (min_x - card_rect.x - 6.0).max(120.0),
        h: title_h,
    };
    hits.push(HitRect { id: ControlId::DragBar, rect: drag_rect });
    hits.push(HitRect {
        id: ControlId::BtnMinimize,
        rect: RectF { x: min_x, y: cap_y, w: cap_w, h: cap_h },
    });
    hits.push(HitRect {
        id: ControlId::BtnMaximizeRestore,
        rect: RectF { x: max_x, y: cap_y, w: cap_w, h: cap_h },
    });
    hits.push(HitRect {
        id: ControlId::BtnClose,
        rect: RectF { x: close_x, y: cap_y, w: cap_w, h: cap_h },
    });

    // Two columns below titlebar (matching main_dashboard.png)
    let outer_pad = 16.0;
    let col_gap = 14.0;
    let body_x = card_rect.x + outer_pad;
    let body_y = card_rect.y + title_h + 6.0;
    let body_w = card_rect.w - outer_pad * 2.0;
    let body_h = card_rect.h - title_h - outer_pad - 6.0;

    let left_w = (body_w * 0.37).clamp(295.0, 360.0);
    let left_card = RectF { x: body_x, y: body_y, w: left_w, h: body_h };
    let right_x = left_card.x + left_card.w + col_gap;
    let right_w = (body_w - left_w - col_gap).max(320.0);

    // Left card header PiP expand icon
    hits.push(HitRect {
        id: ControlId::BtnTogglePip,
        rect: RectF { x: left_card.x + left_card.w - 40.0, y: left_card.y + 13.0, w: 26.0, h: 26.0 },
    });

    let lx = left_card.x + 16.0;
    let lw = left_card.w - 32.0;
    let mut gauge_cx = left_card.x + left_card.w * 0.5;
    let mut gauge_cy = left_card.y + left_card.h * 0.48;
    let mut gauge_radius = 86.0f32;

    if q.phase == SessionPhase::Idle {
        // Segmented toggle: Productive Focus | Posture Guard
        let mode_y = left_card.y + 48.0;
        let half = (lw - 4.0) * 0.5;
        hits.push(HitRect {
            id: ControlId::BtnModeFocus,
            rect: RectF { x: lx + 2.0, y: mode_y + 2.0, w: half, h: 30.0 },
        });
        hits.push(HitRect {
            id: ControlId::BtnModeHealth,
            rect: RectF { x: lx + half + 2.0, y: mode_y + 2.0, w: half, h: 30.0 },
        });

        // Subtitle takes ~42px, optional YT Music ticker adds 36px above step box
        let ticker_reserve = if q.has_track { 36.0 } else { 0.0 };
        if q.has_track {
            let pill_r = RectF {
                x: lx,
                y: mode_y + 84.0,
                w: lw,
                h: 28.0,
            };
            push_ticker_hits(pill_r, &mut hits);
        }

        // Big stepper box below explanatory text (and optional YT Music ticker)
        let step_box_y = mode_y + 84.0 + ticker_reserve;
        let step_box_h: f32 = if q.has_track && left_card.h < 515.0 { 78.0 } else { 88.0 };
        let input_h = (step_box_h - 22.0).max(52.0);
        hits.push(HitRect {
            id: ControlId::InputTotalMins,
            rect: RectF {
                x: lx + 14.0,
                y: step_box_y + (step_box_h - input_h) * 0.5,
                w: 98.0,
                h: input_h,
            },
        });
        let arrow_x = lx + lw - 48.0;
        let arrow_h: f32 = ((step_box_h - 24.0) * 0.5).max(26.0);
        hits.push(HitRect {
            id: ControlId::BtnTotalUp,
            rect: RectF { x: arrow_x, y: step_box_y + 10.0, w: 36.0, h: arrow_h },
        });
        hits.push(HitRect {
            id: ControlId::BtnTotalDown,
            rect: RectF { x: arrow_x, y: step_box_y + 14.0 + arrow_h, w: 36.0, h: arrow_h },
        });

        // Focus period length & Break duration rows
        let row1_y = step_box_y + step_box_h + 10.0;
        let plus_x = lx + lw - 40.0;
        let minus_x = plus_x - 104.0;
        hits.push(HitRect {
            id: ControlId::BtnChunkDown,
            rect: RectF { x: minus_x, y: row1_y + 5.0, w: 26.0, h: 26.0 },
        });
        hits.push(HitRect {
            id: ControlId::InputPeriodMins,
            rect: RectF { x: minus_x + 30.0, y: row1_y + 4.0, w: 36.0, h: 28.0 },
        });
        hits.push(HitRect {
            id: ControlId::BtnChunkUp,
            rect: RectF { x: plus_x, y: row1_y + 5.0, w: 26.0, h: 26.0 },
        });

        let row2_y = row1_y + 40.0;
        hits.push(HitRect {
            id: ControlId::BtnBreakDown,
            rect: RectF { x: minus_x, y: row2_y + 5.0, w: 26.0, h: 26.0 },
        });
        hits.push(HitRect {
            id: ControlId::InputBreakMins,
            rect: RectF { x: minus_x + 30.0, y: row2_y + 4.0, w: 36.0, h: 28.0 },
        });
        hits.push(HitRect {
            id: ControlId::BtnBreakUp,
            rect: RectF { x: plus_x, y: row2_y + 5.0, w: 26.0, h: 26.0 },
        });

        let cta_y = left_card.y + left_card.h - 56.0;
        let skip_y = cta_y - 34.0;
        hits.push(HitRect {
            id: ControlId::BtnToggleSkipBreaks,
            rect: RectF { x: lx + lw * 0.28, y: skip_y, w: lw * 0.44, h: 24.0 },
        });
        hits.push(HitRect {
            id: ControlId::BtnPlayPause,
            rect: RectF { x: lx, y: cta_y, w: lw, h: 42.0 },
        });
    } else {
        let has_ticker = q.has_track;
        let ticker_reserve = if has_ticker { 42.0 } else { 0.0 };
        gauge_cx = left_card.x + left_card.w * 0.5;
        gauge_cy = left_card.y + (left_card.h - ticker_reserve) * 0.43;
        gauge_radius = (lw * 0.35).clamp(68.0, 94.0);
        let stealth_r = (gauge_radius * 0.78).max(40.0);
        hits.push(HitRect {
            id: ControlId::BtnToggleStealthTimer,
            rect: RectF {
                x: gauge_cx - stealth_r,
                y: gauge_cy - stealth_r,
                w: stealth_r * 2.0,
                h: stealth_r * 2.0,
            },
        });

        let btn_y = left_card.y + left_card.h - 102.0 - ticker_reserve;
        let btn_s = 48.0;
        let gap = 18.0;
        let row_w = btn_s * 2.0 + gap;
        let bx = gauge_cx - row_w * 0.5;
        hits.push(HitRect {
            id: ControlId::BtnPlayPause,
            rect: RectF { x: bx, y: btn_y, w: btn_s, h: btn_s },
        });
        hits.push(HitRect {
            id: ControlId::BtnReset,
            rect: RectF { x: bx + btn_s + gap, y: btn_y, w: btn_s, h: btn_s },
        });
        hits.push(HitRect {
            id: ControlId::BtnCycleTimerSubtitle,
            rect: RectF { x: left_card.x + 16.0, y: btn_y + btn_s + 8.0, w: lw, h: 22.0 },
        });
        if has_ticker {
            let pill_r = RectF {
                x: left_card.x + 12.0,
                y: left_card.y + left_card.h - 40.0,
                w: (left_card.w - 24.0).max(140.0),
                h: 28.0,
            };
            push_ticker_hits(pill_r, &mut hits);
        }
    }

    // Right top card (Daily progress + Posture Habit bar)
    let top_h = 228.0;
    let top_card = RectF { x: right_x, y: body_y, w: right_w, h: top_h };
    let icon_y = top_card.y + 13.0;
    let icon_s = 22.0;
    let icon_gap = 4.0;
    let ic6 = top_card.x + top_card.w - 14.0 - icon_s;
    let ic5 = ic6 - icon_gap - icon_s;
    let ic4 = ic5 - icon_gap - icon_s;
    let ic3 = ic4 - icon_gap - icon_s;
    let ic2 = ic3 - icon_gap - icon_s;
    let ic1 = ic2 - icon_gap - icon_s;
    let col_w = (top_card.w - 32.0) / 3.0;
    let goal_col_x = top_card.x + 16.0 + col_w;
    hits.push(HitRect {
        id: ControlId::BtnEditGoal,
        rect: RectF { x: goal_col_x + (col_w - 104.0) * 0.5, y: top_card.y + 34.0, w: 104.0, h: 104.0 },
    });
    hits.push(HitRect {
        id: ControlId::BtnToggleCompletedFormat,
        rect: RectF {
            x: top_card.x + top_card.w * 0.25,
            y: top_card.y + 143.0,
            w: top_card.w * 0.50,
            h: 22.0,
        },
    });
    hits.push(HitRect {
        id: ControlId::BtnTopToolbarSound,
        rect: RectF { x: ic1, y: icon_y, w: icon_s, h: icon_s },
    });
    hits.push(HitRect {
        id: ControlId::BtnTopToolbarMusic,
        rect: RectF { x: ic2, y: icon_y, w: icon_s, h: icon_s },
    });
    hits.push(HitRect {
        id: ControlId::BtnTopToolbarPip,
        rect: RectF { x: ic3, y: icon_y, w: icon_s, h: icon_s },
    });
    hits.push(HitRect {
        id: ControlId::BtnTopToolbarAppearance,
        rect: RectF { x: ic4, y: icon_y, w: icon_s, h: icon_s },
    });
    hits.push(HitRect {
        id: ControlId::BtnOpenStats,
        rect: RectF { x: ic5, y: icon_y, w: icon_s, h: icon_s },
    });
    hits.push(HitRect {
        id: ControlId::BtnEditGoal,
        rect: RectF { x: ic6, y: icon_y, w: icon_s, h: icon_s },
    });

    // Right bottom card (Distraction Guard: Blocked Apps | Restricted Sites | Prayer Times)
    let bot_y = top_card.y + top_card.h + col_gap;
    let bot_card = RectF {
        x: right_x,
        y: bot_y,
        w: right_w,
        h: (body_y + body_h - bot_y).max(210.0),
    };

    let tab_y = bot_card.y + 14.0;
    let tab_x0 = bot_card.x + 16.0;
    let refresh_s = 26.0;
    let refresh_x = bot_card.x + bot_card.w - 16.0 - refresh_s;
    hits.push(HitRect {
        id: ControlId::BtnGuardRefreshApps,
        rect: RectF { x: refresh_x, y: tab_y + 1.0, w: refresh_s, h: refresh_s },
    });

    let tabs_avail = (refresh_x - 110.0 - tab_x0).max(240.0);
    let tab_gap = 6.0;
    let tab_w = ((tabs_avail - tab_gap * 2.0) / 3.0).clamp(78.0, 126.0);
    hits.push(HitRect {
        id: ControlId::BtnGuardTabApps,
        rect: RectF { x: tab_x0, y: tab_y, w: tab_w, h: 28.0 },
    });
    hits.push(HitRect {
        id: ControlId::BtnGuardTabSites,
        rect: RectF { x: tab_x0 + tab_w + tab_gap, y: tab_y, w: tab_w, h: 28.0 },
    });
    hits.push(HitRect {
        id: ControlId::BtnGuardTabPrayer,
        rect: RectF { x: tab_x0 + (tab_w + tab_gap) * 2.0, y: tab_y, w: tab_w, h: 28.0 },
    });

    let content_rect = RectF {
        x: bot_card.x + 16.0,
        y: tab_y + 38.0,
        w: bot_card.w - 32.0,
        h: (bot_card.y + bot_card.h - (tab_y + 38.0) - 12.0).max(120.0),
    };

    let mut guard_list_rect = None;
    match q.guard_tab {
        GuardTab::BlockedApps => {
            guard_list_rect = push_blocked_apps_hits(content_rect, q.visible_app_rows, &mut hits);
        }
        GuardTab::RestrictedSites => {
            push_restricted_sites_hits(content_rect, q.site_rows, q.site_scroll, &mut hits);
        }
        GuardTab::PrayerTimes => {
            push_prayer_tab_hits(content_rect, &mut hits);
        }
    }

    // Optional centered Settings & Preferences Modal (6-tab scrollable Fluent modal)
    let mut modal_rect = None;
    let mut modal_body_rect = None;
    let mut settings_max_scroll = 0.0f32;
    let mut opacity_slider_rect = None;
    if let Some(tab) = q.settings_tab {
        hits.push(HitRect {
            id: ControlId::ModalBackdrop,
            rect: card_rect,
        });
        let mw = (card_rect.w - 60.0).clamp(540.0, 640.0);
        let mh = (card_rect.h - 40.0).clamp(420.0, 560.0);
        let mr = RectF {
            x: card_rect.x + (card_rect.w - mw) * 0.5,
            y: card_rect.y + (card_rect.h - mh) * 0.5,
            w: mw,
            h: mh,
        };
        modal_rect = Some(mr);
        hits.push(HitRect { id: ControlId::ModalSurface, rect: mr });

        hits.push(HitRect {
            id: ControlId::BtnCloseModal,
            rect: RectF { x: mr.x + mr.w - 38.0, y: mr.y + 14.0, w: 26.0, h: 26.0 },
        });
        let tab_bar = RectF { x: mr.x + 18.0, y: mr.y + 58.0, w: mr.w - 36.0, h: 32.0 };
        let tabs = [
            SettingsTab::Appearance,
            SettingsTab::Session,
            SettingsTab::PipMode,
            SettingsTab::Sound,
            SettingsTab::MobileSync,
            SettingsTab::System,
        ];
        let tab_w = (tab_bar.w - 8.0) / tabs.len() as f32;
        for (i, t) in tabs.into_iter().enumerate() {
            hits.push(HitRect {
                id: ControlId::BtnSettingsTab(t),
                rect: RectF {
                    x: tab_bar.x + 4.0 + tab_w * i as f32,
                    y: tab_bar.y + 3.0,
                    w: tab_w,
                    h: 26.0,
                },
            });
        }

        let mc = RectF {
            x: mr.x + 18.0,
            y: tab_bar.y + tab_bar.h + 10.0,
            w: mr.w - 36.0,
            h: (mr.y + mr.h - (tab_bar.y + tab_bar.h + 10.0) - 14.0).max(160.0),
        };
        modal_body_rect = Some(mc);
        let (sl, max_s) = push_settings_tab_hits(mc, q.config, tab, q.settings_scroll, &mut hits);
        opacity_slider_rect = sl;
        settings_max_scroll = max_s;
    } else if q.show_ambient_mixer {
        hits.push(HitRect {
            id: ControlId::ModalBackdrop,
            rect: card_rect,
        });
        let mw = (card_rect.w - 80.0).clamp(510.0, 580.0);
        let mh = (card_rect.h - 40.0).clamp(430.0, 560.0);
        let mr = RectF {
            x: card_rect.x + (card_rect.w - mw) * 0.5,
            y: card_rect.y + (card_rect.h - mh) * 0.5,
            w: mw,
            h: mh,
        };
        modal_rect = Some(mr);
        hits.push(HitRect { id: ControlId::ModalSurface, rect: mr });
        hits.push(HitRect {
            id: ControlId::BtnCloseModal,
            rect: RectF { x: mr.x + mr.w - 38.0, y: mr.y + 14.0, w: 26.0, h: 26.0 },
        });
        let mc = RectF {
            x: mr.x + 18.0,
            y: mr.y + 62.0,
            w: mr.w - 36.0,
            h: (mr.y + mr.h - (mr.y + 62.0) - 14.0).max(160.0),
        };
        modal_body_rect = Some(mc);
        settings_max_scroll = push_ambient_mixer_hits(mc, q.settings_scroll, &mut hits);
    } else if q.show_goal_modal {
        hits.push(HitRect {
            id: ControlId::ModalBackdrop,
            rect: card_rect,
        });
        let mw = (card_rect.w - 120.0).clamp(420.0, 480.0);
        let mh = 340.0;
        let mr = RectF {
            x: card_rect.x + (card_rect.w - mw) * 0.5,
            y: card_rect.y + (card_rect.h - mh) * 0.5,
            w: mw,
            h: mh,
        };
        modal_rect = Some(mr);
        hits.push(HitRect { id: ControlId::ModalSurface, rect: mr });
        hits.push(HitRect {
            id: ControlId::BtnCloseModal,
            rect: RectF { x: mr.x + mr.w - 38.0, y: mr.y + 14.0, w: 26.0, h: 26.0 },
        });
        let hour_choices: [u32; 7] = [1, 2, 3, 4, 5, 6, 8];
        let chip_gap = 8.0;
        let chip_w = (mr.w - 40.0 - chip_gap * 6.0) / 7.0;
        for (i, h_val) in hour_choices.into_iter().enumerate() {
            hits.push(HitRect {
                id: ControlId::BtnGoalHours(h_val),
                rect: RectF {
                    x: mr.x + 20.0 + (chip_w + chip_gap) * i as f32,
                    y: mr.y + 114.0,
                    w: chip_w,
                    h: 34.0,
                },
            });
        }
        let stand_choices: [u32; 5] = [2, 3, 4, 6, 8];
        let sg = 8.0;
        let sw = (mr.w - 40.0 - sg * 4.0) / 5.0;
        for (i, b_val) in stand_choices.into_iter().enumerate() {
            hits.push(HitRect {
                id: ControlId::BtnHealthGoalBreaks(b_val),
                rect: RectF {
                    x: mr.x + 20.0 + (sw + sg) * i as f32,
                    y: mr.y + 216.0,
                    w: sw,
                    h: 34.0,
                },
            });
        }
        hits.push(HitRect {
            id: ControlId::BtnCloseModal,
            rect: RectF { x: mr.x + 20.0, y: mr.y + mr.h - 52.0, w: mr.w - 40.0, h: 34.0 },
        });
    } else if q.show_share_modal {
        hits.push(HitRect {
            id: ControlId::ModalBackdrop,
            rect: card_rect,
        });
        let mw = (card_rect.w - 40.0).clamp(520.0, 620.0);
        let mh = (card_rect.h - 32.0).clamp(430.0, 500.0);
        let mr = RectF {
            x: card_rect.x + (card_rect.w - mw) * 0.5,
            y: card_rect.y + (card_rect.h - mh) * 0.5,
            w: mw,
            h: mh,
        };
        modal_rect = Some(mr);
        hits.push(HitRect { id: ControlId::ModalSurface, rect: mr });
        hits.push(HitRect {
            id: ControlId::BtnCloseModal,
            rect: RectF { x: mr.x + mr.w - 38.0, y: mr.y + 14.0, w: 26.0, h: 26.0 },
        });
        hits.push(HitRect {
            id: ControlId::BtnShareDayToday,
            rect: RectF { x: mr.x + mr.w - 196.0, y: mr.y + 14.0, w: 68.0, h: 26.0 },
        });
        hits.push(HitRect {
            id: ControlId::BtnShareDayYesterday,
            rect: RectF { x: mr.x + mr.w - 124.0, y: mr.y + 14.0, w: 80.0, h: 26.0 },
        });
        let btn_y = mr.y + mr.h - 46.0;
        let gap = 10.0;
        let bw = (mr.w - 36.0 - gap * 2.0) / 3.0;
        hits.push(HitRect {
            id: ControlId::BtnShareCopyText,
            rect: RectF { x: mr.x + 18.0, y: btn_y, w: bw, h: 32.0 },
        });
        hits.push(HitRect {
            id: ControlId::BtnShareCopyImage,
            rect: RectF { x: mr.x + 18.0 + bw + gap, y: btn_y, w: bw, h: 32.0 },
        });
        hits.push(HitRect {
            id: ControlId::BtnShareSavePng,
            rect: RectF { x: mr.x + 18.0 + (bw + gap) * 2.0, y: btn_y, w: bw, h: 32.0 },
        });
    } else if q.show_stats_modal {
        hits.push(HitRect {
            id: ControlId::ModalBackdrop,
            rect: card_rect,
        });
        let mw = (card_rect.w - 30.0).clamp(660.0, 880.0);
        let mh = (card_rect.h - 26.0).clamp(480.0, 650.0);
        let mr = RectF {
            x: card_rect.x + (card_rect.w - mw) * 0.5,
            y: card_rect.y + (card_rect.h - mh) * 0.5,
            w: mw,
            h: mh,
        };
        modal_rect = Some(mr);
        hits.push(HitRect { id: ControlId::ModalSurface, rect: mr });
        hits.push(HitRect {
            id: ControlId::BtnCloseModal,
            rect: RectF { x: mr.x + mr.w - 38.0, y: mr.y + 14.0, w: 26.0, h: 26.0 },
        });
        hits.push(HitRect {
            id: ControlId::BtnOpenShareCard,
            rect: RectF { x: mr.x + mr.w - 148.0, y: mr.y + 14.0, w: 102.0, h: 26.0 },
        });
        let periods = [
            StatsPeriod::Today,
            StatsPeriod::Yesterday,
            StatsPeriod::Week,
            StatsPeriod::Month,
            StatsPeriod::Quarter,
        ];
        let tab_bar = RectF { x: mr.x + 18.0, y: mr.y + 56.0, w: mr.w - 36.0, h: 32.0 };
        let pw = (tab_bar.w - 8.0) / periods.len() as f32;
        for (i, p) in periods.into_iter().enumerate() {
            hits.push(HitRect {
                id: ControlId::BtnStatsPeriod(p),
                rect: RectF {
                    x: tab_bar.x + 4.0 + pw * i as f32,
                    y: tab_bar.y + 3.0,
                    w: pw,
                    h: 26.0,
                },
            });
        }
        let mc = RectF {
            x: mr.x + 18.0,
            y: tab_bar.y + tab_bar.h + 10.0,
            w: mr.w - 36.0,
            h: (mr.y + mr.h - (tab_bar.y + tab_bar.h + 10.0) - 14.0).max(180.0),
        };
        modal_body_rect = Some(mc);
        settings_max_scroll = push_stats_modal_hits(mc, q.settings_scroll, q.stats_app_rows, &mut hits);
    } else if q.show_prayer_modal {
        hits.push(HitRect {
            id: ControlId::ModalBackdrop,
            rect: card_rect,
        });
        let mw = (card_rect.w - 60.0).clamp(460.0, 540.0);
        let mh = (card_rect.h - 40.0).clamp(400.0, 456.0);
        let mr = RectF {
            x: card_rect.x + (card_rect.w - mw) * 0.5,
            y: card_rect.y + (card_rect.h - mh) * 0.5,
            w: mw,
            h: mh,
        };
        modal_rect = Some(mr);
        hits.push(HitRect { id: ControlId::ModalSurface, rect: mr });
        hits.push(HitRect {
            id: ControlId::BtnCloseModal,
            rect: RectF { x: mr.x + mr.w - 38.0, y: mr.y + 14.0, w: 26.0, h: 26.0 },
        });
        hits.push(HitRect {
            id: ControlId::BtnPrayerAutoGps,
            rect: RectF { x: mr.x + mr.w - 134.0, y: mr.y + 14.0, w: 88.0, h: 26.0 },
        });
        let sx = mr.x + 18.0;
        let sw = (mr.w - 36.0 - 82.0).max(160.0);
        let sy = mr.y + 56.0;
        hits.push(HitRect {
            id: ControlId::BtnPrayerSearchBox,
            rect: RectF { x: sx, y: sy, w: sw, h: 32.0 },
        });
        hits.push(HitRect {
            id: ControlId::BtnPrayerSearchClear,
            rect: RectF { x: sx + sw - 26.0, y: sy + 5.0, w: 22.0, h: 22.0 },
        });
        hits.push(HitRect {
            id: ControlId::BtnPrayerSearchOnline,
            rect: RectF { x: sx + sw + 8.0, y: sy, w: 74.0, h: 32.0 },
        });
        let list_y0 = sy + 44.0;
        for i in 0..q.prayer_city_rows.min(6) {
            hits.push(HitRect {
                id: ControlId::BtnPrayerCityPick(i),
                rect: RectF {
                    x: mr.x + 18.0,
                    y: list_y0 + i as f32 * 40.0,
                    w: mr.w - 36.0,
                    h: 35.0,
                },
            });
        }
    }

    UiLayout {
        card_rect,
        card_radius: 14.0,
        drag_rect,
        gauge_cx,
        gauge_cy,
        gauge_radius,
        left_card_rect: Some(left_card),
        guard_list_rect,
        modal_rect,
        modal_body_rect,
        settings_max_scroll,
        opacity_slider_rect,
        hit_rects: hits,
    }
}

pub(super) struct AppearanceCards {
    pub(super) sec1: RectF,
    pub(super) sec2: RectF,
    pub(super) sec3: RectF,
    pub(super) total_h: f32,
}

pub(super) fn appearance_cards(body: RectF, config: &AppConfig, scroll: f32) -> AppearanceCards {
    let w = (body.w - 10.0).max(200.0);
    let x = body.x;
    let y1 = body.y - scroll;
    let sec1_h = if config.timer_theme == "hourglass" { 266.0 } else { 226.0 };
    let sec1 = RectF { x, y: y1, w, h: sec1_h };

    let y2 = y1 + sec1_h + 12.0;
    let sec2_h = 296.0;
    let sec2 = RectF { x, y: y2, w, h: sec2_h };

    let y3 = y2 + sec2_h + 12.0;
    let sec3_h = match config.ambient_mode {
        AmbientMode::Default => 154.0,
        AmbientMode::YtMusic => 352.0,
        AmbientMode::Custom => {
            let rows = if config.recent_gifs.is_empty() { 1.0 } else { config.recent_gifs.len().min(5) as f32 };
            336.0 + rows * 30.0
        }
    };
    let sec3 = RectF { x, y: y3, w, h: sec3_h };

    AppearanceCards {
        sec1,
        sec2,
        sec3,
        total_h: sec1_h + 12.0 + sec2_h + 12.0 + sec3_h + 8.0,
    }
}

fn push_ticker_hits(pill: RectF, hits: &mut Vec<HitRect>) {
    let mb_size = 18.0;
    let mb_y = pill.y + (pill.h - mb_size) * 0.5;
    let b1 = pill.x + 6.0;
    let b2 = b1 + mb_size + 3.0;
    let b3 = b2 + mb_size + 3.0;
    hits.push(HitRect {
        id: ControlId::BtnMediaPrev,
        rect: RectF { x: b1, y: mb_y, w: mb_size, h: mb_size },
    });
    hits.push(HitRect {
        id: ControlId::BtnMediaPlayPause,
        rect: RectF { x: b2, y: mb_y, w: mb_size, h: mb_size },
    });
    hits.push(HitRect {
        id: ControlId::BtnMediaNext,
        rect: RectF { x: b3, y: mb_y, w: mb_size, h: mb_size },
    });
    let text_x = b3 + mb_size + 6.0;
    hits.push(HitRect {
        id: ControlId::BtnMediaToggleWindow,
        rect: RectF {
            x: text_x,
            y: pill.y,
            w: (pill.x + pill.w - 6.0 - text_x).max(20.0),
            h: pill.h,
        },
    });
}

fn push_modal_hit(body: RectF, hits: &mut Vec<HitRect>, id: ControlId, r: RectF) {
    let top = r.y.max(body.y);
    let bottom = (r.y + r.h).min(body.y + body.h);
    let left = r.x.max(body.x);
    let right = (r.x + r.w).min(body.x + body.w);
    if bottom > top + 2.0 && right > left + 2.0 {
        hits.push(HitRect {
            id,
            rect: RectF { x: left, y: top, w: right - left, h: bottom - top },
        });
    }
}

pub(super) struct SessionKeywordsLayout {
    pub(super) card: RectF,
    pub(super) reset_btn: RectF,
    pub(super) input: RectF,
    pub(super) clear_btn: RectF,
    pub(super) add_btn: RectF,
    pub(super) chips: Vec<(usize, RectF)>,
    pub(super) block_h: f32,
}

pub(super) fn session_keywords_layout(x: f32, y_start: f32, w: f32, keywords: &[String]) -> SessionKeywordsLayout {
    let pad = 12.0;
    let inner_w = (w - pad * 2.0).max(160.0);
    let inner_x = x + pad;
    let reset_w = 94.0;
    let reset_btn = RectF {
        x: x + w - pad - reset_w,
        y: y_start + 10.0,
        w: reset_w,
        h: 20.0,
    };

    let input_y = y_start + 50.0;
    let add_w = 62.0;
    let input_w = (inner_w - add_w - 8.0).max(100.0);
    let input = RectF {
        x: inner_x,
        y: input_y,
        w: input_w,
        h: 28.0,
    };
    let clear_btn = RectF {
        x: input.x + input.w - 22.0,
        y: input.y + 5.0,
        w: 18.0,
        h: 18.0,
    };
    let add_btn = RectF {
        x: input.x + input_w + 8.0,
        y: input_y,
        w: add_w,
        h: 28.0,
    };

    let chip_h = 22.0;
    let gap_x = 6.0;
    let gap_y = 6.0;
    let mut cx = inner_x;
    let mut cy = input_y + 36.0;
    let mut chips = Vec::with_capacity(keywords.len());

    if !keywords.is_empty() {
        for (idx, kw) in keywords.iter().enumerate() {
            let cw = ((kw.chars().count() as f32) * 6.4 + 28.0).clamp(46.0, inner_w);
            if cx > inner_x && (cx + cw) > (inner_x + inner_w + 0.5) {
                cx = inner_x;
                cy += chip_h + gap_y;
            }
            chips.push((idx, RectF { x: cx, y: cy, w: cw, h: chip_h }));
            cx += cw + gap_x;
        }
        cy += chip_h;
    } else {
        cy += 20.0;
    }

    let card_h = (cy - y_start) + 12.0;
    SessionKeywordsLayout {
        card: RectF { x, y: y_start, w, h: card_h },
        reset_btn,
        input,
        clear_btn,
        add_btn,
        chips,
        block_h: card_h + 6.0,
    }
}

fn push_settings_tab_hits(
    body: RectF,
    config: &AppConfig,
    tab: SettingsTab,
    scroll: f32,
    hits: &mut Vec<HitRect>,
) -> (Option<RectF>, f32) {
    let inner_w = (body.w - 10.0).max(200.0);
    let mut opacity_slider_rect = None;
    let total_h: f32;

    match tab {
        SettingsTab::Appearance => {
            let cards = appearance_cards(body, config, scroll);
            total_h = cards.total_h;

            // Card 1: Timer Ring Theme (3x2) + Hourglass auto-rotate + Stealth peek
            let px = cards.sec1.x + 14.0;
            let pw = cards.sec1.w - 28.0;
            let chip_w = (pw - 16.0) / 3.0;
            let mut y = cards.sec1.y + 52.0;
            for i in 0..TIMER_THEMES.len() {
                let col = (i % 3) as f32;
                let row = (i / 3) as f32;
                push_modal_hit(
                    body,
                    hits,
                    ControlId::BtnRingTheme(i),
                    RectF { x: px + (chip_w + 8.0) * col, y: y + row * 38.0, w: chip_w, h: 32.0 },
                );
            }
            y += 82.0;
            if config.timer_theme == "hourglass" {
                push_modal_hit(body, hits, ControlId::BtnToggleHourglassRotate, RectF { x: px, y, w: pw, h: 36.0 });
                y += 40.0;
            }
            push_modal_hit(body, hits, ControlId::BtnToggleStealthTimer, RectF { x: px, y, w: pw, h: 40.0 });
            y += 42.0;
            push_modal_hit(body, hits, ControlId::BtnToggleStealthPeek, RectF { x: px, y, w: pw, h: 40.0 });

            // Card 2: Accent Color Palette (6 labeled swatches + Dynamic Sync + Complementary)
            let p2x = cards.sec2.x + 14.0;
            let p2w = cards.sec2.w - 28.0;
            let sw_w = (p2w - 30.0) / 6.0;
            let sw_y = cards.sec2.y + 54.0;
            for i in 0..ACCENT_PRESETS.len() {
                push_modal_hit(
                    body,
                    hits,
                    ControlId::AccentPreset(i),
                    RectF { x: p2x + (sw_w + 6.0) * i as f32, y: sw_y, w: sw_w, h: 32.0 },
                );
            }
            push_modal_hit(body, hits, ControlId::BtnToggleDynamicAlbum, RectF { x: p2x, y: sw_y + 44.0, w: p2w, h: 42.0 });
            push_modal_hit(body, hits, ControlId::BtnToggleComplementary, RectF { x: p2x, y: sw_y + 92.0, w: p2w, h: 42.0 });
            push_modal_hit(body, hits, ControlId::BtnToggleMediaSync, RectF { x: p2x, y: sw_y + 140.0, w: p2w, h: 42.0 });
            push_modal_hit(body, hits, ControlId::BtnToggleSpotifySync, RectF { x: p2x, y: sw_y + 188.0, w: p2w, h: 42.0 });

            // Card 3: Mode-specific Ambient Backdrop (Default Plant | YT Music Vinyl | Custom GIF)
            let p3x = cards.sec3.x + 14.0;
            let p3w = cards.sec3.w - 28.0;
            let mut y3 = cards.sec3.y + 52.0;
            let seg3 = (p3w - 12.0) / 3.0;
            push_modal_hit(body, hits, ControlId::BtnAmbientDefault, RectF { x: p3x, y: y3, w: seg3, h: 30.0 });
            push_modal_hit(body, hits, ControlId::BtnAmbientYtMusic, RectF { x: p3x + seg3 + 6.0, y: y3, w: seg3, h: 30.0 });
            push_modal_hit(body, hits, ControlId::BtnAmbientCustom, RectF { x: p3x + (seg3 + 6.0) * 2.0, y: y3, w: seg3, h: 30.0 });
            y3 += 40.0;

            match config.ambient_mode {
                AmbientMode::Default => {}
                AmbientMode::YtMusic => {
                    let mw = (p3w - 10.0) * 0.5;
                    push_modal_hit(body, hits, ControlId::BtnGifCircle, RectF { x: p3x, y: y3 + 18.0, w: mw, h: 30.0 });
                    push_modal_hit(body, hits, ControlId::BtnGifFull, RectF { x: p3x + mw + 10.0, y: y3 + 18.0, w: mw, h: 30.0 });
                    y3 += 58.0;

                    push_modal_hit(body, hits, ControlId::VinylSpeedSlider, RectF { x: p3x, y: y3 + 18.0, w: p3w, h: 16.0 });
                    y3 += 40.0;
                    let sw = (p3w - 18.0) / 4.0;
                    for i in 0..4 {
                        push_modal_hit(body, hits, ControlId::BtnVinylSpeedPreset(i), RectF { x: p3x + (sw + 6.0) * i as f32, y: y3, w: sw, h: 26.0 });
                    }
                    y3 += 36.0;

                    push_modal_hit(body, hits, ControlId::VinylSizeSlider, RectF { x: p3x, y: y3 + 18.0, w: p3w, h: 16.0 });
                    y3 += 40.0;
                    let zw = (p3w - 12.0) / 3.0;
                    for i in 0..3 {
                        push_modal_hit(body, hits, ControlId::BtnVinylSizePreset(i), RectF { x: p3x + (zw + 6.0) * i as f32, y: y3, w: zw, h: 26.0 });
                    }
                    y3 += 34.0;
                    push_modal_hit(body, hits, ControlId::BtnToggleVinylSpindle, RectF { x: p3x, y: y3, w: p3w, h: 36.0 });
                }
                AmbientMode::Custom => {
                    push_modal_hit(body, hits, ControlId::BtnUploadGif, RectF { x: p3x + p3w - 196.0, y: y3 - 2.0, w: 96.0, h: 22.0 });
                    push_modal_hit(body, hits, ControlId::BtnClearRecentGifs, RectF { x: p3x + p3w - 94.0, y: y3 - 2.0, w: 94.0, h: 22.0 });
                    y3 += 24.0;
                    if config.recent_gifs.is_empty() {
                        y3 += 30.0;
                    } else {
                        for i in 0..config.recent_gifs.len().min(5) {
                            push_modal_hit(body, hits, ControlId::RecentGifSelect(i), RectF { x: p3x, y: y3, w: p3w - 28.0, h: 26.0 });
                            push_modal_hit(body, hits, ControlId::RecentGifDelete(i), RectF { x: p3x + p3w - 24.0, y: y3 + 2.0, w: 22.0, h: 22.0 });
                            y3 += 30.0;
                        }
                    }
                    y3 += 8.0;
                    let mw = (p3w - 10.0) * 0.5;
                    push_modal_hit(body, hits, ControlId::BtnGifCircle, RectF { x: p3x, y: y3 + 18.0, w: mw, h: 30.0 });
                    push_modal_hit(body, hits, ControlId::BtnGifFull, RectF { x: p3x + mw + 10.0, y: y3 + 18.0, w: mw, h: 30.0 });
                    y3 += 56.0 + 100.0; // Space for centered GIF Preview thumbnail + name

                    let slider = RectF { x: p3x, y: y3 + 18.0, w: p3w, h: 16.0 };
                    push_modal_hit(body, hits, ControlId::OpacitySlider, slider);
                    opacity_slider_rect = Some(slider);
                }
            }
        }
        SettingsTab::Session => {
            let mut y = body.y - scroll;
            let mut extra_h = 0.0f32;
            let mut count = 0;

            push_modal_hit(body, hits, ControlId::BtnToggleAutoPause, RectF { x: body.x, y, w: inner_w, h: 48.0 });
            y += 54.0;
            count += 1;

            if config.auto_pause_enabled {
                push_modal_hit(body, hits, ControlId::BtnAutoPauseThreshold, RectF { x: body.x, y, w: inner_w, h: 48.0 });
                y += 54.0;
                count += 1;
            }

            push_modal_hit(body, hits, ControlId::BtnToggleNeutralOverstay, RectF { x: body.x, y, w: inner_w, h: 48.0 });
            y += 54.0;
            count += 1;

            if config.neutral_overstay_enabled {
                push_modal_hit(body, hits, ControlId::BtnNeutralThreshold, RectF { x: body.x, y, w: inner_w, h: 48.0 });
                y += 54.0;
                count += 1;
                push_modal_hit(body, hits, ControlId::BtnToggleNeutralSoftblock, RectF { x: body.x, y, w: inner_w, h: 48.0 });
                y += 54.0;
                count += 1;

                let kw_lay = session_keywords_layout(body.x, y, inner_w, &config.productive_browser_keywords);
                push_modal_hit(body, hits, ControlId::BtnNeutralKeywordReset, kw_lay.reset_btn);
                push_modal_hit(body, hits, ControlId::BtnNeutralKeywordBox, kw_lay.input);
                push_modal_hit(body, hits, ControlId::BtnNeutralKeywordClear, kw_lay.clear_btn);
                push_modal_hit(body, hits, ControlId::BtnNeutralKeywordAdd, kw_lay.add_btn);
                for (idx, chip_r) in kw_lay.chips {
                    push_modal_hit(body, hits, ControlId::BtnNeutralKeywordRemove(idx), chip_r);
                }
                y += kw_lay.block_h;
                extra_h += kw_lay.block_h;
            }

            push_modal_hit(body, hits, ControlId::BtnToggleAutoClose, RectF { x: body.x, y, w: inner_w, h: 48.0 });
            y += 54.0;
            count += 1;

            push_modal_hit(body, hits, ControlId::BtnToggleBlockAllMonitors, RectF { x: body.x, y, w: inner_w, h: 48.0 });
            count += 1;

            total_h = count as f32 * 54.0 + extra_h;
        }
        SettingsTab::PipMode => {
            let mut y = body.y - scroll;
            let sw_mode = (inner_w - 10.0) * 0.5;
            push_modal_hit(body, hits, ControlId::BtnPipStyleCard, RectF { x: body.x, y: y + 20.0, w: sw_mode, h: 30.0 });
            push_modal_hit(body, hits, ControlId::BtnPipStyleCapsule, RectF { x: body.x + sw_mode + 10.0, y: y + 20.0, w: sw_mode, h: 30.0 });
            y += 60.0;

            if config.pip_style == PipStyle::Capsule {
                push_modal_hit(body, hits, ControlId::BtnToggleCapsuleAlbumBg, RectF { x: body.x, y, w: inner_w, h: 48.0 });
                y += 54.0;
                if config.pip_capsule_album_bg {
                    push_modal_hit(body, hits, ControlId::BtnToggleCapsuleAlbumSpin, RectF { x: body.x, y, w: inner_w, h: 48.0 });
                    y += 54.0;
                    push_modal_hit(body, hits, ControlId::BtnCapsuleAlbumOpacity, RectF { x: body.x, y, w: inner_w, h: 48.0 });
                    y += 54.0;
                }
            }

            let ids = [
                ControlId::BtnToggleAutoPip,
                ControlId::BtnToggleAutoPipBlur,
                ControlId::BtnToggleHideTaskbarInPip,
            ];
            for id in ids {
                push_modal_hit(body, hits, id, RectF { x: body.x, y, w: inner_w, h: 48.0 });
                y += 54.0;
            }

            if config.pip_style == PipStyle::Card {
                push_modal_hit(body, hits, ControlId::BtnTogglePeekingVinyl, RectF { x: body.x, y, w: inner_w, h: 48.0 });
                y += 54.0;
                let sw = (inner_w - 10.0) * 0.5;
                push_modal_hit(body, hits, ControlId::BtnVinylSideLeft, RectF { x: body.x, y: y + 20.0, w: sw, h: 30.0 });
                push_modal_hit(body, hits, ControlId::BtnVinylSideRight, RectF { x: body.x + sw + 10.0, y: y + 20.0, w: sw, h: 30.0 });
                y += 60.0;
            }
            total_h = y - (body.y - scroll) + 20.0;
        }
        SettingsTab::Sound => {
            let sl = sound_tab_layout(body, config, scroll);
            push_modal_hit(body, hits, ControlId::BtnToggleNotifications, sl.notif_row);
            push_modal_hit(body, hits, ControlId::BtnFocusSoundCycle, sl.alert_focus.cycle);
            push_modal_hit(body, hits, ControlId::BtnFocusSoundTest, sl.alert_focus.test);
            if let Some(uf) = sl.alert_focus.upload_btn {
                push_modal_hit(body, hits, ControlId::BtnFocusSoundUpload, uf);
            }
            push_modal_hit(body, hits, ControlId::BtnBreakSoundCycle, sl.alert_break.cycle);
            push_modal_hit(body, hits, ControlId::BtnBreakSoundTest, sl.alert_break.test);
            if let Some(ub) = sl.alert_break.upload_btn {
                push_modal_hit(body, hits, ControlId::BtnBreakSoundUpload, ub);
            }
            push_modal_hit(body, hits, ControlId::BtnWarningSoundCycle, sl.alert_warn.cycle);
            push_modal_hit(body, hits, ControlId::BtnWarningSoundTest, sl.alert_warn.test);
            if let Some(uw) = sl.alert_warn.upload_btn {
                push_modal_hit(body, hits, ControlId::BtnWarningSoundUpload, uw);
            }
            push_modal_hit(body, hits, ControlId::BtnCycleCountdownSecs, sl.countdown_secs);
            push_modal_hit(body, hits, ControlId::BtnCycleCountdownStyle, sl.countdown_style);
            push_modal_hit(body, hits, ControlId::BtnToggleCountdownSound, sl.countdown_toggle);
            total_h = sl.total_h;
        }
        SettingsTab::MobileSync => {
            let info_x = body.x + 148.0;
            let btn_y = body.y + 102.0 - scroll;
            let bs = 36.0;
            push_modal_hit(body, hits, ControlId::BtnMediaPrev, RectF { x: info_x, y: btn_y, w: bs, h: bs });
            push_modal_hit(body, hits, ControlId::BtnMediaPlayPause, RectF { x: info_x + bs + 10.0, y: btn_y, w: bs, h: bs });
            push_modal_hit(body, hits, ControlId::BtnMediaNext, RectF { x: info_x + (bs + 10.0) * 2.0, y: btn_y, w: bs, h: bs });
            push_modal_hit(body, hits, ControlId::BtnMediaToggleWindow, RectF { x: info_x + (bs + 10.0) * 3.0 + 8.0, y: btn_y + 2.0, w: 112.0, h: 32.0 });

            let qr_card_y = body.y + 162.0 - scroll;
            let right_x = body.x + 180.0;
            push_modal_hit(body, hits, ControlId::BtnCopyMobileUrl, RectF { x: right_x, y: qr_card_y + 148.0, w: 108.0, h: 30.0 });
            push_modal_hit(body, hits, ControlId::BtnOpenMobileUrl, RectF { x: right_x + 116.0, y: qr_card_y + 148.0, w: 124.0, h: 30.0 });
            total_h = 372.0;
        }
        SettingsTab::System => {
            let ids = [
                ControlId::BtnCheckUpdate,
                ControlId::BtnToggleMinimizeTray,
                ControlId::BtnToggleLanguage,
                ControlId::BtnSysResetToday,
                ControlId::BtnSysClearApps,
                ControlId::BtnSysClearGifs,
            ];
            let mut y = body.y - scroll;
            for id in ids {
                push_modal_hit(body, hits, id, RectF { x: body.x, y, w: inner_w, h: 48.0 });
                y += 54.0;
            }
            total_h = ids.len() as f32 * 54.0;
        }
    }

    (opacity_slider_rect, (total_h - body.h).max(0.0))
}

fn push_blocked_apps_hits(
    area: RectF,
    visible_app_rows: usize,
    hits: &mut Vec<HitRect>,
) -> Option<RectF> {
    let search_y = area.y + 20.0;
    hits.push(HitRect {
        id: ControlId::BtnAppSearchBox,
        rect: RectF { x: area.x, y: search_y, w: (area.w - 30.0).max(80.0), h: 28.0 },
    });
    hits.push(HitRect {
        id: ControlId::BtnAppSearchClear,
        rect: RectF { x: area.x + area.w - 26.0, y: search_y + 2.0, w: 24.0, h: 24.0 },
    });

    let filter_y = search_y + 34.0;
    hits.push(HitRect {
        id: ControlId::BtnFilterAll,
        rect: RectF { x: area.x, y: filter_y, w: 42.0, h: 24.0 },
    });
    hits.push(HitRect {
        id: ControlId::BtnFilterBlocked,
        rect: RectF { x: area.x + 48.0, y: filter_y, w: 68.0, h: 24.0 },
    });
    hits.push(HitRect {
        id: ControlId::BtnFilterAccessible,
        rect: RectF { x: area.x + 122.0, y: filter_y, w: 86.0, h: 24.0 },
    });
    hits.push(HitRect {
        id: ControlId::BtnAppSort,
        rect: RectF { x: area.x + area.w - 134.0, y: filter_y, w: 134.0, h: 24.0 },
    });

    let list_y = filter_y + 30.0;
    let list_h = (area.y + area.h - list_y).max(60.0);
    let list_rect = RectF {
        x: area.x,
        y: list_y,
        w: area.w,
        h: list_h,
    };
    let row_gap = 6.0;
    let cap = (((list_h + row_gap) / (38.0 + row_gap)).floor() as usize).clamp(3, 18);
    let row_h = ((list_h - (cap.saturating_sub(1) as f32) * row_gap) / cap as f32).clamp(38.0, 48.0);
    for i in 0..visible_app_rows {
        let ry = list_y + (row_h + row_gap) * i as f32;
        if ry + row_h > area.y + area.h + 2.0 {
            break;
        }
        hits.push(HitRect {
            id: ControlId::GuardAppToggle(i),
            rect: RectF { x: area.x, y: ry, w: area.w, h: row_h },
        });
    }
    Some(list_rect)
}

/// Computes how many Blocked Apps rows fit cleanly in the right-bottom card for a given window height (DIP).
pub fn blocked_apps_capacity(win_h: f32) -> usize {
    let card_h = (win_h - 4.0).max(460.0);
    let body_h = card_h - 36.0 - 16.0 - 6.0;
    let bot_h = (body_h - 228.0 - 14.0).max(210.0);
    let content_h = (bot_h - 14.0 - 38.0 - 12.0).max(120.0);
    let list_h = (content_h - 84.0).max(60.0);
    (((list_h + 6.0) / (38.0 + 6.0)).floor() as usize).clamp(3, 18)
}

fn push_restricted_sites_hits(area: RectF, site_rows: usize, site_scroll: usize, hits: &mut Vec<HitRect>) {
    // 1. Add domain input bar + Add button
    let bar_y = area.y + 18.0;
    let bar_h = 28.0;
    let add_btn_w = 68.0;
    let input_w = area.w - add_btn_w - 8.0;

    hits.push(HitRect {
        id: ControlId::BtnSiteSearchBox,
        rect: RectF { x: area.x, y: bar_y, w: input_w, h: bar_h },
    });
    hits.push(HitRect {
        id: ControlId::BtnSiteClear,
        rect: RectF { x: area.x + input_w - 24.0, y: bar_y + 4.0, w: 20.0, h: 20.0 },
    });
    hits.push(HitRect {
        id: ControlId::BtnSiteAdd,
        rect: RectF { x: area.x + input_w + 8.0, y: bar_y, w: add_btn_w, h: bar_h },
    });

    // 2. Grid of domains
    let grid_y = bar_y + bar_h + 8.0;
    let col_w = (area.w - 10.0) * 0.5;
    let row_h = 32.0;
    let gap = 6.0;

    let bottom_reserved = 34.0;
    let max_avail_h = area.y + area.h - bottom_reserved - grid_y;
    let visible_rows = ((max_avail_h / (row_h + gap)).floor() as usize).max(1);
    let visible_cap = visible_rows * 2;

    let start_idx = (site_scroll * 2).min(site_rows.saturating_sub(visible_cap));
    for vis_i in 0..visible_cap {
        let i = start_idx + vis_i;
        if i >= site_rows {
            break;
        }
        let col = vis_i % 2;
        let row = vis_i / 2;
        let ry = grid_y + (row_h + gap) * row as f32;
        let rx = area.x + (col_w + 10.0) * col as f32;

        hits.push(HitRect {
            id: ControlId::SitePresetToggle(i),
            rect: RectF {
                x: rx,
                y: ry,
                w: col_w,
                h: row_h,
            },
        });
        if i >= COMMON_SITE_PRESETS.len() {
            hits.push(HitRect {
                id: ControlId::SiteCustomDelete(i),
                rect: RectF {
                    x: rx + col_w - 62.0,
                    y: ry + (row_h - 20.0) * 0.5,
                    w: 20.0,
                    h: 20.0,
                },
            });
        }
    }

    let btn_y = area.y + area.h - 30.0;
    hits.push(HitRect {
        id: ControlId::BtnGuardClearPasses,
        rect: RectF { x: area.x + area.w - 148.0, y: btn_y, w: 148.0, h: 28.0 },
    });
}

fn push_prayer_tab_hits(area: RectF, hits: &mut Vec<HitRect>) {
    // Top hero clock + next prayer card
    let hero_r = RectF { x: area.x, y: area.y, w: area.w, h: 62.0 };
    hits.push(HitRect {
        id: ControlId::BtnPrayerPrev,
        rect: RectF { x: hero_r.x + hero_r.w - 134.0, y: hero_r.y + 16.0, w: 22.0, h: 30.0 },
    });
    hits.push(HitRect {
        id: ControlId::BtnPrayerNext,
        rect: RectF { x: hero_r.x + hero_r.w - 30.0, y: hero_r.y + 16.0, w: 22.0, h: 30.0 },
    });

    // Settings card: Enable Prayer Notifications, Auto Break, Notify before, Schedule Offset
    let card_y = area.y + 68.0;
    hits.push(HitRect {
        id: ControlId::BtnTogglePrayerEnabled,
        rect: RectF { x: area.x + 12.0, y: card_y + 7.0, w: area.w - 24.0, h: 24.0 },
    });
    hits.push(HitRect {
        id: ControlId::BtnTogglePrayerBreak,
        rect: RectF { x: area.x + 12.0, y: card_y + 33.0, w: area.w - 24.0, h: 24.0 },
    });
    hits.push(HitRect {
        id: ControlId::BtnPrayerAdvanceUp,
        rect: RectF { x: area.x + area.w - 38.0, y: card_y + 59.0, w: 24.0, h: 22.0 },
    });
    hits.push(HitRect {
        id: ControlId::BtnPrayerAdvanceDown,
        rect: RectF { x: area.x + area.w - 104.0, y: card_y + 59.0, w: 24.0, h: 22.0 },
    });
    hits.push(HitRect {
        id: ControlId::BtnPrayerOffsetUp,
        rect: RectF { x: area.x + area.w - 38.0, y: card_y + 85.0, w: 24.0, h: 22.0 },
    });
    hits.push(HitRect {
        id: ControlId::BtnPrayerOffsetDown,
        rect: RectF { x: area.x + area.w - 104.0, y: card_y + 85.0, w: 24.0, h: 22.0 },
    });
    let loc_y = card_y + 118.0;
    hits.push(HitRect {
        id: ControlId::BtnPrayerLocationCycle,
        rect: RectF { x: area.x + area.w - 118.0, y: loc_y + 5.0, w: 108.0, h: 20.0 },
    });
}

#[derive(Clone, Copy)]
pub(super) struct AlertSoundRowRects {
    pub(super) card: RectF,
    pub(super) cycle: RectF,
    pub(super) test: RectF,
    pub(super) sub_card: Option<RectF>,
    pub(super) upload_btn: Option<RectF>,
}

pub(super) struct SoundTabLayout {
    pub(super) notif_hdr_y: f32,
    pub(super) notif_row: RectF,
    pub(super) effects_hdr_y: f32,
    pub(super) alert_focus: AlertSoundRowRects,
    pub(super) alert_break: AlertSoundRowRects,
    pub(super) alert_warn: AlertSoundRowRects,
    pub(super) countdown_card: RectF,
    pub(super) countdown_secs: RectF,
    pub(super) countdown_style: RectF,
    pub(super) countdown_toggle: RectF,
    pub(super) total_h: f32,
}

pub(super) fn sound_tab_layout(body: RectF, config: &AppConfig, scroll: f32) -> SoundTabLayout {
    let w = (body.w - 10.0).max(200.0);
    let x = body.x;
    let y0 = body.y - scroll;
    let mut y = y0;

    let notif_hdr_y = y + 2.0;
    y += 22.0;
    let notif_row = RectF { x, y, w, h: 52.0 };
    y += 66.0;

    let effects_hdr_y = y;
    y += 22.0;

    let make_alert_block = |style: &str, y_cur: &mut f32| -> AlertSoundRowRects {
        let card = RectF { x, y: *y_cur, w, h: 54.0 };
        let test = RectF { x: card.x + card.w - 38.0, y: card.y + 13.0, w: 26.0, h: 28.0 };
        let cycle = RectF { x: test.x - 134.0, y: card.y + 13.0, w: 128.0, h: 28.0 };
        *y_cur += 58.0;
        let (sub_card, upload_btn) = if style == "custom" {
            let sr = RectF { x, y: *y_cur, w, h: 34.0 };
            let ub = RectF { x: sr.x + 12.0, y: sr.y + 6.0, w: 92.0, h: 22.0 };
            *y_cur += 42.0;
            (Some(sr), Some(ub))
        } else {
            *y_cur += 4.0;
            (None, None)
        };
        AlertSoundRowRects {
            card,
            cycle,
            test,
            sub_card,
            upload_btn,
        }
    };

    let alert_focus = make_alert_block(&config.focus_sound, &mut y);
    let alert_break = make_alert_block(&config.break_sound, &mut y);
    let alert_warn = make_alert_block(&config.warning_sound, &mut y);

    y += 4.0;
    let countdown_card = RectF { x, y, w, h: 58.0 };
    let countdown_toggle = RectF { x: countdown_card.x + countdown_card.w - 48.0, y: countdown_card.y + 19.0, w: 36.0, h: 20.0 };
    let countdown_style = RectF { x: countdown_toggle.x - 104.0, y: countdown_card.y + 16.0, w: 96.0, h: 26.0 };
    let countdown_secs = RectF { x: countdown_style.x - 92.0, y: countdown_card.y + 16.0, w: 86.0, h: 26.0 };
    y += 66.0;

    SoundTabLayout {
        notif_hdr_y,
        notif_row,
        effects_hdr_y,
        alert_focus,
        alert_break,
        alert_warn,
        countdown_card,
        countdown_secs,
        countdown_style,
        countdown_toggle,
        total_h: (y - y0).max(120.0),
    }
}


#[derive(Clone, Copy)]
pub(super) struct TrackCardRects {
    pub(super) card: RectF,
    pub(super) toggle: RectF,
    pub(super) slider: RectF,
}

pub(super) struct AmbientMixerLayout {
    pub(super) master_toggle: RectF,
    pub(super) mute_all: RectF,
    pub(super) master_slider: RectF,
    pub(super) preset_rects: Vec<RectF>,
    pub(super) custom_rects: [RectF; 2],
    pub(super) track_cards: Vec<TrackCardRects>,
    pub(super) auto_play_row: RectF,
    pub(super) auto_play_toggle: RectF,
    pub(super) total_h: f32,
}

pub(super) fn ambient_mixer_layout(body: RectF, scroll: f32) -> AmbientMixerLayout {
    let w = (body.w - 10.0).max(200.0);
    let x = body.x;
    let y0 = body.y - scroll;
    let mut y = y0;

    let master_toggle = RectF { x, y, w: 122.0, h: 28.0 };
    let master_slider = RectF { x: x + 190.0, y: y + 6.0, w: (w - 318.0).max(80.0), h: 16.0 };
    let mute_all = RectF { x: x + w - 74.0, y, w: 74.0, h: 28.0 };
    y += 42.0;

    let preset_y0 = y + 18.0;
    let chip_gap = 6.0;
    let chip_w = (w - chip_gap * 3.0) / 4.0;
    let mut preset_rects = Vec::with_capacity(AMBIENT_PRESETS.len());
    for i in 0..AMBIENT_PRESETS.len() {
        let row = i / 4;
        let col = i % 4;
        preset_rects.push(RectF {
            x: x + col as f32 * (chip_w + chip_gap),
            y: preset_y0 + row as f32 * 30.0,
            w: chip_w,
            h: 25.0,
        });
    }

    let custom_y0 = preset_y0 + 60.0;
    let custom_w = (w - chip_gap) * 0.5;
    let custom_rects = [
        RectF { x, y: custom_y0, w: custom_w, h: 25.0 },
        RectF { x: x + custom_w + chip_gap, y: custom_y0, w: custom_w, h: 25.0 },
    ];

    let tracks_y0 = custom_y0 + 36.0;
    let col_gap = 10.0;
    let card_w = (w - col_gap) * 0.5;
    let card_h = 68.0;
    let row_gap = 8.0;
    let mut track_cards = Vec::with_capacity(AMBIENT_TRACKS.len());
    for i in 0..AMBIENT_TRACKS.len() {
        let row = i / 2;
        let col = i % 2;
        let cx = x + col as f32 * (card_w + col_gap);
        let cy = tracks_y0 + row as f32 * (card_h + row_gap);
        track_cards.push(TrackCardRects {
            card: RectF { x: cx, y: cy, w: card_w, h: card_h },
            toggle: RectF { x: cx + card_w - 46.0, y: cy + 10.0, w: 36.0, h: 20.0 },
            slider: RectF { x: cx + 10.0, y: cy + 44.0, w: (card_w - 58.0).max(60.0), h: 16.0 },
        });
    }

    let track_rows = (AMBIENT_TRACKS.len() + 1) / 2;
    let footer_y = tracks_y0 + track_rows as f32 * (card_h + row_gap) + 6.0;
    let auto_play_row = RectF { x, y: footer_y, w, h: 42.0 };
    let auto_play_toggle = RectF { x: x + w - 48.0, y: footer_y + 11.0, w: 36.0, h: 20.0 };
    let total_h = (footer_y + 50.0 - y0).max(120.0);

    AmbientMixerLayout {
        master_toggle,
        mute_all,
        master_slider,
        preset_rects,
        custom_rects,
        track_cards,
        auto_play_row,
        auto_play_toggle,
        total_h,
    }
}

fn push_ambient_mixer_hits(body: RectF, scroll: f32, hits: &mut Vec<HitRect>) -> f32 {
    let ml = ambient_mixer_layout(body, scroll);
    push_modal_hit(body, hits, ControlId::BtnAmbientMasterToggle, ml.master_toggle);
    push_modal_hit(body, hits, ControlId::BtnAmbientMuteAll, ml.mute_all);
    push_modal_hit(body, hits, ControlId::AmbientMasterSlider, ml.master_slider);
    for (i, r) in ml.preset_rects.iter().copied().enumerate() {
        push_modal_hit(body, hits, ControlId::BtnAmbientPreset(i), r);
    }
    for slot in 0..2 {
        push_modal_hit(body, hits, ControlId::BtnCustomPreset(slot), ml.custom_rects[slot]);
    }
    for (i, card) in ml.track_cards.iter().enumerate() {
        push_modal_hit(body, hits, ControlId::AmbientTrackSlider(i), card.slider);
        push_modal_hit(body, hits, ControlId::AmbientTrackSlider(i), card.slider);
        push_modal_hit(body, hits, ControlId::BtnAmbientTrackToggle(i), card.toggle);
    }
    push_modal_hit(body, hits, ControlId::BtnAmbientAutoPlay, ml.auto_play_row);
    (ml.total_h - body.h).max(0.0)
}

fn push_stats_modal_hits(
    mc: RectF,
    scroll: f32,
    stats_app_rows: usize,
    hits: &mut Vec<HitRect>,
) -> f32 {
    let w = (mc.w - 10.0).max(240.0);
    let y0 = mc.y - scroll;
    let y1 = y0 + 68.0 + 10.0;  // 7-column KPI strip
    let y2 = y1 + 62.0 + 12.0;  // Goal progress
    let y3 = y2 + 158.0 + 12.0; // 7-day trend
    let next_r = RectF { x: mc.x + w - 24.0, y: y3 + 2.0, w: 22.0, h: 20.0 };
    let prev_r = RectF { x: next_r.x - 134.0, y: y3 + 2.0, w: 22.0, h: 20.0 };
    if prev_r.y + prev_r.h >= mc.y && prev_r.y <= mc.y + mc.h {
        hits.push(HitRect { id: ControlId::BtnHeatmapPrev, rect: prev_r });
        hits.push(HitRect { id: ControlId::BtnHeatmapNext, rect: next_r });
    }
    let y4 = y3 + 172.0 + 14.0; // Contribution heatmap
    let y5 = y4 + 178.0 + 14.0; // 24h flow
    let rows = stats_app_rows.min(12);
    for i in 0..rows {
        let row_y = y5 + 32.0 + i as f32 * 54.0;
        let cat_r = RectF {
            x: mc.x + 10.0,
            y: row_y + 4.0,
            w: (w - 196.0).max(120.0),
            h: 24.0,
        };
        let blk_r = RectF {
            x: mc.x + w - 76.0,
            y: row_y + 6.0,
            w: 64.0,
            h: 22.0,
        };
        if row_y + 46.0 >= mc.y && row_y <= mc.y + mc.h {
            hits.push(HitRect {
                id: ControlId::BtnCycleAppCategory(i),
                rect: cat_r,
            });
            hits.push(HitRect {
                id: ControlId::BtnBlockAppFromStats(i),
                rect: blk_r,
            });
        }
    }
    let app_section_h = 32.0 + (rows.max(1) as f32) * 54.0;
    let total_h = (y5 - y0) + app_section_h + 10.0;
    (total_h - mc.h).max(0.0)
}

pub(super) fn find_hit(layout: &UiLayout, id: ControlId) -> Option<RectF> {
    layout.hit_rects.iter().rev().find(|h| h.id == id).map(|h| h.rect)
}
