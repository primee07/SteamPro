//! Downloads the latest `dwmapi.dll` release from `primee07/CrackSteam-Fallback`
//! and drops it straight into the Steam installation folder.
//!
//! No IFEO registry entries, no external loader executable, no hardcoded
//! release version: every install queries GitHub's `/releases/latest` endpoint
//! so new releases (e.g. `v1.0.1`, `v1.1.0`) are picked up automatically.

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::Value;

const LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/primee07/CrackSteam-Fallback/releases/latest";
const DLL_NAME: &str = "dwmapi.dll";
const MAX_API_BYTES: usize = 2 * 1024 * 1024;
const MAX_DLL_BYTES: usize = 128 * 1024 * 1024;

// Legacy cleanup only (silent during install/uninstall, never shown in UI).
#[cfg(windows)]
const LEGACY_IFEO_KEY: &str =
    r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\steam.exe";
#[cfg(windows)]
const LEGACY_FILES: [&str; 3] = ["SLSLoader.exe", "SLSPayload.dll", "updates.yaml"];

// OpenSteamTool proxy/config files that conflict with dwmapi.dll if left behind.
const OPENSTEAMTOOL_FILES: [&str; 6] = [
    "OpenSteamTool.dll",
    "opensteamtool.toml",
    "opensteamtool.log",
    "opensteamtool.json",
    "opensteamtool.yaml",
    "xinput1_4.dll",
];

pub const INSTALL_TOTAL_STEPS: u8 = 3;

struct ReleaseAsset {
    tag: String,
    name: String,
    url: String,
    size: Option<u64>,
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

fn remove_opensteamtool_files(steam_root: &Path, log: &mut crate::applog::AddLog) {
    if !steam_root.is_dir() {
        return;
    }
    for name in OPENSTEAMTOOL_FILES {
        let p = steam_root.join(name);
        if p.exists() {
            match remove_file_retry(&p) {
                Ok(true) => log.step(format!("deleted conflicting file {}", p.display())),
                Ok(false) => {}
                Err(e) => log.step(format!("warning: {e}")),
            }
        }
    }
    // Also remove any other stray `opensteamtool*` files in the Steam root folder.
    if let Ok(entries) = fs::read_dir(steam_root) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                if name.to_ascii_lowercase().starts_with("opensteamtool") {
                    match remove_file_retry(&p) {
                        Ok(true) => log.step(format!("deleted conflicting file {}", p.display())),
                        Ok(false) => {}
                        Err(e) => log.step(format!("warning: {e}")),
                    }
                }
            }
        }
    }
}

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

fn fetch_bytes_with_progress(
    url: &str,
    name: &str,
    known_size: Option<u64>,
    cancel: &AtomicBool,
    log: &mut crate::applog::AddLog,
    mut on_chunk: impl FnMut(usize, Option<usize>),
) -> Result<Vec<u8>, String> {
    let mut last_emit = std::time::Instant::now();
    let mut cb = |read: usize, total: Option<usize>| -> bool {
        if cancel.load(Ordering::Relaxed) {
            return false;
        }
        let eff_total = total.or_else(|| known_size.map(|s| s as usize)).filter(|&n| n > 0);
        if last_emit.elapsed() >= Duration::from_millis(80) || eff_total.is_some_and(|t| read >= t) {
            on_chunk(read, eff_total);
            last_emit = std::time::Instant::now();
        }
        true
    };
    match crate::http::get_with_progress(url, "SteamBro", &[], 120, MAX_DLL_BYTES, &mut cb) {
        Ok(b) => Ok(b),
        Err(e) if e == "cancelled" => Err("Installation cancelled.".to_string()),
        Err(e) => {
            if cancel.load(Ordering::Relaxed) {
                return Err("Installation cancelled.".to_string());
            }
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
    let size = asset.get("size").and_then(Value::as_u64).filter(|&n| n > 0);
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
        size,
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

pub fn install(
    steam_root: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u8, f32, &str),
) -> Result<String, String> {
    let mut log = crate::applog::AddLog::for_task("cracksteam dwmapi install");
    log.step(format!("steam root: {}", steam_root.display()));
    if !steam_root.is_dir() {
        let msg = format!("Steam folder not found: {}", steam_root.display());
        log.step(format!("FAILED: {msg}"));
        log.flush();
        return Err(msg);
    }

    let is_cancelled = || cancel.load(Ordering::Relaxed);
    let was_running = crate::steam_local::is_steam_running();
    let restart_if_needed = |was: bool, log: &mut crate::applog::AddLog| {
        if was {
            log.step("restarting Steam");
            if let Err(e) = crate::steam_local::launch_steam(steam_root) {
                log.step(format!("warning: couldn't restart Steam: {e}"));
            }
        }
    };

    if is_cancelled() {
        log.step("cancelled before start");
        log.flush();
        return Err("Installation cancelled.".to_string());
    }

    // Close Steam first if it's open, before downloading or touching files.
    progress(
        1,
        0.06,
        if was_running {
            "Closing Steam before installing…"
        } else {
            "Preparing Steam folder…"
        },
    );
    if was_running {
        log.step("closing Steam before applying CrackSteam");
        let _ = crate::steam_local::close_steam_gracefully(steam_root);
    }

    if is_cancelled() {
        log.step("cancelled after closing Steam");
        restart_if_needed(was_running, &mut log);
        log.flush();
        return Err("Installation cancelled.".to_string());
    }

    progress(2, 0.12, "Checking latest CrackSteam release…");
    let asset = match resolve_latest_asset(&mut log) {
        Ok(a) => a,
        Err(e) => {
            log.step(format!("FAILED: {e}"));
            restart_if_needed(was_running, &mut log);
            log.flush();
            return Err(e);
        }
    };

    if is_cancelled() {
        log.step("cancelled before downloading dwmapi.dll");
        restart_if_needed(was_running, &mut log);
        log.flush();
        return Err("Installation cancelled.".to_string());
    }

    let start_label = match asset.size {
        Some(total) => format!(
            "Downloading {} ({})… 0.0 / {:.1} MB (0%)",
            asset.name,
            asset.tag,
            total as f64 / (1024.0 * 1024.0)
        ),
        None => format!("Downloading {} ({})…", asset.name, asset.tag),
    };
    progress(2, 0.15, &start_label);

    let tag_for_cb = asset.tag.clone();
    let name_for_cb = asset.name.clone();
    let bytes = match fetch_bytes_with_progress(
        &asset.url,
        &asset.name,
        asset.size,
        cancel,
        &mut log,
        |read, total| {
            let dl_mb = read as f64 / (1024.0 * 1024.0);
            if let Some(t) = total.filter(|&n| n > 0) {
                let frac = (read as f32 / t as f32).clamp(0.0, 1.0);
                let pct = (frac * 100.0).round() as u32;
                let tot_mb = t as f64 / (1024.0 * 1024.0);
                let lbl = format!(
                    "Downloading {name_for_cb} ({tag_for_cb})… {dl_mb:.1} / {tot_mb:.1} MB ({pct}%)"
                );
                progress(2, 0.15 + 0.60 * frac, &lbl);
            } else {
                let lbl = format!("Downloading {name_for_cb} ({tag_for_cb})… {dl_mb:.1} MB");
                progress(2, 0.45, &lbl);
            }
        },
    ) {
        Ok(b) => b,
        Err(e) => {
            log.step(format!("FAILED: {e}"));
            restart_if_needed(was_running, &mut log);
            log.flush();
            return Err(e);
        }
    };
    if is_cancelled() {
        log.step("cancelled after downloading dwmapi.dll");
        restart_if_needed(was_running, &mut log);
        log.flush();
        return Err("Installation cancelled.".to_string());
    }
    if let Some(expected) = &asset.sha256 {
        progress(2, 0.77, &format!("Verifying {} integrity…", asset.name));
        let got = crate::sha256::hex_digest(&bytes);
        if !got.eq_ignore_ascii_case(expected) {
            let msg = format!(
                "{} failed its SHA-256 check (expected {}, got {got})",
                asset.name, expected
            );
            log.step(format!("FAILED: {msg}"));
            restart_if_needed(was_running, &mut log);
            log.flush();
            return Err(msg);
        }
        log.step(format!("{} SHA-256 verified ok ({} bytes)", asset.name, bytes.len()));
    } else {
        log.step(format!("{} downloaded ({} bytes)", asset.name, bytes.len()));
    }

    progress(3, 0.80, "Removing conflicting files & installing dwmapi.dll…");
    remove_opensteamtool_files(steam_root, &mut log);
    if has_legacy_install() {
        remove_legacy_install(steam_root, &mut log);
    }

    if is_cancelled() {
        log.step("cancelled before writing dwmapi.dll");
        restart_if_needed(was_running, &mut log);
        log.flush();
        return Err("Installation cancelled.".to_string());
    }

    let dest = steam_root.join(DLL_NAME);
    if let Err(e) = write_file_retry(&dest, &bytes) {
        log.step(format!("FAILED: {e}"));
        restart_if_needed(was_running, &mut log);
        log.flush();
        return Err(e);
    }
    log.step(format!("installed {}", dest.display()));

    progress(3, 0.86, "Syncing stplug-in games to config.yaml…");
    let synced = match crate::paws_config::sync_stplug_in_native(
        steam_root,
        cancel,
        &mut log,
        &mut |done, total| {
            let frac = if total > 0 { done as f32 / total as f32 } else { 1.0 };
            let lbl = format!("Syncing stplug-in games to config.yaml… ({done}/{total})");
            progress(3, 0.86 + 0.10 * frac, &lbl);
        },
    ) {
        Ok(n) => n,
        Err(e) => {
            log.step(format!("stplug-in sync note: {e}"));
            if is_cancelled() {
                restart_if_needed(was_running, &mut log);
                log.flush();
                return Err(e);
            }
            0
        }
    };

    if was_running {
        progress(3, 0.98, "Restarting Steam…");
    }
    restart_if_needed(was_running, &mut log);

    log.flush();
    if synced > 0 {
        Ok(format!(
            "CrackSteam {} installed ({DLL_NAME}) & synced {synced} stplug-in game(s).",
            asset.tag
        ))
    } else {
        Ok(format!("CrackSteam {} installed ({DLL_NAME}).", asset.tag))
    }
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
        // Silently clean up any leftover OpenSteamTool / legacy files as well.
        remove_opensteamtool_files(steam_root, &mut log);
        if has_legacy {
            remove_legacy_install(steam_root, &mut log);
        }
    } else {
        remove_opensteamtool_files(steam_root, &mut log);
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
