use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};

use crate::store::DiscordProfile;

/// Set this to your Discord Application's Client ID (from https://discord.com/developers/applications)
/// and add `http://127.0.0.1:48912/callback` under OAuth2 -> Redirects.
const DISCORD_CLIENT_ID: Option<&str> = Some("1587397256238080133");
const PRESENCE_ENDPOINT: Option<&str> = None;
const REDIRECT_PORT: u16 = 48912;

#[derive(Clone, Debug, Default)]
pub struct DiscordPresence {
    pub status: String,
    pub custom_status: Option<String>,
    pub activity_kind: Option<String>,
    pub activity_name: Option<String>,
    pub activity_details: Option<String>,
    pub activity_state: Option<String>,
}

pub fn fetch_presence(user_id: &str) -> Result<Option<DiscordPresence>, String> {
    let Some(base) = PRESENCE_ENDPOINT.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let sep = if base.contains('?') { '&' } else { '?' };
    let url = format!("{base}{sep}id={user_id}");
    let bytes = crate::http::get(&url, 8, 64 * 1024)?;
    let v: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|e| format!("Invalid presence JSON: {e}"))?;
    let status = v
        .get("status")
        .and_then(|x| x.as_str())
        .unwrap_or("offline")
        .to_string();
    let custom_status = v
        .get("customStatus")
        .and_then(|x| x.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let act = v.get("activity");
    let activity_kind = act.and_then(|a| a.get("kind")).and_then(|x| x.as_str()).map(str::to_string);
    let activity_name = act.and_then(|a| a.get("name")).and_then(|x| x.as_str()).map(str::to_string);
    let activity_details = act.and_then(|a| a.get("details")).and_then(|x| x.as_str()).map(str::to_string);
    let activity_state = act.and_then(|a| a.get("state")).and_then(|x| x.as_str()).map(str::to_string);
    Ok(Some(DiscordPresence {
        status,
        custom_status,
        activity_kind,
        activity_name,
        activity_details,
        activity_state,
    }))
}

pub fn is_configured() -> bool {
    DISCORD_CLIENT_ID.is_some_and(|id| !id.trim().is_empty())
}

pub fn link_account() -> Result<(DiscordProfile, String), String> {
    let client_id = DISCORD_CLIENT_ID
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            "Discord Client ID is not configured yet (set DISCORD_CLIENT_ID in src/discord.rs).".to_string()
        })?;

    let listener = TcpListener::bind(("127.0.0.1", REDIRECT_PORT))
        .map_err(|e| format!("Couldn't start local OAuth callback on port {REDIRECT_PORT}: {e}"))?;
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("Failed to configure OAuth listener: {e}"))?;

    let redirect_uri = format!("http%3A%2F%2F127.0.0.1%3A{REDIRECT_PORT}%2Fcallback");
    let auth_url = format!(
        "https://discord.com/oauth2/authorize?client_id={client_id}&response_type=token&redirect_uri={redirect_uri}&scope=identify"
    );
    crate::http::open_external(&auth_url)?;

    let token = wait_for_oauth_token(&listener, Duration::from_secs(120))?;
    let profile = fetch_me(&token)?;
    Ok((profile, token))
}

fn wait_for_oauth_token(listener: &TcpListener, timeout: Duration) -> Result<String, String> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first_line = req.lines().next().unwrap_or("");
                let path = first_line.split_whitespace().nth(1).unwrap_or("/");

                if path.starts_with("/token?") {
                    let query = path.split_once('?').map(|(_, q)| q).unwrap_or("");
                    for pair in query.split('&') {
                        if let Some((k, v)) = pair.split_once('=') {
                            if k == "access_token" && !v.is_empty() {
                                let resp = "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\nok";
                                let _ = stream.write_all(resp.as_bytes());
                                return Ok(urldecode(v));
                            }
                            if k == "error" && !v.is_empty() {
                                let resp = "HTTP/1.1 400 Bad Request\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\nerror";
                                let _ = stream.write_all(resp.as_bytes());
                                return Err(format!("Discord OAuth failed: {}", urldecode(v)));
                            }
                        }
                    }
                }

                // Serve the fragment-bridge page on /callback so `#access_token=...` is forwarded to /token.
                let html = concat!(
                    "<!doctype html><html><head><meta charset='utf-8'><title>SteamBro - Discord Link</title>",
                    "<style>body{background:#0b0b0e;color:#e4e4e7;font-family:system-ui,sans-serif;display:flex;align-items:center;justify-content:center;height:100vh;margin:0}",
                    ".box{background:#141419;border:1px solid rgba(255,255,255,.12);border-radius:12px;padding:24px 32px;text-align:center}</style></head>",
                    "<body><div class='box'><h3 id='t'>Completing Discord link…</h3><p id='s'>You can close this tab once done.</p></div>",
                    "<script>",
                    "const h=new URLSearchParams(location.hash.slice(1));",
                    "const tok=h.get('access_token'), err=h.get('error');",
                    "if(tok){fetch('/token?access_token='+encodeURIComponent(tok)).then(()=>{document.getElementById('t').textContent='Discord Linked!';document.getElementById('s').textContent='You can close this tab and return to SteamBro.';});}",
                    "else if(err){fetch('/token?error='+encodeURIComponent(err)).then(()=>{document.getElementById('t').textContent='Authorization Cancelled';});}",
                    "else{document.getElementById('t').textContent='Waiting for token…';}",
                    "</script></body></html>"
                );
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    html.len(),
                    html
                );
                let _ = stream.write_all(resp.as_bytes());
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(80));
            }
            Err(e) => return Err(format!("OAuth listener error: {e}")),
        }
    }
    Err("Discord login timed out — please try again.".to_string())
}

fn fetch_me(access_token: &str) -> Result<DiscordProfile, String> {
    let auth = format!("Bearer {access_token}");
    let bytes = crate::http::get_with_headers(
        "https://discord.com/api/v10/users/@me",
        "SteamBro/1.1",
        &[("Authorization", auth.as_str())],
        15,
        256 * 1024,
    )?;
    let v: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|e| format!("Invalid Discord user JSON: {e}"))?;
    let id = v
        .get("id")
        .and_then(|x| x.as_str())
        .ok_or_else(|| "Discord response missing user id".to_string())?
        .to_string();
    let username = v
        .get("username")
        .and_then(|x| x.as_str())
        .unwrap_or("discord_user")
        .to_string();
    let global_name = v
        .get("global_name")
        .and_then(|x| x.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let avatar_hash = v.get("avatar").and_then(|x| x.as_str()).filter(|s| !s.is_empty());
    let avatar_url = Some(match avatar_hash {
        Some(hash) => {
            let ext = if hash.starts_with("a_") { "gif" } else { "png" };
            format!("https://cdn.discordapp.com/avatars/{id}/{hash}.{ext}?size=128")
        }
        None => {
            let idx = (id.parse::<u64>().unwrap_or(0) >> 22) % 6;
            format!("https://cdn.discordapp.com/embed/avatars/{idx}.png")
        }
    });

    let banner_url = v
        .get("banner")
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
        .map(|hash| {
            let ext = if hash.starts_with("a_") { "gif" } else { "png" };
            format!("https://cdn.discordapp.com/banners/{id}/{hash}.{ext}?size=480")
        });

    let accent_color = v
        .get("accent_color")
        .and_then(|x| x.as_u64())
        .map(|c| c as u32)
        .or_else(|| {
            v.get("banner_color")
                .and_then(|x| x.as_str())
                .and_then(|s| u32::from_str_radix(s.trim_start_matches('#'), 16).ok())
        });

    let public_flags = v.get("public_flags").and_then(|x| x.as_u64()).unwrap_or(0);

    let clan_tag = v
        .get("clan")
        .or_else(|| v.get("primary_guild"))
        .and_then(|c| c.get("tag"))
        .and_then(|t| t.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    Ok(DiscordProfile {
        id,
        username,
        global_name,
        avatar_url,
        banner_url,
        accent_color,
        public_flags,
        clan_tag,
    })
}

fn urldecode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&String::from_utf8_lossy(&bytes[i + 1..i + 3]), 16) {
                out.push(b);
                i += 3;
                continue;
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

