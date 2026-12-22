//! Fetches a game's Steam ownership + encrypted ticket from Vesper's `sls-ticket` API (gated by
//! the user's own API key, see `store::State::api_key`) and drops both files straight into
//! SLSsteam's ticket cache, same as the manual flow (paste tickets -> paws TUI add -> restart
//! steam) this automates away.

use std::path::PathBuf;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

const TICKET_ENDPOINT: &str = "https://vesperdownloader.online/api/app/sls-ticket";

// vendored 7za.exe (7-Zip.CommandLine nuget package, x86 build - runs on both 32/64-bit windows),
// embedded so the exe stays a single self-contained binary. windows' own tar.exe (bsdtar) can read
// deflate zips too, but it's an unreliable call in practice here - 7za is the real, proven tool.
const SEVEN_ZA: &[u8] = include_bytes!("../vendor/7za/7za.exe");

fn ticket_cache_dir() -> Option<PathBuf> {
    // same config.yaml this tool already resolves (SLSCrackSteam first, SLSsteam fallback) -
    // the cache directory sits right next to it.
    let config = crate::paws_config::find_config_path()?;
    Some(config.parent()?.join("cache"))
}

fn seven_za_path() -> Result<PathBuf, String> {
    let dir = crate::store::data_dir().join("bin");
    std::fs::create_dir_all(&dir).map_err(|e| format!("couldn't create {}: {e}", dir.display()))?;
    let path = dir.join("7za.exe");
    let needs_write = std::fs::metadata(&path).map(|m| m.len() as usize != SEVEN_ZA.len()).unwrap_or(true);
    if needs_write {
        std::fs::write(&path, SEVEN_ZA).map_err(|e| format!("couldn't write 7za.exe: {e}"))?;
    }
    Ok(path)
}

fn extract_zip(zip_path: &PathBuf, dest: &PathBuf) -> Result<(), String> {
    let exe = seven_za_path()?;
    let mut cmd = Command::new(exe);
    cmd.arg("x").arg(zip_path).arg(format!("-o{}", dest.display())).args(["-y", "-bd"]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().map_err(|e| format!("couldn't run 7za: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "7za extract failed: {}",
            String::from_utf8_lossy(&out.stdout).trim()
        ));
    }
    Ok(())
}

/// Fetches and installs the ticket pair for `appid` using the stored API key. Returns a short
/// status string on success.
pub fn fetch_and_install(appid: u64, api_key: &str) -> Result<String, String> {
    if api_key.trim().is_empty() {
        return Err("no API key added yet".into());
    }
    let cache_dir = ticket_cache_dir().ok_or_else(|| "couldn't resolve %AppData%".to_string())?;

    let body = format!("{{\"appId\":\"{appid}\"}}");
    let zip_bytes = crate::http::post_with_headers(
        TICKET_ENDPOINT,
        "SteamBro/1.0.7",
        &[("x-api-key", api_key.trim())],
        body.as_bytes(),
        75,
        16 * 1024 * 1024,
    )?;

    let work = std::env::temp_dir().join(format!("steambro_tickets_{appid}"));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| format!("couldn't stage tickets: {e}"))?;
    let zip_path = work.join("tickets.zip");
    std::fs::write(&zip_path, &zip_bytes).map_err(|e| format!("couldn't write zip: {e}"))?;

    extract_zip(&zip_path, &work)?;

    std::fs::create_dir_all(&cache_dir).map_err(|e| format!("couldn't create ticket cache dir: {e}"))?;
    let mut copied = 0u32;
    for name in [format!("ticket_{appid}.yaml"), format!("encryptedTicket_{appid}.yaml")] {
        let from = find_in(&work, &name);
        if let Some(from) = from {
            let to = cache_dir.join(&name);
            if std::fs::copy(&from, &to).is_ok() {
                copied += 1;
            }
        }
    }
    let _ = std::fs::remove_dir_all(&work);

    if copied == 0 {
        return Err("ticket zip didn't contain the expected files".into());
    }
    Ok(format!("Installed {copied} ticket file(s)."))
}

fn find_in(root: &PathBuf, filename: &str) -> Option<PathBuf> {
    let direct = root.join(filename);
    if direct.is_file() {
        return Some(direct);
    }
    for entry in std::fs::read_dir(root).ok()?.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if let Some(found) = find_in(&p, filename) {
                return Some(found);
            }
        } else if p.file_name().and_then(|n| n.to_str()) == Some(filename) {
            return Some(p);
        }
    }
    None
}

/// Whether both ticket files for `appid` are already sitting in the cache.
pub fn has_ticket(appid: u64) -> bool {
    let Some(dir) = ticket_cache_dir() else { return false };
    dir.join(format!("ticket_{appid}.yaml")).is_file() && dir.join(format!("encryptedTicket_{appid}.yaml")).is_file()
}

const KEY_STATUS_ENDPOINT: &str = "https://vesperdownloader.online/api/app/key-status";

#[derive(Clone, Debug)]
pub struct KeyStatus {
    pub lifetime: bool,
    pub expires_at_utc: Option<String>,
    pub monthly_limit: u64,
    pub remaining: u64,
}

/// Read-only check of the stored API key's remaining time/requests - never spends the monthly budget,
/// unlike the ticket fetch itself.
pub fn fetch_key_status(api_key: &str) -> Result<KeyStatus, String> {
    if api_key.trim().is_empty() {
        return Err("no API key added yet".into());
    }
    let body = format!("{{\"key\":\"{}\"}}", api_key.trim().replace('"', ""));
    let bytes = crate::http::post_with_headers(KEY_STATUS_ENDPOINT, "SteamBro/1.0.7", &[], body.as_bytes(), 10, 64 * 1024)?;
    let text = String::from_utf8(bytes).map_err(|_| "bad response encoding".to_string())?;
    let json: serde_json::Value = serde_json::from_str(&text).map_err(|_| "bad response body".to_string())?;
    if let Some(err) = json.get("error").and_then(|v| v.as_str()) {
        return Err(err.to_string());
    }
    Ok(KeyStatus {
        lifetime: json.get("lifetime").and_then(|v| v.as_bool()).unwrap_or(false),
        expires_at_utc: json.get("expiresAtUtc").and_then(|v| v.as_str()).map(|s| s.to_string()),
        monthly_limit: json.get("monthlyLimit").and_then(|v| v.as_u64()).unwrap_or(0),
        remaining: json.get("remaining").and_then(|v| v.as_u64()).unwrap_or(0),
    })
}
