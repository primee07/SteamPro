
use rust_glass::context::Cursor;
use rust_glass::prelude::*;

use crate::app::{APP_VERSION, SteamBro, View};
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
        app.folders_submenu = false;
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

    let min_r = rect(close_r.min.x - 6.0 - 30.0, cy - 15.0, 30.0, 30.0);
    if widgets::glass_button(
        &mut ui,
        "top-min",
        min_r,
        "",
        Some(Icon::Minus),
        BtnVariant::UtilIcon,
        15.0,
        true,
    )
    .on_hover_text(&mut ui, "Minimize")
    .clicked()
    {
        app.minimize_window();
    }

    ui.painter().fill(
        rect(min_r.min.x - 8.0, cy - 8.0, 1.0, 16.0),
        0.0,
        Color::rgba(0.72, 0.86, 1.0, 0.12),
    );

    let folder_r = rect(min_r.min.x - 16.0 - 30.0, cy - 15.0, 30.0, 30.0);
    if widgets::glass_button(
        &mut ui,
        "top-folder",
        folder_r,
        "",
        Some(Icon::Folder),
        BtnVariant::UtilIcon,
        15.0,
        true,
    )
    .on_hover_text(&mut ui, "Open Steam Lua Folder")
    .clicked()
    {
        app.open_lua_folder(&mut ui.ctx);
    }

    let _ = x;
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
    let menu_h = 258.0;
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

    if menu_row(&mut ui, "bm-profile", rect(menu_x + 6.0, y, menu_w - 12.0, 34.0), "Manage Profile", Some(Icon::User), false) {
        app.profile_open = true;
        close = true;
    }
    y += 38.0;

    ui.painter().fill(rect(menu_x + 12.0, y + 3.0, menu_w - 24.0, 1.0), 0.0, theme::HAIRLINE);
    y += 9.0;

    let steam_label = if app.steam_running { "Restart Steam" } else { "Launch Steam" };
    if menu_row(&mut ui, "bm-steam", rect(menu_x + 6.0, y, menu_w - 12.0, 34.0), steam_label, Some(Icon::Play), false) {
        app.toggle_steam(&mut ui.ctx);
        close = true;
    }
    y += 36.0;

    if menu_row(&mut ui, "bm-folders", rect(menu_x + 6.0, y, menu_w - 12.0, 34.0), "Steam Folders", Some(Icon::Folder), true) {
        app.folders_submenu = !app.folders_submenu;
    }
    let folders_y = y;
    y += 38.0;

    ui.painter().fill(rect(menu_x + 12.0, y + 3.0, menu_w - 24.0, 1.0), 0.0, theme::HAIRLINE);
    y += 9.0;

    if menu_row(&mut ui, "bm-home", rect(menu_x + 6.0, y, menu_w - 12.0, 34.0), "Discover Home", Some(Icon::Grid), false) {
        app.return_home();
        close = true;
    }
    y += 36.0;

    let perf_label = match app.state.performance {
        store::PerfMode::Auto => "Performance: Auto",
        store::PerfMode::On => "Performance: Low power",
        store::PerfMode::Off => "Performance: Full",
    };
    if menu_row(&mut ui, "bm-perf", rect(menu_x + 6.0, y, menu_w - 12.0, 34.0), perf_label, Some(Icon::Sliders), false) {
        app.state.performance = match app.state.performance {
            store::PerfMode::Auto => store::PerfMode::On,
            store::PerfMode::On => store::PerfMode::Off,
            store::PerfMode::Off => store::PerfMode::Auto,
        };
        app.state.save();
    }
    y += 38.0;

    ui.painter().fill(rect(menu_x + 12.0, y + 3.0, menu_w - 24.0, 1.0), 0.0, theme::HAIRLINE);
    y += 9.0;

    if menu_row_danger(&mut ui, "bm-exit", rect(menu_x + 6.0, y, menu_w - 12.0, 34.0), "Exit SteamBro") {
        std::process::exit(0);
    }

    if app.folders_submenu {
        let sub_x = menu_r.max.x + 8.0;
        let sub_y = folders_y - 4.0;
        let sub_w = 216.0;
        let sub_h = 200.0;
        let sub_r = rect(sub_x, sub_y, sub_w, sub_h);
        let _ = ui.glass(Id::new("bm-sub-glass"), sub_r, Corner::Radius(12.0), theme::PANEL, true);
        let _ = ui.interact(ui.make_id("bm-sub-block"), sub_r, Sense::Hover);
        {
            let mut p = ui.painter();
            p.fill(
                sub_r,
                Corner::Radius(12.0),
                Color::rgba(11.0 / 255.0, 14.0 / 255.0, 22.0 / 255.0, 0.80),
            );
            p.stroke(
                sub_r.shrink(0.5),
                Corner::Radius(12.0),
                1.0,
                Color::rgba(1.0, 1.0, 1.0, 0.14),
            );
        }
        let mut sy = sub_y + 8.0;
        if menu_row(&mut ui, "sf-switch", rect(sub_x + 6.0, sy, sub_w - 12.0, 34.0), "Switch Steam Location", Some(Icon::Sliders), false) {
            app.switch_steam_location(&mut ui.ctx);
            close = true;
        }
        sy += 38.0;
        ui.painter().fill(rect(sub_x + 12.0, sy + 2.0, sub_w - 24.0, 1.0), 0.0, theme::HAIRLINE);
        sy += 8.0;
        if menu_row(&mut ui, "sf-root", rect(sub_x + 6.0, sy, sub_w - 12.0, 34.0), "Steam Folder", Some(Icon::Folder), false) {
            app.open_steam_root(&mut ui.ctx);
            close = true;
        }
        sy += 34.0;
        if menu_row(&mut ui, "sf-apps", rect(sub_x + 6.0, sy, sub_w - 12.0, 34.0), "Steam Apps", Some(Icon::Folder), false) {
            app.open_steamapps_folder(&mut ui.ctx);
            close = true;
        }
        sy += 34.0;
        if menu_row(&mut ui, "sf-lua", rect(sub_x + 6.0, sy, sub_w - 12.0, 34.0), "Lua Folder", Some(Icon::Folder), false) {
            app.open_lua_folder(&mut ui.ctx);
            close = true;
        }
        sy += 34.0;
        if menu_row(&mut ui, "sf-man", rect(sub_x + 6.0, sy, sub_w - 12.0, 34.0), "Manifest Folder", Some(Icon::Folder), false) {
            app.open_manifest_folder(&mut ui.ctx);
            close = true;
        }
    }

    if close {
        app.menu_open = false;
        app.folders_submenu = false;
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

pub fn profile_modal(app: &mut SteamBro, ctx: &mut Context) {
    if !app.profile_open {
        return;
    }
    let screen = ctx.screen;
    let layer = ctx.layer(Id::new("profile-modal-layer"), Order::Modal);
    let mut ui = Ui::new(ctx, layer, Id::new("profile-modal-ui"), screen);
    ui.spacing = 0.0;

    let scrim = ui.interact(ui.make_id("pm-scrim"), screen, Sense::Click);
    let pop = ui.ctx.animate_bool(Id::new("pm-pop"), true, Tuning::SMOOTH);
    ui.painter().fill(screen, 0.0, Color::rgba(6.0 / 255.0, 8.0 / 255.0, 14.0 / 255.0, 0.58 * pop));
    let mut close = scrim.clicked();

    let card_r = {
        let base = Rect::from_center_size(screen.center(), vec2(440.0, 224.0));
        Rect::from_center_size(base.center(), base.size() * (0.94 + 0.06 * pop))
    };
    let _ = ui.glass(Id::new("pm-glass"), card_r, Corner::Radius(13.0), theme::PANEL, true);
    let _ = ui.interact(ui.make_id("pm-block"), card_r, Sense::Hover);

    let title_l = ui.layout_text("Manage Profile", &TextStyle::new(14.0).weight(Weight::Bold));
    let badge_l = ui.layout_text("PROFILE", &TextStyle::new(9.5).weight(Weight::Bold));
    let msg_style = TextStyle::new(12.5).wrap(card_r.width() - 64.0);
    let msg = format!(
        "Profile management tools are coming in a future SteamBro update.\n\nActive Steam path:\n{}",
        app.steam_path().display()
    );
    let msg_l = ui.layout_text(&msg, &msg_style);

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
            theme::ACCENT.alpha(0.15),
            theme::ACCENT.alpha(0.30),
            theme::ACCENT,
        );

        p.fill(rect(card_r.min.x + 20.0, card_r.min.y + 50.0, card_r.width() - 40.0, 1.0), 0.0, theme::HAIRLINE);

        let box_r = rect(card_r.min.x + 20.0, card_r.min.y + 62.0, card_r.width() - 40.0, 102.0);
        p.fill(box_r, Corner::Radius(9.0), Color::rgba(11.0 / 255.0, 14.0 / 255.0, 22.0 / 255.0, 0.80));
        p.stroke(box_r.shrink(0.5), Corner::Radius(9.0), 1.0, Color::rgba(1.0, 1.0, 1.0, 0.08));
        p.text(vec2(box_r.min.x + 14.0, box_r.min.y + 14.0), &msg_l, theme::TEXT_DIM);
    }

    let xr = rect(card_r.max.x - 18.0 - 24.0, card_r.min.y + 14.0, 24.0, 24.0);
    if widgets::glass_button(&mut ui, "pm-x", xr, "", Some(Icon::Close), BtnVariant::UtilIcon, 6.0, true).clicked() {
        close = true;
    }
    let ok_r = rect(card_r.max.x - 20.0 - 82.0, card_r.max.y - 16.0 - 34.0, 82.0, 34.0);
    if widgets::glass_button(&mut ui, "pm-ok", ok_r, "Close", None, BtnVariant::Primary, 8.0, true).clicked() {
        close = true;
    }

    if close {
        app.profile_open = false;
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
        let base = Rect::from_center_size(screen.center(), vec2(440.0, 236.0));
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

