
use rust_glass::Painter;
use rust_glass::context::Cursor;
use rust_glass::paint::Feather;
use rust_glass::prelude::*;

use crate::app::{APP_VERSION, Img, SteamBro, View};
use crate::net;
use crate::store;
use crate::theme;
use crate::ui::widgets::{self, BtnVariant};

pub const TOPBAR_H: f32 = 58.0;

pub fn topbar(app: &mut SteamBro, ctx: &mut Context, bar: Rect) {
    let show_back = app.is_search_mode || matches!(app.view, View::Detail(_));
    let has_query = !app.query.trim().is_empty();

    let layer = ctx.layer(Id::new("topbar-layer"), Order::Bar);
    let mut ui = Ui::new(ctx, layer, Id::new("topbar-ui"), bar);
    ui.spacing = 0.0;

    let _ = ui.glass(Id::new("topbar-glass"), bar, Corner::Radius(0.0), theme::TOPBAR, true);
    {
        let mut p = ui.painter();
        p.fill(bar, 0.0, Color::rgba(10.0 / 255.0, 13.0 / 255.0, 21.0 / 255.0, 0.62));
        p.fill(
            rect(bar.min.x, bar.max.y - 1.0, bar.width(), 1.0),
            0.0,
            Color::rgba(1.0, 1.0, 1.0, 0.085),
        );
    }

    let cy = bar.center().y;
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
        Tuning::SMOOTH,
    );
    {
        let label = ui.layout_text("SteamBro", &TextStyle::new(13.5).weight(Weight::Bold));
        let mut p = ui.painter();
        if bhov > 0.01 {
            p.fill(brand_rect, Corner::Radius(9.0), Color::white(0.07 * bhov));
            p.stroke(
                brand_rect.shrink(0.5),
                Corner::Radius(9.0),
                1.0,
                theme::ACCENT.alpha(0.35 * bhov),
            );
        }
        let icon_r = rect(brand_rect.min.x + 9.0, cy - 11.0, 22.0, 22.0);
        widgets::paint_logo(&mut p, icon_r);
        p.text(
            vec2(icon_r.max.x + 8.0, cy - label.size.y * 0.5),
            &label,
            theme::TEXT_WHITE,
        );
        p.icon(
            vec2(brand_rect.max.x - 14.0, cy),
            12.0,
            Icon::ChevronDown,
            theme::TEXT_DIM.lerp(theme::ACCENT, bhov),
        );
    }
    if brand_resp.clicked() {
        app.menu_open = !app.menu_open;
        app.profile_menu_open = false;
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
            theme::ACCENT.alpha(0.14),
            Color::TRANSPARENT,
            theme::ACCENT_BRIGHT,
        );
    }
    x += ver_w + 10.0;

    if show_back {
        ui.painter().fill(
            rect(x, cy - 9.0, 1.0, 18.0),
            0.0,
            Color::rgba(1.0, 1.0, 1.0, 0.11),
        );
        x += 11.0;
        let br = rect(x, cy - 16.0, 76.0, 32.0);
        if widgets::glass_button(
            &mut ui,
            "top-back",
            br,
            "Back",
            Some(Icon::ChevronLeft),
            BtnVariant::Ghost,
            8.0,
            true,
        )
        .clicked()
        {
            app.return_home();
        }
    }

    let btn_w = 70.0;
    let total_w = 500.0_f32.min((bar.width() - 480.0).max(250.0));
    let search_w = (total_w - btn_w - 6.0).max(160.0);
    let group_r = Rect::from_center_size(vec2(bar.center().x, cy), vec2(total_w, 34.0));
    let input_r = rect(group_r.min.x, cy - 17.0, search_w, 34.0);
    let _ = ui.in_rect("top-search-edit", input_r, |ui| {
        ui.add(
            TextEdit::new(&mut app.query)
                .hint("Search Steam Store or enter App ID…")
                .width(search_w)
                .search(),
        )
    });

    if has_query {
        let cr = Rect::from_center_size(vec2(input_r.max.x - 17.0, cy), vec2(19.0, 19.0));
        let cid = ui.make_id("search-clear");
        let cresp = ui.interact(cid, cr, Sense::Click);
        if cresp.hovered {
            ui.ctx.cursor = Cursor::Pointer;
        }
        let chov = ui.ctx.animate(cid.with("h"), if cresp.hovered { 1.0 } else { 0.0 }, Tuning::SMOOTH);
        {
            let mut p = ui.painter();
            p.fill(cr, Corner::Capsule, Color::white(0.08 + 0.12 * chov));
            p.icon(cr.center(), 9.5, Icon::Close, theme::TEXT_DIM.lerp(theme::TEXT, chov));
        }
        if cresp.clicked() {
            app.clear_search();
        }
    }

    let sbtn_r = rect(input_r.max.x + 6.0, cy - 15.0, btn_w, 30.0);
    if widgets::glass_button(
        &mut ui,
        "top-search-btn",
        sbtn_r,
        "Search",
        None,
        BtnVariant::SearchSubmit,
        15.0,
        true,
    )
    .clicked()
    {
        let term = app.query.clone();
        app.submit_search(&term);
    }

    let close_r = rect(bar.max.x - 12.0 - 30.0, cy - 15.0, 30.0, 30.0);
    let cid = ui.make_id("top-close");
    let close_resp = ui.interact(cid, close_r, Sense::Click).on_hover_text(&mut ui, "Exit SteamBro");
    if close_resp.hovered {
        ui.ctx.cursor = Cursor::Pointer;
    }
    let chov = ui.ctx.animate(cid.with("h"), if close_resp.hovered { 1.0 } else { 0.0 }, Tuning::SMOOTH);
    {
        let mut p = ui.painter();
        p.fill(close_r, Corner::Capsule, Color::white(0.05).lerp(theme::DANGER.alpha(0.32), chov));
        p.stroke(
            close_r.shrink(0.5),
            Corner::Capsule,
            1.0,
            Color::rgba(0.72, 0.86, 1.0, 0.10).lerp(theme::DANGER_BRIGHT.alpha(0.55), chov),
        );
        p.icon(
            close_r.center(),
            11.5,
            Icon::Close,
            theme::TEXT_DIM.lerp(theme::DANGER_SOFT, chov),
        );
    }
    if close_resp.clicked() {
        std::process::exit(0);
    }

    // Steam profile chip (avatar + persona name) with account switcher.
    let active = app.active_account().cloned();
    let profile_name = active
        .as_ref()
        .map(|a| a.display_name().to_string())
        .unwrap_or_else(|| "Not signed in".to_string());
    let avatar_img = active
        .as_ref()
        .and_then(|a| app.avatar_img_for(&a.steamid64));

    let chip_right = close_r.min.x - 10.0;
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
        Tuning::SMOOTH,
    );
    {
        let mut mat = theme::CONTROL;
        mat.shadow = 0.18;
        mat.tint = Some(Color::rgba(0.055, 0.071, 0.114, 0.70));
        let _ = ui.glass(pid.with("g"), chip_r, Corner::Capsule, mat, false);
    }
    {
        let mut p = ui.painter();
        p.gradient(
            chip_r,
            Corner::Capsule,
            Color::rgba(0.071, 0.086, 0.133, 0.72).lerp(Color::rgba(0.110, 0.118, 0.196, 0.90), phov),
            Color::rgba(0.047, 0.059, 0.094, 0.78).lerp(Color::rgba(0.078, 0.086, 0.149, 0.92), phov),
            vec2(1.0, 1.0),
        );
        p.stroke(
            chip_r.shrink(0.5),
            Corner::Capsule,
            1.0,
            Color::rgba(1.0, 1.0, 1.0, 0.14).lerp(theme::ACCENT.alpha(0.70), phov),
        );
        let av_r = rect(chip_r.min.x + 4.0, cy - 13.0, 26.0, 26.0);
        paint_avatar(&mut p, av_r, avatar_img);
        if !name_txt.is_empty() {
            let name_color = if active.is_some() {
                theme::TEXT_SOFT.lerp(theme::TEXT, phov)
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
            vec2(chip_r.max.x - 13.0, cy),
            11.0,
            if app.profile_menu_open { Icon::ChevronUp } else { Icon::ChevronDown },
            theme::TEXT_DIM.lerp(theme::ACCENT_BRIGHT, phov),
        );
    }
    if presp.clicked() {
        app.profile_menu_open = !app.profile_menu_open;
        app.menu_open = false;
    }

    let _ = x;
}

fn paint_avatar(p: &mut Painter, r: Rect, img: Option<Img>) {
    let mask = p.add_mask(r, Corner::Capsule, false, Feather::default());
    p.with_mask(mask, |p| match img {
        Some(i) if i.w > 0 && i.h > 0 => {
            let uv = theme::cover_uv_px(i.w, i.h, r.width(), r.height());
            p.image(r, Corner::Capsule, i.id, uv, Color::WHITE);
        }
        _ => {
            p.gradient(r, Corner::Capsule, theme::ACCENT, theme::ACCENT_DEEP, vec2(0.2, 1.0));
            p.icon(r.center(), r.width() * 0.58, Icon::User, Color::white(0.92));
        }
    });
    p.stroke(r.shrink(0.5), Corner::Capsule, 1.0, Color::rgba(1.0, 1.0, 1.0, 0.22));
}

pub fn brand_menu(app: &mut SteamBro, ctx: &mut Context) {
    if !app.menu_open {
        return;
    }
    let screen = ctx.screen;
    let layer = ctx.layer(Id::new("brand-menu-layer"), Order::Popup);
    let mut ui = Ui::new(ctx, layer, Id::new("brand-menu-ui"), screen);
    ui.spacing = 0.0;

    let scrim = ui.interact(ui.make_id("bm-scrim"), screen, Sense::Click);
    let mut close = scrim.clicked();
    let pop = ui.ctx.animate_bool(Id::new("bm-pop"), true, Tuning::SMOOTH);

    let menu_x = 18.0;
    let menu_y = TOPBAR_H + 4.0 + (1.0 - pop) * 6.0;
    let menu_w = 220.0;
    let menu_h = 222.0;
    let menu_r = rect(menu_x, menu_y, menu_w, menu_h);

    let _ = ui.glass(Id::new("bm-glass"), menu_r, Corner::Radius(12.0), theme::PANEL, true);
    let _ = ui.interact(ui.make_id("bm-block"), menu_r, Sense::Hover);
    {
        let mut p = ui.painter();
        p.opacity = pop;
        p.fill(
            menu_r,
            Corner::Radius(12.0),
            Color::rgba(11.0 / 255.0, 14.0 / 255.0, 22.0 / 255.0, 0.78),
        );
        p.stroke(
            menu_r.shrink(0.5),
            Corner::Radius(12.0),
            1.0,
            Color::rgba(1.0, 1.0, 1.0, 0.14),
        );
    }

    let mut y = menu_y + 8.0;

    if menu_row(
        &mut ui,
        "bm-cracksteam",
        rect(menu_x + 6.0, y, menu_w - 12.0, 34.0),
        "Apply CrackSteam",
        Some(Icon::Flash),
        false,
    ) {
        app.cracksteam_open = true;
        app.profile_menu_open = false;
        close = true;
    }
    y += 38.0;

    ui.painter().fill(rect(menu_x + 12.0, y + 3.0, menu_w - 24.0, 1.0), 0.0, theme::HAIRLINE);
    y += 10.0;

    let steam_label = if app.steam_running { "Restart Steam" } else { "Launch Steam" };
    if menu_row(
        &mut ui,
        "bm-steam",
        rect(menu_x + 6.0, y, menu_w - 12.0, 34.0),
        steam_label,
        Some(Icon::Play),
        false,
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
        rect(menu_x + 6.0, y, menu_w - 12.0, 34.0),
        perf_label,
        Some(Icon::Sliders),
        false,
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
        "bm-settings",
        rect(menu_x + 6.0, y, menu_w - 12.0, 34.0),
        "Settings",
        Some(Icon::Gear),
        false,
    ) {
        app.open_settings();
        close = true;
    }
    y += 38.0;

    ui.painter().fill(rect(menu_x + 12.0, y + 3.0, menu_w - 24.0, 1.0), 0.0, theme::HAIRLINE);
    y += 10.0;

    if menu_row_danger(&mut ui, "bm-exit", rect(menu_x + 6.0, y, menu_w - 12.0, 34.0), "Exit SteamBro") {
        std::process::exit(0);
    }

    if close {
        app.menu_open = false;
    }
}

fn menu_row(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash,
    r: Rect,
    label: &str,
    icon: Option<Icon>,
    has_sub: bool,
) -> bool {
    let id = ui.make_id(id_salt);
    let resp = ui.interact(id, r, Sense::Click);
    if resp.hovered {
        ui.ctx.cursor = Cursor::Pointer;
    }
    let hov = ui.ctx.animate(id.with("h"), if resp.hovered { 1.0 } else { 0.0 }, Tuning::SMOOTH);
    let tl = ui.layout_text(label, &TextStyle::new(12.5).weight(Weight::Medium));
    {
        let mut p = ui.painter();
        if hov > 0.01 {
            p.fill(r, Corner::Radius(8.0), theme::ACCENT.alpha(0.14 * hov));
            p.stroke(r.shrink(0.5), Corner::Radius(8.0), 1.0, theme::ACCENT.alpha(0.32 * hov));
        }
        let mut tx = r.min.x + 12.0;
        if let Some(ic) = icon {
            p.icon(vec2(tx + 7.0, r.center().y), 14.0, ic, theme::TEXT_DIM.lerp(theme::ACCENT_BRIGHT, hov));
            tx += 24.0;
        }
        p.text(vec2(tx, r.center().y - tl.size.y * 0.5), &tl, theme::TEXT_SOFT.lerp(theme::TEXT, hov));
        if has_sub {
            p.icon(vec2(r.max.x - 14.0, r.center().y), 11.0, Icon::ChevronRight, theme::TEXT_FAINT.lerp(theme::ACCENT, hov));
        }
    }
    resp.clicked()
}

fn menu_row_danger(ui: &mut Ui, id_salt: impl std::hash::Hash, r: Rect, label: &str) -> bool {
    let id = ui.make_id(id_salt);
    let resp = ui.interact(id, r, Sense::Click);
    if resp.hovered {
        ui.ctx.cursor = Cursor::Pointer;
    }
    let hov = ui.ctx.animate(id.with("h"), if resp.hovered { 1.0 } else { 0.0 }, Tuning::SMOOTH);
    let tl = ui.layout_text(label, &TextStyle::new(12.5).weight(Weight::Medium));
    {
        let mut p = ui.painter();
        if hov > 0.01 {
            p.fill(r, Corner::Radius(8.0), theme::DANGER.alpha(0.18 * hov));
        }
        p.icon(vec2(r.min.x + 19.0, r.center().y), 13.0, Icon::Close, theme::TEXT_DIM.lerp(theme::DANGER_SOFT, hov));
        p.text(vec2(r.min.x + 36.0, r.center().y - tl.size.y * 0.5), &tl, theme::TEXT_SOFT.lerp(theme::DANGER_SOFT, hov));
    }
    resp.clicked()
}

pub fn profile_menu(app: &mut SteamBro, ctx: &mut Context) {
    if !app.profile_menu_open {
        return;
    }
    let screen = ctx.screen;
    let layer = ctx.layer(Id::new("profile-menu-layer"), Order::Popup);
    let mut ui = Ui::new(ctx, layer, Id::new("profile-menu-ui"), screen);
    ui.spacing = 0.0;

    let scrim = ui.interact(ui.make_id("pfm-scrim"), screen, Sense::Click);
    let mut close = scrim.clicked();
    let pop = ui.ctx.animate_bool(Id::new("pfm-pop"), true, Tuning::SMOOTH);

    let accounts = app.local_accounts.clone();
    let active_id = app.active_steamid.clone();

    let anchor = app.profile_chip_rect.unwrap_or_else(|| {
        rect(screen.max.x - 72.0, 12.0, 44.0, 32.0)
    });
    let panel_w = 272.0;
    let panel_x = (anchor.max.x - panel_w)
        .clamp(8.0, (screen.max.x - panel_w - 8.0).max(8.0));
    let panel_y = TOPBAR_H + 6.0 + (1.0 - pop) * 6.0;
    let header_h = 46.0;
    let footer_h = 46.0;
    let max_panel_h = (screen.max.y - panel_y - 12.0).max(140.0);
    let list_h = (accounts.len().max(1) as f32 * 50.0)
        .clamp(52.0, 260.0)
        .min((max_panel_h - header_h - footer_h - 12.0).max(48.0));
    let panel_h = header_h + list_h + footer_h + 14.0;
    let panel_r = rect(panel_x, panel_y, panel_w, panel_h);

    let _ = ui.glass(Id::new("pfm-glass"), panel_r, Corner::Radius(12.0), theme::PANEL, true);
    let _ = ui.interact(ui.make_id("pfm-block"), panel_r, Sense::Hover);
    {
        let title_l = ui.layout_text("Steam Accounts", &TextStyle::new(12.5).weight(Weight::Bold));
        let count_l = ui.layout_text(
            &format!("{} local", accounts.len()),
            &TextStyle::new(9.5).weight(Weight::Bold),
        );
        let mut p = ui.painter();
        p.opacity = pop;
        p.fill(
            panel_r,
            Corner::Radius(12.0),
            Color::rgba(11.0 / 255.0, 14.0 / 255.0, 22.0 / 255.0, 0.80),
        );
        p.stroke(
            panel_r.shrink(0.5),
            Corner::Radius(12.0),
            1.0,
            Color::rgba(1.0, 1.0, 1.0, 0.14),
        );
        let tx = panel_r.min.x + 14.0;
        let cy = panel_r.min.y + header_h * 0.5 + 2.0;
        p.icon(vec2(tx + 7.0, cy), 14.0, Icon::User, theme::ACCENT_BRIGHT);
        p.text(vec2(tx + 22.0, cy - title_l.size.y * 0.5), &title_l, theme::TEXT);
        if !accounts.is_empty() {
            widgets::paint_pill(
                &mut p,
                panel_r.max.x - 12.0 - count_l.size.x - 14.0,
                cy - 9.0,
                18.0,
                &count_l,
                7.0,
                Corner::Radius(5.0),
                theme::ACCENT.alpha(0.15),
                theme::ACCENT.alpha(0.28),
                theme::ACCENT_BRIGHT,
            );
        }
        p.fill(
            rect(panel_r.min.x + 12.0, panel_r.min.y + header_h - 4.0, panel_w - 24.0, 1.0),
            0.0,
            theme::HAIRLINE,
        );
    }

    let list_r = rect(
        panel_r.min.x + 4.0,
        panel_r.min.y + header_h,
        panel_w - 8.0,
        list_h,
    );
    if accounts.is_empty() {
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
                        let resp = ui.interact(id, r, Sense::Click);
                        if resp.hovered {
                            ui.ctx.cursor = Cursor::Pointer;
                        }
                        let hov = ui.ctx.animate(
                            id.with("h"),
                            if resp.hovered { 1.0 } else { 0.0 },
                            Tuning::SMOOTH,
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
                                p.fill(r, Corner::Radius(9.0), theme::ACCENT.alpha(0.12 + 0.06 * hov));
                                p.stroke(
                                    r.shrink(0.5),
                                    Corner::Radius(9.0),
                                    1.0,
                                    theme::ACCENT.alpha(0.30 + 0.20 * hov),
                                );
                            } else if hov > 0.01 {
                                p.fill(r, Corner::Radius(9.0), theme::ACCENT.alpha(0.12 * hov));
                                p.stroke(
                                    r.shrink(0.5),
                                    Corner::Radius(9.0),
                                    1.0,
                                    theme::ACCENT.alpha(0.26 * hov),
                                );
                            }
                            let av_r = rect(r.min.x + 7.0, r.center().y - 14.0, 28.0, 28.0);
                            paint_avatar(&mut p, av_r, avatar);
                            let tx = av_r.max.x + 9.0;
                            p.text(
                                vec2(tx, r.center().y - 13.0),
                                &name_l,
                                if is_active {
                                    theme::TEXT
                                } else {
                                    theme::TEXT_SOFT.lerp(theme::TEXT, hov)
                                },
                            );
                            p.text(vec2(tx, r.center().y + 2.0), &sub_l, theme::TEXT_DIM);
                            if is_active {
                                p.icon(
                                    vec2(r.max.x - 16.0, r.center().y),
                                    12.0,
                                    Icon::Check,
                                    theme::ACCENT_BRIGHT,
                                );
                            } else {
                                p.icon(
                                    vec2(r.max.x - 16.0, r.center().y),
                                    12.0,
                                    Icon::ChevronsUpDown,
                                    theme::TEXT_FAINT.lerp(theme::ACCENT_BRIGHT, hov),
                                );
                            }
                        }
                        if resp.clicked() {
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

    let foot_y = panel_r.max.y - footer_h - 4.0;
    let btn_w = (panel_w - 24.0 - 8.0) * 0.5;
    let refresh_r = rect(panel_r.min.x + 12.0, foot_y + 4.0, btn_w, 32.0);
    let profile_r = rect(refresh_r.max.x + 8.0, foot_y + 4.0, btn_w, 32.0);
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

    if close {
        app.profile_menu_open = false;
    }
}

pub fn cracksteam_modal(app: &mut SteamBro, ctx: &mut Context) {
    if !app.cracksteam_open {
        return;
    }
    let screen = ctx.screen;
    let layer = ctx.layer(Id::new("cracksteam-modal-layer"), Order::Modal);
    let mut ui = Ui::new(ctx, layer, Id::new("cracksteam-modal-ui"), screen);
    ui.spacing = 0.0;

    let scrim = ui.interact(ui.make_id("csm-scrim"), screen, Sense::Click);
    let pop = ui.ctx.animate_bool(Id::new("csm-pop"), true, Tuning::SMOOTH);
    ui.painter().fill(screen, 0.0, Color::rgba(6.0 / 255.0, 8.0 / 255.0, 14.0 / 255.0, 0.58 * pop));
    let mut close = scrim.clicked() && !app.cracksteam_busy;

    let done = app.cracksteam_result.is_some();
    let failed = matches!(app.cracksteam_result, Some(Err(_)));
    let show_bar = app.cracksteam_busy || done;

    let card_w = 440.0;
    let body_text = if show_bar {
        app.cracksteam_label.clone()
    } else {
        "Downloads and SHA256-verifies the Crack Steam installer, then runs it: closes Steam, installs the loader, and starts Steam back up.".to_string()
    };
    let head_text = if failed { "Something went wrong" } else if done { "CrackSteam is now finally added" } else { "Replace the Steam loader" };
    let title_l = ui.layout_text("Apply CrackSteam", &TextStyle::new(14.0).weight(Weight::Bold));
    let badge_text = if failed { "FAILED" } else if done { "DONE" } else if app.cracksteam_busy { "WORKING" } else { "READY" };
    let badge_l = ui.layout_text(badge_text, &TextStyle::new(9.0).weight(Weight::Bold));
    let head_l = ui.layout_text(head_text, &TextStyle::new(17.0).weight(Weight::Bold).wrap(card_w - 86.0));
    let msg_wrap_w = card_w - 40.0 - 46.0 - 20.0;
    let msg_measure = ui.layout_text(&body_text, &TextStyle::new(12.0).wrap(msg_wrap_w));

    let bar_reserve = if show_bar { 24.0 } else { 12.0 };
    let desired_box_h = 14.0 + head_l.size.y + 8.0 + msg_measure.size.y + bar_reserve;
    let max_card_h = (screen.height() - 80.0).max(224.0).min(460.0);
    let card_h = (desired_box_h + 122.0).clamp(224.0, max_card_h);

    let card_r = {
        let base = Rect::from_center_size(screen.center(), vec2(card_w, card_h));
        Rect::from_center_size(base.center(), base.size() * (0.94 + 0.06 * pop))
    };
    let _ = ui.glass(Id::new("csm-glass"), card_r, Corner::Radius(13.0), theme::PANEL, true);
    let _ = ui.interact(ui.make_id("csm-block"), card_r, Sense::Hover);

    let box_r = rect(card_r.min.x + 20.0, card_r.min.y + 62.0, card_r.width() - 40.0, card_r.height() - 122.0);
    let tx = box_r.min.x + 46.0;
    let log_top = box_r.min.y + 14.0 + head_l.size.y + 8.0;
    let log_bottom = box_r.max.y - bar_reserve;
    let log_r = rect(tx, log_top, (box_r.max.x - 12.0 - tx).max(10.0), (log_bottom - log_top).max(10.0));

    let badge_color = if failed { theme::DANGER } else { theme::ACCENT_BRIGHT };
    {
        let mut p = ui.painter();
        p.opacity = pop;
        p.gradient(
            card_r,
            Corner::Radius(13.0),
            Color::rgba(16.0 / 255.0, 18.0 / 255.0, 26.0 / 255.0, 0.68),
            Color::rgba(8.0 / 255.0, 9.0 / 255.0, 13.0 / 255.0, 0.74),
            vec2(0.0, 1.0),
        );
        p.stroke(card_r.shrink(0.5), Corner::Radius(13.0), 1.0, Color::rgba(1.0, 1.0, 1.0, 0.14));

        let logo_r = rect(card_r.min.x + 20.0, card_r.min.y + 15.0, 22.0, 22.0);
        widgets::paint_logo(&mut p, logo_r);
        p.text(vec2(logo_r.max.x + 10.0, logo_r.center().y - title_l.size.y * 0.5), &title_l, theme::TEXT);
        widgets::paint_pill(
            &mut p,
            logo_r.max.x + 10.0 + title_l.size.x + 10.0,
            logo_r.center().y - 9.0,
            18.0,
            &badge_l,
            6.0,
            Corner::Radius(4.0),
            badge_color.alpha(0.15),
            badge_color.alpha(0.30),
            badge_color,
        );

        p.fill(rect(card_r.min.x + 20.0, card_r.min.y + 50.0, card_r.width() - 40.0, 1.0), 0.0, theme::HAIRLINE);

        p.fill(box_r, Corner::Radius(9.0), Color::rgba(11.0 / 255.0, 14.0 / 255.0, 22.0 / 255.0, 0.80));
        p.stroke(box_r.shrink(0.5), Corner::Radius(9.0), 1.0, Color::rgba(1.0, 1.0, 1.0, 0.08));
        p.icon(vec2(box_r.min.x + 22.0, box_r.min.y + 24.0), 22.0, Icon::Flash, badge_color);
        p.text(vec2(tx, box_r.min.y + 14.0), &head_l, if failed { theme::DANGER } else { theme::ACCENT_BRIGHT });

        if show_bar {
            let bar_r = rect(box_r.min.x + 20.0, box_r.max.y - 16.0, box_r.width() - 40.0, 6.0);
            let total = net::CRACKSTEAM_TOTAL_STEPS as f32;
            let frac = (app.cracksteam_step as f32 / total).clamp(0.0, 1.0);
            p.fill(bar_r, Corner::Capsule, Color::rgba(1.0, 1.0, 1.0, 0.08));
            if frac > 0.0 {
                let fill_r = rect(bar_r.min.x, bar_r.min.y, bar_r.width() * frac, bar_r.height());
                p.fill(fill_r, Corner::Capsule, if failed { theme::DANGER } else { badge_color });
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

    let xr = rect(card_r.max.x - 18.0 - 24.0, card_r.min.y + 14.0, 24.0, 24.0);
    if widgets::glass_button(&mut ui, "csm-x", xr, "", Some(Icon::Close), BtnVariant::UtilIcon, 6.0, true).clicked() && !app.cracksteam_busy {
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
    } else if done {
        let ok_r = rect(card_r.max.x - 20.0 - 82.0, card_r.max.y - 16.0 - 34.0, 82.0, 34.0);
        if widgets::glass_button(&mut ui, "csm-ok", ok_r, "Close", None, BtnVariant::Primary, 8.0, true).clicked() {
            close = true;
        }
    }

    if close {
        app.cracksteam_open = false;
        app.cracksteam_result = None;
    }
}

pub fn api_key_modal(app: &mut SteamBro, ctx: &mut Context) {
    if !app.api_key_open {
        return;
    }
    let screen = ctx.screen;
    let layer = ctx.layer(Id::new("apikey-modal-layer"), Order::Modal);
    let mut ui = Ui::new(ctx, layer, Id::new("apikey-modal-ui"), screen);
    ui.spacing = 0.0;

    let scrim = ui.interact(ui.make_id("akm-scrim"), screen, Sense::Click);
    let pop = ui.ctx.animate_bool(Id::new("akm-pop"), true, Tuning::SMOOTH);
    ui.painter().fill(screen, 0.0, Color::rgba(6.0 / 255.0, 8.0 / 255.0, 14.0 / 255.0, 0.58 * pop));
    let mut close = scrim.clicked();

    let card_r = {
        let base = Rect::from_center_size(screen.center(), vec2(440.0, 268.0));
        Rect::from_center_size(base.center(), base.size() * (0.94 + 0.06 * pop))
    };
    let _ = ui.glass(Id::new("akm-glass"), card_r, Corner::Radius(13.0), theme::PANEL, true);
    let _ = ui.interact(ui.make_id("akm-block"), card_r, Sense::Hover);

    let title_l = ui.layout_text("Add API Key", &TextStyle::new(14.0).weight(Weight::Bold));
    let msg_style = TextStyle::new(12.0).wrap(card_r.width() - 64.0);
    let msg_l = ui.layout_text(
        "Paste the API key Vesper gave you. It unlocks downloading tickets for games that need to run on real online servers.",
        &msg_style,
    );

    {
        let mut p = ui.painter();
        p.opacity = pop;
        p.gradient(
            card_r,
            Corner::Radius(13.0),
            Color::rgba(16.0 / 255.0, 18.0 / 255.0, 26.0 / 255.0, 0.68),
            Color::rgba(8.0 / 255.0, 9.0 / 255.0, 13.0 / 255.0, 0.74),
            vec2(0.0, 1.0),
        );
        p.stroke(card_r.shrink(0.5), Corner::Radius(13.0), 1.0, Color::rgba(1.0, 1.0, 1.0, 0.14));

        let logo_r = rect(card_r.min.x + 20.0, card_r.min.y + 15.0, 22.0, 22.0);
        widgets::paint_logo(&mut p, logo_r);
        p.text(vec2(logo_r.max.x + 10.0, logo_r.center().y - title_l.size.y * 0.5), &title_l, theme::TEXT);

        p.fill(rect(card_r.min.x + 20.0, card_r.min.y + 50.0, card_r.width() - 40.0, 1.0), 0.0, theme::HAIRLINE);
        p.text(vec2(card_r.min.x + 20.0, card_r.min.y + 62.0), &msg_l, theme::TEXT_DIM);
    }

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

    let buy_l = ui.layout_text("Buy an API key: discord.gg/vhemXahBXM", &TextStyle::new(11.5).weight(Weight::Medium));
    let buy_r = rect(card_r.min.x + 20.0, card_r.min.y + 168.0, buy_l.size.x + 8.0, buy_l.size.y + 6.0);
    let buy_resp = ui.interact(ui.make_id("akm-buy-link"), buy_r, Sense::Click);
    if buy_resp.hovered {
        ui.ctx.cursor = Cursor::Pointer;
    }
    if buy_resp.clicked() {
        app.open_buy_key_link(ui.ctx);
    }
    ui.painter().text(vec2(buy_r.min.x, buy_r.min.y + 3.0), &buy_l, if buy_resp.hovered { theme::ACCENT_BRIGHT } else { theme::ACCENT });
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

    if close {
        app.api_key_open = false;
    }
}

