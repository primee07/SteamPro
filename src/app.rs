
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use rust_glass::input::Key;
use rust_glass::prelude::*;

use crate::net::{self, Event, ImageKey, Net};
use crate::steam::{self, DiscoverItem, GameDetail, SpotlightItem};
use crate::steam_local;
use crate::store;
use crate::theme;
use crate::ui;

pub const APP_VERSION: &str = "1.1.8";
pub const HERO_W: u32 = 1280;
pub const CAPSULE_W: u32 = 520;
pub const THUMB_W: u32 = 640;
pub const SHOT_W: u32 = 1600;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum View {
    Home,
    Library,
    Detail(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryFilter {
    All,
    Installed,
    Config,
}

#[derive(Clone)]
pub enum DetailState {
    Loading,
    Loaded(Rc<GameDetail>),
    NotFound,
    Failed(String),
}

pub struct DetailEntry {
    pub name: String,
    pub state: DetailState,
}

impl DetailEntry {
    fn new(name: &str) -> Self {
        Self { name: name.to_string(), state: DetailState::Loading }
    }
}

pub enum ImageSlot {
    Loading,
    Ready { id: ImageId, w: u32, h: u32 },
    Failed,
}

#[derive(Clone, Copy, Debug)]
pub struct Img {
    pub id: ImageId,
    pub w: u32,
    pub h: u32,
}

#[derive(Clone, Debug)]
pub struct LightboxItem {
    pub url: String,
    pub fallback: Option<String>,
}

pub struct Lightbox {
    pub title: String,
    pub items: Vec<LightboxItem>,
    pub index: usize,
}

pub struct SteamBro {
    pub state: store::State,
    pub net: Option<Net>,

    pub view: View,
    pub detail_origin: View,

    pub menu_open: bool,
    pub profile_menu_open: bool,
    pub profile_chip_rect: Option<Rect>,
    pub cracksteam_open: bool,
    pub cracksteam_busy: bool,
    pub cracksteam_step: u8,
    pub cracksteam_progress: f32,
    pub cracksteam_label: String,
    pub cracksteam_result: Option<Result<String, String>>,
    pub cracksteam_uninstalling: bool,
    cracksteam_cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub manual_add_open: bool,
    pub manual_add_busy: bool,
    pub manual_add_files: Vec<std::path::PathBuf>,
    pub manual_add_result: Option<Result<String, String>>,
    library_name_pending: std::collections::HashSet<u64>,
    pub fixing_content_encrypted: bool,
    pub fixing_error54: bool,
    pub donating_keys: bool,
    pub discord_linking: bool,
    pub discord_presence: Option<crate::discord::DiscordPresence>,
    pub discord_presence_last: f64,
    pub update_checking: bool,
    pub api_key_open: bool,
    pub api_key_input: String,
    pub key_status: Option<Result<crate::tickets::KeyStatus, String>>,
    pub settings_open: bool,
    pub settings_fields: HashMap<String, String>,
    pub settings_bools: HashMap<String, bool>,
    pub settings_rows: HashMap<String, usize>,
    pub fake_app_ids: Vec<crate::paws_config::FakeAppIdEntry>,
    pub fake_app_id_input: String,
    pub fake_target_id_input: String,
    pub fake_app_comment_input: String,
    pub library_games: Vec<crate::paws_config::LibraryGame>,
    pub library_selected: Option<u64>,
    pub library_filter: LibraryFilter,
    pub library_search: String,
    pub library_art_requested: HashSet<u64>,
    pub library_art_cache: HashMap<u64, (String, String, String)>,
    pub cracksteam_installed: bool,
    pub steam_running: bool,
    pub active_steamid: Option<String>,
    pub local_accounts: Vec<steam_local::LocalAccount>,
    pub local_avatar_urls: HashMap<String, String>,
    pub profile_avatar_urls: HashMap<String, Option<String>>,
    pub profile_avatar_pending: HashSet<String>,

    pub spotlight_items: Vec<SpotlightItem>,
    pub spotlight_index: usize,
    pub spotlight_loading: bool,
    pub spotlight_seed: u64,

    pub feed_seq: u64,
    pub feed_loading: bool,
    pub feed_err: Option<String>,
    pub feed_items: Vec<DiscoverItem>,
    pub seen_feed_ids: HashSet<u64>,
    pub page_queue: Vec<usize>,

    pub query: String,
    pub is_search_mode: bool,
    pub search_term: String,
    pub search_seq: u64,
    pub search_loading: bool,
    pub search_err: Option<String>,
    pub search_items: Vec<DiscoverItem>,

    pub detail_seq: u64,
    pub details: HashMap<u64, DetailEntry>,
    pub detail_shot_idx: usize,

    pub hwnd: isize,
    initial_show_frames: u8,

    pub paws_adding_appid: Option<u64>,
    pub paws_removing_appid: Option<u64>,
    pub paws_error: Option<String>,
    pub paws_error_appid: Option<u64>,
    paws_status_cache: HashMap<u64, bool>,
    paws_status_pending: HashSet<u64>,

    pub images: HashMap<ImageKey, ImageSlot>,

    pub lightbox: Option<Lightbox>,
    pub lightbox_seq: u64,

    art_last: Option<(ImageId, u32, u32)>,
}

impl SteamBro {
    pub fn new() -> Self {
        let state = store::State::load();
        let steam_root = steam_local::resolve_steam_path(state.steam_path.as_deref());
        let local_accounts = steam_local::load_local_accounts(&steam_root);
        let local_avatar_urls = steam_local::local_avatar_urls(&steam_root, &local_accounts);
        let active_steamid = state
            .active_steamid
            .clone()
            .filter(|id| local_accounts.iter().any(|a| a.steamid64 == *id))
            .or_else(|| local_accounts.iter().find(|a| a.most_recent).map(|a| a.steamid64.clone()))
            .or_else(|| local_accounts.iter().find(|a| a.auto_login).map(|a| a.steamid64.clone()))
            .or_else(|| local_accounts.first().map(|a| a.steamid64.clone()));
        let mut app = Self {
            state,
            net: None,
            view: View::Home,
            detail_origin: View::Home,
            menu_open: false,
            profile_menu_open: false,
            profile_chip_rect: None,
            cracksteam_open: false,
            cracksteam_busy: false,
            cracksteam_step: 0,
            cracksteam_progress: 0.0,
            cracksteam_label: String::new(),
            cracksteam_result: None,
            cracksteam_uninstalling: false,
            cracksteam_cancel: None,
            manual_add_open: false,
            manual_add_busy: false,
            manual_add_files: Vec::new(),
            manual_add_result: None,
            library_name_pending: std::collections::HashSet::new(),
            fixing_content_encrypted: false,
            fixing_error54: false,
            donating_keys: false,
            discord_linking: false,
            discord_presence: None,
            discord_presence_last: -100.0,
            update_checking: false,
            api_key_open: false,
            api_key_input: String::new(),
            key_status: None,
            settings_open: false,
            settings_fields: HashMap::new(),
            settings_bools: HashMap::new(),
            settings_rows: HashMap::new(),
            fake_app_ids: Vec::new(),
            fake_app_id_input: String::new(),
            fake_target_id_input: "480".to_string(),
            fake_app_comment_input: String::new(),
            library_games: Vec::new(),
            library_selected: None,
            library_filter: LibraryFilter::All,
            library_search: String::new(),
            library_art_requested: HashSet::new(),
            library_art_cache: HashMap::new(),
            cracksteam_installed: false,
            steam_running: false,
            active_steamid,
            local_accounts,
            local_avatar_urls,
            profile_avatar_urls: HashMap::new(),
            profile_avatar_pending: HashSet::new(),
            spotlight_items: Vec::new(),
            spotlight_index: 0,
            spotlight_loading: false,
            spotlight_seed: 1,
            feed_seq: 1,
            feed_loading: false,
            feed_err: None,
            feed_items: Vec::new(),
            seen_feed_ids: HashSet::new(),
            page_queue: Vec::new(),
            query: String::new(),
            is_search_mode: false,
            search_term: String::new(),
            search_seq: 0,
            search_loading: false,
            search_err: None,
            search_items: Vec::new(),
            detail_seq: 0,
            details: HashMap::new(),
            detail_shot_idx: 0,
            hwnd: 0,
            initial_show_frames: 0,
            paws_adding_appid: None,
            paws_removing_appid: None,
            paws_error: None,
            paws_error_appid: None,
            paws_status_cache: HashMap::new(),
            paws_status_pending: HashSet::new(),
            images: HashMap::new(),
            lightbox: None,
            lightbox_seq: 0,
            art_last: None,
        };
        app.reset_page_queue();
        app
    }

    pub fn steam_path(&self) -> PathBuf {
        steam_local::resolve_steam_path(self.state.steam_path.as_deref())
    }

    pub fn active_account(&self) -> Option<&steam_local::LocalAccount> {
        let id = self.active_steamid.as_deref()?;
        self.local_accounts.iter().find(|a| a.steamid64 == id)
    }

    /// Avatar for a local Steam account: the local Steam client cache first,
    /// then a one-time Steam Community profile fetch.
    pub fn avatar_img_for(&mut self, steamid64: &str) -> Option<Img> {
        if let Some(local_url) = self.local_avatar_urls.get(steamid64).cloned() {
            return self.want_image(&local_url, None, 96);
        }
        if let Some(Some(url)) = self.profile_avatar_urls.get(steamid64).cloned() {
            return self.want_image(&url, None, 96);
        }
        let should_spawn = !self.profile_avatar_urls.contains_key(steamid64)
            && !self.profile_avatar_pending.contains(steamid64);
        if should_spawn && self.net.is_some() {
            self.profile_avatar_pending.insert(steamid64.to_string());
            if let Some(net) = &self.net {
                net::spawn_profile_avatar(net, steamid64.to_string());
            }
        }
        None
    }

    pub fn set_active_account(&mut self, steamid64: String, ctx: &mut Context) {
        let Some(acc) = self
            .local_accounts
            .iter()
            .find(|a| a.steamid64 == steamid64)
            .cloned()
        else {
            return;
        };
        self.active_steamid = Some(steamid64.clone());
        self.state.active_steamid = Some(steamid64.clone());
        self.state.save();
        self.profile_menu_open = false;
        let _ = self.avatar_img_for(&steamid64);
        ctx.toast(
            Some(Icon::Check),
            format!("Active Steam profile: {}", acc.display_name()),
        );
    }

    pub fn refresh_accounts(&mut self, ctx: &mut Context) {
        let root = self.steam_path();
        self.local_accounts = steam_local::load_local_accounts(&root);
        self.local_avatar_urls = steam_local::local_avatar_urls(&root, &self.local_accounts);
        let valid = self
            .active_steamid
            .as_ref()
            .is_some_and(|id| self.local_accounts.iter().any(|a| a.steamid64 == *id));
        if !valid {
            self.active_steamid = self
                .local_accounts
                .iter()
                .find(|a| a.most_recent)
                .map(|a| a.steamid64.clone())
                .or_else(|| {
                    self.local_accounts
                        .iter()
                        .find(|a| a.auto_login)
                        .map(|a| a.steamid64.clone())
                })
                .or_else(|| self.local_accounts.first().map(|a| a.steamid64.clone()));
        }
        self.state.active_steamid = self.active_steamid.clone();
        self.state.save();
        if let Some(id) = self.active_steamid.clone() {
            let _ = self.avatar_img_for(&id);
        }
        ctx.toast(Some(Icon::Check), "Steam accounts refreshed.".to_string());
    }

    pub fn open_active_profile(&mut self, ctx: &mut Context) {
        let Some(id) = self.active_steamid.clone() else {
            return;
        };
        let url = format!("https://steamcommunity.com/profiles/{id}/");
        if let Err(e) = crate::http::open_external(&url) {
            ctx.toast(Some(Icon::Warning), e);
        }
    }

    pub fn open_buy_key_link(&mut self, ctx: &mut Context) {
        if let Err(e) = crate::http::open_external("https://discord.gg/C57QEdfTUM") {
            ctx.toast(Some(Icon::Warning), e);
        }
    }

    pub fn open_donate_keys(&mut self, ctx: &mut Context) {
        const DONATE_KEYS_ENDPOINT: Option<&str> = Some("https://keys-db.vercel.app/api/donate");

        let Some(endpoint) = DONATE_KEYS_ENDPOINT else {
            ctx.toast(
                Some(Icon::Warning),
                "Set DONATE_KEYS_ENDPOINT in src/app.rs to your Cloudflare Worker URL.".to_string(),
            );
            return;
        };
        if self.donating_keys {
            ctx.toast(Some(Icon::Info), "Key donation already in progress…".to_string());
            return;
        }
        self.donating_keys = true;
        ctx.toast(Some(Icon::Download), "Uploading depot keys to Keys-DB…".to_string());
        if let Some(net) = &self.net {
            net::spawn_donate_keys(net, endpoint.to_string(), self.steam_path());
        } else {
            self.donating_keys = false;
        }
    }

    pub fn has_game(&self, appid: u64) -> bool {
        self.paws_status_cache.get(&appid).copied().unwrap_or(false)
    }

    pub fn ensure_paws_status(&mut self, appid: u64) {
        if self.paws_status_cache.contains_key(&appid) || self.paws_status_pending.contains(&appid) {
            return;
        }
        if let Some(net) = &self.net {
            self.paws_status_pending.insert(appid);
            net::spawn_paws_check(net, appid);
        }
    }

    pub fn refresh_paws_status(&mut self, appid: u64) {
        self.paws_status_cache.remove(&appid);
        self.paws_status_pending.remove(&appid);
        self.ensure_paws_status(appid);
    }

    pub fn minimize_window(&self) {
        steam_local::minimize_hwnd(self.hwnd);
    }

    pub fn is_window_maximized(&self) -> bool {
        steam_local::is_maximized_hwnd(self.hwnd)
    }

    pub fn toggle_maximize_window(&self) {
        steam_local::toggle_maximize_hwnd(self.hwnd);
    }

    pub fn drag_window(&self) {
        steam_local::drag_hwnd(self.hwnd);
    }

    pub fn discord_avatar_img(&mut self) -> Option<Img> {
        let url = self.state.discord_profile.as_ref()?.avatar_url.clone()?;
        self.want_image(&url, None, 96)
    }

    pub fn discord_banner_img(&mut self) -> Option<Img> {
        let url = self.state.discord_profile.as_ref()?.banner_url.clone()?;
        self.want_image(&url, None, 320)
    }

    pub fn set_profile_mode(&mut self, mode: crate::store::ProfileMode) {
        if self.state.profile_mode != mode {
            self.state.profile_mode = mode;
            self.state.save();
        }
        if mode == crate::store::ProfileMode::Discord {
            self.refresh_discord_presence(0.0);
        }
    }

    pub fn refresh_discord_presence(&mut self, now: f64) {
        if now > 0.0 && now - self.discord_presence_last < 15.0 {
            return;
        }
        let Some(dc) = &self.state.discord_profile else {
            return;
        };
        if let Some(net) = &self.net {
            self.discord_presence_last = now;
            net::spawn_discord_presence(net, dc.id.clone());
        }
    }

    pub fn link_discord(&mut self, ctx: &mut Context) {
        if self.discord_linking {
            ctx.toast(Some(Icon::Info), "Discord login already in progress…".to_string());
            return;
        }
        if !crate::discord::is_configured() {
            ctx.toast(
                Some(Icon::Warning),
                "Discord Client ID is not configured yet (set DISCORD_CLIENT_ID in src/discord.rs).".to_string(),
            );
            return;
        }
        self.discord_linking = true;
        ctx.toast(Some(Icon::Link), "Opening Discord login in your browser…".to_string());
        if let Some(net) = &self.net {
            net::spawn_discord_link(net);
        } else {
            self.discord_linking = false;
        }
    }

    pub fn unlink_discord(&mut self, ctx: &mut Context) {
        self.state.discord_profile = None;
        self.state.discord_access_token = None;
        self.state.profile_mode = crate::store::ProfileMode::Steam;
        self.state.save();
        ctx.toast(Some(Icon::Check), "Discord account unlinked.".to_string());
    }

    fn reset_page_queue(&mut self) {
        let mut pages: Vec<usize> = (0..48).map(|i| i * 25).collect();
        net::shuffle_slice(&mut pages, self.feed_seq);
        self.page_queue = pages;
    }


    pub fn return_home(&mut self) {
        self.view = View::Home;
        if self.is_search_mode {
            self.is_search_mode = false;
            self.query.clear();
            self.search_term.clear();
            self.search_items.clear();
            self.search_err = None;
            self.search_loading = false;
        }
    }

    pub fn clear_search(&mut self) {
        self.query.clear();
        if self.is_search_mode || matches!(self.view, View::Detail(_)) {
            self.return_home();
        }
    }

    pub fn open_detail(&mut self, appid: u64, name_hint: &str) {
        if !matches!(self.view, View::Detail(_)) {
            self.detail_origin = self.view.clone();
        }
        self.detail_seq += 1;
        let seq = self.detail_seq;
        self.detail_shot_idx = 0;
        self.paws_error = None;
        self.paws_error_appid = None;
        self.refresh_paws_status(appid);
        self.details.insert(appid, DetailEntry::new(name_hint));
        self.view = View::Detail(appid);
        if let Some(net) = &self.net {
            net::spawn_detail(net, seq, appid);
        }
    }

    pub fn go_back(&mut self) {
        if matches!(self.view, View::Detail(_)) {
            let origin = self.detail_origin.clone();
            if origin == View::Library {
                self.open_library();
            } else {
                self.view = View::Home;
            }
        } else {
            self.return_home();
        }
    }

    pub fn retry_detail(&mut self, appid: u64) {
        self.open_detail(appid, "");
    }


    pub fn load_spotlight(&mut self) {
        if self.spotlight_loading {
            return;
        }
        if let Some(net) = &self.net {
            self.spotlight_loading = true;
            self.spotlight_seed = self.spotlight_seed.wrapping_add(1);
            net::spawn_spotlight(net, self.spotlight_seed);
        }
    }

    pub fn load_next_discover_batch(&mut self) {
        if self.feed_loading {
            return;
        }
        if self.page_queue.is_empty() {
            self.reset_page_queue();
        }
        let Some(net) = &self.net else {
            return;
        };
        self.feed_loading = true;
        self.feed_err = None;
        let offset = self.page_queue.remove(0);
        net::spawn_discover_page(net, self.feed_seq, offset, self.seen_feed_ids.clone());
    }

    pub fn reshuffle_discovery(&mut self) {
        self.feed_seq = self.feed_seq.wrapping_add(1);
        self.feed_loading = false;
        self.feed_err = None;
        self.feed_items.clear();
        self.seen_feed_ids.clear();
        self.reset_page_queue();
        self.load_next_discover_batch();
    }


    pub fn submit_search(&mut self, raw: &str) {
        let trimmed = raw.trim().to_string();
        if trimmed.is_empty() {
            self.return_home();
            return;
        }
        if let Some(appid) = steam::extract_appid_from_query(&trimmed) {
            self.open_detail(appid, &format!("App {appid}"));
            return;
        }
        self.is_search_mode = true;
        self.view = View::Home;
        self.search_seq = self.search_seq.wrapping_add(1);
        self.search_term = trimmed.clone();
        self.search_loading = true;
        self.search_err = None;
        self.search_items.clear();
        if let Some(net) = &self.net {
            net::spawn_search(net, self.search_seq, trimmed);
        }
    }


    pub fn add_game(&mut self, ctx: &mut Context, appid: u64, name: &str) {
        if self.paws_adding_appid.is_some() || self.paws_removing_appid.is_some() {
            return;
        }
        self.paws_adding_appid = Some(appid);
        self.paws_error = None;
        self.paws_error_appid = None;
        let api_key = self.state.api_key.clone().filter(|k| !k.trim().is_empty());
        let discord_token = self.state.discord_access_token.clone().filter(|t| !t.trim().is_empty());
        if let Some(net) = &self.net {
            net::spawn_paws_add(net, appid, name.to_string(), api_key.clone(), discord_token, self.steam_path());
            // Runs alongside the lua/manifest add instead of after it - the ticket mint (the bot's
            // pooled-account login/ownership check) is the slow part, and "Added" shouldn't wait
            // on it. TicketFetchFinished restarts Steam again once the ticket actually lands.
            if let Some(key) = api_key.clone() {
                net::spawn_ticket_fetch(net, appid, key, self.steam_path());
            }
        }
        let msg = if api_key.is_some() {
            format!("Fetching bundle & ticket, adding ({appid})…")
        } else {
            format!("Fetching bundle & adding via paws ({appid})…")
        };
        ctx.toast(Some(Icon::Download), msg);
    }

    pub fn open_api_key_modal(&mut self) {
        self.api_key_input = self.state.api_key.clone().unwrap_or_default();
        self.api_key_open = true;
    }

    pub fn save_api_key(&mut self, ctx: &mut Context) {
        let trimmed = self.api_key_input.trim().to_string();
        self.state.api_key = if trimmed.is_empty() { None } else { Some(trimmed) };
        self.state.save();
        self.api_key_open = false;
        self.key_status = None;
        if let (Some(net), Some(key)) = (&self.net, self.state.api_key.clone()) {
            net::spawn_key_status(net, key);
        }
        ctx.toast(Some(Icon::Check), "API key saved - your monthly lua download limit is now 100 (up from 35), plus online-play tickets.".to_string());
    }

    pub fn remove_api_key(&mut self, ctx: &mut Context) {
        self.state.api_key = None;
        self.state.save();
        self.api_key_input.clear();
        self.api_key_open = false;
        self.key_status = None;
        ctx.toast(Some(Icon::Trash), "API key removed.".to_string());
    }

    pub fn open_library(&mut self) {
        self.view = View::Library;
        self.is_search_mode = false;
        self.menu_open = false;
        self.profile_menu_open = false;
        self.refresh_library();
    }

    pub fn refresh_library(&mut self) {
        let mut games = crate::paws_config::load_library(&self.steam_path());
        for g in &mut games {
            if let Some((header, poster, hero)) = self.library_art_cache.get(&g.appid) {
                if !header.is_empty() {
                    g.header_url = header.clone();
                }
                if !poster.is_empty() {
                    g.poster_url = poster.clone();
                }
                if !hero.is_empty() {
                    g.hero_url = hero.clone();
                }
            }
        }
        let valid = self
            .library_selected
            .is_some_and(|id| games.iter().any(|g| g.appid == id));
        if !valid {
            self.library_selected = games.first().map(|g| g.appid);
        }
        let missing_names: Vec<u64> = games
            .iter()
            .filter(|g| g.name.starts_with("App ") && self.library_name_pending.insert(g.appid))
            .map(|g| g.appid)
            .collect();
        self.library_games = games;
        if !missing_names.is_empty()
            && let Some(net) = &self.net
        {
            net::spawn_resolve_library_names(net, missing_names, self.steam_path());
        }
    }

    pub fn launch_library_game(&mut self, ctx: &mut Context, appid: u64, installed: bool) {
        let uri = if installed {
            format!("steam://rungameid/{appid}")
        } else {
            format!("steam://install/{appid}")
        };
        match crate::paws_config::launch_steam_uri(&uri) {
            Ok(()) => {
                let verb = if installed { "Launching" } else { "Opening install for" };
                ctx.toast(Some(Icon::Play), format!("{verb} AppID {appid} via Steam…"));
            }
            Err(e) => ctx.toast(Some(Icon::Warning), e),
        }
    }

    pub fn open_settings(&mut self) {
        self.settings_open = true;
        self.menu_open = false;
        self.profile_menu_open = false;
        self.settings_fields.clear();
        self.settings_bools.clear();
        self.settings_rows.clear();
        self.refresh_fake_app_ids();
        self.fake_app_id_input.clear();
        if self.fake_target_id_input.trim().is_empty() {
            self.fake_target_id_input = "480".to_string();
        }
        self.fake_app_comment_input.clear();
        self.cracksteam_installed = crate::crackproxy::is_installed(&self.steam_path());
    }

    pub fn refresh_fake_app_ids(&mut self) {
        let entries = crate::paws_config::list_fake_app_ids();
        self.settings_rows.insert("FakeAppIds".to_string(), entries.len());
        self.fake_app_ids = entries;
    }

    pub fn add_fake_app_id(&mut self, ctx: &mut Context) {
        let Ok(app_id) = self.fake_app_id_input.trim().parse::<u64>() else {
            ctx.toast(
                Some(Icon::Warning),
                "Enter a valid numeric App ID (or 0 for all unowned).".to_string(),
            );
            return;
        };
        let Ok(fake_id) = self.fake_target_id_input.trim().parse::<u64>() else {
            ctx.toast(
                Some(Icon::Warning),
                "Enter a valid target Fake App ID (e.g. 480).".to_string(),
            );
            return;
        };
        if fake_id == 0 {
            ctx.toast(
                Some(Icon::Warning),
                "Target Fake App ID must be greater than 0 (e.g. 480).".to_string(),
            );
            return;
        }
        let comment = self
            .fake_app_comment_input
            .trim()
            .trim_start_matches('#')
            .trim()
            .to_string();
        let comment_opt = (!comment.is_empty()).then_some(comment.as_str());
        match crate::paws_config::set_fake_app_id(app_id, fake_id, comment_opt) {
            Ok(_) => {
                self.fake_app_id_input.clear();
                self.fake_app_comment_input.clear();
                self.refresh_fake_app_ids();
                ctx.toast(
                    Some(Icon::Check),
                    format!("Mapped AppID {app_id} -> {fake_id}."),
                );
            }
            Err(e) => ctx.toast(Some(Icon::Warning), e),
        }
    }

    pub fn remove_fake_app_id(&mut self, ctx: &mut Context, app_id: u64) {
        match crate::paws_config::remove_fake_app_id(app_id) {
            Ok(true) => {
                self.refresh_fake_app_ids();
                ctx.toast(
                    Some(Icon::Trash),
                    format!("Removed FakeAppIds entry for {app_id}."),
                );
            }
            Ok(false) => {
                self.refresh_fake_app_ids();
                ctx.toast(
                    Some(Icon::Warning),
                    format!("No FakeAppIds entry found for {app_id}."),
                );
            }
            Err(e) => ctx.toast(Some(Icon::Warning), e),
        }
    }

    pub fn setting_field(&mut self, key: &'static str, default: &str) -> String {
        self.settings_fields
            .entry(key.to_string())
            .or_insert_with(|| crate::paws_config::get_scalar(key).unwrap_or_else(|| default.to_string()))
            .clone()
    }

    pub fn setting_bool(&mut self, key: &'static str, default_yes: bool) -> bool {
        *self.settings_bools.entry(key.to_string()).or_insert_with(|| {
            match crate::paws_config::get_scalar(key) {
                Some(v) => matches!(v.trim().to_ascii_lowercase().as_str(), "yes" | "true" | "1" | "on"),
                None => default_yes,
            }
        })
    }

    pub fn toggle_setting_bool(&mut self, ctx: &mut Context, key: &'static str, default_yes: bool) {
        let next_bool = !self.setting_bool(key, default_yes);
        let next = if next_bool { "yes" } else { "no" };
        match crate::paws_config::set_scalar(key, next) {
            Ok(_) => {
                self.settings_bools.insert(key.to_string(), next_bool);
                ctx.toast(Some(Icon::Check), format!("{key} set to {next}."));
            }
            Err(e) => ctx.toast(Some(Icon::Warning), e),
        }
    }

    pub fn save_setting_field(&mut self, ctx: &mut Context, key: &'static str) {
        let value = self.settings_fields.get(key).cloned().unwrap_or_default();
        match crate::paws_config::set_scalar(key, &value) {
            Ok(_) => ctx.toast(Some(Icon::Check), format!("{key} saved.")),
            Err(e) => ctx.toast(Some(Icon::Warning), e),
        }
    }

    pub fn setting_rows(&mut self, section: &'static str) -> usize {
        *self.settings_rows
            .entry(section.to_string())
            .or_insert_with(|| crate::paws_config::count_section_rows(section))
    }

    pub fn remove_game(&mut self, ctx: &mut Context, appid: u64) {
        if self.paws_adding_appid.is_some() || self.paws_removing_appid.is_some() {
            return;
        }
        self.paws_removing_appid = Some(appid);
        self.paws_error = None;
        self.paws_error_appid = None;
        if let Some(net) = &self.net {
            net::spawn_paws_remove(net, appid);
        }
        ctx.toast(Some(Icon::Trash), format!("Removing AppID {appid} via paws…"));
    }

    pub fn refresh_steam_status(&mut self) {
        if let Some(net) = &self.net {
            net::spawn_check_steam(net);
        }
    }

    pub fn start_cracksteam_install(&mut self) {
        if self.cracksteam_busy {
            return;
        }
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.cracksteam_open = true;
        self.cracksteam_busy = true;
        self.cracksteam_step = 0;
        self.cracksteam_progress = 0.0;
        self.cracksteam_label = "Starting…".to_string();
        self.cracksteam_result = None;
        self.cracksteam_cancel = Some(std::sync::Arc::clone(&cancel));
        if let Some(net) = &self.net {
            net::spawn_cracksteam_install(net, self.steam_path(), cancel);
        }
    }

    pub fn cancel_cracksteam_install(&mut self) {
        if let Some(flag) = self.cracksteam_cancel.take() {
            flag.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.cracksteam_busy = false;
        self.cracksteam_step = 0;
        self.cracksteam_progress = 0.0;
        self.cracksteam_label.clear();
        self.cracksteam_result = None;
        self.cracksteam_open = false;
    }

    pub fn uninstall_cracksteam(&mut self, ctx: &mut Context) {
        if self.cracksteam_busy || self.cracksteam_uninstalling {
            return;
        }
        self.cracksteam_uninstalling = true;
        if let Some(net) = &self.net {
            net::spawn_cracksteam_uninstall(net, self.steam_path());
        }
        ctx.toast(Some(Icon::Trash), "Uninstalling Crack Steam…".to_string());
    }

    pub fn start_manual_add(&mut self) {
        if self.manual_add_busy || self.manual_add_files.is_empty() {
            return;
        }
        self.manual_add_busy = true;
        self.manual_add_result = None;
        let files = self.manual_add_files.clone();
        if let Some(net) = &self.net {
            net::spawn_manual_add(net, files, self.steam_path());
        } else {
            self.manual_add_busy = false;
        }
    }

    pub fn push_manual_add_files(&mut self, incoming: Vec<std::path::PathBuf>) {
        for p in incoming {
            let ext = p
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if matches!(ext.as_str(), "zip" | "lua" | "manifest")
                && !self.manual_add_files.iter().any(|existing| existing == &p)
            {
                self.manual_add_files.push(p);
            }
        }
    }

    pub fn fix_content_encrypted(&mut self, ctx: &mut Context) {
        if self.fixing_content_encrypted {
            return;
        }
        self.fixing_content_encrypted = true;
        if let Some(net) = &self.net {
            net::spawn_fix_content_encrypted(net, self.steam_path());
        }
        ctx.toast(Some(Icon::Download), "Checking every game for orphaned depot keys…".to_string());
    }

    pub fn fix_error54(&mut self, ctx: &mut Context) {
        if self.fixing_error54 {
            return;
        }
        self.fixing_error54 = true;
        if let Some(net) = &self.net {
            net::spawn_fix_error54(net);
        }
        ctx.toast(Some(Icon::Flash), "Checking .NET 8, then select an .exe for Steamless…".to_string());
    }

    pub fn check_for_updates(&mut self, ctx: &mut Context) {
        if self.update_checking {
            return;
        }
        self.update_checking = true;
        if let Some(net) = &self.net {
            net::spawn_update_check(net, true);
        }
        ctx.toast(Some(Icon::Download), "Checking for updates…".to_string());
    }

    pub fn toggle_steam(&mut self, ctx: &mut Context) {
        let path = self.steam_path();
        let running = self.steam_running;
        if running {
            ctx.toast(Some(Icon::Play), "Restarting Steam…");
            std::thread::spawn(move || {
                let _ = steam_local::restart_steam(&path);
            });
        } else {
            match steam_local::launch_steam(&path) {
                Ok(msg) => ctx.toast(Some(Icon::Check), msg),
                Err(e) => ctx.toast(Some(Icon::Warning), e),
            }
        }
    }

    pub fn switch_steam_location(&mut self, ctx: &mut Context) {
        let current = self.steam_path();
        if let Some(chosen) = steam_local::pick_steam_folder(Some(&current)) {
            let s = chosen.to_string_lossy().to_string();
            self.state.steam_path = Some(s.clone());
            self.state.save();
            ctx.toast(Some(Icon::Check), format!("Steam location set to {s}"));
        }
    }

    pub fn open_steam_root(&mut self, ctx: &mut Context) {
        if let Err(e) = steam_local::open_folder(&self.steam_path()) {
            ctx.toast(Some(Icon::Warning), e);
        }
    }

    pub fn open_steamapps_folder(&mut self, ctx: &mut Context) {
        let p = self.steam_path().join("steamapps").join("common");
        if let Err(e) = steam_local::open_folder(&p) {
            ctx.toast(Some(Icon::Warning), e);
        }
    }

    pub fn open_lua_folder(&mut self, ctx: &mut Context) {
        let p = self.steam_path().join("config").join("stplug-in");
        if let Err(e) = steam_local::open_folder(&p) {
            ctx.toast(Some(Icon::Warning), e);
        }
    }

    pub fn open_manifest_folder(&mut self, ctx: &mut Context) {
        let p = self.steam_path().join("config").join("depotcache");
        if let Err(e) = steam_local::open_folder(&p) {
            ctx.toast(Some(Icon::Warning), e);
        }
    }


    pub fn want_image(&mut self, url: &str, fallback: Option<&str>, max_w: u32) -> Option<Img> {
        if url.is_empty() {
            return None;
        }
        let key = ImageKey {
            url: url.to_string(),
            fallback_url: fallback.filter(|s| !s.is_empty()).map(str::to_string),
            max_w,
        };
        match self.images.get(&key) {
            Some(ImageSlot::Ready { id, w, h }) => {
                return Some(Img { id: *id, w: *w, h: *h });
            }
            Some(ImageSlot::Loading) | Some(ImageSlot::Failed) => return None,
            None => {}
        }
        self.images.insert(key.clone(), ImageSlot::Loading);
        if let Some(net) = &self.net {
            net::spawn_image(net, key);
        }
        None
    }

    fn backdrop_art_for(&mut self, view: &View) -> Option<Img> {
        match view {
            View::Detail(appid) => {
                let appid = *appid;
                let (bg, header) = match self.details.get(&appid).map(|e| &e.state) {
                    Some(DetailState::Loaded(d)) => (d.background.clone(), d.header_image.clone()),
                    _ => return None,
                };
                self.want_image(&bg, Some(&header), HERO_W)
            }
            View::Library => {
                let sel = self.library_selected?;
                let g = self.library_games.iter().find(|g| g.appid == sel)?;
                let hero = g.hero_url.clone();
                let header = g.header_url.clone();
                self.want_image(&hero, Some(&header), HERO_W)
            }
            View::Home => None,
        }
    }


    pub fn open_lightbox(&mut self, appid: u64, index: usize) {
        let (title, items) = match self.details.get(&appid).map(|e| &e.state) {
            Some(DetailState::Loaded(d)) => (
                d.name.clone(),
                d.screenshots
                    .iter()
                    .map(|s| LightboxItem {
                        url: s.full.clone(),
                        fallback: Some(s.thumb.clone()),
                    })
                    .collect::<Vec<_>>(),
            ),
            _ => return,
        };
        if items.is_empty() {
            return;
        }
        let index = index.min(items.len() - 1);
        self.lightbox_seq = self.lightbox_seq.wrapping_add(1);
        self.lightbox = Some(Lightbox { title, items, index });
    }

    pub fn open_header_lightbox(&mut self, _appid: u64, title: &str, header_url: &str) {
        self.lightbox_seq = self.lightbox_seq.wrapping_add(1);
        self.lightbox = Some(Lightbox {
            title: title.to_string(),
            items: vec![LightboxItem {
                url: header_url.to_string(),
                fallback: None,
            }],
            index: 0,
        });
    }

    pub fn open_spotlight_lightbox(&mut self) {
        let Some(it) = self.spotlight_items.get(self.spotlight_index) else {
            return;
        };
        let items = if !it.screenshots.is_empty() {
            it.screenshots
                .iter()
                .map(|s| LightboxItem {
                    url: s.full.clone(),
                    fallback: Some(s.thumb.clone()),
                })
                .collect()
        } else {
            vec![LightboxItem {
                url: it.hero_image.clone(),
                fallback: Some(it.image.clone()),
            }]
        };
        self.lightbox_seq = self.lightbox_seq.wrapping_add(1);
        self.lightbox = Some(Lightbox {
            title: it.name.clone(),
            items,
            index: 0,
        });
    }

    pub fn lightbox_step(&mut self, delta: i32) {
        if let Some(lb) = &mut self.lightbox {
            let n = lb.items.len() as i32;
            if n > 0 {
                lb.index = (((lb.index as i32 + delta) % n) + n) as usize % n as usize;
            }
        }
    }


    fn handle_event(&mut self, ctx: &mut Context, ev: Event) {
        match ev {
            Event::Spotlight { items } => {
                self.spotlight_loading = false;
                if !items.is_empty() {
                    self.spotlight_items = items;
                    self.spotlight_index = 0;
                }
            }
            Event::DiscoverPage { seq, result } => {
                if seq != self.feed_seq {
                    return;
                }
                self.feed_loading = false;
                match result {
                    Ok(items) => {
                        if items.is_empty() {
                            self.feed_err = None;
                        } else {
                            for it in &items {
                                self.seen_feed_ids.insert(it.appid);
                            }
                            self.feed_items.extend(items);
                        }
                    }
                    Err(e) => {
                        self.feed_err = Some(format!("Could not fetch more games: {e}"));
                    }
                }
            }
            Event::Search { seq, result } => {
                if seq != self.search_seq {
                    return;
                }
                self.search_loading = false;
                match result {
                    Ok(items) => {
                        self.search_items = items;
                        self.search_err = None;
                    }
                    Err(e) => {
                        self.search_err = Some(e);
                    }
                }
            }
            Event::Detail { seq, appid, result } => {
                if seq != self.detail_seq {
                    return;
                }
                let Some(entry) = self.details.get_mut(&appid) else {
                    return;
                };
                match result {
                    Ok(Some(d)) => {
                        entry.name = d.name.clone();
                        entry.state = DetailState::Loaded(Rc::new(*d));
                    }
                    Ok(None) => entry.state = DetailState::NotFound,
                    Err(e) => entry.state = DetailState::Failed(e),
                }
            }
            Event::Image { key, result } => {
                let slot = match result {
                    Ok(data) if data.width > 0 && data.height > 0 => {
                        let id = ctx.add_image(data.width, data.height, data.pixels);
                        ImageSlot::Ready { id, w: data.width, h: data.height }
                    }
                    _ => {
                        let failed_ids: Vec<u64> = self
                            .library_games
                            .iter()
                            .filter(|g| {
                                g.poster_url == key.url
                                    || g.hero_url == key.url
                                    || g.header_url == key.url
                            })
                            .map(|g| g.appid)
                            .collect();
                        for aid in failed_ids {
                            if self.library_art_requested.insert(aid)
                                && let Some(net) = &self.net
                            {
                                net::spawn_library_art(net, aid);
                            }
                        }
                        ImageSlot::Failed
                    }
                };
                self.images.insert(key, slot);
            }
            Event::LibraryArt {
                appid,
                header,
                poster,
                hero,
            } => {
                self.library_art_cache.insert(
                    appid,
                    (header.clone(), poster.clone(), hero.clone()),
                );
                if let Some(g) = self.library_games.iter_mut().find(|g| g.appid == appid) {
                    if !header.is_empty() {
                        g.header_url = header;
                    }
                    if !poster.is_empty() {
                        g.poster_url = poster;
                    }
                    if !hero.is_empty() {
                        g.hero_url = hero;
                    }
                }
            }
            Event::PawsAddFinished { appid, result, downloads_remaining, key_invalid } => {
                self.paws_adding_appid = None;
                if key_invalid && self.state.api_key.is_some() {
                    self.state.api_key = None;
                    self.state.save();
                    self.key_status = None;
                    ctx.toast(Some(Icon::Warning), "Your API key expired or was revoked - removed.".to_string());
                }
                match result {
                    Ok(msg) => {
                        self.paws_error = None;
                        self.paws_error_appid = None;
                        self.paws_status_cache.insert(appid, true);
                        let tickets_remaining = self.key_status.as_ref().and_then(|r| r.as_ref().ok()).map(|k| k.remaining);
                        let suffix = match (tickets_remaining, downloads_remaining) {
                            (Some(t), Some(d)) => format!(" ({t} tickets, {d} downloads remaining this month)"),
                            (None, Some(d)) => format!(" ({d} downloads remaining this month)"),
                            _ => String::new(),
                        };
                        ctx.toast(Some(Icon::Check), format!("{msg}{suffix}"));
                    }
                    Err(e) => {
                        self.paws_error = Some(e.clone());
                        self.paws_error_appid = Some(appid);
                        ctx.toast(Some(Icon::Warning), e);
                    }
                }
            }
            Event::TicketFetchFinished { appid, result } => {
                match result {
                    Ok(msg) => ctx.toast(Some(Icon::Check), format!("{msg} Restarted Steam to apply it.")),
                    Err(e) => ctx.toast(Some(Icon::Warning), format!("Ticket not installed for {appid}: {e}")),
                }
            }
            Event::PawsRemoveFinished { appid, result } => {
                self.paws_removing_appid = None;
                match result {
                    Ok(removed) => {
                        self.paws_error = None;
                        self.paws_error_appid = None;
                        self.paws_status_cache.insert(appid, false);
                        ctx.toast(
                            Some(Icon::Trash),
                            format!("Removed via paws ({removed} items)."),
                        );
                    }
                    Err(e) => {
                        self.paws_error = Some(e.clone());
                        self.paws_error_appid = Some(appid);
                        ctx.toast(Some(Icon::Warning), e);
                    }
                }
            }
            Event::KeyStatusFetched { result } => {
                if let Err(e) = &result
                    && self.state.api_key.is_some()
                {
                    let lower = e.to_ascii_lowercase();
                    let is_auth_dead = lower.contains("401")
                        || lower.contains("403")
                        || lower.contains("invalid")
                        || lower.contains("revoked")
                        || lower.contains("expired");
                    if is_auth_dead {
                        self.state.api_key = None;
                        self.state.save();
                        ctx.toast(Some(Icon::Warning), format!("Your API key is no longer valid ({e}) - removed."));
                    }
                }
                self.key_status = Some(result);
            }
            Event::PawsStatus { appid, installed } => {
                self.paws_status_pending.remove(&appid);
                self.paws_status_cache.insert(appid, installed);
            }
            Event::SteamStatus { running } => {
                self.steam_running = running;
            }
            Event::ProfileAvatar { steamid64, result } => {
                self.profile_avatar_pending.remove(&steamid64);
                self.profile_avatar_urls.insert(steamid64, result);
            }
            Event::CrackSteamProgress { step, progress, label } => {
                if self.cracksteam_busy && self.cracksteam_cancel.is_some() {
                    self.cracksteam_step = step;
                    self.cracksteam_progress = progress.clamp(0.0, 1.0);
                    self.cracksteam_label = label;
                }
            }
            Event::CrackSteamFinished { result } => {
                let was_active = self.cracksteam_cancel.take().is_some();
                self.cracksteam_installed = crate::crackproxy::is_installed(&self.steam_path());
                self.refresh_steam_status();
                if !was_active {
                    return;
                }
                self.cracksteam_busy = false;
                self.cracksteam_step = net::CRACKSTEAM_TOTAL_STEPS;
                self.cracksteam_progress = 1.0;
                match &result {
                    Ok(msg) => self.cracksteam_label = msg.clone(),
                    Err(e) => self.cracksteam_label = e.clone(),
                }
                self.cracksteam_result = Some(result);
            }
            Event::CrackSteamUninstallFinished { result } => {
                self.cracksteam_uninstalling = false;
                match result {
                    Ok(msg) => ctx.toast(Some(Icon::Check), msg),
                    Err(e) => ctx.toast(Some(Icon::Warning), e),
                }
                self.cracksteam_installed = crate::crackproxy::is_installed(&self.steam_path());
                self.refresh_steam_status();
            }
            Event::ManualAddFinished { result } => {
                self.manual_add_busy = false;
                self.manual_add_result = Some(result.clone());
                match result {
                    Ok(msg) => {
                        ctx.toast(Some(Icon::Check), msg);
                        self.manual_add_files.clear();
                        self.paws_status_cache.clear();
                        self.paws_status_pending.clear();
                        self.refresh_library();
                    }
                    Err(e) => ctx.toast(Some(Icon::Warning), e),
                }
            }
            Event::LibraryNamesResolved { names } => {
                for (appid, real_name) in names {
                    self.library_name_pending.remove(&appid);
                    if let Some(g) = self.library_games.iter_mut().find(|g| g.appid == appid) {
                        g.name = real_name;
                    }
                }
            }
            Event::ContentEncryptedFixed { result } => {
                self.fixing_content_encrypted = false;
                match result {
                    Ok(0) => ctx.toast(Some(Icon::Check), "No orphaned depot keys found - everything's clean.".to_string()),
                    Ok(n) => ctx.toast(Some(Icon::Check), format!("Removed {n} orphaned depot row(s). Restart Steam to apply.")),
                    Err(e) => ctx.toast(Some(Icon::Warning), e),
                }
            }
            Event::Error54Finished { result } => {
                self.fixing_error54 = false;
                match result {
                    None => {}
                    Some(Ok(msg)) => ctx.toast(Some(Icon::Check), msg),
                    Some(Err(e)) => ctx.toast(Some(Icon::Warning), e),
                }
            }
            Event::DonateKeysFinished { result } => {
                self.donating_keys = false;
                match result {
                    Ok(msg) => ctx.toast(Some(Icon::Check), msg),
                    Err(e) => ctx.toast(Some(Icon::Warning), e),
                }
            }
            Event::DiscordLinkFinished { result } => {
                self.discord_linking = false;
                match result {
                    Ok((profile, token)) => {
                        let name = profile.display_name().to_string();
                        let id = profile.id.clone();
                        self.state.discord_profile = Some(profile);
                        self.state.discord_access_token = Some(token);
                        self.state.profile_mode = crate::store::ProfileMode::Discord;
                        self.state.save();
                        if let Some(net) = &self.net {
                            net::spawn_discord_presence(net, id);
                        }
                        ctx.toast(Some(Icon::Check), format!("Linked Discord as {name}."));
                    }
                    Err(e) => ctx.toast(Some(Icon::Warning), e),
                }
            }
            Event::DiscordPresenceFetched { result } => {
                if let Ok(Some(p)) = result {
                    self.discord_presence = Some(p);
                }
            }
            Event::UpdateChecked { result, manual } => {
                self.update_checking = false;
                match result {
                    Ok(Some(update)) => {
                        ctx.toast(
                            Some(Icon::Download),
                            format!("Update found — downloading v{} silently…", update.version),
                        );
                        if let Some(net) = &self.net {
                            net::spawn_apply_update(net, update);
                        }
                    }
                    Ok(None) => {
                        if manual {
                            ctx.toast(Some(Icon::Check), "You're on the latest version.".to_string());
                        }
                    }
                    Err(e) => {
                        if manual {
                            ctx.toast(Some(Icon::Warning), format!("Couldn't check for updates: {e}"));
                        }
                    }
                }
            }
            Event::UpdateRestarting { version } => {
                ctx.toast(
                    Some(Icon::Download),
                    format!("Updating SteamBro to v{version} — restarting automatically…"),
                );
            }
            Event::UpdateApplyFailed { error } => {
                ctx.toast(Some(Icon::Warning), format!("Update failed: {error}"));
            }
        }
    }
}


impl App for SteamBro {
    fn window_created(&mut self, window: &rust_glass::winit::window::Window) {
        window.set_decorations(false);
        #[cfg(windows)]
        {
            use rust_glass::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(handle) = window.window_handle()
                && let RawWindowHandle::Win32(h) = handle.as_raw()
            {
                self.hwnd = h.hwnd.get();
                // Replace Win32's default white window brush so the HWND can never flash white.
                steam_local::set_dark_background_brush(self.hwnd);
            }
        }
    }

    fn setup(&mut self, ctx: &mut Context) {
        theme::apply(ctx);
        let waker = ctx.waker();
        let net = Net::new(
            move || {
                if let Some(w) = &waker {
                    w.wake();
                }
            },
            6,
            6,
        );
        self.net = Some(net);
        self.load_spotlight();
        self.load_next_discover_batch();
        self.refresh_steam_status();
        if let Some(id) = self.active_steamid.clone() {
            let _ = self.avatar_img_for(&id);
        }
        if let (Some(net), Some(key)) = (&self.net, self.state.api_key.clone()) {
            net::spawn_key_status(net, key);
        }
        if let Some(net) = &self.net {
            net::spawn_update_check(net, false);
        }
    }

    fn update(&mut self, ctx: &mut Context, info: &FrameInfo) {
        let lean = match self.state.performance {
            store::PerfMode::On => true,
            store::PerfMode::Off => false,
            store::PerfMode::Auto => {
                ctx.time > 2.0 && (info.peak.ui_ms + info.peak.encode_ms + info.peak.gpu_ms.unwrap_or(0.0)) > 20.0
            }
        };
        theme::set_lean(ctx, lean);

        // Keep the window hidden until the first dark frame has actually been rendered,
        // then maximize & show it without any white Win32 flash.
        if self.initial_show_frames < 2 {
            self.initial_show_frames += 1;
            ctx.request_repaint();
            if self.initial_show_frames == 2 {
                steam_local::maximize_hwnd(self.hwnd);
                ctx.show_window();
            }
        }

        let events = self.net.as_ref().map(|n| n.poll()).unwrap_or_default();
        for ev in events {
            self.handle_event(ctx, ev);
        }

        if self.lightbox.is_some() {
            if ctx.input.take_key(Key::Escape) {
                self.lightbox = None;
            }
            if ctx.input.take_key(Key::Left) {
                self.lightbox_step(-1);
            }
            if ctx.input.take_key(Key::Right) {
                self.lightbox_step(1);
            }
        } else if self.cracksteam_open {
            if ctx.input.take_key(Key::Escape) {
                self.cracksteam_open = false;
            }
        } else if self.api_key_open {
            if ctx.input.take_key(Key::Escape) {
                self.api_key_open = false;
            }
        } else if self.settings_open {
            if ctx.input.take_key(Key::Escape) {
                self.settings_open = false;
            }
        } else if self.profile_menu_open {
            if ctx.input.take_key(Key::Escape) {
                self.profile_menu_open = false;
            }
        } else if self.menu_open {
            if ctx.input.take_key(Key::Escape) {
                self.menu_open = false;
            }
        }
        if ctx.input.take_key(Key::Enter)
            && self.lightbox.is_none()
            && !self.cracksteam_open
            && !self.api_key_open
            && !self.settings_open
            && !self.profile_menu_open
        {
            let term = self.query.trim().to_string();
            if !term.is_empty() {
                self.submit_search(&term);
            }
        }

        let screen = ctx.screen;
        let top_rect = rect(screen.min.x, screen.min.y, screen.width(), ui::topbar::TOPBAR_H);
        let content = Rect {
            min: vec2(screen.min.x + 24.0, top_rect.max.y),
            max: vec2(screen.max.x - 24.0, screen.max.y),
        };

        let view_copy = self.view.clone();
        let art_img = self.backdrop_art_for(&view_copy);
        let target = if art_img.is_some() { 1.0 } else { 0.0 };
        let art_alpha = ctx.animate(Id::new("backdrop-art-alpha"), target, Tuning::SMOOTH);
        if let Some(i) = art_img {
            self.art_last = Some((i.id, i.w, i.h));
        }
        let art = if art_alpha > 0.004 {
            self.art_last.map(|(id, w, h)| (id, art_alpha.clamp(0.0, 1.0), w, h))
        } else {
            None
        };
        theme::paint_backdrop(ctx, ctx.time, art);

        match self.view.clone() {
            View::Home => {
                region(ctx, "browse", content, |ui| ui::browse::home_or_search(self, ui));
            }
            View::Library => {
                region(ctx, "library", content, |ui| ui::library::library_view(self, ui));
            }
            View::Detail(appid) => {
                region(ctx, ("detail", appid), content, |ui| ui::detail::detail(self, ui));
            }
        }

        ui::topbar::topbar(self, ctx, top_rect);

        ui::topbar::brand_menu(self, ctx);
        ui::topbar::profile_menu(self, ctx);
        ui::topbar::cracksteam_modal(self, ctx);
        ui::topbar::manual_add_modal(self, ctx);
        ui::topbar::api_key_modal(self, ctx);
        ui::settings::settings_modal(self, ctx);
        if self.lightbox.is_some() {
            ui::lightbox::lightbox(self, ctx);
        }

        if ctx.input.focused && !ctx.theme.reduce_motion {
            ctx.request_repaint_after(Duration::from_millis(42));
        }
    }
}
