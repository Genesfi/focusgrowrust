#[derive(Debug, Clone, Default)]
pub struct MacForegroundAppInfo {
    pub pid: u32,
    pub exe_name: String,
    pub exe_path: String,
    pub title: String,
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ptr::NonNull;

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send, msg_send_id};
    use objc2_app_kit::{
        NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace,
        NSWorkspaceDidActivateApplicationNotification,
    };
    use objc2_foundation::{NSNotification, NSString};

    use super::MacForegroundAppInfo;

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventSourceSecondsSinceLastEventType(state_id: u32, event_type: u32) -> f64;
    }

    fn app_to_info(app: &NSRunningApplication) -> Option<MacForegroundAppInfo> {
        let pid_raw: i32 = unsafe { msg_send![app, processIdentifier] };
        if pid_raw <= 0 {
            return None;
        }
        let pid = pid_raw as u32;
        let loc_name = unsafe { app.localizedName() }
            .map(|s| s.to_string())
            .unwrap_or_default();
        let bundle_path = unsafe { app.bundleURL() }
            .and_then(|u| unsafe { u.path() })
            .map(|p| p.to_string())
            .unwrap_or_default();
        let exe_name = if !bundle_path.is_empty() {
            std::path::Path::new(&bundle_path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&loc_name)
                .to_string()
        } else {
            loc_name.clone()
        };
        let title = if loc_name.is_empty() {
            exe_name.clone()
        } else {
            loc_name
        };
        Some(MacForegroundAppInfo {
            pid,
            exe_name,
            exe_path: bundle_path,
            title,
        })
    }

    pub fn enumerate_running_apps() -> Vec<MacForegroundAppInfo> {
        let mut out = Vec::new();
        let ws = unsafe { NSWorkspace::sharedWorkspace() };
        let apps = unsafe { ws.runningApplications() };
        let count = apps.len();
        for i in 0..count {
            let app = unsafe { apps.objectAtIndex(i) };
            let policy = unsafe { app.activationPolicy() };
            if policy == NSApplicationActivationPolicy::Regular {
                if let Some(info) = app_to_info(&app) {
                    out.push(info);
                }
            }
        }
        out
    }

    pub fn active_foreground_app() -> Option<MacForegroundAppInfo> {
        let ws = unsafe { NSWorkspace::sharedWorkspace() };
        let app: Retained<NSRunningApplication> = unsafe { ws.frontmostApplication() }?;
        app_to_info(&app)
    }

    pub fn install_workspace_activation_hook<F>(on_activate: F)
    where
        F: Fn() + Send + Sync + 'static,
    {
        let ws = unsafe { NSWorkspace::sharedWorkspace() };
        let nc = unsafe { ws.notificationCenter() };
        let block = RcBlock::new(move |_notif: NonNull<NSNotification>| {
            on_activate();
        });
        unsafe {
            let name: &NSString = NSWorkspaceDidActivateApplicationNotification;
            let observer: Retained<AnyObject> = msg_send_id![
                &*nc,
                addObserverForName: name,
                object: std::ptr::null::<AnyObject>(),
                queue: std::ptr::null::<AnyObject>(),
                usingBlock: &*block
            ];
            std::mem::forget(observer);
        }
    }

    pub fn system_idle_seconds() -> u32 {
        // kCGEventSourceStateCombinedSessionState = 0, kCGAnyInputEventType = !0
        let secs = unsafe { CGEventSourceSecondsSinceLastEventType(0, u32::MAX) };
        if secs.is_finite() && secs >= 0.0 {
            secs as u32
        } else {
            0
        }
    }

    pub fn close_app_gracefully(pid: u32) -> bool {
        let app: Option<Retained<NSRunningApplication>> = unsafe {
            msg_send_id![
                class!(NSRunningApplication),
                runningApplicationWithProcessIdentifier: pid as i32
            ]
        };
        let Some(app) = app else {
            return false;
        };
        unsafe { app.terminate() }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::MacForegroundAppInfo;

    pub fn enumerate_running_apps() -> Vec<MacForegroundAppInfo> {
        Vec::new()
    }

    pub fn active_foreground_app() -> Option<MacForegroundAppInfo> {
        None
    }

    pub fn install_workspace_activation_hook<F>(_on_activate: F)
    where
        F: Fn() + Send + Sync + 'static,
    {
    }

    pub fn system_idle_seconds() -> u32 {
        0
    }

    pub fn close_app_gracefully(_pid: u32) -> bool {
        false
    }
}

pub use imp::{
    active_foreground_app, close_app_gracefully, enumerate_running_apps,
    install_workspace_activation_hook, system_idle_seconds,
};
