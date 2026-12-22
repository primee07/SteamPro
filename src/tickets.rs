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

fn ticket_cache_dir() -> Option<PathBuf> {
    // same config.yaml this tool already resolves (SLSCrackSteam first, SLSsteam fallback) -
    // the cache directory sits right next to it.
    let config = crate::paws_config::find_config_path()?;
    Some(config.parent()?.join("cache"))
}

fn extract_zip(zip_path: &PathBuf, dest: &PathBuf) -> Result<(), String> {
    // no zip/inflate crate is vendored (steambro builds fully offline) - bsdtar has shipped
    // with windows since 10.0.17063 and reads deflate zips natively, so this needs nothing new.
    let mut cmd = Command::new("tar");
    cmd.args(["-xf"]).arg(zip_path).args(["-C"]).arg(dest);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().map_err(|e| format!("couldn't run tar: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "tar extract failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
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
