use rust_glass::context::Cursor;
use rust_glass::paint::Feather;
use rust_glass::prelude::*;

use crate::app::{CAPSULE_W, DetailState, HERO_W, SHOT_W, SteamBro, THUMB_W, View};
use crate::steam::GameDetail;
use crate::theme;
use crate::ui::widgets::{self, BtnVariant};

const SHOT_ROTATE_SECS: f32 = 10.0;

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
                    if !d.pc_min.trim().is_empty() || !d.pc_rec.trim().is_empty() {
                        ui.space(18.0);
                        requirements_card(ui, &d);
                    }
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
        p.fill(r, Corner::Radius(13.0), Color::rgba(0.04, 0.04, 0.05, 0.78));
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
    let action_w = 288.0_f32.min(w * 0.28);
    let gap = 24.0;
    let card_h = (art_h + pad * 2.0 + 18.0).max(220.0);

    let appear = widgets::stagger_appear(ui, Id::new("det-hero-in").with(appid), 0);
    let info_in = widgets::stagger_appear(ui, Id::new("det-info-in").with(appid), 1);
    let act_in = widgets::stagger_appear(ui, Id::new("det-act-in").with(appid), 2);
    let raw_r = ui.allocate(vec2(w, card_h));
    let r = raw_r.translate(vec2(0.0, (1.0 - appear) * 14.0));

    let header_img = app.want_image(&d.header_image, None, CAPSULE_W);
    let bg_img = app.want_image(&d.background, Some(&d.header_image), HERO_W);
    let installed = app.has_game(appid);
    let is_adding = app.paws_adding_appid == Some(appid);
    let is_removing = app.paws_removing_appid == Some(appid);
    let busy = is_adding || is_removing;

    let _ = ui.glass(Id::new(("det-hero-g", appid)), r, Corner::Radius(14.0), theme::CARD_GLASS, true);
    {
        let mut p = ui.painter();
        p.opacity = appear;
        let mask = p.add_mask(r, 14.0, false, Feather::default());
        p.with_mask(mask, |p| {
            p.gradient(
                r,
                0.0,
                Color::rgba(0.055, 0.055, 0.065, 0.90),
                Color::rgba(0.025, 0.025, 0.032, 0.94),
                vec2(0.0, 1.0),
            );
            if let Some(bg) = bg_img {
                let uv = theme::cover_uv_px(bg.w, bg.h, r.width(), r.height());
                p.image(r, 0.0, bg.id, uv, Color::white(0.18));
            }
            p.gradient(
                r,
                0.0,
                Color::rgba(0.02, 0.02, 0.025, 0.54),
                Color::rgba(0.01, 0.01, 0.015, 0.72),
                vec2(1.0, 0.0),
            );
            p.fill(
                rect(r.min.x + 16.0, r.min.y + 1.5, r.width() - 32.0, 1.0),
                Corner::Radius(0.5),
                Color::white(0.11),
            );
        });
        p.stroke(r.shrink(0.5), Corner::Radius(14.0), 1.0, Color::white(0.11));
    }

    let art_base = rect(r.min.x + pad, r.center().y - art_h * 0.5, art_w, art_h);
    let art_resp = ui.interact(ui.make_id(("det-art-click", appid)), art_base, Sense::Click);
    if art_resp.hovered {
        ui.ctx.cursor = Cursor::Pointer;
    }
    let art_hov = ui.ctx.animate(
        Id::new(("det-art-h", appid)),
        if art_resp.hovered { 1.0 } else { 0.0 },
        widgets::snappy(),
    );
    let art_r = Rect::from_center_size(
        art_base.center() + vec2(0.0, -2.5 * art_hov),
        art_base.size() * (1.0 + 0.012 * art_hov),
    );
    widgets::paint_art_smooth(
        ui,
        ("det-cover", appid),
        art_r,
        Corner::Radius(10.0),
        header_img,
        appid,
        1.0 + 0.055 * art_hov,
        appear,
    );
    {
        let mut p = ui.painter();
        p.opacity = appear;
        p.stroke(
            art_r.shrink(0.5),
            Corner::Radius(10.0),
            1.0,
            Color::white(0.14 + 0.24 * art_hov),
        );
    }
    let ha_enl = rect(art_r.max.x - 8.0 - 26.0, art_r.min.y + 8.0, 26.0, 26.0);
    if widgets::enlarge_button(ui, ("det-hero-enl", appid), ha_enl, "Enlarge cover image").clicked()
        || art_resp.clicked()
    {
        app.open_header_lightbox(appid, &d.name, &d.header_image);
    }
    if installed {
        widgets::paint_seal(ui, ("det-seal", appid), vec2(art_r.min.x + 20.0, art_r.min.y + 20.0), 28.0);
    }

    let info_x = art_base.max.x + gap;
    let action_x = r.max.x - pad - action_w;
    let info_w = (action_x - gap - info_x).max(160.0);
    let mut iy = r.min.y + pad + (1.0 - info_in) * 10.0;

    let title_fit = widgets::truncate(ui.ctx, &d.name, 23.0, Weight::Bold, info_w);
    let title_l = ui.layout_text(&title_fit, &TextStyle::new(23.0).weight(Weight::Bold));
    {
        let mut p = ui.painter();
        p.opacity = info_in;
        p.text(vec2(info_x, iy), &title_l, theme::TEXT_WHITE);
    }
    iy += title_l.size.y + 7.0;

    let mut meta_parts = Vec::new();
    if !d.developers.is_empty() {
        let devs = d.developers.iter().take(2).cloned().collect::<Vec<_>>().join(", ");
        meta_parts.push(format!("Dev: {devs}"));
    }
    if !d.release_date.is_empty() {
        meta_parts.push(format!("Released: {}", d.release_date));
    }
    let meta_str = widgets::truncate(ui.ctx, &meta_parts.join("   •   "), 12.0, Weight::Medium, info_w);
    let meta_l = ui.layout_text(&meta_str, &TextStyle::new(12.0).weight(Weight::Medium));
    {
        let mut p = ui.painter();
        p.opacity = info_in;
        p.text(vec2(info_x, iy), &meta_l, theme::TEXT_DIM);
    }
    iy += meta_l.size.y + 10.0;

    let kind_label = {
        let mut s = d.kind.clone();
        if let Some(first) = s.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        if s.is_empty() { "Game".into() } else { s }
    };
    let kind_l = ui.layout_text(&kind_label, &TextStyle::new(10.0).weight(Weight::Bold));
    let genre_ls: Vec<_> = d
        .genres
        .iter()
        .take(4)
        .map(|g| ui.layout_text(g, &TextStyle::new(10.0).weight(Weight::Semibold)))
        .collect();
    let mc_l = d
        .metacritic
        .map(|mc| ui.layout_text(&format!("Metacritic {mc}"), &TextStyle::new(10.0).weight(Weight::Bold)));
    {
        let mut p = ui.painter();
        p.opacity = info_in;
        let mut cx = info_x;
        cx += widgets::paint_pill(
            &mut p,
            cx,
            iy,
            21.0,
            &kind_l,
            9.0,
            Corner::Radius(6.0),
            Color::white(0.11),
            Color::white(0.22),
            theme::TEXT_WHITE,
        ) + 6.0;
        for gl in &genre_ls {
            if cx + gl.size.x + 18.0 > info_x + info_w {
                break;
            }
            cx += widgets::paint_pill(
                &mut p,
                cx,
                iy,
                21.0,
                gl,
                9.0,
                Corner::Radius(6.0),
                Color::white(0.06),
                Color::white(0.11),
                theme::TEXT_SOFT,
            ) + 6.0;
        }
        if let Some(ml) = &mc_l {
            if cx + ml.size.x + 18.0 <= info_x + info_w {
                let _ = widgets::paint_pill(
                    &mut p,
                    cx,
                    iy,
                    21.0,
                    ml,
                    9.0,
                    Corner::Radius(6.0),
                    theme::SALE.alpha(0.16),
                    theme::SALE_BRIGHT.alpha(0.40),
                    theme::SALE_SOFT,
                );
            }
        }
    }
    iy += 30.0;

    if !d.short_description.is_empty() {
        let lead_style = TextStyle::new(12.2).wrap(info_w);
        let lead_txt = widgets::clamp_lines(ui, &d.short_description, &lead_style, 3);
        let lead_l = ui.layout_text(&lead_txt, &lead_style);
        let mut p = ui.painter();
        p.opacity = info_in;
        p.text(vec2(info_x, iy), &lead_l, theme::TEXT_SOFT);
    }

    let ac_r = rect(action_x, r.min.y + pad - 2.0, action_w, r.height() - pad * 2.0 + 4.0)
        .translate(vec2(0.0, (1.0 - act_in) * 10.0));
    let _ = ui.glass(Id::new(("det-act-g", appid)), ac_r, Corner::Radius(13.0), theme::CARD_GLASS, true);
    let rim = if installed {
        theme::SALE_BRIGHT.alpha(0.42)
    } else {
        Color::white(0.16)
    };
    {
        let mut p = ui.painter();
        p.opacity = act_in;
        let mask = p.add_mask(ac_r, 13.0, false, Feather::default());
        p.with_mask(mask, |p| {
            p.gradient(
                ac_r,
                0.0,
                Color::rgba(0.065, 0.065, 0.075, 0.78),
                Color::rgba(0.030, 0.030, 0.038, 0.86),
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
        ("● ADDING", Color::white(0.12), theme::TEXT_WHITE)
    } else if is_removing {
        ("● REMOVING", theme::DANGER.alpha(0.18), theme::DANGER_SOFT)
    } else if installed {
        ("● ADDED", theme::SALE.alpha(0.18), theme::SALE_BRIGHT)
    } else {
        ("● READY", Color::white(0.10), theme::TEXT_WHITE)
    };
    let pl = ui.layout_text(pill_txt, &TextStyle::new(9.5).weight(Weight::Bold));
    {
        let mut p = ui.painter();
        p.opacity = act_in;
        let _ = widgets::paint_pill(
            &mut p,
            ax,
            ay,
            20.0,
            &pl,
            8.0,
            Corner::Radius(5.0),
            pill_bg,
            pill_fg.alpha(0.25),
            pill_fg,
        );
    }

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
    let disc_l = (disc > 0)
        .then(|| ui.layout_text(&format!("-{disc}%"), &TextStyle::new(10.0).weight(Weight::Bold)));
    {
        let mut p = ui.painter();
        p.opacity = act_in;
        p.text(
            vec2(ac_r.max.x - 16.0 - pr_l.size.x, ay + 10.0 - pr_l.size.y * 0.5),
            &pr_l,
            theme::TEXT_WHITE,
        );
        if let Some(dl) = &disc_l {
            let dw = dl.size.x + 12.0;
            let _ = widgets::paint_pill(
                &mut p,
                ac_r.max.x - 16.0 - pr_l.size.x - 8.0 - dw,
                ay + 1.0,
                18.0,
                dl,
                6.0,
                Corner::Radius(5.0),
                theme::SALE.alpha(0.22),
                theme::SALE_BRIGHT.alpha(0.35),
                theme::SALE_BRIGHT,
            );
        }
    }
    ay += 30.0;

    {
        let mut p = ui.painter();
        p.opacity = act_in;
        p.fill(rect(ax, ay, aw, 1.0), 0.0, Color::white(0.08));
    }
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

    let has_key = app.state.api_key.as_deref().is_some_and(|k| !k.trim().is_empty());
    let has_ticket = crate::tickets::has_ticket(appid);

    let (status_msg, status_col) = if is_adding {
        ("Fetching Lua & manifest, installing via paws…".to_string(), theme::TEXT_SOFT)
    } else if is_removing {
        ("Removing game via paws CLI…".to_string(), theme::DANGER_SOFT)
    } else if let Some(err) = &app.paws_error && app.paws_error_appid == Some(appid) {
        (err.clone(), theme::DANGER_SOFT)
    } else if has_ticket {
        if installed {
            ("Added & ticketed for online play. Click to re-fetch.".to_string(), theme::SALE_SOFT)
        } else {
            ("Fetches Lua & manifest via APIs, adds with paws CLI.".to_string(), theme::TEXT_DIM)
        }
    } else if has_key {
        let text = match &app.key_status {
            Some(Ok(s)) => {
                let when = if s.lifetime {
                    "Lifetime".to_string()
                } else {
                    s.expires_at_utc.clone().unwrap_or_else(|| "unknown expiry".to_string())
                };
                format!(
                    "API key active ({when}), {}/{} left. Add Game also fetches this game's ticket.",
                    s.remaining, s.monthly_limit
                )
            }
            Some(Err(e)) => format!("API key problem: {e}"),
            None => "Checking API key status…".to_string(),
        };
        (text, theme::TEXT_DIM)
    } else if installed {
        ("Added, but not ticketed for online play - add an API key to fix that.".to_string(), theme::SALE_SOFT)
    } else {
        ("Want to play online on real servers? Add an API key below.".to_string(), theme::TEXT_SOFT)
    };
    let st_style = TextStyle::new(11.0).wrap(aw);
    let st_l = ui.layout_text(&status_msg, &st_style);
    {
        let mut p = ui.painter();
        p.opacity = act_in;
        p.text(vec2(ax, ay), &st_l, status_col);
    }

    let util_y = ac_r.max.y - 15.0 - 30.0;
    let show_rm_btn = installed && !busy;
    let show_key_btn = !busy && !has_key && !has_ticket;
    let side_slots = (show_rm_btn as u32) + (show_key_btn as u32);
    let mut side_x = ax;
    if side_slots > 0 {
        let side_w = (aw - 8.0 * (side_slots as f32 - 1.0).max(0.0)) / side_slots as f32;
        if show_key_btn {
            let key_r = rect(side_x, util_y, side_w, 30.0);
            if widgets::glass_button(ui, ("det-add-api-key", appid), key_r, "Add API Key", Some(Icon::Link), BtnVariant::Ghost, 8.0, true).clicked() {
                app.open_api_key_modal();
            }
            side_x = key_r.max.x + 8.0;
        }
        if show_rm_btn {
            let rm_r = rect(side_x, util_y, side_w, 30.0);
            if widgets::glass_button(ui, ("det-rm-game", appid), rm_r, "Remove", Some(Icon::Trash), BtnVariant::DangerGhost, 8.0, true).clicked() {
                app.remove_game(ui.ctx, appid);
            }
        }
    }
}

fn media_card(app: &mut SteamBro, ui: &mut Ui, d: &GameDetail) {
    let appid = d.appid;
    let shots = &d.screenshots;
    let n = shots.len();
    let media_in = widgets::stagger_appear(ui, Id::new("det-media-in").with(appid), 2);

    let elapsed_key = Id::new(("det-shot-elapsed", appid));
    let last_idx_key = Id::new(("det-shot-last-idx", appid));
    let prev_idx_key = Id::new(("det-shot-prev-idx", appid));
    let seq_key = Id::new(("det-shot-seq", appid));
    let hovered_key = Id::new(("det-shot-paused", appid));

    let paused: bool = ui.ctx.try_get(hovered_key).unwrap_or(false);
    let mut elapsed: f32 = ui.ctx.try_get(elapsed_key).unwrap_or(0.0);
    let mut last_idx: usize = ui.ctx.try_get(last_idx_key).unwrap_or(0);
    let mut prev_idx: usize = ui.ctx.try_get(prev_idx_key).unwrap_or(0);
    let mut seq: u64 = ui.ctx.try_get(seq_key).unwrap_or(0);

    if n > 1 && app.lightbox.is_none() {
        let cur = app.detail_shot_idx % n;
        if !paused {
            elapsed += ui.ctx.dt.min(0.05);
            if elapsed >= SHOT_ROTATE_SECS {
                elapsed = 0.0;
                app.detail_shot_idx = (cur + 1) % n;
            }
            ui.ctx.request_repaint();
        }
    } else {
        elapsed = 0.0;
    }

    let idx = app.detail_shot_idx.min(n - 1);
    if idx != last_idx {
        prev_idx = last_idx.min(n - 1);
        last_idx = idx;
        elapsed = 0.0;
        seq = seq.wrapping_add(1);
        ui.ctx.set(prev_idx_key, prev_idx);
        ui.ctx.set(last_idx_key, last_idx);
        ui.ctx.set(seq_key, seq);
    }
    ui.ctx.set(elapsed_key, elapsed);

    let progress = (elapsed / SHOT_ROTATE_SECS).clamp(0.0, 1.0);
    let xfade = widgets::fade_in(ui, Id::new(("det-shot-xfade", appid, seq)), widgets::silky());

    let mut any_hovered = false;

    widgets::glass_box(ui, 20.0, 13.0, |ui| {
        let w = ui.available_width();
        let hdr_r = ui.allocate(vec2(w, 28.0));
        let tl = ui.layout_text("Screenshots & Photos", &TextStyle::new(15.0).weight(Weight::Bold));
        let cnt = if paused && n > 1 {
            format!("PAUSED  ·  {} / {n}", idx + 1)
        } else {
            format!("{} / {n}", idx + 1)
        };
        let cl = ui.layout_text(&cnt, &TextStyle::new(11.0).weight(Weight::Semibold));
        {
            let mut p = ui.painter();
            p.opacity = media_in;
            p.text(vec2(hdr_r.min.x, hdr_r.center().y - tl.size.y * 0.5), &tl, theme::TEXT_WHITE);
            let cw = cl.size.x + 18.0;
            let _ = widgets::paint_pill(
                &mut p,
                hdr_r.max.x - cw,
                hdr_r.center().y - 11.0,
                22.0,
                &cl,
                9.0,
                Corner::Radius(6.0),
                Color::white(0.06),
                Color::white(0.12),
                theme::TEXT_SOFT,
            );
        }
        ui.space(12.0);

        let max_stage_w = (w - 108.0).clamp(480.0, 1080.0);
        let stage_h = (max_stage_w * 9.0 / 16.0).min(560.0);
        let stage_w = stage_h * 16.0 / 9.0;
        let row_r = ui.allocate(vec2(w, stage_h));
        let stage_r = Rect::from_center_size(row_r.center(), vec2(stage_w, stage_h));

        let stage_resp = ui.interact(ui.make_id(("det-stage-click", appid, idx)), stage_r, Sense::Click);
        if stage_resp.hovered {
            ui.ctx.cursor = Cursor::Pointer;
            any_hovered = true;
        }
        let stage_hov = ui.ctx.animate(
            Id::new(("det-stage-h", appid)),
            if stage_resp.hovered { 1.0 } else { 0.0 },
            widgets::snappy(),
        );

        let shot = &shots[idx];
        let img = app.want_image(&shot.full, Some(&shot.thumb), SHOT_W);
        let prev_img = if n > 1 && prev_idx != idx {
            let ps = &shots[prev_idx];
            app.want_image(&ps.full, Some(&ps.thumb), SHOT_W)
        } else {
            None
        };

        let ken_burns = 1.0 + 0.035 * progress + 0.015 * stage_hov;
        let pan_x = (progress - 0.5) * -10.0;

        {
            let mut p = ui.painter();
            p.opacity = media_in;
            let mask = p.add_mask(stage_r, Corner::Radius(11.0), false, Feather::default());
            p.with_mask(mask, |p| {
                p.fill(stage_r, 0.0, Color::rgba(0.03, 0.03, 0.038, 0.94));
                if let Some(prev_i) = prev_img.filter(|i| i.w > 0 && i.h > 0) {
                    if xfade < 0.995 {
                        let prev_r = Rect::from_center_size(stage_r.center(), stage_r.size() * 1.035);
                        let uv = theme::cover_uv_px(prev_i.w, prev_i.h, prev_r.width(), prev_r.height());
                        p.image(prev_r, 0.0, prev_i.id, uv, Color::white(1.0 - xfade));
                    }
                }
            });
        }

        widgets::paint_art_clipped(
            ui,
            ("det-stage-art", appid, idx),
            stage_r,
            stage_r,
            Corner::Radius(11.0),
            img,
            appid.wrapping_add(idx as u64 * 17),
            ken_burns,
            vec2(pan_x, 0.0),
            xfade * media_in,
        );

        {
            let mut p = ui.painter();
            p.opacity = media_in;
            if n > 1 {
                let mask = p.add_mask(stage_r, Corner::Radius(11.0), false, Feather::default());
                p.with_mask(mask, |p| {
                    let track_r = rect(stage_r.min.x, stage_r.max.y - 3.0, stage_r.width(), 3.0);
                    p.fill(track_r, 0.0, Color::rgba(0.0, 0.0, 0.0, 0.55));
                    let prog_w = (stage_r.width() * progress).max(0.0);
                    if prog_w > 1.0 {
                        let fill_r = rect(stage_r.min.x, stage_r.max.y - 3.0, prog_w, 3.0);
                        p.gradient(
                            fill_r,
                            0.0,
                            Color::white(0.55),
                            Color::WHITE,
                            vec2(1.0, 0.0),
                        );
                    }
                });
            }
            p.stroke(
                stage_r.shrink(0.5),
                Corner::Radius(11.0),
                1.0,
                Color::white(0.12 + 0.18 * stage_hov),
            );
        }

        let enl_r = rect(stage_r.max.x - 10.0 - 30.0, stage_r.min.y + 10.0, 30.0, 30.0);
        let enl_resp = widgets::enlarge_button(ui, ("det-shot-enl", appid, idx), enl_r, "Enlarge screenshot");
        if enl_resp.hovered {
            any_hovered = true;
        }
        if enl_resp.clicked() || stage_resp.clicked() {
            app.open_lightbox(appid, idx);
        }

        if n > 1 {
            let prev_r = Rect::from_center_size(vec2(stage_r.min.x - 32.0, stage_r.center().y), vec2(36.0, 36.0));
            let prev_resp = widgets::glass_button(ui, "det-shot-prev", prev_r, "", Some(Icon::ChevronLeft), BtnVariant::Circle, 18.0, true);
            if prev_resp.hovered {
                any_hovered = true;
            }
            if prev_resp.clicked() {
                app.detail_shot_idx = (idx + n - 1) % n;
                ui.ctx.set(elapsed_key, 0.0_f32);
            }
            let next_r = Rect::from_center_size(vec2(stage_r.max.x + 32.0, stage_r.center().y), vec2(36.0, 36.0));
            let next_resp = widgets::glass_button(ui, "det-shot-next", next_r, "", Some(Icon::ChevronRight), BtnVariant::Circle, 18.0, true);
            if next_resp.hovered {
                any_hovered = true;
            }
            if next_resp.clicked() {
                app.detail_shot_idx = (idx + 1) % n;
                ui.ctx.set(elapsed_key, 0.0_f32);
            }
        }

        ui.space(14.0);

        let old = ui.spacing;
        ui.spacing = 10.0;
        ScrollArea::horizontal()
            .id("det-thumbs")
            .height(104.0)
            .fade_sides(0.0, 20.0)
            .show(ui, |ui| {
                for (i, sh) in shots.iter().enumerate() {
                    let tr_raw = ui.allocate(vec2(160.0, 94.0));
                    let tid = ui.make_id(("det-thumb", appid, i));
                    let tresp = ui.interact(tid, tr_raw, Sense::Click);
                    if tresp.hovered {
                        ui.ctx.cursor = Cursor::Pointer;
                        any_hovered = true;
                    }
                    let thov = ui.ctx.animate(tid.with("h"), if tresp.hovered { 1.0 } else { 0.0 }, widgets::snappy());
                    let tact = ui.ctx.animate(tid.with("a"), if i == idx { 1.0 } else { 0.0 }, widgets::snappy());
                    let tpress = ui.ctx.animate(tid.with("p"), if tresp.held { 1.0 } else { 0.0 }, Tuning::PRESS);
                    let tscale = 1.0 + 0.02 * thov - 0.025 * tpress;
                    let tr = Rect::from_center_size(
                        tr_raw.center() + vec2(0.0, -3.0 * thov),
                        vec2(160.0, 90.0) * tscale,
                    );
                    let timg = app.want_image(&sh.thumb, Some(&sh.full), THUMB_W);
                    widgets::paint_art_smooth(
                        ui,
                        ("det-timg", appid, i),
                        tr,
                        Corner::Radius(8.0),
                        timg,
                        appid.wrapping_add(i as u64 * 31),
                        1.0 + 0.06 * thov,
                        (0.68 + 0.32 * tact.max(thov)) * media_in,
                    );
                    {
                        let mut p = ui.painter();
                        p.opacity = media_in;
                        if i == idx && n > 1 {
                            let mask = p.add_mask(tr, Corner::Radius(8.0), false, Feather::default());
                            p.with_mask(mask, |p| {
                                let pw = tr.width() * progress;
                                p.fill(rect(tr.min.x, tr.max.y - 2.5, pw, 2.5), 0.0, Color::WHITE);
                            });
                        }
                        let bw = 1.0 + 1.2 * tact;
                        let bc = Color::white(0.12 + 0.18 * thov).lerp(Color::WHITE, tact);
                        p.stroke(tr.shrink(bw * 0.5), Corner::Radius(8.0), bw, bc);
                    }
                    let tenl = rect(tr.max.x - 4.0 - 22.0, tr.min.y + 4.0, 22.0, 22.0);
                    let tenl_resp = widgets::enlarge_button(ui, ("det-tenl", appid, i), tenl, "Enlarge photo");
                    if tenl_resp.hovered {
                        any_hovered = true;
                    }
                    if tenl_resp.clicked() {
                        app.open_lightbox(appid, i);
                    } else if tresp.clicked() {
                        app.detail_shot_idx = i;
                        ui.ctx.set(elapsed_key, 0.0_f32);
                    }
                }
            });
        ui.spacing = old;
    });

    ui.ctx.set(hovered_key, any_hovered);
}

fn about_card(ui: &mut Ui, d: &GameDetail) {
    let about_in = widgets::stagger_appear(ui, Id::new("det-about-in").with(d.appid), 4);
    let body = if !d.about.is_empty() {
        &d.about
    } else if !d.short_description.is_empty() {
        &d.short_description
    } else {
        "No description available."
    };
    widgets::glass_box(ui, 22.0, 13.0, |ui| {
        let w = ui.available_width();
        let tl = ui.layout_text("About This Game", &TextStyle::new(15.0).weight(Weight::Bold));
        let tr = ui.allocate(tl.size);
        {
            let mut p = ui.painter();
            p.opacity = about_in;
            p.text(tr.min, &tl, theme::TEXT_WHITE);
        }
        ui.space(10.0);
        widgets::hairline(ui, w, 0.085 * about_in);
        ui.space(12.0);
        let style = TextStyle::new(12.5).wrap(w);
        widgets::paragraphs(ui, body, &style, theme::TEXT_SOFT.alpha(about_in), 8.0);
    });
}

enum ReqLine {
    Spec { label: String, value: String, is_storage: bool },
    Note(String),
}

fn parse_req_lines(raw: &str) -> Vec<ReqLine> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line
            .trim()
            .trim_start_matches('•')
            .trim_start_matches('-')
            .trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower == "minimum:" || lower == "recommended:" || lower == "minimum" || lower == "recommended" {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let label = k.trim();
            let value = v.trim();
            if !label.is_empty() && label.len() <= 24 {
                if value.is_empty() {
                    continue;
                }
                let kl = label.to_ascii_lowercase();
                let is_storage = kl == "storage" || kl == "hard drive" || kl == "disk space";
                out.push(ReqLine::Spec {
                    label: label.to_string(),
                    value: value.to_string(),
                    is_storage,
                });
                continue;
            }
        }
        out.push(ReqLine::Note(trimmed.to_string()));
    }
    out
}

fn extract_storage_badge(min_lines: &[ReqLine], rec_lines: &[ReqLine]) -> Option<String> {
    rec_lines
        .iter()
        .chain(min_lines.iter())
        .find_map(|item| match item {
            ReqLine::Spec { value, is_storage: true, .. } if !value.trim().is_empty() => {
                let compact = value
                    .replace("available space", "")
                    .replace("Available Space", "")
                    .replace("available disk space", "")
                    .replace("free disk space", "")
                    .replace("free space", "")
                    .trim()
                    .trim_end_matches('.')
                    .trim()
                    .to_string();
                if compact.is_empty() { None } else { Some(compact) }
            }
            _ => None,
        })
}

fn paint_req_column(ui: &mut Ui, heading: &str, lines: &[ReqLine], col_w: f32, alpha: f32) {
    let hl = ui.layout_text(heading, &TextStyle::new(11.0).weight(Weight::Bold));
    let hr = ui.allocate(vec2(col_w, hl.size.y));
    {
        let mut p = ui.painter();
        p.opacity = alpha;
        p.text(hr.min, &hl, theme::TEXT_SOFT);
    }
    ui.space(10.0);

    if lines.is_empty() {
        let el = ui.layout_text("Not specified.", &TextStyle::new(12.0));
        let er = ui.allocate(vec2(col_w, el.size.y));
        let mut p = ui.painter();
        p.opacity = alpha;
        p.text(er.min, &el, theme::TEXT_FAINT);
        return;
    }

    let label_w = 88.0_f32.min(col_w * 0.28);
    let val_w = (col_w - label_w - 12.0).max(80.0);
    let label_style = TextStyle::new(11.8).weight(Weight::Semibold);
    let val_style = TextStyle::new(12.0).wrap(val_w);
    let storage_val_style = TextStyle::new(12.0).weight(Weight::Semibold).wrap(val_w);
    let note_style = TextStyle::new(11.5).wrap(col_w);

    for (i, item) in lines.iter().enumerate() {
        if i > 0 {
            ui.space(7.0);
        }
        match item {
            ReqLine::Spec { label, value, is_storage } => {
                let ll = ui.layout_text(label, &label_style);
                let vl = ui.layout_text(
                    value,
                    if *is_storage { &storage_val_style } else { &val_style },
                );
                let row_h = ll.size.y.max(vl.size.y);
                let rr = ui.allocate(vec2(col_w, row_h));
                let mut p = ui.painter();
                p.opacity = alpha;
                p.text(rr.min, &ll, theme::TEXT_DIM);
                p.text(
                    vec2(rr.min.x + label_w + 12.0, rr.min.y),
                    &vl,
                    if *is_storage { theme::TEXT_WHITE } else { theme::TEXT_SOFT },
                );
            }
            ReqLine::Note(text) => {
                let nl = ui.layout_text(text, &note_style);
                let nr = ui.allocate(vec2(col_w, nl.size.y));
                let mut p = ui.painter();
                p.opacity = alpha;
                p.text(nr.min, &nl, theme::TEXT_FAINT);
            }
        }
    }
}

fn requirements_card(ui: &mut Ui, d: &GameDetail) {
    let req_in = widgets::stagger_appear(ui, Id::new("det-req-in").with(d.appid), 5);
    let min_lines = parse_req_lines(&d.pc_min);
    let rec_lines = parse_req_lines(&d.pc_rec);
    let storage = extract_storage_badge(&min_lines, &rec_lines);

    widgets::glass_box(ui, 22.0, 13.0, |ui| {
        let w = ui.available_width();
        let tl = ui.layout_text("System Requirements", &TextStyle::new(15.0).weight(Weight::Bold));
        let badge_text = storage.as_deref().map(|s| format!("Storage: {s}"));
        let badge_l = badge_text
            .as_deref()
            .map(|t| ui.layout_text(t, &TextStyle::new(11.0).weight(Weight::Semibold)));
        let head_h = badge_l
            .as_ref()
            .map_or(tl.size.y, |b| tl.size.y.max(b.size.y + 8.0));
        let head_r = ui.allocate(vec2(w, head_h));
        {
            let mut p = ui.painter();
            p.opacity = req_in;
            p.text(
                vec2(head_r.min.x, head_r.center().y - tl.size.y * 0.5),
                &tl,
                theme::TEXT_WHITE,
            );
            if let Some(bl) = &badge_l {
                let bw = bl.size.x + 18.0;
                let bh = 22.0;
                let bx = head_r.max.x - bw;
                let by = head_r.center().y - bh * 0.5;
                widgets::paint_pill(
                    &mut p,
                    bx,
                    by,
                    bh,
                    bl,
                    9.0,
                    Corner::Capsule,
                    Color::white(0.06),
                    Color::white(0.14),
                    theme::TEXT_WHITE,
                );
            }
        }
        ui.space(10.0);
        widgets::hairline(ui, w, 0.085 * req_in);
        ui.space(14.0);

        let two_col = !min_lines.is_empty() && !rec_lines.is_empty() && w >= 580.0;
        if two_col {
            let gutter = 28.0;
            let col_w = (w - gutter) * 0.5;
            let start = ui.next_pos();
            let mut left_h = 0.0_f32;
            let mut right_h = 0.0_f32;
            ui.in_rect("det-req-min", rect(start.x, start.y, col_w, 600.0), |ui| {
                ui.spacing = 0.0;
                paint_req_column(ui, "MINIMUM", &min_lines, col_w, req_in);
                left_h = (ui.next_pos().y - start.y).max(0.0);
            });
            ui.in_rect(
                "det-req-rec",
                rect(start.x + col_w + gutter, start.y, col_w, 600.0),
                |ui| {
                    ui.spacing = 0.0;
                    paint_req_column(ui, "RECOMMENDED", &rec_lines, col_w, req_in);
                    right_h = (ui.next_pos().y - start.y).max(0.0);
                },
            );
            let total_h = left_h.max(right_h);
            {
                let mut p = ui.painter();
                p.opacity = req_in;
                p.fill(
                    rect(start.x + col_w + gutter * 0.5, start.y, 1.0, total_h),
                    0.0,
                    Color::white(0.075),
                );
            }
            ui.allocate(vec2(w, total_h));
        } else {
            if !min_lines.is_empty() {
                paint_req_column(ui, "MINIMUM", &min_lines, w, req_in);
            }
            if !min_lines.is_empty() && !rec_lines.is_empty() {
                ui.space(14.0);
                widgets::hairline(ui, w, 0.065 * req_in);
                ui.space(14.0);
            }
            if !rec_lines.is_empty() {
                paint_req_column(ui, "RECOMMENDED", &rec_lines, w, req_in);
            }
        }
    });
}