//! SteamBro's look: the exact frosted dark-glass palette from `large_mode.py`
//! (`#10121a` / `#0b0d14` / `#08090d` obsidian canvas, `#38bdf8` cyan-sky and
//! `#2563eb` cobalt accents, `#10b981` emerald for added/discounts, `#ef4444`
//! for danger).

use rust_glass::Painter;
use rust_glass::prelude::*;

pub const BG_TOP: Color = Color::hex(0x10121A);
pub const BG_MID: Color = Color::hex(0x0B0D14);
pub const BG_BOTTOM: Color = Color::hex(0x08090D);

pub const ACCENT: Color = Color::hex(0x38BDF8);
pub const ACCENT_BRIGHT: Color = Color::hex(0x7DD3FC);
pub const ACCENT_DEEP: Color = Color::hex(0x2563EB);

pub const TEXT: Color = Color::hex(0xFFFFFF);
pub const TEXT_WHITE: Color = Color::hex(0xF8FAFC);
pub const TEXT_SOFT: Color = Color::hex(0xCBD5E1);
pub const TEXT_DIM: Color = Color::hex(0x94A3B8);
pub const TEXT_FAINT: Color = Color::hex(0x64748B);

pub const SALE: Color = Color::hex(0x10B981);
pub const SALE_BRIGHT: Color = Color::hex(0x34D399);
pub const SALE_SOFT: Color = Color::hex(0x6EE7B7);
pub const SALE_INK: Color = Color::hex(0x04210F);

pub const DANGER: Color = Color::hex(0xEF4444);
pub const DANGER_BRIGHT: Color = Color::hex(0xF87171);
pub const DANGER_SOFT: Color = Color::hex(0xFCA5A5);

pub const HAIRLINE: Color = Color::rgba(1.0, 1.0, 1.0, 0.10);
pub const HAIRLINE_STRONG: Color = Color::rgba(1.0, 1.0, 1.0, 0.18);
pub const FILL_SOFT: Color = Color::rgba(1.0, 1.0, 1.0, 0.045);
pub const FILL_STRONG: Color = Color::rgba(1.0, 1.0, 1.0, 0.09);

pub const TOPBAR: Material = Material {
    refraction: 20.0,
    depth: 16.0,
    outer_refraction: 2.5,
    outer_depth: 3.0,
    pinch: 0.0,
    pinch_width: 20.0,
    sideways: 0.0,
    dispersion: 0.05,
    corner_dispersion: 0.0,
    blur: 18.0,
    magnify: 1.0,
    light_range: (0.04, 0.14),
    dark_range: (0.02, 0.10),
    saturation: 1.30,
    rim: 0.22,
    rim_width: 0.85,
    rim_base: 0.08,
    dark_edge: 0.40,
    light_spill: 0.06,
    inner_glow: 0.03,
    inner_shadow: 0.08,
    shadow: 0.45,
    shadow_radius: 24.0,
    shadow_y: 8.0,
    shadow_tint: 0.35,
    tint: Some(Color::rgba(0.039, 0.051, 0.082, 0.78)),
    tint_follow: 0.50,
    glass_tint_response: 0.20,
    liquidity: 0.35,
};

pub const CARD_GLASS: Material = Material {
    refraction: 20.0,
    depth: 14.0,
    outer_refraction: 3.0,
    outer_depth: 3.5,
    pinch: 0.0,
    pinch_width: 20.0,
    sideways: 0.0,
    dispersion: 0.07,
    corner_dispersion: 0.0,
    blur: 16.0,
    magnify: 1.0,
    light_range: (0.06, 0.18),
    dark_range: (0.03, 0.12),
    saturation: 1.35,
    rim: 0.30,
    rim_width: 0.9,
    rim_base: 0.10,
    dark_edge: 0.36,
    light_spill: 0.08,
    inner_glow: 0.04,
    inner_shadow: 0.06,
    shadow: 0.40,
    shadow_radius: 26.0,
    shadow_y: 12.0,
    shadow_tint: 0.45,
    tint: Some(Color::rgba(0.047, 0.063, 0.102, 0.72)),
    tint_follow: 0.52,
    glass_tint_response: 0.24,
    liquidity: 0.45,
};

pub const PANEL: Material = Material {
    refraction: 24.0,
    depth: 18.0,
    blur: 22.0,
    dispersion: 0.08,
    light_range: (0.06, 0.18),
    dark_range: (0.03, 0.12),
    saturation: 1.35,
    rim: 0.34,
    rim_width: 0.95,
    rim_base: 0.12,
    dark_edge: 0.38,
    light_spill: 0.08,
    inner_glow: 0.04,
    inner_shadow: 0.06,
    shadow: 0.62,
    shadow_radius: 40.0,
    shadow_y: 18.0,
    shadow_tint: 0.45,
    tint: Some(Color::rgba(0.043, 0.055, 0.086, 0.88)),
    tint_follow: 0.45,
    glass_tint_response: 0.22,
    liquidity: 0.40,
    ..Material::THICK
};

pub const CONTROL: Material = Material {
    refraction: 14.0,
    depth: 10.0,
    outer_refraction: 2.0,
    outer_depth: 2.5,
    pinch: 0.0,
    pinch_width: 18.0,
    sideways: 0.0,
    dispersion: 0.06,
    corner_dispersion: 0.0,
    magnify: 1.0,
    blur: 10.0,
    light_range: (0.05, 0.16),
    dark_range: (0.03, 0.12),
    saturation: 1.30,
    rim: 0.28,
    rim_width: 0.85,
    rim_base: 0.10,
    dark_edge: 0.32,
    light_spill: 0.07,
    inner_glow: 0.03,
    inner_shadow: 0.05,
    shadow: 0.24,
    shadow_radius: 16.0,
    shadow_y: 5.0,
    shadow_tint: 0.4,
    tint: Some(Color::rgba(0.059, 0.078, 0.125, 0.72)),
    tint_follow: 0.50,
    glass_tint_response: 0.20,
    liquidity: 0.48,
};

pub const SEARCH_PILL: Material = Material {
    refraction: 12.0,
    depth: 9.0,
    outer_refraction: 1.5,
    outer_depth: 2.0,
    pinch: 0.0,
    pinch_width: 14.0,
    sideways: 0.0,
    dispersion: 0.05,
    corner_dispersion: 0.0,
    magnify: 1.0,
    blur: 12.0,
    light_range: (0.05, 0.16),
    dark_range: (0.03, 0.12),
    saturation: 1.25,
    rim: 0.26,
    rim_width: 0.85,
    rim_base: 0.10,
    dark_edge: 0.30,
    light_spill: 0.06,
    inner_glow: 0.03,
    inner_shadow: 0.05,
    shadow: 0.16,
    shadow_radius: 12.0,
    shadow_y: 3.0,
    shadow_tint: 0.3,
    tint: Some(Color::rgba(0.059, 0.078, 0.129, 0.76)),
    tint_follow: 0.45,
    glass_tint_response: 0.18,
    liquidity: 0.40,
};

pub fn apply(ctx: &mut Context) {
    let t = &mut ctx.theme;
    t.dark = true;
    t.accent = ACCENT;
    t.glass_tint = 0.20;
    t.control_height = 36.0;
    t.body_size = 13.0;
    t.caption_size = 11.5;
    t.title_size = 21.0;
    t.spacing = 10.0;
    t.regular = SEARCH_PILL;
    t.thick = PANEL;
    t.lens = Material { tint: None, ..Material::LENS };
}

pub fn paint_backdrop(ctx: &mut Context, time: f64, art: Option<(ImageId, f32, u32, u32)>) {
    let outer_edge = ctx.screen.shrink(0.5);
    let screen = ctx.screen.expand(64.0);
    let (w, h) = (screen.width(), screen.height());
    let t = time as f32;
    let mut p = ctx.background();

    p.gradient(
        Rect::from_min_size(screen.min, vec2(w, h * 0.56)),
        0.0,
        BG_TOP,
        BG_MID,
        vec2(0.0, 1.0),
    );
    p.gradient(
        Rect::from_min_size(vec2(screen.min.x, screen.min.y + h * 0.55), vec2(w, h * 0.45)),
        0.0,
        BG_MID,
        BG_BOTTOM,
        vec2(0.0, 1.0),
    );

    if let Some((img, alpha, iw, ih)) = art
        && alpha > 0.004
    {
        let art_rect = Rect::from_min_size(screen.min, vec2(w, h * 1.02));
        let uv = cover_uv_px(iw, ih, art_rect.width(), art_rect.height());
        p.image(art_rect, 0.0, img, uv, Color::white(0.16 * alpha));
        p.fill(screen, 0.0, Color::rgba(0.039, 0.047, 0.078, 0.62 * alpha));
    }

    let g_left = vec2(
        screen.min.x + w * (0.14 + 0.045 * (t * 0.065).sin()),
        screen.min.y + h * (0.04 + 0.035 * (t * 0.052).cos()),
    );
    blob(&mut p, g_left, w * 0.44, Color::rgba(56.0 / 255.0, 189.0 / 255.0, 248.0 / 255.0, 0.14));
    blob(&mut p, g_left, w * 0.30, Color::rgba(37.0 / 255.0, 99.0 / 255.0, 235.0 / 255.0, 0.10));

    let g_right = vec2(
        screen.min.x + w * (0.85 + 0.04 * (t * 0.058 + 1.4).cos()),
        screen.min.y + h * (0.16 + 0.05 * (t * 0.046 + 0.8).sin()),
    );
    blob(&mut p, g_right, w * 0.38, Color::rgba(37.0 / 255.0, 99.0 / 255.0, 235.0 / 255.0, 0.12));

    let g_mid = vec2(
        screen.min.x + w * (0.50 + 0.08 * (t * 0.042 + 2.1).sin()),
        screen.min.y + h * (0.68 + 0.06 * (t * 0.038 + 0.5).cos()),
    );
    blob(&mut p, g_mid, w * 0.42, Color::rgba(37.0 / 255.0, 99.0 / 255.0, 235.0 / 255.0, 0.085));

    let g_sky = vec2(
        screen.min.x + w * (0.36 + 0.07 * (t * 0.049 + 3.0).cos()),
        screen.min.y + h * (0.42 + 0.05 * (t * 0.041 + 1.7).sin()),
    );
    blob(&mut p, g_sky, w * 0.28, Color::rgba(56.0 / 255.0, 189.0 / 255.0, 248.0 / 255.0, 0.07));

    p.gradient(
        rect(screen.min.x, screen.min.y, w, h * 0.34),
        0.0,
        Color::rgba(1.0, 1.0, 1.0, 0.025),
        Color::rgba(1.0, 1.0, 1.0, 0.0),
        vec2(0.15, 1.0),
    );

    p.stroke(outer_edge, 0.0, 1.0, Color::rgba(1.0, 1.0, 1.0, 0.085));
}

fn blob(p: &mut Painter, center: Vec2, radius: f32, color: Color) {
    const LAYERS: usize = 20;
    let total = color.a.clamp(0.0, 0.98);
    if total <= 0.001 || radius <= 1.0 {
        return;
    }
    let a = 1.0 - (1.0 - total).powf(1.0 / LAYERS as f32);
    let layered = Color::rgba(color.r, color.g, color.b, a);
    for i in 0..LAYERS {
        let f = 1.0 - i as f32 / LAYERS as f32;
        let r = radius * f;
        p.fill(
            Rect::from_center_size(center, Vec2::splat(r * 2.0)),
            Corner::Radius(r),
            layered,
        );
    }
}

pub fn cover_uv(iw: f32, ih: f32, w: f32, h: f32) -> Rect {
    if iw <= 0.0 || ih <= 0.0 || w <= 0.0 || h <= 0.0 {
        return Rect::EVERYTHING;
    }
    let img_aspect = iw / ih;
    let box_aspect = w / h;
    if img_aspect > box_aspect {
        let u = box_aspect / img_aspect;
        Rect { min: vec2((1.0 - u) * 0.5, 0.0), max: vec2((1.0 + u) * 0.5, 1.0) }
    } else {
        let v = img_aspect / box_aspect;
        Rect { min: vec2(0.0, (1.0 - v) * 0.5), max: vec2(1.0, (1.0 + v) * 0.5) }
    }
}

pub fn cover_uv_px(iw: u32, ih: u32, w: f32, h: f32) -> Rect {
    cover_uv(iw as f32, ih as f32, w, h)
}
