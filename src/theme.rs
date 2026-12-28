use rust_glass::Painter;
use rust_glass::prelude::*;

pub const BG_TOP: Color = Color::hex(0x0B0B0D);
pub const BG_MID: Color = Color::hex(0x050507);
pub const BG_BOTTOM: Color = Color::hex(0x000000);

pub const GRAPHITE_1: Color = Color::hex(0x09090B);
pub const GRAPHITE_2: Color = Color::hex(0x111114);
pub const GRAPHITE_3: Color = Color::hex(0x19191E);

pub const ACCENT: Color = Color::hex(0xE4E4E7);
pub const ACCENT_BRIGHT: Color = Color::hex(0xFFFFFF);
pub const ACCENT_DEEP: Color = Color::hex(0x9E9EA8);

pub const TEXT: Color = Color::hex(0xF4F4F5);
pub const TEXT_WHITE: Color = Color::hex(0xFFFFFF);
pub const TEXT_SOFT: Color = Color::hex(0xC8C8D0);
pub const TEXT_DIM: Color = Color::hex(0x888892);
pub const TEXT_FAINT: Color = Color::hex(0x5A5A64);

pub const SALE: Color = Color::hex(0x4FAF6C);
pub const SALE_BRIGHT: Color = Color::hex(0x72D18E);
pub const SALE_SOFT: Color = Color::hex(0xB4E8C3);
pub const SALE_INK: Color = Color::hex(0x09160D);

pub const DANGER: Color = Color::hex(0xD64E4E);
pub const DANGER_BRIGHT: Color = Color::hex(0xEE7676);
pub const DANGER_SOFT: Color = Color::hex(0xF6B0B0);
pub const DANGER_DEEP: Color = Color::hex(0x8F2F2F);

pub const HAIRLINE: Color = Color::rgba(1.0, 1.0, 1.0, 0.08);
pub const HAIRLINE_STRONG: Color = Color::rgba(1.0, 1.0, 1.0, 0.16);
pub const FILL_SOFT: Color = Color::rgba(1.0, 1.0, 1.0, 0.04);
pub const FILL_STRONG: Color = Color::rgba(1.0, 1.0, 1.0, 0.085);

const TINT_TOPBAR: Color = Color::rgba(0.03, 0.03, 0.035, 0.82);
const TINT_CARD: Color = Color::rgba(0.04, 0.04, 0.048, 0.78);
const TINT_PANEL: Color = Color::rgba(0.035, 0.035, 0.042, 0.90);
const TINT_CONTROL: Color = Color::rgba(0.055, 0.055, 0.064, 0.78);
const TINT_SEARCH: Color = Color::rgba(0.050, 0.050, 0.058, 0.80);

pub const TOPBAR: Material = Material {
    refraction: 18.0,
    depth: 14.0,
    outer_refraction: 2.0,
    outer_depth: 2.5,
    pinch: 0.0,
    pinch_width: 18.0,
    sideways: 0.0,
    dispersion: 0.02,
    corner_dispersion: 0.0,
    blur: 22.0,
    magnify: 1.0,
    light_range: (0.03, 0.12),
    dark_range: (0.01, 0.08),
    saturation: 1.06,
    rim: 0.24,
    rim_width: 0.85,
    rim_base: 0.09,
    dark_edge: 0.45,
    light_spill: 0.05,
    inner_glow: 0.03,
    inner_shadow: 0.08,
    shadow: 0.55,
    shadow_radius: 26.0,
    shadow_y: 8.0,
    shadow_tint: 0.25,
    tint: Some(TINT_TOPBAR),
    tint_follow: 0.45,
    glass_tint_response: 0.18,
    liquidity: 0.38,
};

pub const CARD_GLASS: Material = Material {
    refraction: 18.0,
    depth: 13.0,
    outer_refraction: 2.5,
    outer_depth: 3.0,
    pinch: 0.0,
    pinch_width: 18.0,
    sideways: 0.0,
    dispersion: 0.03,
    corner_dispersion: 0.0,
    blur: 20.0,
    magnify: 1.0,
    light_range: (0.04, 0.15),
    dark_range: (0.02, 0.10),
    saturation: 1.08,
    rim: 0.30,
    rim_width: 0.90,
    rim_base: 0.10,
    dark_edge: 0.40,
    light_spill: 0.06,
    inner_glow: 0.04,
    inner_shadow: 0.06,
    shadow: 0.52,
    shadow_radius: 28.0,
    shadow_y: 14.0,
    shadow_tint: 0.30,
    tint: Some(TINT_CARD),
    tint_follow: 0.48,
    glass_tint_response: 0.20,
    liquidity: 0.48,
};

pub const PANEL: Material = Material {
    refraction: 22.0,
    depth: 16.0,
    blur: 24.0,
    dispersion: 0.03,
    light_range: (0.04, 0.15),
    dark_range: (0.02, 0.10),
    saturation: 1.08,
    rim: 0.34,
    rim_width: 0.95,
    rim_base: 0.12,
    dark_edge: 0.42,
    light_spill: 0.06,
    inner_glow: 0.04,
    inner_shadow: 0.06,
    shadow: 0.70,
    shadow_radius: 42.0,
    shadow_y: 20.0,
    shadow_tint: 0.30,
    tint: Some(TINT_PANEL),
    tint_follow: 0.42,
    glass_tint_response: 0.20,
    liquidity: 0.42,
    ..Material::THICK
};

pub const CONTROL: Material = Material {
    refraction: 14.0,
    depth: 10.0,
    outer_refraction: 1.8,
    outer_depth: 2.2,
    pinch: 0.0,
    pinch_width: 16.0,
    sideways: 0.0,
    dispersion: 0.02,
    corner_dispersion: 0.0,
    magnify: 1.0,
    blur: 12.0,
    light_range: (0.04, 0.14),
    dark_range: (0.02, 0.10),
    saturation: 1.05,
    rim: 0.28,
    rim_width: 0.85,
    rim_base: 0.10,
    dark_edge: 0.35,
    light_spill: 0.06,
    inner_glow: 0.03,
    inner_shadow: 0.05,
    shadow: 0.30,
    shadow_radius: 16.0,
    shadow_y: 6.0,
    shadow_tint: 0.25,
    tint: Some(TINT_CONTROL),
    tint_follow: 0.45,
    glass_tint_response: 0.18,
    liquidity: 0.45,
};

pub const SEARCH_PILL: Material = Material {
    refraction: 12.0,
    depth: 9.0,
    outer_refraction: 1.5,
    outer_depth: 2.0,
    pinch: 0.0,
    pinch_width: 14.0,
    sideways: 0.0,
    dispersion: 0.02,
    corner_dispersion: 0.0,
    magnify: 1.0,
    blur: 14.0,
    light_range: (0.04, 0.14),
    dark_range: (0.02, 0.10),
    saturation: 1.05,
    rim: 0.26,
    rim_width: 0.85,
    rim_base: 0.10,
    dark_edge: 0.32,
    light_spill: 0.05,
    inner_glow: 0.03,
    inner_shadow: 0.05,
    shadow: 0.22,
    shadow_radius: 14.0,
    shadow_y: 4.0,
    shadow_tint: 0.20,
    tint: Some(TINT_SEARCH),
    tint_follow: 0.42,
    glass_tint_response: 0.16,
    liquidity: 0.40,
};

pub const SEAL: Material = Material {
    refraction: 10.0,
    depth: 6.0,
    outer_refraction: 1.2,
    outer_depth: 1.4,
    pinch: 0.0,
    pinch_width: 8.0,
    sideways: 0.0,
    dispersion: 0.04,
    corner_dispersion: 0.0,
    magnify: 1.0,
    blur: 6.0,
    light_range: (0.08, 0.24),
    dark_range: (0.04, 0.14),
    saturation: 1.08,
    rim: 0.50,
    rim_width: 1.0,
    rim_base: 0.20,
    dark_edge: 0.32,
    light_spill: 0.10,
    inner_glow: 0.08,
    inner_shadow: 0.08,
    shadow: 0.42,
    shadow_radius: 10.0,
    shadow_y: 3.0,
    shadow_tint: 0.30,
    tint: Some(Color::rgba(0.14, 0.14, 0.16, 0.72)),
    tint_follow: 0.50,
    glass_tint_response: 0.25,
    liquidity: 0.30,
};

pub fn set_lean(ctx: &mut Context, lean: bool) {
    ctx.theme.reduce_transparency = lean;
    ctx.theme.reduce_motion = lean;
}

pub fn apply(ctx: &mut Context) {
    let t = &mut ctx.theme;
    t.dark = true;
    t.accent = ACCENT;
    t.glass_tint = 0.16;
    t.control_height = 36.0;
    t.body_size = 13.0;
    t.caption_size = 11.5;
    t.title_size = 21.0;
    t.spacing = 10.0;
    t.regular = SEARCH_PILL;
    t.thick = PANEL;
    t.lens = Material { tint: None, ..Material::LENS };
}

pub fn paint_backdrop(ctx: &mut Context, _time: f64, art: Option<(ImageId, f32, u32, u32)>) {
    let outer_edge = ctx.screen.shrink(0.5);
    let screen = ctx.screen.expand(64.0);
    let (w, h) = (screen.width(), screen.height());
    let mut p = ctx.background();

    p.gradient(
        Rect::from_min_size(screen.min, vec2(w, h * 0.55)),
        0.0,
        BG_TOP,
        BG_MID,
        vec2(0.0, 1.0),
    );
    p.gradient(
        Rect::from_min_size(vec2(screen.min.x, screen.min.y + h * 0.54), vec2(w, h * 0.46)),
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
        p.image(art_rect, 0.0, img, uv, Color::white(0.14 * alpha));
        p.fill(screen, 0.0, Color::rgba(0.0, 0.0, 0.0, 0.72 * alpha));
    }

    p.gradient(
        rect(screen.min.x, screen.min.y, w, h * 0.28),
        0.0,
        Color::rgba(1.0, 1.0, 1.0, 0.025),
        Color::rgba(1.0, 1.0, 1.0, 0.0),
        vec2(0.0, 1.0),
    );

    p.stroke(outer_edge, 0.0, 1.0, Color::rgba(1.0, 1.0, 1.0, 0.07));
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