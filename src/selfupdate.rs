//! Checks the AroseEditor/hammer release for a newer SteamBro.exe than this
//! build, and if found, downloads it and relaunches into it. Same release the
//! Crack Steam loader files live on - a new app build just means a new tag
//! with a SteamBro.exe asset attached, nothing extra to stand up.

use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const RELEASES_API: &str = "https://api.github.com/repos/AroseEditor/hammer/releases/latest";

pub struct AvailableUpdate {
    pub version: String,
    pub download_url: String,
}

fn parse_version(tag: &str) -> Option<(u32, u32, u32)> {
    let s = tag.trim().trim_start_matches(['v', 'V']);
    let mut parts = s.split('.').map(|p| p.trim().parse::<u32>().ok());
    let major = parts.next()??;
    let minor = parts.next()??;
    let patch = match parts.next() {
        Some(Some(p)) => p,
        Some(None) => return None,
        None => 0,
    };
    Some((major, minor, patch))
}

fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(c), Some(cur)) => c > cur,
        _ => false,
    }
}

/// Read-only: hits the GitHub API once and reports whether a newer SteamBro.exe
/// is available, without downloading anything.
pub fn check_for_update() -> Result<Option<AvailableUpdate>, String> {
    let bytes = crate::http::get_with_headers(RELEASES_API, "SteamBro/1.1", &[("Accept", "application/vnd.github+json")], 20, 2 * 1024 * 1024)?;
    let text = String::from_utf8(bytes).map_err(|_| "bad response encoding".to_string())?;
    let json: serde_json::Value = serde_json::from_str(&text).map_err(|_| "bad response body".to_string())?;

    let tag = json.get("tag_name").and_then(|v| v.as_str()).ok_or_else(|| "no tag_name in release".to_string())?;
    if !is_newer(tag, crate::app::APP_VERSION) {
        return Ok(None);
    }

    let assets = json.get("assets").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let download_url = assets
        .iter()
        .find(|a| a.get("name").and_then(|n| n.as_str()) == Some("SteamBro.exe"))
        .and_then(|a| a.get("browser_download_url"))
        .and_then(|u| u.as_str())
        .map(str::to_string);

    match download_url {
        Some(url) => Ok(Some(AvailableUpdate { version: tag.trim_start_matches(['v', 'V']).to_string(), download_url: url })),
        None => Ok(None),
    }
}

/// Downloads the new exe, stages a silent PowerShell relaunch command, calls
/// `before_restart` so the UI can show a notification, waits briefly so the
/// user sees it, then exits so the updater swaps the exe and restarts.
/// Never returns on success.
pub fn download_and_apply(update: &AvailableUpdate, before_restart: impl FnOnce(&str)) -> Result<(), String> {
    const MIN_EXE_BYTES: usize = 4 * 1024 * 1024;
    let bytes = crate::http::get(&update.download_url, 120, 64 * 1024 * 1024)
        .or_else(|e| crate::http::get_via_curl(&update.download_url, 120, 64 * 1024 * 1024).map_err(|c| format!("{e}; curl.exe: {c}")))
        .map_err(|e| format!("couldn't download the update: {e}"))?;
    if bytes.len() < MIN_EXE_BYTES {
        return Err(format!("downloaded update looked too small ({} bytes) - aborting", bytes.len()));
    }

    let current_exe = std::env::current_exe().map_err(|e| format!("couldn't resolve the running exe: {e}"))?;
    let dir = current_exe.parent().ok_or_else(|| "running exe has no parent directory".to_string())?;
    let new_exe = dir.join("SteamBro_update_new.exe");
    std::fs::write(&new_exe, &bytes).map_err(|e| format!("couldn't stage the update: {e}"))?;

    before_restart(&update.version);
    std::thread::sleep(std::time::Duration::from_millis(1600));

    spawn_silent_updater(&current_exe, &new_exe)?;

    std::process::exit(0);
}

#[cfg(windows)]
fn spawn_silent_updater(current_exe: &std::path::Path, new_exe: &std::path::Path) -> Result<(), String> {
    // Pass paths through environment variables so special characters in folder
    // names never break quoting. CREATE_NO_WINDOW alone (no DETACHED_PROCESS)
    // keeps the PowerShell process completely invisible with zero flash.
    let ps_script = "\
        $t = $env:STEAMBRO_TARGET; \
        $s = $env:STEAMBRO_STAGED; \
        for ($i = 0; $i -lt 60; $i++) { \
            try { Move-Item -LiteralPath $s -Destination $t -Force -ErrorAction Stop; break } \
            catch { Start-Sleep -Milliseconds 500 } \
        } \
        if (Test-Path -LiteralPath $t) { Start-Process -FilePath $t }";

    Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-Command",
            ps_script,
        ])
        .env("STEAMBRO_TARGET", current_exe)
        .env("STEAMBRO_STAGED", new_exe)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("couldn't launch silent updater: {e}"))?;
    Ok(())
}

#[cfg(not(windows))]
fn spawn_silent_updater(_current_exe: &std::path::Path, _new_exe: &std::path::Path) -> Result<(), String> {
    Err("self-update is only supported on Windows".to_string())
}
