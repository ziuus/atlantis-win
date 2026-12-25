//! Stylized Liquid Glass Dock Icon Synthesizer.
//!
//! Pre-renders high-DPI (96x96) sculpted superellipse glass icon badges with:
//! - Continuous-curvature squircle geometry (Apple-style superellipse SDF)
//! - Smoked obsidian jewel glass (dark mode) or frosted crystal glass (light mode)
//! - Directional Fresnel rim specular, top watch-crystal sheen, and inner caustic glow
//! - Crisp multi-layered luminous vector glyphs suspended inside the lens
//!
//! Cached once per `(icon_key, is_light)` so per-frame dock rendering is a single
//! fast bilinear blit with zero CPU vector rasterization overhead during hover/scroll.

const ICON_PX: usize = 96;

#[derive(Clone, Copy)]
struct IconTheme {
    /// Primary luminous jewel color (top/main stop)
    c1: [f32; 3],
    /// Secondary luminous jewel color (bottom/accent stop)
    c2: [f32; 3],
    /// Subtle glass body tint (very restrained so icons stay cohesive & crystal-like)
    tint: [f32; 3],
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

fn classify_icon(icon: &str, name: &str, cmd: &str) -> (GlyphKind, IconTheme) {
    let key = format!(
        "{} {} {}",
        icon.to_ascii_lowercase(),
        name.to_ascii_lowercase(),
        cmd.to_ascii_lowercase()
    );
    let has = |words: &[&str]| words.iter().any(|w| key.contains(w));

    if has(&[
        "terminal",
        "foot",
        "kitty",
        "alacritty",
        "wezterm",
        "wt.exe",
        "shell",
        "console",
    ]) {
        (
            GlyphKind::Terminal,
            IconTheme {
                c1: [0.34, 0.96, 0.78], // Cyan-mint
                c2: [0.16, 0.70, 0.96], // Electric cyan
                tint: [0.06, 0.14, 0.15],
            },
        )
    } else if has(&[
        "browser", "brave", "firefox", "chrome", "chromium", "zen", "safari", "edge", "arc", "web",
    ]) {
        (
            GlyphKind::Browser,
            IconTheme {
                c1: [0.28, 0.68, 1.00], // Ocean sky
                c2: [0.42, 0.44, 1.00], // Indigo
                tint: [0.06, 0.10, 0.18],
            },
        )
    } else if has(&[
        "editor", "code", "vscode", "vscodium", "nvim", "neovim", "vim", "zed", "helix", "cursor",
    ]) {
        (
            GlyphKind::Editor,
            IconTheme {
                c1: [0.46, 0.74, 1.00], // Sky blue
                c2: [0.72, 0.48, 1.00], // Ultraviolet
                tint: [0.10, 0.08, 0.18],
            },
        )
    } else if has(&[
        "folder", "files", "thunar", "nautilus", "dolphin", "nemo", "finder", "explorer",
    ]) {
        (
            GlyphKind::Folder,
            IconTheme {
                c1: [0.34, 0.60, 1.00], // Cobalt blue
                c2: [0.52, 0.76, 1.00], // Soft azure
                tint: [0.07, 0.11, 0.19],
            },
        )
    } else if has(&[
        "music",
        "spotify",
        "mpv",
        "vlc",
        "audio",
        "sound",
        "player",
        "media",
        "rhythmbox",
    ]) {
        (
            GlyphKind::Music,
            IconTheme {
                c1: [0.24, 0.92, 0.56], // Luminous emerald
                c2: [0.12, 0.78, 0.72], // Teal
                tint: [0.05, 0.15, 0.12],
            },
        )
    } else if has(&["launcher", "apps", "grid", "menu", "spotlight"]) {
        (
            GlyphKind::Launcher,
            IconTheme {
                c1: [0.50, 0.66, 1.00],
                c2: [0.78, 0.52, 1.00],
                tint: [0.10, 0.09, 0.18],
            },
        )
    } else if has(&["setting", "config", "pref", "control", "gear", "tweak"]) {
        (
            GlyphKind::Settings,
            IconTheme {
                c1: [0.70, 0.80, 0.96],
                c2: [0.50, 0.64, 0.88],
                tint: [0.09, 0.11, 0.15],
            },
        )
    } else if has(&[
        "discord", "slack", "telegram", "signal", "chat", "mail", "thunder", "message",
    ]) {
        (
            GlyphKind::Chat,
            IconTheme {
                c1: [0.56, 0.62, 1.00],
                c2: [0.80, 0.48, 1.00],
                tint: [0.10, 0.08, 0.19],
            },
        )
    } else {
        // Deterministic jewel palette for arbitrary custom apps
        let mut hash: u32 = 2166136261;
        for b in name.bytes().chain(icon.bytes()) {
            hash ^= b as u32;
            hash = hash.wrapping_mul(16777619);
        }
        let palettes = [
            IconTheme {
                c1: [0.36, 0.82, 1.00],
                c2: [0.32, 0.52, 1.00],
                tint: [0.07, 0.11, 0.17],
            },
            IconTheme {
                c1: [1.00, 0.58, 0.48],
                c2: [0.96, 0.34, 0.56],
                tint: [0.17, 0.08, 0.11],
            },
            IconTheme {
                c1: [0.42, 0.94, 0.72],
                c2: [0.22, 0.76, 0.90],
                tint: [0.06, 0.14, 0.13],
            },
            IconTheme {
                c1: [0.80, 0.56, 1.00],
                c2: [0.48, 0.58, 1.00],
                tint: [0.11, 0.08, 0.18],
            },
            IconTheme {
                c1: [1.00, 0.76, 0.36],
                c2: [0.98, 0.50, 0.32],
                tint: [0.16, 0.11, 0.06],
            },
        ];
        (
            GlyphKind::Generic,
            palettes[(hash as usize) % palettes.len()],
        )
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
fn mix1(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Smooth Apple-style superellipse SDF in centered coordinates (`half` = radius to flat edge).
#[inline]
fn sd_squircle(x: f32, y: f32, half: f32, power: f32) -> f32 {
    let ax = (x.abs() / half).max(1e-6);
    let ay = (y.abs() / half).max(1e-6);
    let norm = (ax.powf(power) + ay.powf(power)).powf(1.0 / power);
    (norm - 1.0) * half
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
fn sd_triangle_filled(px: f32, py: f32, p0: (f32, f32), p1: (f32, f32), p2: (f32, f32)) -> f32 {
    let e0 = (p1.0 - p0.0, p1.1 - p0.1);
    let e1 = (p2.0 - p1.0, p2.1 - p1.1);
    let e2 = (p0.0 - p2.0, p0.1 - p2.1);
    let v0 = (px - p0.0, py - p0.1);
    let v1 = (px - p1.0, py - p1.1);
    let v2 = (px - p2.0, py - p2.1);
    let pq0 = {
        let t = ((v0.0 * e0.0 + v0.1 * e0.1) / (e0.0 * e0.0 + e0.1 * e0.1)).clamp(0.0, 1.0);
        (v0.0 - e0.0 * t, v0.1 - e0.1 * t)
    };
    let pq1 = {
        let t = ((v1.0 * e1.0 + v1.1 * e1.1) / (e1.0 * e1.0 + e1.1 * e1.1)).clamp(0.0, 1.0);
        (v1.0 - e1.0 * t, v1.1 - e1.1 * t)
    };
    let pq2 = {
        let t = ((v2.0 * e2.0 + v2.1 * e2.1) / (e2.0 * e2.0 + e2.1 * e2.1)).clamp(0.0, 1.0);
        (v2.0 - e2.0 * t, v2.1 - e2.1 * t)
    };
    let s = (e0.0 * e2.1 - e0.1 * e2.0).signum();
    let d0x = pq0.0 * pq0.0 + pq0.1 * pq0.1;
    let d0y = s * (v0.0 * e0.1 - v0.1 * e0.0);
    let d1x = pq1.0 * pq1.0 + pq1.1 * pq1.1;
    let d1y = s * (v1.0 * e1.1 - v1.1 * e1.0);
    let d2x = pq2.0 * pq2.0 + pq2.1 * pq2.1;
    let d2y = s * (v2.0 * e2.1 - v2.1 * e2.0);
    let mx = d0x.min(d1x).min(d2x);
    let my = d0y.min(d1y).min(d2y);
    -mx.sqrt() * my.signum()
}

/// Evaluate glyph color + alpha (straight RGBA in 0..1) plus soft glow SDF distance.
/// Coordinates `(u, v)` are normalized inside the squircle (`-1.0 .. 1.0`, y-down).
fn eval_glyph(
    kind: GlyphKind,
    theme: IconTheme,
    u: f32,
    v: f32,
    is_light: bool,
) -> ([f32; 3], f32, f32) {
    let grad = (u * 0.35 + v * 0.65 + 0.5).clamp(0.0, 1.0);
    let jewel = mix3(theme.c1, theme.c2, grad);
    let bright_jewel = mix3(jewel, [1.0, 1.0, 1.0], if is_light { 0.04 } else { 0.24 });
    let aa = 0.026; // Crisp anti-aliasing edge width in normalized icon coords

    let blend_layer =
        |dst_rgb: [f32; 3], dst_a: f32, src_rgb: [f32; 3], src_a: f32| -> ([f32; 3], f32) {
            let out_a = src_a + dst_a * (1.0 - src_a);
            if out_a <= 1e-5 {
                return ([0.0, 0.0, 0.0], 0.0);
            }
            let out_rgb = [
                (src_rgb[0] * src_a + dst_rgb[0] * dst_a * (1.0 - src_a)) / out_a,
                (src_rgb[1] * src_a + dst_rgb[1] * dst_a * (1.0 - src_a)) / out_a,
                (src_rgb[2] * src_a + dst_rgb[2] * dst_a * (1.0 - src_a)) / out_a,
            ];
            (out_rgb, out_a)
        };

    match kind {
        GlyphKind::Terminal => {
            // Sleek prompt chevron `>` + glowing horizontal cursor `_`
            let d_top = sd_segment(u, v, -0.34, -0.26, -0.02, 0.01) - 0.072;
            let d_bot = sd_segment(u, v, -0.02, 0.01, -0.34, 0.28) - 0.072;
            let d_chev = d_top.min(d_bot);
            let d_bar = sd_segment(u, v, 0.06, 0.28, 0.36, 0.28) - 0.068;

            let a_chev = 1.0 - smoothstep(-aa, aa, d_chev);
            let a_bar = 1.0 - smoothstep(-aa, aa, d_bar);
            let chev_col = if is_light {
                mix3([0.04, 0.50, 0.46], [0.06, 0.40, 0.72], grad)
            } else {
                mix3([0.46, 1.00, 0.86], [0.28, 0.86, 1.00], grad)
            };
            let bar_col = if is_light {
                [0.08, 0.46, 0.88]
            } else {
                [0.92, 1.00, 0.99]
            };

            let (mut rgb, mut a) = ([0.0, 0.0, 0.0], 0.0);
            if a_chev > 0.0 {
                (rgb, a) = blend_layer(rgb, a, chev_col, a_chev);
            }
            if a_bar > 0.0 {
                (rgb, a) = blend_layer(rgb, a, bar_col, a_bar);
            }
            (rgb, a, d_chev.min(d_bar))
        }
        GlyphKind::Browser => {
            // Precision luminous glass compass dial + angled red/ice diamond needle
            let r = u.hypot(v);
            let d_outer = (r - 0.50).abs() - 0.038;
            let d_fill = r - 0.47;

            let mut rgb = [0.0, 0.0, 0.0];
            let mut a = 0.0;

            // Soft sapphire tinted dial glass
            let a_fill = (1.0 - smoothstep(-aa, aa, d_fill)) * if is_light { 0.20 } else { 0.26 };
            if a_fill > 0.0 {
                let dial_col = mix3(theme.c1, theme.c2, (v + 0.5).clamp(0.0, 1.0));
                (rgb, a) = blend_layer(rgb, a, dial_col, a_fill);
            }

            // Crisp luminous compass ring
            let a_ring = 1.0 - smoothstep(-aa, aa, d_outer);
            if a_ring > 0.0 {
                let ring_col = if is_light {
                    mix3([0.10, 0.40, 0.88], [0.24, 0.26, 0.82], grad)
                } else {
                    mix3([0.52, 0.84, 1.00], [0.56, 0.60, 1.00], grad)
                };
                (rgb, a) = blend_layer(rgb, a, ring_col, a_ring);
            }

            // Cardinal tick marks
            for k in 0..8 {
                let ang = (k as f32) * std::f32::consts::FRAC_PI_4;
                let ca = ang.cos();
                let sa = ang.sin();
                let inner = if k % 2 == 0 { 0.34 } else { 0.38 };
                let dt = sd_segment(u, v, ca * inner, sa * inner, ca * 0.44, sa * 0.44) - 0.015;
                let at = (1.0 - smoothstep(-aa * 0.8, aa * 0.8, dt)) * 0.65;
                if at > 0.0 {
                    let tc = if is_light {
                        [0.10, 0.32, 0.72]
                    } else {
                        [0.86, 0.94, 1.00]
                    };
                    (rgb, a) = blend_layer(rgb, a, tc, at);
                }
            }

            // Diamond needle rotated +42 deg (NE red tip, SW bright ice tip)
            let ang = 0.74f32;
            let (ca, sa) = (ang.cos(), ang.sin());
            let nu = u * ca - v * sa;
            let nv = u * sa + v * ca;
            let d_north = sd_triangle_filled(nu, nv, (0.0, -0.37), (-0.095, 0.0), (0.095, 0.0));
            let d_south = sd_triangle_filled(nu, nv, (0.0, 0.37), (-0.095, 0.0), (0.095, 0.0));
            let d_pin = sd_circle(nu, nv, 0.0, 0.0, 0.045);

            let a_n = 1.0 - smoothstep(-aa, aa, d_north);
            let a_s = 1.0 - smoothstep(-aa, aa, d_south);
            let a_p = 1.0 - smoothstep(-aa, aa, d_pin);
            if a_s > 0.0 {
                let sc = if is_light {
                    [0.95, 0.97, 1.00]
                } else {
                    [0.90, 0.96, 1.00]
                };
                (rgb, a) = blend_layer(rgb, a, sc, a_s);
            }
            if a_n > 0.0 {
                (rgb, a) = blend_layer(rgb, a, [1.00, 0.34, 0.38], a_n);
            }
            if a_p > 0.0 {
                (rgb, a) = blend_layer(rgb, a, [0.18, 0.24, 0.36], a_p * 0.65);
            }

            (rgb, a, d_outer.min(d_north).min(d_south))
        }
        GlyphKind::Editor => {
            // Luminous floating code brackets `< / >`
            let d_lt = sd_segment(u, v, -0.22, -0.24, -0.44, 0.0)
                .min(sd_segment(u, v, -0.44, 0.0, -0.22, 0.24))
                - 0.062;
            let d_gt = sd_segment(u, v, 0.22, -0.24, 0.44, 0.0)
                .min(sd_segment(u, v, 0.44, 0.0, 0.22, 0.24))
                - 0.062;
            let d_sl = sd_segment(u, v, 0.09, -0.34, -0.09, 0.34) - 0.056;

            let mut rgb = [0.0, 0.0, 0.0];
            let mut a = 0.0;
            let c_br = if is_light {
                mix3(
                    [0.16, 0.42, 0.92],
                    [0.46, 0.24, 0.88],
                    (u + 0.5).clamp(0.0, 1.0),
                )
            } else {
                mix3(
                    [0.52, 0.82, 1.00],
                    [0.80, 0.60, 1.00],
                    (u + 0.5).clamp(0.0, 1.0),
                )
            };
            let c_sl = if is_light {
                [0.44, 0.26, 0.92]
            } else {
                [0.95, 0.92, 1.00]
            };

            let a_lt = 1.0 - smoothstep(-aa, aa, d_lt);
            let a_gt = 1.0 - smoothstep(-aa, aa, d_gt);
            let a_sl = 1.0 - smoothstep(-aa, aa, d_sl);
            if a_lt > 0.0 {
                (rgb, a) = blend_layer(rgb, a, c_br, a_lt);
            }
            if a_gt > 0.0 {
                (rgb, a) = blend_layer(rgb, a, c_br, a_gt);
            }
            if a_sl > 0.0 {
                (rgb, a) = blend_layer(rgb, a, c_sl, a_sl);
            }
            (rgb, a, d_lt.min(d_gt).min(d_sl))
        }
        GlyphKind::Folder => {
            // Layered 3D translucent Apple cobalt folder with crisp peek sheet
            let d_back_main = sd_round_box(u, v + 0.04, 0.46, 0.32, 0.11);
            let d_tab = sd_round_box(u + 0.23, v + 0.29, 0.21, 0.12, 0.08);
            let d_back = d_back_main.min(d_tab);
            let d_sheet = sd_round_box(u, v + 0.13, 0.37, 0.22, 0.05);
            let d_front = sd_round_box(u, v - 0.10, 0.47, 0.27, 0.10);

            let mut rgb = [0.0, 0.0, 0.0];
            let mut a = 0.0;

            let a_back = 1.0 - smoothstep(-aa, aa, d_back);
            if a_back > 0.0 {
                let c_back = mix3(
                    [0.22, 0.44, 0.90],
                    [0.16, 0.34, 0.78],
                    (v + 0.4).clamp(0.0, 1.0),
                );
                (rgb, a) = blend_layer(rgb, a, c_back, a_back);
            }
            let a_sheet = 1.0 - smoothstep(-aa, aa, d_sheet);
            if a_sheet > 0.0 {
                let c_sheet = if is_light {
                    [0.98, 0.99, 1.00]
                } else {
                    [0.88, 0.94, 1.00]
                };
                (rgb, a) = blend_layer(rgb, a, c_sheet, a_sheet * 0.94);
            }
            let a_front = 1.0 - smoothstep(-aa, aa, d_front);
            if a_front > 0.0 {
                let fv = ((v - (-0.17)) / 0.54).clamp(0.0, 1.0);
                let mut c_front = mix3([0.48, 0.74, 1.00], [0.24, 0.52, 0.98], fv);
                // Crisp luminous top lip highlight on front folder flap
                let lip = (1.0 - smoothstep(0.0, 0.05, (v - (-0.165)).abs()))
                    * (1.0 - smoothstep(0.32, 0.46, u.abs()));
                c_front = mix3(c_front, [0.92, 0.97, 1.00], lip * 0.55);
                (rgb, a) = blend_layer(rgb, a, c_front, a_front);
            }
            (rgb, a, d_back.min(d_front))
        }
        GlyphKind::Music => {
            // Sculpted dual-beamed eighth note with luminous emerald-teal gradient
            let d_stem_l = sd_segment(u, v, -0.14, 0.25, -0.14, -0.28) - 0.044;
            let d_stem_r = sd_segment(u, v, 0.28, 0.16, 0.28, -0.37) - 0.044;
            let d_beam = sd_segment(u, v, -0.14, -0.28, 0.28, -0.37) - 0.068;
            let d_beam2 = sd_segment(u, v, -0.14, -0.11, 0.28, -0.20) - 0.040;
            // Slightly tilted oval note heads
            let head_d = |hx: f32, hy: f32| -> f32 {
                let dx = u - hx;
                let dy = v - hy;
                let rx = dx * 0.94 + dy * 0.34;
                let ry = -dx * 0.34 + dy * 0.94;
                ((rx / 0.145).powi(2) + (ry / 0.108).powi(2)).sqrt() * 0.115 - 0.115
            };
            let d_h1 = head_d(-0.24, 0.26);
            let d_h2 = head_d(0.18, 0.17);
            let d_note = d_stem_l
                .min(d_stem_r)
                .min(d_beam)
                .min(d_beam2)
                .min(d_h1)
                .min(d_h2);

            let a_note = 1.0 - smoothstep(-aa, aa, d_note);
            let col = if is_light {
                mix3([0.06, 0.62, 0.42], [0.05, 0.50, 0.56], grad)
            } else {
                mix3([0.34, 1.00, 0.68], [0.16, 0.88, 0.84], grad)
            };
            let lit = mix3(
                col,
                [1.0, 1.0, 1.0],
                (1.0 - (v + 0.35)).clamp(0.0, 1.0) * 0.22,
            );
            (lit, a_note, d_note)
        }
        GlyphKind::Launcher => {
            // 2x2 glowing crystal tiles (top-right softly rotated diamond accent)
            let offsets = [(-0.22, -0.22), (0.22, -0.22), (-0.22, 0.22), (0.22, 0.22)];
            let mut rgb = [0.0, 0.0, 0.0];
            let mut a = 0.0;
            let mut min_d = 10.0f32;
            for (i, &(ox, oy)) in offsets.iter().enumerate() {
                let (du, dv) = if i == 1 {
                    let dx = u - ox;
                    let dy = v - oy;
                    let c = std::f32::consts::FRAC_1_SQRT_2;
                    (dx * c - dy * c, dx * c + dy * c)
                } else {
                    (u - ox, v - oy)
                };
                let half = if i == 1 { 0.135 } else { 0.155 };
                let d = sd_round_box(du, dv, half, half, 0.055);
                min_d = min_d.min(d);
                let ai = 1.0 - smoothstep(-aa, aa, d);
                if ai > 0.0 {
                    let t = (i as f32) / 3.0;
                    let tc = if is_light {
                        mix3([0.22, 0.42, 0.92], [0.58, 0.28, 0.90], t)
                    } else if i == 1 {
                        [0.94, 0.86, 1.00]
                    } else {
                        mix3([0.52, 0.72, 1.00], [0.80, 0.56, 1.00], t)
                    };
                    (rgb, a) = blend_layer(rgb, a, tc, ai);
                }
            }
            (rgb, a, min_d)
        }
        GlyphKind::Settings => {
            // Precision 8-tooth gear ring with luminous inner ring
            let r = u.hypot(v);
            let ang = v.atan2(u);
            let teeth = (ang * 8.0).cos() * 0.068;
            let d_outer = r - (0.39 + teeth);
            let d_hole = 0.19 - r;
            let d_gear = d_outer.max(d_hole);
            let d_core = (r - 0.125).abs() - 0.025;

            let mut rgb = [0.0, 0.0, 0.0];
            let mut a = 0.0;
            let a_gear = 1.0 - smoothstep(-aa, aa, d_gear);
            if a_gear > 0.0 {
                let gc = if is_light {
                    mix3(
                        [0.26, 0.34, 0.48],
                        [0.40, 0.50, 0.66],
                        (v + 0.5).clamp(0.0, 1.0),
                    )
                } else {
                    mix3(
                        [0.92, 0.96, 1.00],
                        [0.56, 0.68, 0.86],
                        (v + 0.5).clamp(0.0, 1.0),
                    )
                };
                (rgb, a) = blend_layer(rgb, a, gc, a_gear);
            }
            let a_core = (1.0 - smoothstep(-aa, aa, d_core)) * 0.75;
            if a_core > 0.0 {
                (rgb, a) = blend_layer(rgb, a, bright_jewel, a_core);
            }
            (rgb, a, d_gear)
        }
        GlyphKind::Chat => {
            let d_body = sd_round_box(u, v + 0.05, 0.41, 0.30, 0.15);
            let d_tail = sd_triangle_filled(u, v, (-0.18, 0.20), (-0.34, 0.42), (0.04, 0.22));
            let d_bub = d_body.min(d_tail);
            let d_dots = sd_circle(u, v, -0.17, -0.05, 0.052)
                .min(sd_circle(u, v, 0.0, -0.05, 0.052))
                .min(sd_circle(u, v, 0.17, -0.05, 0.052));
            let a_bub = 1.0 - smoothstep(-aa, aa, d_bub);
            let a_dots = 1.0 - smoothstep(-aa, aa, d_dots);
            let mut rgb = [0.0, 0.0, 0.0];
            let mut a = 0.0;
            if a_bub > 0.0 {
                let bc = if is_light {
                    mix3([0.32, 0.42, 0.94], [0.58, 0.30, 0.94], grad)
                } else {
                    mix3([0.56, 0.66, 1.00], [0.80, 0.50, 1.00], grad)
                };
                (rgb, a) = blend_layer(rgb, a, bc, a_bub * 0.92);
            }
            if a_dots > 0.0 {
                let dc = if is_light {
                    [1.0, 1.0, 1.0]
                } else {
                    [0.08, 0.09, 0.16]
                };
                (rgb, a) = blend_layer(rgb, a, dc, a_dots * 0.85);
            }
            (rgb, a, d_bub)
        }
        GlyphKind::Generic => {
            // Sculpted layered crystal prism diamond
            let d_outer = sd_round_box(
                (u + v) * std::f32::consts::FRAC_1_SQRT_2,
                (v - u) * std::f32::consts::FRAC_1_SQRT_2,
                0.28,
                0.28,
                0.08,
            );
            let d_inner = sd_circle(u, v, 0.0, 0.0, 0.12);
            let mut rgb = [0.0, 0.0, 0.0];
            let mut a = 0.0;
            let a_out = 1.0 - smoothstep(-aa, aa, d_outer);
            if a_out > 0.0 {
                let oc = if is_light {
                    mix3(theme.c1, theme.c2, grad)
                } else {
                    bright_jewel
                };
                (rgb, a) = blend_layer(rgb, a, oc, a_out * 0.95);
            }
            let a_in = 1.0 - smoothstep(-aa, aa, d_inner);
            if a_in > 0.0 {
                let ic = if is_light {
                    [1.0, 1.0, 1.0]
                } else {
                    [0.98, 0.99, 1.0]
                };
                (rgb, a) = blend_layer(rgb, a, ic, a_in * 0.88);
            }
            (rgb, a, d_outer)
        }
    }
}

/// Synthesize a 96x96 straight-RGBA Liquid Glass squircle icon badge for a dock item.
pub fn render_glass_icon_rgba(icon: &str, name: &str, cmd: &str, is_light: bool) -> Vec<u8> {
    let (kind, theme) = classify_icon(icon, name, cmd);
    let mut out = vec![0u8; ICON_PX * ICON_PX * 4];

    let center = (ICON_PX as f32) * 0.5;
    // Leave a tiny outer margin for subtle contact shadow & crisp AA
    let half = (ICON_PX as f32) * 0.42;
    let power = 4.2f32;
    let inner_scale = 1.0 / half;

    for py in 0..ICON_PX {
        for px in 0..ICON_PX {
            let x = px as f32 + 0.5 - center;
            let y = py as f32 + 0.5 - center;

            let sd = sd_squircle(x, y, half, power);
            // Soft ambient drop shadow beneath the glass tile (offset slightly downward)
            let sd_sh = sd_squircle(x, y - 3.0, half * 0.99, power);
            let sh_a = if sd > -0.5 {
                (1.0 - smoothstep(-2.0, 7.5, sd_sh)) * if is_light { 0.16 } else { 0.34 }
            } else {
                0.0
            };

            let body_cov = 1.0 - smoothstep(-0.75, 0.75, sd);
            if body_cov <= 0.001 && sh_a <= 0.001 {
                continue;
            }

            let mut rgb = [0.0f32, 0.0f32, 0.0f32];
            let mut alpha = sh_a;

            if body_cov > 0.001 {
                let u = x * inner_scale;
                let v = y * inner_scale;
                let vn = (v * 0.5 + 0.5).clamp(0.0, 1.0);
                let dist_in = (-sd).max(0.0); // pixels inside edge

                // 1. Base smoked obsidian crystal (dark) or bright pearl crystal (light)
                let (base_top, base_bot, base_alpha) = if is_light {
                    (
                        mix3([0.96, 0.98, 1.00], theme.c1, 0.06),
                        mix3([0.84, 0.89, 0.96], theme.c2, 0.10),
                        0.91f32,
                    )
                } else {
                    (
                        mix3([0.13, 0.15, 0.19], theme.tint, 0.55),
                        mix3([0.04, 0.05, 0.07], theme.tint, 0.65),
                        0.89f32,
                    )
                };
                let mut col = mix3(base_top, base_bot, vn);

                // 2. Subtle internal jewel caustic bounce from bottom-center
                let r_caustic = (u * 0.95).hypot((v - 0.18) * 0.95);
                let caustic = (1.0 - smoothstep(0.0, 0.92, r_caustic)).powf(1.8);
                let caustic_col = mix3(theme.c1, theme.c2, vn);
                col = mix3(
                    col,
                    caustic_col,
                    caustic * if is_light { 0.10 } else { 0.18 },
                );

                // 3. Evaluate luminous suspended glyph + soft internal backlight glow
                let (g_rgb, g_a, g_sdf) = eval_glyph(kind, theme, u, v, is_light);
                let glow = (1.0 - smoothstep(0.0, 0.34, g_sdf.max(0.0))).powf(2.2);
                let glow_strength = if is_light { 0.06 } else { 0.24 };
                col = [
                    (col[0] + caustic_col[0] * glow * glow_strength).min(1.0),
                    (col[1] + caustic_col[1] * glow * glow_strength).min(1.0),
                    (col[2] + caustic_col[2] * glow * glow_strength).min(1.0),
                ];

                // 4. Composite glyph inside glass body
                if g_a > 0.001 {
                    col = mix3(col, g_rgb, g_a);
                }

                // 5. Watch-crystal upper glossy specular crescent (subtle curved top reflection)
                let arc_v = v + 0.32 + u * u * 0.30;
                let gloss_mask = (1.0 - smoothstep(-0.68, 0.02, arc_v))
                    * smoothstep(0.0, 2.2, dist_in)
                    * (1.0 - smoothstep(0.35, 1.0, u.abs()));
                let gloss_strength = (1.0 - vn).powf(1.6) * if is_light { 0.32 } else { 0.14 };
                col = mix3(col, [1.0, 1.0, 1.0], gloss_mask * gloss_strength);

                // 6. Directional Fresnel inner rim (brightest at top crown & corners, whisper of jewel tint)
                let rim_band = 1.0 - smoothstep(0.0, 2.0, (dist_in - 0.85).abs());
                let top_dir = (-v * 0.78 - u * 0.26 + 0.50).clamp(0.0, 1.0);
                let bot_bounce = (v * 0.65 - 0.15).clamp(0.0, 1.0);
                let corner_boost = (u.abs() * v.abs() * 2.2).clamp(0.0, 1.0);
                let rim_col = if is_light {
                    mix3([1.0, 1.0, 1.0], theme.c1, 0.18 * bot_bounce)
                } else {
                    mix3(
                        [0.96, 0.98, 1.00],
                        caustic_col,
                        0.42 * (0.4 + 0.6 * bot_bounce),
                    )
                };
                let rim_strength = if is_light {
                    rim_band * (0.45 * top_dir + 0.18 * corner_boost + 0.12 * bot_bounce)
                } else {
                    rim_band * (0.62 * top_dir + 0.26 * corner_boost + 0.22 * bot_bounce)
                };
                col = mix3(col, rim_col, rim_strength.clamp(0.0, 0.85));

                // 7. Outer crisp hairline bevel on light mode so pale icon separates on light glass
                if is_light {
                    let edge_line = 1.0 - smoothstep(0.0, 1.1, dist_in);
                    col = mix3(col, [0.16, 0.22, 0.34], edge_line * 0.18);
                }

                // Alpha-composite glass tile over soft drop shadow
                let fg_a = base_alpha * body_cov;
                let out_a = fg_a + sh_a * (1.0 - fg_a);
                if out_a > 1e-5 {
                    rgb = [
                        (col[0] * fg_a + rgb[0] * sh_a * (1.0 - fg_a)) / out_a,
                        (col[1] * fg_a + rgb[1] * sh_a * (1.0 - fg_a)) / out_a,
                        (col[2] * fg_a + rgb[2] * sh_a * (1.0 - fg_a)) / out_a,
                    ];
                }
                alpha = out_a;
            }

            let idx = (py * ICON_PX + px) * 4;
            out[idx] = (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8;
            out[idx + 1] = (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8;
            out[idx + 2] = (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8;
            out[idx + 3] = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }

    out
}

/// Bilinear RGBA blitter preserving the source texture's native superellipse alpha channel.
pub fn blit_icon_rgba(
    buf: &mut [u8],
    buf_dims: (u32, u32),
    src: &[u8],
    center: (f32, f32),
    dst_size: f32,
    alpha_mul: f32,
) {
    let (bw, bh) = buf_dims;
    let (cx, cy) = center;
    let sw = ICON_PX;
    let sh = ICON_PX;
    if src.len() < sw * sh * 4 || dst_size < 1.0 {
        return;
    }

    let half = dst_size * 0.5;
    let x0 = (cx - half).floor() as i32;
    let y0 = (cy - half).floor() as i32;
    let x1 = (cx + half).ceil() as i32;
    let y1 = (cy + half).ceil() as i32;

    let sample = |u: f32, v: f32| -> [f32; 4] {
        let sx = (u * (sw as f32 - 1.0)).clamp(0.0, sw as f32 - 1.0);
        let sy = (v * (sh as f32 - 1.0)).clamp(0.0, sh as f32 - 1.0);
        let ix0 = sx.floor() as usize;
        let iy0 = sy.floor() as usize;
        let ix1 = (ix0 + 1).min(sw - 1);
        let iy1 = (iy0 + 1).min(sh - 1);
        let tx = sx - ix0 as f32;
        let ty = sy - iy0 as f32;
        let px = |x: usize, y: usize| -> [f32; 4] {
            let i = (y * sw + x) * 4;
            [
                src[i] as f32,
                src[i + 1] as f32,
                src[i + 2] as f32,
                src[i + 3] as f32,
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
            out[c] = mix1(top, bot, ty);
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
            buf[di] = (s[0] * a + buf[di] as f32 * inv_a).min(255.0) as u8;
            buf[di + 1] = (s[1] * a + buf[di + 1] as f32 * inv_a).min(255.0) as u8;
            buf[di + 2] = (s[2] * a + buf[di + 2] as f32 * inv_a).min(255.0) as u8;
            buf[di + 3] = ((a * 255.0) + buf[di + 3] as f32 * inv_a).min(255.0) as u8;
        }
    }
}
