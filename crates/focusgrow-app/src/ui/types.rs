#[cfg(windows)]
use std::collections::HashMap;

use focusgrow_core::stats::prev_iso_date;
use focusgrow_core::{AppConfig, DailyStats, FocusTimer, NamedPrayer, SessionPhase};
#[cfg(windows)]
use focusgrow_gfx::GpuAnimation;
#[cfg(windows)]
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
#[cfg(windows)]
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

use crate::qr::QrMatrix;
use crate::ytmpx::{PlaybackState, TrackInfo};

pub const ACCENT_PRESETS: [(&str, &str); 6] = [
    ("Blue", "#60CDFF"),
    ("Pink", "#FF2A70"),
    ("Green", "#00E676"),
    ("Purple", "#A855F7"),
    ("Orange", "#F59E0B"),
    ("Custom", "#D74246"),
];

pub const TIMER_THEMES: [(&str, &str); 6] = [
    ("classic", "Classic"),
    ("hourglass", "Hourglass"),
    ("wave", "Liquid Wave"),
    ("blocks", "Blocks"),
    ("dots", "Dots"),
    ("orbit", "Orbit"),
];

#[derive(Clone, Debug, PartialEq)]
pub struct CityEntry {
    pub name: String,
    pub lat: f64,
    pub lng: f64,
    pub tz: i32,
}

pub const CITY_PRESETS: &[(&str, f64, f64, i32)] = &[
    ("Makassar, South Sulawesi", -5.1477, 119.4327, 8),
    ("Jakarta, DKI Jakarta", -6.2088, 106.8456, 7),
    ("Bandung, West Java", -6.9175, 107.6191, 7),
    ("Surabaya, East Java", -7.2575, 112.7521, 7),
    ("Yogyakarta, DIY", -7.7956, 110.3695, 7),
    ("Semarang, Central Java", -6.9667, 110.4167, 7),
    ("Medan, North Sumatra", 3.5952, 98.6722, 7),
    ("Banda Aceh, Aceh", 5.5483, 95.3238, 7),
    ("Palembang, South Sumatra", -2.9761, 104.7754, 7),
    ("Pekanbaru, Riau", 0.5071, 101.4478, 7),
    ("Padang, West Sumatra", -0.9471, 100.4172, 7),
    ("Bandar Lampung, Lampung", -5.4292, 105.2610, 7),
    ("Banjarmasin, South Kalimantan", -3.3194, 114.5908, 8),
    ("Banjarbaru, South Kalimantan", -3.4400, 114.8325, 8),
    ("Tapin / Rantau, South Kalimantan", -2.9333, 115.1333, 8),
    ("Padang Batung / HSS, South Kalimantan", -2.7903, 115.2914, 8),
    ("Kandangan / HSS, South Kalimantan", -2.7850, 115.2650, 8),
    ("Balikpapan, East Kalimantan", -1.2379, 116.8529, 8),
    ("Samarinda, East Kalimantan", -0.5022, 117.1536, 8),
    ("Pontianak, West Kalimantan", -0.0263, 109.3425, 7),
    ("Denpasar, Bali", -8.6705, 115.2126, 8),
    ("Mataram, Lombok NTB", -8.5833, 116.1167, 8),
    ("Kupang, NTT", -10.1772, 123.6070, 8),
    ("Manado, North Sulawesi", 1.4748, 124.8421, 8),
    ("Palu, Central Sulawesi", -0.8917, 119.8707, 8),
    ("Kendari, Southeast Sulawesi", -3.9985, 122.5129, 8),
    ("Ambon, Maluku", -3.6954, 128.1814, 9),
    ("Jayapura, Papua", -2.5916, 140.6690, 9),
    ("Singapore", 1.3521, 103.8198, 8),
    ("Kuala Lumpur, Malaysia", 3.1390, 101.6869, 8),
    ("Makkah, Saudi Arabia", 21.4225, 39.8262, 3),
    ("Madinah, Saudi Arabia", 24.4672, 39.6112, 3),
    ("Tokyo, Japan", 35.6762, 139.6503, 9),
    ("London, United Kingdom", 51.5072, -0.1276, 0),
];

pub const COMMON_SITE_PRESETS: [&str; 6] = [
    "youtube.com",
    "x.com",
    "instagram.com",
    "tiktok.com",
    "reddit.com",
    "facebook.com",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    Appearance,
    Session,
    PipMode,
    Sound,
    MobileSync,
    System,
}

impl SettingsTab {
    pub fn key(self) -> &'static str {
        match self {
            SettingsTab::Appearance => "appearance",
            SettingsTab::Session => "session",
            SettingsTab::PipMode => "pip",
            SettingsTab::Sound => "sound",
            SettingsTab::MobileSync => "mobile",
            SettingsTab::System => "system",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key.trim().to_ascii_lowercase().as_str() {
            "session" => SettingsTab::Session,
            "pip" => SettingsTab::PipMode,
            "sound" => SettingsTab::Sound,
            "mobile" => SettingsTab::MobileSync,
            "system" => SettingsTab::System,
            _ => SettingsTab::Appearance,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardTab {
    BlockedApps,
    RestrictedSites,
    PrayerTimes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppFilter {
    All,
    Blocked,
    Accessible,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppSort {
    LatestOpen,
    NameAsc,
    BlockedFirst,
}

impl AppSort {
    pub fn label(self) -> &'static str {
        match self {
            AppSort::LatestOpen => "Latest Open",
            AppSort::NameAsc => "Name A–Z",
            AppSort::BlockedFirst => "Blocked First",
        }
    }

    pub fn next(self) -> Self {
        match self {
            AppSort::LatestOpen => AppSort::NameAsc,
            AppSort::NameAsc => AppSort::BlockedFirst,
            AppSort::BlockedFirst => AppSort::LatestOpen,
        }
    }
}

pub struct StatsAppRow<'a> {
    pub exe_name: &'a str,
    pub secs: u32,
    pub category: &'a str,
    pub is_blocked: bool,
    #[cfg(windows)]
    #[allow(dead_code)]
    pub icon: Option<&'a ID2D1Bitmap1>,
}

pub struct RunningAppView<'a> {
    pub exe_name: &'a str,
    pub title: &'a str,
    pub blocked: bool,
    #[cfg(windows)]
    #[allow(dead_code)]
    pub icon: Option<&'a ID2D1Bitmap1>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumericEditField {
    TotalMins,
    PeriodMins,
    BreakMins,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatsPeriod {
    Today,
    Yesterday,
    Week,
    Month,
    Quarter,
}

impl StatsPeriod {
    pub fn days(self) -> usize {
        match self {
            StatsPeriod::Today | StatsPeriod::Yesterday => 1,
            StatsPeriod::Week => 7,
            StatsPeriod::Month => 30,
            StatsPeriod::Quarter => 90,
        }
    }

    pub fn end_date(self, today_date: &str) -> String {
        match self {
            StatsPeriod::Yesterday => prev_iso_date(today_date),
            _ => today_date.to_string(),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            StatsPeriod::Today => "Today",
            StatsPeriod::Yesterday => "Yesterday",
            StatsPeriod::Week => "This Week",
            StatsPeriod::Month => "This Month",
            StatsPeriod::Quarter => "3 Months",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlId {
    DragBar,
    BtnMinimize,
    BtnMaximizeRestore,
    BtnClose,
    BtnTogglePip,
    BtnTogglePipStyle,
    BtnPipStyleCard,
    BtnPipStyleCapsule,
    BtnToggleCapsuleAlbumBg,
    BtnToggleCapsuleAlbumSpin,
    BtnCapsuleAlbumOpacity,
    BtnTopToolbarSound,
    BtnTopToolbarMusic,
    #[allow(dead_code)]
    BtnTopToolbarGif,
    BtnTopToolbarAppearance,
    BtnTopToolbarPip,
    BtnOpenStats,
    BtnOpenShareCard,
    BtnShareDayToday,
    BtnShareDayYesterday,
    BtnShareCopyText,
    BtnShareCopyImage,
    BtnShareSavePng,
    BtnEditGoal,
    BtnGoalHours(u32),
    BtnHealthGoalBreaks(u32),
    BtnStatsPeriod(StatsPeriod),
    BtnHeatmapPrev,
    BtnHeatmapNext,
    BtnBlockAppFromStats(usize),
    BtnCycleAppCategory(usize),
    BtnModeFocus,
    BtnModeHealth,
    InputTotalMins,
    InputPeriodMins,
    InputBreakMins,
    BtnTotalUp,
    BtnTotalDown,
    BtnChunkDown,
    BtnChunkUp,
    BtnBreakDown,
    BtnBreakUp,
    BtnToggleSkipBreaks,
    BtnPlayPause,
    BtnReset,
    #[allow(dead_code)]
    BtnSkip,
    BtnGuardTabApps,
    BtnGuardTabSites,
    BtnGuardTabPrayer,
    BtnGuardRefreshApps,
    BtnAppSearchBox,
    BtnAppSearchClear,
    BtnAppSort,
    BtnFilterAll,
    BtnFilterBlocked,
    BtnFilterAccessible,
    GuardAppToggle(usize),
    SitePresetToggle(usize),
    SiteCustomDelete(usize),
    BtnSiteSearchBox,
    BtnSiteAdd,
    BtnSiteClear,
    BtnSettingsTab(SettingsTab),
    BtnCloseModal,
    ModalBackdrop,
    ModalSurface,
    BtnRingTheme(usize),
    BtnToggleHourglassRotate,
    BtnToggleStealthPeek,
    BtnToggleStealthTimer,
    BtnAmbientDefault,
    BtnAmbientYtMusic,
    BtnAmbientCustom,
    BtnUploadGif,
    BtnGifCircle,
    BtnGifFull,
    OpacitySlider,
    VinylSpeedSlider,
    VinylSizeSlider,
    BtnVinylSpeedPreset(usize),
    BtnVinylSizePreset(usize),
    RecentGifSelect(usize),
    RecentGifDelete(usize),
    BtnClearRecentGifs,
    AccentPreset(usize),
    BtnToggleDynamicAlbum,
    BtnToggleComplementary,
    BtnToggleMediaSync,
    BtnToggleSpotifySync,
    BtnTogglePeekingVinyl,
    BtnToggleVinylSpindle,
    BtnToggleHideTaskbarInPip,
    BtnVinylSideLeft,
    BtnVinylSideRight,
    #[allow(dead_code)]
    BtnVinylSpeedDown,
    #[allow(dead_code)]
    BtnVinylSpeedUp,
    #[allow(dead_code)]
    BtnVinylSizeDown,
    #[allow(dead_code)]
    BtnVinylSizeUp,
    BtnMediaPrev,
    BtnMediaPlayPause,
    BtnMediaNext,
    BtnMediaToggleWindow,
    BtnTogglePrayerEnabled,
    BtnToggleAutoPause,
    BtnAutoPauseThreshold,
    BtnToggleNeutralOverstay,
    BtnNeutralThreshold,
    BtnToggleNeutralSoftblock,
    BtnNeutralKeywordBox,
    BtnNeutralKeywordClear,
    BtnNeutralKeywordAdd,
    BtnNeutralKeywordReset,
    BtnNeutralKeywordRemove(usize),
    BtnToggleAutoClose,
    BtnToggleBlockAllMonitors,
    BtnToggleAutoPip,
    BtnToggleAutoPipBlur,
    BtnToggleNotifications,
    BtnToggleCountdownSound,
    BtnCycleCountdownSecs,
    BtnCycleCountdownStyle,
    BtnCycleTimerSubtitle,
    BtnToggleCompletedFormat,
    BtnPrayerPrev,
    BtnPrayerNext,
    BtnTogglePrayerBreak,
    BtnPrayerAdvanceDown,
    BtnPrayerAdvanceUp,
    BtnPrayerOffsetDown,
    BtnPrayerOffsetUp,
    BtnPrayerLocationCycle,
    BtnPrayerAutoGps,
    BtnPrayerSearchBox,
    BtnPrayerSearchClear,
    BtnPrayerSearchOnline,
    BtnPrayerCityPick(usize),
    BtnCopyMobileUrl,
    BtnOpenMobileUrl,
    BtnFocusSoundCycle,
    BtnFocusSoundTest,
    BtnFocusSoundUpload,
    BtnBreakSoundCycle,
    BtnBreakSoundTest,
    BtnBreakSoundUpload,
    BtnWarningSoundCycle,
    BtnWarningSoundTest,
    BtnWarningSoundUpload,
    BtnAmbientMasterToggle,
    BtnAmbientMuteAll,
    BtnAmbientAutoPlay,
    AmbientMasterSlider,
    BtnAmbientPreset(usize),
    BtnCustomPreset(usize),
    BtnAmbientTrackToggle(usize),
    AmbientTrackSlider(usize),
    BtnToggleMinimizeTray,
    BtnToggleLanguage,
    BtnSysResetToday,
    BtnSysClearApps,
    BtnSysClearGifs,
    BtnCheckUpdate,
    BtnGuardClearPasses,
}

#[derive(Debug, Clone, Copy)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }

    #[cfg(windows)]
    pub fn to_d2d(self) -> D2D_RECT_F {
        D2D_RECT_F {
            left: self.x,
            top: self.y,
            right: self.x + self.w,
            bottom: self.y + self.h,
        }
    }
}

pub struct HitRect {
    pub id: ControlId,
    pub rect: RectF,
}

pub struct UiLayout {
    pub card_rect: RectF,
    pub card_radius: f32,
    #[allow(dead_code)]
    pub drag_rect: RectF,
    pub gauge_cx: f32,
    pub gauge_cy: f32,
    pub gauge_radius: f32,
    pub left_card_rect: Option<RectF>,
    pub guard_list_rect: Option<RectF>,
    pub modal_rect: Option<RectF>,
    pub modal_body_rect: Option<RectF>,
    pub settings_max_scroll: f32,
    pub opacity_slider_rect: Option<RectF>,
    pub hit_rects: Vec<HitRect>,
}

impl UiLayout {
    pub fn hit_test(&self, x: f32, y: f32) -> Option<ControlId> {
        for item in self.hit_rects.iter().rev() {
            if item.rect.contains(x, y) {
                return Some(item.id);
            }
        }
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DayPeriod {
    Morning,   // 05:00 - 11:59
    Afternoon, // 12:00 - 17:59
    Night,     // 18:00 - 04:59
}

pub struct RenderView<'a> {
    pub config: &'a AppConfig,
    pub timer: &'a FocusTimer,
    #[cfg(windows)]
    pub app_icon_logo: Option<&'a ID2D1Bitmap1>,
    #[cfg(windows)]
    pub gif_anim: Option<&'a GpuAnimation>,
    pub gif_frame_index: usize,
    pub plant_sway_phase: f32,
    pub wave_phase: f32,
    pub marquee_offset: f32,
    pub ambient_playing: bool,
    pub ambient_muted: bool,
    #[cfg(windows)]
    pub cover_bitmap: Option<&'a ID2D1Bitmap1>,
    pub in_card_vinyl_angle: f32,
    pub track: Option<&'a TrackInfo>,
    pub playback: PlaybackState,
    pub ytmpx_connected: bool,
    pub effective_accent: &'a str,
    pub ends_at_text: &'a str,
    pub ends_at_period: DayPeriod,
    pub guard_tab: GuardTab,
    pub app_filter: AppFilter,
    pub app_sort: AppSort,
    pub search_query: &'a str,
    pub search_focused: bool,
    pub running_apps: &'a [RunningAppView<'a>],
    pub app_scroll: usize,
    pub total_matching_apps: usize,
    pub settings_tab: Option<SettingsTab>,
    pub settings_scroll: f32,
    pub show_ambient_mixer: bool,
    pub show_pip_gif_drawer: bool,
    pub hovered: Option<ControlId>,
    pub active_num_edit: Option<(NumericEditField, &'a str)>,
    #[allow(dead_code)]
    pub status_hint: Option<&'a str>,
    pub daily_completed_mins: u32,
    pub yesterday_mins: u32,
    pub streak_days: u32,
    pub stats: &'a DailyStats,
    pub today_date: &'a str,
    pub cur_hour: usize,
    pub show_stats_modal: bool,
    pub show_share_modal: bool,
    pub share_yesterday: bool,
    pub show_goal_modal: bool,
    pub show_prayer_modal: bool,
    pub prayer_search_query: &'a str,
    pub prayer_search_focused: bool,
    pub prayer_city_results: &'a [CityEntry],
    pub prayer_loc_busy: bool,
    pub prayer_loc_status: Option<&'a str>,
    pub stats_period: StatsPeriod,
    pub heatmap_offset_months: usize,
    pub stats_apps: &'a [StatsAppRow<'a>],
    #[cfg(windows)]
    pub app_icons_map: &'a HashMap<String, ID2D1Bitmap1>,
    pub cursor_dip: Option<(f32, f32)>,
    pub next_prayer_label: &'a str,
    pub local_clock_text: &'a str,
    pub local_date_text: &'a str,
    pub prayer_view_idx: Option<usize>,
    pub prayer_times: &'a [NamedPrayer],
    pub bridge_port: u16,
    pub lan_ip: &'a str,
    pub qr_matrix: Option<&'a QrMatrix>,
    pub active_exe: &'a str,
    pub active_domain: &'a str,
    pub active_pass_count: usize,
    pub site_input_focused: bool,
    pub site_input_query: &'a str,
    pub site_scroll: usize,
    pub keyword_input_focused: bool,
    pub keyword_input_query: &'a str,
    pub block_countdown_sec: Option<u8>,
    pub is_auto_paused: bool,
    pub completed_spin_deg: f32,
    #[allow(dead_code)]
    pub guard_refresh_spin_deg: f32,
    pub update_status: &'a crate::updater::UpdateStatus,
}

impl<'a> RenderView<'a> {
    pub(super) fn has_cover(&self) -> bool {
        #[cfg(windows)]
        {
            self.cover_bitmap.is_some()
        }
        #[cfg(not(windows))]
        {
            false
        }
    }

    pub(super) fn has_gif(&self) -> bool {
        #[cfg(windows)]
        {
            self.gif_anim.is_some_and(|a| !a.frames.is_empty())
        }
        #[cfg(not(windows))]
        {
            false
        }
    }
}

pub struct LayoutQuery<'a> {
    pub w: f32,
    pub h: f32,
    pub config: &'a AppConfig,
    pub guard_tab: GuardTab,
    pub visible_app_rows: usize,
    pub site_rows: usize,
    pub site_scroll: usize,
    pub settings_tab: Option<SettingsTab>,
    pub settings_scroll: f32,
    pub show_ambient_mixer: bool,
    pub show_stats_modal: bool,
    pub show_share_modal: bool,
    pub show_goal_modal: bool,
    pub show_prayer_modal: bool,
    pub prayer_city_rows: usize,
    pub stats_app_rows: usize,
    pub show_pip_drawer: bool,
    pub has_track: bool,
    pub phase: SessionPhase,
}
