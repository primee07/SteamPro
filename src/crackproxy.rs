//! Downloads the latest `dwmapi.dll` release from `primee07/CrackSteam-Fallback`
//! and drops it straight into the Steam installation folder.
//!
//! No IFEO registry entries, no external loader executable, no hardcoded
//! release version: every install queries GitHub's `/releases/latest` endpoint
//! so new releases (e.g. `v1.0.1`, `v1.1.0`) are picked up automatically.

use std::fs;
use std::path::Path;
use std::time::Duration;

use serde_json::Value;

const LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/primee07/CrackSteam-Fallback/releases/latest";
const DLL_NAME: &str = "dwmapi.dll";
const MAX_API_BYTES: usize = 2 * 1024 * 1024;
const MAX_DLL_BYTES: usize = 128 * 1024 * 1024;

// Legacy cleanup only (silent during uninstall, never shown in UI).
#[cfg(windows)]
const LEGACY_IFEO_KEY: &str =
    r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\steam.exe";
#[cfg(windows)]
const LEGACY_FILES: [&str; 3] = ["SLSLoader.exe", "SLSPayload.dll", "updates.yaml"];

pub const INSTALL_TOTAL_STEPS: u8 = 2;

struct ReleaseAsset {
    tag: String,
    name: String,
    url: String,
    sha256: Option<String>,
}

#[cfg(windows)]
fn legacy_debugger_dir() -> Option<std::path::PathBuf> {
    let raw = crate::steam_local::reg_query_value(LEGACY_IFEO_KEY, "Debugger")?;
    if !raw.to_ascii_lowercase().contains("slsloader.exe") {
        return None;
    }
    let trimmed = raw.trim().trim_matches('"');
    Path::new(trimmed).parent().map(|p| p.to_path_buf())
}

#[cfg(windows)]
fn has_legacy_install() -> bool {
    legacy_debugger_dir().is_some()
}

#[cfg(not(windows))]
fn has_legacy_install() -> bool {
    false
}

#[cfg(windows)]
fn remove_legacy_install(steam_root: &Path, log: &mut crate::applog::AddLog) {
    let loader_dir = legacy_debugger_dir();
    if loader_dir.is_some() {
        let mut cmd = std::process::Command::new("reg");
        cmd.args(["delete", LEGACY_IFEO_KEY, "/v", "Debugger", "/f"]);
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
        match cmd.output() {
            Ok(out) if out.status.success() => log.step("removed legacy registry entry"),
            Ok(out) => log.step(format!(
                "legacy registry cleanup exit {}: {}",
                out.status,
                String::from_utf8_lossy(&out.stderr).trim()
            )),
            Err(e) => log.step(format!("legacy registry cleanup error: {e}")),
        }
    }

    let mut dirs = vec![steam_root.to_path_buf()];
    if let Some(d) = loader_dir {
        if !dirs.iter().any(|existing| existing == &d) {
            dirs.push(d);
        }
    }
    for dir in dirs {
        if !dir.is_dir() {
            continue;
        }
        for name in LEGACY_FILES {
            let p = dir.join(name);
            if p.exists() {
                match remove_file_retry(&p) {
                    Ok(true) => log.step(format!("deleted legacy file {}", p.display())),
                    Ok(false) => {}
                    Err(e) => log.step(format!("warning: {e}")),
                }
            }
        }
    }
}

#[cfg(not(windows))]
fn remove_legacy_install(_steam_root: &Path, _log: &mut crate::applog::AddLog) {}

/// Crack Steam is installed when `dwmapi.dll` is present in the Steam folder
/// (or a legacy install still exists so the user can cleanly uninstall it).
pub fn is_installed(steam_root: &Path) -> bool {
    (steam_root.is_dir() && steam_root.join(DLL_NAME).is_file()) || has_legacy_install()
}

fn fetch_json(url: &str, log: &mut crate::applog::AddLog) -> Result<Value, String> {
    let headers = [("Accept", "application/vnd.github+json")];
    let bytes = match crate::http::get_with_headers(url, "SteamBro", &headers, 30, MAX_API_BYTES) {
        Ok(b) => b,
        Err(e) => {
            log.step(format!(
                "WinHTTP couldn't query GitHub releases API ({e}) - retrying via curl.exe"
            ));
            crate::http::get_via_curl(url, 30, MAX_API_BYTES).map_err(|c| {
                format!("couldn't check latest CrackSteam release: WinHTTP: {e}; curl.exe: {c}")
            })?
        }
    };
    serde_json::from_slice(&bytes)
        .map_err(|e| format!("invalid GitHub releases JSON response: {e}"))
}

fn fetch_bytes(url: &str, name: &str, log: &mut crate::applog::AddLog) -> Result<Vec<u8>, String> {
    match crate::http::get_with_headers(url, "SteamBro", &[], 120, MAX_DLL_BYTES) {
        Ok(b) => Ok(b),
        Err(e) => {
            log.step(format!("WinHTTP couldn't fetch {name} ({e}) - retrying via curl.exe"));
            crate::http::get_via_curl(url, 120, MAX_DLL_BYTES)
                .map_err(|c| format!("couldn't download {name}: WinHTTP: {e}; curl.exe: {c}"))
        }
    }
}

fn resolve_latest_asset(log: &mut crate::applog::AddLog) -> Result<ReleaseAsset, String> {
    log.step(format!("checking latest release at {LATEST_RELEASE_API}"));
    let json = fetch_json(LATEST_RELEASE_API, log)?;
    let tag = json
        .get("tag_name")
        .and_then(Value::as_str)
        .unwrap_or("latest")
        .trim()
        .to_string();
    let assets = json
        .get("assets")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("release {tag} has no assets list"))?;

    let asset = assets
        .iter()
        .find(|a| {
            a.get("name")
                .and_then(Value::as_str)
                .is_some_and(|n| n.eq_ignore_ascii_case(DLL_NAME))
        })
        .ok_or_else(|| format!("release {tag} does not contain {DLL_NAME}"))?;

    let name = asset
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or(DLL_NAME)
        .to_string();
    let url = asset
        .get("browser_download_url")
        .and_then(Value::as_str)
        .filter(|u| !u.trim().is_empty())
        .ok_or_else(|| format!("asset {name} in release {tag} has no download URL"))?
        .to_string();

    // Verify against GitHub's auto-computed digest when present (no hardcoded hash needed).
    let sha256 = asset
        .get("digest")
        .and_then(Value::as_str)
        .and_then(|d| d.strip_prefix("sha256:"))
        .map(|h| h.trim().to_string())
        .filter(|h| !h.is_empty());

    log.step(format!("resolved latest release {tag} -> {name}"));
    Ok(ReleaseAsset {
        tag,
        name,
        url,
        sha256,
    })
}

fn write_file_retry(dest: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut last_err = None;
    for _ in 0..10 {
        match fs::write(dest, bytes) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = Some(e);
                std::thread::sleep(Duration::from_millis(250));
            }
        }
    }
    Err(format!(
        "couldn't write {}: {}",
        dest.display(),
        last_err
            .map(|e| e.to_string())
            .unwrap_or_else(|| "unknown error".to_string())
    ))
}

fn remove_file_retry(path: &Path) -> Result<bool, String> {
    if !path.exists() {
        return Ok(false);
    }
    let mut last_err = None;
    for _ in 0..10 {
        if !path.exists() {
            return Ok(true);
        }
        match fs::remove_file(path) {
            Ok(()) => return Ok(true),
            Err(e) => {
                last_err = Some(e);
                std::thread::sleep(Duration::from_millis(250));
            }
        }
    }
    Err(format!(
        "couldn't delete {}: {}",
        path.display(),
        last_err
            .map(|e| e.to_string())
            .unwrap_or_else(|| "file is still locked".to_string())
    ))
}

pub fn install(steam_root: &Path, mut progress: impl FnMut(u8, &str)) -> Result<String, String> {
    let mut log = crate::applog::AddLog::for_task("cracksteam dwmapi install");
    log.step(format!("steam root: {}", steam_root.display()));
    if !steam_root.is_dir() {
        let msg = format!("Steam folder not found: {}", steam_root.display());
        log.step(format!("FAILED: {msg}"));
        log.flush();
        return Err(msg);
    }

    progress(1, "Checking & downloading latest dwmapi.dll…");
    let asset = match resolve_latest_asset(&mut log) {
        Ok(a) => a,
        Err(e) => {
            log.step(format!("FAILED: {e}"));
            log.flush();
            return Err(e);
        }
    };

    let bytes = match fetch_bytes(&asset.url, &asset.name, &mut log) {
        Ok(b) => b,
        Err(e) => {
            log.step(format!("FAILED: {e}"));
            log.flush();
            return Err(e);
        }
    };
    if let Some(expected) = &asset.sha256 {
        let got = crate::sha256::hex_digest(&bytes);
        if !got.eq_ignore_ascii_case(expected) {
            let msg = format!(
                "{} failed its SHA-256 check (expected {}, got {got})",
                asset.name, expected
            );
            log.step(format!("FAILED: {msg}"));
            log.flush();
            return Err(msg);
        }
        log.step(format!("{} SHA-256 verified ok ({} bytes)", asset.name, bytes.len()));
    } else {
        log.step(format!("{} downloaded ({} bytes)", asset.name, bytes.len()));
    }

    progress(2, &format!("Installing {} into Steam folder…", asset.tag));
    let was_running = crate::steam_local::is_steam_running();
    if was_running {
        log.step("closing Steam to unlock dwmapi.dll");
        let _ = crate::steam_local::close_steam_gracefully(steam_root);
    }

    let dest = steam_root.join(DLL_NAME);
    if let Err(e) = write_file_retry(&dest, &bytes) {
        log.step(format!("FAILED: {e}"));
        log.flush();
        return Err(e);
    }
    log.step(format!("installed {}", dest.display()));

    if was_running {
        log.step("restarting Steam");
        if let Err(e) = crate::steam_local::launch_steam(steam_root) {
            log.step(format!("warning: couldn't restart Steam: {e}"));
        }
    }

    log.flush();
    Ok(format!("CrackSteam {} installed ({DLL_NAME}).", asset.tag))
}

pub fn uninstall(steam_root: &Path) -> Result<String, String> {
    let mut log = crate::applog::AddLog::for_task("cracksteam dwmapi uninstall");
    log.step(format!("steam root: {}", steam_root.display()));
    if !steam_root.is_dir() {
        let msg = format!("Steam folder not found: {}", steam_root.display());
        log.step(format!("FAILED: {msg}"));
        log.flush();
        return Err(msg);
    }

    let target = steam_root.join(DLL_NAME);
    let has_dll = target.exists();
    let has_legacy = has_legacy_install();
    if !has_dll && !has_legacy {
        log.step(format!("{DLL_NAME} not present - nothing to remove"));
        log.flush();
        return Ok("CrackSteam is not installed.".to_string());
    }

    let was_running = crate::steam_local::is_steam_running();
    if was_running {
        log.step("closing Steam to unlock files");
        let _ = crate::steam_local::close_steam_gracefully(steam_root);
    }

    if has_dll {
        let removed = match remove_file_retry(&target) {
            Ok(r) => r,
            Err(e) => {
                log.step(format!("FAILED: {e}"));
                log.flush();
                return Err(e);
            }
        };
        if removed {
            log.step(format!("deleted {}", target.display()));
        }
        // Silently clean up any leftover legacy install as well.
        if has_legacy {
            remove_legacy_install(steam_root, &mut log);
        }
    } else {
        remove_legacy_install(steam_root, &mut log);
    }

    if was_running {
        log.step("restarting Steam");
        if let Err(e) = crate::steam_local::launch_steam(steam_root) {
            log.step(format!("warning: couldn't restart Steam: {e}"));
        }
    }

    log.flush();
    Ok(format!("CrackSteam uninstalled ({DLL_NAME} removed)."))
}
