use std::path::Path;
use windows::Win32::System::SystemInformation::GetLocalTime;

use crate::ui::DayPeriod;

pub(super) fn trim_working_set() {
    unsafe {
        use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

pub(super) fn local_clock_and_date() -> (String, String) {
    let st = unsafe { GetLocalTime() };
    let (h12, ampm) = match st.wHour {
        0 => (12, "AM"),
        1..=11 => (st.wHour, "AM"),
        12 => (12, "PM"),
        _ => (st.wHour - 12, "PM"),
    };
    let clock = format!("{}:{:02}:{:02} {}", h12, st.wMinute, st.wSecond, ampm);
    let dow = match st.wDayOfWeek {
        0 => "Sunday",
        1 => "Monday",
        2 => "Tuesday",
        3 => "Wednesday",
        4 => "Thursday",
        5 => "Friday",
        _ => "Saturday",
    };
    let month = match st.wMonth {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        _ => "December",
    };
    let date = format!("{}, {} {} {}", dow, st.wDay, month, st.wYear);
    (clock, date)
}

pub(super) fn prev_date_str(year: i32, month: i32, day: i32) -> String {
    if day > 1 {
        return format!("{:04}-{:02}-{:02}", year, month, day - 1);
    }
    let (py, pm) = if month > 1 {
        (year, month - 1)
    } else {
        (year - 1, 12)
    };
    let leap = (py % 4 == 0 && py % 100 != 0) || (py % 400 == 0);
    let dim = match pm {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        2 => if leap { 29 } else { 28 },
        _ => 30,
    };
    format!("{:04}-{:02}-{:02}", py, pm, dim)
}

pub(super) fn local_date_and_hour() -> (String, i32, i32, i32, f64) {
    let st = unsafe { GetLocalTime() };
    let today = format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay);
    let cur_hour =
        st.wHour as f64 + st.wMinute as f64 / 60.0 + st.wSecond as f64 / 3600.0;
    (
        today,
        st.wYear as i32,
        st.wMonth as i32,
        st.wDay as i32,
        cur_hour,
    )
}

pub(super) fn infer_timezone_from_coords(lat: f64, lng: f64) -> i32 {
    if (95.0..=141.0).contains(&lng) && (-11.5..=6.5).contains(&lat) {
        if lng < 109.0 {
            7
        } else if lng < 126.0 {
            8
        } else {
            9
        }
    } else {
        ((lng / 15.0).round() as i32).clamp(-12, 14)
    }
}

pub(super) fn compute_end_time(hour: u32, minute: u32, second: u32, add_sec: u32) -> (String, DayPeriod) {
    let base_sec = hour * 3600 + minute * 60 + second;
    let total_sec = base_sec + add_sec;
    let total_days = total_sec / (24 * 3600);
    let rem_sec = total_sec % (24 * 3600);
    let end_hour = rem_sec / 3600;
    let end_min = (rem_sec % 3600) / 60;
    let is_next_day = total_days > 0;
    let time_str = if is_next_day {
        format!("{:02}:{:02} (+1d)", end_hour, end_min)
    } else {
        format!("{:02}:{:02}", end_hour, end_min)
    };
    let period = if (5..12).contains(&end_hour) {
        DayPeriod::Morning
    } else if (12..18).contains(&end_hour) {
        DayPeriod::Afternoon
    } else {
        DayPeriod::Night
    };
    (time_str, period)
}

#[allow(dead_code)]
pub(super) fn compute_end_time_hhmm(hour: u32, minute: u32, second: u32, add_sec: u32) -> String {
    compute_end_time(hour, minute, second, add_sec).0
}

pub(super) fn copy_text_to_clipboard(text: &str) -> bool {
    use std::io::Write;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    let Ok(mut child) = Command::new("clip.exe")
        .stdin(Stdio::piped())
        .creation_flags(0x0800_0000)
        .spawn()
    else {
        return false;
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(text.as_bytes());
    }
    child.wait().map(|s| s.success()).unwrap_or(false)
}

pub(super) fn copy_image_file_to_clipboard(path: &Path) -> bool {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    let escaped = path.to_string_lossy().replace('\'', "''");
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; \
         $img = [System.Drawing.Image]::FromFile('{escaped}'); \
         [System.Windows.Forms.Clipboard]::SetImage($img); \
         $img.Dispose()"
    );
    Command::new("powershell.exe")
        .args(["-NoProfile", "-Sta", "-Command", &script])
        .creation_flags(0x0800_0000)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}
