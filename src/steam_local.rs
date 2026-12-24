//! Local Steam integration & `paws` CLI bridge for SteamBro.
//!
//! All direct `.lua` / `.manifest` installation and removal logic has been
//! replaced by the `paws` CLI (<https://github.com/one-eyed-queen/paws>):
//! - Game bundles (`.zip` of lua + manifests) are fetched from SteamDaddy
//!   (`steamdaddy.duckdns.org`) - the only one of the five sources this app has
//!   tried that actually has complete, real bundles instead of 404s or key-only
//!   stubs.
//! - Adding a game invokes: `paws --no-update add --file <tmp> --name <name> --json`
//! - Removing a game invokes: `paws --no-update remove <appid> --json`
//! - Checking if a game is added invokes: `paws --no-update remove <appid> --dry-run`

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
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

const CRACKSTEAM_DLL_URL: &str = "https://github.com/AroseEditor/hammer/releases/download/v1.0.7/dwmapi.dll";

// every filename a prior loader generation (OpenSteamTool, the version.dll-proxy build, and this
// one's own previous dwmapi.dll) could have left sitting in the Steam folder - all deleted before
// the fresh payload goes in, so two loaders never side-load into the same steam.exe at once.
const OLD_LOADER_FILES: [&str; 6] = ["OpenSteamTool.dll", "xinput1_4.dll", "version.dll.disabled", "dwmapi.dll", "version.lib", "dwmapi.lib"];

/// Stops Steam, clears out every previous loader generation's leftover files, downloads the
/// current CrackSteam payload and drops it in as `dwmapi.dll` (the exact name confirmed side-
/// loading into steam.exe on this machine), then starts Steam back up. `progress(step, label)`
/// fires once per stage (`net::CRACKSTEAM_TOTAL_STEPS` stages total) so the UI can show a real bar
/// instead of a spinner.
pub fn install_cracksteam(steam_root: &Path, mut progress: impl FnMut(u8, &str)) -> Result<String, String> {
    let mut log = crate::applog::AddLog::for_task("cracksteam install");
    log.step(format!("steam root: {}", steam_root.display()));
    let target = steam_root.join("dwmapi.dll");

    progress(1, "Checking CrackSteam…");
    log.step(format!("GET {CRACKSTEAM_DLL_URL}"));
    // a ~30MB release asset behind GitHub's redirect to its CDN occasionally stalls WinHTTP's
    // proxy-detection/handshake path well short of a real dead link (confirmed separately: a
    // plain curl to the same URL completes in a few seconds) - one retry after a short pause
    // clears a transient stall without masking a genuinely broken URL, which still fails twice.
    let mut attempt = 0u32;
    let bytes = loop {
        attempt += 1;
        match crate::http::get(CRACKSTEAM_DLL_URL, 120, 64 * 1024 * 1024) {
            Ok(b) => break b,
            Err(e) if attempt < 2 => {
                log.step(format!("download attempt {attempt} failed, retrying: {e}"));
                std::thread::sleep(Duration::from_secs(2));
            }
            Err(e) => {
                // this exact redirect (github.com -> a release-assets.githubusercontent.com 302
                // with a mid-handshake TLS renegotiation) has been confirmed to hang WinHTTP past
                // any timeout while curl.exe's own schannel usage completes in seconds - fall back
                // to it rather than fail outright once the normal client has genuinely given up.
                log.step(format!("WinHTTP download failed after {attempt} attempt(s): {e} - falling back to curl.exe"));
                match crate::http::get_via_curl(CRACKSTEAM_DLL_URL, 60, 64 * 1024 * 1024) {
                    Ok(b) => break b,
                    Err(curl_err) => {
                        log.step(format!("curl.exe fallback also FAILED: {curl_err}"));
                        log.flush();
                        return Err(format!("couldn't download CrackSteam: {e}"));
                    }
                }
            }
        }
    };
    if bytes.len() < 500_000 {
        log.step(format!("download looked too small ({} bytes) - aborting before install", bytes.len()));
        log.flush();
        return Err("the downloaded file is too small to be the real payload - aborting".to_string());
    }
    log.step(format!("downloaded {} byte(s)", bytes.len()));

    let already_installed = fs::metadata(&target).map(|m| m.len() as usize == bytes.len()).unwrap_or(false);
    if already_installed {
        log.step(format!("{} already matches the current build's size exactly - treating as installed", target.display()));
        if !is_steam_running() {
            progress(5, "Starting Steam…");
            let launch = launch_steam(steam_root);
            match &launch {
                Ok(_) => log.step("steam launched"),
                Err(e) => log.step(format!("steam launch FAILED: {e}")),
            }
            log.flush();
            launch?;
        } else {
            progress(5, "Already installed.");
            log.flush();
        }
        return Ok("CrackSteam is already installed and matches the latest build - nothing to change.".to_string());
    }

    progress(2, "Stopping Steam…");
    if is_steam_running() {
        let stopped = close_steam_gracefully(steam_root);
        log.step(format!("steam stop: {}", if stopped { "ok" } else { "still running, continuing anyway" }));
    } else {
        log.step("steam wasn't running");
    }

    progress(3, "Removing old loader files…");
    let mut removed = 0u32;
    for name in OLD_LOADER_FILES {
        let p = steam_root.join(name);
        if p.is_file() {
            match fs::remove_file(&p) {
                Ok(()) => {
                    removed += 1;
                    log.step(format!("removed {name}"));
                }
                Err(e) => log.step(format!("couldn't remove {name}: {e}")),
            }
        }
    }

    progress(4, "Installing CrackSteam…");
    if let Err(e) = fs::write(&target, &bytes) {
        log.step(format!("write FAILED: {e}"));
        log.flush();
        return Err(format!("couldn't write {}: {e}", target.display()));
    }
    log.step(format!("wrote {}", target.display()));

    progress(5, "Starting Steam…");
    let launch = launch_steam(steam_root);
    match &launch {
        Ok(_) => log.step("steam launched"),
        Err(e) => log.step(format!("steam launch FAILED: {e}")),
    }
    log.flush();
    launch?;

    Ok(format!("CrackSteam is now finally added ({removed} old file(s) removed, {} bytes installed).", bytes.len()))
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

// ================================================================ Local Steam profiles

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalAccount {
    pub steamid64: String,
    pub account_name: String,
    pub persona_name: String,
    pub auto_login: bool,
    pub most_recent: bool,
    pub timestamp: u64,
}

impl LocalAccount {
    pub fn display_name(&self) -> &str {
        if !self.persona_name.trim().is_empty() {
            self.persona_name.trim()
        } else if !self.account_name.trim().is_empty() {
            self.account_name.trim()
        } else {
            self.steamid64.as_str()
        }
    }
}

#[derive(Debug)]
enum VdfValue {
    Text(String),
    Object(Vec<(String, VdfValue)>),
}

impl VdfValue {
    fn as_object(&self) -> Option<&[(String, VdfValue)]> {
        match self {
            Self::Object(children) => Some(children),
            Self::Text(_) => None,
        }
    }

    fn get(&self, key: &str) -> Option<&VdfValue> {
        self.as_object()?
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v)
    }

    fn text(&self) -> Option<&str> {
        match self {
            Self::Text(s) => Some(s),
            Self::Object(_) => None,
        }
    }

    fn str(&self, key: &str) -> &str {
        self.get(key).and_then(VdfValue::text).unwrap_or("")
    }
}

#[derive(Debug, PartialEq)]
enum VdfToken {
    Text(String),
    Open,
    Close,
}

fn vdf_tokens(src: &str) -> Vec<VdfToken> {
    let chars: Vec<char> = src.trim_start_matches('\u{feff}').chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '{' {
            out.push(VdfToken::Open);
            i += 1;
            continue;
        }
        if c == '}' {
            out.push(VdfToken::Close);
            i += 1;
            continue;
        }
        if c == '"' {
            i += 1;
            let mut s = String::new();
            while i < chars.len() {
                let ch = chars[i];
                if ch == '\\' && i + 1 < chars.len() {
                    let next = chars[i + 1];
                    match next {
                        'n' => s.push('\n'),
                        't' => s.push('\t'),
                        _ => s.push(next),
                    }
                    i += 2;
                    continue;
                }
                if ch == '"' {
                    i += 1;
                    break;
                }
                s.push(ch);
                i += 1;
            }
            out.push(VdfToken::Text(s));
            continue;
        }
        let start = i;
        while i < chars.len()
            && !chars[i].is_whitespace()
            && chars[i] != '{'
            && chars[i] != '}'
            && chars[i] != '"'
        {
            i += 1;
        }
        if i > start {
            out.push(VdfToken::Text(chars[start..i].iter().collect()));
        } else {
            i += 1;
        }
    }
    out
}

fn parse_vdf_object(tokens: &[VdfToken], pos: &mut usize) -> Vec<(String, VdfValue)> {
    let mut out = Vec::new();
    while *pos < tokens.len() {
        match &tokens[*pos] {
            VdfToken::Close => {
                *pos += 1;
                break;
            }
            VdfToken::Open => {
                *pos += 1;
            }
            VdfToken::Text(key) => {
                let key = key.clone();
                *pos += 1;
                if *pos >= tokens.len() {
                    break;
                }
                match &tokens[*pos] {
                    VdfToken::Text(value) => {
                        out.push((key, VdfValue::Text(value.clone())));
                        *pos += 1;
                    }
                    VdfToken::Open => {
                        *pos += 1;
                        let children = parse_vdf_object(tokens, pos);
                        out.push((key, VdfValue::Object(children)));
                    }
                    VdfToken::Close => {
                        *pos += 1;
                        break;
                    }
                }
            }
        }
    }
    out
}

/// Parses the local accounts listed in Steam's `config/loginusers.vdf`.
pub fn parse_login_users(text: &str) -> Vec<LocalAccount> {
    let tokens = vdf_tokens(text);
    let mut pos = 0;
    let root = VdfValue::Object(parse_vdf_object(&tokens, &mut pos));
    let Some(users) = root.get("users").and_then(VdfValue::as_object) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (steamid64, node) in users {
        if steamid64.is_empty() || !steamid64.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let account_name = node.str("AccountName").trim().to_string();
        let persona_name = node.str("PersonaName").trim().to_string();
        if account_name.is_empty() && persona_name.is_empty() {
            continue;
        }
        let truthy = |v: &str| matches!(v.trim(), "1" | "true" | "True");
        let auto_login = truthy(node.str("AutoLogin")) || truthy(node.str("AllowAutoLogin"));
        let most_recent = truthy(node.str("MostRecent"));
        let timestamp = node.str("Timestamp").trim().parse::<u64>().unwrap_or(0);
        out.push(LocalAccount {
            steamid64: steamid64.clone(),
            account_name,
            persona_name,
            auto_login,
            most_recent,
            timestamp,
        });
    }
    out.sort_by(|a, b| {
        b.most_recent
            .cmp(&a.most_recent)
            .then_with(|| b.auto_login.cmp(&a.auto_login))
            .then_with(|| b.timestamp.cmp(&a.timestamp))
            .then_with(|| a.steamid64.cmp(&b.steamid64))
    });
    out
}

pub fn load_local_accounts(steam_path: &Path) -> Vec<LocalAccount> {
    let path = steam_path.join("config").join("loginusers.vdf");
    fs::read_to_string(path).map(|t| parse_login_users(&t)).unwrap_or_default()
}

/// Local Steam client avatar cache (`config/avatarcache/<steamid>.<ext>`), mapped
/// to `local:` URLs the image workers can read without hitting the network.
pub fn local_avatar_urls(steam_path: &Path, accounts: &[LocalAccount]) -> HashMap<String, String> {
    let dir = steam_path.join("config").join("avatarcache");
    let mut out = HashMap::new();
    for acc in accounts {
        for ext in ["png", "jpg", "jpeg"] {
            let p = dir.join(format!("{}.{ext}", acc.steamid64));
            if p.is_file() {
                out.insert(acc.steamid64.clone(), format!("local:{}", p.display()));
                break;
            }
        }
    }
    out
}

fn xml_tag_text(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let rest = &xml[start..];
    let end = rest.find(&close)?;
    let mut body = rest[..end].trim();
    if let Some(inner) = body.strip_prefix("<![CDATA[") {
        body = inner.strip_suffix("]]>").unwrap_or(inner).trim();
    }
    if body.is_empty() {
        None
    } else {
        Some(body.to_string())
    }
}

/// Public fallback avatar lookup via Steam Community's profile XML.
pub fn fetch_profile_avatar_url(steamid64: &str) -> Option<String> {
    if steamid64.is_empty() || !steamid64.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let url = format!("https://steamcommunity.com/profiles/{steamid64}/?xml=1");
    let bytes = crate::http::get(&url, 12, 2 * 1024 * 1024).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let avatar = xml_tag_text(&text, "avatarFull")?;
    if avatar.starts_with("https://") || avatar.starts_with("http://") {
        Some(avatar)
    } else {
        None
    }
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

/// Vesper's own proxy in front of SteamDaddy - the client never talks to or even knows the real
/// upstream URL/token scheme. No API key needed, just a per-machine hwid the server rate-limits
/// on and forwards as SteamDaddy's own token, so every machine keeps its own independent quota
/// there instead of this app funneling every user through one shared, easily-exhausted token.
const VESPER_SLS_LUA_ENDPOINT: &str = "https://vesperdownloader.online/api/app/sls-lua";

/// The motherboard UUID (`Win32_ComputerSystemProduct.UUID`) and nothing else - computed once and
/// cached, since it never changes mid-run and shelling to PowerShell for it on every add would be
/// wasteful. Sent to Vesper as plain text; the server only ever format-checks it as a UUID before
/// using it, never executes or interprets it any other way.
fn machine_hwid() -> String {
    use std::sync::OnceLock;
    static HWID: OnceLock<String> = OnceLock::new();
    HWID.get_or_init(machine_uuid).clone()
}

#[cfg(windows)]
fn machine_uuid() -> String {
    Command::new("powershell")
        .args(["-NoProfile", "-Command", "(Get-WmiObject -Class Win32_ComputerSystemProduct).UUID"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

#[cfg(not(windows))]
fn machine_uuid() -> String {
    "unknown".to_string()
}

/// What `fetch_game_bundle` got back on top of the raw bundle bytes - the monthly download quota
/// is enforced server-side (35/month per hwid, 100/month with a valid API key), and the server
/// hands the remaining count and whether a supplied key turned out dead back as response headers.
struct BundleFetch {
    data: Vec<u8>,
    ext: &'static str,
    downloads_remaining: Option<u64>,
    key_invalid: bool,
}

/// Fetches the game bundle (always a `.zip` of lua + manifests) through Vesper's own hidden proxy
/// in front of SteamDaddy - the one real upstream source left after the other four mirrors turned
/// out to be dead (three 404 on every appid, not just a missing title) or stub-only (one real
/// depot key with no manifest to go with it, even for AAA releases). `api_key`, if given, raises
/// the server's per-hwid monthly download limit from 20 to 100 - the key is only ever checked
/// read-only here, never consumed, same as the separate ticket-budget check.
fn fetch_game_bundle(appid: u64, api_key: Option<&str>) -> Result<BundleFetch, String> {
    let key_part = match api_key {
        Some(k) if !k.trim().is_empty() => format!(",\"apiKey\":\"{}\"", k.trim().replace('"', "")),
        _ => String::new(),
    };
    let body = format!("{{\"appid\":\"{appid}\",\"hwid\":\"{}\"{key_part}}}", machine_hwid());
    let (data, headers) = crate::http::post_capturing_headers(
        VESPER_SLS_LUA_ENDPOINT,
        "SteamBro/1.0.7",
        &[],
        body.as_bytes(),
        60,
        64 * 1024 * 1024,
        &["X-Downloads-Remaining", "X-Key-Invalid"],
    )
    .map_err(|e| parse_error_json(&e).0)?;
    let offset = data
        .windows(4)
        .position(|w| w == b"PK\x03\x04")
        .ok_or_else(|| "the response didn't contain a zip payload".to_string())?;
    let downloads_remaining = headers.get("X-Downloads-Remaining").and_then(|v| v.parse::<u64>().ok());
    let key_invalid = headers.get("X-Key-Invalid").map(|v| v == "1").unwrap_or(false);
    Ok(BundleFetch { data: data[offset..].to_vec(), ext: "zip", downloads_remaining, key_invalid })
}

/// The proxy's (and SteamDaddy's own) error body is `{"error":"<message>",...}`, sometimes with a
/// `keyInvalid` flag alongside it - surfaced through `http.rs` as `"HTTP <code>: <body>"`; pull
/// the real message (and that flag) back out instead of showing the raw status+JSON to the user.
fn parse_error_json(e: &str) -> (String, bool) {
    if let Some(json_start) = e.find('{')
        && let Ok(v) = serde_json::from_str::<serde_json::Value>(&e[json_start..])
    {
        let msg = v.get("error").and_then(|x| x.as_str()).map(str::to_string).unwrap_or_else(|| e.to_string());
        let key_invalid = v.get("keyInvalid").and_then(|x| x.as_bool()).unwrap_or(false);
        return (msg, key_invalid);
    }
    (e.to_string(), false)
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

/// Result of a successful add: the user-facing message, the remaining monthly download count the
/// server reported (if it did), and whether a stored API key turned out dead so the caller can
/// clear it. A failed add stays a plain `Err(String)` - the error text already says why.
pub struct AddOutcome {
    pub message: String,
    pub downloads_remaining: Option<u64>,
    pub key_invalid: bool,
}

/// Fetches the game's Lua/manifest bundle from SteamBro's mirror APIs and writes it straight into
/// config.yaml natively (see `paws_config`) - no `paws` process spawn at all, for either a plain
/// `.lua` or a `.zip` bundle (extracted with the vendored 7za, see `sevenzip`). Only falls back to
/// the `paws` CLI if config.yaml can't be found at all, same as `has_game`/`remove_game`.
pub fn add_game_via_paws(appid: u64, game_name: &str, api_key: Option<&str>) -> Result<AddOutcome, String> {
    let mut log = crate::applog::AddLog::new(appid);
    let result = add_game_via_paws_logged(appid, game_name, api_key, &mut log);
    log.flush();
    result
}

fn add_game_via_paws_logged(appid: u64, game_name: &str, api_key: Option<&str>, log: &mut crate::applog::AddLog) -> Result<AddOutcome, String> {
    log.step(format!("fetching bundle for {game_name} ({appid}) from mirrors"));
    let bundle = fetch_game_bundle(appid, api_key)?;
    let (data, ext) = (bundle.data, bundle.ext);
    log.step(format!("bundle fetched: {} byte(s), ext={ext}", data.len()));
    if let Some(remaining) = bundle.downloads_remaining {
        log.step(format!("downloads remaining this month: {remaining}"));
    }
    if bundle.key_invalid {
        log.step("stored API key is expired/revoked - server fell back to the free quota");
    }
    let steam_root = resolve_steam_path(None);
    let steam_root = steam_root.is_dir().then_some(steam_root.as_path());
    if let Some(root) = steam_root {
        log.step(format!("steam root: {}", root.display()));
    } else {
        log.step("steam root not found/not a directory");
    }

    let downloads_remaining = bundle.downloads_remaining;
    let key_invalid = bundle.key_invalid;
    let wrap = move |message: String| AddOutcome { message, downloads_remaining, key_invalid };

    if crate::paws_config::find_config_path().is_some() {
        if ext == "lua" {
            let text = String::from_utf8(data).map_err(|_| "bundle isn't valid utf-8 lua text".to_string())?;
            return crate::paws_config::add_bundle_native(appid, game_name, &text, &[], steam_root, log).map(wrap);
        }
        let work = std::env::temp_dir().join(format!("steambro_bundle_{appid}"));
        let _ = fs::remove_dir_all(&work);
        let zip_path = work.join("bundle.zip");
        fs::create_dir_all(&work).map_err(|e| format!("couldn't stage bundle: {e}"))?;
        fs::write(&zip_path, &data).map_err(|e| format!("couldn't write zip: {e}"))?;
        crate::sevenzip::extract_zip(&zip_path, &work)?;

        let lua_files = crate::sevenzip::find_files_by_ext(&work, "lua");
        let manifest_files = crate::sevenzip::find_files_by_ext(&work, "manifest");
        log.step(format!("zip extracted: {} lua file(s), {} manifest file(s)", lua_files.len(), manifest_files.len()));
        if lua_files.is_empty() && manifest_files.is_empty() {
            let _ = fs::remove_dir_all(&work);
            log.step("bundle had neither a .lua nor a .manifest file - aborting");
            return Err("bundle didn't contain a .lua or .manifest file".into());
        }
        let mut lua_text = String::new();
        for f in &lua_files {
            if let Ok(text) = fs::read_to_string(f) {
                lua_text.push('\n');
                lua_text.push_str(&text);
            }
        }
        let result = crate::paws_config::add_bundle_native(appid, game_name, &lua_text, &manifest_files, steam_root, log).map(wrap);
        let _ = fs::remove_dir_all(&work);
        return result;
    }
    log.step("config.yaml not found anywhere - falling back to the paws CLI");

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
        return Ok(wrap(if added > 0 {
            format!("Added via paws ({added} entries).")
        } else if applied > 0 {
            format!("Updated via paws ({applied} changes).")
        } else {
            "Already added in paws.".to_string()
        }));
    }

    if !output.status.success() {
        let msg = if !stderr.is_empty() { stderr } else { stdout };
        return Err(if msg.is_empty() {
            "paws add failed.".into()
        } else {
            msg
        });
    }

    Ok(wrap("Added via paws.".to_string()))
}

/// Removes a game straight from config.yaml when it's found there, falling back to the `paws`
/// CLI (`paws --no-update remove <appid> --json`) when it isn't - same reasoning as the add path.
pub fn remove_game_via_paws(appid: u64) -> Result<u64, String> {
    if crate::paws_config::find_config_path().is_some() {
        let steam_root = resolve_steam_path(None);
        let steam_root = steam_root.is_dir().then_some(steam_root.as_path());
        return crate::paws_config::remove_game_native(appid, steam_root);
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
