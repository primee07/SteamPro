//! Background work: thread pools for Steam API calls, image loading, and
//! Lua mirror installs. Workers never touch UI state; they send [`Event`]s
//! and ring the window's waker so the UI loop redraws and drains them.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::steam;
use crate::store;

pub type Job = Box<dyn FnOnce() + Send + 'static>;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ImageKey {
    pub url: String,
    pub fallback_url: Option<String>,
    /// Maximum width in pixels the decoded copy is resized to.
    pub max_w: u32,
}

#[derive(Clone, Debug)]
pub struct ImageData {
    pub width: u32,
    pub height: u32,
    /// RGBA8, `width * height * 4` bytes.
    pub pixels: Vec<u8>,
}

pub enum Event {
    Spotlight {
        items: Vec<steam::SpotlightItem>,
    },
    DiscoverPage {
        seq: u64,
        result: Result<Vec<steam::DiscoverItem>, String>,
    },
    Search {
        seq: u64,
        result: Result<Vec<steam::DiscoverItem>, String>,
    },
    Detail {
        seq: u64,
        appid: u64,
        result: Result<Option<Box<steam::GameDetail>>, String>,
    },
    Image {
        key: ImageKey,
        result: Result<ImageData, String>,
    },
    LibraryArt {
        appid: u64,
        header: String,
        poster: String,
        hero: String,
    },
    PawsAddFinished {
        appid: u64,
        result: Result<String, String>,
        downloads_remaining: Option<u64>,
        key_invalid: bool,
    },
    KeyStatusFetched {
        result: Result<crate::tickets::KeyStatus, String>,
    },
    PawsRemoveFinished {
        appid: u64,
        result: Result<u64, String>,
    },
    TicketFetchFinished {
        appid: u64,
        result: Result<String, String>,
    },
    PawsStatus {
        appid: u64,
        installed: bool,
    },
    SteamStatus {
        running: bool,
    },
    ProfileAvatar {
        steamid64: String,
        result: Option<String>,
    },
    CrackSteamProgress {
        step: u8,
        progress: f32,
        label: String,
    },
    CrackSteamFinished {
        result: Result<String, String>,
    },
    CrackSteamUninstallFinished {
        result: Result<String, String>,
    },
    ManualAddFinished {
        result: Result<String, String>,
    },
    LibraryNamesResolved {
        names: Vec<(u64, String)>,
    },
    ContentEncryptedFixed {
        result: Result<usize, String>,
    },
    Error54Finished {
        result: Option<Result<String, String>>,
    },
    DonateKeysFinished {
        result: Result<String, String>,
    },
    DiscordLinkFinished {
        result: Result<(crate::store::DiscordProfile, String), String>,
    },
    DiscordPresenceFetched {
        result: Result<Option<crate::discord::DiscordPresence>, String>,
    },
    UpdateChecked {
        result: Result<Option<crate::selfupdate::AvailableUpdate>, String>,
        manual: bool,
    },
    UpdateRestarting {
        version: String,
    },
    UpdateApplyFailed {
        error: String,
    },
}

pub const CRACKSTEAM_TOTAL_STEPS: u8 = crate::crackproxy::INSTALL_TOTAL_STEPS;

#[derive(Clone)]
pub struct Emitter {
    tx: Sender<Event>,
    notify: Arc<dyn Fn() + Send + Sync>,
}

impl Emitter {
    pub fn emit(&self, event: Event) {
        let _ = self.tx.send(event);
        (self.notify)();
    }
}

pub struct Net {
    api_tx: Sender<Job>,
    img_tx: Sender<Job>,
    rx: Receiver<Event>,
    emitter: Emitter,
}

impl Net {
    pub fn new<F>(notify: F, api_threads: usize, img_threads: usize) -> Self
    where
        F: Fn() + Send + Sync + 'static,
    {
        let (tx, rx) = channel();
        let emitter = Emitter { tx, notify: Arc::new(notify) };
        let (api_tx, api_rx) = channel::<Job>();
        let (img_tx, img_rx) = channel::<Job>();
        spawn_pool("steambro-api", api_threads, api_rx);
        spawn_pool("steambro-img", img_threads, img_rx);
        Self { api_tx, img_tx, rx, emitter }
    }

    pub fn api(&self, job: impl FnOnce(Emitter) + Send + 'static) {
        let em = self.emitter.clone();
        let _ = self.api_tx.send(Box::new(move || job(em)));
    }

    pub fn image(&self, job: impl FnOnce(Emitter) + Send + 'static) {
        let em = self.emitter.clone();
        let _ = self.img_tx.send(Box::new(move || job(em)));
    }

    pub fn poll(&self) -> Vec<Event> {
        let mut out = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            out.push(ev);
        }
        out
    }
}

fn spawn_pool(name: &str, threads: usize, rx: Receiver<Job>) {
    let rx = Arc::new(Mutex::new(rx));
    for i in 0..threads.max(1) {
        let rx = Arc::clone(&rx);
        let _ = std::thread::Builder::new()
            .name(format!("{name}-{i}"))
            .spawn(move || loop {
                let job = {
                    let guard = rx.lock().unwrap_or_else(|p| p.into_inner());
                    guard.recv()
                };
                match job {
                    Ok(job) => {
                        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                    }
                    Err(_) => break,
                }
            });
    }
}

// ---------------------------------------------------------------- HTTP + cache

pub fn http_get(url: &str) -> Result<Vec<u8>, String> {
    crate::http::get(url, 20, 32 * 1024 * 1024)
}

fn api_cache_path(url: &str) -> PathBuf {
    store::api_dir().join(format!("{}.json", store::url_key(url)))
}

fn cache_age_secs(path: &std::path::Path) -> Option<u64> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    SystemTime::now().duration_since(modified).ok().map(|d| d.as_secs())
}

pub fn get_json(url: &str, ttl_secs: u64) -> Result<String, String> {
    let path = api_cache_path(url);
    if let Some(age) = cache_age_secs(&path)
        && age <= ttl_secs
        && let Ok(text) = std::fs::read_to_string(&path)
        && !text.is_empty()
    {
        return Ok(text);
    }
    match http_get(url).and_then(|bytes| String::from_utf8(bytes).map_err(|e| e.to_string())) {
        Ok(text) => {
            if text.trim_start().starts_with('{') || text.trim_start().starts_with('[') {
                let _ = std::fs::create_dir_all(store::api_dir());
                let _ = std::fs::write(&path, &text);
                Ok(text)
            } else {
                stale_or_err(&path, "unexpected non-JSON response from Steam".to_string())
            }
        }
        Err(e) => stale_or_err(&path, e),
    }
}

fn stale_or_err(path: &std::path::Path, err: String) -> Result<String, String> {
    match std::fs::read_to_string(path) {
        Ok(text) if !text.trim().is_empty() => Ok(text),
        _ => Err(err),
    }
}

/// Simple deterministic shuffle using system time + xorshift64 (no `rand` crate needed).
pub fn shuffle_slice<T>(items: &mut [T], seed_extra: u64) {
    let mut state = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9e37_79b9_7f4a_7c15)
        ^ seed_extra.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    if state == 0 {
        state = 0xdead_beef_cafe_babe;
    }
    let len = items.len();
    for i in (1..len).rev() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let j = (state as usize) % (i + 1);
        items.swap(i, j);
    }
}

// ---------------------------------------------------------------- jobs

const TTL_SEARCH: u64 = 10 * 60;
const TTL_APPDETAILS: u64 = 24 * 60 * 60;
const TTL_DISCOVER: u64 = 30 * 60;

pub fn spawn_spotlight(net: &Net, seed: u64) {
    net.api(move |em| {
        let mut pool = steam::FEATURED_GAME_POOL.to_vec();
        shuffle_slice(&mut pool, seed);
        pool.truncate(5);
        let mut items = Vec::with_capacity(5);
        for aid in pool {
            let url = steam::appdetails_url(aid);
            if let Ok(json) = get_json(&url, TTL_APPDETAILS)
                && let Ok(Some(d)) = steam::parse_appdetails(&json, aid)
            {
                items.push(steam::SpotlightItem::from_detail(&d));
            }
        }
        em.emit(Event::Spotlight { items });
    });
}

pub fn spawn_discover_page(net: &Net, seq: u64, page_offset: usize, seen_ids: HashSet<u64>) {
    net.api(move |em| {
        let url = steam::discover_url(page_offset);
        let result = get_json(&url, TTL_DISCOVER)
            .and_then(|j| steam::parse_discover_search(&j))
            .map(|mut list| {
                let mut seen = seen_ids;
                list.retain(|it| seen.insert(it.appid));
                shuffle_slice(&mut list, seq.wrapping_add(page_offset as u64));
                list.truncate(16);
                if !list.is_empty() {
                    let ids: Vec<u64> = list.iter().map(|c| c.appid).collect();
                    let purl = steam::batch_prices_url(&ids);
                    if let Ok(pjson) = get_json(&purl, TTL_DISCOVER) {
                        steam::apply_batch_prices(&pjson, &mut list);
                    }
                    enrich_discover_art(&mut list);
                }
                list
            });
        em.emit(Event::DiscoverPage { seq, result });
    });
}

pub fn spawn_search(net: &Net, seq: u64, term: String) {
    net.api(move |em| {
        let url = steam::search_url(&term);
        let result = get_json(&url, TTL_SEARCH)
            .and_then(|j| steam::parse_storesearch(&j))
            .map(|items| {
                let mut seen = HashSet::new();
                let mut list: Vec<steam::DiscoverItem> = items
                    .into_iter()
                    .filter(|it| seen.insert(it.appid))
                    .map(|it| {
                        let (price, discount) = match it.price_final {
                            Some(0) => ("Free to Play".to_string(), 0),
                            Some(fp) => {
                                let ip = it.price_initial.unwrap_or(fp);
                                let cur = if it.currency.is_empty() { "USD" } else { &it.currency };
                                (steam::format_price(fp, cur), steam::discount_pct(ip, fp))
                            }
                            None => ("Steam Store".to_string(), 0),
                        };
                        steam::DiscoverItem {
                            appid: it.appid,
                            name: it.name,
                            image: steam::cdn_art(it.appid, "header.jpg"),
                            fallback_image: it.tiny_image,
                            price,
                            discount,
                        }
                    })
                    .collect();
                enrich_discover_art(&mut list);
                list
            });
        em.emit(Event::Search { seq, result });
    });
}

pub fn spawn_detail(net: &Net, seq: u64, appid: u64) {
    net.api(move |em| {
        let url = steam::appdetails_url(appid);
        let result = get_json(&url, TTL_APPDETAILS)
            .and_then(|j| steam::parse_appdetails(&j, appid))
            .map(|g| g.map(Box::new));
        em.emit(Event::Detail { seq, appid, result });
    });
}

pub fn spawn_paws_add(net: &Net, appid: u64, name: String, api_key: Option<String>, discord_token: Option<String>, steam_path: std::path::PathBuf) {
    net.api(move |em| {
        // catch_unwind here, not just in the pool's own wrapper: that one swallows a panic
        // silently with no event emitted at all, which left the UI stuck on "Adding..." forever
        // even when the add itself (config.yaml/config.vdf writes) had already fully succeeded
        // before the panic - observed directly, config.yaml end-to-end correct, no event ever
        // reached the app. Whatever happens after the write must still unstick the UI.
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let outcome = crate::steam_local::add_game_via_paws(appid, &name, api_key.as_deref(), discord_token.as_deref());
            match outcome {
                Ok(o) => {
                    // the hook itself watches config.yaml and restarts Steam the moment it
                    // changes (confirmed in its own source, config.cpp's triggerLoaderRestart) -
                    // restarting it again here raced that and showed up as Steam visibly
                    // bouncing twice. only step in when Steam isn't running at all, since
                    // nothing is watching the file in that case.
                    let msg = if crate::steam_local::is_steam_running() {
                        o.message
                    } else {
                        match crate::steam_local::launch_steam(&steam_path) {
                            Ok(_) => format!("{} Started Steam to apply it.", o.message),
                            Err(e) => format!("{} (couldn't start Steam: {e})", o.message),
                        }
                    };
                    (Ok(msg), o.downloads_remaining, o.key_invalid)
                }
                Err(e) => (Err(e), None, false),
            }
        }));
        let (result, downloads_remaining, key_invalid) = outcome.unwrap_or_else(|_| {
            (Err("internal error while adding (see steambro.log)".to_string()), None, false)
        });
        em.emit(Event::PawsAddFinished { appid, result, downloads_remaining, key_invalid });
    });
}

/// Mints and installs the game's ticket pair separately from `spawn_paws_add`, so the slow part
/// (the bot's pooled-account login/ownership check) never blocks the "Added" status the lua/
/// manifest write already earned. Restarts Steam again once the ticket lands, since the hook's
/// own config.yaml-triggered restart (or the `spawn_paws_add` one) already happened before this
/// finishes and wouldn't have picked up a ticket that wasn't installed yet.
pub fn spawn_ticket_fetch(net: &Net, appid: u64, api_key: String, steam_path: std::path::PathBuf) {
    net.api(move |em| {
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::tickets::fetch_and_install(appid, &api_key)))
            .unwrap_or_else(|_| Err("internal error while fetching ticket (see steambro.log)".to_string()));
        if outcome.is_ok() {
            if crate::steam_local::is_steam_running() {
                let _ = crate::steam_local::restart_steam(&steam_path);
            } else {
                let _ = crate::steam_local::launch_steam(&steam_path);
            }
        }
        em.emit(Event::TicketFetchFinished { appid, result: outcome });
    });
}

pub fn spawn_paws_remove(net: &Net, appid: u64) {
    net.api(move |em| {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::steam_local::remove_game_via_paws(appid)))
            .unwrap_or_else(|_| Err("internal error while removing (see steambro.log)".to_string()));
        em.emit(Event::PawsRemoveFinished { appid, result });
    });
}

pub fn spawn_key_status(net: &Net, api_key: String) {
    net.api(move |em| {
        let result = crate::tickets::fetch_key_status(&api_key);
        em.emit(Event::KeyStatusFetched { result });
    });
}

pub fn spawn_paws_check(net: &Net, appid: u64) {
    net.api(move |em| {
        let installed = crate::steam_local::has_game_via_paws(appid);
        em.emit(Event::PawsStatus { appid, installed });
    });
}

pub fn spawn_check_steam(net: &Net) {
    net.api(move |em| {
        let running = crate::steam_local::is_steam_running();
        em.emit(Event::SteamStatus { running });
    });
}

pub fn spawn_cracksteam_install(
    net: &Net,
    steam_root: std::path::PathBuf,
    cancel: Arc<std::sync::atomic::AtomicBool>,
) {
    net.api(move |em| {
        let result = crate::crackproxy::install(&steam_root, &cancel, |step, progress, label| {
            em.emit(Event::CrackSteamProgress {
                step,
                progress,
                label: label.to_string(),
            });
        });
        em.emit(Event::CrackSteamFinished { result });
    });
}

pub fn spawn_cracksteam_uninstall(net: &Net, steam_root: std::path::PathBuf) {
    net.api(move |em| {
        let result = crate::crackproxy::uninstall(&steam_root);
        em.emit(Event::CrackSteamUninstallFinished { result });
    });
}

pub fn spawn_manual_add(
    net: &Net,
    files: Vec<std::path::PathBuf>,
    steam_root: std::path::PathBuf,
) {
    net.api(move |em| {
        let root = steam_root.is_dir().then_some(steam_root.as_path());
        let result = crate::paws_config::add_manual_files_native(&files, root);
        em.emit(Event::ManualAddFinished { result });
    });
}

pub fn spawn_resolve_library_names(
    net: &Net,
    appids: Vec<u64>,
    steam_root: std::path::PathBuf,
) {
    net.api(move |em| {
        let root = steam_root.is_dir().then_some(steam_root.as_path());
        let mut resolved = Vec::new();
        for appid in appids {
            let name = crate::paws_config::resolve_real_game_name(appid, "", root);
            if !name.starts_with("App ") {
                resolved.push((appid, name));
            }
        }
        if !resolved.is_empty() {
            crate::paws_config::update_config_game_names(&resolved);
            em.emit(Event::LibraryNamesResolved { names: resolved });
        }
    });
}

pub fn spawn_fix_content_encrypted(net: &Net, steam_root: std::path::PathBuf) {
    net.api(move |em| {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            crate::paws_config::fix_content_encrypted_all(steam_root.is_dir().then_some(steam_root.as_path()))
        }))
        .unwrap_or_else(|_| Err("internal error while scanning config.yaml (see steambro.log)".to_string()));
        em.emit(Event::ContentEncryptedFixed { result });
    });
}

pub fn spawn_fix_error54(net: &Net) {
    net.api(move |em| {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if let Err(e) = crate::error54::ensure_dotnet8_desktop() {
                return Some(Err(e));
            }
            let path = crate::error54::pick_exe_dialog()?;
            Some(crate::error54::run_on_exe(&path))
        }))
        .unwrap_or_else(|_| Some(Err("internal error while running Steamless".to_string())));
        em.emit(Event::Error54Finished { result });
    });
}

pub fn spawn_donate_keys(net: &Net, endpoint: String, steam_root: std::path::PathBuf) {
    net.api(move |em| {
        let result = (|| -> Result<String, String> {
            let keys = crate::vdf::extract_depot_keys(&steam_root)?;
            if keys.is_empty() {
                return Err("No depot decryption keys found in config.vdf.".to_string());
            }
            let sent = keys.len();
            let map: std::collections::BTreeMap<String, String> = keys.into_iter().collect();
            let body = serde_json::to_vec(&serde_json::json!({ "keys": map }))
                .map_err(|e| format!("Failed to serialize keys: {e}"))?;
            let resp = crate::http::post_with_headers(
                &endpoint,
                "SteamBro",
                &[("Content-Type", "application/json")],
                &body,
                30,
                64 * 1024,
            )?;
            if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&resp) {
                if let (Some(added), Some(total)) = (
                    v.get("added").and_then(|x| x.as_u64()),
                    v.get("total").and_then(|x| x.as_u64()),
                ) {
                    return Ok(format!(
                        "Donated {sent} key(s) ({added} new, {total} total in Keys-DB)."
                    ));
                }
            }
            Ok(format!("Donated {sent} depot key(s) to Keys-DB."))
        })();
        em.emit(Event::DonateKeysFinished { result });
    });
}

pub fn spawn_update_check(net: &Net, manual: bool) {
    net.api(move |em| {
        let result = crate::selfupdate::check_for_update();
        em.emit(Event::UpdateChecked { result, manual });
    });
}

pub fn spawn_discord_link(net: &Net) {
    net.api(move |em| {
        let result = crate::discord::link_account();
        em.emit(Event::DiscordLinkFinished { result });
    });
}

pub fn spawn_discord_presence(net: &Net, user_id: String) {
    net.api(move |em| {
        let result = crate::discord::fetch_presence(&user_id);
        em.emit(Event::DiscordPresenceFetched { result });
    });
}

pub fn spawn_apply_update(net: &Net, update: crate::selfupdate::AvailableUpdate) {
    net.api(move |em| {
        // only returns on failure - success replaces this process entirely.
        if let Err(error) = crate::selfupdate::download_and_apply(&update, |version| {
            em.emit(Event::UpdateRestarting { version: version.to_string() });
        }) {
            em.emit(Event::UpdateApplyFailed { error });
        }
    });
}

pub fn spawn_profile_avatar(net: &Net, steamid64: String) {
    net.api(move |em| {
        let result = crate::steam_local::fetch_profile_avatar_url(&steamid64);
        em.emit(Event::ProfileAvatar { steamid64: steamid64.clone(), result });
    });
}

/// Batch-resolves exact high-resolution hashed Steam Store assets (`header` /
/// `main_capsule`) via `IStoreBrowseService/GetItems/v1/` so Home and Search
/// cards never fall back to blurry `capsule_231x87.jpg` thumbnails.
fn enrich_discover_art(list: &mut [steam::DiscoverItem]) {
    if list.is_empty() {
        return;
    }
    let ids_json: Vec<String> = list
        .iter()
        .map(|it| format!("%7B%22appid%22%3A{}%7D", it.appid))
        .collect();
    let url = format!(
        "https://api.steampowered.com/IStoreBrowseService/GetItems/v1/?input_json=%7B%22ids%22%3A%5B{}%5D%2C%22context%22%3A%7B%22language%22%3A%22english%22%2C%22country_code%22%3A%22US%22%7D%2C%22data_request%22%3A%7B%22include_assets%22%3Atrue%7D%7D",
        ids_json.join(",")
    );
    let Ok(json) = get_json(&url, TTL_APPDETAILS) else {
        return;
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&json) else {
        return;
    };
    let Some(items) = val.pointer("/response/store_items").and_then(|v| v.as_array()) else {
        return;
    };
    let mut resolved = std::collections::HashMap::with_capacity(items.len());
    for entry in items {
        let Some(appid) = entry.get("appid").and_then(|v| v.as_u64()) else {
            continue;
        };
        let Some(assets) = entry.get("assets") else {
            continue;
        };
        let fmt_str = assets
            .get("asset_url_format")
            .and_then(|v| v.as_str())
            .unwrap_or("steam/apps/{appid}/${FILENAME}");
        let build_url = |key: &str| -> Option<String> {
            let file = assets.get(key)?.as_str()?;
            if file.is_empty() {
                return None;
            }
            let path = fmt_str
                .replace("${FILENAME}", file)
                .replace("{appid}", &appid.to_string());
            Some(format!(
                "https://shared.fastly.steamstatic.com/store_item_assets/{path}"
            ))
        };
        let best = build_url("header").or_else(|| build_url("main_capsule"));
        let alt = build_url("main_capsule").or_else(|| build_url("header"));
        if let Some(primary) = best {
            resolved.insert(appid, (primary, alt));
        }
    }
    for it in list.iter_mut() {
        if let Some((primary, alt)) = resolved.get(&it.appid) {
            it.image = primary.clone();
            if let Some(fb) = alt {
                it.fallback_image = fb.clone();
            }
        }
    }
}

pub fn spawn_library_art(net: &Net, appid: u64) {
    net.api(move |em| {
        // Primary: Steam's official IStoreBrowseService/GetItems/v1 API returns exact hashed
        // full-res library_capsule (600x900 portrait), library_hero, and header assets.
        let browse_url = format!(
            "https://api.steampowered.com/IStoreBrowseService/GetItems/v1/?input_json=%7B%22ids%22%3A%5B%7B%22appid%22%3A{appid}%7D%5D%2C%22context%22%3A%7B%22language%22%3A%22english%22%2C%22country_code%22%3A%22US%22%7D%2C%22data_request%22%3A%7B%22include_assets%22%3Atrue%7D%7D"
        );
        if let Ok(json) = get_json(&browse_url, TTL_APPDETAILS)
            && let Ok(val) = serde_json::from_str::<serde_json::Value>(&json)
            && let Some(item) = val
                .pointer("/response/store_items/0/assets")
        {
            let fmt_str = item
                .get("asset_url_format")
                .and_then(|v| v.as_str())
                .unwrap_or("steam/apps/{appid}/${FILENAME}");
            let build_url = |key: &str| -> Option<String> {
                let file = item.get(key)?.as_str()?;
                if file.is_empty() {
                    return None;
                }
                let path = fmt_str
                    .replace("${FILENAME}", file)
                    .replace("{appid}", &appid.to_string());
                Some(format!("https://shared.fastly.steamstatic.com/store_item_assets/{path}"))
            };
            let header = build_url("header")
                .or_else(|| build_url("main_capsule"))
                .unwrap_or_default();
            let poster = build_url("library_capsule")
                .or_else(|| build_url("hero_capsule"))
                .or_else(|| build_url("header"))
                .unwrap_or_default();
            let hero = build_url("library_hero")
                .or_else(|| build_url("page_background"))
                .or_else(|| build_url("header"))
                .unwrap_or_default();
            if !header.is_empty() || !poster.is_empty() || !hero.is_empty() {
                em.emit(Event::LibraryArt {
                    appid,
                    header,
                    poster,
                    hero,
                });
                return;
            }
        }

        // Fallback: appdetails API if GetItems didn't return asset data.
        let url = steam::appdetails_url(appid);
        if let Ok(json) = get_json(&url, TTL_APPDETAILS)
            && let Ok(Some(d)) = steam::parse_appdetails(&json, appid)
        {
            let header = d.header_image;
            let poster = header.clone();
            let hero = if !d.background.is_empty() {
                d.background
            } else {
                header.clone()
            };
            if !header.is_empty() || !poster.is_empty() || !hero.is_empty() {
                em.emit(Event::LibraryArt {
                    appid,
                    header,
                    poster,
                    hero,
                });
            }
        }
    });
}

pub fn spawn_image(net: &Net, key: ImageKey) {
    net.image(move |em| {
        let mut result = crate::images::load_image(&key);
        if result.is_err()
            && let Some(fb) = &key.fallback_url
            && !fb.is_empty()
            && fb != &key.url
        {
            let fb_key = ImageKey {
                url: fb.clone(),
                fallback_url: None,
                max_w: key.max_w,
            };
            result = crate::images::load_image(&fb_key);
        }
        em.emit(Event::Image { key, result });
    });
}
