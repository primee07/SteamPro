
use rust_glass::context::Cursor;
use rust_glass::prelude::*;

use crate::app::{SHOT_W, SteamBro};
use crate::theme;
use crate::ui::widgets::{self, BtnVariant};

pub fn lightbox(app: &mut SteamBro, ctx: &mut Context) {
    let (title, mut index, n, item) = match &app.lightbox {
        Some(lb) => {
            let Some(item) = lb.items.get(lb.index).cloned() else {
                return;
            };
            (lb.title.clone(), lb.index, lb.items.len(), item)
        }
        None => return,
    };

    let screen = ctx.screen;
    let layer = ctx.layer(Id::new("lightbox"), Order::Modal);
    let mut ui = Ui::new(ctx, layer, Id::new("lightbox-ui"), screen);
    ui.spacing = 0.0;

    let pop = widgets::stagger_appear(&mut ui, Id::new("lightbox-pop").with(app.lightbox_seq), 0);

    ui.painter().fill(
        screen,
        0.0,
        Color::rgba(6.0 / 255.0, 8.0 / 255.0, 14.0 / 255.0, 0.70 * pop),
    );
    let scrim = ui.interact(ui.make_id("lb-scrim"), screen, Sense::Click);
    let mut close = scrim.clicked();

    let title_str = if title.is_empty() {
        "Image Preview".to_string()
    } else {
        title
    };
    let tl = ui.layout_text(&title_str, &TextStyle::new(15.0).weight(Weight::Bold));
    let cl = (n > 1).then(|| ui.layout_text(&format!("{} / {n}", index + 1), &TextStyle::new(11.0).weight(Weight::Bold)));
    {
        let mut p = ui.painter();
        p.text(vec2(screen.min.x + 28.0, screen.min.y + 24.0), &tl, theme::TEXT_WHITE);
        if let Some(cl) = &cl {
            let _ = widgets::paint_pill(
                &mut p,
                screen.min.x + 28.0 + tl.size.x + 12.0,
                screen.min.y + 22.0,
                22.0,
                cl,
                9.0,
                Corner::Radius(6.0),
                theme::ACCENT.alpha(0.14),
                theme::ACCENT.alpha(0.30),
                theme::ACCENT_BRIGHT,
            );
        }
    }

    let cr = rect(screen.max.x - 28.0 - 34.0, screen.min.y + 18.0, 34.0, 34.0);
    if widgets::glass_button(&mut ui, "lb-close", cr, "", Some(Icon::Close), BtnVariant::DangerGhost, 17.0, true)
        .on_hover_text(&mut ui, "Close (Esc)")
        .clicked()
    {
        close = true;
    }

    let area = Rect {
        min: vec2(screen.min.x + 92.0, screen.min.y + 72.0),
        max: vec2(screen.max.x - 92.0, screen.max.y - 34.0),
    };
    let img = app.want_image(&item.url, item.fallback.as_deref(), SHOT_W);
    let aspect = match img {
        Some(i) => i.w as f32 / i.h.max(1) as f32,
        None => 16.0 / 9.0,
    };
    let fit_target = widgets::fit_rect(area, aspect);
    let fit_scale = 0.96 + 0.04 * pop;
    let fit = Rect::from_center_size(fit_target.center(), fit_target.size() * fit_scale);

    let _ = ui.glass(Id::new("lb-frame-g"), fit, Corner::Radius(12.0), theme::CARD_GLASS, true);
    {
        let mut p = ui.painter();
        p.opacity = pop;
        p.fill(fit, Corner::Radius(12.0), Color::rgba(11.0 / 255.0, 14.0 / 255.0, 22.0 / 255.0, 0.45));
        widgets::paint_art(&mut p, fit, Corner::Radius(10.0), img, index as u64 * 17 + 1);
        p.stroke(fit.shrink(0.5), Corner::Radius(12.0), 1.0, Color::rgba(1.0, 1.0, 1.0, 0.14));
    }
    if img.is_none() {
        let sr = Rect::from_center_size(fit.center(), Vec2::splat(32.0));
        ui.in_rect("lb-spin", sr, |ui| {
            ui.add(Spinner::new().size(28.0));
        });
    }

    let img_resp = ui.interact(ui.make_id(("lb-img", index)), fit, Sense::Click);
    if img_resp.hovered && n > 1 {
        ui.ctx.cursor = Cursor::Pointer;
    }
    if img_resp.clicked() && n > 1 {
        app.lightbox_step(1);
        index = app.lightbox.as_ref().map(|l| l.index).unwrap_or(index);
    }

    if n > 1 {
        let pr = Rect::from_center_size(vec2(screen.min.x + 48.0, area.center().y), vec2(36.0, 36.0));
        if widgets::glass_button(&mut ui, "lb-prev", pr, "", Some(Icon::ChevronLeft), BtnVariant::Circle, 18.0, true).clicked() {
            app.lightbox_step(-1);
        }
        let nr = Rect::from_center_size(vec2(screen.max.x - 48.0, area.center().y), vec2(36.0, 36.0));
        if widgets::glass_button(&mut ui, "lb-next", nr, "", Some(Icon::ChevronRight), BtnVariant::Circle, 18.0, true).clicked() {
            app.lightbox_step(1);
        }
    }

    let _ = index;
    if close {
        app.lightbox = None;
    }
}
