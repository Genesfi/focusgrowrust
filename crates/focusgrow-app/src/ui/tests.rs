// Unit tests for UI layout and hit-testing

use focusgrow_core::{AppConfig, PipStyle, SessionPhase};
use super::*;

    fn base_query<'a>(w: f32, h: f32, config: &'a AppConfig) -> LayoutQuery<'a> {
        LayoutQuery {
            w,
            h,
            config,
            guard_tab: GuardTab::BlockedApps,
            visible_app_rows: 0,
            site_rows: COMMON_SITE_PRESETS.len(),
            site_scroll: 0,
            settings_tab: None,
            settings_scroll: 0.0,
            show_ambient_mixer: false,
            show_stats_modal: false,
            show_share_modal: false,
            show_goal_modal: false,
            show_prayer_modal: false,
            prayer_city_rows: 0,
            stats_app_rows: 0,
            show_pip_drawer: false,
            has_track: false,
            phase: SessionPhase::Idle,
        }
    }

    #[test]
    fn pip_hit_test_returns_play_pause_and_media_controls() {
        let mut cfg = AppConfig::default();
        cfg.pip_mode = true;
        let mut q = base_query(195.0, 280.0, &cfg);
        q.has_track = true;
        q.phase = SessionPhase::Focusing;
        let layout = compute_layout(&q);

        let pp = layout.hit_rects.iter().find(|h| h.id == ControlId::BtnPlayPause).unwrap().rect;
        assert_eq!(
            layout.hit_test(pp.x + pp.w * 0.5, pp.y + pp.h * 0.5),
            Some(ControlId::BtnPlayPause)
        );
        let close = layout.hit_rects.iter().find(|h| h.id == ControlId::BtnClose).unwrap().rect;
        assert_eq!(
            layout.hit_test(close.x + close.w * 0.5, close.y + close.h * 0.5),
            Some(ControlId::BtnClose)
        );
        let next = layout.hit_rects.iter().find(|h| h.id == ControlId::BtnMediaNext).unwrap().rect;
        assert_eq!(
            layout.hit_test(next.x + next.w * 0.5, next.y + next.h * 0.5),
            Some(ControlId::BtnMediaNext)
        );
    }

    #[test]
    fn pip_capsule_hit_test_returns_controls_and_underbar() {
        let mut cfg = AppConfig::default();
        cfg.pip_mode = true;
        cfg.pip_style = PipStyle::Capsule;
        let mut q = base_query(280.0, 68.0, &cfg);
        q.has_track = true;
        q.phase = SessionPhase::Focusing;
        let layout = compute_layout(&q);

        assert!(layout.hit_rects.iter().any(|h| h.id == ControlId::BtnPlayPause));
        assert!(layout.hit_rects.iter().any(|h| h.id == ControlId::BtnTogglePipStyle));
        assert!(layout.hit_rects.iter().any(|h| h.id == ControlId::BtnTogglePip));
        assert!(layout.hit_rects.iter().any(|h| h.id == ControlId::BtnClose));
        assert!(layout.hit_rects.iter().any(|h| h.id == ControlId::BtnMediaPrev));
        assert!(layout.hit_rects.iter().any(|h| h.id == ControlId::BtnMediaPlayPause));
        assert!(layout.hit_rects.iter().any(|h| h.id == ControlId::BtnMediaNext));
        assert!(layout.hit_rects.iter().any(|h| h.id == ControlId::DragBar));

        // When no track is active, playback controls must be hidden
        q.has_track = false;
        let layout_no_track = compute_layout(&q);
        assert!(!layout_no_track.hit_rects.iter().any(|h| h.id == ControlId::BtnMediaPlayPause));
        assert!(!layout_no_track.hit_rects.iter().any(|h| h.id == ControlId::BtnMediaPrev));
        assert!(!layout_no_track.hit_rects.iter().any(|h| h.id == ControlId::BtnMediaNext));
    }

    #[test]
    fn dashboard_idle_exposes_steppers_toolbar_and_settings_modal() {
        let cfg = AppConfig::default();
        let mut q = base_query(960.0, 660.0, &cfg);
        q.settings_tab = Some(SettingsTab::Appearance);
        let layout = compute_layout(&q);

        assert!(layout.hit_rects.iter().any(|h| h.id == ControlId::BtnTotalUp));
        assert!(layout.hit_rects.iter().any(|h| h.id == ControlId::BtnRingTheme(0)));
        assert!(layout.hit_rects.iter().any(|h| h.id == ControlId::BtnToggleStealthPeek));
        assert!(layout.hit_rects.iter().any(|h| h.id == ControlId::BtnSettingsTab(SettingsTab::System)));
        assert!(layout.hit_rects.iter().any(|h| h.id == ControlId::AccentPreset(4)));
        assert!(layout.hit_rects.iter().any(|h| h.id == ControlId::BtnTopToolbarSound));
        assert!(layout.hit_rects.iter().any(|h| h.id == ControlId::BtnOpenStats));
        assert!(layout.hit_rects.iter().any(|h| h.id == ControlId::BtnEditGoal));
        assert!(layout.hit_rects.iter().any(|h| h.id == ControlId::BtnTopToolbarMusic));
        assert!(layout.hit_rects.iter().any(|h| h.id == ControlId::BtnTopToolbarPip));
        assert!(layout.hit_rects.iter().any(|h| h.id == ControlId::BtnTopToolbarAppearance));
        assert!(layout.hit_rects.iter().any(|h| h.id == ControlId::BtnCloseModal));

        let mut q_goal = base_query(960.0, 660.0, &cfg);
        q_goal.show_goal_modal = true;
        let l_goal = compute_layout(&q_goal);
        assert!(l_goal.hit_rects.iter().any(|h| h.id == ControlId::BtnGoalHours(4)));
        assert!(l_goal.hit_rects.iter().any(|h| h.id == ControlId::BtnHealthGoalBreaks(4)));

        let mut q_stats = base_query(980.0, 680.0, &cfg);
        q_stats.show_stats_modal = true;
        q_stats.stats_app_rows = 3;
        let l_stats = compute_layout(&q_stats);
        assert!(l_stats.hit_rects.iter().any(|h| h.id == ControlId::BtnStatsPeriod(StatsPeriod::Yesterday)));
        assert!(l_stats.hit_rects.iter().any(|h| h.id == ControlId::BtnStatsPeriod(StatsPeriod::Week)));
        assert!(l_stats.hit_rects.iter().any(|h| h.id == ControlId::BtnOpenShareCard));
        assert!(l_stats.hit_rects.iter().any(|h| h.id == ControlId::BtnHeatmapPrev));
        let mr = l_stats.modal_rect.unwrap();
        assert_eq!(l_stats.hit_test(mr.x + 24.0, mr.y + 42.0), Some(ControlId::ModalSurface));
        assert_eq!(l_stats.hit_test(l_stats.card_rect.x + 4.0, l_stats.card_rect.y + 4.0), Some(ControlId::ModalBackdrop));

        let mut q_share = base_query(980.0, 680.0, &cfg);
        q_share.show_share_modal = true;
        let l_share = compute_layout(&q_share);
        assert!(l_share.hit_rects.iter().any(|h| h.id == ControlId::BtnShareDayYesterday));
        assert!(l_share.hit_rects.iter().any(|h| h.id == ControlId::BtnShareCopyImage));
        assert!(l_share.hit_rects.iter().any(|h| h.id == ControlId::BtnShareSavePng));

        let mut q_ploc = base_query(980.0, 680.0, &cfg);
        q_ploc.show_prayer_modal = true;
        q_ploc.prayer_city_rows = 3;
        let l_ploc = compute_layout(&q_ploc);
        assert!(l_ploc.hit_rects.iter().any(|h| h.id == ControlId::BtnPrayerAutoGps));
        assert!(l_ploc.hit_rects.iter().any(|h| h.id == ControlId::BtnPrayerSearchOnline));
        assert!(l_ploc.hit_rects.iter().any(|h| h.id == ControlId::BtnPrayerCityPick(2)));

        let mut q_pip = base_query(980.0, 680.0, &cfg);
        q_pip.settings_tab = Some(SettingsTab::PipMode);
        let l_pip = compute_layout(&q_pip);
        assert!(l_pip.hit_rects.iter().any(|h| h.id == ControlId::BtnTogglePeekingVinyl));
        assert!(l_pip.hit_rects.iter().any(|h| h.id == ControlId::BtnToggleHideTaskbarInPip));
    }

    #[test]
    fn dashboard_guard_tabs_expose_apps_sites_and_prayer_controls() {
        let cfg = AppConfig::default();

        let mut q_apps = base_query(980.0, 680.0, &cfg);
        q_apps.guard_tab = GuardTab::BlockedApps;
        q_apps.visible_app_rows = 2;
        let l_apps = compute_layout(&q_apps);
        assert!(l_apps.hit_rects.iter().any(|h| h.id == ControlId::BtnAppSearchBox));
        assert!(l_apps.hit_rects.iter().any(|h| h.id == ControlId::BtnAppSort));
        assert!(l_apps.hit_rects.iter().any(|h| h.id == ControlId::BtnFilterAll));
        assert!(l_apps.hit_rects.iter().any(|h| h.id == ControlId::GuardAppToggle(1)));

        let mut q_sites = base_query(980.0, 680.0, &cfg);
        q_sites.guard_tab = GuardTab::RestrictedSites;
        let l_sites = compute_layout(&q_sites);
        assert!(l_sites.hit_rects.iter().any(|h| h.id == ControlId::SitePresetToggle(0)));
        assert!(l_sites.hit_rects.iter().any(|h| h.id == ControlId::BtnGuardClearPasses));

        let mut q_prayer = base_query(980.0, 680.0, &cfg);
        q_prayer.guard_tab = GuardTab::PrayerTimes;
        let l_prayer = compute_layout(&q_prayer);
        assert!(l_prayer.hit_rects.iter().any(|h| h.id == ControlId::BtnPrayerPrev));
        assert!(l_prayer.hit_rects.iter().any(|h| h.id == ControlId::BtnPrayerNext));
        assert!(l_prayer.hit_rects.iter().any(|h| h.id == ControlId::BtnTogglePrayerEnabled));
        assert!(l_prayer.hit_rects.iter().any(|h| h.id == ControlId::BtnTogglePrayerBreak));
        assert!(l_prayer.hit_rects.iter().any(|h| h.id == ControlId::BtnPrayerAdvanceUp));

        let mut q_sound = base_query(960.0, 660.0, &cfg);
        q_sound.settings_tab = Some(SettingsTab::Sound);
        let l_sound = compute_layout(&q_sound);
        assert!(l_sound.hit_rects.iter().any(|h| h.id == ControlId::BtnFocusSoundTest));
        assert!(l_sound.hit_rects.iter().any(|h| h.id == ControlId::BtnCycleCountdownSecs));
        assert!(!l_sound.hit_rects.iter().any(|h| h.id == ControlId::BtnAmbientMasterToggle));

        let mut q_mixer = base_query(960.0, 660.0, &cfg);
        q_mixer.show_ambient_mixer = true;
        let l_mixer = compute_layout(&q_mixer);
        assert!(l_mixer.hit_rects.iter().any(|h| h.id == ControlId::BtnAmbientMasterToggle));
        assert!(l_mixer.hit_rects.iter().any(|h| h.id == ControlId::BtnAmbientPreset(7)));
        assert!(l_mixer.hit_rects.iter().any(|h| h.id == ControlId::BtnCustomPreset(0)));
        assert!(l_mixer.hit_rects.iter().any(|h| h.id == ControlId::BtnCustomPreset(1)));
        q_mixer.settings_scroll = l_mixer.settings_max_scroll;
        let l_mixer_bot = compute_layout(&q_mixer);
        assert!(l_mixer_bot.hit_rects.iter().any(|h| h.id == ControlId::AmbientTrackSlider(8)));

        let mut q_mob = base_query(960.0, 660.0, &cfg);
        q_mob.settings_tab = Some(SettingsTab::MobileSync);
        let l_mob = compute_layout(&q_mob);
        assert!(l_mob.hit_rects.iter().any(|h| h.id == ControlId::BtnMediaToggleWindow));
        assert!(l_mob.hit_rects.iter().any(|h| h.id == ControlId::BtnCopyMobileUrl));
        assert!(l_mob.hit_rects.iter().any(|h| h.id == ControlId::BtnOpenMobileUrl));
        assert_eq!(SettingsTab::from_key(SettingsTab::MobileSync.key()), SettingsTab::MobileSync);
        assert_eq!(SettingsTab::from_key(SettingsTab::System.key()), SettingsTab::System);

        let mut q_sess = base_query(960.0, 660.0, &cfg);
        q_sess.settings_tab = Some(SettingsTab::Session);
        q_sess.settings_scroll = 120.0;
        let l_sess = compute_layout(&q_sess);
        assert!(l_sess.hit_rects.iter().any(|h| h.id == ControlId::BtnNeutralKeywordBox));
        assert!(l_sess.hit_rects.iter().any(|h| h.id == ControlId::BtnNeutralKeywordAdd));
        assert!(l_sess.hit_rects.iter().any(|h| h.id == ControlId::BtnNeutralKeywordRemove(0)));
    }
