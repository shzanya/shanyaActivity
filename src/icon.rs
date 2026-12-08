type Rgb = [f32; 3];
type Point = [f32; 2];

const BG_TOP: Rgb = hex(0x2d1b2e);
const BG_BOTTOM: Rgb = hex(0x140e16);
const NEON: Rgb = hex(0xf59ac0);
const ROSE: Rgb = hex(0xd9a6b6);
const CREAM: Rgb = hex(0xf5e8ed);

const fn hex(value: u32) -> Rgb {
    [((value >> 16) & 0xff) as f32 / 255.0, ((value >> 8) & 0xff) as f32 / 255.0, (value & 0xff) as f32 / 255.0]
}

pub fn render(size: usize) -> Vec<u8> {
    let px = 1.0 / size as f32;
    let mut rgba = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let [r, g, b, a] = shade([(x as f32 + 0.5) * px, (y as f32 + 0.5) * px], px);
            rgba.extend([r, g, b, a].map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8));
        }
    }
    rgba
}

fn shade(p: Point, px: f32) -> [f32; 4] {
    let body = coverage(rounded_rect(p, [0.5, 0.5], [0.47, 0.47], 0.21), px);
    if body <= 0.0 {
        return [0.0; 4];
    }
    let mut color = lerp(BG_TOP, BG_BOTTOM, p[1]);

    let frame = rounded_rect(p, [0.5, 0.5], [0.355, 0.355], 0.14).abs() - 0.017;
    color = lerp(color, NEON, (-frame.max(0.0) / 0.045).exp() * 0.42);
    color = lerp(color, NEON, coverage(frame, px));

    for (i, height) in [0.13_f32, 0.22, 0.32].into_iter().enumerate() {
        let x = 0.29 + i as f32 * 0.105;
        let bar = rounded_rect(p, [x, 0.70 - height / 2.0], [0.036, height / 2.0], 0.022);
        color = lerp(color, lerp(ROSE, NEON, height / 0.32), coverage(bar, px));
    }

    let center = [0.665, 0.37];
    let ring = (length(sub(p, center)) - 0.105).abs() - 0.017;
    color = lerp(color, CREAM, coverage(ring, px));
    for tip in [[0.665, 0.305], [0.71, 0.395]] {
        color = lerp(color, CREAM, coverage(segment(p, center, tip) - 0.014, px));
    }

    color = lerp(color, CREAM, coverage(sparkle(sub(p, [0.70, 0.66]), 0.06), px));
    [color[0], color[1], color[2], body]
}

fn coverage(distance: f32, px: f32) -> f32 {
    (0.5 - distance / px).clamp(0.0, 1.0)
}

fn rounded_rect(p: Point, center: Point, half: Point, radius: f32) -> f32 {
    let q = [(p[0] - center[0]).abs() - half[0] + radius, (p[1] - center[1]).abs() - half[1] + radius];
    length([q[0].max(0.0), q[1].max(0.0)]) + q[0].max(q[1]).min(0.0) - radius
}

fn segment(p: Point, a: Point, b: Point) -> f32 {
    let (pa, ba) = (sub(p, a), sub(b, a));
    let h = ((pa[0] * ba[0] + pa[1] * ba[1]) / (ba[0] * ba[0] + ba[1] * ba[1])).clamp(0.0, 1.0);
    length([pa[0] - ba[0] * h, pa[1] - ba[1] * h])
}

fn sparkle(p: Point, size: f32) -> f32 {
    let q = [p[0].abs() / size, p[1].abs() / size];
    (q[0].sqrt() + q[1].sqrt() - 1.0) * size * 0.5
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

fn length(p: Point) -> f32 {
    (p[0] * p[0] + p[1] * p[1]).sqrt()
}

fn lerp(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
