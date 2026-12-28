//! Public Steam store endpoints: URLs, response shapes and parsing.
//!
//! Everything here is pure (no I/O) apart from building URLs, so the parsers
//! can be tested against captured JSON without a network or a GPU.

use serde_json::Value;

pub const CDN: &str = "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps";

/// Curated flagship real PC games for the Home Featured Showcase (exact list from large_mode.py).
pub const FEATURED_GAME_POOL: [u64; 16] = [
    1245620, // ELDEN RING
    1091500, // Cyberpunk 2077
    1174180, // Red Dead Redemption 2
    1086940, // Baldur's Gate 3
    2358720, // Black Myth: Wukong
    2215430, // Ghost of Tsushima DIRECTOR'S CUT
    2322010, // God of War Ragnarök
    2050650, // Resident Evil 4
    814380,  // Sekiro: Shadows Die Twice
    292030,  // The Witcher 3: Wild Hunt
    2183900, // Warhammer 40,000: Space Marine 2
    1771300, // Kingdom Come: Deliverance II
    1903340, // Clair Obscur: Expedition 33
    2420110, // Horizon Forbidden West Complete Edition
    271590,  // Grand Theft Auto V
    1817070, // Marvel's Spider-Man Remastered
];

/// Non-game / hardware titles never allowed on Home Discover / Featured.
pub const BLOCKED_APP_NAMES: [&str; 8] = [
    "steam deck",
    "steam frame",
    "steam controller",
    "steam machine",
    "valve index",
    "wallpaper engine",
    "lossless scaling",
    "soundtrack",
];

// ---------------------------------------------------------------- URLs

pub fn discover_url(page_offset: usize) -> String {
    format!(
        "https://store.steampowered.com/search/results/?query&start={page_offset}&count=25&category1=998&filter=globaltopsellers&json=1"
    )
}

pub fn batch_prices_url(appids: &[u64]) -> String {
    let csv = appids
        .iter()
        .map(u64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "https://store.steampowered.com/api/appdetails?appids={csv}&cc=us&l=english&filters=price_overview"
    )
}

/// Detects a direct Steam AppID or store URL in a search query.
pub fn extract_appid_from_query(raw: &str) -> Option<u64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    for marker in ["app/", "app:", "app=", "run/", "rungameid/", "install/", "appid=", "appid:", "id="] {
        if let Some(pos) = lower.find(marker) {
            let after = &trimmed[pos + marker.len()..];
            let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(id) = digits.parse::<u64>()
                && id > 0
            {
                return Some(id);
            }
        }
    }
    let clean = trimmed.trim_matches(|c: char| {
        matches!(c, ' ' | '"' | '\'' | '#' | '(' | ')' | '[' | ']' | '{' | '}')
    });
    if !clean.is_empty() && clean.chars().all(|c| c.is_ascii_digit()) {
        return clean.parse::<u64>().ok().filter(|&id| id > 0);
    }
    None
}

pub(crate) fn urlencode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn store_url(appid: u64) -> String {
    format!("https://store.steampowered.com/app/{appid}/")
}

pub fn search_url(term: &str) -> String {
    format!(
        "https://store.steampowered.com/api/storesearch/?term={}&l=english&cc=us",
        urlencode(term.trim())
    )
}

pub fn appdetails_url(appid: u64) -> String {
    format!("https://store.steampowered.com/api/appdetails?appids={appid}&cc=us&l=english")
}

pub fn featured_url() -> String {
    "https://store.steampowered.com/api/featuredcategories?cc=us&l=en".to_string()
}

pub fn players_url(appid: u64) -> String {
    format!(
        "https://api.steampowered.com/ISteamUserStats/GetNumberOfCurrentPlayers/v1/?appid={appid}"
    )
}

pub fn steamspy_url(appid: u64) -> String {
    format!("https://steamspy.com/api.php?request=appdetails&appid={appid}")
}

pub fn news_url(appid: u64, count: u32) -> String {
    format!(
        "https://api.steampowered.com/ISteamNews/GetNewsForApp/v2/?appid={appid}&count={count}&maxlength=280&feeds=steam_community_announcements&l=english"
    )
}

/// Deterministic CDN path for a game's artwork, used as a fallback when the
/// appdetails response does not carry a URL.
pub fn cdn_art(appid: u64, file: &str) -> String {
    format!("{CDN}/{appid}/{file}")
}

// ---------------------------------------------------------------- helpers

fn str_at(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or("").to_string()
}

fn u64_at(v: &Value, key: &str) -> Option<u64> {
    v.get(key).and_then(|x| {
        x.as_u64()
            .or_else(|| x.as_f64().filter(|f| f.is_finite() && *f >= 0.0).map(|f| f as u64))
            .or_else(|| x.as_str().and_then(|s| s.parse().ok()))
    })
}

fn string_list(v: &Value, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .filter(|s| !s.trim().is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn descriptions(v: &Value, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| x.get("description").and_then(Value::as_str))
                .filter(|s| !s.trim().is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

// ---------------------------------------------------------------- HTML

/// Converts Steam's rich-text descriptions (and PC requirement blocks) into
/// readable plain text with paragraphs, bullets and no markup.
pub fn html_to_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut chars = html.char_indices().peekable();
    let mut in_tag = false;
    let mut tag = String::new();

    while let Some((i, c)) = chars.next() {
        if in_tag {
            if c == '>' {
                in_tag = false;
                let name = tag
                    .trim()
                    .trim_start_matches('/')
                    .split(|ch: char| ch.is_whitespace() || ch == '/')
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let closing = tag.trim_start().starts_with('/');
                match name.as_str() {
                    "br" => out.push('\n'),
                    "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "blockquote" | "tr" => {
                        if closing {
                            out.push_str("\n\n");
                        }
                    }
                    "div" | "table" | "ul" | "ol" => {
                        if closing {
                            out.push('\n');
                        }
                    }
                    "li" => {
                        if !closing {
                            out.push_str("\n• ");
                        }
                    }
                    "hr" => out.push_str("\n\n"),
                    _ => {}
                }
                tag.clear();
            } else {
                tag.push(c);
            }
            continue;
        }
        if c == '<' {
            in_tag = true;
            tag.clear();
            continue;
        }
        if c == '&'
            && let Some(semi) = html[i..].find(';').filter(|&p| p <= 10)
            && let Some(ch) = decode_entity(&html[i + 1..i + semi])
        {
            out.push(ch);
            while let Some(&(next_i, _)) = chars.peek() {
                if next_i <= i + semi {
                    chars.next();
                } else {
                    break;
                }
            }
            continue;
        }
        out.push(c);
    }

    // Tidy up: trim each line, cap blank runs at one empty line.
    let mut lines: Vec<String> = out
        .replace('\r', "")
        .split('\n')
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect();
    while lines.first().is_some_and(|l| l.is_empty()) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    let mut text = String::new();
    let mut blank = false;
    for line in lines {
        if line.is_empty() {
            blank = true;
        } else {
            if !text.is_empty() {
                text.push('\n');
                if blank {
                    text.push('\n');
                }
            }
            text.push_str(&line);
            blank = false;
        }
    }
    text
}

fn decode_entity(ent: &str) -> Option<char> {
    match ent.to_ascii_lowercase().as_str() {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" | "ensp" | "emsp" => Some(' '),
        "hellip" => Some('…'),
        "mdash" => Some('—'),
        "ndash" => Some('–'),
        "bull" => Some('•'),
        "trade" => Some('™'),
        "reg" => Some('®'),
        "copy" => Some('©'),
        other => {
            let num = other.strip_prefix('#')?;
            let code = if let Some(hex) = num.strip_prefix('x') {
                u32::from_str_radix(hex, 16).ok()?
            } else {
                num.parse::<u32>().ok()?
            };
            char::from_u32(code)
        }
    }
}

/// Strips tags and collapses whitespace into a single line.
pub fn plain_line(html: &str) -> String {
    html_to_text(html).split_whitespace().collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------- discover & spotlight

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DiscoverItem {
    pub appid: u64,
    pub name: String,
    pub image: String,
    pub fallback_image: String,
    pub price: String,
    pub discount: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpotlightItem {
    pub appid: u64,
    pub name: String,
    pub short_description: String,
    pub genres: Vec<String>,
    pub metacritic: Option<u32>,
    pub price: String,
    pub discount: u32,
    pub image: String,
    pub hero_image: String,
    pub screenshots: Vec<Media>,
}

impl SpotlightItem {
    pub fn from_detail(d: &GameDetail) -> Self {
        let (price, discount) = if d.is_free {
            ("Free to Play".to_string(), 0)
        } else if let Some(p) = &d.price {
            let txt = if !p.formatted.is_empty() {
                p.formatted.clone()
            } else {
                format_price(p.final_price, &p.currency)
            };
            (txt, p.discount_percent)
        } else {
            ("Free".to_string(), 0)
        };
        let hero_image = d
            .screenshots
            .first()
            .map(|s| s.full.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| d.header_image.clone());
        Self {
            appid: d.appid,
            name: d.name.clone(),
            short_description: d.short_description.clone(),
            genres: d.genres.iter().take(4).cloned().collect(),
            metacritic: d.metacritic,
            price,
            discount,
            image: d.header_image.clone(),
            hero_image,
            screenshots: d.screenshots.iter().take(10).cloned().collect(),
        }
    }
}

/// Parses Steam's `/search/results/?...&json=1` response for the Discover grid.
pub fn parse_discover_search(json: &str) -> Result<Vec<DiscoverItem>, String> {
    let root: Value = serde_json::from_str(json).map_err(|e| format!("discover: {e}"))?;
    let Some(items) = root.get("items").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for it in items {
        let name = str_at(it, "name").trim().to_string();
        let logo = str_at(it, "logo").trim().to_string();
        if name.is_empty() || logo.is_empty() {
            continue;
        }
        let low = name.to_ascii_lowercase();
        if BLOCKED_APP_NAMES.iter().any(|b| low.contains(b)) {
            continue;
        }
        let Some(idx) = logo.find("/apps/") else {
            continue;
        };
        let rest = &logo[idx + 6..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        let Ok(appid) = digits.parse::<u64>() else {
            continue;
        };
        if appid == 0 {
            continue;
        }
        out.push(DiscoverItem {
            appid,
            name,
            image: cdn_art(appid, "header.jpg"),
            fallback_image: logo,
            price: "Steam Store".to_string(),
            discount: 0,
        });
    }
    Ok(out)
}

/// Applies live USD prices from `appdetails?appids=...&filters=price_overview`.
pub fn apply_batch_prices(json: &str, items: &mut [DiscoverItem]) {
    let Ok(root) = serde_json::from_str::<Value>(json) else {
        return;
    };
    for c in items.iter_mut() {
        let Some(entry) = root.get(c.appid.to_string()) else {
            continue;
        };
        match entry.get("data") {
            Some(Value::Object(map)) => {
                if let Some(po) = map.get("price_overview").and_then(Value::as_object) {
                    let final_p = po.get("final").and_then(Value::as_u64).unwrap_or(0);
                    let initial_p = po.get("initial").and_then(Value::as_u64).unwrap_or(0);
                    let currency = po
                        .get("currency")
                        .and_then(Value::as_str)
                        .unwrap_or("USD");
                    let formatted = po
                        .get("final_formatted")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let mut disc = discount_pct(initial_p, final_p);
                    if let Some(dp) = po.get("discount_percent").and_then(Value::as_u64) {
                        disc = dp as u32;
                    }
                    c.price = if !formatted.is_empty() {
                        formatted.to_string()
                    } else if final_p == 0 {
                        "Free".to_string()
                    } else {
                        format_price(final_p, currency)
                    };
                    c.discount = disc;
                }
            }
            Some(Value::Array(_)) => {
                c.price = "Free to Play".to_string();
                c.discount = 0;
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------- search

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SearchItem {
    pub appid: u64,
    pub name: String,
    pub tiny_image: String,
    /// `Some(cents)` when the item has a price (0 = free), `None` when Steam
    /// did not report one (e.g. unreleased or not sold on the store).
    pub price_final: Option<u64>,
    pub price_initial: Option<u64>,
    pub currency: String,
    pub metascore: Option<u32>,
}

pub fn parse_storesearch(json: &str) -> Result<Vec<SearchItem>, String> {
    let root: Value = serde_json::from_str(json).map_err(|e| format!("search: {e}"))?;
    let items = root
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| "search: no items in response".to_string())?;
    let mut out = Vec::with_capacity(items.len());
    for it in items {
        let Some(appid) = u64_at(it, "id") else {
            continue;
        };
        let name = str_at(it, "name");
        if name.is_empty() {
            continue;
        }
        let price = it.get("price").filter(|p| p.is_object());
        let (price_final, price_initial, currency) = match price {
            Some(p) => (
                u64_at(p, "final"),
                u64_at(p, "initial").or_else(|| u64_at(p, "final")),
                str_at(p, "currency"),
            ),
            None => (None, None, String::new()),
        };
        out.push(SearchItem {
            appid,
            name,
            tiny_image: str_at(it, "tiny_image"),
            price_final,
            price_initial,
            currency,
            metascore: u64_at(it, "metascore").map(|m| m as u32).filter(|&m| m > 0),
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------- featured

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FeaturedItem {
    pub appid: u64,
    pub name: String,
    pub discounted: bool,
    pub discount_percent: u32,
    pub original_price: Option<u64>,
    pub final_price: Option<u64>,
    pub currency: String,
    pub header_image: String,
    pub capsule: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Featured {
    pub top_sellers: Vec<FeaturedItem>,
    pub new_releases: Vec<FeaturedItem>,
    pub specials: Vec<FeaturedItem>,
    pub coming_soon: Vec<FeaturedItem>,
}

fn parse_featured_section(root: &Value, key: &str) -> Vec<FeaturedItem> {
    let Some(items) = root
        .get(key)
        .and_then(|s| s.get("items"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for it in items {
        let Some(appid) = u64_at(it, "id") else {
            continue;
        };
        let name = str_at(it, "name");
        if name.is_empty() {
            continue;
        }
        let discount_percent = u64_at(it, "discount_percent").unwrap_or(0) as u32;
        let original_price = u64_at(it, "original_price");
        let final_price = u64_at(it, "final_price");
        let mut header_image = str_at(it, "header_image");
        if header_image.is_empty() {
            header_image = str_at(it, "large_capsule_image");
        }
        if header_image.is_empty() {
            header_image = cdn_art(appid, "header.jpg");
        }
        let mut capsule = str_at(it, "small_capsule_image");
        if capsule.is_empty() {
            capsule = cdn_art(appid, "capsule_231x87.jpg");
        }
        out.push(FeaturedItem {
            appid,
            name,
            discounted: it.get("discounted").and_then(Value::as_bool).unwrap_or(discount_percent > 0),
            discount_percent,
            original_price,
            final_price,
            currency: str_at(it, "currency"),
            header_image,
            capsule,
        });
    }
    out
}

pub fn parse_featured(json: &str) -> Result<Featured, String> {
    let root: Value = serde_json::from_str(json).map_err(|e| format!("featured: {e}"))?;
    let f = Featured {
        top_sellers: parse_featured_section(&root, "top_sellers"),
        new_releases: parse_featured_section(&root, "new_releases"),
        specials: parse_featured_section(&root, "specials"),
        coming_soon: parse_featured_section(&root, "coming_soon"),
    };
    if f.top_sellers.is_empty()
        && f.new_releases.is_empty()
        && f.specials.is_empty()
        && f.coming_soon.is_empty()
    {
        return Err("featured: empty response".into());
    }
    Ok(f)
}

// ---------------------------------------------------------------- appdetails

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Price {
    pub currency: String,
    pub initial: u64,
    pub final_price: u64,
    pub discount_percent: u32,
    pub formatted: String,
    pub initial_formatted: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Media {
    pub thumb: String,
    pub full: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Movie {
    pub name: String,
    pub thumb: String,
    pub has_video: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GameDetail {
    pub appid: u64,
    pub name: String,
    pub kind: String,
    pub is_free: bool,
    pub short_description: String,
    pub about: String,
    pub header_image: String,
    pub capsule: String,
    pub background: String,
    pub website: String,
    pub support_url: String,
    pub release_date: String,
    pub coming_soon: bool,
    pub developers: Vec<String>,
    pub publishers: Vec<String>,
    pub franchises: Vec<String>,
    pub genres: Vec<String>,
    pub categories: Vec<String>,
    pub screenshots: Vec<Media>,
    pub movies: Vec<Movie>,
    pub pc_min: String,
    pub pc_rec: String,
    pub metacritic: Option<u32>,
    pub recommendations: Option<u64>,
    pub achievements: u32,
    pub dlc: Vec<u64>,
    pub price: Option<Price>,
}

impl GameDetail {
    /// The full set of gallery stills: screenshots followed by trailer posters
    /// (Steam only serves trailers as HLS/DASH, so they open on the store page).
    pub fn gallery(&self) -> Vec<GalleryItem> {
        let mut out: Vec<GalleryItem> = self
            .movies
            .iter()
            .filter(|m| !m.thumb.is_empty())
            .map(|m| GalleryItem {
                full: m.thumb.clone(),
                thumb: m.thumb.clone(),
                is_movie: true,
                name: m.name.clone(),
            })
            .collect();
        out.extend(self.screenshots.iter().map(|s| GalleryItem {
            full: s.full.clone(),
            thumb: s.thumb.clone(),
            is_movie: false,
            name: String::new(),
        }));
        out
    }

}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GalleryItem {
    pub full: String,
    pub thumb: String,
    pub is_movie: bool,
    pub name: String,
}

/// Parses the response of `appdetails?appids=X`. Returns `Ok(None)` when
/// Steam reports `success: false` (delisted, region-locked, bogus id).
pub fn parse_appdetails(json: &str, appid: u64) -> Result<Option<GameDetail>, String> {
    let root: Value = serde_json::from_str(json).map_err(|e| format!("appdetails: {e}"))?;
    let entry = root
        .get(appid.to_string())
        .or_else(|| root.as_object().and_then(|o| o.values().next()))
        .ok_or_else(|| "appdetails: unexpected response".to_string())?;
    if !entry.get("success").and_then(Value::as_bool).unwrap_or(false) {
        return Ok(None);
    }
    let Some(d) = entry.get("data").filter(|d| d.is_object()) else {
        return Ok(None);
    };
    let name = str_at(d, "name");
    if name.is_empty() {
        return Ok(None);
    }

    let mut header_image = str_at(d, "header_image");
    if header_image.is_empty() {
        header_image = cdn_art(appid, "header.jpg");
    }
    let mut capsule = str_at(d, "capsule_imagev5");
    if capsule.is_empty() {
        capsule = str_at(d, "capsule_image");
    }
    if capsule.is_empty() {
        capsule = cdn_art(appid, "capsule_616x353.jpg");
    }
    let mut background = str_at(d, "background_raw");
    if background.is_empty() {
        background = str_at(d, "background");
    }

    let short_description = plain_line(&str_at(d, "short_description"));
    let mut about_html = str_at(d, "about_the_game");
    if about_html.trim().is_empty() {
        about_html = str_at(d, "detailed_description");
    }
    let about = html_to_text(&about_html);

    let release_date = d.get("release_date");
    let (date_text, coming_soon) = match release_date {
        Some(r) => (str_at(r, "date"), r.get("coming_soon").and_then(Value::as_bool).unwrap_or(false)),
        None => (String::new(), false),
    };

    let mut screenshots = Vec::new();
    if let Some(arr) = d.get("screenshots").and_then(Value::as_array) {
        for s in arr {
            let full = str_at(s, "path_full");
            let thumb = str_at(s, "path_thumbnail");
            if full.is_empty() && thumb.is_empty() {
                continue;
            }
            screenshots.push(Media {
                full: if full.is_empty() { thumb.clone() } else { full },
                thumb: if thumb.is_empty() { str_at(s, "path_full") } else { thumb },
            });
        }
    }

    let mut movies = Vec::new();
    if let Some(arr) = d.get("movies").and_then(Value::as_array) {
        for m in arr {
            let thumb = str_at(m, "thumbnail");
            if thumb.is_empty() {
                continue;
            }
            let has_video = m.get("hls_h264").and_then(Value::as_str).is_some_and(|s| !s.is_empty())
                || m.get("dash_h264").and_then(Value::as_str).is_some_and(|s| !s.is_empty());
            movies.push(Movie { name: str_at(m, "name"), thumb, has_video });
        }
    }

    // pc_requirements is an object with minimum/recommended, or an empty array.
    let reqs = d.get("pc_requirements").filter(|r| r.is_object());
    let req_text = |key: &str| -> String {
        reqs.and_then(|r| r.get(key))
            .and_then(Value::as_str)
            .map(html_to_text)
            .unwrap_or_default()
    };
    let (pc_min, pc_rec) = (req_text("minimum"), req_text("recommended"));

    let price = d.get("price_overview").filter(|p| p.is_object()).map(|p| {
        let initial = u64_at(p, "initial").unwrap_or(0);
        let final_price = u64_at(p, "final").unwrap_or(initial);
        let discount_percent = u64_at(p, "discount_percent")
            .map(|x| x as u32)
            .unwrap_or_else(|| discount_pct(initial, final_price));
        Price {
            currency: str_at(p, "currency"),
            initial,
            final_price,
            discount_percent,
            formatted: str_at(p, "final_formatted"),
            initial_formatted: str_at(p, "initial_formatted"),
        }
    });

    let support_url = d
        .get("support_info")
        .map(|s| str_at(s, "url"))
        .unwrap_or_default();

    let mut dlc: Vec<u64> = d
        .get("dlc")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|x| x.as_u64().or_else(|| x.as_str().and_then(|s| s.parse().ok()))).collect())
        .unwrap_or_default();
    dlc.retain(|&id| id != 0 && id != appid);

    Ok(Some(GameDetail {
        appid,
        name,
        kind: {
            let k = str_at(d, "type");
            if k.is_empty() { "game".into() } else { k }
        },
        is_free: d.get("is_free").and_then(Value::as_bool).unwrap_or(false),
        short_description,
        about,
        header_image,
        capsule,
        background,
        website: str_at(d, "website"),
        support_url,
        release_date: date_text,
        coming_soon,
        developers: string_list(d, "developers"),
        publishers: string_list(d, "publishers"),
        franchises: string_list(d, "franchises"),
        genres: descriptions(d, "genres"),
        categories: descriptions(d, "categories"),
        screenshots,
        movies,
        pc_min,
        pc_rec,
        metacritic: d.get("metacritic").and_then(|m| u64_at(m, "score")).map(|s| s as u32).filter(|&s| s > 0),
        recommendations: d.get("recommendations").and_then(|r| u64_at(r, "total")),
        achievements: d
            .get("achievements")
            .and_then(|a| u64_at(a, "total"))
            .unwrap_or(0) as u32,
        dlc,
        price,
    }))
}

/// Discount percentage for an original/final price pair, clamped to 1..=99.
pub fn discount_pct(initial: u64, final_price: u64) -> u32 {
    if initial == 0 || final_price >= initial {
        return 0;
    }
    let pct = 100 - (final_price as f64 * 100.0 / initial as f64).round() as i64;
    pct.clamp(0, 99) as u32
}

/// Formats US cents in a currency. Falls back to `USD 12.34` for unknown
/// currencies; Steam's `cc=us` responses are in USD.
pub fn format_price(cents: u64, currency: &str) -> String {
    let whole = cents / 100;
    let frac = cents % 100;
    let grouped = group_thousands(whole);
    let symbol = match currency.to_ascii_uppercase().as_str() {
        "" | "USD" => "$",
        "EUR" => "€",
        "GBP" => "£",
        "JPY" | "CNY" => "¥",
        "INR" => "₹",
        "KRW" => "₩",
        "BRL" => "R$",
        "PLN" => "zł",
        other => return format!("{other} {}.{:02}", grouped, frac),
    };
    if matches!(currency.to_ascii_uppercase().as_str(), "JPY" | "KRW") && frac == 0 {
        format!("{symbol}{grouped}")
    } else if symbol == "zł" {
        format!("{grouped},{:02} zł", frac)
    } else {
        format!("{symbol}{grouped}.{frac:02}")
    }
}

fn group_thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

pub fn group_int(n: u64) -> String {
    group_thousands(n)
}

// ---------------------------------------------------------------- live extras

/// `GetNumberOfCurrentPlayers` → `response.player_count`.
pub fn parse_players(json: &str) -> Option<u64> {
    let root: Value = serde_json::from_str(json).ok()?;
    u64_at(root.get("response")?, "player_count")
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SteamSpy {
    pub owners: String,
    pub ccu: u64,
    pub average_forever: u64,
    pub median_forever: u64,
    pub tags: Vec<String>,
}

/// SteamSpy appdetails. Returns `None` when the body is not a game record
/// (their API answers `[]` or a small error object for unknown apps).
pub fn parse_steamspy(json: &str) -> Option<SteamSpy> {
    let root: Value = serde_json::from_str(json).ok()?;
    if !root.is_object() {
        return None;
    }
    let owners = str_at(&root, "owners");
    if owners.is_empty() {
        return None;
    }
    let mut tags: Vec<(u64, String)> = root
        .get("tags")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .map(|(k, v)| {
                    let n = v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(0);
                    (n, k.clone())
                })
                .collect()
        })
        .unwrap_or_default();
    tags.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    Some(SteamSpy {
        owners,
        ccu: u64_at(&root, "ccu").unwrap_or(0),
        average_forever: u64_at(&root, "average_forever").unwrap_or(0),
        median_forever: u64_at(&root, "median_forever").unwrap_or(0),
        tags: tags.into_iter().take(12).map(|(_, t)| t).collect(),
    })
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewsItem {
    pub title: String,
    pub url: String,
    pub author: String,
    pub date: u64,
    pub contents: String,
}

pub fn parse_news(json: &str) -> Vec<NewsItem> {
    let Ok(root) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let Some(items) = root
        .get("appnews")
        .and_then(|a| a.get("newsitems"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|n| {
            let title = str_at(n, "title");
            let url = str_at(n, "url");
            if title.is_empty() || url.is_empty() {
                return None;
            }
            let author = str_at(n, "author");
            let author = if author.eq_ignore_ascii_case("Valve") || author.is_empty() {
                "Steam".to_string()
            } else {
                author
            };
            Some(NewsItem {
                title,
                url,
                author,
                date: u64_at(n, "date").unwrap_or(0),
                contents: plain_line(&str_at(n, "contents")),
            })
        })
        .take(6)
        .collect()
}

/// Unix timestamp → "Dec 12, 2026" (UTC, no external date crate).
pub fn format_date(unix: u64) -> String {
    let days = (unix / 86_400) as i64;
    let (y, m, d) = civil_from_days(days);
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let mon = MONTHS.get((m as usize).saturating_sub(1)).copied().unwrap_or("???");
    format!("{mon} {d}, {y}")
}

/// Howard Hinnant's civil-from-days algorithm.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_to_text_basics() {
        let html = "<p>Hello <strong>world</strong> &amp; friends</p><br><ul><li>One</li><li>Two &nbsp;items</li></ul><img src='x'>";
        let text = html_to_text(html);
        assert_eq!(text, "Hello world & friends\n\n• One\n• Two items");
    }

    #[test]
    fn html_entities_numeric() {
        assert_eq!(html_to_text("It&#39;s &#x27;fine&#x27; &mdash; ok"), "It's 'fine' — ok");
    }

    #[test]
    fn price_formatting() {
        assert_eq!(format_price(3899, "USD"), "$38.99");
        assert_eq!(format_price(123456, "USD"), "$1,234.56");
        assert_eq!(format_price(0, "USD"), "$0.00");
        assert_eq!(format_price(500, "XYZ"), "XYZ 5.00");
    }

    #[test]
    fn discount_math() {
        assert_eq!(discount_pct(5999, 3899), 35);
        assert_eq!(discount_pct(3999, 3999), 0);
        assert_eq!(discount_pct(0, 100), 0);
        assert_eq!(discount_pct(1000, 999), 0);
    }

    #[test]
    fn date_formatting() {
        // 2026-12-12T00:00:00Z is day 20769 since the epoch.
        assert_eq!(format_date(1_797_033_600), "Dec 12, 2026");
        assert_eq!(format_date(1_643_932_800), "Feb 4, 2022");
    }

    #[test]
    fn storesearch_parse() {
        let json = r#"{"total":2,"items":[
            {"type":"app","id":1245620,"name":"ELDEN RING","tiny_image":"https://x/a.jpg",
             "metascore":94,"price":{"currency":"USD","initial":5999,"final":3899}},
            {"type":"app","id":570,"name":"Dota 2","tiny_image":"https://x/b.jpg"}
        ]}"#;
        let items = parse_storesearch(json).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].appid, 1245620);
        assert_eq!(items[0].price_final, Some(3899));
        assert_eq!(items[0].price_initial, Some(5999));
        assert_eq!(items[0].metascore, Some(94));
        assert_eq!(items[1].price_final, None);
        assert_eq!(items[1].metascore, None);
    }

    #[test]
    fn appdetails_parse_full() {
        let json = include_str!("../tests/fixtures/appdetails_1245620.json");
        let g = parse_appdetails(json, 1245620).unwrap().unwrap();
        assert_eq!(g.name, "ELDEN RING");
        assert_eq!(g.kind, "game");
        assert_eq!(g.price.as_ref().unwrap().final_price, 3899);
        assert_eq!(g.price.as_ref().unwrap().discount_percent, 35);
        assert!(!g.screenshots.is_empty());
        assert!(!g.movies.is_empty());
        assert!(g.screenshots[0].full.contains("1920x1080"));
        assert_eq!(g.metacritic, Some(94));
        assert!(g.recommendations.unwrap_or(0) > 1000);
        assert!(g.about.len() > 100);
        assert!(!g.about.contains("<p>"));
        assert!(g.pc_min.contains("Minimum") || g.pc_min.contains("Requires"));
        assert_eq!(g.dlc.len(), 3);
        assert_eq!(g.developers[0], "FromSoftware, Inc.");
    }

    #[test]
    fn appdetails_parse_failed() {
        let json = r#"{"999999":{"success":false}}"#;
        assert!(parse_appdetails(json, 999999).unwrap().is_none());
    }

    #[test]
    fn featured_parse() {
        let json = r#"{"top_sellers":{"items":[
              {"id":4165890,"name":"Steam Frame","discounted":false,"discount_percent":0,
               "original_price":105900,"final_price":105900,"currency":"USD",
               "large_capsule_image":"https://x/l.jpg","header_image":"https://x/h.jpg","small_capsule_image":"https://x/s.jpg"}
            ]},"specials":{"items":[]}}"#;
        let f = parse_featured(json).unwrap();
        assert_eq!(f.top_sellers.len(), 1);
        assert_eq!(f.top_sellers[0].header_image, "https://x/h.jpg");
        assert!(f.specials.is_empty());
    }

    #[test]
    fn players_and_spy() {
        assert_eq!(
            parse_players(r#"{"response":{"player_count":28689,"result":1}}"#),
            Some(28689)
        );
        let spy = parse_steamspy(
            r#"{"name":"X","owners":"20,000,000 .. 50,000,000","ccu":43626,"average_forever":8146,"tags":{"RPG":900,"Souls-like":1200}}"#,
        )
        .unwrap();
        assert_eq!(spy.owners, "20,000,000 .. 50,000,000");
        assert_eq!(spy.tags, vec!["Souls-like".to_string(), "RPG".to_string()]);
    }

    #[test]
    fn news_parse() {
        let json = r#"{"appnews":{"appid":1,"newsitems":[{"title":"Patch","url":"https://x","contents":"Hello <b>world</b>","date":1700000000,"author":"Dev"}]}}"#;
        let items = parse_news(json);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].contents, "Hello world");
    }

    #[test]
    fn url_encoding() {
        assert_eq!(search_url("elden ring"), "https://store.steampowered.com/api/storesearch/?term=elden+ring&l=english&cc=us");
        assert!(search_url("a&b").contains("a%26b"));
    }
}
