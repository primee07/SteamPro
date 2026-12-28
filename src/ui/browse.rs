use rust_glass::context::Cursor;
use rust_glass::paint::Feather;
use rust_glass::prelude::*;

use crate::app::{CAPSULE_W, HERO_W, SteamBro};
use crate::steam::{DiscoverItem, SpotlightItem};
use crate::theme;
use crate::ui::widgets::{self, BtnVariant};

const SPOTLIGHT_ROTATE_SECS: f32 = 10.0;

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

    spotlight_section(app, ui, w);
    ui.space(26.0);

    let hdr_in = widgets::stagger_appear(ui, Id::new("discover-hdr-in"), 1);
    let hdr_r = ui.allocate(vec2(w, 48.0)).translate(vec2(0.0, (1.0 - hdr_in) * 8.0));
    let count = app.feed_items.len();
    let sub_txt = if count == 0 {
        "Random popular games from Steam — scroll down to load more"
    } else {
        "Curated popular Steam games — scroll down to load more"
    };
    let title_l = ui.layout_text("Discover Games", &TextStyle::new(21.0).weight(Weight::Bold));
    let count_l = (count > 0)
        .then(|| ui.layout_text(&format!("{count} loaded"), &TextStyle::new(10.0).weight(Weight::Bold)));
    let sub_l = ui.layout_text(sub_txt, &TextStyle::new(12.0).weight(Weight::Medium));
    {
        let mut p = ui.painter();
        p.opacity = hdr_in;
        p.text(vec2(hdr_r.min.x, hdr_r.min.y), &title_l, theme::TEXT_WHITE);
        if let Some(cl) = &count_l {
            let _ = widgets::paint_pill(
                &mut p,
                hdr_r.min.x + title_l.size.x + 12.0,
                hdr_r.min.y + 3.0,
                20.0,
                cl,
                8.0,
                Corner::Capsule,
                Color::white(0.08),
                Color::white(0.14),
                theme::TEXT_SOFT,
            );
        }
        p.text(vec2(hdr_r.min.x, hdr_r.min.y + 28.0), &sub_l, theme::TEXT_DIM);
    }
    let shuf_r = rect(hdr_r.max.x - 142.0, hdr_r.center().y - 17.0, 142.0, 34.0);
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

    let items = app.feed_items.clone();
    if !items.is_empty() {
        let cols = if w >= 1260.0 { 4 } else { 3 };
        let gap = 16.0;
        let old = ui.spacing;
        ui.spacing = gap;
        for (row, chunk) in items.chunks(cols).enumerate() {
            ui.grid(cols, gap, |ui, col| {
                if let Some(item) = chunk.get(col) {
                    store_game_card(app, ui, item, row * cols + col);
                }
            });
        }
        ui.spacing = old;
    }

    ui.space(16.0);

    let footer_r = ui.allocate(vec2(w, 42.0));
    let fresp = ui.interact(ui.make_id("feed-footer-click"), footer_r, Sense::Click);
    if fresp.hovered && !app.feed_loading {
        ui.ctx.cursor = Cursor::Pointer;
    }
    let fhov = ui.ctx.animate(
        Id::new("feed-footer-h"),
        if fresp.hovered && !app.feed_loading { 1.0 } else { 0.0 },
        widgets::snappy(),
    );
    let footer_txt = if app.feed_loading {
        "Loading more random Steam games…"
    } else if let Some(err) = &app.feed_err {
        err.as_str()
    } else {
        "Scroll down or click to load more Steam games"
    };
    let footer_trunc = widgets::truncate(ui.ctx, footer_txt, 12.0, Weight::Semibold, w - 56.0);
    let footer_l = ui.layout_text(&footer_trunc, &TextStyle::new(12.0).weight(Weight::Semibold));
    let _ = ui.glass(Id::new("feed-footer-glass"), footer_r, Corner::Radius(10.0), theme::CONTROL, false);
    {
        let mut p = ui.painter();
        p.fill(
            footer_r,
            Corner::Radius(10.0),
            Color::rgba(0.04, 0.04, 0.05, 0.72).lerp(Color::rgba(0.10, 0.10, 0.12, 0.88), fhov),
        );
        p.stroke(
            footer_r.shrink(0.5),
            Corner::Radius(10.0),
            1.0,
            Color::white(0.09 + 0.18 * fhov),
        );
        if !app.feed_loading {
            p.text(
                vec2(
                    footer_r.center().x - footer_l.size.x * 0.5,
                    footer_r.center().y - footer_l.size.y * 0.5,
                ),
                &footer_l,
                theme::TEXT_DIM.lerp(theme::TEXT_WHITE, fhov),
            );
        }
    }
    if app.feed_loading {
        let spin_w = (footer_l.size.x + 32.0).min(w - 24.0);
        let row = Rect::from_center_size(footer_r.center(), vec2(spin_w, 24.0));
        ui.in_rect("feed-footer-spin", row, |ui| {
            ui.spacing = 8.0;
            ui.horizontal_centered(|ui| {
                ui.add(Spinner::new().size(15.0));
                ui.styled_text(&footer_trunc, TextStyle::new(12.0).weight(Weight::Semibold), theme::TEXT_SOFT);
            });
        });
    }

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
        p.text(vec2(hdr_r.min.x, hdr_r.min.y), &tl, theme::TEXT_WHITE);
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
        let gap = 16.0;
        let old = ui.spacing;
        ui.spacing = gap;
        for (row, chunk) in items.chunks(cols).enumerate() {
            ui.grid(cols, gap, |ui, col| {
                if let Some(item) = chunk.get(col) {
                    store_game_card(app, ui, item, row * cols + col);
                }
            });
        }
        ui.spacing = old;
    }
}

fn spotlight_section(app: &mut SteamBro, ui: &mut Ui, w: f32) {
    let h = 308.0;
    let rail_w = 308.0_f32.min(w * 0.30);
    let gap = 16.0;
    let hero_w = (w - rail_w - gap).max(360.0);

    let spot_in = widgets::stagger_appear(ui, Id::new("spot-section-in"), 0);
    let area = ui.allocate(vec2(w, h)).translate(vec2(0.0, (1.0 - spot_in) * 10.0));
    let hero_r = Rect::from_min_size(area.min, vec2(hero_w, h));
    let rail_r = Rect::from_min_size(vec2(hero_r.max.x + gap, area.min.y), vec2(rail_w, h));

    let items = app.spotlight_items.clone();
    let count = items.len().min(5);

    let hero_hov_resp = ui.interact(ui.make_id("spot-hero-hov-area"), hero_r, Sense::Hover);
    let rail_hov_resp = ui.interact(ui.make_id("spot-rail-hov-area"), rail_r, Sense::Hover);
    let paused = hero_hov_resp.hovered || rail_hov_resp.hovered;

    let elapsed_key = Id::new("spot-auto-elapsed");
    let last_idx_key = Id::new("spot-last-idx");
    let prev_idx_key = Id::new("spot-prev-idx");
    let seq_key = Id::new("spot-switch-seq");

    let mut elapsed: f32 = ui.ctx.try_get(elapsed_key).unwrap_or(0.0);
    let mut last_idx: usize = ui.ctx.try_get(last_idx_key).unwrap_or(0);
    let mut prev_idx: usize = ui.ctx.try_get(prev_idx_key).unwrap_or(0);
    let mut seq: u64 = ui.ctx.try_get(seq_key).unwrap_or(0);

    if count > 1 {
        let cur_clamped = app.spotlight_index % count;
        if !paused {
            elapsed += ui.ctx.dt.min(0.05);
            if elapsed >= SPOTLIGHT_ROTATE_SECS {
                elapsed = 0.0;
                app.spotlight_index = (cur_clamped + 1) % count;
            }
            ui.ctx.request_repaint();
        }
    } else {
        elapsed = 0.0;
    }

    let active_idx = if count > 0 { app.spotlight_index % count } else { 0 };
    if count > 0 && active_idx != last_idx {
        prev_idx = last_idx.min(count - 1);
        last_idx = active_idx;
        elapsed = 0.0;
        seq = seq.wrapping_add(1);
        ui.ctx.set(prev_idx_key, prev_idx);
        ui.ctx.set(last_idx_key, last_idx);
        ui.ctx.set(seq_key, seq);
    }
    ui.ctx.set(elapsed_key, elapsed);

    let progress = (elapsed / SPOTLIGHT_ROTATE_SECS).clamp(0.0, 1.0);
    let current = items.get(active_idx).cloned();
    let previous = if count > 1 && prev_idx != active_idx {
        items.get(prev_idx).cloned()
    } else {
        None
    };

    let hero_hov = ui.ctx.animate(
        Id::new("spot-hero-h"),
        if hero_hov_resp.hovered { 1.0 } else { 0.0 },
        widgets::snappy(),
    );

    let _ = ui.glass(Id::new("spot-hero-glass"), hero_r, Corner::Radius(15.0), theme::CARD_GLASS, true);
    if let Some(it) = &current {
        let bg_img = app.want_image(&it.hero_image, Some(&it.image), HERO_W);
        let prev_img = previous
            .as_ref()
            .and_then(|p| app.want_image(&p.hero_image, Some(&p.image), HERO_W));
        let has_lua = app.has_game(it.appid);

        let xfade = widgets::fade_in(ui, Id::new(("spot-xfade", seq)), widgets::silky());
        let ken_burns = 1.01 + 0.06 * progress + 0.02 * hero_hov;
        let pan_x = (progress - 0.5) * -18.0;

        {
            let mut p = ui.painter();
            p.opacity = spot_in;
            let mask = p.add_mask(hero_r, 15.0, false, Feather::default());
            p.with_mask(mask, |p| {
                p.fill(hero_r, 0.0, theme::GRAPHITE_1);
                if let Some(prev_i) = prev_img.filter(|i| i.w > 0 && i.h > 0) {
                    if xfade < 0.995 {
                        let prev_r = Rect::from_center_size(hero_r.center(), hero_r.size() * 1.07);
                        let uv = theme::cover_uv_px(prev_i.w, prev_i.h, prev_r.width(), prev_r.height());
                        p.image(prev_r, 0.0, prev_i.id, uv, Color::white(1.0 - xfade));
                    }
                }
            });
        }

        widgets::paint_art_clipped(
            ui,
            ("spot-art", it.appid),
            hero_r,
            hero_r,
            Corner::Radius(15.0),
            bg_img,
            it.appid,
            ken_burns,
            vec2(pan_x, 0.0),
            xfade * spot_in,
        );

        {
            let mut p = ui.painter();
            p.opacity = spot_in;
            let mask = p.add_mask(hero_r, 15.0, false, Feather::default());
            p.with_mask(mask, |p| {
                p.fill(hero_r, 0.0, Color::rgba(0.02, 0.02, 0.025, 0.42));
                p.gradient(
                    Rect::from_min_size(
                        vec2(hero_r.min.x, hero_r.max.y - hero_r.height() * 0.50),
                        vec2(hero_r.width(), hero_r.height() * 0.50),
                    ),
                    0.0,
                    Color::rgba(0.0, 0.0, 0.0, 0.0),
                    Color::rgba(0.0, 0.0, 0.0, 0.92),
                    vec2(0.0, 1.0),
                );
                p.fill(
                    rect(hero_r.min.x + 18.0, hero_r.min.y + 1.5, hero_r.width() - 36.0, 1.0),
                    Corner::Radius(0.5),
                    Color::white(0.12 + 0.08 * hero_hov),
                );

                if count > 1 {
                    let track_r = rect(hero_r.min.x, hero_r.max.y - 2.5, hero_r.width(), 2.5);
                    p.fill(track_r, 0.0, Color::white(0.08));
                    let prog_w = (hero_r.width() * progress).max(0.0);
                    if prog_w > 1.0 {
                        let fill_r = rect(hero_r.min.x, hero_r.max.y - 2.5, prog_w, 2.5);
                        p.gradient(
                            fill_r,
                            0.0,
                            Color::white(0.45),
                            Color::WHITE,
                            vec2(1.0, 0.0),
                        );
                    }
                }
            });
            p.stroke(
                hero_r.shrink(0.5),
                Corner::Radius(15.0),
                1.0,
                Color::white(0.12 + 0.14 * hero_hov),
            );
        }

        if has_lua {
            widgets::paint_seal(ui, ("spot-seal", it.appid), vec2(hero_r.max.x - 36.0, hero_r.min.y + 62.0), 30.0);
        }

        let mut bx = hero_r.min.x + 26.0;
        let by = hero_r.min.y + 20.0;
        let feat_txt = if paused && count > 1 {
            "●  FEATURED  ·  PAUSED"
        } else {
            "●  FEATURED"
        };
        let feat_l = ui.layout_text(feat_txt, &TextStyle::new(9.5).weight(Weight::Bold));
        bx += widgets::paint_pill(
            &mut ui.painter(),
            bx,
            by,
            22.0,
            &feat_l,
            10.0,
            Corner::Capsule,
            Color::rgba(0.04, 0.04, 0.05, 0.84),
            Color::white(0.18),
            theme::TEXT_WHITE,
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
                theme::SALE.alpha(0.24),
                theme::SALE_BRIGHT.alpha(0.45),
                theme::SALE_BRIGHT,
            ) + 6.0;
        }
        let _ = bx;

        let enl_r = rect(hero_r.max.x - 20.0 - 28.0, by - 2.0, 28.0, 28.0);
        if widgets::enlarge_button(ui, ("spot-enl", it.appid), enl_r, "Enlarge showcase image").clicked() {
            app.open_spotlight_lightbox();
        }

        let text_w = (hero_r.width() * 0.64).clamp(280.0, 580.0);
        let desc_style = TextStyle::new(12.2).wrap(text_w);
        let desc_clamped = widgets::clamp_lines(ui, &it.short_description, &desc_style, 2);
        let desc_l = ui.layout_text(&desc_clamped, &desc_style);
        let title_fit = widgets::truncate(ui.ctx, &it.name, 29.0, Weight::Bold, text_w);
        let title_l = ui.layout_text(&title_fit, &TextStyle::new(29.0).weight(Weight::Bold));

        let slide_y = (1.0 - xfade) * 14.0;
        let btn_y = hero_r.max.y - 24.0 - 36.0;
        let desc_y = btn_y - 12.0 - desc_l.size.y + slide_y * 0.6;
        let meta_y = desc_y - 9.0 - 20.0 + slide_y * 0.25;
        let title_y = meta_y - 9.0 - title_l.size.y + slide_y * 0.15;

        let cx = hero_r.min.x + 26.0;
        let genre_ls: Vec<_> = it
            .genres
            .iter()
            .take(3)
            .map(|g| ui.layout_text(g, &TextStyle::new(10.0).weight(Weight::Semibold)))
            .collect();
        let mc_l = it
            .metacritic
            .map(|mc| ui.layout_text(&format!("Metacritic {mc}"), &TextStyle::new(10.0).weight(Weight::Bold)));
        let id_l = ui.layout_text(&format!("#{}", it.appid), &TextStyle::new(10.5).weight(Weight::Semibold));

        {
            let mut p = ui.painter();
            p.opacity = xfade * spot_in;
            p.text(vec2(cx, title_y), &title_l, theme::TEXT_WHITE);
            let mut mx = cx;
            for gl in &genre_ls {
                mx += widgets::paint_pill(
                    &mut p,
                    mx,
                    meta_y,
                    20.0,
                    gl,
                    8.0,
                    Corner::Radius(5.0),
                    Color::white(0.08),
                    Color::white(0.12),
                    theme::TEXT_SOFT,
                ) + 6.0;
            }
            if let Some(ml) = &mc_l {
                mx += widgets::paint_pill(
                    &mut p,
                    mx,
                    meta_y,
                    20.0,
                    ml,
                    8.0,
                    Corner::Radius(5.0),
                    theme::SALE.alpha(0.18),
                    theme::SALE_BRIGHT.alpha(0.38),
                    theme::SALE_SOFT,
                ) + 6.0;
            }
            p.text(vec2(mx + 2.0, meta_y + 10.0 - id_l.size.y * 0.5), &id_l, theme::TEXT_FAINT);
            p.text(vec2(cx, desc_y), &desc_l, theme::TEXT_SOFT);
        }

        let view_r = rect(cx, btn_y, 152.0, 36.0);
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
        {
            let mut p = ui.painter();
            p.opacity = xfade * spot_in;
            p.text(
                vec2(view_r.max.x + 16.0, view_r.center().y - price_l.size.y * 0.5),
                &price_l,
                theme::TEXT_WHITE,
            );
        }
    } else {
        let mut p = ui.painter();
        p.fill(hero_r, Corner::Radius(15.0), Color::rgba(0.03, 0.03, 0.035, 0.90));
        p.stroke(hero_r.shrink(0.5), Corner::Radius(15.0), 1.0, Color::white(0.10));
        let row = Rect::from_center_size(hero_r.center(), vec2(260.0, 36.0));
        ui.in_rect("spot-spin", row, |ui| {
            ui.spacing = 10.0;
            ui.horizontal_centered(|ui| {
                ui.add(Spinner::new().size(20.0));
                ui.styled_text("Loading Featured Games…", TextStyle::new(13.5).weight(Weight::Semibold), theme::TEXT_SOFT);
            });
        });
    }

    let _ = ui.glass(Id::new("spot-rail-glass"), rail_r, Corner::Radius(14.0), theme::CARD_GLASS, true);
    let rh = ui.layout_text("SPOTLIGHT GAMES", &TextStyle::new(10.0).weight(Weight::Bold));
    let step_txt = if count > 0 {
        format!("{} / {}", active_idx + 1, count)
    } else {
        String::new()
    };
    let step_l = (!step_txt.is_empty()).then(|| ui.layout_text(&step_txt, &TextStyle::new(9.5).weight(Weight::Bold)));
    let row_start_y = rail_r.min.y + 32.0;
    let row_stride = 53.0;
    let active_pill_y = ui.ctx.animate(
        Id::new("spot-rail-slider-y"),
        row_start_y + active_idx as f32 * row_stride,
        widgets::snappy(),
    );

    {
        let mut p = ui.painter();
        p.opacity = spot_in;
        p.gradient(
            rail_r,
            Corner::Radius(14.0),
            Color::rgba(0.055, 0.055, 0.065, 0.80),
            Color::rgba(0.025, 0.025, 0.032, 0.88),
            vec2(0.0, 1.0),
        );
        p.fill(
            rect(rail_r.min.x + 14.0, rail_r.min.y + 1.2, (rail_r.width() - 28.0).max(0.0), 1.0),
            Corner::Radius(0.5),
            Color::white(0.10),
        );
        p.stroke(rail_r.shrink(0.5), Corner::Radius(14.0), 1.0, Color::white(0.10));
        p.text(vec2(rail_r.min.x + 14.0, rail_r.min.y + 11.0), &rh, theme::TEXT_FAINT);
        if let Some(sl) = &step_l {
            p.text(vec2(rail_r.max.x - 14.0 - sl.size.x, rail_r.min.y + 11.0), sl, theme::TEXT_SOFT);
        }

        if count > 0 {
            let ind_r = rect(rail_r.min.x + 10.0, active_pill_y, rail_r.width() - 20.0, 49.0);
            let mask = p.add_mask(ind_r, Corner::Radius(9.5), false, Feather::default());
            p.with_mask(mask, |p| {
                p.gradient(
                    ind_r,
                    0.0,
                    Color::white(0.11),
                    Color::white(0.05),
                    vec2(1.0, 0.0),
                );
                if count > 1 {
                    let prog_w = ind_r.width() * progress;
                    p.fill(
                        rect(ind_r.min.x, ind_r.max.y - 2.0, prog_w, 2.0),
                        Corner::Radius(1.0),
                        Color::white(0.75),
                    );
                }
            });
            p.stroke(ind_r.shrink(0.5), Corner::Radius(9.5), 1.0, Color::white(0.24));
            p.fill(
                rect(ind_r.min.x + 2.5, ind_r.center().y - 12.0, 2.8, 24.0),
                Corner::Capsule,
                Color::WHITE,
            );
        }
    }

    for (idx, it) in items.iter().take(5).enumerate() {
        let rr = rect(rail_r.min.x + 10.0, row_start_y + idx as f32 * row_stride, rail_r.width() - 20.0, 49.0);
        if rail_row(app, ui, idx, it, rr, idx == active_idx, spot_in) {
            app.spotlight_index = idx;
            ui.ctx.set(elapsed_key, 0.0_f32);
        }
    }
}

fn rail_row(
    app: &mut SteamBro,
    ui: &mut Ui,
    idx: usize,
    item: &SpotlightItem,
    r: Rect,
    active: bool,
    opacity: f32,
) -> bool {
    let id = ui.make_id(("rail-row", idx, item.appid));
    let resp = ui.interact(id, r, Sense::Click);
    if resp.hovered {
        ui.ctx.cursor = Cursor::Pointer;
    }
    let hov = ui.ctx.animate(id.with("h"), if resp.hovered { 1.0 } else { 0.0 }, widgets::snappy());
    let act = ui.ctx.animate(id.with("a"), if active { 1.0 } else { 0.0 }, widgets::snappy());
    let press = ui.ctx.animate(id.with("p"), if resp.held { 1.0 } else { 0.0 }, Tuning::PRESS);
    let r = Rect::from_center_size(r.center(), r.size() * (1.0 - 0.016 * press));

    let thumb = app.want_image(&item.image, None, CAPSULE_W);
    let thumb_r = rect(r.min.x + 10.0, r.center().y - 18.0, 74.0, 36.0);
    let text_x = thumb_r.max.x + 10.0 + 2.5 * hov;
    let text_w = (r.max.x - 10.0 - text_x).max(40.0);
    let name_fit = widgets::truncate(ui.ctx, &item.name, 12.0, Weight::Semibold, text_w);
    let name_l = ui.layout_text(&name_fit, &TextStyle::new(12.0).weight(Weight::Semibold));
    let sub_str = if item.discount > 0 {
        format!("-{}%  •  {}", item.discount, item.price)
    } else {
        item.price.clone()
    };
    let sub_l = ui.layout_text(&sub_str, &TextStyle::new(10.0).weight(Weight::Medium));

    if !active && hov > 0.01 {
        let mut p = ui.painter();
        p.opacity = opacity;
        p.fill(r, Corner::Radius(9.5), Color::white(0.055 * hov));
        p.stroke(r.shrink(0.5), Corner::Radius(9.5), 1.0, Color::white(0.12 * hov));
    }

    widgets::paint_art_smooth(
        ui,
        ("rail-thumb", idx, item.appid),
        thumb_r,
        Corner::Radius(6.0),
        thumb,
        item.appid,
        1.0 + 0.06 * hov.max(act * 0.5),
        opacity,
    );

    {
        let mut p = ui.painter();
        p.opacity = opacity;
        p.stroke(
            thumb_r.shrink(0.5),
            Corner::Radius(6.0),
            1.0,
            Color::white(0.09 + 0.14 * hov + 0.18 * act),
        );
        p.text(
            vec2(text_x, r.min.y + 8.0),
            &name_l,
            theme::TEXT_SOFT.lerp(theme::TEXT_WHITE, act.max(hov)),
        );
        p.text(
            vec2(text_x, r.min.y + 26.0),
            &sub_l,
            if item.discount > 0 { theme::SALE_SOFT } else { theme::TEXT_DIM },
        );
    }
    resp.clicked()
}

fn store_game_card(app: &mut SteamBro, ui: &mut Ui, item: &DiscoverItem, index: usize) {
    let w = ui.available_width();
    let card_h = 234.0;
    let art_h = 158.0;
    let has_lua = app.has_game(item.appid);
    let img = app.want_image(&item.image, Some(&item.fallback_image), CAPSULE_W);

    let resp = ui.allocate_response(vec2(w, card_h), Sense::Click);
    if resp.hovered {
        ui.ctx.cursor = Cursor::Pointer;
    }
    let hov = ui.ctx.animate(
        resp.id.with("h"),
        if resp.hovered { 1.0 } else { 0.0 },
        widgets::snappy(),
    );
    let press = ui.ctx.animate(
        resp.id.with("p"),
        if resp.held { 1.0 } else { 0.0 },
        Tuning::PRESS,
    );
    let appear = widgets::stagger_appear(ui, resp.id, index);
    let lift = (1.0 - appear) * 18.0 - hov * 7.0 + press * 2.5;
    let scale = (0.965 + 0.035 * appear) + 0.018 * hov - 0.022 * press;
    let r = Rect::from_center_size(
        resp.rect.translate(vec2(0.0, lift)).center(),
        resp.rect.size() * scale,
    );
    let s_w = r.width();
    let s_art_h = art_h * scale;
    let footer_y = r.min.y + s_art_h;
    let art_zoom = 1.0 + 0.075 * hov;

    let name_fit = widgets::truncate(ui.ctx, &item.name, 13.2, Weight::Bold, s_w - 28.0);
    let name_l = ui.layout_text(&name_fit, &TextStyle::new(13.2).weight(Weight::Bold));
    let id_l = ui.layout_text(&format!("#{}", item.appid), &TextStyle::new(10.0).weight(Weight::Semibold).mono());
    let price_l = ui.layout_text(&item.price, &TextStyle::new(12.2).weight(Weight::Bold).mono());

    let disc_l = (item.discount > 0)
        .then(|| ui.layout_text(&format!("-{}%", item.discount), &TextStyle::new(10.0).weight(Weight::Bold).mono()));

    let mut mat = theme::CARD_GLASS;
    mat.shadow = 0.46 + 0.26 * hov - 0.14 * press;
    mat.shadow_y = 12.0 + 12.0 * hov - 6.0 * press;
    let _ = ui.glass(resp.id.with("g"), r, Corner::Radius(13.0), mat, false);

    let art_r = Rect::from_min_size(r.min, vec2(s_w, s_art_h));
    widgets::paint_art_clipped(
        ui,
        (resp.id, "art-main"),
        r,
        art_r,
        Corner::Radius(13.0),
        img,
        item.appid,
        art_zoom,
        Vec2::ZERO,
        appear,
    );

    {
        let mut p = ui.painter();
        p.opacity = appear;

        let mask = p.add_mask(r, Corner::Radius(13.0), false, Feather::default());
        p.with_mask(mask, |p| {
            let footer_top = theme::GRAPHITE_1.lerp(theme::GRAPHITE_2, hov * 0.45);
            let footer_bot = theme::BG_BOTTOM.lerp(theme::GRAPHITE_1, 0.55 + 0.25 * hov);
            p.gradient(
                Rect::from_min_size(vec2(r.min.x, footer_y - 1.0), vec2(s_w, (r.max.y - footer_y + 2.0).max(0.0))),
                0.0,
                footer_top,
                footer_bot,
                vec2(0.0, 1.0),
            );
            p.gradient(
                Rect::from_min_size(
                    vec2(art_r.min.x, art_r.min.y + s_art_h * 0.42),
                    vec2(s_w, s_art_h * 0.58 + 1.0),
                ),
                0.0,
                footer_top.alpha(0.0),
                footer_top,
                vec2(0.0, 1.0),
            );
        });

        if let Some(dl) = &disc_l {
            let dw = dl.size.x + 14.0;
            let _ = widgets::paint_pill(
                &mut p,
                r.max.x - 10.0 - dw,
                r.min.y + 9.0,
                19.0,
                dl,
                7.0,
                Corner::Radius(5.0),
                theme::SALE.alpha(0.32),
                theme::SALE_BRIGHT.alpha(0.60),
                theme::SALE_SOFT,
            );
        }

        p.fill(
            rect(r.min.x + 14.0, r.min.y + 1.2, (s_w - 28.0).max(0.0), 1.0),
            Corner::Radius(0.5),
            Color::white(0.09 + 0.14 * hov),
        );
        let border = Color::white(0.09 + 0.24 * hov);
        p.stroke(r.shrink(0.5), Corner::Radius(13.0), 1.0, border);

        p.text(
            vec2(r.min.x + 14.0, footer_y + 10.0 - 1.5 * hov),
            &name_l,
            theme::TEXT_WHITE,
        );
        let _ = widgets::paint_pill(
            &mut p,
            r.min.x + 14.0,
            r.max.y - 31.0,
            19.0,
            &id_l,
            6.0,
            Corner::Radius(4.0),
            Color::white(0.055),
            Color::white(0.09 + 0.08 * hov),
            theme::TEXT_DIM.lerp(theme::TEXT_SOFT, hov),
        );
        p.text(
            vec2(r.max.x - 14.0 - price_l.size.x, r.max.y - 21.5 - price_l.size.y * 0.5),
            &price_l,
            theme::TEXT_SOFT.lerp(theme::TEXT_WHITE, hov),
        );
    }

    if has_lua {
        widgets::paint_seal(ui, (resp.id, "seal"), vec2(r.min.x + 20.0, r.min.y + 20.0), 26.0);
    }

    if resp.clicked() {
        app.open_detail(item.appid, &item.name);
    }
}