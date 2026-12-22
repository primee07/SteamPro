
use rust_glass::Painter;
use rust_glass::context::Cursor;
use rust_glass::paint::Feather;
use rust_glass::prelude::*;

use crate::app::Img;
use crate::theme;

pub fn truncate(ctx: &mut Context, text: &str, size: f32, weight: Weight, max_w: f32) -> String {
    if max_w <= 4.0 {
        return String::new();
    }
    if ctx.measure(text, size, weight).x <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let mut s: String = chars[..mid].iter().collect();
        s.push('…');
        if ctx.measure(&s, size, weight).x <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let mut s: String = chars[..lo].iter().collect();
    s.truncate(s.trim_end().len());
    s.push('…');
    s
}

pub fn clamp_lines(ui: &mut Ui, text: &str, style: &TextStyle, max_lines: usize) -> String {
    let full = ui.layout_text(text, style);
    let line_h = ui.layout_text("Ag", style).size.y.max(1.0);
    let limit = line_h * max_lines as f32 + 1.5;
    if full.size.y <= limit {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let mut s: String = chars[..mid].iter().collect();
        s.push('…');
        if ui.layout_text(&s, style).size.y <= limit {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let mut s: String = chars[..lo].iter().collect();
    s.truncate(s.trim_end().len());
    s.push('…');
    s
}

pub fn paint_art(p: &mut Painter, rect: Rect, corner: Corner, img: Option<Img>, seed: u64) {
    let mask = p.add_mask(rect, corner, false, Feather::default());
    p.with_mask(mask, |p| {
        let img = img.filter(|i| i.w > 0 && i.h > 0);
        match img {
            Some(i) => {
                let uv = theme::cover_uv_px(i.w, i.h, rect.width(), rect.height());
                p.image(rect, corner, i.id, uv, Color::WHITE);
            }
            None => paint_placeholder(p, rect, seed),
        }
    });
}

fn paint_placeholder(p: &mut Painter, rect: Rect, seed: u64) {
    let t = (seed % 997) as f32 / 997.0;
    let c0 = Color::rgb(0.055 + 0.025 * t, 0.075 + 0.03 * t, 0.13 + 0.05 * t);
    let c1 = Color::rgb(0.031, 0.039, 0.063);
    p.gradient(rect, 0.0, c0, c1, vec2(1.0, 1.0));
    p.gradient(
        Rect::from_min_size(rect.min, vec2(rect.width(), rect.height() * 0.50)),
        0.0,
        Color::white(0.04),
        Color::white(0.0),
        vec2(0.0, 1.0),
    );
}

pub fn paint_logo(p: &mut Painter, r: Rect) {
    let rad = r.width() * 0.28;
    p.shadow(r, rad, r.width() * 0.36, theme::ACCENT_DEEP.alpha(0.45));
    p.gradient(r, rad, theme::ACCENT_BRIGHT, theme::ACCENT_DEEP, vec2(0.25, 1.0));
    p.fill(
        rect(r.min.x + rad * 0.7, r.min.y + 1.5, r.width() - rad * 1.4, 1.3),
        Corner::Radius(0.65),
        Color::white(0.55),
    );
    p.stroke(r, rad, 0.9, theme::ACCENT_BRIGHT.alpha(0.65));
    p.icon(r.center(), r.width() * 0.52, Icon::Flash, Color::WHITE);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BtnVariant {
    Primary,
    Success,
    DangerGhost,
    Ghost,
    SearchSubmit,
    Circle,
    UtilIcon,
}

#[allow(clippy::too_many_arguments)]
pub fn glass_button(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash,
    r: Rect,
    text: &str,
    icon: Option<Icon>,
    variant: BtnVariant,
    radius: f32,
    enabled: bool,
) -> Response {
    let id = ui.make_id(id_salt);
    let sense = if enabled { Sense::Click } else { Sense::Hover };
    let resp = ui.interact(id, r, sense);
    if enabled && resp.hovered {
        ui.ctx.cursor = Cursor::Pointer;
    }
    let hov = ui.ctx.animate(
        id.with("h"),
        if enabled && resp.hovered { 1.0 } else { 0.0 },
        Tuning::SMOOTH,
    );
    let down = enabled && resp.held;
    let scale = 1.0 + (if down { 0.01 } else { 0.035 }) * hov;
    let r = Rect::from_center_size(r.center(), r.size() * scale);

    let corner = match variant {
        BtnVariant::Circle | BtnVariant::UtilIcon => Corner::Capsule,
        _ => Corner::Radius(radius.min(r.height() * 0.5)),
    };

    let use_glass = !matches!(variant, BtnVariant::UtilIcon);
    if use_glass {
        let mut mat = theme::CONTROL;
        mat.shadow = match variant {
            BtnVariant::Primary => 0.30,
            BtnVariant::Circle => 0.28,
            _ => 0.14,
        };
        mat.tint = Some(match variant {
            BtnVariant::Primary => Color::rgba(0.071, 0.059, 0.031, 0.80),
            BtnVariant::Success => Color::rgba(0.043, 0.260, 0.190, 0.65),
            BtnVariant::DangerGhost => Color::rgba(0.090, 0.043, 0.039, 0.65),
            BtnVariant::Circle => Color::rgba(0.031, 0.043, 0.071, 0.80),
            _ => Color::rgba(0.055, 0.071, 0.114, 0.70),
        });
        let _ = ui.glass(id.with("g"), r, corner, mat, false);
    }

    let (c1, c2, rim, sheen, txt_c) = if !enabled {
        (
            Color::rgba(30.0 / 255.0, 41.0 / 255.0, 59.0 / 255.0, 0.55),
            Color::rgba(20.0 / 255.0, 29.0 / 255.0, 46.0 / 255.0, 0.55),
            Color::rgba(148.0 / 255.0, 163.0 / 255.0, 184.0 / 255.0, 0.20),
            Color::white(0.06),
            theme::TEXT_DIM,
        )
    } else {
        match variant {
            BtnVariant::Primary => {
                let c1 = theme::ACCENT_DEEP.alpha(0.88).lerp(theme::ACCENT.alpha(0.94), hov);
                let c2 = theme::ACCENT_DEEP.alpha(0.78).lerp(theme::ACCENT_DEEP.alpha(0.95), hov);
                let rim = theme::ACCENT.alpha(0.61).lerp(theme::ACCENT_BRIGHT.alpha(0.84), hov);
                (c1, c2, rim, theme::ACCENT.alpha(0.22), Color::hex(0x1A1508))
            }
            BtnVariant::Success => {
                let c1 = theme::SALE.alpha(0.17 + 0.08 * hov);
                let c2 = theme::SALE.alpha(0.13 + 0.06 * hov);
                let rim = theme::SALE_BRIGHT.alpha(0.53 + 0.22 * hov);
                (c1, c2, rim, theme::SALE_SOFT.alpha(0.17), theme::SALE_SOFT)
            }
            BtnVariant::DangerGhost => {
                let c1 = theme::DANGER.alpha(0.09 + 0.11 * hov);
                let c2 = theme::DANGER_DEEP.alpha(0.07 + 0.08 * hov);
                let rim = theme::DANGER_BRIGHT.alpha(0.30 + 0.32 * hov);
                (c1, c2, rim, theme::DANGER_SOFT.alpha(0.10), theme::DANGER_SOFT)
            }
            BtnVariant::SearchSubmit => {
                let c1 = theme::ACCENT.alpha(0.11 + 0.09 * hov);
                let c2 = theme::ACCENT_DEEP.alpha(0.09 + 0.08 * hov);
                let rim = theme::ACCENT.alpha(0.34 + 0.25 * hov);
                (c1, c2, rim, theme::ACCENT.alpha(0.11), theme::ACCENT_BRIGHT)
            }
            BtnVariant::Circle => {
                let c1 = Color::rgba(0.031, 0.043, 0.071, 0.74).lerp(Color::rgba(0.059, 0.090, 0.165, 0.92), hov);
                let c2 = Color::rgba(0.024, 0.031, 0.055, 0.74).lerp(Color::rgba(0.047, 0.071, 0.125, 0.92), hov);
                let rim = Color::rgba(1.0, 1.0, 1.0, 0.23).lerp(theme::ACCENT.alpha(0.78), hov);
                let tc = theme::TEXT_SOFT.lerp(theme::ACCENT, hov);
                (c1, c2, rim, Color::white(0.14), tc)
            }
            BtnVariant::UtilIcon => {
                let c1 = Color::white(0.09 * hov);
                let c2 = Color::white(0.06 * hov);
                let rim = Color::white(0.16 * hov);
                let tc = theme::TEXT_DIM.lerp(theme::TEXT, hov);
                (c1, c2, rim, Color::TRANSPARENT, tc)
            }
            BtnVariant::Ghost => {
                let c1 = Color::rgba(0.059, 0.078, 0.125, 0.68).lerp(Color::rgba(0.125, 0.157, 0.235, 0.88), hov);
                let c2 = Color::rgba(0.039, 0.055, 0.090, 0.74).lerp(Color::rgba(0.078, 0.098, 0.157, 0.90), hov);
                let rim = Color::rgba(1.0, 1.0, 1.0, 0.13).lerp(theme::ACCENT.alpha(0.50), hov);
                (c1, c2, rim, Color::white(0.07), theme::TEXT_SOFT)
            }
        }
    };

    let font_size = match variant {
        BtnVariant::Primary | BtnVariant::Success => 13.0,
        BtnVariant::SearchSubmit => 11.5,
        _ => 12.0,
    };
    let weight = match variant {
        BtnVariant::Primary | BtnVariant::Success => Weight::Bold,
        _ => Weight::Semibold,
    };
    let text_l = (!text.is_empty()).then(|| ui.layout_text(text, &TextStyle::new(font_size).weight(weight)));

    let mut p = ui.painter();
    let box_r = r.shrink(0.5);
    if c1.a > 0.0 || c2.a > 0.0 {
        p.gradient(box_r, corner, c1, c2, vec2(1.0, 1.0));
    }
    if sheen.a > 0.0 && r.width() > 20.0 {
        let inset = radius.min(r.height() * 0.45) * 0.7;
        p.fill(
            rect(r.min.x + inset, r.min.y + 1.2, (r.width() - inset * 2.0).max(0.0), 1.0),
            Corner::Radius(0.5),
            sheen,
        );
    }
    if rim.a > 0.0 {
        p.stroke(box_r, corner, 1.0, rim);
    }

    let y_off = if down { 1.0 } else { 0.0 };
    let ic_sz = match variant {
        BtnVariant::Circle => 16.0,
        BtnVariant::UtilIcon => 13.0,
        _ => 14.0,
    };
    let gap = if icon.is_some() && text_l.is_some() { 7.0 } else { 0.0 };
    let tw = text_l.as_ref().map(|l| l.size.x).unwrap_or(0.0);
    let total_w = (if icon.is_some() { ic_sz } else { 0.0 }) + gap + tw;
    let mut cx = r.center().x - total_w * 0.5;

    if let Some(ic) = icon {
        p.icon(vec2(cx + ic_sz * 0.5, r.center().y + y_off), ic_sz, ic, txt_c);
        cx += ic_sz + gap;
    }
    if let Some(tl) = text_l {
        p.text(vec2(cx, r.center().y - tl.size.y * 0.5 + y_off), &tl, txt_c);
    }
    resp
}

pub fn paint_enlarge_icon(p: &mut Painter, center: Vec2, size: f32, color: Color) {
    let h = size * 0.36;
    let t = 1.4;
    p.fill(rect(center.x + h - h * 0.75, center.y - h, h * 0.75, t), 0.0, color);
    p.fill(rect(center.x + h - t, center.y - h, t, h * 0.75), 0.0, color);
    p.fill(rect(center.x - h, center.y + h - t, h * 0.75, t), 0.0, color);
    p.fill(rect(center.x - h, center.y + h - h * 0.75, t, h * 0.75), 0.0, color);
}

pub fn enlarge_button(ui: &mut Ui, id_salt: impl std::hash::Hash, r: Rect, tooltip: &str) -> Response {
    let id = ui.make_id(id_salt);
    let resp = ui.interact(id, r, Sense::Click).on_hover_text(ui, tooltip);
    if resp.hovered {
        ui.ctx.cursor = Cursor::Pointer;
    }
    let hov = ui.ctx.animate(id.with("h"), if resp.hovered { 1.0 } else { 0.0 }, Tuning::SMOOTH);
    let corner = Corner::Radius(7.0);
    let mut mat = theme::CONTROL;
    mat.shadow = 0.25;
    mat.tint = Some(Color::rgba(0.031, 0.043, 0.071, 0.76));
    let _ = ui.glass(id.with("g"), r, corner, mat, false);
    let mut p = ui.painter();
    let bg = Color::rgba(0.031, 0.043, 0.071, 0.72).lerp(Color::rgba(0.059, 0.090, 0.165, 0.92), hov);
    let rim = Color::rgba(1.0, 1.0, 1.0, 0.23).lerp(theme::ACCENT.alpha(0.78), hov);
    let ic = Color::hex(0xE2E8F0).lerp(theme::ACCENT, hov);
    p.fill(r.shrink(0.5), corner, bg);
    p.stroke(r.shrink(0.5), corner, 1.0, rim);
    paint_enlarge_icon(&mut p, r.center(), r.width().min(r.height()) * 0.62, ic);
    resp
}

pub fn paint_pill(
    p: &mut Painter,
    x: f32,
    y: f32,
    h: f32,
    layout: &std::rc::Rc<rust_glass::text::TextLayout>,
    pad_x: f32,
    radius: Corner,
    bg: Color,
    border: Color,
    ink: Color,
) -> f32 {
    let w = layout.size.x + pad_x * 2.0;
    let r = rect(x, y, w, h);
    if bg.a > 0.0 {
        p.fill(r, radius, bg);
    }
    if border.a > 0.0 {
        p.stroke(r.shrink(0.5), radius, 1.0, border);
    }
    p.text(vec2(x + pad_x, y + (h - layout.size.y) * 0.5), layout, ink);
    w
}

pub fn glass_box<R>(ui: &mut Ui, pad: f32, radius: f32, f: impl FnOnce(&mut Ui) -> R) -> R {
    let id = ui.next_id();
    let w = ui.available_width();
    let start = ui.next_pos();
    let key = id.with("glass-box-h");
    let prev: Option<f32> = ui.ctx.try_get(key);
    let inner_h = match prev {
        Some(h) => (h - pad * 2.0).max(1.0),
        None => 2400.0,
    };
    if let Some(h) = prev {
        let r = Rect::from_min_size(start, vec2(w, h));
        let _ = ui.glass(key.with("surface"), r, Corner::Radius(radius), theme::CARD_GLASS, false);
        let mut p = ui.painter();
        p.gradient(r, Corner::Radius(radius), theme::GRAPHITE_2.alpha(0.55), theme::GRAPHITE_1.alpha(0.62), vec2(0.0, 1.0));
        p.fill(
            rect(r.min.x + radius, r.min.y + 1.2, (r.width() - radius * 2.0).max(0.0), 1.0),
            Corner::Radius(0.5),
            Color::white(0.08),
        );
        p.stroke(r.shrink(0.5), Corner::Radius(radius), 1.0, theme::HAIRLINE);
    }
    let inner = Rect::from_min_size(start + vec2(pad, pad), vec2((w - pad * 2.0).max(1.0), inner_h));
    let (out, used) = ui.in_rect_sized(key.with("body"), inner, f);
    let need = used.y + pad * 2.0;
    if prev.is_none_or(|h| (h - need).abs() > 0.5) {
        ui.ctx.set(key, need);
        ui.ctx.request_relayout();
    }
    ui.allocate(vec2(w, need));
    out
}

pub fn text_block(ui: &mut Ui, text: &str, style: &TextStyle, color: Color) -> Rect {
    let l = ui.layout_text(text, style);
    let r = ui.allocate(l.size);
    ui.painter().text(r.min, &l, color);
    r
}

pub fn paragraphs(ui: &mut Ui, text: &str, style: &TextStyle, color: Color, gap: f32) {
    let mut first = true;
    for para in text.split('\n') {
        let para = para.trim();
        if para.is_empty() {
            continue;
        }
        if !first {
            ui.space(gap);
        }
        first = false;
        text_block(ui, para, style, color);
    }
}

pub fn fit_rect(area: Rect, aspect: f32) -> Rect {
    if area.width() <= 1.0 || area.height() <= 1.0 || !aspect.is_finite() || aspect <= 0.0 {
        return area;
    }
    let box_aspect = area.width() / area.height();
    if aspect > box_aspect {
        Rect::from_center_size(area.center(), vec2(area.width(), area.width() / aspect))
    } else {
        Rect::from_center_size(area.center(), vec2(area.height() * aspect, area.height()))
    }
}

pub fn stagger_appear(ui: &mut Ui, id: Id, index: usize) -> f32 {
    let seen_key = id.with("stagger-seen");
    let seen_at: f64 = match ui.ctx.try_get(seen_key) {
        Some(t) => t,
        None => {
            ui.ctx.set(seen_key, ui.ctx.time);
            ui.ctx.time
        }
    };
    let delay = (index.min(10) as f32) * 0.035;
    let elapsed = (ui.ctx.time - seen_at) as f32;
    let target = if elapsed >= delay { 1.0 } else { 0.0 };
    ui.ctx.animate(id.with("stagger-appear"), target, Tuning::SMOOTH)
}

pub fn paint_seal(ui: &mut Ui, id_salt: impl std::hash::Hash, center: Vec2, diameter: f32) {
    let r = Rect::from_center_size(center, Vec2::splat(diameter));
    let id = ui.make_id(id_salt);
    let _ = ui.glass(id.with("seal"), r, Corner::Capsule, theme::SEAL, false);
    let mut p = ui.painter();
    p.fill(r, Corner::Capsule, theme::ACCENT.alpha(0.30));
    p.stroke(r.shrink(0.5), Corner::Capsule, 1.2, theme::ACCENT_BRIGHT.alpha(0.85));
    p.icon(center, diameter * 0.48, Icon::Check, theme::ACCENT_BRIGHT);
}

pub fn hairline(ui: &mut Ui, width: f32, alpha: f32) {
    let r = ui.allocate(vec2(width, 1.0));
    ui.painter().fill(r, 0.0, Color::rgba(1.0, 1.0, 1.0, alpha));
}
