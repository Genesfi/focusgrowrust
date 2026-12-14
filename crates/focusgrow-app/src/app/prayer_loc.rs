use focusgrow_core::PrayerManager;
use std::sync::mpsc;
use windows::Win32::Foundation::{
    HWND, LPARAM, WPARAM,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::ui::{
    CityEntry, CITY_PRESETS,
};
use super::platform::{infer_timezone_from_coords, local_date_and_hour};
use super::state::{AppState, PrayerLocMsg};
use super::WM_PRAYER_LOC_EVENT;

impl AppState {
    pub(super) fn refresh_prayer_schedule(&mut self) {
        let (today, year, month, day, cur_hour) = local_date_and_hour();
        if self.prayer_date != today || self.prayer_times.is_empty() {
            self.prayer_times = self.prayer_mgr.list(year, month, day);
            self.prayer_date = today.clone();
        }
        if !self.config.prayer_enabled {
            self.next_prayer_label = String::new();
            self.next_prayer_name.clear();
            self.next_prayer_secs = u32::MAX;
            return;
        }
        let (name, _h, secs_left) = self.prayer_mgr.next_prayer(year, month, day, cur_hour);
        self.next_prayer_name = name.to_string();
        self.next_prayer_secs = secs_left;
        let mins_left = (secs_left + 59) / 60;
        let hhmm = self
            .prayer_times
            .iter()
            .find(|p| p.name == name)
            .map(|p| p.formatted.as_str())
            .unwrap_or("");
        if mins_left >= 60 {
            self.next_prayer_label = format!("{name} {hhmm} ({}h {}m)", mins_left / 60, mins_left % 60);
        } else {
            self.next_prayer_label = format!("{name} {hhmm} ({mins_left}m)");
        }
    }

    pub(super) fn rebuild_prayer_mgr(&mut self) {
        self.prayer_mgr = PrayerManager::with_offset(
            self.config.prayer_lat,
            self.config.prayer_lng,
            self.config.prayer_tz,
            self.config.prayer_offset_mins,
        );
        self.prayer_date.clear();
        self.refresh_prayer_schedule();
    }

    pub(super) fn filtered_prayer_cities(&self) -> Vec<CityEntry> {
        if let Some(ref online) = self.prayer_online_results {
            return online.iter().take(6).cloned().collect();
        }
        let q = self.prayer_search_query.trim().to_ascii_lowercase();
        let mut out: Vec<CityEntry> = Vec::with_capacity(6);
        for &(name, lat, lng, tz) in CITY_PRESETS {
            if q.is_empty() || name.to_ascii_lowercase().contains(&q) {
                out.push(CityEntry {
                    name: name.to_string(),
                    lat,
                    lng,
                    tz,
                });
                if out.len() >= 6 {
                    break;
                }
            }
        }
        out
    }

    pub(super) fn apply_prayer_location(&mut self, lat: f64, lng: f64, tz: i32, label: &str) {
        self.config.prayer_lat = lat;
        self.config.prayer_lng = lng;
        self.config.prayer_tz = tz;
        let _ = self.config.save();
        self.rebuild_prayer_mgr();
        self.prayer_loc_status = Some(format!("Selected: {label} (UTC{tz:+})"));
        self.status_hint = Some(format!("Prayer location: {label} (UTC{tz:+})"));
        self.sync_overlays();
        self.sync_sec_timer();
        self.request_redraw();
    }

    pub(super) fn post_prayer_loc_msg(hwnd_raw: isize, tx: &mpsc::Sender<PrayerLocMsg>, msg: PrayerLocMsg) {
        let _ = tx.send(msg);
        if hwnd_raw != 0 {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(hwnd_raw as *mut _)),
                    WM_PRAYER_LOC_EVENT,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }

    pub(super) fn start_auto_gps_lookup(&mut self) {
        if self.prayer_loc_busy {
            return;
        }
        self.prayer_loc_busy = true;
        self.prayer_loc_status = Some("Detecting Windows GPS / IP location...".to_string());
        self.request_redraw();

        let tx = self.prayer_loc_tx.clone();
        let hwnd_raw = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let script = concat!(
                "try { Add-Type -AssemblyName System.Device -ErrorAction Stop; ",
                "$w = New-Object System.Device.Location.GeoCoordinateWatcher('Default'); ",
                "$null = $w.TryStart($false, [TimeSpan]::FromMilliseconds(3500)); ",
                "$deadline = (Get-Date).AddMilliseconds(3500); ",
                "while ($w.Position.Location.IsUnknown -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 150 }; ",
                "$loc = $w.Position.Location; $w.Stop(); ",
                "if (-not $loc.IsUnknown) { ",
                "$off = [int][Math]::Round([TimeZoneInfo]::Local.GetUtcOffset([DateTime]::Now).TotalHours); ",
                "Write-Output ('OK|' + $loc.Latitude.ToString([Globalization.CultureInfo]::InvariantCulture) + '|' + $loc.Longitude.ToString([Globalization.CultureInfo]::InvariantCulture) + '|' + $off + '|Windows GPS'); ",
                "exit 0 } } catch {}; ",
                "try { $r = Invoke-RestMethod -Uri 'http://ip-api.com/json/?fields=status,city,regionName,lat,lon,offset' -TimeoutSec 6; ",
                "if ($r.status -eq 'success') { ",
                "$tz = [int][Math]::Round($r.offset / 3600.0); ",
                "$lbl = (@($r.city, $r.regionName) | Where-Object { $_ }) -join ', '; if (-not $lbl) { $lbl = 'IP Geolocation' }; ",
                "Write-Output ('OK|' + ([double]$r.lat).ToString([Globalization.CultureInfo]::InvariantCulture) + '|' + ([double]$r.lon).ToString([Globalization.CultureInfo]::InvariantCulture) + '|' + $tz + '|' + ($lbl -replace '\\|',' ')); ",
                "exit 0 } } catch {}; ",
                "Write-Output 'ERR|GPS/Network unavailable. Pick a city below or click Search online.'"
            );
            let msg = match std::process::Command::new("powershell")
                .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", script])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
            {
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    let line = stdout.lines().rev().find(|l| l.starts_with("OK|") || l.starts_with("ERR|"));
                    match line {
                        Some(l) if l.starts_with("OK|") => {
                            let parts: Vec<&str> = l.splitn(5, '|').collect();
                            if parts.len() == 5 {
                                if let (Ok(lat), Ok(lng), Ok(tz)) = (
                                    parts[1].trim().parse::<f64>(),
                                    parts[2].trim().parse::<f64>(),
                                    parts[3].trim().parse::<i32>(),
                                ) {
                                    PrayerLocMsg::GpsResult(Ok((
                                        lat,
                                        lng,
                                        tz.clamp(-12, 14),
                                        parts[4].trim().to_string(),
                                    )))
                                } else {
                                    PrayerLocMsg::GpsResult(Err("Invalid coordinate response".into()))
                                }
                            } else {
                                PrayerLocMsg::GpsResult(Err("Unexpected GPS output".into()))
                            }
                        }
                        Some(l) if l.starts_with("ERR|") => {
                            PrayerLocMsg::GpsResult(Err(l.trim_start_matches("ERR|").to_string()))
                        }
                        _ => PrayerLocMsg::GpsResult(Err("GPS unavailable; pick or search a city".into())),
                    }
                }
                Err(e) => PrayerLocMsg::GpsResult(Err(format!("GPS launch failed: {e}"))),
            };
            Self::post_prayer_loc_msg(hwnd_raw, &tx, msg);
        });
    }

    pub(super) fn start_online_city_search(&mut self) {
        let query = self.prayer_search_query.trim().to_string();
        if query.len() < 2 {
            self.prayer_online_results = None;
            self.prayer_loc_status = Some("Type at least 2 characters to search online.".to_string());
            self.request_redraw();
            return;
        }
        self.prayer_search_gen = self.prayer_search_gen.wrapping_add(1);
        let gen = self.prayer_search_gen;
        self.prayer_loc_busy = true;
        self.prayer_loc_status = Some(format!("Searching \"{query}\" online..."));
        self.request_redraw();

        let encoded: String = query
            .bytes()
            .flat_map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    vec![b as char]
                }
                b' ' => vec!['+'],
                _ => format!("%{b:02X}").chars().collect(),
            })
            .collect();
        let url = format!(
            "https://nominatim.openstreetmap.org/search?format=json&limit=6&q={encoded}"
        );
        let tx = self.prayer_loc_tx.clone();
        let hwnd_raw = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let script = format!(
                "try {{ $res = Invoke-RestMethod -Uri '{}' -Headers @{{'User-Agent'='FocusGrow/1.0'}} -TimeoutSec 7; ",
                url
            ) + "foreach ($item in $res) { "
                + "$n = ($item.display_name -replace '[\\r\\n\\|]+', ' '); "
                + "if ($n.Length -gt 64) { $n = $n.Substring(0, 61) + '...' }; "
                + "Write-Output ($n + '|' + $item.lat + '|' + $item.lon) "
                + "} } catch { Write-Output 'ERR|Online search failed (offline?)' }";
            let msg = match std::process::Command::new("powershell")
                .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
            {
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    let mut cities = Vec::new();
                    let mut err_msg = None;
                    for line in stdout.lines() {
                        if let Some(e) = line.strip_prefix("ERR|") {
                            err_msg = Some(e.to_string());
                            break;
                        }
                        let parts: Vec<&str> = line.splitn(3, '|').collect();
                        if parts.len() == 3 {
                            if let (Ok(lat), Ok(lng)) =
                                (parts[1].trim().parse::<f64>(), parts[2].trim().parse::<f64>())
                            {
                                cities.push(CityEntry {
                                    name: parts[0].trim().to_string(),
                                    lat,
                                    lng,
                                    tz: infer_timezone_from_coords(lat, lng),
                                });
                            }
                        }
                    }
                    if let Some(e) = err_msg {
                        PrayerLocMsg::CitySearchResult(gen, Err(e))
                    } else {
                        PrayerLocMsg::CitySearchResult(gen, Ok(cities))
                    }
                }
                Err(e) => PrayerLocMsg::CitySearchResult(gen, Err(format!("Search failed: {e}"))),
            };
            Self::post_prayer_loc_msg(hwnd_raw, &tx, msg);
        });
    }

    pub(super) fn handle_prayer_loc_events(&mut self) {
        let mut redraw = false;
        while let Ok(msg) = self.prayer_loc_rx.try_recv() {
            match msg {
                PrayerLocMsg::GpsResult(res) => {
                    self.prayer_loc_busy = false;
                    match res {
                        Ok((lat, lng, tz, label)) => {
                            self.apply_prayer_location(lat, lng, tz, &label);
                        }
                        Err(err) => {
                            self.prayer_loc_status = Some(err);
                        }
                    }
                    redraw = true;
                }
                PrayerLocMsg::CitySearchResult(gen, res) => {
                    if gen != self.prayer_search_gen {
                        continue;
                    }
                    self.prayer_loc_busy = false;
                    match res {
                        Ok(list) if !list.is_empty() => {
                            let cnt = list.len();
                            self.prayer_online_results = Some(list);
                            self.prayer_loc_status =
                                Some(format!("Found {cnt} online match(es). Click one to apply."));
                        }
                        Ok(_) => {
                            self.prayer_online_results = None;
                            self.prayer_loc_status =
                                Some("No online city results found. Try another name.".to_string());
                        }
                        Err(err) => {
                            self.prayer_loc_status = Some(err);
                        }
                    }
                    redraw = true;
                }
            }
        }
        if redraw {
            self.request_redraw();
        }
    }
}
