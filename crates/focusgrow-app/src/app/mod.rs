mod actions;
mod guard_sync;
mod media;
mod platform;
mod prayer_loc;
mod render;
mod state;
mod tick;
mod window;

use windows::Win32::UI::WindowsAndMessaging::WM_APP;

pub(crate) use window::run_app;

pub(super) const APP_ICON_PNG: &[u8] = include_bytes!("../../../../ui/icon.png");

pub(super) const WM_GIF_LOADED: u32 = WM_APP + 15;
pub(super) const WM_PRAYER_LOC_EVENT: u32 = WM_APP + 16;

pub(super) const TIMER_SEC_ID: usize = 1;
pub(super) const TIMER_GIF_ID: usize = 2;
pub(super) const TIMER_VINYL_ID: usize = 3;
pub(super) const TIMER_IDLE_HEARTBEAT_ID: usize = 4;
pub(super) const TIMER_DEFERRED_INIT_ID: usize = 5;

#[cfg(test)]
mod tests {
    use super::platform::compute_end_time;
    use crate::ui::DayPeriod;

    #[test]
    fn computes_wraparound_end_time_correctly() {
        assert_eq!(compute_end_time(14, 10, 0, 6 * 3600 + 55 * 60), ("21:05".to_string(), DayPeriod::Night));
        assert_eq!(compute_end_time(23, 30, 0, 45 * 60), ("00:15 (+1d)".to_string(), DayPeriod::Night));
        assert_eq!(compute_end_time(7, 0, 0, 2 * 3600), ("09:00".to_string(), DayPeriod::Morning));
        assert_eq!(compute_end_time(12, 0, 0, 3 * 3600), ("15:00".to_string(), DayPeriod::Afternoon));
    }
}
