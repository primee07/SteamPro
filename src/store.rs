
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn data_dir() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
        return PathBuf::from(local).join("SteamBro");
    }
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(xdg).join("SteamBro");
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(home).join(".local/share/SteamBro");
    }
    std::env::temp_dir().join("SteamBro")
}

pub fn cache_dir() -> PathBuf {
    data_dir().join("cache")
}

pub fn images_dir() -> PathBuf {
    cache_dir().join("images")
}

pub fn api_dir() -> PathBuf {
    cache_dir().join("api")
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct SavedGame {
    pub appid: u64,
    pub name: String,
    #[serde(default)]
    pub added: u64,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PerfMode {
    #[default]
    Auto,
    On,
    Off,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct DiscordProfile {
    pub id: String,
    pub username: String,
    #[serde(default)]
    pub global_name: Option<String>,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub banner_url: Option<String>,
    #[serde(default)]
    pub accent_color: Option<u32>,
    #[serde(default)]
    pub public_flags: u64,
    #[serde(default)]
    pub clan_tag: Option<String>,
}

impl DiscordProfile {
    pub fn display_name(&self) -> &str {
        self.global_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.username)
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProfileMode {
    #[default]
    Steam,
    Discord,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct State {
    #[serde(default)]
    pub steam_path: Option<String>,
    #[serde(default)]
    pub library: Vec<SavedGame>,
    #[serde(default)]
    pub recent: Vec<SavedGame>,
    #[serde(default)]
    pub performance: PerfMode,
    #[serde(default)]
    pub api_key: Option<String>,
    /// SteamID64 of the local Steam account selected in the profile switcher.
    #[serde(default)]
    pub active_steamid: Option<String>,
    #[serde(default)]
    pub discord_profile: Option<DiscordProfile>,
    #[serde(default)]
    pub discord_access_token: Option<String>,
    #[serde(default)]
    pub profile_mode: ProfileMode,
}

const STATE_FILE: &str = "state.json";
const MAX_RECENT: usize = 8;

impl State {
    pub fn load() -> Self {
        let path = data_dir().join(STATE_FILE);
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let dir = data_dir();
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(STATE_FILE);
        let tmp = dir.join("state.json.tmp");
        if let Ok(json) = serde_json::to_string_pretty(self)
            && std::fs::write(&tmp, json).is_ok()
        {
            let _ = std::fs::rename(&tmp, &path);
        }
    }

    pub fn is_saved(&self, appid: u64) -> bool {
        self.library.iter().any(|g| g.appid == appid)
    }

    pub fn toggle_saved(&mut self, appid: u64, name: &str) -> bool {
        if let Some(pos) = self.library.iter().position(|g| g.appid == appid) {
            self.library.remove(pos);
            false
        } else {
            self.library.insert(
                0,
                SavedGame { appid, name: name.to_string(), added: now_unix() },
            );
            true
        }
    }

    pub fn push_recent(&mut self, appid: u64, name: &str) {
        self.recent.retain(|g| g.appid != appid);
        self.recent.insert(
            0,
            SavedGame { appid, name: name.to_string(), added: now_unix() },
        );
        self.recent.truncate(MAX_RECENT);
    }
}

pub fn url_key(url: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in url.bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}-{:x}", url.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_toggle_and_recent() {
        let mut s = State::default();
        assert!(s.toggle_saved(10, "Game Ten"));
        assert!(s.is_saved(10));
        assert!(!s.toggle_saved(10, "Game Ten"));
        assert!(!s.is_saved(10));

        for id in 1..=12 {
            s.push_recent(id, &format!("Game {id}"));
        }
        assert_eq!(s.recent.len(), MAX_RECENT);
        assert_eq!(s.recent[0].appid, 12);
        s.push_recent(5, "Game 5");
        assert_eq!(s.recent[0].appid, 5);
        assert_eq!(s.recent.iter().filter(|g| g.appid == 5).count(), 1);
    }

    #[test]
    fn url_keys_are_stable_and_distinct() {
        let a = url_key("https://example.com/a.jpg");
        let b = url_key("https://example.com/b.jpg");
        assert_eq!(a, url_key("https://example.com/a.jpg"));
        assert_ne!(a, b);
    }
}
