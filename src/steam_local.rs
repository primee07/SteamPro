//! Local Steam integration & `paws` CLI bridge for SteamBro.
//!
//! All direct `.lua` / `.manifest` installation and removal logic has been
//! replaced by the `paws` CLI (<https://github.com/one-eyed-queen/paws>):
//! - Game bundles (`.zip` / `.lua` + manifests) are still fetched concurrently
//!   using the exact mirror APIs configured in SteamBro (`Skyapi`, `Vesper`,
//!   `Ryuu`, `Sushi`).
//! - Adding a game invokes: `paws --no-update add --file <tmp> --name <name> --json`
//! - Removing a game invokes: `paws --no-update remove <appid> --json`
//! - Checking if a game is added invokes: `paws --no-update remove <appid> --dry-run`

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const DETACHED_PROCESS: u32 = 0x0000_0008;

/// Returns the active Steam path if valid, otherwise auto-detects from the
/// Windows registry or standard drive fallbacks.
pub fn resolve_steam_path(configured: Option<&str>) -> PathBuf {
    if let Some(p) = configured
        && !p.trim().is_empty()
    {
        let pb = PathBuf::from(p.trim());
        if pb.is_dir() {
            return pb;
        }
    }
    detect_steam_path()
}

/// Detects the Steam installation directory from the Windows registry or
/// common filesystem paths.
pub fn detect_steam_path() -> PathBuf {
    #[cfg(windows)]
    {
        let reg_candidates = [
            (r"HKCU\Software\Valve\Steam", "SteamPath"),
            (r"HKLM\SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath"),
            (r"HKLM\SOFTWARE\Valve\Steam", "InstallPath"),
        ];
        for (key, value) in reg_candidates {
            if let Some(val) = reg_query_value(key, value) {
                let pb = PathBuf::from(val.replace('/', "\\"));
                if pb.is_dir() {
                    return pb;
                }
            }
        }
    }

    let fallbacks = [
        r"C:\Program Files (x86)\Steam",
        r"C:\Program Files\Steam",
        r"C:\Steam",
        r"D:\Steam",
        r"E:\Steam",
        r"F:\Steam",
    ];
    for fb in fallbacks {
        let pb = PathBuf::from(fb);
        if pb.is_dir() {
            return pb;
        }
    }

    for drive in ['C', 'D', 'E', 'F', 'G', 'H'] {
        for sub in [
            r"Steam",
            r"Program Files (x86)\Steam",
            r"Program Files\Steam",
            r"Games\Steam",
        ] {
            let pb = PathBuf::from(format!("{drive}:\\{sub}"));
            if pb.join("steam.exe").is_file() {
                return pb;
            }
        }
    }

    PathBuf::from(r"C:\Program Files (x86)\Steam")
}

#[cfg(windows)]
fn reg_query_value(key: &str, value: &str) -> Option<String> {
    let output = Command::new("reg")
        .args(["query", key, "/v", value])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.to_ascii_lowercase().starts_with(&value.to_ascii_lowercase())
            && let Some(idx) = trimmed.find("REG_")
        {
            let after = &trimmed[idx..];
            let mut parts = after.splitn(2, char::is_whitespace);
            let _ty = parts.next();
            if let Some(val) = parts.next() {
                let v = val.trim();
                if !v.is_empty() {
                    return Some(v.to_string());
                }
            }
        }
    }
    None
}

pub fn is_steam_running() -> bool {
    #[cfg(windows)]
    {
        if let Ok(out) = Command::new("tasklist")
            .args(["/fo", "csv", "/nh"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            let lower = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
            return lower.contains("\"steam.exe\"") || lower.contains("\"steamwebhelper.exe\"");
        }
    }
    false
}

pub fn launch_steam(steam_path: &Path) -> Result<String, String> {
    let steam_exe = steam_path.join("steam.exe");
    if !steam_exe.is_file() {
        return Err(format!("steam.exe not found at {}", steam_path.display()));
    }
    #[cfg(windows)]
    {
        Command::new(&steam_exe)
            .current_dir(steam_path)
            .creation_flags(DETACHED_PROCESS)
            .spawn()
            .map_err(|e| format!("Failed to launch Steam: {e}"))?;
        return Ok("Steam launched.".into());
    }
    #[cfg(not(windows))]
    Err("Steam launch is only supported on Windows.".into())
}

pub fn close_steam_gracefully(steam_path: &Path) -> bool {
    #[cfg(windows)]
    {
        let steam_exe = steam_path.join("steam.exe");
        if steam_exe.is_file() {
            let _ = Command::new(&steam_exe)
                .arg("-shutdown")
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }
        for _ in 0..6 {
            if !is_steam_running() {
                return true;
            }
            thread::sleep(Duration::from_millis(500));
        }
        if is_steam_running() {
            let _ = Command::new("taskkill")
                .args(["/F", "/IM", "steam.exe", "/T"])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
            let _ = Command::new("taskkill")
                .args(["/F", "/IM", "steamwebhelper.exe", "/T"])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
            thread::sleep(Duration::from_millis(600));
        }
        return !is_steam_running();
    }
    #[cfg(not(windows))]
    {
        let _ = steam_path;
        true
    }
}

pub fn restart_steam(steam_path: &Path) -> Result<String, String> {
    close_steam_gracefully(steam_path);
    launch_steam(steam_path)
}

pub fn open_folder(path: &Path) -> Result<(), String> {
    let _ = fs::create_dir_all(path);
    #[cfg(windows)]
    {
        Command::new("explorer")
            .arg(path)
            .spawn()
            .map_err(|e| format!("Could not open folder: {e}"))?;
        return Ok(());
    }
    #[cfg(not(windows))]
    Err(format!("Cannot open {} on this platform", path.display()))
}

pub fn pick_steam_folder(initial: Option<&Path>) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let init_str = initial
            .and_then(|p| p.to_str())
            .unwrap_or(r"C:\Program Files (x86)\Steam")
            .replace('\'', "''");
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
             $d.Description = 'Select your Steam installation folder'; \
             $d.SelectedPath = '{init_str}'; \
             if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{ Write-Output $d.SelectedPath }}"
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-Sta", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let chosen = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if chosen.is_empty() {
            return None;
        }
        let pb = PathBuf::from(chosen);
        if pb.is_dir() {
            return Some(pb);
        }
    }
    let _ = initial;
    None
}

// ================================================================ Window minimize (Win32)

#[cfg(windows)]
pub fn minimize_hwnd(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    use windows_sys::Win32::UI::WindowsAndMessaging::{SW_MINIMIZE, ShowWindow};
    unsafe {
        ShowWindow(hwnd as _, SW_MINIMIZE);
    }
}

#[cfg(not(windows))]
pub fn minimize_hwnd(_hwnd: isize) {}

// ================================================================ paws CLI bridge

fn paws_command() -> Command {
    // Prefer `paws` on PATH, then fall back to the standard Windows venv path.
    let mut exe = PathBuf::from("paws");
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let candidate = PathBuf::from(local)
            .join("paws")
            .join("venv")
            .join("Scripts")
            .join("paws.exe");
        if candidate.is_file() {
            exe = candidate;
        }
    }
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

struct Source {
    url: String,
    user_agent: &'static str,
    headers: Vec<(&'static str, &'static str)>,
}

/// Fetches the game bundle (`.zip` or `.lua` + manifests) concurrently from
/// the mirror APIs present in this app (`Skyapi`, `Vesper`, `Ryuu`, `Sushi`).
fn fetch_game_bundle(appid: u64) -> Result<(Vec<u8>, &'static str), String> {
    let sources = vec![
        Source {
            url: format!(
                "https://raw.githubusercontent.com/skyflarefox/Skyapi/refs/heads/main/{appid}.zip"
            ),
            user_agent: "Mozilla/5.0",
            headers: vec![],
        },
        Source {
            url: format!("https://vesperdownloader.online/api/partner/lua?appid={appid}"),
            user_agent: "Mozilla/5.0",
            headers: vec![(
                "x-api-key",
                "zayrix_f94f99112e2dbc76add69d77ea560ba428265bfcaf8761b2",
            )],
        },
        Source {
            url: format!("http://167.235.229.108/{appid}"),
            user_agent: "LuaTools",
            headers: vec![],
        },
        Source {
            url: format!(
                "https://raw.githubusercontent.com/sushi-dev55-alt/sushitools-games-repo-alt/refs/heads/main/{appid}.zip"
            ),
            user_agent: "Mozilla/5.0",
            headers: vec![],
        },
    ];

    let (tx, rx) = mpsc::channel::<Option<Vec<u8>>>();
    for src in sources {
        let tx = tx.clone();
        thread::spawn(move || {
            let res = crate::http::get_with_headers(
                &src.url,
                src.user_agent,
                &src.headers,
                10,
                64 * 1024 * 1024,
            );
            let accepted = res.ok().filter(|data| is_valid_payload(data));
            let _ = tx.send(accepted);
        });
    }
    drop(tx);

    for msg in rx {
        if let Some(bytes) = msg {
            let ext = if is_zip(&bytes) { "zip" } else { "lua" };
            return Ok((bytes, ext));
        }
    }

    Err("Not found in API database for this App ID.".to_string())
}

fn is_zip(data: &[u8]) -> bool {
    data.len() >= 4 && data[0] == b'P' && data[1] == b'K'
}

fn is_valid_payload(data: &[u8]) -> bool {
    if data.len() <= 50 {
        return false;
    }
    if is_zip(data) {
        return true;
    }
    let sample_len = data.len().min(500);
    let text = String::from_utf8_lossy(&data[..sample_len]).to_ascii_lowercase();
    let stripped = text.trim_start();
    !text.contains("<html") && !text.contains("404 not found") && !stripped.starts_with('{')
}

/// Checks whether `appid` is currently added, straight from config.yaml when it can be found -
/// the same answer `paws remove --dry-run` gives, without paying a python interpreter start for
/// every row a library view asks about. Falls back to asking paws itself only when the config
/// can't be located at all (a steam/SLSsteam layout paws itself might still resolve differently).
pub fn has_game_via_paws(appid: u64) -> bool {
    if let Some(answer) = crate::paws_config::has_game_native(appid) {
        return answer;
    }
    let out = paws_command()
        .args(["--no-update", "remove", &appid.to_string(), "--dry-run"])
        .output();
    let Ok(out) = out else {
        return false;
    };
    let stdout = String::from_utf8_lossy(&out.stdout);
    stdout.contains("would remove:")
}

/// Fetches the game's Lua/manifest bundle from SteamBro's mirror APIs and writes it straight into
/// config.yaml natively (see `paws_config`) - no `paws` process spawn at all, for either a plain
/// `.lua` or a `.zip` bundle (extracted with the vendored 7za, see `sevenzip`). Only falls back to
/// the `paws` CLI if config.yaml can't be found at all, same as `has_game`/`remove_game`.
pub fn add_game_via_paws(appid: u64, game_name: &str) -> Result<String, String> {
    let (data, ext) = fetch_game_bundle(appid)?;
    let steam_root = resolve_steam_path(None);
    let steam_root = steam_root.is_dir().then_some(steam_root.as_path());

    if crate::paws_config::find_config_path().is_some() {
        if ext == "lua" {
            let text = String::from_utf8(data).map_err(|_| "bundle isn't valid utf-8 lua text".to_string())?;
            return crate::paws_config::add_bundle_native(appid, game_name, &text, &[], steam_root);
        }
        let work = std::env::temp_dir().join(format!("steambro_bundle_{appid}"));
        let _ = fs::remove_dir_all(&work);
        let zip_path = work.join("bundle.zip");
        fs::create_dir_all(&work).map_err(|e| format!("couldn't stage bundle: {e}"))?;
        fs::write(&zip_path, &data).map_err(|e| format!("couldn't write zip: {e}"))?;
        crate::sevenzip::extract_zip(&zip_path, &work)?;

        let lua_files = crate::sevenzip::find_files_by_ext(&work, "lua");
        let manifest_files = crate::sevenzip::find_files_by_ext(&work, "manifest");
        if lua_files.is_empty() && manifest_files.is_empty() {
            let _ = fs::remove_dir_all(&work);
            return Err("bundle didn't contain a .lua or .manifest file".into());
        }
        let mut lua_text = String::new();
        for f in &lua_files {
            if let Ok(text) = fs::read_to_string(f) {
                lua_text.push('\n');
                lua_text.push_str(&text);
            }
        }
        let result = crate::paws_config::add_bundle_native(appid, game_name, &lua_text, &manifest_files, steam_root);
        let _ = fs::remove_dir_all(&work);
        return result;
    }

    let tmp_path = std::env::temp_dir().join(format!("steambro_paws_{appid}.{ext}"));
    fs::write(&tmp_path, &data).map_err(|e| format!("Failed to stage bundle: {e}"))?;

    let mut cmd = paws_command();
    cmd.args(["--no-update", "add", "--file"]);
    cmd.arg(&tmp_path);
    if !game_name.trim().is_empty() {
        cmd.args(["--name", game_name.trim()]);
    }
    cmd.arg("--json");

    let output = cmd.output();
    let _ = fs::remove_file(&tmp_path);

    let output = output.map_err(|e| format!("Failed to run paws CLI: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&stdout)
        && let Some(res) = json.get("result")
    {
        if res.get("free").and_then(|v| v.as_bool()).unwrap_or(false) {
            return Err("Game is free on Steam — nothing to add.".into());
        }
        let errs = res
            .get("errors")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        if !errs.is_empty() {
            let msg = errs
                .iter()
                .filter_map(|e| e.as_str())
                .collect::<Vec<_>>()
                .join("; ");
            return Err(format!("paws error: {msg}"));
        }
        let added = res.get("added").and_then(|v| v.as_u64()).unwrap_or(0);
        let applied = res.get("applied").and_then(|v| v.as_u64()).unwrap_or(0);
        return Ok(if added > 0 {
            format!("Added via paws ({added} entries).")
        } else if applied > 0 {
            format!("Updated via paws ({applied} changes).")
        } else {
            "Already added in paws.".to_string()
        });
    }

    if !output.status.success() {
        let msg = if !stderr.is_empty() { stderr } else { stdout };
        return Err(if msg.is_empty() {
            "paws add failed.".into()
        } else {
            msg
        });
    }

    Ok("Added via paws.".to_string())
}

/// Removes a game straight from config.yaml when it's found there, falling back to the `paws`
/// CLI (`paws --no-update remove <appid> --json`) when it isn't - same reasoning as the add path.
pub fn remove_game_via_paws(appid: u64) -> Result<u64, String> {
    if crate::paws_config::find_config_path().is_some() {
        return crate::paws_config::remove_game_native(appid);
    }
    let output = paws_command()
        .args(["--no-update", "remove", &appid.to_string(), "--json"])
        .output()
        .map_err(|e| format!("Failed to run paws CLI: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

    if !output.status.success() {
        let msg = if !stderr.is_empty() { stderr } else { stdout };
        return Err(if msg.is_empty() {
            "paws remove failed.".into()
        } else {
            msg
        });
    }

    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&stdout)
        && let Some(removed) = json.get("removed").and_then(|v| v.as_u64())
    {
        return Ok(removed);
    }

    Ok(0)
}
