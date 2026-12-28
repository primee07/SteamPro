//! Checks the AroseEditor/hammer release for a newer SteamBro.exe than this
//! build, and if found, downloads it and relaunches into it. Same release the
//! Crack Steam loader files live on - a new app build just means a new tag
//! with a SteamBro.exe asset attached, nothing extra to stand up.

use std::path::PathBuf;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const DETACHED_PROCESS: u32 = 0x0000_0008;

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

/// Downloads the new exe, stages a relaunch script next to the current one, then
/// exits this process so the script can replace it. Never returns on success.
pub fn download_and_apply(update: &AvailableUpdate) -> Result<(), String> {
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

    let script = write_relaunch_script(dir, &current_exe, &new_exe)?;
    spawn_detached_script(&script)?;

    std::process::exit(0);
}

#[cfg(windows)]
fn write_relaunch_script(dir: &std::path::Path, current_exe: &std::path::Path, new_exe: &std::path::Path) -> Result<PathBuf, String> {
    let script = dir.join("steambro_update.bat");
    let content = format!(
        "@echo off\r\n\
         setlocal\r\n\
         set \"TARGET={}\"\r\n\
         set \"STAGED={}\"\r\n\
         :wait\r\n\
         del /f /q \"%TARGET%\" >nul 2>&1\r\n\
         if exist \"%TARGET%\" (\r\n\
         \ttimeout /t 1 /nobreak >nul\r\n\
         \tgoto wait\r\n\
         )\r\n\
         move /y \"%STAGED%\" \"%TARGET%\" >nul\r\n\
         start \"\" \"%TARGET%\"\r\n\
         del \"%~f0\"\r\n",
        current_exe.display(),
        new_exe.display(),
    );
    std::fs::write(&script, content).map_err(|e| format!("couldn't write the update script: {e}"))?;
    Ok(script)
}

#[cfg(not(windows))]
fn write_relaunch_script(_dir: &std::path::Path, _current_exe: &std::path::Path, _new_exe: &std::path::Path) -> Result<PathBuf, String> {
    Err("self-update is only supported on Windows".to_string())
}

#[cfg(windows)]
fn spawn_detached_script(script: &std::path::Path) -> Result<(), String> {
    Command::new("cmd.exe")
        .args(["/C", &script.to_string_lossy()])
        .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
        .spawn()
        .map_err(|e| format!("couldn't launch the update script: {e}"))?;
    Ok(())
}

#[cfg(not(windows))]
fn spawn_detached_script(_script: &std::path::Path) -> Result<(), String> {
    Err("self-update is only supported on Windows".to_string())
}
