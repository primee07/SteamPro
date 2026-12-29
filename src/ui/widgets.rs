use std::time::Duration;

use rust_glass::Painter;
use rust_glass::context::Cursor;
use rust_glass::paint::Feather;
use rust_glass::prelude::*;

use crate::app::Img;
use crate::theme;

pub fn snappy() -> Tuning {
    Tuning::new(0.24, 0.86)
}

pub fn silky() -> Tuning {
    Tuning::new(0.42, 0.92)
}

pub fn fade_in(ui: &mut Ui, id: Id, tuning: Tuning) -> f32 {
    let key = id.with("fade-init");
    let started = ui.ctx.try_get::<bool>(key).unwrap_or(false);
    if !started {
        ui.ctx.set(key, true);
        ui.ctx.request_repaint();
        ui.ctx.animate(id.with("fade-val"), 0.0, tuning)
    } else {
        ui.ctx.animate(id.with("fade-val"), 1.0, tuning)
    }
}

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
                p.image(rect, Corner::Radius(0.0), i.id, uv, Color::WHITE);
            }
            None => paint_placeholder(p, rect, seed, None),
        }
    });
}

#[allow(clippy::too_many_arguments)]
pub fn paint_art_smooth(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash,
    r: Rect,
    corner: Corner,
    img: Option<Img>,
    seed: u64,
    zoom: f32,
    opacity: f32,
) {
    paint_art_clipped(ui, id_salt, r, r, corner, img, seed, zoom, Vec2::ZERO, opacity);
}

#[allow(clippy::too_many_arguments)]
pub fn paint_art_clipped(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash,
    mask_rect: Rect,
    art_rect: Rect,
    corner: Corner,
    img: Option<Img>,
    seed: u64,
    zoom: f32,
    pan: Vec2,
    opacity: f32,
) {
    let id = ui.make_id(id_salt);
    let valid = img.filter(|i| i.w > 0 && i.h > 0);
    let fade = ui.ctx.animate(
        id.with("img-fade"),
        if valid.is_some() { 1.0 } else { 0.0 },
        silky(),
    );
    let shimmer = if valid.is_none() {
        ui.ctx.request_repaint_after(Duration::from_millis(24));
        Some((((ui.ctx.time * 0.85 + (seed % 97) as f64 * 0.017) % 1.8) - 0.4) as f32)
    } else {
        None
    };

    let mut p = ui.painter();
    p.opacity = opacity;
    let mask = p.add_mask(mask_rect, corner, false, Feather::default());
    p.with_mask(mask, |p| {
        if fade < 0.995 {
            paint_placeholder(p, art_rect, seed, shimmer);
        }
        if let Some(i) = valid {
            let draw_r = Rect::from_center_size(art_rect.center() + pan, art_rect.size() * zoom);
            let uv = theme::cover_uv_px(i.w, i.h, draw_r.width(), draw_r.height());
            p.image(draw_r, Corner::Radius(0.0), i.id, uv, Color::white(fade));
        }
    });
}

fn paint_placeholder(p: &mut Painter, r: Rect, seed: u64, shimmer: Option<f32>) {
    let t = (seed % 997) as f32 / 997.0;
    let base = 0.045 + 0.018 * t;
    let c0 = Color::rgb(base, base, base + 0.006);
    let c1 = Color::rgb(0.020, 0.020, 0.024);
    p.gradient(r, 0.0, c0, c1, vec2(1.0, 1.0));
    if let Some(phase) = shimmer {
        let band_w = (r.width() * 0.44).max(70.0);
        let cx = r.min.x + phase * r.width();
        let left_r = rect(cx - band_w * 0.5, r.min.y, band_w * 0.5, r.height());
        let right_r = rect(cx, r.min.y, band_w * 0.5, r.height());
        p.gradient(left_r, 0.0, Color::white(0.0), Color::white(0.055), vec2(1.0, 0.25));
        p.gradient(right_r, 0.0, Color::white(0.055), Color::white(0.0), vec2(1.0, 0.25));
    }
}

pub fn decode_png_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let buf_len = reader.output_buffer_size()?;
    let mut buf = vec![0u8; buf_len];
    let info = reader.next_frame(&mut buf).ok()?;
    let data = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity(data.len() / 3 * 4);
            for chunk in data.chunks_exact(3) {
                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
            out
        }
        _ => return None,
    };
    Some((info.width, info.height, rgba))
}

pub fn decode_taskbar_icon() -> Option<(u32, u32, Vec<u8>)> {
    decode_png_rgba(include_bytes!("../../icon.png"))
}

pub fn brand_logo_id(ctx: &mut Context) -> Option<ImageId> {
    let key = Id::new("steambro-brand-logo-img");
    if let Some(cached) = ctx.try_get::<Option<ImageId>>(key) {
        return cached;
    }
    let id = decode_png_rgba(include_bytes!("../icon.png"))
        .map(|(w, h, rgba)| ctx.add_image(w, h, rgba));
    ctx.set(key, id);
    id
}

pub fn paint_logo(p: &mut Painter, r: Rect, logo_img: Option<ImageId>) {
    if let Some(img) = logo_img {
        let uv = rect(0.0, 0.0, 1.0, 1.0);
        p.image(r, r.width() * 0.5, img, uv, Color::WHITE);
    } else {
        let rad = r.width() * 0.28;
        p.shadow(r, rad, r.width() * 0.36, Color::rgba(0.0, 0.0, 0.0, 0.65));
        p.gradient(r, rad, Color::hex(0x27272E), Color::hex(0x111115), vec2(0.25, 1.0));
        p.stroke(r.shrink(0.45), rad, 0.9, Color::white(0.26));
        p.icon(r.center(), r.width() * 0.52, Icon::Flash, Color::WHITE);
    }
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
        snappy(),
    );
    let press = ui.ctx.animate(
        id.with("p"),
        if enabled && resp.held { 1.0 } else { 0.0 },
        Tuning::PRESS,
    );
    let scale = 1.0 + 0.022 * hov - 0.036 * press;
    let r = Rect::from_center_size(r.center(), r.size() * scale);

    let corner = match variant {
        BtnVariant::Circle | BtnVariant::UtilIcon => Corner::Capsule,
        _ => Corner::Radius(radius.min(r.height() * 0.5)),
    };

    let use_glass = !matches!(variant, BtnVariant::UtilIcon);
    if use_glass {
        let mut mat = theme::CONTROL;
        mat.shadow = match variant {
            BtnVariant::Primary => 0.34 + 0.14 * hov - 0.12 * press,
            BtnVariant::Circle => 0.30 + 0.12 * hov - 0.10 * press,
            _ => 0.18 + 0.10 * hov - 0.08 * press,
        };
        mat.shadow_y = 6.0 + 4.0 * hov - 3.0 * press;
        mat.tint = Some(match variant {
            BtnVariant::Primary => Color::rgba(0.14, 0.14, 0.16, 0.85),
            BtnVariant::Success => Color::rgba(0.04, 0.22, 0.13, 0.72),
            BtnVariant::DangerGhost => Color::rgba(0.14, 0.04, 0.04, 0.74),
            BtnVariant::Circle => Color::rgba(0.04, 0.04, 0.05, 0.86),
            _ => Color::rgba(0.05, 0.05, 0.06, 0.78),
        });
        let _ = ui.glass(id.with("g"), r, corner, mat, false);
    }

    let (c1, c2, rim, sheen, txt_c) = if !enabled {
        (
            Color::rgba(0.11, 0.11, 0.13, 0.55),
            Color::rgba(0.07, 0.07, 0.09, 0.55),
            Color::rgba(1.0, 1.0, 1.0, 0.10),
            Color::white(0.04),
            theme::TEXT_DIM,
        )
    } else {
        match variant {
            BtnVariant::Primary => {
                let c1 = Color::hex(0xEFEFF2).lerp(Color::WHITE, hov);
                let c2 = Color::hex(0xD4D4DA).lerp(Color::hex(0xEFEFF2), hov);
                let rim = Color::white(0.75 + 0.25 * hov);
                (c1, c2, rim, Color::white(0.55), Color::hex(0x09090B))
            }
            BtnVariant::Success => {
                let c1 = theme::SALE.alpha(0.20 + 0.10 * hov);
                let c2 = theme::SALE.alpha(0.14 + 0.07 * hov);
                let rim = theme::SALE_BRIGHT.alpha(0.55 + 0.25 * hov);
                (c1, c2, rim, theme::SALE_SOFT.alpha(0.20 + 0.08 * hov), theme::SALE_SOFT)
            }
            BtnVariant::DangerGhost => {
                let c1 = theme::DANGER.alpha(0.12 + 0.14 * hov);
                let c2 = theme::DANGER_DEEP.alpha(0.08 + 0.10 * hov);
                let rim = theme::DANGER_BRIGHT.alpha(0.34 + 0.38 * hov);
                (c1, c2, rim, theme::DANGER_SOFT.alpha(0.10 + 0.08 * hov), theme::DANGER_SOFT)
            }
            BtnVariant::SearchSubmit => {
                let c1 = Color::white(0.10 + 0.08 * hov);
                let c2 = Color::white(0.06 + 0.06 * hov);
                let rim = Color::white(0.22 + 0.24 * hov);
                (c1, c2, rim, Color::white(0.14 + 0.08 * hov), theme::TEXT_WHITE)
            }
            BtnVariant::Circle => {
                let c1 = Color::rgba(0.05, 0.05, 0.06, 0.84)
                    .lerp(Color::rgba(0.13, 0.13, 0.15, 0.96), hov);
                let c2 = Color::rgba(0.03, 0.03, 0.04, 0.86)
                    .lerp(Color::rgba(0.09, 0.09, 0.11, 0.96), hov);
                let rim = Color::white(0.18 + 0.28 * hov);
                let tc = theme::TEXT_SOFT.lerp(theme::TEXT_WHITE, hov);
                (c1, c2, rim, Color::white(0.14), tc)
            }
            BtnVariant::UtilIcon => {
                let c1 = Color::white(0.10 * hov + 0.05 * press);
                let c2 = Color::white(0.06 * hov + 0.04 * press);
                let rim = Color::white(0.18 * hov);
                let tc = theme::TEXT_DIM.lerp(theme::TEXT_WHITE, hov);
                (c1, c2, rim, Color::TRANSPARENT, tc)
            }
            BtnVariant::Ghost => {
                let c1 = Color::rgba(0.08, 0.08, 0.095, 0.78)
                    .lerp(Color::rgba(0.15, 0.15, 0.175, 0.94), hov);
                let c2 = Color::rgba(0.05, 0.05, 0.062, 0.84)
                    .lerp(Color::rgba(0.10, 0.10, 0.12, 0.94), hov);
                let rim = Color::white(0.13 + 0.20 * hov);
                let tc = theme::TEXT_SOFT.lerp(theme::TEXT_WHITE, hov);
                (c1, c2, rim, Color::white(0.09 + 0.06 * hov), tc)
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
        p.gradient(box_r, corner, c1, c2, vec2(0.15, 1.0));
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

    let y_off = 0.8 * press;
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
    let hov = ui.ctx.animate(id.with("h"), if resp.hovered { 1.0 } else { 0.0 }, snappy());
    let press = ui.ctx.animate(id.with("p"), if resp.held { 1.0 } else { 0.0 }, Tuning::PRESS);
    let scale = 1.0 + 0.06 * hov - 0.08 * press;
    let r = Rect::from_center_size(r.center(), r.size() * scale);

    let corner = Corner::Radius(7.0);
    let mut mat = theme::CONTROL;
    mat.shadow = 0.28 + 0.12 * hov;
    mat.tint = Some(Color::rgba(0.04, 0.04, 0.05, 0.84));
    let _ = ui.glass(id.with("g"), r, corner, mat, false);

    let mut p = ui.painter();
    let bg = Color::rgba(0.04, 0.04, 0.05, 0.80).lerp(Color::rgba(0.12, 0.12, 0.14, 0.96), hov);
    let rim = Color::white(0.20 + 0.30 * hov);
    let ic = theme::TEXT_SOFT.lerp(Color::WHITE, hov);
    p.fill(r.shrink(0.5), corner, bg);
    p.fill(
        rect(r.min.x + 5.0, r.min.y + 1.2, (r.width() - 10.0).max(0.0), 1.0),
        Corner::Radius(0.5),
        Color::white(0.12 + 0.12 * hov),
    );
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
        p.gradient(
            r,
            Corner::Radius(radius),
            theme::GRAPHITE_2.alpha(0.72),
            theme::GRAPHITE_1.alpha(0.82),
            vec2(0.0, 1.0),
        );
        p.fill(
            rect(r.min.x + radius, r.min.y + 1.2, (r.width() - radius * 2.0).max(0.0), 1.0),
            Corner::Radius(0.5),
            Color::white(0.10),
        );
        p.stroke(r.shrink(0.5), Corner::Radius(radius), 1.0, Color::rgba(1.0, 1.0, 1.0, 0.10));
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
    let delay = (index.min(12) as f32) * 0.030;
    let elapsed = (ui.ctx.time - seen_at) as f32;
    if elapsed < delay {
        let wait_ms = ((delay - elapsed) * 1000.0).ceil().clamp(8.0, 35.0) as u64;
        ui.ctx.request_repaint_after(Duration::from_millis(wait_ms));
    }
    let target = if elapsed >= delay { 1.0 } else { 0.0 };
    ui.ctx.animate(id.with("stagger-appear"), target, silky())
}

pub fn paint_seal(ui: &mut Ui, id_salt: impl std::hash::Hash, center: Vec2, diameter: f32) {
    let r = Rect::from_center_size(center, Vec2::splat(diameter));
    let id = ui.make_id(id_salt);
    let _ = ui.glass(id.with("seal"), r, Corner::Capsule, theme::SEAL, false);
    let mut p = ui.painter();
    p.shadow(r, Corner::Capsule, 10.0, Color::rgba(0.0, 0.0, 0.0, 0.55));
    p.gradient(r, Corner::Capsule, Color::rgba(0.18, 0.18, 0.20, 0.90), Color::rgba(0.08, 0.08, 0.10, 0.92), vec2(0.2, 1.0));
    p.stroke(r.shrink(0.5), Corner::Capsule, 1.2, Color::white(0.75));
    p.icon(center, diameter * 0.48, Icon::Check, Color::WHITE);
}

pub fn hairline(ui: &mut Ui, width: f32, alpha: f32) {
    let r = ui.allocate(vec2(width, 1.0));
    ui.painter().fill(r, 0.0, Color::rgba(1.0, 1.0, 1.0, alpha));
}