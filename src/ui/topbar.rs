use std::path::PathBuf;

use rust_glass::Painter;
use rust_glass::context::Cursor;
use rust_glass::paint::Feather;
use rust_glass::prelude::*;

use crate::app::{APP_VERSION, CAPSULE_W, DetailState, Img, SteamBro, View};
use crate::net;
use crate::store;
use crate::theme;
use crate::ui::widgets::{self, BtnVariant};

pub const TOPBAR_H: f32 = 58.0;
const MAX_RECENT_GAMES: usize = 3;

#[derive(Clone, Debug)]
struct RecentGame {
    appid: u64,
    name: String,
    image: String,
    price: String,
}

fn recent_games_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("SteamBro").join("recent_games.txt")
}

fn load_recent_games(ctx: &mut Context) -> Vec<RecentGame> {
    let key = Id::new("recent-games-list");
    if let Some(list) = ctx.try_get::<Vec<RecentGame>>(key) {
        return list;
    }
    let mut list = Vec::new();
    if let Ok(raw) = std::fs::read_to_string(recent_games_path()) {
        for line in raw.lines() {
            let mut parts = line.split('\t');
            let Some(id_s) = parts.next() else { continue };
            let Ok(appid) = id_s.trim().parse::<u64>() else { continue };
            let name = parts.next().unwrap_or("").trim().to_string();
            let image = parts.next().unwrap_or("").trim().to_string();
            let price = parts.next().unwrap_or("").trim().to_string();
            if name.is_empty() || list.iter().any(|g: &RecentGame| g.appid == appid) {
                continue;
            }
            list.push(RecentGame { appid, name, image, price });
            if list.len() >= MAX_RECENT_GAMES {
                break;
            }
        }
    }
    ctx.set(key, list.clone());
    list
}

fn save_recent_games(ctx: &mut Context, list: &[RecentGame]) {
    let key = Id::new("recent-games-list");
    ctx.set(key, list.to_vec());
    let path = recent_games_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let body = list
        .iter()
        .map(|g| {
            let clean = |s: &str| s.replace(['\t', '\r', '\n'], " ");
            format!("{}\t{}\t{}\t{}", g.appid, clean(&g.name), clean(&g.image), clean(&g.price))
        })
        .collect::<Vec<_>>()
        .join("\n");
    let _ = std::fs::write(path, body);
}

fn record_recent_game(ctx: &mut Context, game: RecentGame) {
    if game.name.trim().is_empty() {
        return;
    }
    let mut list = load_recent_games(ctx);
    list.retain(|g| g.appid != game.appid);
    list.insert(0, game);
    list.truncate(MAX_RECENT_GAMES);
    save_recent_games(ctx, &list);
}

fn track_search_visited_game(app: &SteamBro, ctx: &mut Context) {
    let was_search_key = Id::new("sr-was-in-search");
    let last_detail_key = Id::new("sr-last-detail-appid");
    let pending_key = Id::new("sr-pending-detail-appid");

    match app.view {
        View::Detail(appid) => {
            let last_detail: Option<u64> = ctx.try_get(last_detail_key).flatten();
            if last_detail != Some(appid) {
                let was_search: bool = ctx.try_get(was_search_key).unwrap_or(false);
                let in_search_results = app.search_items.iter().any(|it| it.appid == appid);
                let has_search_ctx = was_search || app.is_search_mode || in_search_results || !app.query.trim().is_empty();
                ctx.set(last_detail_key, Some(appid));
                if has_search_ctx {
                    ctx.set(pending_key, Some(appid));
                }
            }

            let pending: Option<u64> = ctx.try_get(pending_key).flatten();
            if pending == Some(appid) {
                if let Some(entry) = app.details.get(&appid) {
                    if let DetailState::Loaded(d) = &entry.state {
                        let price = if d.is_free {
                            "Free to Play".to_string()
                        } else if let Some(po) = &d.price {
                            if !po.formatted.is_empty() {
                                po.formatted.clone()
                            } else {
                                crate::steam::format_price(po.final_price, &po.currency)
                            }
                        } else {
                            String::new()
                        };
                        record_recent_game(
                            ctx,
                            RecentGame {
                                appid,
                                name: d.name.clone(),
                                image: d.header_image.clone(),
                                price,
                            },
                        );
                        ctx.set(pending_key, Option::<u64>::None);
                        return;
                    }
                }
                if let Some(it) = app.search_items.iter().find(|it| it.appid == appid) {
                    let img_url = if !it.image.is_empty() {
                        it.image.clone()
                    } else {
                        it.fallback_image.clone()
                    };
                    record_recent_game(
                        ctx,
                        RecentGame {
                            appid,
                            name: it.name.clone(),
                            image: img_url,
                            price: it.price.clone(),
                        },
                    );
                    ctx.set(pending_key, Option::<u64>::None);
                }
            }
        }
        _ => {
            ctx.set(was_search_key, app.is_search_mode);
            ctx.set(last_detail_key, Option::<u64>::None);
            ctx.set(pending_key, Option::<u64>::None);
        }
    }
}

fn paint_dark_pill(ui: &mut Ui, id: Id, draw: Rect, corner: Corner, hov: f32) {
    let mut mat = theme::CONTROL;
    mat.shadow = 0.22 + 0.10 * hov;
    mat.tint = Some(Color::rgba(0.045, 0.045, 0.055, 0.80));
    let _ = ui.glass(id.with("g"), draw, corner, mat, false);

    let mut p = ui.painter();
    p.gradient(
        draw,
        corner,
        Color::rgba(0.075, 0.075, 0.088, 0.80).lerp(Color::rgba(0.13, 0.13, 0.15, 0.94), hov),
        Color::rgba(0.045, 0.045, 0.055, 0.86).lerp(Color::rgba(0.085, 0.085, 0.10, 0.96), hov),
        vec2(1.0, 1.0),
    );
    p.stroke(
        draw.shrink(0.5),
        corner,
        1.0,
        Color::white(0.12 + 0.20 * hov),
    );
}

pub fn topbar(app: &mut SteamBro, ctx: &mut Context, bar: Rect) {
    track_search_visited_game(app, ctx);

    let show_back = app.is_search_mode || matches!(app.view, View::Detail(_));

    let open_key = Id::new("search-recent-open");
    let mut recent_open: bool = ctx.try_get(open_key).unwrap_or(false);

    if app.menu_open || app.profile_menu_open || app.settings_open || app.cracksteam_open || app.api_key_open {
        recent_open = false;
    }

    let cy = bar.center().y;
    let btn_w = 72.0;
    let total_w = 504.0_f32.min((bar.width() - 480.0).max(250.0));
    let search_w = (total_w - btn_w - 8.0).max(160.0);
    let group_r = Rect::from_center_size(vec2(bar.center().x, cy), vec2(total_w, 34.0));
    let input_r = rect(group_r.min.x, cy - 17.0, search_w, 34.0);

    {
        let layer = ctx.layer(Id::new("topbar-layer"), Order::Bar);
        let mut ui = Ui::new(ctx, layer, Id::new("topbar-ui"), bar);
        ui.spacing = 0.0;

        let _ = ui.glass(Id::new("topbar-glass"), bar, Corner::Radius(0.0), theme::TOPBAR, true);
        {
            let mut p = ui.painter();
            p.gradient(
                bar,
                0.0,
                Color::rgba(0.04, 0.04, 0.048, 0.84),
                Color::rgba(0.015, 0.015, 0.020, 0.80),
                vec2(0.0, 1.0),
            );
            p.fill(rect(bar.min.x, bar.min.y, bar.width(), 1.0), 0.0, Color::white(0.06));
            p.fill(rect(bar.min.x, bar.max.y - 1.0, bar.width(), 1.0), 0.0, Color::white(0.09));
        }

        let drag_resp = ui.interact(ui.make_id("top-drag"), bar, Sense::Click);

        let mut x = bar.min.x + 18.0;

        let brand_rect = rect(x, cy - 17.0, 138.0, 34.0);
        let brand_id = ui.make_id("brand-btn");
        let brand_resp = ui.interact(brand_id, brand_rect, Sense::Click);
        if brand_resp.hovered {
            ui.ctx.cursor = Cursor::Pointer;
        }
        let bhov = ui.ctx.animate(
            brand_id.with("h"),
            if brand_resp.hovered || app.menu_open { 1.0 } else { 0.0 },
            widgets::snappy(),
        );
        let bpress = ui.ctx.animate(
            brand_id.with("p"),
            if brand_resp.held { 1.0 } else { 0.0 },
            Tuning::PRESS,
        );
        let brand_draw = Rect::from_center_size(
            brand_rect.center(),
            brand_rect.size() * (1.0 + 0.015 * bhov - 0.025 * bpress),
        );
        {
            let label = ui.layout_text("SteamBro", &TextStyle::new(13.5).weight(Weight::Bold));
            let logo_img = widgets::brand_logo_id(ui.ctx);
            let mut p = ui.painter();
            if bhov > 0.01 {
                p.fill(brand_draw, Corner::Radius(9.0), Color::white(0.08 * bhov));
                p.stroke(brand_draw.shrink(0.5), Corner::Radius(9.0), 1.0, Color::white(0.20 * bhov));
            }
            let icon_r = rect(brand_draw.min.x + 8.0, cy - 12.0, 24.0, 24.0);
            widgets::paint_logo(&mut p, icon_r, logo_img);
            p.text(
                vec2(icon_r.max.x + 7.0, cy - label.size.y * 0.5),
                &label,
                theme::TEXT_WHITE,
            );
            p.icon(
                vec2(brand_draw.max.x - 14.0, cy),
                12.0,
                if app.menu_open { Icon::ChevronUp } else { Icon::ChevronDown },
                theme::TEXT_DIM.lerp(Color::WHITE, bhov),
            );
        }
        if brand_resp.clicked() {
            app.menu_open = !app.menu_open;
            app.profile_menu_open = false;
            recent_open = false;
            if app.menu_open {
                app.refresh_steam_status();
            }
        }
        x = brand_rect.max.x + 10.0;

        let ver_str = format!("v{APP_VERSION}");
        let ver_l = ui.layout_text(&ver_str, &TextStyle::new(10.0).weight(Weight::Bold));
        let ver_w = ver_l.size.x + 16.0;
        {
            let mut p = ui.painter();
            widgets::paint_pill(
                &mut p,
                x,
                cy - 10.0,
                20.0,
                &ver_l,
                8.0,
                Corner::Radius(6.0),
                Color::white(0.08),
                Color::white(0.14),
                theme::TEXT_SOFT,
            );
        }
        x += ver_w + 10.0;

        ui.painter().fill(rect(x, cy - 9.0, 1.0, 18.0), 0.0, Color::white(0.12));
        x += 11.0;

        let in_lib = matches!(app.view, View::Library);
        let nav_r = rect(x, cy - 16.0, 96.0, 32.0);
        let nid = ui.make_id("top-nav-toggle");
        let nav_resp = ui.interact(nid, nav_r, Sense::Click);
        if nav_resp.hovered {
            ui.ctx.cursor = Cursor::Pointer;
        }
        let nhov = ui.ctx.animate(nid.with("h"), if nav_resp.hovered { 1.0 } else { 0.0 }, widgets::snappy());
        let npress = ui.ctx.animate(nid.with("p"), if nav_resp.held { 1.0 } else { 0.0 }, Tuning::PRESS);
        let nav_draw = Rect::from_center_size(
            nav_r.center(),
            nav_r.size() * (1.0 + 0.015 * nhov - 0.025 * npress),
        );
        paint_dark_pill(&mut ui, nid, nav_draw, Corner::Radius(9.0), nhov);
        {
            let nav_txt = if in_lib { "Home" } else { "Library" };
            let nav_l = ui.layout_text(nav_txt, &TextStyle::new(12.2).weight(Weight::Semibold));
            let mut p = ui.painter();

            let badge = rect(nav_draw.min.x + 6.0, cy - 10.0, 20.0, 20.0);
            p.fill(badge, Corner::Radius(5.0), Color::white(0.07 + 0.06 * nhov));
            let ic_col = theme::TEXT_SOFT.lerp(theme::TEXT_WHITE, nhov);
            if in_lib {
                let c = badge.center();
                p.fill(Rect::from_center_size(c + vec2(0.0, 2.2), vec2(8.0, 5.5)), Corner::Radius(1.0), ic_col);
                p.fill(Rect::from_center_size(c + vec2(0.0, -2.0), vec2(10.0, 2.2)), Corner::Radius(1.0), ic_col);
                p.fill(Rect::from_center_size(c + vec2(0.0, -3.4), vec2(5.2, 2.0)), Corner::Radius(1.0), ic_col);
            } else {
                let c = badge.center();
                for dx in [-2.6_f32, 2.6] {
                    for dy in [-2.6_f32, 2.6] {
                        p.fill(
                            Rect::from_center_size(c + vec2(dx, dy), vec2(3.6, 3.6)),
                            Corner::Radius(1.0),
                            ic_col,
                        );
                    }
                }
            }

            p.text(
                vec2(badge.max.x + 7.0, cy - nav_l.size.y * 0.5),
                &nav_l,
                theme::TEXT_SOFT.lerp(theme::TEXT_WHITE, nhov),
            );
        }
        if nav_resp.clicked() {
            recent_open = false;
            if in_lib {
                app.return_home();
            } else {
                app.open_library();
            }
        }
        x = nav_r.max.x + 8.0;

        if show_back {
            let br = rect(x, cy - 16.0, 96.0, 32.0);
            let bid = ui.make_id("top-back");
            let bresp = ui.interact(bid, br, Sense::Click);
            if bresp.hovered {
                ui.ctx.cursor = Cursor::Pointer;
            }
            let bhov = ui.ctx.animate(bid.with("h"), if bresp.hovered { 1.0 } else { 0.0 }, widgets::snappy());
            let bpress = ui.ctx.animate(bid.with("p"), if bresp.held { 1.0 } else { 0.0 }, Tuning::PRESS);
            let back_draw = Rect::from_center_size(
                br.center(),
                br.size() * (1.0 + 0.015 * bhov - 0.025 * bpress),
            );
            paint_dark_pill(&mut ui, bid, back_draw, Corner::Radius(9.0), bhov);
            {
                let bl = ui.layout_text("Back", &TextStyle::new(12.2).weight(Weight::Semibold));
                let mut p = ui.painter();
                let badge = rect(back_draw.min.x + 6.0, cy - 10.0, 20.0, 20.0);
                p.fill(badge, Corner::Radius(5.0), Color::white(0.07 + 0.06 * bhov));
                let ic_col = theme::TEXT_SOFT.lerp(theme::TEXT_WHITE, bhov);
                p.icon(badge.center(), 12.0, Icon::ChevronLeft, ic_col);
                p.text(
                    vec2(badge.max.x + 7.0, cy - bl.size.y * 0.5),
                    &bl,
                    ic_col,
                );
            }
            if bresp.clicked() {
                recent_open = false;
                app.go_back();
            }
        }

        let search_resp = ui.in_rect("top-search-edit", input_r, |ui| {
            ui.add(
                TextEdit::new(&mut app.query)
                    .hint("Search Steam Store or enter App ID…")
                    .width(search_w)
                    .search(),
            )
        });
        if search_resp.clicked() || search_resp.held {
            recent_open = true;
            app.menu_open = false;
            app.profile_menu_open = false;
        }

        let sbtn_r = rect(input_r.max.x + 8.0, cy - 15.0, btn_w, 30.0);
        let sid = ui.make_id("top-search-btn");
        let sresp = ui.interact(sid, sbtn_r, Sense::Click);
        if sresp.hovered {
            ui.ctx.cursor = Cursor::Pointer;
        }
        let shov = ui.ctx.animate(sid.with("h"), if sresp.hovered { 1.0 } else { 0.0 }, widgets::snappy());
        let spress = ui.ctx.animate(sid.with("p"), if sresp.held { 1.0 } else { 0.0 }, Tuning::PRESS);
        let sbtn_draw = Rect::from_center_size(
            sbtn_r.center(),
            sbtn_r.size() * (1.0 + 0.015 * shov - 0.025 * spress),
        );
        {
            let mut mat = theme::CONTROL;
            mat.shadow = 0.20 + 0.10 * shov;
            mat.tint = Some(Color::rgba(0.055, 0.055, 0.068, 0.80));
            let _ = ui.glass(sid.with("g"), sbtn_draw, Corner::Capsule, mat, false);

            let sl = ui.layout_text("Search", &TextStyle::new(12.2).weight(Weight::Semibold));
            let mut p = ui.painter();
            p.gradient(
                sbtn_draw,
                Corner::Capsule,
                Color::white(0.065 + 0.065 * shov),
                Color::white(0.032 + 0.040 * shov),
                vec2(0.0, 1.0),
            );
            p.stroke(
                sbtn_draw.shrink(0.5),
                Corner::Capsule,
                1.0,
                Color::white(0.16 + 0.18 * shov),
            );
            p.text(
                sbtn_draw.center() - sl.size * 0.5,
                &sl,
                theme::TEXT_SOFT.lerp(theme::TEXT_WHITE, shov),
            );
        }
        if sresp.clicked() {
            let term = app.query.clone();
            recent_open = false;
            app.submit_search(&term);
        }

        let close_r = rect(bar.max.x - 12.0 - 30.0, cy - 15.0, 30.0, 30.0);
        let cid = ui.make_id("top-close");
        let close_resp = ui.interact(cid, close_r, Sense::Click).on_hover_text(&mut ui, "Exit SteamBro");
        if close_resp.hovered {
            ui.ctx.cursor = Cursor::Pointer;
        }
        let chov = ui.ctx.animate(cid.with("h"), if close_resp.hovered { 1.0 } else { 0.0 }, widgets::snappy());
        let cpress = ui.ctx.animate(cid.with("p"), if close_resp.held { 1.0 } else { 0.0 }, Tuning::PRESS);
        let close_draw = Rect::from_center_size(
            close_r.center(),
            close_r.size() * (1.0 + 0.05 * chov - 0.08 * cpress),
        );
        {
            let mut p = ui.painter();
            p.fill(close_draw, Corner::Capsule, Color::white(0.05).lerp(theme::DANGER.alpha(0.36), chov));
            p.stroke(
                close_draw.shrink(0.5),
                Corner::Capsule,
                1.0,
                Color::white(0.10).lerp(theme::DANGER_BRIGHT.alpha(0.65), chov),
            );
            p.icon(
                close_draw.center(),
                11.5,
                Icon::Close,
                theme::TEXT_DIM.lerp(theme::DANGER_SOFT, chov),
            );
        }
        if close_resp.clicked() {
            std::process::exit(0);
        }

        let maximized = app.is_window_maximized();
        let max_r = rect(close_r.min.x - 8.0 - 30.0, cy - 15.0, 30.0, 30.0);
        let xid = ui.make_id("top-maximize");
        let max_resp = ui
            .interact(xid, max_r, Sense::Click)
            .on_hover_text(&mut ui, if maximized { "Restore" } else { "Maximize" });
        if max_resp.hovered {
            ui.ctx.cursor = Cursor::Pointer;
        }
        let xhov = ui.ctx.animate(xid.with("h"), if max_resp.hovered { 1.0 } else { 0.0 }, widgets::snappy());
        let xpress = ui.ctx.animate(xid.with("p"), if max_resp.held { 1.0 } else { 0.0 }, Tuning::PRESS);
        let max_draw = Rect::from_center_size(
            max_r.center(),
            max_r.size() * (1.0 + 0.05 * xhov - 0.08 * xpress),
        );
        {
            let mut p = ui.painter();
            p.fill(
                max_draw,
                Corner::Capsule,
                Color::white(0.05).lerp(Color::rgba(0.35, 0.56, 0.88, 0.28), xhov),
            );
            p.stroke(
                max_draw.shrink(0.5),
                Corner::Capsule,
                1.0,
                Color::white(0.10).lerp(Color::rgba(0.58, 0.78, 1.0, 0.55), xhov),
            );
            let ic_col = theme::TEXT_DIM.lerp(theme::TEXT_WHITE, xhov);
            if maximized {
                let back = Rect::from_center_size(max_draw.center() + vec2(1.5, -1.5), vec2(7.5, 7.5));
                let front = Rect::from_center_size(max_draw.center() + vec2(-1.5, 1.5), vec2(7.5, 7.5));
                p.stroke(back, Corner::Radius(1.2), 1.3, ic_col.alpha(0.75));
                p.fill(front, Corner::Radius(1.2), Color::rgba(0.04, 0.04, 0.05, 0.95));
                p.stroke(front, Corner::Radius(1.2), 1.4, ic_col);
            } else {
                let sq = Rect::from_center_size(max_draw.center(), vec2(9.0, 9.0));
                p.stroke(sq, Corner::Radius(1.5), 1.5, ic_col);
            }
        }
        if max_resp.clicked() {
            app.toggle_maximize_window();
        }

        let min_r = rect(max_r.min.x - 8.0 - 30.0, cy - 15.0, 30.0, 30.0);
        let mid = ui.make_id("top-minimize");
        let min_resp = ui.interact(mid, min_r, Sense::Click).on_hover_text(&mut ui, "Minimize");
        if min_resp.hovered {
            ui.ctx.cursor = Cursor::Pointer;
        }
        let mhov = ui.ctx.animate(mid.with("h"), if min_resp.hovered { 1.0 } else { 0.0 }, widgets::snappy());
        let mpress = ui.ctx.animate(mid.with("p"), if min_resp.held { 1.0 } else { 0.0 }, Tuning::PRESS);
        let min_draw = Rect::from_center_size(
            min_r.center(),
            min_r.size() * (1.0 + 0.05 * mhov - 0.08 * mpress),
        );
        {
            let mut p = ui.painter();
            p.fill(
                min_draw,
                Corner::Capsule,
                Color::white(0.05).lerp(Color::rgba(0.35, 0.56, 0.88, 0.28), mhov),
            );
            p.stroke(
                min_draw.shrink(0.5),
                Corner::Capsule,
                1.0,
                Color::white(0.10).lerp(Color::rgba(0.58, 0.78, 1.0, 0.55), mhov),
            );
            let dash = Rect::from_center_size(min_draw.center(), vec2(10.0, 1.8));
            p.fill(dash, Corner::Capsule, theme::TEXT_DIM.lerp(theme::TEXT_WHITE, mhov));
        }
        if min_resp.clicked() {
            app.minimize_window();
        }

        let use_discord = app.state.profile_mode == crate::store::ProfileMode::Discord
            && app.state.discord_profile.is_some();
        let active = app.active_account().cloned();
        let profile_name = if use_discord {
            app.state
                .discord_profile
                .as_ref()
                .map(|d| d.display_name().to_string())
                .unwrap_or_else(|| "Discord".to_string())
        } else {
            active
                .as_ref()
                .map(|a| a.display_name().to_string())
                .unwrap_or_else(|| "Not signed in".to_string())
        };
        let avatar_img = if use_discord {
            app.discord_avatar_img()
        } else {
            active
                .as_ref()
                .and_then(|a| app.avatar_img_for(&a.steamid64))
        };

        let chip_right = min_r.min.x - 10.0;
        let chip_left_limit = sbtn_r.max.x + 12.0;
        let max_chip_w = (chip_right - chip_left_limit).max(0.0);
        let max_name_w = (max_chip_w - 61.0).max(0.0);
        let name_txt = if max_name_w >= 18.0 {
            widgets::truncate(&mut ui.ctx, &profile_name, 12.0, Weight::Semibold, max_name_w)
        } else {
            String::new()
        };
        let name_l = ui.layout_text(&name_txt, &TextStyle::new(12.0).weight(Weight::Semibold));
        let chip_w = (61.0 + name_l.size.x).min(max_chip_w.max(44.0));
        let chip_r = rect(chip_right - chip_w, cy - 16.0, chip_w, 32.0);
        app.profile_chip_rect = Some(chip_r);

        let pid = ui.make_id("top-profile");
        let presp = ui
            .interact(pid, chip_r, Sense::Click)
            .on_hover_text(&mut ui, "Steam Profile");
        if presp.hovered {
            ui.ctx.cursor = Cursor::Pointer;
        }
        let phov = ui.ctx.animate(
            pid.with("h"),
            if presp.hovered || app.profile_menu_open { 1.0 } else { 0.0 },
            widgets::snappy(),
        );
        let ppress = ui.ctx.animate(pid.with("p"), if presp.held { 1.0 } else { 0.0 }, Tuning::PRESS);
        let chip_draw = Rect::from_center_size(
            chip_r.center(),
            chip_r.size() * (1.0 + 0.015 * phov - 0.025 * ppress),
        );
        paint_dark_pill(&mut ui, pid, chip_draw, Corner::Capsule, phov);
        {
            let mut p = ui.painter();
            let av_r = rect(chip_draw.min.x + 4.0, cy - 13.0, 26.0, 26.0);
            paint_avatar(&mut p, av_r, avatar_img);
            if !name_txt.is_empty() {
                let name_color = if active.is_some() {
                    theme::TEXT_SOFT.lerp(theme::TEXT_WHITE, phov)
                } else {
                    theme::TEXT_DIM
                };
                p.text(
                    vec2(av_r.max.x + 8.0, cy - name_l.size.y * 0.5),
                    &name_l,
                    name_color,
                );
            }
            p.icon(
                vec2(chip_draw.max.x - 13.0, cy),
                11.0,
                if app.profile_menu_open { Icon::ChevronUp } else { Icon::ChevronDown },
                theme::TEXT_DIM.lerp(Color::WHITE, phov),
            );
        }
        if presp.clicked() {
            app.profile_menu_open = !app.profile_menu_open;
            app.menu_open = false;
            recent_open = false;
        }

        if drag_resp.pressed {
            app.drag_window();
            ui.ctx.input.down = false;
            ui.ctx.input.released = true;
        }

        let _ = x;
    }

    ctx.set(open_key, recent_open);
    search_recent_games_popup(app, ctx, input_r, bar.max.y, open_key);
}

fn search_recent_games_popup(
    app: &mut SteamBro,
    ctx: &mut Context,
    input_r: Rect,
    bar_bottom: f32,
    open_key: Id,
) {
    let is_open: bool = ctx.try_get(open_key).unwrap_or(false);
    let pop = ctx.animate_bool(Id::new("search-recent-pop"), is_open, widgets::snappy());
    if !is_open && pop <= 0.005 {
        return;
    }

    let mut recent = load_recent_games(ctx);
    let interactive = is_open;
    let screen = ctx.screen;
    let layer = ctx.layer(Id::new("search-recent-layer"), Order::Popup);
    let mut ui = Ui::new(ctx, layer, Id::new("search-recent-ui"), screen);
    ui.spacing = 0.0;

    let mut close = false;
    if interactive {
        let scrim_r = Rect {
            min: vec2(screen.min.x, bar_bottom),
            max: screen.max,
        };
        if ui.interact(ui.make_id("sr-scrim"), scrim_r, Sense::Click).clicked() {
            close = true;
        }
    }

    let panel_w = input_r.width().max(320.0);
    let header_h = 32.0;
    let row_h = 56.0;
    let body_h = if recent.is_empty() {
        48.0
    } else {
        recent.len() as f32 * row_h + 8.0
    };
    let panel_h = header_h + body_h + 4.0;
    let panel_y = bar_bottom + 6.0 - (1.0 - pop) * 10.0;
    let base_r = rect(input_r.min.x, panel_y, panel_w, panel_h);
    let panel_r = Rect::from_center_size(base_r.center(), base_r.size() * (0.96 + 0.04 * pop));

    let _ = ui.glass(Id::new("sr-glass"), panel_r, Corner::Radius(12.0), theme::PANEL, true);
    if interactive {
        let _ = ui.interact(ui.make_id("sr-block"), panel_r, Sense::Hover);
    }

    let hdr_l = ui.layout_text("RECENTLY VISITED GAMES", &TextStyle::new(9.5).weight(Weight::Bold));
    let empty_l = recent
        .is_empty()
        .then(|| ui.layout_text("Games you open from search will appear here", &TextStyle::new(11.5).weight(Weight::Medium)));
    {
        let mut p = ui.painter();
        p.opacity = pop;
        p.gradient(
            panel_r,
            Corner::Radius(12.0),
            Color::rgba(0.052, 0.052, 0.060, 0.95),
            Color::rgba(0.020, 0.020, 0.025, 0.98),
            vec2(0.0, 1.0),
        );
        p.fill(
            rect(panel_r.min.x + 14.0, panel_r.min.y + 1.2, (panel_r.width() - 28.0).max(0.0), 1.0),
            Corner::Radius(0.5),
            Color::white(0.14),
        );
        p.stroke(panel_r.shrink(0.5), Corner::Radius(12.0), 1.0, Color::white(0.15));
        p.text(vec2(panel_r.min.x + 14.0, panel_r.min.y + 11.0), &hdr_l, theme::TEXT_FAINT);
        p.fill(
            rect(panel_r.min.x + 12.0, panel_r.min.y + header_h, panel_r.width() - 24.0, 1.0),
            0.0,
            Color::white(0.07),
        );
        if let Some(el) = &empty_l {
            p.text(
                vec2(
                    panel_r.center().x - el.size.x * 0.5,
                    panel_r.min.y + header_h + 18.0,
                ),
                el,
                theme::TEXT_DIM,
            );
        }
    }

    if !recent.is_empty() && interactive {
        let clr_l = ui.layout_text("Clear", &TextStyle::new(10.0).weight(Weight::Semibold));
        let clr_r = rect(panel_r.max.x - 12.0 - clr_l.size.x - 8.0, panel_r.min.y + 7.0, clr_l.size.x + 8.0, 18.0);
        let clr_resp = ui.interact(ui.make_id("sr-clear-all"), clr_r, Sense::Click);
        if clr_resp.hovered {
            ui.ctx.cursor = Cursor::Pointer;
        }
        let chov = ui.ctx.animate(Id::new("sr-clear-h"), if clr_resp.hovered { 1.0 } else { 0.0 }, widgets::snappy());
        {
            let mut p = ui.painter();
            p.opacity = pop;
            p.text(
                vec2(clr_r.min.x + 4.0, clr_r.center().y - clr_l.size.y * 0.5),
                &clr_l,
                theme::TEXT_DIM.lerp(theme::TEXT_WHITE, chov),
            );
        }
        if clr_resp.clicked() {
            recent.clear();
            save_recent_games(ui.ctx, &recent);
        }
    }

    let mut picked: Option<(u64, String)> = None;
    let mut remove_idx: Option<usize> = None;
    let mut ry = panel_r.min.y + header_h + 6.0;

    for (idx, game) in recent.iter().enumerate() {
        let rr = rect(panel_r.min.x + 6.0, ry, panel_r.width() - 12.0, row_h - 4.0);
        let rm_r = rect(rr.max.x - 28.0, rr.center().y - 11.0, 22.0, 22.0);
        let row_click_r = rect(rr.min.x, rr.min.y, (rm_r.min.x - 4.0 - rr.min.x).max(20.0), rr.height());

        let id = ui.make_id(("sr-game-row", idx, game.appid));
        let row_resp = if interactive {
            let r = ui.interact(id, row_click_r, Sense::Click);
            if r.hovered {
                ui.ctx.cursor = Cursor::Pointer;
            }
            Some(r)
        } else {
            None
        };
        let rm_resp = if interactive {
            let r = ui.interact(id.with("rm"), rm_r, Sense::Click);
            if r.hovered {
                ui.ctx.cursor = Cursor::Pointer;
            }
            Some(r)
        } else {
            None
        };

        let is_hov = row_resp.as_ref().is_some_and(|r| r.hovered) || rm_resp.as_ref().is_some_and(|r| r.hovered);
        let hov = ui.ctx.animate(id.with("h"), if is_hov { 1.0 } else { 0.0 }, widgets::snappy());
        let rm_hov = ui.ctx.animate(
            id.with("rmh"),
            if rm_resp.as_ref().is_some_and(|r| r.hovered) { 1.0 } else { 0.0 },
            widgets::snappy(),
        );

        let thumb = app.want_image(&game.image, None, CAPSULE_W);
        let has_lua = app.has_game(game.appid);
        let thumb_r = rect(rr.min.x + 8.0, rr.center().y - 20.0, 86.0, 40.0);
        let text_x = thumb_r.max.x + 11.0 + 2.0 * hov;
        let text_w = (rm_r.min.x - 8.0 - text_x).max(40.0);

        let name_fit = widgets::truncate(ui.ctx, &game.name, 12.6, Weight::Semibold, text_w);
        let name_l = ui.layout_text(&name_fit, &TextStyle::new(12.6).weight(Weight::Semibold));
        let id_l = ui.layout_text(&format!("#{}", game.appid), &TextStyle::new(10.0).weight(Weight::Medium).mono());
        let price_l = (!game.price.is_empty())
            .then(|| ui.layout_text(&game.price, &TextStyle::new(10.5).weight(Weight::Semibold)));
        let added_l = has_lua.then(|| ui.layout_text("Added", &TextStyle::new(9.5).weight(Weight::Bold)));

        {
            let mut p = ui.painter();
            p.opacity = pop;
            if hov > 0.01 {
                p.fill(rr, Corner::Radius(9.0), Color::white(0.08 * hov));
                p.stroke(rr.shrink(0.5), Corner::Radius(9.0), 1.0, Color::white(0.15 * hov));
            }
        }

        widgets::paint_art_smooth(
            &mut ui,
            ("sr-thumb", idx, game.appid),
            thumb_r,
            Corner::Radius(6.0),
            thumb,
            game.appid,
            1.0 + 0.06 * hov,
            pop,
        );

        {
            let mut p = ui.painter();
            p.opacity = pop;
            p.stroke(thumb_r.shrink(0.5), Corner::Radius(6.0), 1.0, Color::white(0.10 + 0.16 * hov));
            p.text(
                vec2(text_x, rr.min.y + 8.0),
                &name_l,
                theme::TEXT_SOFT.lerp(theme::TEXT_WHITE, hov),
            );
            let mut mx = text_x;
            let meta_y = rr.min.y + 28.0;
            p.text(vec2(mx, meta_y), &id_l, theme::TEXT_FAINT);
            mx += id_l.size.x + 10.0;
            if let Some(pl) = &price_l {
                p.text(vec2(mx, meta_y), pl, theme::TEXT_DIM.lerp(theme::TEXT_SOFT, hov));
                mx += pl.size.x + 10.0;
            }
            if let Some(al) = &added_l {
                let _ = widgets::paint_pill(
                    &mut p,
                    mx,
                    meta_y - 2.0,
                    16.0,
                    al,
                    6.0,
                    Corner::Capsule,
                    theme::SALE.alpha(0.20),
                    theme::SALE_BRIGHT.alpha(0.35),
                    theme::SALE_BRIGHT,
                );
            }
            if hov > 0.05 {
                if rm_hov > 0.01 {
                    p.fill(rm_r, Corner::Capsule, Color::white(0.12 * rm_hov));
                }
                p.icon(
                    rm_r.center(),
                    10.0,
                    Icon::Close,
                    theme::TEXT_DIM.lerp(theme::TEXT_WHITE, rm_hov),
                );
            }
        }

        if rm_resp.is_some_and(|r| r.clicked()) {
            remove_idx = Some(idx);
        } else if row_resp.is_some_and(|r| r.clicked()) {
            picked = Some((game.appid, game.name.clone()));
        }
        ry += row_h;
    }

    if let Some(i) = remove_idx {
        if i < recent.len() {
            recent.remove(i);
            save_recent_games(ui.ctx, &recent);
        }
    }

    if let Some((appid, name)) = picked {
        app.open_detail(appid, &name);
        close = true;
    }

    if close {
        ui.ctx.set(open_key, false);
    }
}

pub(crate) fn paint_avatar(p: &mut Painter, r: Rect, img: Option<Img>) {
    let mask = p.add_mask(r, Corner::Capsule, false, Feather::default());
    p.with_mask(mask, |p| match img {
        Some(i) if i.w > 0 && i.h > 0 => {
            let uv = theme::cover_uv_px(i.w, i.h, r.width(), r.height());
            p.image(r, Corner::Capsule, i.id, uv, Color::WHITE);
        }
        _ => {
            p.gradient(r, Corner::Capsule, Color::hex(0x27272E), Color::hex(0x111115), vec2(0.2, 1.0));
            p.icon(r.center(), r.width() * 0.58, Icon::User, Color::white(0.92));
        }
    });
    p.stroke(r.shrink(0.5), Corner::Capsule, 1.0, Color::rgba(1.0, 1.0, 1.0, 0.24));
}

pub fn brand_menu(app: &mut SteamBro, ctx: &mut Context) {
    let pop = ctx.animate_bool(Id::new("bm-pop"), app.menu_open, Tuning::SMOOTH);
    if !app.menu_open && pop <= 0.005 {
        return;
    }
    let interactive = app.menu_open;
    let screen = ctx.screen;
    let layer = ctx.layer(Id::new("brand-menu-layer"), Order::Popup);
    let mut ui = Ui::new(ctx, layer, Id::new("brand-menu-ui"), screen);
    ui.spacing = 0.0;

    let mut close = false;
    if interactive {
        let scrim = ui.interact(ui.make_id("bm-scrim"), screen, Sense::Click);
        close = scrim.clicked();
    }

    let menu_x = 18.0;
    let menu_y = TOPBAR_H + 6.0 - (1.0 - pop) * 10.0;
    let menu_w = 224.0;
    let menu_h = 260.0;
    let base_r = rect(menu_x, menu_y, menu_w, menu_h);
    let menu_r = Rect::from_center_size(base_r.center(), base_r.size() * (0.95 + 0.05 * pop));

    let _ = ui.glass(Id::new("bm-glass"), menu_r, Corner::Radius(12.0), theme::PANEL, true);
    if interactive {
        let _ = ui.interact(ui.make_id("bm-block"), menu_r, Sense::Hover);
    }
    {
        let mut p = ui.painter();
        p.opacity = pop;
        p.gradient(
            menu_r,
            Corner::Radius(12.0),
            Color::rgba(0.055, 0.055, 0.064, 0.92),
            Color::rgba(0.022, 0.022, 0.028, 0.96),
            vec2(0.0, 1.0),
        );
        p.fill(
            rect(menu_r.min.x + 14.0, menu_r.min.y + 1.2, (menu_r.width() - 28.0).max(0.0), 1.0),
            Corner::Radius(0.5),
            Color::white(0.14),
        );
        p.stroke(menu_r.shrink(0.5), Corner::Radius(12.0), 1.0, Color::white(0.15));
    }

    let mut y = menu_r.min.y + 8.0;
    let inner_x = menu_r.min.x + 6.0;
    let inner_w = menu_r.width() - 12.0;

    if menu_row(
        &mut ui,
        "bm-cracksteam",
        rect(inner_x, y, inner_w, 34.0),
        "Apply CrackSteam",
        Some(Icon::Flash),
        false,
        pop,
        interactive,
    ) {
        app.cracksteam_open = true;
        app.profile_menu_open = false;
        close = true;
    }
    y += 38.0;

    {
        let mut p = ui.painter();
        p.opacity = pop;
        p.fill(rect(menu_r.min.x + 12.0, y + 3.0, menu_r.width() - 24.0, 1.0), 0.0, theme::HAIRLINE);
    }
    y += 10.0;

    let steam_label = if app.steam_running { "Restart Steam" } else { "Launch Steam" };
    if menu_row(
        &mut ui,
        "bm-steam",
        rect(inner_x, y, inner_w, 34.0),
        steam_label,
        Some(Icon::Play),
        false,
        pop,
        interactive,
    ) {
        app.toggle_steam(&mut ui.ctx);
        close = true;
    }
    y += 38.0;

    let perf_label = match app.state.performance {
        store::PerfMode::Auto => "Performance: Auto",
        store::PerfMode::On => "Performance: Low power",
        store::PerfMode::Off => "Performance: Full",
    };
    if menu_row(
        &mut ui,
        "bm-perf",
        rect(inner_x, y, inner_w, 34.0),
        perf_label,
        Some(Icon::Sliders),
        false,
        pop,
        interactive,
    ) {
        app.state.performance = match app.state.performance {
            store::PerfMode::Auto => store::PerfMode::On,
            store::PerfMode::On => store::PerfMode::Off,
            store::PerfMode::Off => store::PerfMode::Auto,
        };
        app.state.save();
    }
    y += 38.0;

    if menu_row(
        &mut ui,
        "bm-manual-add",
        rect(inner_x, y, inner_w, 34.0),
        "Manual Add Game",
        Some(Icon::Plus),
        false,
        pop,
        interactive,
    ) {
        app.manual_add_open = true;
        app.manual_add_result = None;
        app.profile_menu_open = false;
        close = true;
    }
    y += 38.0;

    if menu_row(
        &mut ui,
        "bm-settings",
        rect(inner_x, y, inner_w, 34.0),
        "Settings",
        Some(Icon::Gear),
        false,
        pop,
        interactive,
    ) {
        app.open_settings();
        close = true;
    }
    y += 38.0;

    {
        let mut p = ui.painter();
        p.opacity = pop;
        p.fill(rect(menu_r.min.x + 12.0, y + 3.0, menu_r.width() - 24.0, 1.0), 0.0, theme::HAIRLINE);
    }
    y += 10.0;

    if menu_row_danger(
        &mut ui,
        "bm-exit",
        rect(inner_x, y, inner_w, 34.0),
        "Exit SteamBro",
        pop,
        interactive,
    ) {
        std::process::exit(0);
    }

    if close {
        app.menu_open = false;
    }
}

#[allow(clippy::too_many_arguments)]
fn menu_row(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash,
    r: Rect,
    label: &str,
    icon: Option<Icon>,
    has_sub: bool,
    opacity: f32,
    interactive: bool,
) -> bool {
    let id = ui.make_id(id_salt);
    let resp = if interactive {
        let resp = ui.interact(id, r, Sense::Click);
        if resp.hovered {
            ui.ctx.cursor = Cursor::Pointer;
        }
        Some(resp)
    } else {
        None
    };
    let is_hov = resp.as_ref().is_some_and(|r| r.hovered);
    let hov = ui.ctx.animate(id.with("h"), if is_hov { 1.0 } else { 0.0 }, widgets::snappy());
    let tl = ui.layout_text(label, &TextStyle::new(12.5).weight(Weight::Medium));
    {
        let mut p = ui.painter();
        p.opacity = opacity;
        if hov > 0.01 {
            p.fill(r, Corner::Radius(8.0), Color::white(0.09 * hov));
            p.stroke(r.shrink(0.5), Corner::Radius(8.0), 1.0, Color::white(0.16 * hov));
        }
        let mut tx = r.min.x + 12.0 + 2.0 * hov;
        if let Some(ic) = icon {
            p.icon(vec2(tx + 7.0, r.center().y), 14.0, ic, theme::TEXT_DIM.lerp(Color::WHITE, hov));
            tx += 24.0;
        }
        p.text(vec2(tx, r.center().y - tl.size.y * 0.5), &tl, theme::TEXT_SOFT.lerp(theme::TEXT_WHITE, hov));
        if has_sub {
            p.icon(vec2(r.max.x - 14.0, r.center().y), 11.0, Icon::ChevronRight, theme::TEXT_FAINT.lerp(Color::WHITE, hov));
        }
    }
    resp.is_some_and(|r| r.clicked())
}

fn menu_row_danger(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash,
    r: Rect,
    label: &str,
    opacity: f32,
    interactive: bool,
) -> bool {
    let id = ui.make_id(id_salt);
    let resp = if interactive {
        let resp = ui.interact(id, r, Sense::Click);
        if resp.hovered {
            ui.ctx.cursor = Cursor::Pointer;
        }
        Some(resp)
    } else {
        None
    };
    let is_hov = resp.as_ref().is_some_and(|r| r.hovered);
    let hov = ui.ctx.animate(id.with("h"), if is_hov { 1.0 } else { 0.0 }, widgets::snappy());
    let tl = ui.layout_text(label, &TextStyle::new(12.5).weight(Weight::Medium));
    {
        let mut p = ui.painter();
        p.opacity = opacity;
        if hov > 0.01 {
            p.fill(r, Corner::Radius(8.0), theme::DANGER.alpha(0.20 * hov));
            p.stroke(r.shrink(0.5), Corner::Radius(8.0), 1.0, theme::DANGER_BRIGHT.alpha(0.35 * hov));
        }
        let shift = 2.0 * hov;
        p.icon(vec2(r.min.x + 19.0 + shift, r.center().y), 13.0, Icon::Close, theme::TEXT_DIM.lerp(theme::DANGER_SOFT, hov));
        p.text(vec2(r.min.x + 36.0 + shift, r.center().y - tl.size.y * 0.5), &tl, theme::TEXT_SOFT.lerp(theme::DANGER_SOFT, hov));
    }
    resp.is_some_and(|r| r.clicked())
}

pub fn profile_menu(app: &mut SteamBro, ctx: &mut Context) {
    let pop = ctx.animate_bool(Id::new("pfm-pop"), app.profile_menu_open, Tuning::SMOOTH);
    if !app.profile_menu_open && pop <= 0.005 {
        return;
    }
    let interactive = app.profile_menu_open;
    let screen = ctx.screen;
    let layer = ctx.layer(Id::new("profile-menu-layer"), Order::Popup);
    let mut ui = Ui::new(ctx, layer, Id::new("profile-menu-ui"), screen);
    ui.spacing = 0.0;

    let mut close = false;
    if interactive {
        let scrim = ui.interact(ui.make_id("pfm-scrim"), screen, Sense::Click);
        close = scrim.clicked();
    }

    let accounts = app.local_accounts.clone();
    let active_id = app.active_steamid.clone();
    let is_discord_mode = app.state.profile_mode == crate::store::ProfileMode::Discord;
    let discord_prof = app.state.discord_profile.clone();

    let anchor = app.profile_chip_rect.unwrap_or_else(|| {
        rect(screen.max.x - 72.0, 12.0, 44.0, 32.0)
    });
    let panel_w = 284.0;
    let panel_x = (anchor.max.x - panel_w)
        .clamp(8.0, (screen.max.x - panel_w - 8.0).max(8.0));
    let panel_y = TOPBAR_H + 6.0 - (1.0 - pop) * 10.0;
    let header_h = 46.0;
    let footer_h = 46.0;
    let max_panel_h = (screen.max.y - panel_y - 12.0).max(140.0);
    let list_h = if is_discord_mode {
        if let Some(_) = discord_prof.as_ref() {
            let has_act = app.discord_presence.as_ref().is_some_and(|p| p.activity_name.is_some());
            if has_act { 246.0 } else { 190.0 }
        } else {
            118.0
        }
    } else {
        (accounts.len().max(1) as f32 * 50.0)
            .clamp(52.0, 260.0)
            .min((max_panel_h - header_h - footer_h - 12.0).max(48.0))
    };
    let panel_h = header_h + list_h + footer_h + 14.0;
    let base_r = rect(panel_x, panel_y, panel_w, panel_h);
    let panel_r = Rect::from_center_size(base_r.center(), base_r.size() * (0.95 + 0.05 * pop));

    let _ = ui.glass(Id::new("pfm-glass"), panel_r, Corner::Radius(12.0), theme::PANEL, true);
    if interactive {
        let _ = ui.interact(ui.make_id("pfm-block"), panel_r, Sense::Hover);
    }

    let sw_lbl = if is_discord_mode { "⇄ Steam" } else { "⇄ Discord" };
    let sw_l = ui.layout_text(sw_lbl, &TextStyle::new(9.8).weight(Weight::Bold));
    let sw_w = sw_l.size.x + 16.0;
    let sw_h = 20.0;
    let cy_hdr = panel_r.min.y + header_h * 0.5 + 2.0;
    let sw_r = rect(panel_r.max.x - 12.0 - sw_w, cy_hdr - sw_h * 0.5, sw_w, sw_h);
    let sw_resp = if interactive {
        let r = ui
            .interact(ui.make_id("pfm-mode-switch"), sw_r, Sense::Click)
            .on_hover_text(&mut ui, if is_discord_mode { "Switch to Steam Accounts" } else { "Switch to Discord Profile" });
        if r.hovered {
            ui.ctx.cursor = Cursor::Pointer;
        }
        Some(r)
    } else {
        None
    };
    let swhov = ui.ctx.animate(
        Id::new("pfm-sw-hov"),
        if sw_resp.as_ref().is_some_and(|r| r.hovered) { 1.0 } else { 0.0 },
        widgets::snappy(),
    );

    {
        let title_str = if is_discord_mode { "Discord Profile" } else { "Steam Accounts" };
        let title_l = ui.layout_text(title_str, &TextStyle::new(12.5).weight(Weight::Bold));
        let mut p = ui.painter();
        p.opacity = pop;
        p.gradient(
            panel_r,
            Corner::Radius(12.0),
            Color::rgba(0.055, 0.055, 0.064, 0.92),
            Color::rgba(0.022, 0.022, 0.028, 0.96),
            vec2(0.0, 1.0),
        );
        p.fill(
            rect(panel_r.min.x + 14.0, panel_r.min.y + 1.2, (panel_r.width() - 28.0).max(0.0), 1.0),
            Corner::Radius(0.5),
            Color::white(0.14),
        );
        p.stroke(panel_r.shrink(0.5), Corner::Radius(12.0), 1.0, Color::white(0.15));
        let tx = panel_r.min.x + 14.0;
        p.icon(vec2(tx + 7.0, cy_hdr), 14.0, Icon::User, Color::WHITE);
        p.text(vec2(tx + 22.0, cy_hdr - title_l.size.y * 0.5), &title_l, theme::TEXT_WHITE);

        widgets::paint_pill(
            &mut p,
            sw_r.min.x,
            sw_r.min.y,
            sw_h,
            &sw_l,
            8.0,
            Corner::Radius(6.0),
            Color::white(0.08 + 0.08 * swhov),
            Color::white(0.15 + 0.16 * swhov),
            theme::TEXT_SOFT.lerp(theme::TEXT_WHITE, swhov),
        );

        p.fill(
            rect(panel_r.min.x + 12.0, panel_r.min.y + header_h - 4.0, panel_r.width() - 24.0, 1.0),
            0.0,
            theme::HAIRLINE,
        );
    }

    if sw_resp.is_some_and(|r| r.clicked()) {
        app.set_profile_mode(if is_discord_mode {
            crate::store::ProfileMode::Steam
        } else {
            crate::store::ProfileMode::Discord
        });
    }

    let list_r = rect(
        panel_r.min.x + 4.0,
        panel_r.min.y + header_h,
        panel_r.width() - 8.0,
        list_h,
    );
    if is_discord_mode {
        if let Some(dc) = discord_prof.as_ref() {
            if interactive {
                let now = ui.ctx.time;
                app.refresh_discord_presence(now);
            }
            let av = app.discord_avatar_img();
            let banner = app.discord_banner_img();
            let pres = app.discord_presence.clone();
            let card_r = rect(
                list_r.min.x + 8.0,
                list_r.min.y + 6.0,
                list_r.width() - 16.0,
                list_r.height() - 12.0,
            );
            let banner_h = 64.0;
            let banner_r = rect(card_r.min.x, card_r.min.y, card_r.width(), banner_h);
            let name_txt = widgets::truncate(&mut ui.ctx, dc.display_name(), 14.5, Weight::Bold, (card_r.width() - 28.0).max(60.0));
            let sub_str = format!("@{}", dc.username);
            let sub_txt = widgets::truncate(&mut ui.ctx, &sub_str, 11.2, Weight::Medium, (card_r.width() - 110.0).max(40.0));
            let name_l = ui.layout_text(&name_txt, &TextStyle::new(14.5).weight(Weight::Bold));
            let sub_l = ui.layout_text(&sub_txt, &TextStyle::new(11.2).weight(Weight::Medium));
            let tag_l = dc.clan_tag.as_ref().map(|t| {
                ui.layout_text(t, &TextStyle::new(9.5).weight(Weight::Bold))
            });
            let id_l = ui.layout_text(&format!("ID {}", dc.id), &TextStyle::new(9.5).weight(Weight::Semibold).mono());
            let custom_l = pres.as_ref().and_then(|pr| pr.custom_status.as_ref()).map(|cs| {
                let fit = widgets::truncate(&mut ui.ctx, cs, 10.2, Weight::Medium, (card_r.width() - 116.0).max(60.0));
                ui.layout_text(&fit, &TextStyle::new(10.2).weight(Weight::Medium))
            });
            let act_layouts = pres.as_ref().and_then(|pr| {
                let name = pr.activity_name.as_ref()?;
                let kind = pr.activity_kind.as_deref().unwrap_or("Active in");
                let head = format!("{kind} {name}");
                let head_fit = widgets::truncate(&mut ui.ctx, &head, 10.5, Weight::Bold, (card_r.width() - 44.0).max(60.0));
                let sub = match (&pr.activity_details, &pr.activity_state) {
                    (Some(d), Some(s)) => format!("{d} — {s}"),
                    (Some(d), None) => d.clone(),
                    (None, Some(s)) => s.clone(),
                    (None, None) => String::new(),
                };
                let sub_fit = widgets::truncate(&mut ui.ctx, &sub, 10.0, Weight::Regular, (card_r.width() - 44.0).max(60.0));
                Some((
                    ui.layout_text(&head_fit, &TextStyle::new(10.5).weight(Weight::Bold)),
                    if sub_fit.is_empty() { None } else { Some(ui.layout_text(&sub_fit, &TextStyle::new(10.0))) },
                ))
            });

            let _ = ui.glass(Id::new("pfm-dc-card"), card_r, Corner::Radius(11.0), theme::CARD_GLASS, true);

            let mut p = ui.painter();
            p.opacity = pop;

            // Banner clipped to card's top rounded corners (dark theme fallback instead of blue)
            let card_mask = p.add_mask(card_r, Corner::Radius(11.0), false, Feather::default());
            p.with_mask(card_mask, |p| {
                if let Some(bimg) = banner && bimg.w > 0 && bimg.h > 0 {
                    let uv = theme::cover_uv_px(bimg.w, bimg.h, banner_r.width(), banner_r.height());
                    p.image(banner_r, 0.0, bimg.id, uv, Color::WHITE);
                } else if let Some(c) = dc.accent_color {
                    let accent = Color::hex(c);
                    p.gradient(
                        banner_r,
                        0.0,
                        accent.lerp(Color::hex(0x0B0C10), 0.25),
                        accent.lerp(Color::hex(0x07080B), 0.65),
                        vec2(0.0, 1.0),
                    );
                } else {
                    p.gradient(
                        banner_r,
                        0.0,
                        Color::rgba(0.11, 0.115, 0.135, 1.0),
                        Color::rgba(0.055, 0.058, 0.068, 1.0),
                        vec2(0.0, 1.0),
                    );
                }
            });
            p.stroke(card_r.shrink(0.5), Corner::Radius(11.0), 1.0, Color::white(0.13));

            // Overlapping avatar with dark cutout ring + live status dot
            let av_size = 56.0;
            let av_r = rect(card_r.min.x + 14.0, banner_r.max.y - av_size * 0.52, av_size, av_size);
            let ring_r = av_r.expand(3.5);
            p.fill(ring_r, Corner::Capsule, Color::rgba(0.042, 0.044, 0.052, 1.0));
            paint_avatar(&mut p, av_r, av);
            let dot_col = match pres.as_ref().map(|pr| pr.status.as_str()) {
                Some("idle") => Color::hex(0xF0B232),
                Some("dnd") => theme::DANGER_BRIGHT,
                Some("offline") => theme::TEXT_DIM,
                _ => theme::SALE_BRIGHT,
            };
            let dot_c = vec2(av_r.max.x - 8.0, av_r.max.y - 8.0);
            p.fill(Rect::from_center_size(dot_c, vec2(15.0, 15.0)), Corner::Capsule, Color::rgba(0.042, 0.044, 0.052, 1.0));
            p.fill(Rect::from_center_size(dot_c, vec2(10.0, 10.0)), Corner::Capsule, dot_col);

            // Optional custom status bubble to the right of avatar
            if let Some(cl) = &custom_l {
                let bub_w = (cl.size.x + 18.0).min((card_r.max.x - av_r.max.x - 18.0).max(60.0));
                let bub_r = rect(av_r.max.x + 10.0, banner_r.max.y + 4.0, bub_w, 24.0);
                p.fill(bub_r, Corner::Radius(8.0), Color::white(0.065));
                p.stroke(bub_r.shrink(0.5), Corner::Radius(8.0), 1.0, Color::white(0.12));
                p.text(vec2(bub_r.min.x + 9.0, bub_r.center().y - cl.size.y * 0.5), cl, theme::TEXT_SOFT);
            }

            // Name, @username + Server Tag, and ID/activity
            let tx = card_r.min.x + 14.0;
            let name_y = av_r.max.y + 8.0;
            p.text(vec2(tx, name_y), &name_l, theme::TEXT_WHITE);
            let sub_y = name_y + name_l.size.y + 3.0;
            p.text(vec2(tx, sub_y), &sub_l, theme::TEXT_SOFT);
            if let Some(tl) = &tag_l {
                widgets::paint_pill(
                    &mut p,
                    tx + sub_l.size.x + 8.0,
                    sub_y - 1.0,
                    17.0,
                    tl,
                    6.0,
                    Corner::Radius(5.0),
                    Color::white(0.08),
                    Color::white(0.16),
                    theme::TEXT_SOFT,
                );
            }
            let badge_y = sub_y + sub_l.size.y + 8.0;
            widgets::paint_pill(
                &mut p,
                tx,
                badge_y,
                18.0,
                &id_l,
                7.0,
                Corner::Radius(5.0),
                Color::white(0.06),
                Color::white(0.13),
                theme::TEXT_DIM,
            );
            if let Some((head_l, sub_act)) = &act_layouts {
                let act_r = rect(tx, badge_y + 24.0, card_r.width() - 28.0, 44.0);
                p.fill(act_r, Corner::Radius(8.0), Color::white(0.05));
                p.stroke(act_r.shrink(0.5), Corner::Radius(8.0), 1.0, Color::white(0.10));
                p.text(vec2(act_r.min.x + 10.0, act_r.min.y + 8.0), head_l, theme::TEXT_WHITE);
                if let Some(sl) = sub_act {
                    p.text(vec2(act_r.min.x + 10.0, act_r.min.y + 24.0), sl, theme::TEXT_DIM);
                }
            }
        } else {
            let t1 = ui.layout_text(
                "No Discord account linked",
                &TextStyle::new(12.2).weight(Weight::Semibold),
            );
            let t2 = ui.layout_text(
                "Link your Discord to sync your profile here.",
                &TextStyle::new(10.5),
            );
            let mut p = ui.painter();
            p.opacity = pop;
            let cx = list_r.center().x;
            let cy = list_r.center().y;
            p.text(vec2(cx - t1.size.x * 0.5, cy - t1.size.y - 2.0), &t1, theme::TEXT_SOFT);
            p.text(vec2(cx - t2.size.x * 0.5, cy + 4.0), &t2, theme::TEXT_DIM);
        }
    } else if accounts.is_empty() {
        let t1 = ui.layout_text(
            "No local Steam accounts found",
            &TextStyle::new(12.0).weight(Weight::Semibold),
        );
        let t2 = ui.layout_text(
            "Sign in to Steam once, then hit Refresh below.",
            &TextStyle::new(10.5),
        );
        let mut p = ui.painter();
        p.opacity = pop;
        let cx = list_r.center().x;
        let cy = list_r.center().y;
        p.text(vec2(cx - t1.size.x * 0.5, cy - t1.size.y - 2.0), &t1, theme::TEXT_SOFT);
        p.text(vec2(cx - t2.size.x * 0.5, cy + 4.0), &t2, theme::TEXT_DIM);
    } else {
        ui.in_rect(Id::new("pfm-list"), list_r, |ui| {
            ScrollArea::new()
                .id("profile-accounts-scroll")
                .bar_inset(2.0)
                .show(ui, |ui| {
                    ui.spacing = 0.0;
                    let row_w = ui.available_width();
                    for (idx, acc) in accounts.iter().enumerate() {
                        let row = ui.allocate(vec2(row_w, 46.0));
                        let r = rect(row.min.x + 2.0, row.min.y + 2.0, row_w - 8.0, 42.0);
                        let id = ui.make_id(("pfm-acc", idx));
                        let resp = if interactive {
                            let resp = ui.interact(id, r, Sense::Click);
                            if resp.hovered {
                                ui.ctx.cursor = Cursor::Pointer;
                            }
                            Some(resp)
                        } else {
                            None
                        };
                        let is_hov = resp.as_ref().is_some_and(|r| r.hovered);
                        let hov = ui.ctx.animate(
                            id.with("h"),
                            if is_hov { 1.0 } else { 0.0 },
                            widgets::snappy(),
                        );
                        let is_active = active_id.as_deref() == Some(acc.steamid64.as_str());
                        let avatar = app.avatar_img_for(&acc.steamid64);
                        let name_txt = widgets::truncate(
                            &mut ui.ctx,
                            acc.display_name(),
                            12.0,
                            Weight::Semibold,
                            (r.width() - 92.0).max(24.0),
                        );
                        let sub_txt = if acc.account_name.trim().is_empty()
                            || acc.account_name.trim().eq_ignore_ascii_case(acc.display_name())
                        {
                            acc.steamid64.clone()
                        } else {
                            format!("{}  ·  {}", acc.account_name.trim(), acc.steamid64)
                        };
                        let sub_txt = widgets::truncate(
                            &mut ui.ctx,
                            &sub_txt,
                            10.0,
                            Weight::Regular,
                            (r.width() - 92.0).max(24.0),
                        );
                        let name_l = ui.layout_text(&name_txt, &TextStyle::new(12.0).weight(Weight::Semibold));
                        let sub_l = ui.layout_text(&sub_txt, &TextStyle::new(10.0));
                        {
                            let mut p = ui.painter();
                            p.opacity = pop;
                            if is_active {
                                p.fill(r, Corner::Radius(9.0), Color::white(0.09 + 0.04 * hov));
                                p.stroke(r.shrink(0.5), Corner::Radius(9.0), 1.0, Color::white(0.20 + 0.12 * hov));
                            } else if hov > 0.01 {
                                p.fill(r, Corner::Radius(9.0), Color::white(0.07 * hov));
                                p.stroke(r.shrink(0.5), Corner::Radius(9.0), 1.0, Color::white(0.14 * hov));
                            }
                            let av_r = rect(r.min.x + 7.0, r.center().y - 14.0, 28.0, 28.0);
                            paint_avatar(&mut p, av_r, avatar);
                            let tx = av_r.max.x + 9.0;
                            p.text(
                                vec2(tx, r.center().y - 13.0),
                                &name_l,
                                if is_active {
                                    theme::TEXT_WHITE
                                } else {
                                    theme::TEXT_SOFT.lerp(theme::TEXT_WHITE, hov)
                                },
                            );
                            p.text(vec2(tx, r.center().y + 2.0), &sub_l, theme::TEXT_DIM);
                            if is_active {
                                p.icon(vec2(r.max.x - 16.0, r.center().y), 12.0, Icon::Check, Color::WHITE);
                            } else {
                                p.icon(
                                    vec2(r.max.x - 16.0, r.center().y),
                                    12.0,
                                    Icon::ChevronsUpDown,
                                    theme::TEXT_FAINT.lerp(Color::WHITE, hov),
                                );
                            }
                        }
                        if resp.is_some_and(|r| r.clicked()) {
                            if is_active {
                                app.profile_menu_open = false;
                                close = true;
                            } else {
                                app.set_active_account(acc.steamid64.clone(), ui.ctx);
                                close = true;
                            }
                        }
                    }
                });
        });
    }

    if interactive {
        let foot_y = panel_r.max.y - footer_h - 4.0;
        let btn_w = (panel_r.width() - 24.0 - 8.0) * 0.5;
        let refresh_r = rect(panel_r.min.x + 12.0, foot_y + 4.0, btn_w, 32.0);
        let profile_r = rect(refresh_r.max.x + 8.0, foot_y + 4.0, btn_w, 32.0);
        if is_discord_mode {
            if discord_prof.is_some() {
                if widgets::glass_button(
                    &mut ui,
                    "pfm-dc-relink",
                    refresh_r,
                    if app.discord_linking { "Linking…" } else { "Relink" },
                    None,
                    BtnVariant::Ghost,
                    8.0,
                    !app.discord_linking,
                )
                .clicked()
                {
                    app.link_discord(ui.ctx);
                    close = true;
                }
                if widgets::glass_button(
                    &mut ui,
                    "pfm-dc-unlink",
                    profile_r,
                    "Unlink",
                    None,
                    BtnVariant::DangerGhost,
                    8.0,
                    true,
                )
                .clicked()
                {
                    app.unlink_discord(ui.ctx);
                }
            } else {
                let full_r = rect(panel_r.min.x + 12.0, foot_y + 4.0, panel_r.width() - 24.0, 32.0);
                if widgets::glass_button(
                    &mut ui,
                    "pfm-dc-link",
                    full_r,
                    if app.discord_linking { "Linking…" } else { "Link Discord" },
                    Some(Icon::Link),
                    BtnVariant::Primary,
                    8.0,
                    !app.discord_linking,
                )
                .clicked()
                {
                    app.link_discord(ui.ctx);
                    close = true;
                }
            }
        } else {
            if widgets::glass_button(
                &mut ui,
                "pfm-refresh",
                refresh_r,
                "Refresh",
                None,
                BtnVariant::Ghost,
                8.0,
                true,
            )
            .clicked()
            {
                app.refresh_accounts(&mut ui.ctx);
            }
            let has_active = app.active_steamid.is_some();
            if widgets::glass_button(
                &mut ui,
                "pfm-view",
                profile_r,
                "View Profile",
                None,
                BtnVariant::Ghost,
                8.0,
                has_active,
            )
            .clicked()
            {
                app.open_active_profile(&mut ui.ctx);
                close = true;
            }
        }
    }

    if close {
        app.profile_menu_open = false;
    }
}

pub fn cracksteam_modal(app: &mut SteamBro, ctx: &mut Context) {
    let pop = ctx.animate_bool(Id::new("csm-pop"), app.cracksteam_open, Tuning::SMOOTH);
    if !app.cracksteam_open && pop <= 0.005 {
        return;
    }
    let interactive = app.cracksteam_open;
    let screen = ctx.screen;
    let layer = ctx.layer(Id::new("cracksteam-modal-layer"), Order::Modal);
    let mut ui = Ui::new(ctx, layer, Id::new("cracksteam-modal-ui"), screen);
    ui.spacing = 0.0;

    let mut close = false;
    if interactive {
        let scrim = ui.interact(ui.make_id("csm-scrim"), screen, Sense::Click);
        close = scrim.clicked() && !app.cracksteam_busy;
    }
    ui.painter().fill(screen, 0.0, Color::rgba(0.0, 0.0, 0.0, 0.70 * pop));

    let done = app.cracksteam_result.is_some();
    let failed = matches!(app.cracksteam_result, Some(Err(_)));
    let show_bar = app.cracksteam_busy || done;

    let card_w = 448.0;
    let body_text = if show_bar {
        app.cracksteam_label.clone()
    } else {
        "Downloads the latest dwmapi.dll release from CrackSteam-Fallback and drops it directly into your Steam folder (closes and restarts Steam if it's running).".to_string()
    };
    let head_text = if failed {
        "Something went wrong"
    } else if done {
        "CrackSteam is now installed"
    } else {
        "Install CrackSteam (dwmapi.dll)"
    };
    let title_l = ui.layout_text("Apply CrackSteam", &TextStyle::new(14.0).weight(Weight::Bold));
    let badge_text = if failed {
        "FAILED"
    } else if done {
        "DONE"
    } else if app.cracksteam_busy {
        "WORKING"
    } else {
        "READY"
    };
    let badge_l = ui.layout_text(badge_text, &TextStyle::new(9.0).weight(Weight::Bold));
    let head_l = ui.layout_text(head_text, &TextStyle::new(17.0).weight(Weight::Bold).wrap(card_w - 86.0));
    let msg_wrap_w = card_w - 40.0 - 46.0 - 20.0;
    let msg_measure = ui.layout_text(&body_text, &TextStyle::new(12.0).wrap(msg_wrap_w));

    let bar_reserve = if show_bar { 24.0 } else { 12.0 };
    let desired_box_h = 14.0 + head_l.size.y + 8.0 + msg_measure.size.y + bar_reserve;
    let max_card_h = (screen.height() - 80.0).max(224.0).min(460.0);
    let card_h = (desired_box_h + 122.0).clamp(224.0, max_card_h);

    let card_r = {
        let base = Rect::from_center_size(
            screen.center() + vec2(0.0, (1.0 - pop) * 14.0),
            vec2(card_w, card_h),
        );
        Rect::from_center_size(base.center(), base.size() * (0.94 + 0.06 * pop))
    };
    let _ = ui.glass(Id::new("csm-glass"), card_r, Corner::Radius(13.0), theme::PANEL, true);
    if interactive {
        let _ = ui.interact(ui.make_id("csm-block"), card_r, Sense::Hover);
    }

    let box_r = rect(card_r.min.x + 20.0, card_r.min.y + 62.0, card_r.width() - 40.0, card_r.height() - 122.0);
    let tx = box_r.min.x + 46.0;
    let log_top = box_r.min.y + 14.0 + head_l.size.y + 8.0;
    let log_bottom = box_r.max.y - bar_reserve;
    let log_r = rect(tx, log_top, (box_r.max.x - 12.0 - tx).max(10.0), (log_bottom - log_top).max(10.0));

    let total = net::CRACKSTEAM_TOTAL_STEPS as f32;
    let target_frac = if show_bar {
        if done {
            1.0
        } else if app.cracksteam_progress > 0.0 {
            app.cracksteam_progress.clamp(0.0, 1.0)
        } else {
            (app.cracksteam_step as f32 / total).clamp(0.0, 1.0)
        }
    } else {
        0.0
    };
    let anim_frac = ui.ctx.animate(Id::new("csm-prog"), target_frac, Tuning::SMOOTH);

    let badge_color = if failed { theme::DANGER_BRIGHT } else { Color::WHITE };
    let logo_img = widgets::brand_logo_id(ui.ctx);
    {
        let mut p = ui.painter();
        p.opacity = pop;
        p.gradient(
            card_r,
            Corner::Radius(13.0),
            Color::rgba(0.055, 0.055, 0.064, 0.94),
            Color::rgba(0.022, 0.022, 0.028, 0.97),
            vec2(0.0, 1.0),
        );
        p.fill(
            rect(card_r.min.x + 16.0, card_r.min.y + 1.2, (card_r.width() - 32.0).max(0.0), 1.0),
            Corner::Radius(0.5),
            Color::white(0.14),
        );
        p.stroke(card_r.shrink(0.5), Corner::Radius(13.0), 1.0, Color::white(0.15));

        let logo_r = rect(card_r.min.x + 20.0, card_r.min.y + 15.0, 22.0, 22.0);
        widgets::paint_logo(&mut p, logo_r, logo_img);
        p.text(vec2(logo_r.max.x + 10.0, logo_r.center().y - title_l.size.y * 0.5), &title_l, theme::TEXT_WHITE);
        widgets::paint_pill(
            &mut p,
            logo_r.max.x + 10.0 + title_l.size.x + 10.0,
            logo_r.center().y - 9.0,
            18.0,
            &badge_l,
            6.0,
            Corner::Radius(4.0),
            badge_color.alpha(0.12),
            badge_color.alpha(0.28),
            badge_color,
        );

        p.fill(rect(card_r.min.x + 20.0, card_r.min.y + 50.0, card_r.width() - 40.0, 1.0), 0.0, theme::HAIRLINE);

        p.fill(box_r, Corner::Radius(9.0), Color::rgba(0.03, 0.03, 0.036, 0.90));
        p.stroke(box_r.shrink(0.5), Corner::Radius(9.0), 1.0, Color::white(0.09));
        p.icon(vec2(box_r.min.x + 22.0, box_r.min.y + 24.0), 22.0, Icon::Flash, badge_color);
        p.text(vec2(tx, box_r.min.y + 14.0), &head_l, badge_color);

        if show_bar {
            let bar_r = rect(box_r.min.x + 20.0, box_r.max.y - 16.0, box_r.width() - 40.0, 6.0);
            p.fill(bar_r, Corner::Capsule, Color::white(0.09));
            if anim_frac > 0.005 {
                let fill_r = rect(bar_r.min.x, bar_r.min.y, (bar_r.width() * anim_frac).max(6.0), bar_r.height());
                let fill_c = if failed { theme::DANGER_BRIGHT } else { Color::WHITE };
                p.fill(fill_r, Corner::Capsule, fill_c);
            }
        }
    }

    ui.in_rect(Id::new("csm-log-body"), log_r, |ui| {
        ScrollArea::new()
            .id("csm-log-scroll")
            .insets(0.0, 0.0)
            .bar_inset(0.0)
            .show(ui, |ui| {
                let l = ui.layout_text(&body_text, &TextStyle::new(12.0).wrap((ui.available_width() - 8.0).max(10.0)));
                let r = ui.allocate(vec2(ui.available_width(), l.size.y));
                let mut p = ui.painter();
                p.opacity = pop;
                p.text(r.min, &l, theme::TEXT_DIM);
            });
    });

    if interactive {
        let xr = rect(card_r.max.x - 18.0 - 24.0, card_r.min.y + 14.0, 24.0, 24.0);
        if widgets::glass_button(&mut ui, "csm-x", xr, "", Some(Icon::Close), BtnVariant::UtilIcon, 6.0, true).clicked() {
            if app.cracksteam_busy {
                app.cancel_cracksteam_install();
                return;
            }
            close = true;
        }

        if !app.cracksteam_busy && !done {
            let cancel_r = rect(card_r.max.x - 20.0 - 82.0 - 8.0 - 82.0, card_r.max.y - 16.0 - 34.0, 82.0, 34.0);
            if widgets::glass_button(&mut ui, "csm-cancel", cancel_r, "Cancel", None, BtnVariant::Ghost, 8.0, true).clicked() {
                close = true;
            }
            let start_r = rect(card_r.max.x - 20.0 - 82.0, card_r.max.y - 16.0 - 34.0, 82.0, 34.0);
            if widgets::glass_button(&mut ui, "csm-start", start_r, "Start", Some(Icon::Flash), BtnVariant::Primary, 8.0, true).clicked() {
                app.start_cracksteam_install();
            }
        } else if app.cracksteam_busy {
            let cancel_r = rect(card_r.max.x - 20.0 - 82.0, card_r.max.y - 16.0 - 34.0, 82.0, 34.0);
            if widgets::glass_button(&mut ui, "csm-cancel-busy", cancel_r, "Cancel", None, BtnVariant::Ghost, 8.0, true).clicked() {
                app.cancel_cracksteam_install();
                return;
            }
        } else if done {
            let ok_r = rect(card_r.max.x - 20.0 - 82.0, card_r.max.y - 16.0 - 34.0, 82.0, 34.0);
            if widgets::glass_button(&mut ui, "csm-ok", ok_r, "Close", None, BtnVariant::Primary, 8.0, true).clicked() {
                close = true;
            }
        }
    }

    if close {
        app.cracksteam_open = false;
        app.cracksteam_result = None;
    }
}

pub fn manual_add_modal(app: &mut SteamBro, ctx: &mut Context) {
    let pop = ctx.animate_bool(Id::new("mam-pop"), app.manual_add_open, Tuning::SMOOTH);
    if !app.manual_add_open && pop <= 0.005 {
        return;
    }
    let interactive = app.manual_add_open;
    let screen = ctx.screen;
    let layer = ctx.layer(Id::new("mam-layer"), Order::Modal);
    let mut ui = Ui::new(ctx, layer, Id::new("mam-ui"), screen);
    ui.spacing = 0.0;

    let mut close = false;
    if interactive {
        let scrim = ui.interact(ui.make_id("mam-scrim"), screen, Sense::Click);
        close = scrim.clicked() && !app.manual_add_busy;
    }
    ui.painter().fill(screen, 0.0, Color::rgba(0.0, 0.0, 0.0, 0.70 * pop));

    let card_w = 404.0;
    let card_h = 244.0;
    let card_r = {
        let base = Rect::from_center_size(
            screen.center() + vec2(0.0, (1.0 - pop) * 14.0),
            vec2(card_w, card_h),
        );
        Rect::from_center_size(base.center(), base.size() * (0.94 + 0.06 * pop))
    };
    let _ = ui.glass(Id::new("mam-glass"), card_r, Corner::Radius(13.0), theme::PANEL, true);
    if interactive {
        let _ = ui.interact(ui.make_id("mam-block"), card_r, Sense::Hover);
    }

    let title_l = ui.layout_text("Manual Add Game", &TextStyle::new(14.0).weight(Weight::Bold));
    let sub_l = ui.layout_text(
        "Select .zip, .lua, and .manifest files together.",
        &TextStyle::new(11.5).wrap(card_w - 40.0),
    );
    let drop_r = rect(card_r.min.x + 18.0, card_r.min.y + 82.0, card_w - 36.0, 96.0);
    let logo_img = widgets::brand_logo_id(ui.ctx);
    {
        let mut p = ui.painter();
        p.opacity = pop;
        p.gradient(
            card_r,
            Corner::Radius(13.0),
            Color::rgba(0.055, 0.055, 0.064, 0.94),
            Color::rgba(0.022, 0.022, 0.028, 0.97),
            vec2(0.0, 1.0),
        );
        p.fill(
            rect(card_r.min.x + 16.0, card_r.min.y + 1.2, (card_r.width() - 32.0).max(0.0), 1.0),
            Corner::Radius(0.5),
            Color::white(0.14),
        );
        p.stroke(card_r.shrink(0.5), Corner::Radius(13.0), 1.0, Color::white(0.15));

        let logo_r = rect(card_r.min.x + 20.0, card_r.min.y + 15.0, 22.0, 22.0);
        widgets::paint_logo(&mut p, logo_r, logo_img);
        p.text(vec2(logo_r.max.x + 10.0, logo_r.center().y - title_l.size.y * 0.5), &title_l, theme::TEXT_WHITE);
        p.fill(rect(card_r.min.x + 20.0, card_r.min.y + 50.0, card_w - 40.0, 1.0), 0.0, theme::HAIRLINE);
        p.text(vec2(card_r.min.x + 20.0, card_r.min.y + 60.0), &sub_l, theme::TEXT_DIM);

        p.fill(drop_r, Corner::Radius(10.0), Color::rgba(0.03, 0.03, 0.036, 0.85));
        p.stroke(drop_r.shrink(0.5), Corner::Radius(10.0), 1.0, Color::white(0.11));
    }

    let list_r = rect(drop_r.min.x + 10.0, drop_r.min.y + 8.0, drop_r.width() - 20.0, drop_r.height() - 16.0);
    ui.in_rect("mam-files-box", list_r, |ui| {
        if app.manual_add_files.is_empty() {
            let msg = match &app.manual_add_result {
                Some(Ok(ok)) => ok.as_str(),
                Some(Err(err)) => err.as_str(),
                None => "Click Select Files below to choose\n.zip, .lua, or .manifest files.",
            };
            let color = match &app.manual_add_result {
                Some(Ok(_)) => theme::SALE_BRIGHT,
                Some(Err(_)) => theme::DANGER_BRIGHT,
                None => theme::TEXT_DIM,
            };
            let l = ui.layout_text(msg, &TextStyle::new(12.0).wrap(list_r.width() - 8.0));
            let r = ui.allocate(vec2(list_r.width(), l.size.y));
            let mut p = ui.painter();
            p.opacity = pop;
            p.text(vec2(list_r.center().x - l.size.x * 0.5, list_r.center().y - l.size.y * 0.5), &l, color);
            let _ = r;
        } else {
            ScrollArea::new()
                .id("mam-files-scroll")
                .insets(0.0, 2.0)
                .bar_inset(0.0)
                .show(ui, |ui| {
                    ui.spacing = 4.0;
                    for (idx, path) in app.manual_add_files.iter().enumerate() {
                        let row_w = ui.available_width();
                        let rr = ui.allocate(vec2(row_w, 24.0));
                        let ext = path
                            .extension()
                            .and_then(|e| e.to_str())
                            .unwrap_or("file")
                            .to_ascii_uppercase();
                        let name = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("unknown");
                        let bl = ui.layout_text(&ext, &TextStyle::new(9.5).weight(Weight::Bold));
                        let truncated_name = widgets::truncate(
                            ui.ctx,
                            name,
                            11.5,
                            Weight::Medium,
                            (row_w - 86.0).max(40.0),
                        );
                        let nl = ui.layout_text(
                            &truncated_name,
                            &TextStyle::new(11.5).weight(Weight::Medium),
                        );
                        let mut p = ui.painter();
                        p.opacity = pop;
                        p.fill(rr, Corner::Radius(6.0), Color::white(0.04));
                        let bw = widgets::paint_pill(
                            &mut p,
                            rr.min.x + 6.0,
                            rr.center().y - 8.5,
                            17.0,
                            &bl,
                            6.0,
                            Corner::Radius(4.0),
                            Color::white(0.08),
                            Color::white(0.14),
                            theme::TEXT_WHITE,
                        );
                        p.text(
                            vec2(rr.min.x + 12.0 + bw, rr.center().y - nl.size.y * 0.5),
                            &nl,
                            theme::TEXT_SOFT,
                        );
                        let _ = idx;
                    }
                });
        }
    });

    if interactive {
        let xr = rect(card_r.max.x - 18.0 - 24.0, card_r.min.y + 14.0, 24.0, 24.0);
        if widgets::glass_button(&mut ui, "mam-x", xr, "", Some(Icon::Close), BtnVariant::UtilIcon, 6.0, !app.manual_add_busy).clicked() {
            close = true;
        }

        let sel_r = rect(card_r.min.x + 20.0, card_r.max.y - 16.0 - 34.0, 110.0, 34.0);
        if widgets::glass_button(&mut ui, "mam-select", sel_r, "Select Files", Some(Icon::Plus), BtnVariant::Ghost, 8.0, !app.manual_add_busy).clicked() {
            let picked = crate::steam_local::pick_manual_add_files();
            if !picked.is_empty() {
                app.push_manual_add_files(picked);
                app.manual_add_result = None;
            }
        }

        if !app.manual_add_files.is_empty() && !app.manual_add_busy {
            let clr_r = rect(sel_r.max.x + 8.0, sel_r.min.y, 70.0, 34.0);
            if widgets::glass_button(&mut ui, "mam-clear", clr_r, "Clear", None, BtnVariant::Ghost, 8.0, true).clicked() {
                app.manual_add_files.clear();
                app.manual_add_result = None;
            }
        }

        let add_r = rect(card_r.max.x - 20.0 - 112.0, sel_r.min.y, 112.0, 34.0);
        let add_lbl = if app.manual_add_busy { "Adding…" } else { "Add Games" };
        if widgets::glass_button(
            &mut ui,
            "mam-add",
            add_r,
            add_lbl,
            Some(Icon::Check),
            BtnVariant::Primary,
            8.0,
            !app.manual_add_busy && !app.manual_add_files.is_empty(),
        )
        .clicked()
        {
            app.start_manual_add();
        }
    }

    if close {
        app.manual_add_open = false;
    }
}

pub fn api_key_modal(app: &mut SteamBro, ctx: &mut Context) {
    let pop = ctx.animate_bool(Id::new("akm-pop"), app.api_key_open, Tuning::SMOOTH);
    if !app.api_key_open && pop <= 0.005 {
        return;
    }
    let interactive = app.api_key_open;
    let screen = ctx.screen;
    let layer = ctx.layer(Id::new("apikey-modal-layer"), Order::Modal);
    let mut ui = Ui::new(ctx, layer, Id::new("apikey-modal-ui"), screen);
    ui.spacing = 0.0;

    let mut close = false;
    if interactive {
        let scrim = ui.interact(ui.make_id("akm-scrim"), screen, Sense::Click);
        close = scrim.clicked();
    }
    ui.painter().fill(screen, 0.0, Color::rgba(0.0, 0.0, 0.0, 0.70 * pop));

    let card_r = {
        let base = Rect::from_center_size(
            screen.center() + vec2(0.0, (1.0 - pop) * 14.0),
            vec2(448.0, 268.0),
        );
        Rect::from_center_size(base.center(), base.size() * (0.94 + 0.06 * pop))
    };
    let _ = ui.glass(Id::new("akm-glass"), card_r, Corner::Radius(13.0), theme::PANEL, true);
    if interactive {
        let _ = ui.interact(ui.make_id("akm-block"), card_r, Sense::Hover);
    }

    let title_l = ui.layout_text("Add API Key", &TextStyle::new(14.0).weight(Weight::Bold));
    let msg_style = TextStyle::new(12.0).wrap(card_r.width() - 64.0);
    let msg_l = ui.layout_text(
        "Paste the API key Vesper gave you. It unlocks downloading tickets for games that need to run on real online servers.",
        &msg_style,
    );

    let logo_img = widgets::brand_logo_id(ui.ctx);
    {
        let mut p = ui.painter();
        p.opacity = pop;
        p.gradient(
            card_r,
            Corner::Radius(13.0),
            Color::rgba(0.055, 0.055, 0.064, 0.94),
            Color::rgba(0.022, 0.022, 0.028, 0.97),
            vec2(0.0, 1.0),
        );
        p.fill(
            rect(card_r.min.x + 16.0, card_r.min.y + 1.2, (card_r.width() - 32.0).max(0.0), 1.0),
            Corner::Radius(0.5),
            Color::white(0.14),
        );
        p.stroke(card_r.shrink(0.5), Corner::Radius(13.0), 1.0, Color::white(0.15));

        let logo_r = rect(card_r.min.x + 20.0, card_r.min.y + 15.0, 22.0, 22.0);
        widgets::paint_logo(&mut p, logo_r, logo_img);
        p.text(vec2(logo_r.max.x + 10.0, logo_r.center().y - title_l.size.y * 0.5), &title_l, theme::TEXT_WHITE);

        p.fill(rect(card_r.min.x + 20.0, card_r.min.y + 50.0, card_r.width() - 40.0, 1.0), 0.0, theme::HAIRLINE);
        p.text(vec2(card_r.min.x + 20.0, card_r.min.y + 62.0), &msg_l, theme::TEXT_DIM);
    }

    if interactive {
        let input_r = rect(card_r.min.x + 20.0, card_r.min.y + 118.0, card_r.width() - 40.0, 34.0);
        let _ = ui.in_rect("akm-input-edit", input_r, |ui| {
            ui.add(
                TextEdit::new(&mut app.api_key_input)
                    .hint("vsp_user_...")
                    .width(input_r.width()),
            )
        });

        let xr = rect(card_r.max.x - 18.0 - 24.0, card_r.min.y + 14.0, 24.0, 24.0);
        if widgets::glass_button(&mut ui, "akm-x", xr, "", Some(Icon::Close), BtnVariant::UtilIcon, 6.0, true).clicked() {
            close = true;
        }

        let buy_l = ui.layout_text("Buy an API key: discord.gg/C57QEdfTUM", &TextStyle::new(11.5).weight(Weight::Medium));
        let buy_r = rect(card_r.min.x + 20.0, card_r.min.y + 168.0, buy_l.size.x + 8.0, buy_l.size.y + 6.0);
        let buy_resp = ui.interact(ui.make_id("akm-buy-link"), buy_r, Sense::Click);
        if buy_resp.hovered {
            ui.ctx.cursor = Cursor::Pointer;
        }
        if buy_resp.clicked() {
            app.open_buy_key_link(ui.ctx);
        }
        let bhov = ui.ctx.animate(Id::new("akm-buy-h"), if buy_resp.hovered { 1.0 } else { 0.0 }, widgets::snappy());
        ui.painter().text(
            vec2(buy_r.min.x, buy_r.min.y + 3.0),
            &buy_l,
            theme::TEXT_SOFT.lerp(Color::WHITE, bhov),
        );

        let save_r = rect(card_r.max.x - 20.0 - 82.0, card_r.max.y - 16.0 - 34.0, 82.0, 34.0);
        let cancel_r = rect(save_r.min.x - 8.0 - 82.0, save_r.min.y, 82.0, 34.0);
        if widgets::glass_button(&mut ui, "akm-cancel", cancel_r, "Cancel", None, BtnVariant::Ghost, 8.0, true).clicked() {
            close = true;
        }
        if widgets::glass_button(&mut ui, "akm-save", save_r, "Save", Some(Icon::Check), BtnVariant::Primary, 8.0, true).clicked() {
            app.save_api_key(ui.ctx);
            return;
        }
        if app.state.api_key.is_some() {
            let rm_r = rect(card_r.min.x + 20.0, cancel_r.min.y, 110.0, 34.0);
            if widgets::glass_button(&mut ui, "akm-remove", rm_r, "Remove Key", Some(Icon::Trash), BtnVariant::DangerGhost, 8.0, true).clicked() {
                app.remove_api_key(ui.ctx);
                return;
            }
        }
    }

    if close {
        app.api_key_open = false;
    }
}