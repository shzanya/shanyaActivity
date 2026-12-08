use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use eframe::egui::{Color32, ColorImage, Context, TextureHandle, TextureId, TextureOptions};

use crate::win::appinfo;

#[derive(Clone, Copy, Debug)]
pub struct AppVisual {
    pub icon: Option<TextureId>,
    pub accent: Color32,
}

#[derive(Default)]
pub struct AppVisuals {
    cache: HashMap<String, (Option<TextureHandle>, Color32)>,
}

impl AppVisuals {
    pub fn get(&mut self, ctx: &Context, path: &str, name: &str) -> AppVisual {
        let key = if path.is_empty() { name } else { path };
        let (texture, accent) = self.cache.entry(key.to_owned()).or_insert_with(|| {
            let icon = (!path.is_empty()).then(|| appinfo::icon_rgba(path)).flatten();
            let accent = icon.as_ref().and_then(|i| dominant_color(&i.rgba)).unwrap_or_else(|| hashed_color(name));
            let texture = icon.map(|i| {
                let image = ColorImage::from_rgba_unmultiplied([i.width, i.height], &i.rgba);
                ctx.load_texture(path, image, TextureOptions::LINEAR)
            });
            (texture, accent)
        });
        AppVisual { icon: texture.as_ref().map(TextureHandle::id), accent: *accent }
    }
}

const HUE_BINS: usize = 12;

fn dominant_color(rgba: &[u8]) -> Option<Color32> {
    let mut bins = [(0.0f32, [0.0f32; 3]); HUE_BINS];
    for px in rgba.as_chunks::<4>().0 {
        let alpha = f32::from(px[3]) / 255.0;
        let (h, s, v) = rgb_to_hsv(px[0], px[1], px[2]);
        let weight = alpha * s * s * v;
        if weight < 0.02 {
            continue;
        }
        let bin = &mut bins[((h * HUE_BINS as f32) as usize).min(HUE_BINS - 1)];
        bin.0 += weight;
        for (sum, channel) in bin.1.iter_mut().zip(&px[..3]) {
            *sum += f32::from(*channel) * weight;
        }
    }
    let (weight, sums) = bins.into_iter().max_by(|a, b| a.0.total_cmp(&b.0))?;
    if weight < 1.0 {
        return None;
    }
    let [r, g, b] = sums.map(|c| (c / weight) as u8);
    Some(vivid(r, g, b))
}

fn hashed_color(name: &str) -> Color32 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    name.hash(&mut hasher);
    let hue = (hasher.finish() % 360) as f32 / 360.0;
    let [r, g, b] = hsv_to_rgb(hue, 0.55, 0.92);
    Color32::from_rgb(r, g, b)
}

fn vivid(r: u8, g: u8, b: u8) -> Color32 {
    let (h, s, _) = rgb_to_hsv(r, g, b);
    let [r, g, b] = hsv_to_rgb(h, s.clamp(0.45, 0.8), 0.95);
    Color32::from_rgb(r, g, b)
}

fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let [r, g, b] = [r, g, b].map(|c| f32::from(c) / 255.0);
    let max = r.max(g).max(b);
    let delta = max - r.min(g).min(b);
    let hue = if delta == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / delta).rem_euclid(6.0)
    } else if max == g {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    } / 6.0;
    let saturation = if max == 0.0 { 0.0 } else { delta / max };
    (hue, saturation, max)
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    let sector = (h.rem_euclid(1.0) * 6.0).floor();
    let f = h.rem_euclid(1.0) * 6.0 - sector;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - f * s), v * (1.0 - (1.0 - f) * s));
    let (r, g, b) = match sector as u8 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    [r, g, b].map(|c| (c * 255.0).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_roundtrip() {
        let (h, s, v) = rgb_to_hsv(200, 40, 120);
        assert_eq!(hsv_to_rgb(h, s, v), [200, 40, 120]);
    }

    #[test]
    fn picks_dominant_hue_and_skips_grey() {
        let mut icon = Vec::new();
        for _ in 0..50 {
            icon.extend_from_slice(&[30, 120, 240, 255]);
        }
        for _ in 0..80 {
            icon.extend_from_slice(&[128, 128, 128, 255]);
        }
        let color = dominant_color(&icon).unwrap();
        assert!(color.b() > color.r() && color.b() > color.g());
        assert!(dominant_color(&[128, 128, 128, 255].repeat(100)).is_none());
    }
}
