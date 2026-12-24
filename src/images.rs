//! Image fetching, disk cache, decoding and resizing. Runs on the image worker
//! threads; the UI thread receives [`crate::net::ImageData`] through an event
//! and uploads it to the GPU itself.

use std::path::PathBuf;

use crate::net::{ImageData, ImageKey};
use crate::store;

fn disk_path(url: &str) -> PathBuf {
    store::images_dir().join(format!("{}.img", store::url_key(url)))
}

fn save_to_cache(url: &str, bytes: &[u8]) {
    if std::fs::create_dir_all(store::images_dir()).is_err() {
        return;
    }
    let path = disk_path(url);
    let tmp = path.with_extension("img.tmp");
    if std::fs::write(&tmp, bytes).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

/// Loads one image at (at most) `key.max_w` pixels wide. Cached bytes that
/// fail to decode are discarded and fetched once more.
pub fn load_image(key: &ImageKey) -> Result<ImageData, String> {
    if let Some(path) = key.url.strip_prefix("local:") {
        let bytes = std::fs::read(path).map_err(|e| format!("local image: {e}"))?;
        return decode_and_resize(&bytes, key.max_w);
    }
    let path = disk_path(&key.url);
    if let Ok(bytes) = std::fs::read(&path)
        && !bytes.is_empty()
    {
        if let Ok(data) = decode_and_resize(&bytes, key.max_w) {
            return Ok(data);
        }
        let _ = std::fs::remove_file(&path);
    }
    let bytes = crate::http::get(&key.url, 25, 24 * 1024 * 1024)?;
    let data = decode_and_resize(&bytes, key.max_w)?;
    save_to_cache(&key.url, &bytes);
    Ok(data)
}

/// Decodes JPEG or PNG (what Steam's CDN serves) into RGBA8, downscaled so it
/// is no wider than `max_w`.
pub fn decode_and_resize(bytes: &[u8], max_w: u32) -> Result<ImageData, String> {
    let is_png = bytes.starts_with(&[0x89, b'P', b'N', b'G']);
    let (w, h, rgba) = if is_png { decode_png(bytes)? } else { decode_jpeg(bytes)? };
    if w == 0 || h == 0 {
        return Err("image has no pixels".into());
    }
    let max_w = max_w.max(16);
    if w <= max_w {
        return Ok(ImageData { width: w, height: h, pixels: rgba });
    }
    let nw = max_w;
    let nh = ((h as f64 * max_w as f64 / w as f64).round() as u32).max(1);
    let pixels = resize_area(&rgba, w, h, nw, nh);
    Ok(ImageData { width: nw, height: nh, pixels })
}

fn decode_jpeg(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut dec = jpeg_decoder::Decoder::new(bytes);
    let pixels = dec.decode().map_err(|e| format!("jpeg: {e}"))?;
    let info = dec.info().ok_or_else(|| "jpeg: missing header info".to_string())?;
    let (w, h) = (info.width as u32, info.height as u32);
    let n = (w as usize) * (h as usize);
    let rgba = match info.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => {
            let mut out = Vec::with_capacity(n * 4);
            for px in pixels.chunks_exact(3) {
                out.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
            out
        }
        jpeg_decoder::PixelFormat::L8 => {
            let mut out = Vec::with_capacity(n * 4);
            for &g in &pixels {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        jpeg_decoder::PixelFormat::CMYK32 => {
            let mut out = Vec::with_capacity(n * 4);
            for px in pixels.chunks_exact(4) {
                let (c, m, y, k) = (px[0] as u32, px[1] as u32, px[2] as u32, px[3] as u32);
                let f = |a: u32| -> u8 {
                    // Adobe-style CMYK stored inverted: value is (255 - ink).
                    let v = (a * k) / 255 + a;
                    (255u32.saturating_sub(v.min(255))) as u8
                };
                out.extend_from_slice(&[f(c), f(m), f(y), 255]);
            }
            out
        }
        jpeg_decoder::PixelFormat::L16 => {
            let mut out = Vec::with_capacity(n * 4);
            for px in pixels.chunks_exact(2) {
                let g = px[0];
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
    };
    if pixels.len() < n * 3 && !matches!(info.pixel_format, jpeg_decoder::PixelFormat::L8) {
        return Err("jpeg: truncated data".into());
    }
    Ok((w, h, rgba))
}

fn decode_png(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| format!("png: {e}"))?;
    let buf_size = reader.output_buffer_size().ok_or_else(|| "png: image too large".to_string())?;
    let mut buf = vec![0u8; buf_size];
    let info = reader.next_frame(&mut buf).map_err(|e| format!("png: {e}"))?;
    let (w, h) = (info.width, info.height);
    let data = &buf[..info.buffer_size()];
    let n = (w as usize) * (h as usize);
    let rgba = match info.color_type {
        png::ColorType::Rgba => {
            let mut out = data.to_vec();
            out.resize(n * 4, 255);
            out
        }
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity(n * 4);
            for px in data.chunks_exact(3) {
                out.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity(n * 4);
            for &g in data.iter().take(n) {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity(n * 4);
            for px in data.chunks_exact(2).take(n) {
                out.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
            }
            out
        }
        png::ColorType::Indexed => return Err("png: indexed colour was not expanded".into()),
    };
    Ok((w, h, rgba))
}

/// High quality area-average downscale for RGBA8. Separable: horizontal pass
/// into f32, then vertical pass into the destination. Only downscales.
fn resize_area(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let sw = sw as usize;
    let sh = sh as usize;
    let dw = dw as usize;
    let dh = dh as usize;
    let sx_ratio = sw as f32 / dw as f32;
    let sy_ratio = sh as f32 / dh as f32;

    // Horizontal: sw x sh -> dw x sh, float RGBA.
    let mut tmp = vec![0f32; dw * sh * 4];
    for y in 0..sh {
        let row = &src[y * sw * 4..(y + 1) * sw * 4];
        for x in 0..dw {
            let x0 = x as f32 * sx_ratio;
            let x1 = (x + 1) as f32 * sx_ratio;
            let start = x0.floor() as usize;
            let end = (x1.ceil() as usize).clamp(start + 1, sw);
            let mut acc = [0f32; 4];
            let mut wsum = 0f32;
            for sx in start..end {
                let left = (sx as f32).max(x0);
                let right = ((sx + 1) as f32).min(x1);
                let w = (right - left).max(0.0);
                if w <= 0.0 {
                    continue;
                }
                let px = &row[sx * 4..sx * 4 + 4];
                for c in 0..4 {
                    acc[c] += px[c] as f32 * w;
                }
                wsum += w;
            }
            let inv = if wsum > 0.0 { 1.0 / wsum } else { 0.0 };
            let o = (y * dw + x) * 4;
            for c in 0..4 {
                tmp[o + c] = acc[c] * inv;
            }
        }
    }

    // Vertical: dw x sh -> dw x dh.
    let mut out = vec![0u8; dw * dh * 4];
    for y in 0..dh {
        let y0 = y as f32 * sy_ratio;
        let y1 = (y + 1) as f32 * sy_ratio;
        let start = y0.floor() as usize;
        let end = (y1.ceil() as usize).clamp(start + 1, sh);
        for x in 0..dw {
            let mut acc = [0f32; 4];
            let mut wsum = 0f32;
            for sy in start..end {
                let top = (sy as f32).max(y0);
                let bottom = ((sy + 1) as f32).min(y1);
                let w = (bottom - top).max(0.0);
                if w <= 0.0 {
                    continue;
                }
                let o = (sy * dw + x) * 4;
                for c in 0..4 {
                    acc[c] += tmp[o + c] * w;
                }
                wsum += w;
            }
            let inv = if wsum > 0.0 { 1.0 / wsum } else { 0.0 };
            let o = (y * dw + x) * 4;
            for c in 0..4 {
                out[o + c] = (acc[c] * inv).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn area_resize_averages_solid_colour() {
        let src = vec![200u8; 8 * 8 * 4];
        let out = resize_area(&src, 8, 8, 3, 3);
        assert_eq!(out.len(), 3 * 3 * 4);
        assert!(out.iter().all(|&v| v == 200));
    }

    #[test]
    fn area_resize_preserves_corners() {
        // 2x2: one red pixel top-left, rest black -> resized 1x1 is dark red quadrant.
        let mut src = vec![0u8; 2 * 2 * 4];
        // Opaque pixels, red only in the top-left; the other three are black.
        for p in 0..4 {
            src[p * 4 + 3] = 255;
        }
        src[0] = 255;
        let out = resize_area(&src, 2, 2, 1, 1);
        assert_eq!(out[0], 64);
        assert_eq!(out[3], 255);
    }
}
