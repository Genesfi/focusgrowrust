use serde::Serialize;

use crate::prayer::PrayerManager;
use crate::stats::DailyStats;
use crate::{AppConfig, FocusTimer, SessionPhase};

const SYSTEM_WHITELIST: &[&str] = &[
    "focusgrow.exe",
    "focusgrow-app.exe",
    "focusgrow_app.exe",
    "explorer.exe",
    "msedgewebview2.exe",
    "photos.exe",
    "microsoft.photos.exe",
    "openwith.exe",
    "pickerhost.exe",
    "snippingtool.exe",
    "screenclippinghost.exe",
    "screensketch.exe",
    "applicationframehost.exe",
    "taskmgr.exe",
    "dwm.exe",
    "searchhost.exe",
    "shellexperiencehost.exe",
    "systemsettings.exe",
    "textinputhost.exe",
];

const BROWSER_WHITELIST: &[&str] = &[
    "chrome.exe",
    "msedge.exe",
    "brave.exe",
    "firefox.exe",
    "opera.exe",
    "vivaldi.exe",
    "arc.exe",
    "whale.exe",
];

/// Compares an incoming domain against a restricted pattern (e.g. "x.com", "youtube.com").
///
/// Matches:
/// - Exact matches (e.g. "x.com" == "x.com", "www.x.com" == "x.com")
/// - Subdomains (e.g. "mobile.x.com" or "sub.x.com")
///
/// Does NOT match:
/// - Partial substring names (e.g. "netflix.com" must NEVER match "x.com", "dropbox.com" must NOT match "box.com")
/// - Exempted services (e.g. "music.youtube.com" is never blocked by "youtube.com")
pub fn domain_matches(domain: &str, pattern: &str) -> bool {
    let d = domain.trim().to_ascii_lowercase();
    let p = pattern.trim().to_ascii_lowercase();
    if d.is_empty() || p.is_empty() {
        return false;
    }
    // YouTube Music exemption: music.youtube.com is an audio productivity app, NEVER treat as youtube.com
    if (d == "music.youtube.com" || d.ends_with(".music.youtube.com"))
        && (p == "youtube.com" || p == "www.youtube.com")
    {
        return false;
    }
    let d_clean = d.strip_prefix("www.").unwrap_or(&d);
    let p_clean = p.strip_prefix("www.").unwrap_or(&p);
    d_clean == p_clean || d_clean.ends_with(&format!(".{p_clean}"))
}

pub fn is_browser_exe(exe_name: &str) -> bool {
    let low = exe_name.trim().to_ascii_lowercase();
    BROWSER_WHITELIST.iter().any(|b| *b == low)
}

pub fn is_short_video_url(url: &str, domain: &str) -> bool {
    let url_low = url.trim().to_ascii_lowercase();
    let dom_low = domain.trim().to_ascii_lowercase();
    (domain_matches(&dom_low, "youtube.com") || url_low.contains("youtube.com/"))
        && url_low.contains("/shorts/")
}

fn contains_word_boundary(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    let bytes = haystack.as_bytes();
    let mut start = 0;
    while let Some(rel) = haystack[start..].find(needle) {
        let idx = start + rel;
        let end = idx + needle.len();
        let left_ok = idx == 0 || !bytes[idx - 1].is_ascii_alphanumeric();
        let right_ok = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
        if left_ok && right_ok {
            return true;
        }
        start = idx + 1;
    }
    false
}

/// Returns `true` when an active browser tab's URL, domain, or title matches one of the user's
/// productive/research keywords (e.g. `tutorial`, `mv`, `pinterest.com`, `tbm=isch`).
/// Explicitly rejects YouTube Shorts (`/shorts/`).
pub fn browser_tab_matches_productive_keywords(
    url: &str,
    domain: &str,
    title: &str,
    keywords: &[String],
) -> bool {
    if keywords.is_empty() || is_short_video_url(url, domain) {
        return false;
    }
    let url_low = url.trim().to_ascii_lowercase();
    let dom_low = domain.trim().to_ascii_lowercase();
    let title_low = title.trim().to_ascii_lowercase();
    if url_low.is_empty() && dom_low.is_empty() && title_low.is_empty() {
        return false;
    }
    let url_norm = url_low.replace("%20", " ").replace('+', " ");

    for raw_kw in keywords {
        let kw = raw_kw.trim().to_ascii_lowercase();
        if kw.is_empty() {
            continue;
        }
        if kw.contains('.') && !kw.contains(' ') {
            if (!dom_low.is_empty() && domain_matches(&dom_low, &kw))
                || url_low.contains(&kw)
                || title_low.contains(&kw)
            {
                return true;
            }
        } else if kw.contains('=') || kw.contains('/') || kw.contains('?') || kw.contains(':') {
            if url_low.contains(&kw) || title_low.contains(&kw) {
                return true;
            }
        } else if kw.chars().count() <= 3 {
            if contains_word_boundary(&title_low, &kw) || contains_word_boundary(&url_norm, &kw) {
                return true;
            }
        } else if title_low.contains(&kw) || url_norm.contains(&kw) {
            return true;
        }
    }
    false
}

#[derive(Debug, Clone, Serialize)]
pub struct RestrictedSiteState {
    pub domain: String,
    pub max_passes_per_session: u32,
    pub used_passes_this_session: u32,
    pub pass_remaining_sec: u32,
}

#[derive(Debug, Clone)]
pub struct GuardState {
    pub restricted_sites: Vec<RestrictedSiteState>,
    pub blacklist_apps: Vec<String>,
    pub active_domain: String,
    pub active_url: String,
    pub active_exe: String,
    pub active_title: String,
}

impl GuardState {
    pub fn from_config(config: &AppConfig) -> Self {
        let restricted_sites = config
            .restricted_sites
            .iter()
            .map(|d| RestrictedSiteState {
                domain: d.to_ascii_lowercase(),
                max_passes_per_session: 2,
                used_passes_this_session: 0,
                pass_remaining_sec: 0,
            })
            .collect();

        Self {
            restricted_sites,
            blacklist_apps: config
                .blacklist_apps
                .iter()
                .map(|s| s.to_ascii_lowercase())
                .collect(),
            active_domain: String::new(),
            active_url: String::new(),
            active_exe: String::new(),
            active_title: String::new(),
        }
    }

    pub fn sync_from_config(&mut self, config: &AppConfig) {
        self.blacklist_apps = config
            .blacklist_apps
            .iter()
            .map(|s| s.to_ascii_lowercase())
            .collect();
        self.restricted_sites = config
            .restricted_sites
            .iter()
            .map(|d| {
                let low = d.to_ascii_lowercase();
                if let Some(existing) = self.restricted_sites.iter().find(|s| s.domain == low) {
                    existing.clone()
                } else {
                    RestrictedSiteState {
                        domain: low,
                        max_passes_per_session: 2,
                        used_passes_this_session: 0,
                        pass_remaining_sec: 0,
                    }
                }
            })
            .collect();
    }

    pub fn reset_session_passes(&mut self) {
        for site in &mut self.restricted_sites {
            site.used_passes_this_session = 0;
            site.pass_remaining_sec = 0;
        }
    }

    pub fn tick_passes_one_second(&mut self) {
        for site in &mut self.restricted_sites {
            if site.pass_remaining_sec > 0 {
                site.pass_remaining_sec -= 1;
            }
        }
    }

    pub fn grant_temporary_pass(&mut self, domain: &str, minutes: u32) -> bool {
        let low = domain.trim().to_ascii_lowercase();
        if low.is_empty() {
            return false;
        }
        let secs = minutes.clamp(1, 30) * 60;
        for site in &mut self.restricted_sites {
            if domain_matches(&low, &site.domain) {
                if site.used_passes_this_session >= site.max_passes_per_session {
                    return false;
                }
                site.used_passes_this_session += 1;
                site.pass_remaining_sec = secs;
                return true;
            }
        }
        false
    }

    pub fn is_domain_blocked(&self, domain_or_title: &str, timer: &FocusTimer) -> Option<&RestrictedSiteState> {
        if domain_or_title.is_empty() || timer.phase() != SessionPhase::Focusing || timer.is_paused() {
            return None;
        }
        let low = domain_or_title.trim().to_ascii_lowercase();
        for site in &self.restricted_sites {
            let matches = domain_matches(&low, &site.domain);
            if matches && site.pass_remaining_sec == 0 {
                return Some(site);
            }
        }
        None
    }

    pub fn is_exe_blacklisted(&self, exe_name: &str, timer: &FocusTimer) -> bool {
        self.is_app_blacklisted(exe_name, "", timer)
    }

    pub fn is_app_blacklisted(&self, exe_name: &str, window_title: &str, timer: &FocusTimer) -> bool {
        if (exe_name.is_empty() && window_title.is_empty())
            || timer.phase() != SessionPhase::Focusing
            || timer.is_paused()
        {
            return false;
        }
        let low_exe = exe_name.trim().to_ascii_lowercase();
        let low_title = window_title.trim().to_ascii_lowercase();
        if low_exe == "focusgrow.exe" || low_exe == "focusgrow-app.exe" {
            return false;
        }
        if SYSTEM_WHITELIST.iter().any(|w| *w == low_exe)
            || BROWSER_WHITELIST.iter().any(|b| *b == low_exe)
        {
            return false;
        }
        self.blacklist_apps.iter().any(|b| {
            let item = b.trim();
            !item.is_empty() && (low_exe == item || (!low_title.is_empty() && low_title.contains(item)))
        })
    }

    /// Builds a JSON payload compatible with FocusGrow's HTTP `GET /state` contract on `:8766`.
    pub fn build_state_json(
        &self,
        config: &AppConfig,
        timer: &FocusTimer,
        stats: &DailyStats,
        today_date: &str,
        year: i32,
        month: i32,
        day: i32,
        cur_hour: f64,
        is_auto_paused: bool,
    ) -> String {
        let pm = PrayerManager::new(config.prayer_lat, config.prayer_lng, config.prayer_tz);
        let times = pm.calculate(year, month, day);
        let (next_name, next_hr, sec_to_next) = pm.next_prayer(year, month, day, cur_hour);

        let state_str = match timer.phase() {
            SessionPhase::Idle => "idle",
            SessionPhase::Focusing => "focusing",
            SessionPhase::Resting => "resting",
        };

        let active_passes: Vec<serde_json::Value> = self
            .restricted_sites
            .iter()
            .map(|s| {
                let passes_left = s
                    .max_passes_per_session
                    .saturating_sub(s.used_passes_this_session);
                serde_json::json!({
                    "domain": s.domain,
                    "remainingSec": s.pass_remaining_sec,
                    "passesLeft": passes_left,
                })
            })
            .collect();

        let restricted: Vec<&str> = self
            .restricted_sites
            .iter()
            .map(|s| s.domain.as_str())
            .collect();

        serde_json::json!({
            "state": state_str,
            "date": today_date,
            "remainingSec": timer.remaining_sec(),
            "maxPeriodSec": timer.total_phase_sec(),
            "formattedTime": timer.formatted_time(),
            "isPaused": timer.is_paused(),
            "isAutoPaused": is_auto_paused,
            "currentPeriod": timer.current_period(),
            "totalPeriods": timer.total_periods(),
            "completedMinutes": stats.completed_minutes_today,
            "dailyGoalHours": config.daily_goal_minutes / 60,
            "yesterdayHours": ((stats.yesterday_minutes as f64 / 60.0) * 10.0).round() / 10.0,
            "streakDays": stats.streak_days,
            "isHealthMode": config.is_health_mode,
            "skipBreaks": config.skip_breaks,
            "activeExe": self.active_exe,
            "activeDomain": self.active_domain,
            "prayer": {
                "enabled": config.prayer_enabled,
                "nextName": next_name,
                "nextTime": PrayerManager::format_hhmm(next_hr),
                "secToNext": sec_to_next,
                "allTimes": [
                    { "name": "Subuh", "time": PrayerManager::format_hhmm(times.subuh) },
                    { "name": "Dhuha", "time": PrayerManager::format_hhmm(times.dhuha) },
                    { "name": "Dzuhur", "time": PrayerManager::format_hhmm(times.dzuhur) },
                    { "name": "Ashar", "time": PrayerManager::format_hhmm(times.ashar) },
                    { "name": "Maghrib", "time": PrayerManager::format_hhmm(times.maghrib) },
                    { "name": "Isya", "time": PrayerManager::format_hhmm(times.isya) },
                ],
            },
            "activePasses": active_passes,
            "restrictedSites": restricted,
            "productiveKeywords": config.productive_browser_keywords,
        })
        .to_string()
    }
}

/// Outcome of advancing neutral-app overstay tracking by one second during active focus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NeutralOverstayEvent {
    None,
    CheckIn1x { app: String, mins: u32 },
    SoftBlock2x { app: String, mins: u32 },
    Recovered,
}

/// Continuous productive focus time required to reset an active neutral soft-block (2 minutes).
pub const NEUTRAL_PRODUCTIVE_RESET_SECS: u32 = 2 * 60;
/// Continuous productive focus time before soft-block that clears accumulated neutral time (1 minute).
pub const NEUTRAL_PREBLOCK_RESET_SECS: u32 = 60;
/// Snooze duration granted when dismissing a neutral soft-block overlay (5 minutes).
pub const NEUTRAL_SNOOZE_SECS: u32 = 5 * 60;
/// Maximum `[Esc]` snoozes permitted before requiring sustained productive focus.
pub const NEUTRAL_MAX_SNOOZES: u32 = 2;

/// Tracks continuous neutral-app usage during active Productive Focus sessions only.
/// Fires a 1x check-in reminder at `neutral_overstay_mins` and escalates to a 2x
/// notification + optional soft-block at `2 * neutral_overstay_mins`.
#[derive(Debug, Default, Clone)]
pub struct NeutralOverstayTracker {
    continuous_neutral_sec: u32,
    continuous_productive_sec: u32,
    warned_1x: bool,
    triggered_2x: bool,
    pub snoozes_used: u32,
    pub snooze_remaining_sec: u32,
    pub softblock_active: bool,
    pub softblock_app: Option<String>,
}

impl NeutralOverstayTracker {
    pub fn reset(&mut self) {
        self.continuous_neutral_sec = 0;
        self.continuous_productive_sec = 0;
        self.warned_1x = false;
        self.triggered_2x = false;
        self.snoozes_used = 0;
        self.snooze_remaining_sec = 0;
        self.softblock_active = false;
        self.softblock_app = None;
    }

    pub fn snoozes_remaining(&self) -> u32 {
        NEUTRAL_MAX_SNOOZES.saturating_sub(self.snoozes_used)
    }

    /// Snoozes an active soft-block overlay (`[Esc]`) for 5 minutes (up to `NEUTRAL_MAX_SNOOZES`).
    /// Returns `false` if all snoozes are exhausted and sustained productive focus is required.
    pub fn dismiss_softblock(&mut self) -> bool {
        if !self.softblock_active || self.snoozes_used >= NEUTRAL_MAX_SNOOZES {
            return false;
        }
        self.snoozes_used += 1;
        self.softblock_active = false;
        self.softblock_app = None;
        self.snooze_remaining_sec = NEUTRAL_SNOOZE_SECS;
        true
    }

    pub fn should_show_overlay(
        &self,
        in_productive_focus: bool,
        config: &AppConfig,
        active_exe: &str,
    ) -> bool {
        self.should_show_overlay_with_browser_context(
            in_productive_focus,
            config,
            active_exe,
            "",
            "",
            "",
        )
    }

    pub fn should_show_overlay_with_browser_context(
        &self,
        in_productive_focus: bool,
        config: &AppConfig,
        active_exe: &str,
        active_url: &str,
        active_domain: &str,
        active_title: &str,
    ) -> bool {
        self.softblock_active
            && in_productive_focus
            && config.neutral_overstay_enabled
            && config.neutral_softblock_enabled
            && effective_app_category(config, active_exe, active_url, active_domain, active_title)
                != "productive"
    }

    pub fn tick_one_second(
        &mut self,
        in_productive_focus: bool,
        config: &AppConfig,
        active_exe: &str,
    ) -> NeutralOverstayEvent {
        self.tick_one_second_with_browser_context(
            in_productive_focus,
            config,
            active_exe,
            "",
            "",
            "",
        )
    }

    pub fn tick_one_second_with_browser_context(
        &mut self,
        in_productive_focus: bool,
        config: &AppConfig,
        active_exe: &str,
        active_url: &str,
        active_domain: &str,
        active_title: &str,
    ) -> NeutralOverstayEvent {
        if !in_productive_focus || !config.neutral_overstay_enabled {
            self.reset();
            return NeutralOverstayEvent::None;
        }

        let clean = active_exe.trim();
        let lower = clean.to_ascii_lowercase();
        if lower.is_empty()
            || lower == "focusgrow.exe"
            || lower == "focusgrow_app.exe"
            || lower == "focusgrow-app.exe"
            || SYSTEM_WHITELIST.iter().any(|w| *w == lower)
        {
            return NeutralOverstayEvent::None;
        }

        match effective_app_category(config, clean, active_url, active_domain, active_title) {
            "productive" => {
                let was_softblocked = self.softblock_active;
                self.continuous_productive_sec = self.continuous_productive_sec.saturating_add(1);
                if was_softblocked {
                    if self.continuous_productive_sec >= NEUTRAL_PRODUCTIVE_RESET_SECS {
                        self.reset();
                        return NeutralOverstayEvent::Recovered;
                    }
                } else if self.continuous_productive_sec >= NEUTRAL_PREBLOCK_RESET_SECS {
                    self.reset();
                }
                NeutralOverstayEvent::None
            }
            "neutral" => {
                self.continuous_productive_sec = 0;
                if self.softblock_active {
                    return NeutralOverstayEvent::None;
                }
                if self.snooze_remaining_sec > 0 {
                    self.snooze_remaining_sec -= 1;
                    if self.snooze_remaining_sec == 0 {
                        if config.neutral_softblock_enabled {
                            self.softblock_active = true;
                            self.softblock_app = Some(clean.to_string());
                        }
                        return NeutralOverstayEvent::SoftBlock2x {
                            app: clean.to_string(),
                            mins: NEUTRAL_SNOOZE_SECS / 60,
                        };
                    }
                    return NeutralOverstayEvent::None;
                }
                self.continuous_neutral_sec = self.continuous_neutral_sec.saturating_add(1);
                let mins = config.neutral_overstay_mins.clamp(2, 120);
                let interval_sec = mins * 60;
                if !self.warned_1x && self.continuous_neutral_sec >= interval_sec {
                    self.warned_1x = true;
                    return NeutralOverstayEvent::CheckIn1x {
                        app: clean.to_string(),
                        mins,
                    };
                }
                if !self.triggered_2x && self.continuous_neutral_sec >= interval_sec.saturating_mul(2)
                {
                    self.triggered_2x = true;
                    if config.neutral_softblock_enabled {
                        self.softblock_active = true;
                        self.softblock_app = Some(clean.to_string());
                    }
                    return NeutralOverstayEvent::SoftBlock2x {
                        app: clean.to_string(),
                        mins: mins * 2,
                    };
                }
                NeutralOverstayEvent::None
            }
            _ => NeutralOverstayEvent::None,
        }
    }
}

pub fn effective_app_category(
    config: &AppConfig,
    exe_name: &str,
    browser_url: &str,
    browser_domain: &str,
    browser_title: &str,
) -> &'static str {
    let base = config.app_category(exe_name);
    if base == "neutral"
        && is_browser_exe(exe_name)
        && browser_tab_matches_productive_keywords(
            browser_url,
            browser_domain,
            browser_title,
            &config.productive_browser_keywords,
        )
    {
        return "productive";
    }
    base
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn domain_matching_does_not_false_positive_on_substrings() {
        assert!(!domain_matches("netflix.com", "x.com"));
        assert!(!domain_matches("www.netflix.com", "x.com"));
        assert!(!domain_matches("dropbox.com", "box.com"));
        assert!(!domain_matches("music.youtube.com", "youtube.com"));

        assert!(domain_matches("x.com", "x.com"));
        assert!(domain_matches("www.x.com", "x.com"));
        assert!(domain_matches("mobile.x.com", "x.com"));
        assert!(domain_matches("youtube.com", "youtube.com"));
        assert!(domain_matches("www.youtube.com", "youtube.com"));
        assert!(domain_matches("m.youtube.com", "youtube.com"));
    }

    #[test]
    fn domain_blocking_respects_focus_phase_and_temporary_pass() {
        let cfg = AppConfig::default();
        let mut guard = GuardState::from_config(&cfg);
        let mut timer = FocusTimer::new(60, 25, 5, false);

        // Idle -> not blocked
        assert!(guard.is_domain_blocked("youtube.com", &timer).is_none());

        timer.start(Instant::now());
        assert!(guard.is_domain_blocked("youtube.com", &timer).is_some());

        // Grant pass #1
        assert!(guard.grant_temporary_pass("youtube.com", 5));
        assert!(guard.is_domain_blocked("youtube.com", &timer).is_none());

        // Exhaust remaining pass duration
        for _ in 0..300 {
            guard.tick_passes_one_second();
        }
        assert!(guard.is_domain_blocked("youtube.com", &timer).is_some());

        // Grant pass #2 (max)
        assert!(guard.grant_temporary_pass("youtube.com", 5));
        for _ in 0..300 {
            guard.tick_passes_one_second();
        }
        // Pass #3 should be rejected
        assert!(!guard.grant_temporary_pass("youtube.com", 5));
    }

    #[test]
    fn system_whitelist_is_never_blacklisted() {
        let mut cfg = AppConfig::default();
        cfg.blacklist_apps.push("explorer.exe".into());
        cfg.blacklist_apps.push("discord.exe".into());
        let guard = GuardState::from_config(&cfg);
        let mut timer = FocusTimer::new(60, 25, 5, false);
        timer.start(Instant::now());

        assert!(!guard.is_exe_blacklisted("explorer.exe", &timer));
        assert!(guard.is_exe_blacklisted("Discord.exe", &timer));
    }

    #[test]
    fn neutral_overstay_triggers_1x_checkin_2x_softblock_and_productive_reset() {
        let mut cfg = AppConfig::default();
        cfg.neutral_overstay_enabled = true;
        cfg.neutral_overstay_mins = 5; // 300s 1x, 600s 2x
        cfg.neutral_softblock_enabled = true;

        let mut tracker = NeutralOverstayTracker::default();

        // Not in productive focus (e.g. Posture Guard or Idle) -> never accumulates
        for _ in 0..700 {
            assert_eq!(
                tracker.tick_one_second(false, &cfg, "msedge.exe"),
                NeutralOverstayEvent::None
            );
        }
        assert!(!tracker.softblock_active);

        // 1x Check-in at second 300 (5m)
        for _ in 0..299 {
            assert_eq!(
                tracker.tick_one_second(true, &cfg, "msedge.exe"),
                NeutralOverstayEvent::None
            );
        }
        assert_eq!(
            tracker.tick_one_second(true, &cfg, "msedge.exe"),
            NeutralOverstayEvent::CheckIn1x {
                app: "msedge.exe".to_string(),
                mins: 5,
            }
        );

        // FocusGrow UI clicks shouldn't disrupt or advance streak
        assert_eq!(
            tracker.tick_one_second(true, &cfg, "FocusGrow.exe"),
            NeutralOverstayEvent::None
        );

        // 2x Soft-Block at second 600 (10m)
        for _ in 0..299 {
            assert_eq!(
                tracker.tick_one_second(true, &cfg, "msedge.exe"),
                NeutralOverstayEvent::None
            );
        }
        assert_eq!(
            tracker.tick_one_second(true, &cfg, "msedge.exe"),
            NeutralOverstayEvent::SoftBlock2x {
                app: "msedge.exe".to_string(),
                mins: 10,
            }
        );
        assert!(tracker.softblock_active);
        assert!(tracker.should_show_overlay(true, &cfg, "msedge.exe"));

        // Switching briefly (<120s / 2m) to a productive app hides overlay temporarily
        assert!(!tracker.should_show_overlay(true, &cfg, "Code.exe"));
        for _ in 0..119 {
            assert_eq!(
                tracker.tick_one_second(true, &cfg, "Code.exe"),
                NeutralOverstayEvent::None
            );
        }
        assert!(tracker.softblock_active);
        // Returning to neutral app before completing 2m productive work re-shows overlay immediately
        assert!(tracker.should_show_overlay(true, &cfg, "msedge.exe"));
        // Neutral tick resets productive streak
        assert_eq!(
            tracker.tick_one_second(true, &cfg, "msedge.exe"),
            NeutralOverstayEvent::None
        );

        // Completing 2 continuous minutes (120s) on a productive app clears the block and fires Recovered
        for _ in 0..119 {
            assert_eq!(
                tracker.tick_one_second(true, &cfg, "Code.exe"),
                NeutralOverstayEvent::None
            );
        }
        assert_eq!(
            tracker.tick_one_second(true, &cfg, "Code.exe"),
            NeutralOverstayEvent::Recovered
        );
        assert!(!tracker.softblock_active);
        assert!(!tracker.should_show_overlay(true, &cfg, "msedge.exe"));

        // Snoozing grants 5m (max 2x), then locks Esc until 2m sustained productive focus
        for _ in 0..600 {
            tracker.tick_one_second(true, &cfg, "msedge.exe");
        }
        assert!(tracker.softblock_active);
        assert_eq!(tracker.snoozes_remaining(), 2);

        // 1st Esc snooze -> 5m grace, then re-blocks if still on neutral
        assert!(tracker.dismiss_softblock());
        assert_eq!(tracker.snoozes_remaining(), 1);
        assert!(!tracker.softblock_active);
        assert!(!tracker.should_show_overlay(true, &cfg, "msedge.exe"));
        for _ in 0..(NEUTRAL_SNOOZE_SECS - 1) {
            assert_eq!(
                tracker.tick_one_second(true, &cfg, "msedge.exe"),
                NeutralOverstayEvent::None
            );
        }
        assert_eq!(
            tracker.tick_one_second(true, &cfg, "msedge.exe"),
            NeutralOverstayEvent::SoftBlock2x {
                app: "msedge.exe".to_string(),
                mins: 5,
            }
        );
        assert!(tracker.softblock_active);

        // 2nd Esc snooze -> 5m grace, then re-blocks with 0 snoozes left
        assert!(tracker.dismiss_softblock());
        assert_eq!(tracker.snoozes_remaining(), 0);
        for _ in 0..(NEUTRAL_SNOOZE_SECS - 1) {
            tracker.tick_one_second(true, &cfg, "msedge.exe");
        }
        tracker.tick_one_second(true, &cfg, "msedge.exe");
        assert!(tracker.softblock_active);

        // 3rd Esc attempt fails -> must complete 2m productive focus
        assert!(!tracker.dismiss_softblock());
        assert!(tracker.softblock_active);
        for _ in 0..(NEUTRAL_PRODUCTIVE_RESET_SECS - 1) {
            tracker.tick_one_second(true, &cfg, "Code.exe");
        }
        assert_eq!(
            tracker.tick_one_second(true, &cfg, "Code.exe"),
            NeutralOverstayEvent::Recovered
        );
        assert_eq!(tracker.snoozes_remaining(), NEUTRAL_MAX_SNOOZES);
    }

    #[test]
    fn productive_browser_keywords_match_references_and_reject_shorts_or_substrings() {
        let keywords = vec![
            "tutorial".to_string(),
            "mv".to_string(),
            "pinterest.com".to_string(),
            "tbm=isch".to_string(),
        ];

        assert!(browser_tab_matches_productive_keywords(
            "https://www.youtube.com/watch?v=123",
            "youtube.com",
            "After Effects Motion Tutorial - YouTube",
            &keywords
        ));
        assert!(browser_tab_matches_productive_keywords(
            "https://www.youtube.com/results?search_query=mv+reference",
            "youtube.com",
            "mv reference - YouTube",
            &keywords
        ));
        assert!(browser_tab_matches_productive_keywords(
            "https://www.pinterest.com/pin/12345/",
            "pinterest.com",
            "Character Pose Reference",
            &keywords
        ));
        assert!(browser_tab_matches_productive_keywords(
            "https://www.google.com/search?q=cyberpunk+city&tbm=isch",
            "google.com",
            "cyberpunk city - Google Search",
            &keywords
        ));

        // Short keyword "mv" must NOT match "remove"
        assert!(!browser_tab_matches_productive_keywords(
            "https://example.com/how-to-remove-watermark",
            "example.com",
            "How to remove watermark",
            &keywords
        ));

        // YouTube Shorts must NEVER count as productive even with matching title
        assert!(!browser_tab_matches_productive_keywords(
            "https://www.youtube.com/shorts/abcdef123",
            "youtube.com",
            "Quick 3D Tutorial #shorts",
            &keywords
        ));
    }

    #[test]
    fn browser_productive_tab_prevents_overstay_and_resets_neutral_streak() {
        let mut cfg = AppConfig::default();
        cfg.neutral_overstay_enabled = true;
        cfg.neutral_overstay_mins = 5;
        cfg.neutral_softblock_enabled = true;
        cfg.productive_browser_keywords = vec!["tutorial".to_string(), "pinterest.com".to_string()];

        let mut tracker = NeutralOverstayTracker::default();

        // Watching a tutorial on YouTube in chrome.exe counts as productive -> no check-in
        for _ in 0..700 {
            assert_eq!(
                tracker.tick_one_second_with_browser_context(
                    true,
                    &cfg,
                    "chrome.exe",
                    "https://www.youtube.com/watch?v=abc",
                    "youtube.com",
                    "Rust Async Tutorial - YouTube"
                ),
                NeutralOverstayEvent::None
            );
        }
        assert!(!tracker.softblock_active);

        // Switching to a neutral page for 290s, then researching on Pinterest for 60s resets streak
        for _ in 0..290 {
            tracker.tick_one_second_with_browser_context(
                true,
                &cfg,
                "chrome.exe",
                "https://news.ycombinator.com/",
                "news.ycombinator.com",
                "Hacker News",
            );
        }
        for _ in 0..NEUTRAL_PREBLOCK_RESET_SECS {
            tracker.tick_one_second_with_browser_context(
                true,
                &cfg,
                "chrome.exe",
                "https://www.pinterest.com/search/pins/?q=ui",
                "pinterest.com",
                "UI Layout Ideas",
            );
        }
        // Returning to neutral starts fresh -> 20s later should NOT trigger 1x check-in
        for _ in 0..20 {
            assert_eq!(
                tracker.tick_one_second_with_browser_context(
                    true,
                    &cfg,
                    "chrome.exe",
                    "https://news.ycombinator.com/",
                    "news.ycombinator.com",
                    "Hacker News"
                ),
                NeutralOverstayEvent::None
            );
        }
    }
}

