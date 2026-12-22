//! Home Spotlight Showcase + Infinite Discover Games grid + Search Results,
//! matching `large_mode.py` exactly with dark liquid-glass surfaces.

use rust_glass::context::Cursor;
use rust_glass::paint::Feather;
use rust_glass::prelude::*;

use crate::app::{CAPSULE_W, HERO_W, SteamBro};
use crate::steam::{DiscoverItem, SpotlightItem};
use crate::theme;
use crate::ui::widgets::{self, BtnVariant};

pub fn home_or_search(app: &mut SteamBro, ui: &mut Ui) {
    ui.spacing = 0.0;
    let is_search = app.is_search_mode;
    ScrollArea::new()
        .id("browse-scroll")
        .insets(18.0, 28.0)
        .show(ui, |ui| {
            ui.spacing = 0.0;
            if is_search {
                render_search(app, ui);
            } else {
                render_home(app, ui);
            }
        });
}

fn render_home(app: &mut SteamBro, ui: &mut Ui) {
    let w = ui.available_width();

    // ---- 1. Featured 2-Column Showcase (Spotlight Hero + Right Up-Next Rail)
    spotlight_section(app, ui, w);
    ui.space(22.0);

    // ---- 2. Discover Games header row
    let hdr_r = ui.allocate(vec2(w, 46.0));
    let count = app.feed_items.len();
    let sub_txt = if count == 0 {
        "Random popular games from Steam — scroll down to load more".to_string()
    } else {
        format!("{count} random popular Steam games — scroll down to load more")
    };
    let title_l = ui.layout_text("Discover Games", &TextStyle::new(21.0).weight(Weight::Bold));
    let sub_l = ui.layout_text(&sub_txt, &TextStyle::new(12.0).weight(Weight::Medium));
    {
        let mut p = ui.painter();
        p.text(vec2(hdr_r.min.x, hdr_r.min.y), &title_l, theme::TEXT);
        p.text(vec2(hdr_r.min.x, hdr_r.min.y + 27.0), &sub_l, theme::TEXT_DIM);
    }
    let shuf_r = rect(hdr_r.max.x - 138.0, hdr_r.center().y - 17.0, 138.0, 34.0);
    if widgets::glass_button(
        ui,
        "shuffle-games",
        shuf_r,
        "Shuffle Games",
        Some(Icon::Sliders),
        BtnVariant::Ghost,
        9.0,
        true,
    )
    .clicked()
    {
        app.reshuffle_discovery();
    }
    ui.space(14.0);

    // ---- 3. Discover Game Grid (4 cols >= 1320px else 3 cols)
    let items = app.feed_items.clone();
    if !items.is_empty() {
        let cols = if w >= 1260.0 { 4 } else { 3 };
        let gap = 14.0;
        let old = ui.spacing;
        ui.spacing = gap;
        for chunk in items.chunks(cols) {
            ui.grid(cols, gap, |ui, col| {
                if let Some(item) = chunk.get(col) {
                    store_game_card(app, ui, item);
                }
            });
        }
        ui.spacing = old;
    }

    ui.space(12.0);

    let footer_r = ui.allocate(vec2(w, 40.0));
    let footer_txt = if app.feed_loading {
        "Loading more random Steam games…"
    } else if let Some(err) = &app.feed_err {
        err.as_str()
    } else {
        "Scroll down to load more Steam games"
    };
    let footer_trunc = widgets::truncate(ui.ctx, footer_txt, 12.0, Weight::Semibold, w - 36.0);
    let footer_l = ui.layout_text(&footer_trunc, &TextStyle::new(12.0).weight(Weight::Semibold));
    let _ = ui.glass(Id::new("feed-footer-glass"), footer_r, Corner::Radius(9.0), theme::CONTROL, false);
    {
        let mut p = ui.painter();
        p.fill(
            footer_r,
            Corner::Radius(9.0),
            Color::rgba(12.0 / 255.0, 16.0 / 255.0, 26.0 / 255.0, 0.58),
        );
        p.stroke(footer_r.shrink(0.5), Corner::Radius(9.0), 1.0, Color::rgba(1.0, 1.0, 1.0, 0.09));
        p.text(
            vec2(
                footer_r.center().x - footer_l.size.x * 0.5,
                footer_r.center().y - footer_l.size.y * 0.5,
            ),
            &footer_l,
            theme::TEXT_DIM,
        );
    }

    // Trigger load more when the footer is visible in the viewport (or clicked)
    let fresp = ui.interact(ui.make_id("feed-footer-click"), footer_r, Sense::Click);
    let visible = footer_r.min.y < ui.ctx.screen.max.y + 380.0;
    if (visible && !app.feed_loading && app.feed_err.is_none() && !app.feed_items.is_empty())
        || fresp.clicked()
    {
        app.load_next_discover_batch();
    }
}

fn render_search(app: &mut SteamBro, ui: &mut Ui) {
    let w = ui.available_width();
    let term = app.search_term.clone();
    let hdr_r = ui.allocate(vec2(w, 48.0));
    let title_str = format!("Search: \"{term}\"");
    let sub_str = if app.search_loading {
        "Searching Steam Store…".to_string()
    } else if let Some(err) = &app.search_err {
        format!("Steam Store search error: {err}")
    } else if app.search_items.is_empty() {
        "No games found on Steam Store.".to_string()
    } else {
        format!(
            "{} result(s) found — click any game to open Store details & Add Lua",
            app.search_items.len()
        )
    };
    let tl = ui.layout_text(&title_str, &TextStyle::new(21.0).weight(Weight::Bold));
    let sl = ui.layout_text(&sub_str, &TextStyle::new(12.0).weight(Weight::Medium));
    {
        let mut p = ui.painter();
        p.text(vec2(hdr_r.min.x, hdr_r.min.y), &tl, theme::TEXT);
        p.text(vec2(hdr_r.min.x, hdr_r.min.y + 28.0), &sl, theme::TEXT_DIM);
    }
    ui.space(16.0);

    if app.search_loading {
        let box_r = ui.allocate(vec2(w, 160.0));
        let _ = ui.glass(Id::new("search-load-g"), box_r, Corner::Radius(13.0), theme::CARD_GLASS, false);
        ui.painter().stroke(box_r.shrink(0.5), Corner::Radius(13.0), 1.0, theme::HAIRLINE);
        let row = Rect::from_center_size(box_r.center(), vec2(280.0, 36.0));
        ui.in_rect("search-spin", row, |ui| {
            ui.spacing = 10.0;
            ui.horizontal_centered(|ui| {
                ui.add(Spinner::new().size(20.0));
                ui.styled_text("Searching Steam Store…", TextStyle::new(13.0).weight(Weight::Semibold), theme::TEXT_SOFT);
            });
        });
        return;
    }

    let items = app.search_items.clone();
    if !items.is_empty() {
        let cols = if w >= 1260.0 { 4 } else { 3 };
        let gap = 14.0;
        let old = ui.spacing;
        ui.spacing = gap;
        for chunk in items.chunks(cols) {
            ui.grid(cols, gap, |ui, col| {
                if let Some(item) = chunk.get(col) {
                    store_game_card(app, ui, item);
                }
            });
        }
        ui.spacing = old;
    }
}

// ================================================================ SPOTLIGHT

fn spotlight_section(app: &mut SteamBro, ui: &mut Ui, w: f32) {
    let h = 296.0;
    let rail_w = 296.0_f32.min(w * 0.30);
    let gap = 14.0;
    let hero_w = (w - rail_w - gap).max(360.0);

    let area = ui.allocate(vec2(w, h));
    let hero_r = Rect::from_min_size(area.min, vec2(hero_w, h));
    let rail_r = Rect::from_min_size(vec2(hero_r.max.x + gap, area.min.y), vec2(rail_w, h));

    let items = app.spotlight_items.clone();
    let active_idx = app.spotlight_index.min(items.len().saturating_sub(1));
    let current = items.get(active_idx).cloned();

    // ---- Left Spotlight Hero Canvas (dark liquid-glass frame)
    let _ = ui.glass(Id::new("spot-hero-glass"), hero_r, Corner::Radius(14.0), theme::CARD_GLASS, true);
    if let Some(it) = &current {
        let bg_img = app.want_image(&it.hero_image, Some(&it.image), HERO_W);
        let has_lua = app.has_game(it.appid);

        {
            let mut p = ui.painter();
            let mask = p.add_mask(hero_r, 14.0, false, Feather::default());
            p.with_mask(mask, |p| {
                p.fill(hero_r, 0.0, Color::hex(0x0A0D15));
                widgets::paint_art(p, hero_r, Corner::Radius(0.0), bg_img, it.appid);

                p.gradient(
                    Rect::from_min_size(hero_r.min, vec2(hero_r.width() * 0.90, hero_r.height())),
                    0.0,
                    Color::rgba(9.0 / 255.0, 11.0 / 255.0, 18.0 / 255.0, 0.97),
                    Color::rgba(9.0 / 255.0, 11.0 / 255.0, 18.0 / 255.0, 0.20),
                    vec2(1.0, 0.0),
                );
                p.gradient(
                    Rect::from_min_size(
                        vec2(hero_r.min.x, hero_r.max.y - hero_r.height() * 0.45),
                        vec2(hero_r.width(), hero_r.height() * 0.45),
                    ),
                    0.0,
                    Color::rgba(8.0 / 255.0, 10.0 / 255.0, 16.0 / 255.0, 0.0),
                    Color::rgba(8.0 / 255.0, 10.0 / 255.0, 16.0 / 255.0, 0.84),
                    vec2(0.0, 1.0),
                );
                p.fill(
                    rect(hero_r.min.x + 16.0, hero_r.min.y + 1.5, hero_r.width() - 32.0, 1.0),
                    Corner::Radius(0.5),
                    Color::white(0.12),
                );
            });
            p.stroke(hero_r.shrink(0.5), Corner::Radius(14.0), 1.0, Color::rgba(1.0, 1.0, 1.0, 0.13));
        }

        // Top tags
        let mut bx = hero_r.min.x + 26.0;
        let by = hero_r.min.y + 20.0;
        let feat_l = ui.layout_text("●  FEATURED", &TextStyle::new(9.5).weight(Weight::Bold));
        bx += widgets::paint_pill(
            &mut ui.painter(),
            bx,
            by,
            22.0,
            &feat_l,
            10.0,
            Corner::Capsule,
            Color::rgba(15.0 / 255.0, 23.0 / 255.0, 42.0 / 255.0, 0.72),
            Color::rgba(1.0, 1.0, 1.0, 0.12),
            theme::ACCENT_BRIGHT,
        ) + 6.0;

        if it.discount > 0 {
            let dl = ui.layout_text(&format!("-{}% OFF", it.discount), &TextStyle::new(10.0).weight(Weight::Bold));
            bx += widgets::paint_pill(
                &mut ui.painter(),
                bx,
                by,
                22.0,
                &dl,
                10.0,
                Corner::Capsule,
                theme::SALE.alpha(0.22),
                Color::TRANSPARENT,
                theme::SALE_BRIGHT,
            ) + 6.0;
        }
        if has_lua {
            let ll = ui.layout_text("● ADDED", &TextStyle::new(9.5).weight(Weight::Bold));
            let _ = widgets::paint_pill(
                &mut ui.painter(),
                bx,
                by,
                22.0,
                &ll,
                10.0,
                Corner::Capsule,
                theme::SALE.alpha(0.15),
                theme::SALE_BRIGHT.alpha(0.32),
                theme::SALE_SOFT,
            );
        }

        // Top-right enlarge button
        let enl_r = rect(hero_r.max.x - 20.0 - 28.0, by - 2.0, 28.0, 28.0);
        if widgets::enlarge_button(ui, ("spot-enl", it.appid), enl_r, "Enlarge showcase image").clicked() {
            app.open_spotlight_lightbox();
        }

        // Bottom info block
        let text_w = (hero_r.width() * 0.64).clamp(280.0, 580.0);
        let desc_style = TextStyle::new(12.2).wrap(text_w);
        let desc_clamped = widgets::clamp_lines(ui, &it.short_description, &desc_style, 2);
        let desc_l = ui.layout_text(&desc_clamped, &desc_style);
        let title_fit = widgets::truncate(ui.ctx, &it.name, 28.0, Weight::Bold, text_w);
        let title_l = ui.layout_text(&title_fit, &TextStyle::new(28.0).weight(Weight::Bold));

        let btn_y = hero_r.max.y - 22.0 - 36.0;
        let desc_y = btn_y - 12.0 - desc_l.size.y;
        let meta_y = desc_y - 8.0 - 20.0;
        let title_y = meta_y - 8.0 - title_l.size.y;

        let cx = hero_r.min.x + 26.0;
        ui.painter().text(vec2(cx, title_y), &title_l, theme::TEXT);

        // Genre chips + Metacritic + #appid
        let mut mx = cx;
        for g in it.genres.iter().take(3) {
            let gl = ui.layout_text(g, &TextStyle::new(10.0).weight(Weight::Semibold));
            mx += widgets::paint_pill(
                &mut ui.painter(),
                mx,
                meta_y,
                20.0,
                &gl,
                8.0,
                Corner::Radius(5.0),
                Color::white(0.08),
                Color::TRANSPARENT,
                Color::hex(0xE2E8F0),
            ) + 6.0;
        }
        if let Some(mc) = it.metacritic {
            let ml = ui.layout_text(&format!("Metacritic {mc}"), &TextStyle::new(10.0).weight(Weight::Bold));
            mx += widgets::paint_pill(
                &mut ui.painter(),
                mx,
                meta_y,
                20.0,
                &ml,
                8.0,
                Corner::Radius(5.0),
                theme::SALE.alpha(0.16),
                Color::TRANSPARENT,
                theme::SALE_SOFT,
            ) + 6.0;
        }
        let id_l = ui.layout_text(&format!("#{}", it.appid), &TextStyle::new(10.5).weight(Weight::Semibold));
        ui.painter().text(vec2(mx + 2.0, meta_y + 10.0 - id_l.size.y * 0.5), &id_l, theme::TEXT_FAINT);

        ui.painter().text(vec2(cx, desc_y), &desc_l, theme::TEXT_SOFT);

        // Primary CTA button + price label
        let view_r = rect(cx, btn_y, 146.0, 36.0);
        if widgets::glass_button(
            ui,
            ("spot-view", it.appid),
            view_r,
            "View Store Page",
            None,
            BtnVariant::Primary,
            9.0,
            true,
        )
        .clicked()
        {
            app.open_detail(it.appid, &it.name);
        }
        let price_l = ui.layout_text(&it.price, &TextStyle::new(14.5).weight(Weight::Bold));
        ui.painter().text(
            vec2(view_r.max.x + 16.0, view_r.center().y - price_l.size.y * 0.5),
            &price_l,
            Color::hex(0xE2E8F0),
        );
    } else {
        // Loading state inside Spotlight Hero
        let mut p = ui.painter();
        p.fill(hero_r, Corner::Radius(14.0), Color::rgba(10.0 / 255.0, 13.0 / 255.0, 21.0 / 255.0, 0.85));
        p.stroke(hero_r.shrink(0.5), Corner::Radius(14.0), 1.0, Color::rgba(1.0, 1.0, 1.0, 0.11));
        let row = Rect::from_center_size(hero_r.center(), vec2(260.0, 36.0));
        ui.in_rect("spot-spin", row, |ui| {
            ui.spacing = 10.0;
            ui.horizontal_centered(|ui| {
                ui.add(Spinner::new().size(20.0));
                ui.styled_text("Loading Featured Games…", TextStyle::new(13.5).weight(Weight::Semibold), theme::TEXT_SOFT);
            });
        });
    }

    let _ = ui.glass(Id::new("spot-rail-glass"), rail_r, Corner::Radius(13.0), theme::CARD_GLASS, true);
    let rh = ui.layout_text("SPOTLIGHT GAMES", &TextStyle::new(10.0).weight(Weight::Bold));
    {
        let mut p = ui.painter();
        p.fill(
            rail_r,
            Corner::Radius(13.0),
            Color::rgba(12.0 / 255.0, 16.0 / 255.0, 26.0 / 255.0, 0.58),
        );
        p.stroke(rail_r.shrink(0.5), Corner::Radius(13.0), 1.0, Color::rgba(1.0, 1.0, 1.0, 0.10));
        p.text(vec2(rail_r.min.x + 14.0, rail_r.min.y + 11.0), &rh, theme::TEXT_FAINT);
    }

    let mut ry = rail_r.min.y + 30.0;
    for (idx, it) in items.iter().take(5).enumerate() {
        let rr = rect(rail_r.min.x + 10.0, ry, rail_r.width() - 20.0, 48.0);
        if rail_row(app, ui, idx, it, rr, idx == active_idx) {
            app.spotlight_index = idx;
        }
        ry += 52.0;
    }
}

fn rail_row(
    app: &mut SteamBro,
    ui: &mut Ui,
    idx: usize,
    item: &SpotlightItem,
    r: Rect,
    active: bool,
) -> bool {
    let id = ui.make_id(("rail-row", idx, item.appid));
    let resp = ui.interact(id, r, Sense::Click);
    if resp.hovered {
        ui.ctx.cursor = Cursor::Pointer;
    }
    let hov = ui.ctx.animate(id.with("h"), if resp.hovered { 1.0 } else { 0.0 }, Tuning::SMOOTH);
    let thumb = app.want_image(&item.image, None, CAPSULE_W);
    let thumb_r = rect(r.min.x + 8.0, r.center().y - 18.0, 74.0, 36.0);
    let text_x = thumb_r.max.x + 10.0;
    let text_w = (r.max.x - 10.0 - text_x).max(40.0);
    let name_fit = widgets::truncate(ui.ctx, &item.name, 12.0, Weight::Semibold, text_w);
    let name_l = ui.layout_text(&name_fit, &TextStyle::new(12.0).weight(Weight::Semibold));
    let sub_str = if item.discount > 0 {
        format!("-{}%  •  {}", item.discount, item.price)
    } else {
        item.price.clone()
    };
    let sub_l = ui.layout_text(&sub_str, &TextStyle::new(10.0).weight(Weight::Medium));

    {
        let mut p = ui.painter();
        let (bg, border) = if active {
            (
                Color::rgba(56.0 / 255.0, 189.0 / 255.0, 248.0 / 255.0, 0.14),
                Color::rgba(56.0 / 255.0, 189.0 / 255.0, 248.0 / 255.0, 0.58),
            )
        } else if hov > 0.01 {
            (
                Color::rgba(13.0 / 255.0, 17.0 / 255.0, 28.0 / 255.0, 0.65).lerp(Color::white(0.08), hov),
                Color::white(0.08 + 0.10 * hov),
            )
        } else {
            (
                Color::rgba(13.0 / 255.0, 17.0 / 255.0, 28.0 / 255.0, 0.56),
                Color::rgba(1.0, 1.0, 1.0, 0.07),
            )
        };
        p.fill(r, Corner::Radius(9.0), bg);
        p.stroke(r.shrink(0.5), Corner::Radius(9.0), 1.0, border);
        widgets::paint_art(&mut p, thumb_r, Corner::Radius(6.0), thumb, item.appid);
        p.stroke(thumb_r.shrink(0.5), Corner::Radius(6.0), 1.0, Color::white(0.10));
        p.text(vec2(text_x, r.min.y + 8.0), &name_l, Color::hex(0xF1F5F9));
        p.text(
            vec2(text_x, r.min.y + 26.0),
            &sub_l,
            if item.discount > 0 { theme::SALE_SOFT } else { theme::TEXT_DIM },
        );
    }
    resp.clicked()
}

// ================================================================ STORE GAME CARD

fn store_game_card(app: &mut SteamBro, ui: &mut Ui, item: &DiscoverItem) {
    let w = ui.available_width();
    let card_h = 230.0;
    let art_h = 154.0;
    let has_lua = app.has_game(item.appid);
    let img = app.want_image(&item.image, Some(&item.fallback_image), CAPSULE_W);

    let resp = ui.allocate_response(vec2(w, card_h), Sense::Click);
    if resp.hovered {
        ui.ctx.cursor = Cursor::Pointer;
    }
    let hov = ui.ctx.animate(
        resp.id.with("h"),
        if resp.hovered { 1.0 } else { 0.0 },
        Tuning::SMOOTH,
    );
    let r = resp.rect;

    let name_fit = widgets::truncate(ui.ctx, &item.name, 13.0, Weight::Bold, w - 28.0);
    let name_l = ui.layout_text(&name_fit, &TextStyle::new(13.0).weight(Weight::Bold));
    let id_l = ui.layout_text(&format!("#{}", item.appid), &TextStyle::new(10.0).weight(Weight::Semibold));
    let price_l = ui.layout_text(&item.price, &TextStyle::new(12.0).weight(Weight::Bold));

    let lua_l = has_lua.then(|| ui.layout_text("ADDED", &TextStyle::new(9.0).weight(Weight::Bold)));
    let disc_l = (item.discount > 0)
        .then(|| ui.layout_text(&format!("-{}%", item.discount), &TextStyle::new(10.0).weight(Weight::Bold)));

    let _ = ui.glass(resp.id.with("g"), r, Corner::Radius(12.0), theme::CARD_GLASS, false);

    {
        let mut p = ui.painter();
        let top_c = Color::rgba(14.0 / 255.0, 18.0 / 255.0, 29.0 / 255.0, 0.72)
            .lerp(Color::rgba(20.0 / 255.0, 26.0 / 255.0, 42.0 / 255.0, 0.84), hov);
        let bot_c = Color::rgba(10.0 / 255.0, 13.0 / 255.0, 21.0 / 255.0, 0.82)
            .lerp(Color::rgba(12.0 / 255.0, 16.0 / 255.0, 26.0 / 255.0, 0.90), hov);
        let border = Color::rgba(1.0, 1.0, 1.0, 0.10)
            .lerp(Color::rgba(56.0 / 255.0, 189.0 / 255.0, 248.0 / 255.0, 0.62), hov);

        p.gradient(r, Corner::Radius(12.0), top_c, bot_c, vec2(0.0, 1.0));

        let art_r = Rect::from_min_size(r.min, vec2(w, art_h));
        let mask = p.add_mask(
            Rect::from_min_size(r.min, vec2(w, card_h)),
            Corner::Radius(12.0),
            false,
            Feather::default(),
        );
        p.with_mask(mask, |p| {
            widgets::paint_art(p, art_r, Corner::Radius(0.0), img, item.appid);
            p.gradient(
                Rect::from_min_size(vec2(art_r.min.x, art_r.min.y + art_h * 0.52), vec2(w, art_h * 0.48)),
                0.0,
                Color::rgba(12.0 / 255.0, 15.0 / 255.0, 24.0 / 255.0, 0.0),
                Color::rgba(14.0 / 255.0, 18.0 / 255.0, 29.0 / 255.0, 0.92 - 0.07 * hov),
                vec2(0.0, 1.0),
            );
        });

        if let Some(ll) = &lua_l {
            let _ = widgets::paint_pill(
                &mut p,
                r.min.x + 10.0,
                r.min.y + 8.0,
                18.0,
                ll,
                7.0,
                Corner::Radius(5.0),
                theme::SALE.alpha(0.28),
                theme::SALE_BRIGHT.alpha(0.58),
                theme::SALE_SOFT,
            );
        }
        if let Some(dl) = &disc_l {
            let dw = dl.size.x + 14.0;
            let _ = widgets::paint_pill(
                &mut p,
                r.max.x - 10.0 - dw,
                r.min.y + 8.0,
                19.0,
                dl,
                7.0,
                Corner::Radius(5.0),
                theme::SALE.alpha(0.30),
                theme::SALE_BRIGHT.alpha(0.55),
                theme::SALE_SOFT,
            );
        }

        p.fill(
            rect(r.min.x + 14.0, r.min.y + 1.2, (w - 28.0).max(0.0), 1.0),
            Corner::Radius(0.5),
            Color::white(0.09 + 0.08 * hov),
        );
        p.stroke(r.shrink(0.5), Corner::Radius(12.0), 1.0, border);

        p.text(vec2(r.min.x + 14.0, r.min.y + art_h + 10.0), &name_l, theme::TEXT_WHITE);
        let _ = widgets::paint_pill(
            &mut p,
            r.min.x + 14.0,
            r.max.y - 31.0,
            19.0,
            &id_l,
            6.0,
            Corner::Radius(4.0),
            Color::white(0.05),
            Color::white(0.08),
            theme::TEXT_DIM,
        );
        p.text(
            vec2(r.max.x - 14.0 - price_l.size.x, r.max.y - 21.5 - price_l.size.y * 0.5),
            &price_l,
            Color::hex(0xE2E8F0),
        );
    }

    if resp.clicked() {
        app.open_detail(item.appid, &item.name);
    }
}
