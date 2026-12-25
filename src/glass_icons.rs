//! Clean, High-Resolution Dock Icon Synthesizer (`Color` & true monochrome `Glass` modes).
//!
//! Zero external SVG dependencies required on Windows; matches Linux Atlantis's clean
//! flat-refined full-color squircle palette and true color-free monochrome Clear Liquid Glass.
//! Rendered at 128x128 master resolution with Lanczos3 downsampling to crisp 64px / 96px mipmaps.

use image::imageops::FilterType;
use image::{Rgba, RgbaImage};

const MASTER_PX: usize = 128;
const MIP_SM_PX: u32 = 64;
const MIP_LG_PX: u32 = 96;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DockIconStyle {
    /// Clean full-color rounded squircle icons (default).
    Color,
    /// True monochrome Clear Liquid Glass squircle icons (zero color wash).
    Glass,
    /// Placeholder parity variant (Linux XDG icons).
    App,
}

impl DockIconStyle {
    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "glass" | "liquid" | "crystal" | "clear" | "monochrome" => Self::Glass,
            "app" | "apps" | "original" | "system" | "xdg" => Self::App,
            _ => Self::Color,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Color => "color",
            Self::Glass => "glass",
            Self::App => "app",
        }
    }

    pub fn next(&self) -> Self {
        match self {
            Self::Color => Self::Glass,
            Self::Glass => Self::App,
            Self::App => Self::Color,
        }
    }
}

pub struct IconMip {
    sm: Vec<u8>,
    lg: Vec<u8>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GlyphKind {
    Terminal,
    Browser,
    Editor,
    Folder,
    Music,
    Launcher,
    Settings,
    Chat,
    Generic,
}

fn classify_icon(icon: &str, name: &str, cmd: &str) -> GlyphKind {
    let key = format!(
        "{} {} {}",
        icon.to_ascii_lowercase(),
        name.to_ascii_lowercase(),
        cmd.to_ascii_lowercase()
    );
    let has = |words: &[&str]| words.iter().any(|w| key.contains(w));
    if has(&["terminal", "foot", "kitty", "alacritty", "wt.exe", "shell"]) {
        GlyphKind::Terminal
    } else if has(&[
        "browser", "brave", "firefox", "chrome", "edge", "safari", "web",
    ]) {
        GlyphKind::Browser
    } else if has(&["editor", "code", "vscode", "nvim", "zed", "cursor"]) {
        GlyphKind::Editor
    } else if has(&[
        "folder", "files", "thunar", "nautilus", "explorer", "finder",
    ]) {
        GlyphKind::Folder
    } else if has(&["music", "spotify", "mpv", "vlc", "audio", "media"]) {
        GlyphKind::Music
    } else if has(&["launcher", "apps", "grid", "menu"]) {
        GlyphKind::Launcher
    } else if has(&["setting", "config", "pref", "gear"]) {
        GlyphKind::Settings
    } else if has(&["discord", "slack", "telegram", "chat", "mail", "message"]) {
        GlyphKind::Chat
    } else {
        GlyphKind::Generic
    }
}

fn color_palette(kind: GlyphKind, seed: &str) -> ([f32; 3], [f32; 3], [f32; 3]) {
    match kind {
        GlyphKind::Terminal => (
            [0.169, 0.188, 0.227],
            [0.090, 0.102, 0.129],
            [1.0, 1.0, 1.0],
        ),
        GlyphKind::Browser => (
            [0.145, 0.573, 1.000],
            [0.071, 0.322, 0.839],
            [1.0, 0.271, 0.227],
        ),
        GlyphKind::Editor => (
            [0.322, 0.282, 0.910],
            [0.208, 0.173, 0.651],
            [1.0, 1.0, 1.0],
        ),
        GlyphKind::Folder => (
            [0.314, 0.682, 1.000],
            [0.133, 0.455, 0.918],
            [1.0, 1.0, 1.0],
        ),
        GlyphKind::Music => (
            [0.133, 0.820, 0.400],
            [0.078, 0.620, 0.282],
            [1.0, 1.0, 1.0],
        ),
        GlyphKind::Launcher => (
            [0.486, 0.361, 0.980],
            [0.357, 0.227, 0.839],
            [1.0, 1.0, 1.0],
        ),
        GlyphKind::Settings => (
            [0.490, 0.525, 0.580],
            [0.306, 0.337, 0.388],
            [1.0, 1.0, 1.0],
        ),
        GlyphKind::Chat => (
            [0.227, 0.525, 1.000],
            [0.133, 0.357, 0.878],
            [1.0, 1.0, 1.0],
        ),
        GlyphKind::Generic => {
            let mut hash: u32 = 2166136261;
            for b in seed.bytes() {
                hash ^= b as u32;
                hash = hash.wrapping_mul(16777619);
            }
            const PAL: [([f32; 3], [f32; 3]); 5] = [
                ([0.145, 0.573, 1.000], [0.071, 0.322, 0.839]),
                ([0.957, 0.247, 0.369], [0.745, 0.071, 0.235]),
                ([0.063, 0.725, 0.506], [0.016, 0.471, 0.341]),
                ([0.486, 0.361, 0.980], [0.357, 0.227, 0.839]),
                ([0.961, 0.620, 0.043], [0.706, 0.325, 0.035]),
            ];
            let p = PAL[(hash as usize) % PAL.len()];
            (p.0, p.1, [1.0, 1.0, 1.0])
        }
    }
}

#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[inline]
fn sd_round_box(x: f32, y: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = x.abs() - (hx - r);
    let qy = y.abs() - (hy - r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

#[inline]
fn sd_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let pax = px - ax;
    let pay = py - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let h = ((pax * bax + pay * bay) / (bax * bax + bay * bay).max(1e-6)).clamp(0.0, 1.0);
    (pax - bax * h).hypot(pay - bay * h)
}

#[inline]
fn sd_circle(px: f32, py: f32, cx: f32, cy: f32, r: f32) -> f32 {
    (px - cx).hypot(py - cy) - r
}

#[inline]
fn sd_triangle(px: f32, py: f32, p0: (f32, f32), p1: (f32, f32), p2: (f32, f32)) -> f32 {
    let e0 = (p1.0 - p0.0, p1.1 - p0.1);
    let e1 = (p2.0 - p1.0, p2.1 - p1.1);
    let e2 = (p0.0 - p2.0, p0.1 - p2.1);
    let v0 = (px - p0.0, py - p0.1);
    let v1 = (px - p1.0, py - p1.1);
    let v2 = (px - p2.0, py - p2.1);
    let pq = |v: (f32, f32), e: (f32, f32)| -> f32 {
        let t = ((v.0 * e.0 + v.1 * e.1) / (e.0 * e.0 + e.1 * e.1).max(1e-6)).clamp(0.0, 1.0);
        let dx = v.0 - e.0 * t;
        let dy = v.1 - e.1 * t;
        dx * dx + dy * dy
    };
    let s = (e0.0 * e2.1 - e0.1 * e2.0).signum();
    let d0 = pq(v0, e0);
    let d1 = pq(v1, e1);
    let d2 = pq(v2, e2);
    let m = (s * (v0.0 * e0.1 - v0.1 * e0.0))
        .min(s * (v1.0 * e1.1 - v1.1 * e1.0))
        .min(s * (v2.0 * e2.1 - v2.1 * e2.0));
    -d0.min(d1).min(d2).sqrt() * m.signum()
}

/// Evaluate clean monochrome glyph coverage (`0..1`) plus optional accent triangle coverage.
fn eval_clean_glyph(kind: GlyphKind, u: f32, v: f32) -> (f32, f32) {
    let aa = 0.014;
    let cov = |d: f32| 1.0 - smoothstep(-aa, aa, d);
    match kind {
        GlyphKind::Terminal => {
            let d = sd_segment(u, v, -0.37, -0.26, -0.09, 0.0)
                .min(sd_segment(u, v, -0.09, 0.0, -0.37, 0.26))
                .min(sd_segment(u, v, 0.01, 0.26, 0.37, 0.26))
                - 0.066;
            (cov(d), 0.0)
        }
        GlyphKind::Browser => {
            let r = u.hypot(v);
            let d_ring = (r - 0.49).abs() - 0.048;
            let ang = std::f32::consts::FRAC_PI_4;
            let (ca, sa) = (ang.cos(), ang.sin());
            let nu = u * ca - v * sa;
            let nv = u * sa + v * ca;
            let d_n = sd_triangle(nu, nv, (0.0, -0.36), (-0.12, 0.0), (0.12, 0.0));
            let d_s = sd_triangle(nu, nv, (0.0, 0.36), (-0.12, 0.0), (0.12, 0.0));
            let d_pin = sd_circle(u, v, 0.0, 0.0, 0.052);
            let body = cov(d_ring.min(d_n).min(d_s)).max(0.0) * (1.0 - cov(d_pin));
            (body, cov(d_n) * (1.0 - cov(d_pin)))
        }
        GlyphKind::Editor => {
            let d = sd_segment(u, v, -0.25, -0.30, -0.52, 0.0)
                .min(sd_segment(u, v, -0.52, 0.0, -0.25, 0.30))
                .min(sd_segment(u, v, 0.25, -0.30, 0.52, 0.0))
                .min(sd_segment(u, v, 0.52, 0.0, 0.25, 0.30))
                .min(sd_segment(u, v, 0.09, -0.38, -0.09, 0.38))
                - 0.060;
            (cov(d), 0.0)
        }
        GlyphKind::Folder => {
            let d_main = sd_round_box(u, v + 0.04, 0.51, 0.35, 0.11);
            let d_tab = sd_round_box(u + 0.27, v + 0.30, 0.23, 0.12, 0.08);
            let d_slot = (v + 0.165).abs() - 0.026;
            let body = cov(d_main.min(d_tab)) * (1.0 - cov(d_slot));
            (body, 0.0)
        }
        GlyphKind::Music => {
            let d_l = sd_segment(u, v, -0.20, 0.25, -0.20, -0.30) - 0.058;
            let d_r = sd_segment(u, v, 0.37, 0.13, 0.37, -0.42) - 0.058;
            let d_b = sd_segment(u, v, -0.20, -0.27, 0.37, -0.39) - 0.070;
            let h1 = (((u + 0.32) / 0.165).hypot((v - 0.26) / 0.125) - 1.0) * 0.13;
            let h2 = (((u - 0.25) / 0.165).hypot((v - 0.14) / 0.125) - 1.0) * 0.13;
            (cov(d_l.min(d_r).min(d_b).min(h1).min(h2)), 0.0)
        }
        GlyphKind::Launcher => {
            let mut d = 10.0f32;
            for (ox, oy) in [(-0.26, -0.26), (0.26, -0.26), (-0.26, 0.26), (0.26, 0.26)] {
                d = d.min(sd_round_box(u - ox, v - oy, 0.185, 0.185, 0.095));
            }
            (cov(d), 0.0)
        }
        GlyphKind::Settings => {
            let r = u.hypot(v);
            let ang = v.atan2(u);
            let teeth = (ang * 8.0).cos() * 0.068;
            let d = (r - (0.46 + teeth)).max(0.21 - r);
            (cov(d), 0.0)
        }
        GlyphKind::Chat => {
            let d_bub = sd_round_box(u, v + 0.06, 0.50, 0.34, 0.14).min(sd_triangle(
                u,
                v,
                (-0.18, 0.22),
                (-0.42, 0.48),
                (0.04, 0.24),
            ));
            let d_dots = sd_circle(u, v, -0.23, -0.06, 0.068)
                .min(sd_circle(u, v, 0.0, -0.06, 0.068))
                .min(sd_circle(u, v, 0.23, -0.06, 0.068));
            (cov(d_bub) * (1.0 - cov(d_dots)), 0.0)
        }
        GlyphKind::Generic => {
            let rx = (u + v) * std::f32::consts::FRAC_1_SQRT_2;
            let ry = (v - u) * std::f32::consts::FRAC_1_SQRT_2;
            let d = sd_round_box(rx, ry, 0.34, 0.34, 0.14).max(0.16 - u.hypot(v));
            (cov(d), 0.0)
        }
    }
}

pub fn render_dock_icon_mip(
    icon: &str,
    name: &str,
    cmd: &str,
    style: DockIconStyle,
    is_light: bool,
) -> IconMip {
    let kind = classify_icon(icon, name, cmd);
    let is_glass = style == DockIconStyle::Glass;
    let (bg_top, bg_bot, acc_col) = color_palette(kind, name);

    let mut master = RgbaImage::new(MASTER_PX as u32, MASTER_PX as u32);
    let half = MASTER_PX as f32 * 0.5;
    let tile_half = MASTER_PX as f32 * (58.0 / 128.0);
    let tile_r = MASTER_PX as f32 * (28.0 / 128.0);

    for py in 0..MASTER_PX {
        for px in 0..MASTER_PX {
            let x = px as f32 + 0.5 - half;
            let y = py as f32 + 0.5 - half;
            let sd = sd_round_box(x, y, tile_half, tile_half, tile_r);
            let cov = 1.0 - smoothstep(-0.75, 0.75, sd);
            if cov <= 0.001 {
                continue;
            }
            let u = x / tile_half;
            let v = y / tile_half;
            let vn = (v * 0.5 + 0.5).clamp(0.0, 1.0);
            let dist_in = (-sd).max(0.0);

            let (mut rgb, mut alpha) = if is_glass {
                // True 100% monochrome Clear Liquid Glass — zero color wash.
                if is_light {
                    ([1.0, 1.0, 1.0], (0.72 - 0.32 * vn) * cov)
                } else {
                    ([1.0, 1.0, 1.0], (0.20 - 0.13 * vn + 0.05 * vn * vn) * cov)
                }
            } else {
                (mix3(bg_top, bg_bot, vn), cov)
            };

            // Clean thin directional specular rim
            let rim = 1.0 - smoothstep(0.0, 1.9, (dist_in - 0.9).abs());
            if is_glass {
                let diag = (u * 0.5 + v * 0.5 + 0.5).clamp(0.0, 1.0);
                let rim_a = if is_light {
                    0.92 * (1.0 - diag) + 0.65 * diag
                } else {
                    0.62 * (1.0 - diag) + 0.42 * diag
                };
                alpha = alpha.max(rim * rim_a * cov);
                rgb = mix3(rgb, [1.0, 1.0, 1.0], rim * 0.65);
            } else {
                let top_rim = rim * (1.0 - smoothstep(0.0, 0.45, vn));
                rgb = mix3(rgb, [1.0, 1.0, 1.0], top_rim * 0.30);
            }

            // Crisp vector glyph (punched cleanly via coverage in Glass mode)
            let (g_cov, acc_cov) = eval_clean_glyph(kind, u, v);
            if g_cov > 0.001 {
                let fg = if is_glass && is_light {
                    [0.078, 0.094, 0.125]
                } else if !is_glass && acc_cov > 0.001 {
                    mix3([1.0, 1.0, 1.0], acc_col, acc_cov)
                } else {
                    [1.0, 1.0, 1.0]
                };
                let g_a = g_cov * if is_glass { 0.94 } else { 1.0 };
                let out_a = g_a + alpha * (1.0 - g_a);
                if out_a > 1e-5 {
                    rgb = [
                        (fg[0] * g_a + rgb[0] * alpha * (1.0 - g_a)) / out_a,
                        (fg[1] * g_a + rgb[1] * alpha * (1.0 - g_a)) / out_a,
                        (fg[2] * g_a + rgb[2] * alpha * (1.0 - g_a)) / out_a,
                    ];
                }
                alpha = out_a;
            }

            master.put_pixel(
                px as u32,
                py as u32,
                Rgba([
                    (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8,
                    (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8,
                    (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8,
                    (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
                ]),
            );
        }
    }

    let sm =
        image::imageops::resize(&master, MIP_SM_PX, MIP_SM_PX, FilterType::Lanczos3).into_raw();
    let lg =
        image::imageops::resize(&master, MIP_LG_PX, MIP_LG_PX, FilterType::Lanczos3).into_raw();
    IconMip { sm, lg }
}

pub fn blit_icon_mip(
    buf: &mut [u8],
    buf_dims: (u32, u32),
    mip: &IconMip,
    center: (f32, f32),
    dst_size: f32,
    alpha_mul: f32,
) {
    let (src, sw) = if dst_size <= 64.0 {
        (&mip.sm, MIP_SM_PX as usize)
    } else {
        (&mip.lg, MIP_LG_PX as usize)
    };
    let (bw, bh) = buf_dims;
    let (cx, cy) = center;
    if dst_size < 1.0 {
        return;
    }

    let half = dst_size * 0.5;
    let x0 = (cx - half).floor() as i32;
    let y0 = (cy - half).floor() as i32;
    let x1 = (cx + half).ceil() as i32;
    let y1 = (cy + half).ceil() as i32;

    let sample = |u: f32, v: f32| -> [f32; 4] {
        let sx = (u * sw as f32 - 0.5).clamp(0.0, (sw - 1) as f32);
        let sy = (v * sw as f32 - 0.5).clamp(0.0, (sw - 1) as f32);
        let ix0 = sx.floor() as usize;
        let iy0 = sy.floor() as usize;
        let ix1 = (ix0 + 1).min(sw - 1);
        let iy1 = (iy0 + 1).min(sw - 1);
        let tx = sx - ix0 as f32;
        let ty = sy - iy0 as f32;
        let px = |x: usize, y: usize| -> [f32; 4] {
            let i = (y * sw + x) * 4;
            let a = src[i + 3] as f32 / 255.0;
            [
                src[i] as f32 * a,
                src[i + 1] as f32 * a,
                src[i + 2] as f32 * a,
                a * 255.0,
            ]
        };
        let p00 = px(ix0, iy0);
        let p10 = px(ix1, iy0);
        let p01 = px(ix0, iy1);
        let p11 = px(ix1, iy1);
        let mut out = [0.0f32; 4];
        for c in 0..4 {
            let top = p00[c] + (p10[c] - p00[c]) * tx;
            let bot = p01[c] + (p11[c] - p01[c]) * tx;
            out[c] = top + (bot - top) * ty;
        }
        out
    };

    for dy in y0..=y1 {
        if dy < 0 || dy >= bh as i32 {
            continue;
        }
        let v = (dy as f32 + 0.5 - (cy - half)) / dst_size;
        if !(0.0..=1.0).contains(&v) {
            continue;
        }
        for dx in x0..=x1 {
            if dx < 0 || dx >= bw as i32 {
                continue;
            }
            let u = (dx as f32 + 0.5 - (cx - half)) / dst_size;
            if !(0.0..=1.0).contains(&u) {
                continue;
            }
            let s = sample(u, v);
            let a = (s[3] / 255.0) * alpha_mul;
            if a <= 0.002 {
                continue;
            }
            let di = ((dy as u32 * bw + dx as u32) * 4) as usize;
            let inv_a = 1.0 - a;
            buf[di] = (s[0] * alpha_mul + buf[di] as f32 * inv_a).min(255.0) as u8;
            buf[di + 1] = (s[1] * alpha_mul + buf[di + 1] as f32 * inv_a).min(255.0) as u8;
            buf[di + 2] = (s[2] * alpha_mul + buf[di + 2] as f32 * inv_a).min(255.0) as u8;
            buf[di + 3] = ((a * 255.0) + buf[di + 3] as f32 * inv_a).min(255.0) as u8;
        }
    }
}
