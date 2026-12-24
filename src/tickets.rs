//! Fetches a game's Steam ownership + encrypted ticket from Vesper's `sls-ticket` API (gated by
//! the user's own API key, see `store::State::api_key`) and drops both files straight into
//! SLSsteam's ticket cache, same as the manual flow (paste tickets -> paws TUI add -> restart
//! steam) this automates away.

use std::path::PathBuf;

const TICKET_ENDPOINT: &str = "https://vesperdownloader.online/api/app/sls-ticket";

fn ticket_cache_dir() -> Option<PathBuf> {
    // same config.yaml this tool already resolves (SLSsteam, the only path the real hook
    // reads) - the cache directory sits right next to it.
    let config = crate::paws_config::find_config_path()?;
    Some(config.parent()?.join("cache"))
}

/// Fetches and installs the ticket pair for `appid` using the stored API key. Returns a short
/// status string on success. Every step (whether the mint actually happened, what came back, and
/// where the files landed) goes into the same local add-game log steambro's add flow writes, so
/// "is a ticket even being made" never has to be guessed at again.
pub fn fetch_and_install(appid: u64, api_key: &str) -> Result<String, String> {
    let mut log = crate::applog::AddLog::new(appid);
    log.step("--- ticket fetch ---");
    let result = fetch_and_install_logged(appid, api_key, &mut log);
    match &result {
        Ok(msg) => log.step(format!("ticket fetch result: ok - {msg}")),
        Err(e) => log.step(format!("ticket fetch result: FAILED - {e}")),
    }
    log.flush();
    result
}

fn fetch_and_install_logged(appid: u64, api_key: &str, log: &mut crate::applog::AddLog) -> Result<String, String> {
    if api_key.trim().is_empty() {
        log.step("no API key stored - skipping ticket mint");
        return Err("no API key added yet".into());
    }
    let cache_dir = ticket_cache_dir().ok_or_else(|| "couldn't resolve %AppData%".to_string())?;
    log.step(format!("ticket cache dir: {}", cache_dir.display()));

    let body = format!("{{\"appId\":\"{appid}\"}}");
    log.step(format!("POST {TICKET_ENDPOINT} appId={appid}"));
    let zip_bytes = crate::http::post_with_headers(
        TICKET_ENDPOINT,
        "SteamBro/1.0.7",
        &[("x-api-key", api_key.trim())],
        body.as_bytes(),
        75,
        16 * 1024 * 1024,
    )
    .map_err(|e| {
        // "no owning account found" is the bot's own wording for "nobody in the pool owns this
        // game, so no ticket can ever be minted for it" - a different, final answer from a
        // transient network/auth failure, worth its own clear message instead of a raw http error.
        if e.contains("no owning account found") {
            "Game is not available for tickets.".to_string()
        } else {
            e
        }
    })?;
    log.step(format!("ticket zip received: {} byte(s)", zip_bytes.len()));

    let work = std::env::temp_dir().join(format!("steambro_tickets_{appid}"));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| format!("couldn't stage tickets: {e}"))?;
    let zip_path = work.join("tickets.zip");
    std::fs::write(&zip_path, &zip_bytes).map_err(|e| format!("couldn't write zip: {e}"))?;

    crate::sevenzip::extract_zip(&zip_path, &work)?;

    std::fs::create_dir_all(&cache_dir).map_err(|e| format!("couldn't create ticket cache dir: {e}"))?;
    let mut copied = 0u32;
    for name in [format!("ticket_{appid}.yaml"), format!("encryptedTicket_{appid}.yaml")] {
        let from = find_in(&work, &name);
        match from {
            Some(from) => {
                let to = cache_dir.join(&name);
                if std::fs::copy(&from, &to).is_ok() {
                    copied += 1;
                    log.step(format!("ticket file installed: {name}"));
                } else {
                    log.step(format!("ticket file FAILED to copy: {name}"));
                }
            }
            None => log.step(format!("ticket zip did not contain {name}")),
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
