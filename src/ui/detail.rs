
use rust_glass::context::Cursor;
use rust_glass::paint::Feather;
use rust_glass::prelude::*;

use crate::app::{CAPSULE_W, DetailState, HERO_W, SHOT_W, SteamBro, THUMB_W, View};
use crate::steam::GameDetail;
use crate::theme;
use crate::ui::widgets::{self, BtnVariant};

pub fn detail(app: &mut SteamBro, ui: &mut Ui) {
    let appid = match app.view {
        View::Detail(id) => id,
        _ => return,
    };
    let Some(entry) = app.details.get(&appid) else {
        return;
    };
    let state = entry.state.clone();
    ui.spacing = 0.0;

    ScrollArea::new()
        .id("detail-scroll")
        .insets(18.0, 32.0)
        .show(ui, |ui| {
            ui.spacing = 0.0;
            match state {
                DetailState::Loading => loading_card(ui, appid),
                DetailState::Failed(err) => error_card(app, ui, appid, &err),
                DetailState::NotFound => error_card(
                    app,
                    ui,
                    appid,
                    &format!("Steam Store returned no public details for App ID {appid}."),
                ),
                DetailState::Loaded(d) => {
                    hero_card(app, ui, &d);
                    ui.space(18.0);
                    if !d.screenshots.is_empty() {
                        media_card(app, ui, &d);
                        ui.space(18.0);
                    }
                    about_card(ui, &d);
                }
            }
        });
}

fn loading_card(ui: &mut Ui, appid: u64) {
    let w = ui.available_width();
    let r = ui.allocate(vec2(w, 120.0));
    let _ = ui.glass(Id::new("det-load-g"), r, Corner::Radius(13.0), theme::CARD_GLASS, false);
    {
        let mut p = ui.painter();
        p.fill(r, Corner::Radius(13.0), Color::rgba(12.0 / 255.0, 16.0 / 255.0, 26.0 / 255.0, 0.72));
        p.stroke(r.shrink(0.5), Corner::Radius(13.0), 1.0, theme::HAIRLINE);
    }
    let row = rect(r.min.x + 24.0, r.center().y - 18.0, w - 48.0, 36.0);
    ui.in_rect("det-load-row", row, |ui| {
        ui.spacing = 12.0;
        ui.horizontal_centered(|ui| {
            ui.add(Spinner::new().size(20.0));
            ui.styled_text(
                &format!("Loading Steam Store details for App ID {appid}…"),
                TextStyle::new(14.0).weight(Weight::Semibold),
                theme::TEXT_SOFT,
            );
        });
    });
}

fn error_card(app: &mut SteamBro, ui: &mut Ui, appid: u64, err: &str) {
    let w = ui.available_width();
    widgets::glass_box(ui, 24.0, 13.0, |ui| {
        ui.styled_text(
            "Unable to Load Game Details",
            TextStyle::new(16.0).weight(Weight::Bold),
            theme::DANGER_BRIGHT,
        );
        ui.space(8.0);
        let style = TextStyle::new(12.5).wrap(ui.available_width());
        widgets::text_block(ui, err, &style, theme::TEXT_DIM);
        ui.space(14.0);
        let br = rect(ui.next_pos().x, ui.next_pos().y, 118.0, 34.0);
        if widgets::glass_button(ui, "det-retry", br, "Try Again", None, BtnVariant::Primary, 8.0, true).clicked() {
            app.retry_detail(appid);
        }
        ui.allocate(vec2(w, 34.0));
    });
}


fn hero_card(app: &mut SteamBro, ui: &mut Ui, d: &GameDetail) {
    let appid = d.appid;
    let w = ui.available_width();
    let pad = 22.0;
    let art_w = 344.0_f32.min(w * 0.30);
    let art_h = art_w * 161.0 / 344.0;
    let action_w = 284.0_f32.min(w * 0.28);
    let gap = 24.0;
    let card_h = (art_h + pad * 2.0 + 18.0).max(216.0);

    let r = ui.allocate(vec2(w, card_h));
    let header_img = app.want_image(&d.header_image, None, CAPSULE_W);
    let bg_img = app.want_image(&d.background, Some(&d.header_image), HERO_W);
    let installed = app.has_game(appid);
    let is_adding = app.paws_adding_appid == Some(appid);
    let is_removing = app.paws_removing_appid == Some(appid);
    let busy = is_adding || is_removing;

    let _ = ui.glass(Id::new(("det-hero-g", appid)), r, Corner::Radius(13.0), theme::CARD_GLASS, true);
    {
        let mut p = ui.painter();
        let mask = p.add_mask(r, 13.0, false, Feather::default());
        p.with_mask(mask, |p| {
            p.gradient(
                r,
                0.0,
                Color::rgba(15.0 / 255.0, 19.0 / 255.0, 30.0 / 255.0, 0.88),
                Color::rgba(10.0 / 255.0, 13.0 / 255.0, 21.0 / 255.0, 0.92),
                vec2(0.0, 1.0),
            );
            if let Some(bg) = bg_img {
                let uv = theme::cover_uv_px(bg.w, bg.h, r.width(), r.height());
                p.image(r, 0.0, bg.id, uv, Color::white(0.18));
            }
            p.gradient(
                r,
                0.0,
                Color::rgba(11.0 / 255.0, 14.0 / 255.0, 22.0 / 255.0, 0.52),
                Color::rgba(9.0 / 255.0, 11.0 / 255.0, 17.0 / 255.0, 0.64),
                vec2(1.0, 0.0),
            );
            p.fill(
                rect(r.min.x + 16.0, r.min.y + 1.5, r.width() - 32.0, 1.0),
                Corner::Radius(0.5),
                Color::white(0.10),
            );
        });
        p.stroke(r.shrink(0.5), Corner::Radius(13.0), 1.0, Color::rgba(1.0, 1.0, 1.0, 0.11));
    }

    let art_r = rect(r.min.x + pad, r.center().y - art_h * 0.5, art_w, art_h);
    {
        let mut p = ui.painter();
        widgets::paint_art(&mut p, art_r, Corner::Radius(10.0), header_img, appid);
        p.stroke(art_r.shrink(0.5), Corner::Radius(10.0), 1.0, Color::rgba(1.0, 1.0, 1.0, 0.14));
    }
    let ha_enl = rect(art_r.max.x - 8.0 - 26.0, art_r.min.y + 8.0, 26.0, 26.0);
    if widgets::enlarge_button(ui, ("det-hero-enl", appid), ha_enl, "Enlarge cover image").clicked() {
        app.open_header_lightbox(appid, &d.name, &d.header_image);
    }
    if installed {
        widgets::paint_seal(ui, ("det-seal", appid), vec2(art_r.min.x + 20.0, art_r.min.y + 20.0), 28.0);
    }

    let info_x = art_r.max.x + gap;
    let action_x = r.max.x - pad - action_w;
    let info_w = (action_x - gap - info_x).max(160.0);
    let mut iy = r.min.y + pad;

    let title_fit = widgets::truncate(ui.ctx, &d.name, 23.0, Weight::Bold, info_w);
    let title_l = ui.layout_text(&title_fit, &TextStyle::new(23.0).weight(Weight::Bold));
    ui.painter().text(vec2(info_x, iy), &title_l, theme::TEXT);
    iy += title_l.size.y + 7.0;

    let mut meta_parts = vec![format!("App ID: {appid}")];
    if !d.developers.is_empty() {
        let devs = d.developers.iter().take(2).cloned().collect::<Vec<_>>().join(", ");
        meta_parts.push(format!("Dev: {devs}"));
    }
    if !d.release_date.is_empty() {
        meta_parts.push(format!("Released: {}", d.release_date));
    }
    let meta_str = widgets::truncate(ui.ctx, &meta_parts.join("   •   "), 12.0, Weight::Medium, info_w);
    let meta_l = ui.layout_text(&meta_str, &TextStyle::new(12.0).weight(Weight::Medium));
    ui.painter().text(vec2(info_x, iy), &meta_l, theme::TEXT_DIM);
    iy += meta_l.size.y + 10.0;

    let mut cx = info_x;
    let kind_label = {
        let mut s = d.kind.clone();
        if let Some(first) = s.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        if s.is_empty() { "Game".into() } else { s }
    };
    let kind_l = ui.layout_text(&kind_label, &TextStyle::new(10.0).weight(Weight::Bold));
    cx += widgets::paint_pill(
        &mut ui.painter(),
        cx,
        iy,
        21.0,
        &kind_l,
        9.0,
        Corner::Radius(6.0),
        theme::ACCENT.alpha(0.14),
        theme::ACCENT.alpha(0.35),
        theme::ACCENT_BRIGHT,
    ) + 6.0;

    for g in d.genres.iter().take(4) {
        let gl = ui.layout_text(g, &TextStyle::new(10.0).weight(Weight::Semibold));
        if cx + gl.size.x + 18.0 > info_x + info_w {
            break;
        }
        cx += widgets::paint_pill(
            &mut ui.painter(),
            cx,
            iy,
            21.0,
            &gl,
            9.0,
            Corner::Radius(6.0),
            Color::white(0.06),
            Color::white(0.11),
            theme::TEXT_SOFT,
        ) + 6.0;
    }
    if let Some(mc) = d.metacritic {
        let ml = ui.layout_text(&format!("Metacritic {mc}"), &TextStyle::new(10.0).weight(Weight::Bold));
        if cx + ml.size.x + 18.0 <= info_x + info_w {
            let _ = widgets::paint_pill(
                &mut ui.painter(),
                cx,
                iy,
                21.0,
                &ml,
                9.0,
                Corner::Radius(6.0),
                theme::SALE.alpha(0.16),
                theme::SALE_BRIGHT.alpha(0.40),
                theme::SALE_SOFT,
            );
        }
    }
    iy += 30.0;

    if !d.short_description.is_empty() {
        let lead_style = TextStyle::new(12.2).wrap(info_w);
        let lead_txt = widgets::clamp_lines(ui, &d.short_description, &lead_style, 3);
        let lead_l = ui.layout_text(&lead_txt, &lead_style);
        ui.painter().text(vec2(info_x, iy), &lead_l, theme::TEXT_SOFT);
    }

    let ac_r = rect(action_x, r.min.y + pad - 2.0, action_w, r.height() - pad * 2.0 + 4.0);
    let _ = ui.glass(Id::new(("det-act-g", appid)), ac_r, Corner::Radius(13.0), theme::CARD_GLASS, true);
    let rim = if installed {
        theme::SALE_BRIGHT.alpha(0.38)
    } else {
        theme::ACCENT.alpha(0.28)
    };
    {
        let mut p = ui.painter();
        let mask = p.add_mask(ac_r, 13.0, false, Feather::default());
        p.with_mask(mask, |p| {
            p.gradient(
                ac_r,
                0.0,
                Color::rgba(14.0 / 255.0, 19.0 / 255.0, 32.0 / 255.0, 0.62),
                Color::rgba(9.0 / 255.0, 12.0 / 255.0, 20.0 / 255.0, 0.70),
                vec2(0.0, 1.0),
            );
            let aura = if installed {
                theme::SALE.alpha(0.14)
            } else {
                theme::ACCENT.alpha(0.12)
            };
            p.gradient(
                Rect::from_min_size(ac_r.min, vec2(ac_r.width(), 54.0)),
                0.0,
                aura,
                Color::TRANSPARENT,
                vec2(0.0, 1.0),
            );
            p.fill(
                rect(ac_r.min.x + 16.0, ac_r.min.y + 1.5, ac_r.width() - 32.0, 1.0),
                Corner::Radius(0.5),
                Color::white(0.13),
            );
        });
        p.stroke(ac_r.shrink(0.5), Corner::Radius(13.0), 1.0, rim);
    }

    let ax = ac_r.min.x + 16.0;
    let aw = ac_r.width() - 32.0;
    let mut ay = ac_r.min.y + 15.0;

    let (pill_txt, pill_bg, pill_fg) = if is_adding {
        ("● ADDING", theme::ACCENT.alpha(0.15), theme::ACCENT)
    } else if is_removing {
        ("● REMOVING", theme::DANGER.alpha(0.18), theme::DANGER_SOFT)
    } else if installed {
        ("● ADDED", theme::SALE.alpha(0.18), theme::SALE_BRIGHT)
    } else {
        ("● READY", theme::ACCENT.alpha(0.14), theme::ACCENT_BRIGHT)
    };
    let pl = ui.layout_text(pill_txt, &TextStyle::new(9.5).weight(Weight::Bold));
    let _ = widgets::paint_pill(
        &mut ui.painter(),
        ax,
        ay,
        20.0,
        &pl,
        8.0,
        Corner::Radius(5.0),
        pill_bg,
        Color::TRANSPARENT,
        pill_fg,
    );

    let (price_txt, disc) = if d.is_free {
        ("Free to Play".to_string(), 0)
    } else if let Some(po) = &d.price {
        let p = if !po.formatted.is_empty() {
            po.formatted.clone()
        } else {
            crate::steam::format_price(po.final_price, &po.currency)
        };
        (p, po.discount_percent)
    } else {
        ("Steam Store".to_string(), 0)
    };
    let pr_l = ui.layout_text(&price_txt, &TextStyle::new(15.5).weight(Weight::Bold));
    ui.painter().text(
        vec2(ac_r.max.x - 16.0 - pr_l.size.x, ay + 10.0 - pr_l.size.y * 0.5),
        &pr_l,
        theme::TEXT_WHITE,
    );
    if disc > 0 {
        let dl = ui.layout_text(&format!("-{disc}%"), &TextStyle::new(10.0).weight(Weight::Bold));
        let dw = dl.size.x + 12.0;
        let _ = widgets::paint_pill(
            &mut ui.painter(),
            ac_r.max.x - 16.0 - pr_l.size.x - 8.0 - dw,
            ay + 1.0,
            18.0,
            &dl,
            6.0,
            Corner::Radius(5.0),
            theme::SALE.alpha(0.22),
            Color::TRANSPARENT,
            theme::SALE_BRIGHT,
        );
    }
    ay += 30.0;

    ui.painter().fill(rect(ax, ay, aw, 1.0), 0.0, Color::white(0.08));
    ay += 11.0;

    let (btn_txt, btn_ic, btn_var) = if is_adding {
        ("Adding…", Icon::Plus, BtnVariant::Primary)
    } else if is_removing {
        ("Removing…", Icon::Trash, BtnVariant::DangerGhost)
    } else if installed {
        ("Game Added", Icon::Check, BtnVariant::Success)
    } else {
        ("Add Game", Icon::Plus, BtnVariant::Primary)
    };
    let add_r = rect(ax, ay, aw, 40.0);
    if widgets::glass_button(
        ui,
        ("det-add-game", appid),
        add_r,
        btn_txt,
        Some(btn_ic),
        btn_var,
        10.0,
        !busy,
    )
    .clicked()
    {
        app.add_game(ui.ctx, appid, &d.name);
    }
    ay += 48.0;

    let (status_msg, status_col) = if is_adding {
        ("Fetching Lua & manifest, installing via paws…".to_string(), theme::ACCENT)
    } else if is_removing {
        ("Removing game via paws CLI…".to_string(), theme::DANGER_SOFT)
    } else if let Some(err) = &app.paws_error && app.paws_error_appid == Some(appid) {
        (err.clone(), theme::DANGER_SOFT)
    } else if installed {
        ("Added & managed via paws CLI. Click to re-fetch.".to_string(), theme::SALE_SOFT)
    } else {
        ("Fetches Lua & manifest via APIs, adds with paws CLI.".to_string(), theme::TEXT_DIM)
    };
    let st_style = TextStyle::new(11.0).wrap(aw);
    let st_l = ui.layout_text(&status_msg, &st_style);
    ui.painter().text(vec2(ax, ay), &st_l, status_col);
    ay += st_l.size.y + 10.0;

    let util_y = ac_r.max.y - 15.0 - 30.0;
    let has_key = app.state.api_key.as_deref().is_some_and(|k| !k.trim().is_empty());
    let has_ticket = crate::tickets::has_ticket(appid);
    if !busy && !has_ticket && ay + 12.0 < util_y {
        if has_key {
            let text = match &app.key_status {
                Some(Ok(s)) => {
                    let when = if s.lifetime {
                        "Lifetime".to_string()
                    } else {
                        s.expires_at_utc.clone().unwrap_or_else(|| "unknown expiry".to_string())
                    };
                    format!(
                        "API key active ({when}) - {}/{} requests left this window. Add Game will also fetch this game's ticket.",
                        s.remaining, s.monthly_limit
                    )
                }
                Some(Err(e)) => format!("API key problem: {e}"),
                None => "Checking API key status…".to_string(),
            };
            let hint_l = ui.layout_text(&text, &TextStyle::new(10.5).wrap(aw));
            ui.painter().text(vec2(ax, ay), &hint_l, theme::TEXT_DIM);
            ay += hint_l.size.y + 10.0;
        } else if ay + 106.0 < util_y {
            let prompt_r = rect(ax, ay, aw, 56.0);
            let line_style = TextStyle::new(11.0).wrap(aw - 20.0);
            let line_l = ui.layout_text(
                "Want to play online on real servers? Add your API key to download this game's ticket automatically.",
                &line_style,
            );
            {
                let mut p = ui.painter();
                p.fill(prompt_r, Corner::Radius(9.0), theme::ACCENT.alpha(0.08));
                p.stroke(prompt_r.shrink(0.5), Corner::Radius(9.0), 1.0, theme::ACCENT.alpha(0.22));
                p.text(vec2(prompt_r.min.x + 10.0, prompt_r.min.y + 9.0), &line_l, theme::TEXT);
            }
            let key_btn_r = rect(ax, prompt_r.max.y + 8.0, aw, 32.0);
            if widgets::glass_button(
                ui,
                ("det-add-api-key", appid),
                key_btn_r,
                "Add API Key",
                Some(Icon::Link),
                BtnVariant::Ghost,
                8.0,
                true,
            )
            .clicked()
            {
                app.open_api_key_modal();
            }
            ay = key_btn_r.max.y + 10.0;
        }
    }

    let rm_w = if installed && !busy { 86.0 } else { 0.0 };
    let copy_w = if rm_w > 0.0 { aw - rm_w - 8.0 } else { aw };
    let copy_r = rect(ax, util_y, copy_w, 30.0);
    let copy_label = format!("Copy ID · {appid}");
    if widgets::glass_button(
        ui,
        ("det-copy-id", appid),
        copy_r,
        &copy_label,
        Some(Icon::Copy),
        BtnVariant::Ghost,
        8.0,
        true,
    )
    .clicked()
    {
        app.copy_appid(ui.ctx, appid);
    }
    if rm_w > 0.0 {
        let rm_r = rect(copy_r.max.x + 8.0, util_y, rm_w, 30.0);
        if widgets::glass_button(
            ui,
            ("det-rm-game", appid),
            rm_r,
            "Remove",
            Some(Icon::Trash),
            BtnVariant::DangerGhost,
            8.0,
            true,
        )
        .clicked()
        {
            app.remove_game(ui.ctx, appid);
        }
    }
}


fn media_card(app: &mut SteamBro, ui: &mut Ui, d: &GameDetail) {
    let appid = d.appid;
    let shots = &d.screenshots;
    let n = shots.len();
    let idx = app.detail_shot_idx.min(n - 1);

    widgets::glass_box(ui, 20.0, 13.0, |ui| {
        let w = ui.available_width();
        let hdr_r = ui.allocate(vec2(w, 28.0));
        let tl = ui.layout_text("Screenshots & Photos", &TextStyle::new(15.0).weight(Weight::Bold));
        let cnt = format!("{} / {n}", idx + 1);
        let cl = ui.layout_text(&cnt, &TextStyle::new(11.0).weight(Weight::Semibold));
        {
            let mut p = ui.painter();
            p.text(vec2(hdr_r.min.x, hdr_r.center().y - tl.size.y * 0.5), &tl, theme::TEXT);
            let cw = cl.size.x + 18.0;
            let _ = widgets::paint_pill(
                &mut p,
                hdr_r.max.x - cw,
                hdr_r.center().y - 11.0,
                22.0,
                &cl,
                9.0,
                Corner::Radius(6.0),
                Color::white(0.055),
                Color::white(0.10),
                theme::TEXT_DIM,
            );
        }
        ui.space(12.0);

        let max_stage_w = (w - 108.0).clamp(480.0, 1080.0);
        let stage_h = (max_stage_w * 9.0 / 16.0).min(560.0);
        let stage_w = stage_h * 16.0 / 9.0;
        let row_r = ui.allocate(vec2(w, stage_h));
        let stage_r = Rect::from_center_size(row_r.center(), vec2(stage_w, stage_h));

        let shot = &shots[idx];
        let img = app.want_image(&shot.full, Some(&shot.thumb), SHOT_W);
        {
            let mut p = ui.painter();
            p.fill(stage_r, Corner::Radius(10.0), Color::rgba(7.0 / 255.0, 9.0 / 255.0, 15.0 / 255.0, 0.90));
            widgets::paint_art(&mut p, stage_r, Corner::Radius(10.0), img, appid.wrapping_add(idx as u64 * 17));
            p.stroke(stage_r.shrink(0.5), Corner::Radius(10.0), 1.0, Color::rgba(1.0, 1.0, 1.0, 0.12));
        }

        let enl_r = rect(stage_r.max.x - 10.0 - 30.0, stage_r.min.y + 10.0, 30.0, 30.0);
        if widgets::enlarge_button(ui, ("det-shot-enl", appid, idx), enl_r, "Enlarge screenshot").clicked() {
            app.open_lightbox(appid, idx);
        }

        if n > 1 {
            let prev_r = Rect::from_center_size(vec2(stage_r.min.x - 32.0, stage_r.center().y), vec2(36.0, 36.0));
            if widgets::glass_button(ui, "det-shot-prev", prev_r, "", Some(Icon::ChevronLeft), BtnVariant::Circle, 18.0, true).clicked() {
                app.detail_shot_idx = (idx + n - 1) % n;
            }
            let next_r = Rect::from_center_size(vec2(stage_r.max.x + 32.0, stage_r.center().y), vec2(36.0, 36.0));
            if widgets::glass_button(ui, "det-shot-next", next_r, "", Some(Icon::ChevronRight), BtnVariant::Circle, 18.0, true).clicked() {
                app.detail_shot_idx = (idx + 1) % n;
            }
        }

        ui.space(14.0);

        let old = ui.spacing;
        ui.spacing = 10.0;
        ScrollArea::horizontal()
            .id("det-thumbs")
            .height(98.0)
            .fade_sides(0.0, 20.0)
            .show(ui, |ui| {
                for (i, sh) in shots.iter().enumerate() {
                    let tr = ui.allocate(vec2(160.0, 90.0));
                    let tid = ui.make_id(("det-thumb", appid, i));
                    let tresp = ui.interact(tid, tr, Sense::Click);
                    if tresp.hovered {
                        ui.ctx.cursor = Cursor::Pointer;
                    }
                    let timg = app.want_image(&sh.thumb, Some(&sh.full), THUMB_W);
                    {
                        let mut p = ui.painter();
                        widgets::paint_art(&mut p, tr, Corner::Radius(8.0), timg, appid.wrapping_add(i as u64 * 31));
                        let (bw, bc) = if i == idx {
                            (2.0, theme::ACCENT)
                        } else {
                            (1.0, Color::rgba(1.0, 1.0, 1.0, 0.14))
                        };
                        p.stroke(tr.shrink(bw * 0.5), Corner::Radius(8.0), bw, bc);
                    }
                    let tenl = rect(tr.max.x - 4.0 - 22.0, tr.min.y + 4.0, 22.0, 22.0);
                    if widgets::enlarge_button(ui, ("det-tenl", appid, i), tenl, "Enlarge photo").clicked() {
                        app.open_lightbox(appid, i);
                    } else if tresp.clicked() {
                        app.detail_shot_idx = i;
                    }
                }
            });
        ui.spacing = old;
    });
}


fn about_card(ui: &mut Ui, d: &GameDetail) {
    let body = if !d.about.is_empty() {
        &d.about
    } else if !d.short_description.is_empty() {
        &d.short_description
    } else {
        "No description available."
    };
    widgets::glass_box(ui, 22.0, 13.0, |ui| {
        let w = ui.available_width();
        ui.styled_text("About This Game", TextStyle::new(15.0).weight(Weight::Bold), theme::TEXT);
        ui.space(10.0);
        widgets::hairline(ui, w, 0.085);
        ui.space(12.0);
        let style = TextStyle::new(12.5).wrap(w);
        widgets::paragraphs(ui, body, &style, theme::TEXT_SOFT, 8.0);
    });
}
