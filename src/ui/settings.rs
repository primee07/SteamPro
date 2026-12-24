
use rust_glass::prelude::*;

use crate::app::SteamBro;
use crate::theme;
use crate::ui::widgets::{self, BtnVariant};

const ROW_H: f32 = 40.0;
const LABEL_SIZE: f32 = 12.5;

pub fn settings_modal(app: &mut SteamBro, ctx: &mut Context) {
    if !app.settings_open {
        return;
    }
    let screen = ctx.screen;
    let layer = ctx.layer(Id::new("settings-modal-layer"), Order::Modal);
    let mut ui = Ui::new(ctx, layer, Id::new("settings-modal-ui"), screen);
    ui.spacing = 0.0;

    let scrim = ui.interact(ui.make_id("set-scrim"), screen, Sense::Click);
    let pop = ui.ctx.animate_bool(Id::new("set-pop"), true, Tuning::SMOOTH);
    ui.painter().fill(screen, 0.0, Color::rgba(6.0 / 255.0, 8.0 / 255.0, 14.0 / 255.0, 0.62 * pop));
    let mut close = scrim.clicked();

    let card_w = (screen.width() - 80.0).clamp(320.0, 580.0);
    let card_h = (screen.height() - 80.0).clamp(360.0, 680.0);
    let card_r = {
        let base = Rect::from_center_size(screen.center(), vec2(card_w, card_h));
        Rect::from_center_size(base.center(), base.size() * (0.96 + 0.04 * pop))
    };
    let _ = ui.glass(Id::new("set-glass"), card_r, Corner::Radius(14.0), theme::PANEL, true);
    let _ = ui.interact(ui.make_id("set-block"), card_r, Sense::Hover);

    let header_h = 56.0;
    let title_l = ui.layout_text("Settings", &TextStyle::new(14.5).weight(Weight::Bold));
    let sub_l = ui.layout_text("Edited straight in config.yaml — no paws, no restart needed.", &TextStyle::new(10.5));
    {
        let mut p = ui.painter();
        p.opacity = pop;
        p.gradient(
            card_r,
            Corner::Radius(14.0),
            Color::rgba(16.0 / 255.0, 18.0 / 255.0, 26.0 / 255.0, 0.70),
            Color::rgba(8.0 / 255.0, 9.0 / 255.0, 13.0 / 255.0, 0.76),
            vec2(0.0, 1.0),
        );
        p.stroke(card_r.shrink(0.5), Corner::Radius(14.0), 1.0, Color::rgba(1.0, 1.0, 1.0, 0.14));

        let logo_r = rect(card_r.min.x + 20.0, card_r.min.y + 14.0, 22.0, 22.0);
        p.icon(logo_r.center(), 16.0, Icon::Gear, theme::ACCENT_BRIGHT);
        p.text(vec2(logo_r.max.x + 10.0, logo_r.min.y - 1.0), &title_l, theme::TEXT);
        p.text(vec2(logo_r.max.x + 10.0, logo_r.min.y + 18.0), &sub_l, theme::TEXT_DIM);
        p.fill(rect(card_r.min.x + 20.0, card_r.min.y + header_h - 2.0, card_w - 40.0, 1.0), 0.0, theme::HAIRLINE);
    }

    let xr = rect(card_r.max.x - 18.0 - 26.0, card_r.min.y + 14.0, 26.0, 26.0);
    if widgets::glass_button(&mut ui, "set-x", xr, "", Some(Icon::Close), BtnVariant::UtilIcon, 7.0, true).clicked() {
        close = true;
    }

    let body_r = rect(
        card_r.min.x + 6.0,
        card_r.min.y + header_h,
        card_w - 12.0,
        card_h - header_h - 6.0,
    );
    ui.in_rect(Id::new("set-body"), body_r, |ui| {
        ScrollArea::new()
            .id("settings-scroll")
            .insets(14.0, 16.0)
            .bar_inset(2.0)
            .show(ui, |ui| {
                ui.spacing = 0.0;
                let w = ui.available_width();

                section_label(ui, "SteamBro");
                let row = ui.allocate(vec2(w, ROW_H + 6.0));
                let r = rect(row.min.x, row.min.y + 3.0, w, ROW_H);
                row_label(ui, r, &format!("v{} — checks the AroseEditor/hammer release for updates.", crate::app::APP_VERSION));
                let btn_r = rect(r.max.x - 150.0, r.center().y - 15.0, 150.0, 30.0);
                if widgets::glass_button(ui, "set-check-update", btn_r, "Check for Updates", Some(Icon::Download), BtnVariant::Ghost, 8.0, !app.update_checking).clicked() {
                    app.check_for_updates(ui.ctx);
                }

                let row = ui.allocate(vec2(w, ROW_H + 6.0));
                let r = rect(row.min.x, row.min.y + 3.0, w, ROW_H);
                row_label(ui, r, "Removes depot keys/manifests a game no longer has, so a changed bundle stops showing \"Content is encrypted\".");
                let btn_r = rect(r.max.x - 170.0, r.center().y - 15.0, 170.0, 30.0);
                if widgets::glass_button(ui, "set-fix-encrypted", btn_r, "Fix Content Encrypted", Some(Icon::Check), BtnVariant::Ghost, 8.0, !app.fixing_content_encrypted).clicked() {
                    app.fix_content_encrypted(ui.ctx);
                }

                section_label(ui, "Crack Steam");
                let row = ui.allocate(vec2(w, ROW_H + 6.0));
                let r = rect(row.min.x, row.min.y + 3.0, w, ROW_H);
                let installed = crate::crackproxy::is_installed(&app.steam_path());
                let status_txt = if app.cracksteam_uninstalling {
                    "Uninstalling…"
                } else if installed {
                    "Installed — removing it restores the stock Steam client."
                } else {
                    "Not installed."
                };
                row_label(ui, r, status_txt);
                let btn_r = rect(r.max.x - 120.0, r.center().y - 15.0, 120.0, 30.0);
                if installed
                    && widgets::glass_button(ui, "set-uninstall-cs", btn_r, "Uninstall", Some(Icon::Trash), BtnVariant::DangerGhost, 8.0, !app.cracksteam_uninstalling).clicked()
                {
                    app.uninstall_cracksteam(ui.ctx);
                }

                section_label(ui, "API Key");
                let row_w = w;
                let row = ui.allocate(vec2(row_w, ROW_H + 6.0));
                let r = rect(row.min.x, row.min.y + 3.0, row_w, ROW_H);
                let has_key = app.state.api_key.is_some();
                let status_txt = if has_key { "Key stored — tap to manage or remove." } else { "No key stored — add one to fetch online tickets." };
                row_label(ui, r, status_txt);
                let btn_r = rect(r.max.x - 120.0, r.center().y - 15.0, 120.0, 30.0);
                if widgets::glass_button(ui, "set-manage-key", btn_r, "Manage Key", Some(Icon::Link), BtnVariant::Ghost, 8.0, true).clicked() {
                    app.settings_open = false;
                    app.open_api_key_modal();
                }

                section_label(ui, "Unlock toggles");
                bool_row(app, ui, w, "DisableFamilyShareLock", "Disable family share lock", false);
                bool_row(app, ui, w, "UseWhitelist", "Use whitelist", false);
                bool_row(app, ui, w, "FakeOffline", "Fake offline mode", false);
                bool_row(app, ui, w, "SafeMode", "Safe mode (hash gate)", true);
                bool_row(app, ui, w, "WarnHashMissmatch", "Warn on hash mismatch", true);
                bool_row(app, ui, w, "NotifyInit", "Notify on init", true);
                bool_row(app, ui, w, "API", "Local control API", false);
                bool_row(app, ui, w, "Plugins", "Lua plugins", false);
                bool_row(app, ui, w, "DisableCloud", "Disable cloud sync", false);
                bool_row(app, ui, w, "DisableUpdates", "Disable auto-updates", false);

                section_label(ui, "Identity & fakes");
                text_row(app, ui, w, "FakeName", "Fake persona name", "", "");
                text_row(app, ui, w, "FakeEmail", "Fake email", "", "");
                text_row(app, ui, w, "FakeWalletBalance", "Fake wallet balance", "0", "1000000");
                text_row(app, ui, w, "IdleStatus", "Idle status override", "off", "off");

                section_label(ui, "Advanced");
                text_row(app, ui, w, "LogLevels", "Log levels", "", "info,warn");
                text_row(app, ui, w, "SmartTickets", "Smart tickets (hex)", "0x1", "0x1");
                text_row(app, ui, w, "MaxSchemaTries", "Max schema tries", "10", "10");
                bool_row(app, ui, w, "DumpClientInterfaces", "Dump client interfaces", false);
                bool_row(app, ui, w, "ExtendedLogging", "Extended logging", false);

                section_label(ui, "Data (edited via Add Game)");
                rows_row(app, ui, w, "AppIds", "Unlocked App IDs");
                rows_row(app, ui, w, "AdditionalApps", "Additional apps");
                rows_row(app, ui, w, "ManifestIds", "Manifest IDs");
                rows_row(app, ui, w, "DecryptionKeys", "Decryption keys");
                rows_row(app, ui, w, "AppTokens", "App tokens");
                rows_row(app, ui, w, "DlcData", "DLC entries");
                rows_row(app, ui, w, "CDKeys", "CD keys");
                rows_row(app, ui, w, "DenuvoGames", "Denuvo games");
                rows_row(app, ui, w, "FakeAppIds", "Fake app IDs");
                rows_row(app, ui, w, "GameTitles", "Game titles");
                rows_row(app, ui, w, "SubscriptionTimestamps", "Subscription timestamps");
                rows_row(app, ui, w, "DepotBlacklist", "Depot blacklist");
                rows_row(app, ui, w, "LaunchOptions", "Launch options");
                rows_row(app, ui, w, "SteamIdOverride", "SteamID overrides");

                ui.allocate(vec2(w, 4.0));
            });
    });

    if close {
        app.settings_open = false;
    }
}

fn section_label(ui: &mut Ui, text: &str) {
    let l = ui.layout_text(&text.to_uppercase(), &TextStyle::new(10.0).weight(Weight::Bold));
    let row = ui.allocate(vec2(ui.available_width(), 28.0));
    let mut p = ui.painter();
    p.text(vec2(row.min.x + 2.0, row.max.y - l.size.y - 6.0), &l, theme::ACCENT_BRIGHT.alpha(0.85));
    p.fill(rect(row.min.x + 2.0, row.max.y - 2.0, row.width() - 4.0, 1.0), 0.0, theme::HAIRLINE);
}

fn row_label(ui: &mut Ui, r: Rect, text: &str) {
    let l = ui.layout_text(text, &TextStyle::new(LABEL_SIZE).weight(Weight::Medium));
    let mut p = ui.painter();
    p.text(vec2(r.min.x + 2.0, r.center().y - l.size.y * 0.5), &l, theme::TEXT_SOFT);
}

fn bool_row(app: &mut SteamBro, ui: &mut Ui, w: f32, key: &'static str, label: &str, default_yes: bool) {
    let row = ui.allocate(vec2(w, ROW_H));
    let r = rect(row.min.x, row.min.y, w, ROW_H);
    row_label(ui, r, label);
    let on = app.setting_bool(key, default_yes);
    let btn_r = rect(r.max.x - 64.0, r.center().y - 15.0, 64.0, 30.0);
    let variant = if on { BtnVariant::Primary } else { BtnVariant::Ghost };
    if widgets::glass_button(ui, ("set-bool", key), btn_r, if on { "Yes" } else { "No" }, None, variant, 8.0, true).clicked() {
        app.toggle_setting_bool(ui.ctx, key, default_yes);
    }
}

fn text_row(app: &mut SteamBro, ui: &mut Ui, w: f32, key: &'static str, label: &str, default: &str, hint: &str) {
    let row = ui.allocate(vec2(w, ROW_H));
    let r = rect(row.min.x, row.min.y, w, ROW_H);
    row_label(ui, r, label);
    let save_r = rect(r.max.x - 28.0, r.center().y - 14.0, 28.0, 28.0);
    let input_r = rect(save_r.min.x - 8.0 - 170.0, r.center().y - 14.0, 170.0, 28.0);

    app.setting_field(key, default);
    ui.in_rect(("set-text-edit", key), input_r, |ui| {
        let buf = app.settings_fields.get_mut(key).unwrap();
        ui.add(TextEdit::new(buf).hint(hint).width(input_r.width()))
    });

    if widgets::glass_button(ui, ("set-save", key), save_r, "", Some(Icon::Check), BtnVariant::UtilIcon, 6.0, true).clicked() {
        app.save_setting_field(ui.ctx, key);
    }
}

fn rows_row(app: &mut SteamBro, ui: &mut Ui, w: f32, section: &'static str, label: &str) {
    let row = ui.allocate(vec2(w, ROW_H));
    let r = rect(row.min.x, row.min.y, w, ROW_H);
    row_label(ui, r, label);
    let n = app.setting_rows(section);
    let txt = if n == 1 { "1 row".to_string() } else { format!("{n} rows") };
    let l = ui.layout_text(&txt, &TextStyle::new(11.0).weight(Weight::Semibold));
    let pill_w = l.size.x + 20.0;
    let pill_r = rect(r.max.x - pill_w, r.center().y - 13.0, pill_w, 26.0);
    let mut p = ui.painter();
    p.fill(pill_r, Corner::Capsule, theme::TEXT.alpha(0.06));
    p.stroke(pill_r.shrink(0.5), Corner::Capsule, 1.0, theme::HAIRLINE);
    p.text(vec2(pill_r.center().x - l.size.x * 0.5, pill_r.center().y - l.size.y * 0.5), &l, theme::TEXT_DIM);
}
