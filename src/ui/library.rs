use rust_glass::context::Cursor;
use rust_glass::paint::Feather;
use rust_glass::prelude::*;

use crate::app::{CAPSULE_W, HERO_W, LibraryFilter, SteamBro};
use crate::paws_config::{LibraryGame, format_disk_size};
use crate::theme;
use crate::ui::widgets::{self, BtnVariant};

pub fn library_view(app: &mut SteamBro, ui: &mut Ui) {
    ui.spacing = 0.0;
    let total_r = ui.available();
    let pad_top = 18.0;
    let pad_side = 4.0;
    let rail_w = 296.0_f32.min((total_r.width() * 0.27).max(240.0));
    let gap = 20.0;

    let inner_x = total_r.min.x + pad_side;
    let inner_y = total_r.min.y + pad_top;
    let inner_w = (total_r.width() - pad_side * 2.0).max(520.0);
    let inner_h = (total_r.height() - pad_top - 12.0).max(300.0);

    let main_w = (inner_w - rail_w - gap).max(320.0);
    let main_r = rect(inner_x, inner_y, main_w, inner_h);
    let rail_r = rect(inner_x + main_w + gap, inner_y, rail_w, inner_h);

    let games = app.library_games.clone();
    let total_games = games.len();
    let installed_count = games.iter().filter(|g| g.installed).count();
    let config_count = games.iter().filter(|g| g.in_config).count();
    let total_bytes: u64 = games.iter().map(|g| g.size_on_disk).sum();
    let total_gb = total_bytes as f64 / (1024.0 * 1024.0 * 1024.0);

    let query = app.library_search.trim().to_ascii_lowercase();
    let filtered: Vec<LibraryGame> = games
        .iter()
        .filter(|g| match app.library_filter {
            LibraryFilter::All => true,
            LibraryFilter::Installed => g.installed,
            LibraryFilter::Config => g.in_config,
        })
        .filter(|g| {
            if query.is_empty() {
                true
            } else {
                g.name.to_ascii_lowercase().contains(&query)
                    || g.appid.to_string().contains(&query)
            }
        })
        .cloned()
        .collect();

    let selected = app
        .library_selected
        .and_then(|id| games.iter().find(|g| g.appid == id).cloned())
        .or_else(|| filtered.first().cloned())
        .or_else(|| games.first().cloned());

    let profile_name = app
        .active_account()
        .map(|a| a.display_name().to_string())
        .unwrap_or_else(|| "Player".to_string());

    // ── Left main pane ────────────────────────────────────────────────────
    ui.in_rect(Id::new("lib-main-pane"), main_r, |ui| {
        ScrollArea::new()
            .id("lib-main-scroll")
            .insets(2.0, 14.0)
            .show(ui, |ui| {
                ui.spacing = 0.0;
                let w = ui.available_width();

                render_greeting_header(
                    ui,
                    w,
                    &profile_name,
                    total_games,
                    installed_count,
                    total_gb,
                );
                ui.space(10.0);
                render_overview_bar(
                    ui,
                    w,
                    total_games,
                    installed_count,
                    config_count,
                    total_gb,
                );
                ui.space(20.0);

                if let Some(hero) = &selected {
                    render_continue_hero(app, ui, w, hero);
                } else {
                    render_empty_library_card(ui, w);
                }

                ui.space(24.0);
                render_poster_grid(app, ui, w, &filtered);
                ui.space(16.0);
            });
    });

    // ── Right sidebar rail ────────────────────────────────────────────────
    render_sidebar(app, ui, rail_r, total_games, &filtered);
}

fn render_greeting_header(
    ui: &mut Ui,
    w: f32,
    profile_name: &str,
    total_games: usize,
    installed_count: usize,
    total_gb: f64,
) {
    let r = ui.allocate(vec2(w, 64.0));
    let greet_l = ui.layout_text("Welcome back,", &TextStyle::new(14.5).weight(Weight::Medium));
    let name_fit = widgets::truncate(ui.ctx, profile_name, 30.0, Weight::Bold, (w - 300.0).max(120.0));
    let name_l = ui.layout_text(&name_fit, &TextStyle::new(30.0).weight(Weight::Bold));

    let stats = [
        ("GAMES", format!("{total_games}")),
        ("INSTALLED", format!("{installed_count}")),
        ("ON DISK, GB", format!("{total_gb:.0}")),
    ];

    let stats_layout: Vec<_> = stats
        .iter()
        .map(|(label, val)| {
            let ll = ui.layout_text(label, &TextStyle::new(9.5).weight(Weight::Bold));
            let vl = ui.layout_text(val, &TextStyle::new(22.0).weight(Weight::Bold));
            (ll, vl)
        })
        .collect();

    let mut p = ui.painter();
    p.text(vec2(r.min.x, r.min.y + 4.0), &greet_l, theme::TEXT_DIM);
    p.text(vec2(r.min.x, r.min.y + 24.0), &name_l, theme::TEXT_WHITE);

    let mut sx = r.max.x;
    for (ll, vl) in stats_layout.iter().rev() {
        let col_w = ll.size.x.max(vl.size.x) + 12.0;
        let cx = sx - col_w;
        p.text(vec2(cx, r.min.y + 18.0), ll, theme::TEXT_DIM);
        p.text(vec2(cx, r.min.y + 32.0), vl, theme::TEXT_WHITE);
        sx = cx - 22.0;
    }
}

fn render_overview_bar(
    ui: &mut Ui,
    w: f32,
    total_games: usize,
    installed_count: usize,
    config_count: usize,
    total_gb: f64,
) {
    let r = ui.allocate(vec2(w, 34.0));
    let bar_h = 8.0;
    let dots_w = 50.0;
    let bar_w = (w - dots_w - 8.0).max(120.0);
    let track_r = rect(r.min.x, r.min.y + 2.0, bar_w, bar_h);

    let cap_txt = format!(
        "{installed_count} installed  ·  {total_gb:.1} GB on disk  ·  {config_count} unlocked in config.yaml"
    );
    let cap_l = ui.layout_text(&cap_txt, &TextStyle::new(11.0).weight(Weight::Medium));

    let mut p = ui.painter();
    p.fill(track_r, Corner::Capsule, Color::white(0.08));

    if total_games > 0 {
        let inst_frac = (installed_count as f32 / total_games as f32).clamp(0.0, 1.0);
        let inst_w = (bar_w * inst_frac).max(if installed_count > 0 { 16.0 } else { 0.0 });
        if inst_w > 0.5 {
            p.gradient(
                rect(track_r.min.x, track_r.min.y, inst_w, bar_h),
                Corner::Capsule,
                theme::TEXT_WHITE,
                theme::SALE_BRIGHT,
                vec2(1.0, 0.0),
            );
        }
        let rem_x = track_r.min.x + inst_w + if inst_w > 0.5 { 3.0 } else { 0.0 };
        let rem_w = (track_r.max.x - rem_x).max(0.0);
        if rem_w > 6.0 && config_count > installed_count {
            p.fill(
                rect(rem_x, track_r.min.y, rem_w, bar_h),
                Corner::Capsule,
                Color::white(0.24),
            );
        }
    }

    // Trailing status dots matching reference bar rhythm
    let dot_y = track_r.center().y;
    let dot_colors = [
        theme::SALE_BRIGHT,
        Color::white(0.55),
        Color::white(0.28),
        Color::white(0.14),
    ];
    for (i, c) in dot_colors.iter().enumerate() {
        let dx = track_r.max.x + 12.0 + i as f32 * 11.0;
        p.fill(
            Rect::from_center_size(vec2(dx, dot_y), Vec2::splat(6.5)),
            Corner::Capsule,
            *c,
        );
    }

    p.text(vec2(r.min.x, r.min.y + 18.0), &cap_l, theme::TEXT_DIM);
}

fn render_continue_hero(app: &mut SteamBro, ui: &mut Ui, w: f32, game: &LibraryGame) {
    let h = 216.0;
    let hero_r = ui.allocate(vec2(w, h));
    let _ = ui.glass(
        Id::new("lib-hero-glass"),
        hero_r,
        Corner::Radius(15.0),
        theme::CARD_GLASS,
        true,
    );

    let bg_img = app.want_image(&game.hero_url, Some(&game.header_url), HERO_W);
    widgets::paint_art_clipped(
        ui,
        ("lib-hero-art", game.appid),
        hero_r,
        hero_r,
        Corner::Radius(15.0),
        bg_img,
        game.appid,
        1.02,
        Vec2::ZERO,
        1.0,
    );

    let eyebrow = if game.installed { "CONTINUE" } else { "SELECTED GAME" };
    let status_txt = if game.installed {
        format!(
            "App ID {}  ·  Installed  ·  {} on disk",
            game.appid,
            format_disk_size(game.size_on_disk)
        )
    } else {
        format!("App ID {}  ·  Unlocked in config.yaml", game.appid)
    };
    let name_fit = widgets::truncate(ui.ctx, &game.name, 26.0, Weight::Bold, (w - 80.0).max(160.0));
    let eye_l = ui.layout_text(eyebrow, &TextStyle::new(10.0).weight(Weight::Bold));
    let title_l = ui.layout_text(&name_fit, &TextStyle::new(26.0).weight(Weight::Bold));
    let meta_l = ui.layout_text(&status_txt, &TextStyle::new(12.2).weight(Weight::Semibold));

    {
        let mut p = ui.painter();
        let mask = p.add_mask(hero_r, 15.0, false, Feather::default());
        p.with_mask(mask, |p| {
            // Uniform full-width scrim (no vertical seam line) + subtle bottom fade for crisp text
            p.fill(hero_r, 0.0, Color::rgba(0.02, 0.02, 0.025, 0.48));
            p.gradient(
                Rect::from_min_size(
                    vec2(hero_r.min.x, hero_r.max.y - h * 0.58),
                    vec2(hero_r.width(), h * 0.58),
                ),
                0.0,
                Color::rgba(0.0, 0.0, 0.0, 0.0),
                Color::rgba(0.0, 0.0, 0.0, 0.86),
                vec2(0.0, 1.0),
            );
            p.fill(
                rect(hero_r.min.x + 18.0, hero_r.min.y + 1.2, hero_r.width() - 36.0, 1.0),
                Corner::Radius(0.5),
                Color::white(0.14),
            );
        });
        p.stroke(hero_r.shrink(0.5), Corner::Radius(15.0), 1.0, Color::white(0.13));

        p.text(
            vec2(hero_r.min.x + 26.0, hero_r.min.y + 24.0),
            &eye_l,
            theme::TEXT_SOFT,
        );
        p.text(
            vec2(hero_r.min.x + 26.0, hero_r.min.y + 62.0),
            &title_l,
            theme::TEXT_WHITE,
        );
        p.text(
            vec2(hero_r.min.x + 26.0, hero_r.min.y + 106.0),
            &meta_l,
            theme::TEXT_SOFT,
        );
    }

    let by = hero_r.max.y - 62.0;
    let play_r = rect(hero_r.min.x + 26.0, by, 118.0, 38.0);
    let play_label = if game.installed { "Play" } else { "Install" };
    let play_icon = if game.installed { Icon::Play } else { Icon::Download };
    if widgets::glass_button(
        ui,
        ("lib-hero-play", game.appid),
        play_r,
        play_label,
        Some(play_icon),
        BtnVariant::Primary,
        10.0,
        true,
    )
    .clicked()
    {
        app.launch_library_game(ui.ctx, game.appid, game.installed);
    }

    let store_r = rect(play_r.max.x + 10.0, by, 114.0, 38.0);
    if widgets::glass_button(
        ui,
        ("lib-hero-store", game.appid),
        store_r,
        "Store Page",
        None,
        BtnVariant::Ghost,
        10.0,
        true,
    )
    .clicked()
    {
        app.open_detail(game.appid, &game.name);
    }

    if game.in_config {
        let rm_r = rect(store_r.max.x + 10.0, by, 38.0, 38.0);
        if widgets::glass_button(
            ui,
            ("lib-hero-rm", game.appid),
            rm_r,
            "",
            Some(Icon::Trash),
            BtnVariant::DangerGhost,
            10.0,
            app.paws_removing_appid.is_none(),
        )
        .clicked()
        {
            app.remove_game(ui.ctx, game.appid);
        }
    }
}

fn render_empty_library_card(ui: &mut Ui, w: f32) {
    let r = ui.allocate(vec2(w, 168.0));
    let _ = ui.glass(
        Id::new("lib-empty-glass"),
        r,
        Corner::Radius(15.0),
        theme::CARD_GLASS,
        true,
    );
    let t1 = ui.layout_text("Your library is empty", &TextStyle::new(17.0).weight(Weight::Bold));
    let t2 = ui.layout_text(
        "Add games from the Store or install titles in Steam to see them here.",
        &TextStyle::new(12.2),
    );
    let mut p = ui.painter();
    p.stroke(r.shrink(0.5), Corner::Radius(15.0), 1.0, Color::white(0.10));
    p.text(
        vec2(r.center().x - t1.size.x * 0.5, r.center().y - t1.size.y - 4.0),
        &t1,
        theme::TEXT_WHITE,
    );
    p.text(
        vec2(r.center().x - t2.size.x * 0.5, r.center().y + 6.0),
        &t2,
        theme::TEXT_DIM,
    );
}

fn render_poster_grid(app: &mut SteamBro, ui: &mut Ui, w: f32, games: &[LibraryGame]) {
    let hdr_r = ui.allocate(vec2(w, 24.0));
    let lbl = ui.layout_text("RECENTLY ADDED", &TextStyle::new(10.5).weight(Weight::Bold));
    ui.painter().text(vec2(hdr_r.min.x, hdr_r.min.y + 2.0), &lbl, theme::TEXT_DIM);
    ui.space(10.0);

    if games.is_empty() {
        return;
    }

    let cols = if w >= 920.0 {
        5
    } else if w >= 720.0 {
        4
    } else if w >= 520.0 {
        3
    } else {
        2
    };
    let gap = 14.0;
    let old = ui.spacing;
    ui.spacing = gap;
    for chunk in games.chunks(cols) {
        ui.grid(cols, gap, |ui, col| {
            if let Some(g) = chunk.get(col) {
                poster_card(app, ui, g);
            }
        });
    }
    ui.spacing = old;
}

fn poster_card(app: &mut SteamBro, ui: &mut Ui, game: &LibraryGame) {
    let cw = ui.available_width();
    let ch = (cw * 1.38).round().max(150.0);
    let r = ui.allocate(vec2(cw, ch));
    let id = ui.make_id(("lib-poster", game.appid));
    let resp = ui.interact(id, r, Sense::Click);
    if resp.hovered {
        ui.ctx.cursor = Cursor::Pointer;
    }
    let hov = ui.ctx.animate(id.with("h"), if resp.hovered { 1.0 } else { 0.0 }, widgets::snappy());

    let draw_r = Rect::from_center_size(r.center(), r.size() * (1.0 + 0.015 * hov));
    let _ = ui.glass(id.with("g"), draw_r, Corner::Radius(11.0), theme::CARD_GLASS, false);
    let img = app.want_image(&game.poster_url, Some(&game.header_url), CAPSULE_W);
    widgets::paint_art_clipped(
        ui,
        ("lib-poster-art", game.appid),
        draw_r,
        draw_r,
        Corner::Radius(11.0),
        img,
        game.appid,
        1.0 + 0.05 * hov,
        Vec2::ZERO,
        1.0,
    );

    let name_fit = widgets::truncate(ui.ctx, &game.name, 11.8, Weight::Semibold, cw - 18.0);
    let nl = ui.layout_text(&name_fit, &TextStyle::new(11.8).weight(Weight::Semibold));

    {
        let mut p = ui.painter();
        let mask = p.add_mask(draw_r, 11.0, false, Feather::default());
        p.with_mask(mask, |p| {
            p.gradient(
                Rect::from_min_size(
                    vec2(draw_r.min.x, draw_r.max.y - 54.0),
                    vec2(draw_r.width(), 54.0),
                ),
                0.0,
                Color::rgba(0.0, 0.0, 0.0, 0.0),
                Color::rgba(0.0, 0.0, 0.0, 0.88),
                vec2(0.0, 1.0),
            );
        });
        p.stroke(
            draw_r.shrink(0.5),
            Corner::Radius(11.0),
            1.0 + 0.5 * hov,
            Color::white(0.09 + 0.18 * hov),
        );
        if game.installed {
            p.fill(
                Rect::from_center_size(vec2(draw_r.max.x - 12.0, draw_r.min.y + 12.0), Vec2::splat(7.5)),
                Corner::Capsule,
                theme::SALE_BRIGHT,
            );
        }
        p.text(
            vec2(draw_r.min.x + 9.0, draw_r.max.y - nl.size.y - 9.0),
            &nl,
            theme::TEXT_WHITE,
        );
    }

    if resp.clicked() {
        app.library_selected = Some(game.appid);
        app.open_detail(game.appid, &game.name);
    }
}

fn render_sidebar(
    app: &mut SteamBro,
    ui: &mut Ui,
    rail_r: Rect,
    total_games: usize,
    filtered: &[LibraryGame],
) {
    let _ = ui.glass(
        Id::new("lib-rail-glass"),
        rail_r,
        Corner::Radius(14.0),
        theme::CARD_GLASS,
        true,
    );
    {
        let mut p = ui.painter();
        p.fill(rail_r, Corner::Radius(14.0), Color::rgba(0.032, 0.032, 0.038, 0.88));
        p.stroke(rail_r.shrink(0.5), Corner::Radius(14.0), 1.0, Color::white(0.11));
        p.fill(
            rect(rail_r.min.x + 14.0, rail_r.min.y + 1.0, rail_r.width() - 28.0, 1.0),
            Corner::Radius(0.5),
            Color::white(0.14),
        );
    }

    let inner_r = rail_r.shrink(10.0);
    let mut y = inner_r.min.y;
    let rw = inner_r.width();

    // Top "Home" pill + refresh icon
    let refresh_w = 32.0;
    let home_w = (rw - refresh_w - 8.0).max(80.0);
    let home_r = rect(inner_r.min.x, y, home_w, 32.0);
    let refresh_r = rect(home_r.max.x + 8.0, y, refresh_w, 32.0);

    let home_l = ui.layout_text("Home", &TextStyle::new(12.2).weight(Weight::Semibold));
    let cnt_l = ui.layout_text(&format!("{total_games}"), &TextStyle::new(10.0).weight(Weight::Bold).mono());
    let home_resp = ui.interact(ui.make_id("lib-rail-home"), home_r, Sense::Click);
    if home_resp.hovered {
        ui.ctx.cursor = Cursor::Pointer;
    }
    let h_hov = ui.ctx.animate(Id::new("lib-rh-h"), if home_resp.hovered { 1.0 } else { 0.0 }, widgets::snappy());
    {
        let mut p = ui.painter();
        p.fill(home_r, Corner::Radius(8.0), Color::white(0.10 + 0.05 * h_hov));
        p.stroke(home_r.shrink(0.5), Corner::Radius(8.0), 1.0, Color::white(0.16 + 0.08 * h_hov));
        p.text(
            vec2(home_r.min.x + 11.0, home_r.center().y - home_l.size.y * 0.5),
            &home_l,
            theme::TEXT_WHITE,
        );
        let pw = (cnt_l.size.x + 12.0).max(22.0);
        let pr = rect(home_r.max.x - 8.0 - pw, home_r.center().y - 9.0, pw, 18.0);
        p.fill(pr, Corner::Capsule, Color::white(0.12));
        p.text(
            vec2(pr.center().x - cnt_l.size.x * 0.5, pr.center().y - cnt_l.size.y * 0.5),
            &cnt_l,
            theme::TEXT_SOFT,
        );
    }
    if home_resp.clicked() {
        app.library_filter = LibraryFilter::All;
        app.library_search.clear();
        app.library_selected = app.library_games.first().map(|g| g.appid);
    }

    if widgets::glass_button(
        ui,
        "lib-rail-refresh",
        refresh_r,
        "",
        Some(Icon::Sliders),
        BtnVariant::UtilIcon,
        8.0,
        true,
    )
    .clicked()
    {
        app.refresh_library();
        ui.ctx.toast(Some(Icon::Check), "Library refreshed.".to_string());
    }
    y += 40.0;

    // Filter cycle control ("Games and Software" style box)
    let filter_r = rect(inner_r.min.x, y, rw, 30.0);
    let filter_label = match app.library_filter {
        LibraryFilter::All => "All Games",
        LibraryFilter::Installed => "Installed Only",
        LibraryFilter::Config => "Unlocked (Config)",
    };
    if widgets::glass_button(
        ui,
        "lib-rail-filter",
        filter_r,
        filter_label,
        Some(Icon::ChevronDown),
        BtnVariant::Ghost,
        8.0,
        true,
    )
    .clicked()
    {
        app.library_filter = match app.library_filter {
            LibraryFilter::All => LibraryFilter::Installed,
            LibraryFilter::Installed => LibraryFilter::Config,
            LibraryFilter::Config => LibraryFilter::All,
        };
    }
    y += 38.0;

    // Search input
    let search_r = rect(inner_r.min.x, y, rw, 32.0);
    ui.in_rect("lib-rail-search", search_r, |ui| {
        ui.add(
            TextEdit::new(&mut app.library_search)
                .hint("Search by Name")
                .width(rw)
                .search(),
        )
    });
    y += 42.0;

    // Scrollable grouped list
    let list_h = (inner_r.max.y - y).max(80.0);
    let list_r = rect(inner_r.min.x, y, rw, list_h);

    let installed_group: Vec<LibraryGame> = filtered.iter().filter(|g| g.installed).cloned().collect();
    let unlocked_group: Vec<LibraryGame> = filtered.iter().filter(|g| !g.installed).cloned().collect();

    let mut newly_selected: Option<u64> = None;
    ui.in_rect(Id::new("lib-rail-list"), list_r, |ui| {
        ScrollArea::new()
            .id("lib-rail-scroll")
            .insets(2.0, 2.0)
            .bar_inset(1.0)
            .show(ui, |ui| {
                ui.spacing = 0.0;
                let lw = ui.available_width();

                if !installed_group.is_empty() {
                    section_header(ui, lw, "INSTALLED", installed_group.len());
                    for g in &installed_group {
                        if sidebar_row(app, ui, lw, g) {
                            newly_selected = Some(g.appid);
                        }
                    }
                    ui.space(8.0);
                }

                if !unlocked_group.is_empty() {
                    section_header(ui, lw, "UNLOCKED", unlocked_group.len());
                    for g in &unlocked_group {
                        if sidebar_row(app, ui, lw, g) {
                            newly_selected = Some(g.appid);
                        }
                    }
                }

                if installed_group.is_empty() && unlocked_group.is_empty() {
                    let er = ui.allocate(vec2(lw, 48.0));
                    let el = ui.layout_text("No matching games", &TextStyle::new(11.5));
                    ui.painter().text(
                        vec2(er.center().x - el.size.x * 0.5, er.center().y - el.size.y * 0.5),
                        &el,
                        theme::TEXT_FAINT,
                    );
                }
            });
    });

    if let Some(id) = newly_selected {
        app.library_selected = Some(id);
    }
}

fn section_header(ui: &mut Ui, w: f32, label: &str, count: usize) {
    let r = ui.allocate(vec2(w, 22.0));
    let txt = format!("— {label} ({count})");
    let tl = ui.layout_text(&txt, &TextStyle::new(9.5).weight(Weight::Bold));
    ui.painter().text(
        vec2(r.min.x + 6.0, r.center().y - tl.size.y * 0.5),
        &tl,
        theme::TEXT_DIM,
    );
}

fn sidebar_row(app: &mut SteamBro, ui: &mut Ui, w: f32, game: &LibraryGame) -> bool {
    let r = ui.allocate(vec2(w, 32.0));
    let id = ui.make_id(("lib-row", game.appid));
    let resp = ui.interact(id, r, Sense::Click);
    if resp.hovered {
        ui.ctx.cursor = Cursor::Pointer;
    }
    let active = app.library_selected == Some(game.appid);
    let hov = ui.ctx.animate(id.with("h"), if resp.hovered { 1.0 } else { 0.0 }, widgets::snappy());

    let thumb_r = rect(r.min.x + 6.0, r.center().y - 10.0, 20.0, 20.0);
    let img = app.want_image(&game.header_url, None, 120);

    let name_fit = widgets::truncate(ui.ctx, &game.name, 11.8, Weight::Medium, (w - 44.0).max(60.0));
    let nl = ui.layout_text(
        &name_fit,
        &TextStyle::new(11.8).weight(if active { Weight::Semibold } else { Weight::Medium }),
    );

    {
        let mut p = ui.painter();
        if active {
            p.fill(r, Corner::Radius(7.0), Color::white(0.11));
            p.stroke(r.shrink(0.5), Corner::Radius(7.0), 1.0, Color::white(0.16));
        } else if hov > 0.01 {
            p.fill(r, Corner::Radius(7.0), Color::white(0.055 * hov));
        }
        p.fill(thumb_r, Corner::Radius(4.5), Color::white(0.07));
        if let Some(i) = img.filter(|i| i.w > 0 && i.h > 0) {
            let mask = p.add_mask(thumb_r, 4.5, false, Feather::default());
            p.with_mask(mask, |p| {
                let uv = theme::cover_uv_px(i.w, i.h, thumb_r.width(), thumb_r.height());
                p.image(thumb_r, 0.0, i.id, uv, Color::WHITE);
            });
        }
        p.text(
            vec2(thumb_r.max.x + 9.0, r.center().y - nl.size.y * 0.5),
            &nl,
            if active {
                theme::TEXT_WHITE
            } else {
                theme::TEXT_SOFT.lerp(theme::TEXT_WHITE, hov)
            },
        );
        if game.installed {
            p.fill(
                Rect::from_center_size(vec2(r.max.x - 10.0, r.center().y), Vec2::splat(5.5)),
                Corner::Capsule,
                theme::SALE_BRIGHT,
            );
        }
    }

    resp.clicked()
}

