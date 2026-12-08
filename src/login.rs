//! "Open at login" via a per-user LaunchAgent. Works for an unsigned/ad-hoc
//! signed app and needs no helper bundle.

use std::{fs, path::PathBuf};

const LABEL: &str = "app.lemon.LemonShift";
/// LaunchAgent label used when the app was called BlueLight.
const LEGACY_LABEL: &str = "com.bluelight.filter";

fn agent_path(label: &str) -> PathBuf {
    let home = std::env::var_os("HOME").unwrap_or_default();
    PathBuf::from(home).join(format!("Library/LaunchAgents/{label}.plist"))
}

fn plist_path() -> PathBuf {
    agent_path(LABEL)
}

/// If the old BlueLight login item exists, replace it with this app's, so
/// only one filter starts at login.
pub fn migrate_legacy() {
    let legacy = agent_path(LEGACY_LABEL);
    if legacy.exists() {
        let _ = fs::remove_file(legacy);
        set(true);
    }
}

pub fn is_enabled() -> bool {
    plist_path().exists()
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn set(enabled: bool) {
    let path = plist_path();
    if !enabled {
        let _ = fs::remove_file(path);
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let exe = xml_escape(&exe.to_string_lossy());
    // KeepAlive/SuccessfulExit=false: relaunch after a crash, but not after Quit.
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key><string>{LABEL}</string>
    <key>ProgramArguments</key><array><string>{exe}</string></array>
    <key>RunAtLoad</key><true/>
    <key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict>
    <key>ProcessType</key><string>Interactive</string>
    <key>LimitLoadToSessionType</key><string>Aqua</string>
</dict>
</plist>
"#
    );
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if fs::read_to_string(&path).ok().as_deref() != Some(plist.as_str()) {
        let _ = fs::write(path, plist);
    }
}
