#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod app_guard;
mod file_dialog;
mod health_hud;
mod http_bridge;
mod overlay;
mod peeking_vinyl;
mod qr;
mod smtc;
mod tray;
mod ui;
mod updater;
mod ytmpx;

use anyhow::Result;
use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
};

fn main() -> Result<()> {
    let mutex_handle: HANDLE = unsafe {
        CreateMutexW(
            None,
            false,
            w!("Global\\FocusGrow_SingleInstance_Mutex_Genesfi"),
        )?
    };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe {
            if let Ok(existing) = FindWindowW(w!("FocusGrowNativeWindow"), None) {
                if !existing.0.is_null() {
                    if IsIconic(existing).as_bool() {
                        let _ = ShowWindow(existing, SW_RESTORE);
                    } else {
                        let _ = ShowWindow(existing, SW_SHOW);
                    }
                    let _ = SetForegroundWindow(existing);
                }
            }
            let _ = CloseHandle(mutex_handle);
        }
        return Ok(());
    }

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    }

    let result = app::run_app();

    unsafe {
        CoUninitialize();
        let _ = CloseHandle(mutex_handle);
    }
    if result.is_ok() {
        std::process::exit(0);
    }
    result
}
