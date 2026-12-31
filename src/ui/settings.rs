use rust_glass::context::Cursor;
use rust_glass::prelude::*;

use crate::app::SteamBro;
use crate::theme;
use crate::ui::widgets::{self, BtnVariant};

const TABS: &[(Icon, &str, &str)] = &[
    (Icon::Gear, "General", "Updates, Crack Steam loader & online ticket key"),
    (Icon::Flash, "Unlock", "Control loader behavior, safety gates & Steam features"),
    (Icon::User, "Identity", "Override local persona, email, wallet & online status"),
    (Icon::Link, "Fake App IDs", "Map games to another App ID for online networking"),
    (Icon::Sliders, "Advanced", "Logging verbosity, ticket flags & client diagnostics"),
    (Icon::Check, "Data", "Config sections populated automatically by Add Game"),
];

const UNLOCK_TOGGLES: &[(&'static str, &str, &str, bool)] = &[
    ("UseWhitelist", "Use whitelist", "Restrict unlocking strictly to whitelisted App IDs", false),
    ("FakeOffline", "Fake offline mode", "Report Steam as offline to games and services", false),
    ("SafeMode", "Safe mode (hash gate)", "Verify loader binary hash before initializing", true),
    ("WarnHashMissmatch", "Warn on hash mismatch", "Show a warning prompt when a hash check fails", true),
    ("NotifyInit", "Notify on init", "Display a status notification when the loader starts", true),
    ("API", "Local control API", "Expose local IPC endpoint for external tools", false),
    ("Plugins", "Lua plugins", "Enable loading custom Lua scripts on startup", false),
    ("DisableCloud", "Disable cloud sync", "Prevent Steam Cloud from syncing save data", false),
    ("DisableUpdates", "Disable auto-updates", "Block background Steam client & game updates", false),
];

const DATA_SECTIONS: &[(&'static str, &str)] = &[
    ("AppIds", "Unlocked App IDs"),
    ("AdditionalApps", "Additional apps"),
    ("ManifestIds", "Manifest IDs"),
    ("DecryptionKeys", "Decryption keys"),
    ("AppTokens", "App tokens"),
    ("DlcData", "DLC entries"),
    ("CDKeys", "CD keys"),
    ("DenuvoGames", "Denuvo games"),
    ("FakeAppIds", "Fake app IDs"),
    ("GameTitles", "Game titles"),
    ("SubscriptionTimestamps", "Subscription timestamps"),
    ("DepotBlacklist", "Depot blacklist"),
    ("LaunchOptions", "Launch options"),
    ("SteamIdOverride", "SteamID overrides"),
];

pub fn settings_modal(app: &mut SteamBro, ctx: &mut Context) {
    let pop = ctx.animate_bool(Id::new("set-pop"), app.settings_open, Tuning::SMOOTH);
    if !app.settings_open && pop <= 0.005 {
        return;
    }
    let interactive = app.settings_open;
    let screen = ctx.screen;
    let layer = ctx.layer(Id::new("settings-modal-layer"), Order::Modal);
    let mut ui = Ui::new(ctx, layer, Id::new("settings-modal-ui"), screen);
    ui.spacing = 0.0;

    let mut close = false;
    if interactive {
        let scrim = ui.interact(ui.make_id("set-scrim"), screen, Sense::Click);
        close = scrim.clicked();
    }
    ui.painter().fill(screen, 0.0, Color::rgba(0.0, 0.0, 0.0, 0.74 * pop));

    let card_w = (screen.width() - 56.0).clamp(580.0, 820.0);
    let card_h = (screen.height() - 56.0).clamp(440.0, 610.0);
    let card_r = {
        let base = Rect::from_center_size(
            screen.center() + vec2(0.0, (1.0 - pop) * 14.0),
            vec2(card_w, card_h),
        );
        Rect::from_center_size(base.center(), base.size() * (0.95 + 0.05 * pop))
    };
    let _ = ui.glass(Id::new("set-glass"), card_r, Corner::Radius(15.0), theme::PANEL, true);
    if interactive {
        let _ = ui.interact(ui.make_id("set-block"), card_r, Sense::Hover);
    }

    let tab_key = Id::new("set-active-tab");
    let mut active_tab: usize = ui.ctx.try_get(tab_key).unwrap_or(0).min(TABS.len() - 1);

    let side_w = 206.0;
    let header_h = 64.0;
    let side_r = rect(card_r.min.x, card_r.min.y, side_w, card_r.height());
    let main_x = side_r.max.x;
    let main_w = (card_r.max.x - main_x).max(240.0);

    let enabled_toggles = UNLOCK_TOGGLES
        .iter()
        .filter(|(k, _, _, def)| app.setting_bool(k, *def))
        .count();
    let total_data_rows: usize = DATA_SECTIONS.iter().map(|(sec, _)| app.setting_rows(sec)).sum();

    let title_l = ui.layout_text("Settings", &TextStyle::new(15.5).weight(Weight::Bold));
    let ver_l = ui.layout_text(
        &format!("v{}", crate::app::APP_VERSION),
        &TextStyle::new(10.0).weight(Weight::Semibold).mono(),
    );
    let (_, tab_name, tab_desc) = TABS[active_tab];
    let tab_title_l = ui.layout_text(tab_name, &TextStyle::new(17.0).weight(Weight::Bold));
    let tab_desc_l = ui.layout_text(tab_desc, &TextStyle::new(11.2).weight(Weight::Medium));
    let foot_l = ui.layout_text("Live-synced to config.yaml", &TextStyle::new(10.0).weight(Weight::Medium));

    let tab_start_y = side_r.min.y + header_h + 14.0;
    let tab_h = 40.0;
    let tab_stride = 46.0;
    let slider_y = ui.ctx.animate(
        Id::new("set-tab-slider-y"),
        tab_start_y + active_tab as f32 * tab_stride,
        widgets::snappy(),
    );

    {
        let mut p = ui.painter();
        p.opacity = pop;
        p.gradient(
            card_r,
            Corner::Radius(15.0),
            Color::rgba(0.052, 0.052, 0.060, 0.95),
            Color::rgba(0.020, 0.020, 0.025, 0.98),
            vec2(0.0, 1.0),
        );
        p.fill(
            rect(side_r.min.x + 1.0, side_r.min.y + 1.0, side_w - 1.0, side_r.height() - 2.0),
            Corner::Radius(14.0),
            Color::rgba(0.024, 0.024, 0.028, 0.72),
        );
        p.fill(
            rect(main_x, card_r.min.y + 1.0, 1.0, card_r.height() - 2.0),
            0.0,
            Color::white(0.08),
        );
        p.fill(
            rect(card_r.min.x + 18.0, card_r.min.y + 1.2, (card_r.width() - 36.0).max(0.0), 1.0),
            Corner::Radius(0.5),
            Color::white(0.14),
        );
        p.stroke(card_r.shrink(0.5), Corner::Radius(15.0), 1.0, Color::white(0.14));

        // Sidebar header
        let logo_r = rect(side_r.min.x + 18.0, side_r.min.y + 21.0, 22.0, 22.0);
        p.icon(logo_r.center(), 16.0, Icon::Gear, Color::WHITE);
        p.text(
            vec2(logo_r.max.x + 10.0, logo_r.center().y - title_l.size.y * 0.5),
            &title_l,
            theme::TEXT_WHITE,
        );
        let _ = widgets::paint_pill(
            &mut p,
            side_r.max.x - 14.0 - ver_l.size.x - 12.0,
            logo_r.center().y - 9.0,
            18.0,
            &ver_l,
            6.0,
            Corner::Capsule,
            Color::white(0.07),
            Color::white(0.12),
            theme::TEXT_DIM,
        );
        p.fill(
            rect(side_r.min.x + 14.0, side_r.min.y + header_h, side_w - 28.0, 1.0),
            0.0,
            Color::white(0.07),
        );

        // Sliding active sidebar pill
        let ind_r = rect(side_r.min.x + 12.0, slider_y, side_w - 24.0, tab_h);
        p.fill(ind_r, Corner::Radius(9.5), Color::white(0.10));
        p.stroke(ind_r.shrink(0.5), Corner::Radius(9.5), 1.0, Color::white(0.18));
        p.fill(
            rect(ind_r.min.x + 3.0, ind_r.center().y - 9.0, 2.5, 18.0),
            Corner::Capsule,
            Color::WHITE,
        );

        // Sidebar footer
        p.fill(
            rect(side_r.min.x + 14.0, side_r.max.y - 38.0, side_w - 28.0, 1.0),
            0.0,
            Color::white(0.06),
        );
        p.fill(
            Rect::from_center_size(vec2(side_r.min.x + 21.0, side_r.max.y - 20.0), Vec2::splat(6.0)),
            Corner::Capsule,
            theme::SALE_BRIGHT,
        );
        p.text(
            vec2(side_r.min.x + 30.0, side_r.max.y - 20.0 - foot_l.size.y * 0.5),
            &foot_l,
            theme::TEXT_FAINT,
        );

        // Main pane header
        p.text(vec2(main_x + 24.0, card_r.min.y + 15.0), &tab_title_l, theme::TEXT_WHITE);
        p.text(vec2(main_x + 24.0, card_r.min.y + 39.0), &tab_desc_l, theme::TEXT_DIM);
        p.fill(
            rect(main_x + 20.0, card_r.min.y + header_h, main_w - 40.0, 1.0),
            0.0,
            Color::white(0.08),
        );
    }

    // Sidebar tab buttons
    for (idx, (ic, name, _)) in TABS.iter().enumerate() {
        let tr = rect(side_r.min.x + 12.0, tab_start_y + idx as f32 * tab_stride, side_w - 24.0, tab_h);
        let id = ui.make_id(("set-tab-btn", idx));
        let resp = if interactive {
            let resp = ui.interact(id, tr, Sense::Click);
            if resp.hovered {
                ui.ctx.cursor = Cursor::Pointer;
            }
            Some(resp)
        } else {
            None
        };
        let is_active = idx == active_tab;
        let is_hov = resp.as_ref().is_some_and(|r| r.hovered);
        let hov = ui.ctx.animate(id.with("h"), if is_hov { 1.0 } else { 0.0 }, widgets::snappy());
        let act = ui.ctx.animate(id.with("a"), if is_active { 1.0 } else { 0.0 }, widgets::snappy());
        let nl = ui.layout_text(name, &TextStyle::new(12.5).weight(if is_active { Weight::Semibold } else { Weight::Medium }));

        let badge_txt = match idx {
            1 => Some(format!("{enabled_toggles}")),
            3 if !app.fake_app_ids.is_empty() => Some(format!("{}", app.fake_app_ids.len())),
            5 if total_data_rows > 0 => Some(format!("{total_data_rows}")),
            _ => None,
        };
        let badge_l = badge_txt
            .as_deref()
            .map(|b| ui.layout_text(b, &TextStyle::new(9.5).weight(Weight::Bold).mono()));

        {
            let mut p = ui.painter();
            p.opacity = pop;
            if !is_active && hov > 0.01 {
                p.fill(tr, Corner::Radius(9.5), Color::white(0.05 * hov));
            }
            let shift = 2.0 * hov;
            p.icon(
                vec2(tr.min.x + 21.0 + shift, tr.center().y),
                14.0,
                *ic,
                theme::TEXT_DIM.lerp(Color::WHITE, act.max(hov)),
            );
            p.text(
                vec2(tr.min.x + 38.0 + shift, tr.center().y - nl.size.y * 0.5),
                &nl,
                theme::TEXT_DIM.lerp(theme::TEXT_WHITE, act.max(hov * 0.85)),
            );
            if idx == 0 && app.cracksteam_installed {
                p.fill(
                    Rect::from_center_size(vec2(tr.max.x - 14.0, tr.center().y), Vec2::splat(6.0)),
                    Corner::Capsule,
                    theme::SALE_BRIGHT,
                );
            } else if let Some(bl) = &badge_l {
                let bw = (bl.size.x + 12.0).max(22.0);
                let br = rect(tr.max.x - 8.0 - bw, tr.center().y - 9.0, bw, 18.0);
                p.fill(br, Corner::Capsule, Color::white(if is_active { 0.14 } else { 0.06 }));
                p.text(
                    vec2(br.center().x - bl.size.x * 0.5, br.center().y - bl.size.y * 0.5),
                    bl,
                    if is_active { theme::TEXT_WHITE } else { theme::TEXT_DIM },
                );
            }
        }
        if resp.is_some_and(|r| r.clicked()) && idx != active_tab {
            active_tab = idx;
            ui.ctx.set(tab_key, active_tab);
        }
    }

    if interactive {
        let xr = rect(card_r.max.x - 18.0 - 28.0, card_r.min.y + 18.0, 28.0, 28.0);
        if widgets::glass_button(&mut ui, "set-x", xr, "", Some(Icon::Close), BtnVariant::UtilIcon, 8.0, true).clicked() {
            close = true;
        }
    }

    let tab_fade = widgets::fade_in(&mut ui, Id::new(("set-tab-fade", active_tab)), widgets::snappy()) * pop;
    let body_r = rect(
        main_x + 4.0,
        card_r.min.y + header_h + 2.0,
        main_w - 8.0,
        card_r.height() - header_h - 8.0,
    );
    ui.in_rect(Id::new(("set-body", active_tab)), body_r, |ui| {
        ScrollArea::new()
            .id([
                "settings-scroll-0",
                "settings-scroll-1",
                "settings-scroll-2",
                "settings-scroll-3",
                "settings-scroll-4",
                "settings-scroll-5",
            ][active_tab])
            .insets(16.0, 20.0)
            .bar_inset(2.0)
            .show(ui, |ui| {
                ui.spacing = 0.0;
                let w = ui.available_width();
                match active_tab {
                    0 => render_general_tab(app, ui, w, tab_fade, interactive),
                    1 => render_unlock_tab(app, ui, w, tab_fade, interactive),
                    2 => render_identity_tab(app, ui, w, tab_fade, interactive),
                    3 => render_fake_app_ids_tab(app, ui, w, tab_fade, interactive),
                    4 => render_advanced_tab(app, ui, w, tab_fade, interactive),
                    _ => render_data_tab(app, ui, w, tab_fade, total_data_rows),
                }
                ui.allocate(vec2(w, 6.0));
            });
    });

    if close {
        app.settings_open = false;
    }
}

fn render_general_tab(app: &mut SteamBro, ui: &mut Ui, w: f32, opacity: f32, interactive: bool) {
    const GENERAL_BTN_W: f32 = 138.0;

    if action_card(
        ui,
        "set-card-update",
        w,
        Icon::Download,
        "App Updates",
        &format!("SteamBro v{} — checks AroseEditor/hammer releases.", crate::app::APP_VERSION),
        Some(("RELEASE", Color::white(0.08), theme::TEXT_SOFT)),
        if app.update_checking { "Checking…" } else { "Check Updates" },
        Icon::Download,
        BtnVariant::Ghost,
        GENERAL_BTN_W,
        !app.update_checking,
        opacity,
        interactive,
    ) {
        app.check_for_updates(ui.ctx);
    }
    ui.space(10.0);

    if action_card(
        ui,
        "set-card-enc",
        w,
        Icon::Check,
        "Fix \"Content is encrypted\"",
        "Clears stale depot keys & manifests after a game bundle update.",
        None,
        if app.fixing_content_encrypted { "Fixing…" } else { "Run Fix" },
        Icon::Check,
        BtnVariant::Ghost,
        GENERAL_BTN_W,
        !app.fixing_content_encrypted,
        opacity,
        interactive,
    ) {
        app.fix_content_encrypted(ui.ctx);
    }
    ui.space(10.0);

    if action_card(
        ui,
        "set-card-err54",
        w,
        Icon::Flash,
        "Error Code 54",
        "Auto-checks/installs .NET 8, picks a game .exe, and runs Steamless.",
        None,
        if app.fixing_error54 { "Running…" } else { "Select EXE" },
        Icon::Flash,
        BtnVariant::Ghost,
        GENERAL_BTN_W,
        !app.fixing_error54,
        opacity,
        interactive,
    ) {
        app.fix_error54(ui.ctx);
    }
    ui.space(10.0);

    let installed = app.cracksteam_installed;
    let cs_sub = if app.cracksteam_uninstalling {
        "Removing dwmapi.dll from your Steam folder…"
    } else if installed {
        "Active — dwmapi.dll is present in your Steam folder."
    } else {
        "Not installed — downloads the latest dwmapi.dll into your Steam folder."
    };
    let cs_badge = if installed {
        Some(("INSTALLED", theme::SALE.alpha(0.20), theme::SALE_BRIGHT))
    } else {
        Some(("NOT INSTALLED", Color::white(0.07), theme::TEXT_DIM))
    };
    if action_card(
        ui,
        "set-card-cs",
        w,
        Icon::Flash,
        "Crack Steam Loader",
        cs_sub,
        cs_badge,
        if installed { "Uninstall" } else { "Install" },
        if installed { Icon::Trash } else { Icon::Flash },
        if installed { BtnVariant::DangerGhost } else { BtnVariant::Primary },
        GENERAL_BTN_W,
        !app.cracksteam_uninstalling,
        opacity,
        interactive,
    ) {
        if installed {
            app.uninstall_cracksteam(ui.ctx);
        } else {
            app.settings_open = false;
            app.cracksteam_open = true;
        }
    }
    ui.space(10.0);

    let has_key = app.state.api_key.is_some();
    let key_sub = if has_key {
        "Key stored — fetches online server tickets when adding games."
    } else {
        "No key stored — add a Vesper API key for online tickets."
    };
    let key_badge = if has_key {
        Some(("ACTIVE", theme::SALE.alpha(0.20), theme::SALE_BRIGHT))
    } else {
        Some(("NONE", Color::white(0.07), theme::TEXT_DIM))
    };
    if action_card(
        ui,
        "set-card-key",
        w,
        Icon::Link,
        "Online Tickets API Key",
        key_sub,
        key_badge,
        if has_key { "Manage Key" } else { "Add Key" },
        Icon::Link,
        if has_key { BtnVariant::Ghost } else { BtnVariant::Primary },
        GENERAL_BTN_W,
        true,
        opacity,
        interactive,
    ) {
        app.settings_open = false;
        app.open_api_key_modal();
    }
    ui.space(10.0);

    if action_card(
        ui,
        "set-card-donate",
        w,
        Icon::Plus,
        "Donate Keys",
        "Contribute keys to support the community.",
        None,
        "Donate",
        Icon::Plus,
        BtnVariant::Ghost,
        GENERAL_BTN_W,
        true,
        opacity,
        interactive,
    ) {
        app.open_donate_keys(ui.ctx);
    }
}

fn render_unlock_tab(app: &mut SteamBro, ui: &mut Ui, w: f32, opacity: f32, interactive: bool) {
    group_card(ui, w, UNLOCK_TOGGLES.len() as f32 * 54.0 + 8.0, opacity, |ui, cw| {
        for (i, (key, label, desc, def)) in UNLOCK_TOGGLES.iter().enumerate() {
            bool_row(app, ui, cw, key, label, desc, *def, opacity, interactive, i + 1 < UNLOCK_TOGGLES.len());
        }
    });
}

fn render_identity_tab(app: &mut SteamBro, ui: &mut Ui, w: f32, opacity: f32, interactive: bool) {
    if let Some(dc) = app.state.discord_profile.clone() {
        let av_img = app.discord_avatar_img();
        let card_r = ui.allocate(vec2(w, 86.0));
        let name_txt = widgets::truncate(ui.ctx, dc.display_name(), 13.5, Weight::Bold, (w - 260.0).max(90.0));
        let sub_txt = format!("@{}  ·  {}", dc.username, dc.id);
        let sub_fit = widgets::truncate(ui.ctx, &sub_txt, 11.2, Weight::Regular, (w - 260.0).max(90.0));
        let tl = ui.layout_text(&name_txt, &TextStyle::new(13.5).weight(Weight::Bold));
        let sl = ui.layout_text(&sub_fit, &TextStyle::new(11.2));
        let bl = ui.layout_text("LINKED", &TextStyle::new(9.0).weight(Weight::Bold));
        {
            let mut p = ui.painter();
            p.opacity = opacity;
            p.fill(card_r, Corner::Radius(12.0), Color::rgba(0.052, 0.052, 0.060, 0.88));
            p.stroke(card_r.shrink(0.5), Corner::Radius(12.0), 1.0, Color::white(0.095));
            let av_r = rect(card_r.min.x + 14.0, card_r.center().y - 22.0, 44.0, 44.0);
            crate::ui::topbar::paint_avatar(&mut p, av_r, av_img);
            let tx = av_r.max.x + 12.0;
            p.text(vec2(tx, card_r.min.y + 20.0), &tl, theme::TEXT_WHITE);
            let _ = widgets::paint_pill(
                &mut p,
                tx + tl.size.x + 10.0,
                card_r.min.y + 19.0,
                18.0,
                &bl,
                7.0,
                Corner::Capsule,
                theme::SALE.alpha(0.20),
                theme::SALE_BRIGHT.alpha(0.28),
                theme::SALE_BRIGHT,
            );
            p.text(vec2(tx, card_r.min.y + 46.0), &sl, theme::TEXT_DIM);
        }
        if interactive {
            let unlink_r = rect(card_r.max.x - 14.0 - 86.0, card_r.center().y - 16.0, 86.0, 32.0);
            let relink_r = rect(unlink_r.min.x - 8.0 - 86.0, card_r.center().y - 16.0, 86.0, 32.0);
            if widgets::glass_button(
                ui,
                "set-dc-relink",
                relink_r,
                if app.discord_linking { "Linking…" } else { "Relink" },
                None,
                BtnVariant::Ghost,
                8.0,
                !app.discord_linking,
            )
            .clicked()
            {
                app.link_discord(ui.ctx);
            }
            if widgets::glass_button(
                ui,
                "set-dc-unlink",
                unlink_r,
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
        }
    } else if action_card(
        ui,
        "set-card-discord",
        w,
        Icon::User,
        "Discord Account",
        "Link Discord to fetch your avatar, display name & username.",
        None,
        if app.discord_linking { "Linking…" } else { "Link Discord" },
        Icon::Link,
        BtnVariant::Primary,
        138.0,
        !app.discord_linking,
        opacity,
        interactive,
    ) {
        app.link_discord(ui.ctx);
    }

    ui.space(10.0);

    let items: &[(&'static str, &str, &str, &str, &str)] = &[
        ("FakeName", "Fake persona name", "Display name shown inside games", "", "Display name"),
        ("FakeEmail", "Fake email", "Local email address reported to Steam", "", "user@example.com"),
        ("FakeWalletBalance", "Fake wallet balance", "Simulated Steam wallet amount", "0", "1000000"),
        ("IdleStatus", "Idle status override", "Force idle/online status value", "off", "off"),
    ];
    group_card(ui, w, items.len() as f32 * 58.0 + 8.0, opacity, |ui, cw| {
        for (i, (key, label, desc, def, hint)) in items.iter().enumerate() {
            text_row(app, ui, cw, key, label, desc, def, hint, opacity, interactive, i + 1 < items.len());
        }
    });
}

fn render_fake_app_ids_tab(
    app: &mut SteamBro,
    ui: &mut Ui,
    w: f32,
    opacity: f32,
    interactive: bool,
) {
    let count = app.fake_app_ids.len();
    let banner_r = ui.allocate(vec2(w, 42.0));
    let bl_fit = widgets::truncate(
        ui.ctx,
        "Key 0 maps all unowned games. Convention: 480 (Spacewar).",
        11.6,
        Weight::Medium,
        (w - 126.0).max(80.0),
    );
    let bl = ui.layout_text(&bl_fit, &TextStyle::new(11.6).weight(Weight::Medium));
    let tl = ui.layout_text(
        &format!("{count} mapped"),
        &TextStyle::new(11.0).weight(Weight::Bold).mono(),
    );
    {
        let mut p = ui.painter();
        p.opacity = opacity;
        p.fill(banner_r, Corner::Radius(10.0), Color::white(0.045));
        p.stroke(banner_r.shrink(0.5), Corner::Radius(10.0), 1.0, Color::white(0.09));
        p.text(
            vec2(banner_r.min.x + 14.0, banner_r.center().y - bl.size.y * 0.5),
            &bl,
            theme::TEXT_SOFT,
        );
        let pw = tl.size.x + 18.0;
        let _ = widgets::paint_pill(
            &mut p,
            banner_r.max.x - 10.0 - pw,
            banner_r.center().y - 11.0,
            22.0,
            &tl,
            9.0,
            Corner::Capsule,
            if count > 0 { Color::white(0.10) } else { Color::white(0.05) },
            Color::white(if count > 0 { 0.18 } else { 0.09 }),
            if count > 0 { theme::TEXT_WHITE } else { theme::TEXT_DIM },
        );
    }
    ui.space(12.0);

    // Add / update card
    let mut trigger_add = false;
    let mut fill_480 = false;
    group_card(ui, w, 108.0, opacity, |ui, cw| {
        let row1 = ui.allocate(vec2(cw, 54.0));
        let add_w = 78.0;
        let preset_w = 48.0;
        let gap = 8.0;
        let arrow_w = 18.0;
        let avail_inputs = (cw - 24.0 - add_w - preset_w - arrow_w - gap * 4.0).max(120.0);
        let app_in_w = (avail_inputs * 0.56).floor().max(70.0);
        let fake_in_w = (avail_inputs - app_in_w).max(56.0);

        let app_in_r = rect(row1.min.x + 12.0, row1.center().y - 15.0, app_in_w, 30.0);
        let arrow_x = app_in_r.max.x + gap;
        let fake_in_r = rect(arrow_x + arrow_w + gap, row1.center().y - 15.0, fake_in_w, 30.0);
        let preset_r = rect(fake_in_r.max.x + gap, row1.center().y - 15.0, preset_w, 30.0);
        let add_r = rect(row1.max.x - 12.0 - add_w, row1.center().y - 15.0, add_w, 30.0);

        let arrow_l = ui.layout_text("→", &TextStyle::new(13.0).weight(Weight::Bold));
        {
            let mut p = ui.painter();
            p.opacity = opacity;
            p.text(
                vec2(arrow_x + (arrow_w - arrow_l.size.x) * 0.5, row1.center().y - arrow_l.size.y * 0.5),
                &arrow_l,
                theme::TEXT_DIM,
            );
            p.fill(
                rect(row1.min.x + 12.0, row1.max.y - 1.0, cw - 24.0, 1.0),
                0.0,
                Color::white(0.055),
            );
        }

        if interactive {
            ui.in_rect("fake-app-id-in", app_in_r, |ui| {
                ui.add(
                    TextEdit::new(&mut app.fake_app_id_input)
                        .hint("App ID or 0")
                        .width(app_in_r.width()),
                )
            });
            ui.in_rect("fake-target-id-in", fake_in_r, |ui| {
                ui.add(
                    TextEdit::new(&mut app.fake_target_id_input)
                        .hint("480")
                        .width(fake_in_r.width()),
                )
            });
            if widgets::glass_button(
                ui,
                "fake-preset-480",
                preset_r,
                "480",
                None,
                BtnVariant::Ghost,
                8.0,
                true,
            )
            .clicked()
            {
                fill_480 = true;
            }
            if widgets::glass_button(
                ui,
                "fake-add-btn",
                add_r,
                "Add",
                Some(Icon::Plus),
                BtnVariant::Primary,
                8.0,
                true,
            )
            .clicked()
            {
                trigger_add = true;
            }
        }

        let row2 = ui.allocate(vec2(cw, 46.0));
        let lbl_w = 42.0;
        let note_l = ui.layout_text("Note", &TextStyle::new(11.4).weight(Weight::Medium));
        {
            let mut p = ui.painter();
            p.opacity = opacity;
            p.text(
                vec2(row2.min.x + 12.0, row2.center().y - note_l.size.y * 0.5),
                &note_l,
                theme::TEXT_DIM,
            );
        }
        let note_r = rect(
            row2.min.x + 12.0 + lbl_w,
            row2.center().y - 15.0,
            (cw - 24.0 - lbl_w).max(80.0),
            30.0,
        );
        if interactive {
            ui.in_rect("fake-comment-in", note_r, |ui| {
                ui.add(
                    TextEdit::new(&mut app.fake_app_comment_input)
                        .hint("Optional comment, e.g. game title")
                        .width(note_r.width()),
                )
            });
        }
    });

    if fill_480 {
        app.fake_target_id_input = "480".to_string();
    }
    if trigger_add {
        app.add_fake_app_id(ui.ctx);
    }

    ui.space(12.0);

    // Existing mappings list
    if app.fake_app_ids.is_empty() {
        group_card(ui, w, 92.0, opacity, |ui, cw| {
            let r = ui.allocate(vec2(cw, 84.0));
            let t1 = ui.layout_text(
                "No Fake App ID mappings configured",
                &TextStyle::new(12.5).weight(Weight::Semibold),
            );
            let t2 = ui.layout_text(
                "Add an App ID above or map 0 → 480 for all unowned games.",
                &TextStyle::new(11.0),
            );
            let mut p = ui.painter();
            p.opacity = opacity;
            p.text(
                vec2(r.center().x - t1.size.x * 0.5, r.center().y - t1.size.y - 2.0),
                &t1,
                theme::TEXT_SOFT,
            );
            p.text(
                vec2(r.center().x - t2.size.x * 0.5, r.center().y + 4.0),
                &t2,
                theme::TEXT_DIM,
            );
        });
        return;
    }

    let entries = app.fake_app_ids.clone();
    let mut to_remove: Option<u64> = None;
    let mut to_edit: Option<(u64, u64, String)> = None;

    group_card(ui, w, entries.len() as f32 * 56.0 + 8.0, opacity, |ui, cw| {
        for (i, entry) in entries.iter().enumerate() {
            let row = ui.allocate(vec2(cw, 56.0));
            let r = rect(row.min.x, row.min.y + 2.0, cw, 52.0);
            let id = ui.make_id(("fake-row", entry.app_id));
            let rm_r = rect(r.max.x - 10.0 - 30.0, r.center().y - 15.0, 30.0, 30.0);
            let hit_r = rect(r.min.x, r.min.y, (rm_r.min.x - r.min.x - 6.0).max(40.0), r.height());
            let resp = if interactive {
                let resp = ui.interact(id, hit_r, Sense::Click);
                if resp.hovered {
                    ui.ctx.cursor = Cursor::Pointer;
                }
                Some(resp)
            } else {
                None
            };
            let is_hov = resp.as_ref().is_some_and(|r| r.hovered);
            let hov = ui.ctx.animate(id.with("h"), if is_hov { 1.0 } else { 0.0 }, widgets::snappy());

            let app_label = if entry.app_id == 0 {
                "0 (All unowned)".to_string()
            } else {
                entry.app_id.to_string()
            };
            let fake_label = if entry.fake_app_id == 480 {
                "480 · Spacewar".to_string()
            } else {
                entry.fake_app_id.to_string()
            };
            let sub_raw = entry
                .comment
                .as_deref()
                .filter(|c| !c.is_empty())
                .unwrap_or("Click row to edit mapping");
            let sub_fit = widgets::truncate(
                ui.ctx,
                sub_raw,
                10.8,
                Weight::Regular,
                (rm_r.min.x - r.min.x - 28.0).max(60.0),
            );

            let al = ui.layout_text(&app_label, &TextStyle::new(12.6).weight(Weight::Semibold).mono());
            let arl = ui.layout_text("→", &TextStyle::new(12.0).weight(Weight::Bold));
            let fl = ui.layout_text(&fake_label, &TextStyle::new(10.5).weight(Weight::Bold).mono());
            let sl = ui.layout_text(&sub_fit, &TextStyle::new(10.8));

            {
                let mut p = ui.painter();
                p.opacity = opacity;
                if hov > 0.01 {
                    p.fill(r, Corner::Radius(8.0), Color::white(0.05 * hov));
                }
                p.text(
                    vec2(r.min.x + 12.0, r.min.y + 9.0),
                    &al,
                    theme::TEXT_WHITE,
                );
                let ax = r.min.x + 12.0 + al.size.x + 8.0;
                p.text(vec2(ax, r.min.y + 9.5), &arl, theme::TEXT_DIM);
                let _ = widgets::paint_pill(
                    &mut p,
                    ax + arl.size.x + 8.0,
                    r.min.y + 7.5,
                    19.0,
                    &fl,
                    7.0,
                    Corner::Capsule,
                    Color::white(0.09 + 0.04 * hov),
                    Color::white(0.16 + 0.06 * hov),
                    theme::TEXT_WHITE,
                );
                p.text(vec2(r.min.x + 12.0, r.min.y + 30.0), &sl, theme::TEXT_DIM);

                if i + 1 < entries.len() {
                    p.fill(
                        rect(row.min.x + 12.0, row.max.y - 1.0, cw - 24.0, 1.0),
                        0.0,
                        Color::white(0.055),
                    );
                }
            }

            if resp.is_some_and(|r| r.clicked()) {
                to_edit = Some((
                    entry.app_id,
                    entry.fake_app_id,
                    entry.comment.clone().unwrap_or_default(),
                ));
            }
            if interactive
                && widgets::glass_button(
                    ui,
                    id.with("rm"),
                    rm_r,
                    "",
                    Some(Icon::Trash),
                    BtnVariant::DangerGhost,
                    8.0,
                    true,
                )
                .clicked()
            {
                to_remove = Some(entry.app_id);
            }
        }
    });

    if let Some((aid, fid, cmt)) = to_edit {
        app.fake_app_id_input = aid.to_string();
        app.fake_target_id_input = fid.to_string();
        app.fake_app_comment_input = cmt;
    }
    if let Some(aid) = to_remove {
        app.remove_fake_app_id(ui.ctx, aid);
    }
}

fn render_advanced_tab(app: &mut SteamBro, ui: &mut Ui, w: f32, opacity: f32, interactive: bool) {
    let text_items: &[(&'static str, &str, &str, &str, &str)] = &[
        ("LogLevels", "Log levels", "Comma-separated log filter levels", "", "info,warn"),
        ("SmartTickets", "Smart tickets (hex)", "Hex bitmask for ticket emulation", "0x1", "0x1"),
        ("MaxSchemaTries", "Max schema tries", "Retry count for Steam schema lookups", "10", "10"),
    ];
    group_card(ui, w, text_items.len() as f32 * 58.0 + 8.0, opacity, |ui, cw| {
        for (i, (key, label, desc, def, hint)) in text_items.iter().enumerate() {
            text_row(app, ui, cw, key, label, desc, def, hint, opacity, interactive, i + 1 < text_items.len());
        }
    });
    ui.space(12.0);
    let bool_items: &[(&'static str, &str, &str, bool)] = &[
        ("DumpClientInterfaces", "Dump client interfaces", "Export Steam client interface tables to disk", false),
        ("ExtendedLogging", "Extended logging", "Write verbose loader trace output", false),
    ];
    group_card(ui, w, bool_items.len() as f32 * 54.0 + 8.0, opacity, |ui, cw| {
        for (i, (key, label, desc, def)) in bool_items.iter().enumerate() {
            bool_row(app, ui, cw, key, label, desc, *def, opacity, interactive, i + 1 < bool_items.len());
        }
    });
}

fn render_data_tab(app: &mut SteamBro, ui: &mut Ui, w: f32, opacity: f32, total_rows: usize) {
    let banner_r = ui.allocate(vec2(w, 42.0));
    let bl = ui.layout_text("Total config entries across all sections", &TextStyle::new(12.0).weight(Weight::Medium));
    let tl = ui.layout_text(&format!("{total_rows} entries"), &TextStyle::new(11.0).weight(Weight::Bold).mono());
    {
        let mut p = ui.painter();
        p.opacity = opacity;
        p.fill(banner_r, Corner::Radius(10.0), Color::white(0.045));
        p.stroke(banner_r.shrink(0.5), Corner::Radius(10.0), 1.0, Color::white(0.09));
        p.text(vec2(banner_r.min.x + 14.0, banner_r.center().y - bl.size.y * 0.5), &bl, theme::TEXT_SOFT);
        let pw = tl.size.x + 18.0;
        let _ = widgets::paint_pill(
            &mut p,
            banner_r.max.x - 10.0 - pw,
            banner_r.center().y - 11.0,
            22.0,
            &tl,
            9.0,
            Corner::Capsule,
            Color::white(0.10),
            Color::white(0.18),
            theme::TEXT_WHITE,
        );
    }
    ui.space(12.0);

    let old = ui.spacing;
    ui.spacing = 10.0;
    for chunk in DATA_SECTIONS.chunks(2) {
        ui.grid(2, 10.0, |ui, col| {
            if let Some((sec, label)) = chunk.get(col) {
                data_tile(app, ui, sec, label, opacity);
            }
        });
    }
    ui.spacing = old;
}

fn group_card(ui: &mut Ui, w: f32, h: f32, opacity: f32, f: impl FnOnce(&mut Ui, f32)) {
    let r = ui.allocate(vec2(w, h));
    {
        let mut p = ui.painter();
        p.opacity = opacity;
        p.fill(r, Corner::Radius(12.0), Color::rgba(0.052, 0.052, 0.060, 0.88));
        p.stroke(r.shrink(0.5), Corner::Radius(12.0), 1.0, Color::white(0.085));
    }
    let inner = rect(r.min.x + 6.0, r.min.y + 4.0, (r.width() - 12.0).max(40.0), (r.height() - 8.0).max(10.0));
    let gid = ui.next_id();
    ui.in_rect(gid, inner, |ui| {
        ui.spacing = 0.0;
        f(ui, inner.width());
    });
}

#[allow(clippy::too_many_arguments)]
fn action_card(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash,
    w: f32,
    card_icon: Icon,
    title: &str,
    sub: &str,
    badge: Option<(&str, Color, Color)>,
    btn_label: &str,
    btn_icon: Icon,
    btn_variant: BtnVariant,
    btn_w: f32,
    enabled: bool,
    opacity: f32,
    interactive: bool,
) -> bool {
    let r = ui.allocate(vec2(w, 72.0));
    let id = ui.make_id(id_salt);
    let hover_r = ui.interact(id.with("card-h"), r, Sense::Hover);
    let hov = ui.ctx.animate(id.with("h"), if hover_r.hovered { 1.0 } else { 0.0 }, widgets::snappy());

    let text_x = r.min.x + 56.0;
    let text_max_w = (r.max.x - btn_w - 28.0 - text_x).max(90.0);
    let tl = ui.layout_text(title, &TextStyle::new(13.2).weight(Weight::Semibold));
    let sub_fit = widgets::truncate(ui.ctx, sub, 11.2, Weight::Regular, text_max_w);
    let sl = ui.layout_text(&sub_fit, &TextStyle::new(11.2));
    let bl = badge.map(|(txt, bg, fg)| {
        (ui.layout_text(txt, &TextStyle::new(9.0).weight(Weight::Bold)), bg, fg)
    });

    {
        let mut p = ui.painter();
        p.opacity = opacity;
        p.fill(
            r,
            Corner::Radius(12.0),
            Color::rgba(0.052, 0.052, 0.060, 0.88).lerp(Color::rgba(0.082, 0.082, 0.094, 0.96), hov),
        );
        p.stroke(r.shrink(0.5), Corner::Radius(12.0), 1.0, Color::white(0.085 + 0.09 * hov));

        let ic_box = rect(r.min.x + 14.0, r.center().y - 16.0, 32.0, 32.0);
        p.fill(ic_box, Corner::Radius(9.0), Color::white(0.06 + 0.04 * hov));
        p.stroke(ic_box.shrink(0.5), Corner::Radius(9.0), 1.0, Color::white(0.10 + 0.08 * hov));
        p.icon(ic_box.center(), 15.0, card_icon, theme::TEXT_SOFT.lerp(Color::WHITE, hov));

        p.text(vec2(text_x, r.min.y + 15.0), &tl, theme::TEXT_WHITE);
        if let Some((bl_l, bg, fg)) = &bl {
            let _ = widgets::paint_pill(
                &mut p,
                text_x + tl.size.x + 10.0,
                r.min.y + 14.0,
                18.0,
                bl_l,
                7.0,
                Corner::Capsule,
                *bg,
                fg.alpha(0.28),
                *fg,
            );
        }
        p.text(vec2(text_x, r.min.y + 40.0), &sl, theme::TEXT_DIM);
    }

    if interactive {
        let br = rect(r.max.x - 14.0 - btn_w, r.center().y - 16.0, btn_w, 32.0);
        widgets::glass_button(ui, id.with("btn"), br, btn_label, Some(btn_icon), btn_variant, 8.0, enabled).clicked()
    } else {
        false
    }
}

#[allow(clippy::too_many_arguments)]
fn bool_row(
    app: &mut SteamBro,
    ui: &mut Ui,
    w: f32,
    key: &'static str,
    label: &str,
    desc: &str,
    default_yes: bool,
    opacity: f32,
    interactive: bool,
    divider: bool,
) {
    let row = ui.allocate(vec2(w, 54.0));
    let r = rect(row.min.x, row.min.y + 2.0, w, 50.0);
    let id = ui.make_id(("set-bool", key));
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
    let on = app.setting_bool(key, default_yes);
    let hov = ui.ctx.animate(id.with("h"), if is_hov { 1.0 } else { 0.0 }, widgets::snappy());
    let t = ui.ctx.animate(id.with("t"), if on { 1.0 } else { 0.0 }, Tuning::PRESS);

    let max_text_w = (w - 86.0).max(40.0);
    let fit = widgets::truncate(ui.ctx, label, 12.6, Weight::Semibold, max_text_w);
    let dfit = widgets::truncate(ui.ctx, desc, 10.8, Weight::Regular, max_text_w);
    let l = ui.layout_text(&fit, &TextStyle::new(12.6).weight(Weight::Semibold));
    let dl = ui.layout_text(&dfit, &TextStyle::new(10.8));

    let sw_w = 42.0;
    let sw_h = 23.0;
    let sw_r = rect(r.max.x - 10.0 - sw_w, r.center().y - sw_h * 0.5, sw_w, sw_h);
    let knob_d = 17.0;
    let knob_x = sw_r.min.x + 3.0 + (sw_w - knob_d - 6.0) * t;
    let knob_r = rect(knob_x, sw_r.center().y - knob_d * 0.5, knob_d, knob_d);

    {
        let mut p = ui.painter();
        p.opacity = opacity;
        if hov > 0.01 {
            p.fill(r, Corner::Radius(8.0), Color::white(0.05 * hov));
        }
        p.text(
            vec2(r.min.x + 12.0, r.min.y + 8.0),
            &l,
            theme::TEXT_SOFT.lerp(theme::TEXT_WHITE, hov.max(t * 0.65)),
        );
        p.text(vec2(r.min.x + 12.0, r.min.y + 28.0), &dl, theme::TEXT_DIM);

        let track_c = Color::white(0.11 + 0.05 * hov).lerp(Color::white(0.90), t);
        let track_rim = Color::white(0.15 + 0.08 * hov).lerp(Color::WHITE, t);
        p.fill(sw_r, Corner::Capsule, track_c);
        p.stroke(sw_r.shrink(0.5), Corner::Capsule, 1.0, track_rim);

        let knob_c = Color::hex(0xA1A1AA).lerp(Color::hex(0x09090B), t);
        p.fill(knob_r, Corner::Capsule, knob_c);

        if divider {
            p.fill(rect(row.min.x + 12.0, row.max.y - 1.0, w - 24.0, 1.0), 0.0, Color::white(0.055));
        }
    }

    if resp.is_some_and(|r| r.clicked()) {
        app.toggle_setting_bool(ui.ctx, key, default_yes);
    }
}

#[allow(clippy::too_many_arguments)]
fn text_row(
    app: &mut SteamBro,
    ui: &mut Ui,
    w: f32,
    key: &'static str,
    label: &str,
    desc: &str,
    default: &str,
    hint: &str,
    opacity: f32,
    interactive: bool,
    divider: bool,
) {
    let row = ui.allocate(vec2(w, 58.0));
    let r = rect(row.min.x, row.min.y + 2.0, w, 54.0);
    let save_w = 58.0;
    let input_w = 176.0;
    let max_text_w = (w - save_w - input_w - 40.0).max(60.0);
    let fit = widgets::truncate(ui.ctx, label, 12.6, Weight::Semibold, max_text_w);
    let dfit = widgets::truncate(ui.ctx, desc, 10.8, Weight::Regular, max_text_w);
    let l = ui.layout_text(&fit, &TextStyle::new(12.6).weight(Weight::Semibold));
    let dl = ui.layout_text(&dfit, &TextStyle::new(10.8));

    {
        let mut p = ui.painter();
        p.opacity = opacity;
        p.text(vec2(r.min.x + 12.0, r.min.y + 10.0), &l, theme::TEXT_WHITE);
        p.text(vec2(r.min.x + 12.0, r.min.y + 30.0), &dl, theme::TEXT_DIM);
        if divider {
            p.fill(rect(row.min.x + 12.0, row.max.y - 1.0, w - 24.0, 1.0), 0.0, Color::white(0.055));
        }
    }

    let save_r = rect(r.max.x - 10.0 - save_w, r.center().y - 15.0, save_w, 30.0);
    let input_r = rect(save_r.min.x - 8.0 - input_w, r.center().y - 15.0, input_w, 30.0);

    app.setting_field(key, default);
    if interactive {
        ui.in_rect(("set-text-edit", key), input_r, |ui| {
            let buf = app.settings_fields.get_mut(key).unwrap();
            ui.add(TextEdit::new(buf).hint(hint).width(input_r.width()))
        });
        if widgets::glass_button(ui, ("set-save", key), save_r, "Save", None, BtnVariant::Ghost, 8.0, true).clicked() {
            app.save_setting_field(ui.ctx, key);
        }
    }
}

fn data_tile(app: &mut SteamBro, ui: &mut Ui, section: &'static str, label: &str, opacity: f32) {
    let w = ui.available_width();
    let r = ui.allocate(vec2(w, 48.0));
    let id = ui.make_id(("set-data-tile", section));
    let resp = ui.interact(id, r, Sense::Hover);
    let hov = ui.ctx.animate(id.with("h"), if resp.hovered { 1.0 } else { 0.0 }, widgets::snappy());

    let n = app.setting_rows(section);
    let cnt_txt = format!("{n}");
    let fit = widgets::truncate(ui.ctx, label, 12.0, Weight::Medium, (w - 64.0).max(40.0));
    let ll = ui.layout_text(&fit, &TextStyle::new(12.0).weight(Weight::Medium));
    let cl = ui.layout_text(&cnt_txt, &TextStyle::new(11.0).weight(Weight::Bold).mono());
    let mut p = ui.painter();
    p.opacity = opacity;
    p.fill(
        r,
        Corner::Radius(10.0),
        Color::rgba(0.052, 0.052, 0.060, 0.88).lerp(Color::rgba(0.082, 0.082, 0.094, 0.96), hov),
    );
    p.stroke(r.shrink(0.5), Corner::Radius(10.0), 1.0, Color::white(0.08 + 0.09 * hov));
    p.text(
        vec2(r.min.x + 12.0, r.center().y - ll.size.y * 0.5),
        &ll,
        theme::TEXT_SOFT.lerp(theme::TEXT_WHITE, hov),
    );
    let pill_w = (cl.size.x + 16.0).max(28.0);
    let pill_r = rect(r.max.x - 10.0 - pill_w, r.center().y - 11.0, pill_w, 22.0);
    p.fill(pill_r, Corner::Capsule, if n > 0 { Color::white(0.12) } else { Color::white(0.04) });
    p.stroke(pill_r.shrink(0.5), Corner::Capsule, 1.0, Color::white(if n > 0 { 0.20 } else { 0.08 }));
    p.text(
        vec2(pill_r.center().x - cl.size.x * 0.5, pill_r.center().y - cl.size.y * 0.5),
        &cl,
        if n > 0 { theme::TEXT_WHITE } else { theme::TEXT_FAINT },
    );
}