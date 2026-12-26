//! Standalone top-right Liquid Glass Control Center for `atlantis-win`.
//! Mirrors Linux Atlantis `right_cc.rs`: compact double-toggle pill expanding into
//! Wi-Fi/BT tiles, Mute/DND/Eco/Style quick row, Sound & Display glass rail sliders,
//! Appearance pill + Session button, and Settings/Screenshot/Explorer footer.
//! Full `PanelLayout` (`Unified` | `Fragmented`) and `SubGlassMode` (`Flat` | `Glass`).

use crate::appearance::{tile_surface, GlassParams, PanelLayout, SubGlassMode};
use crate::telemetry::SysStats;
use crate::win_os;
use glass_core::animation::{Spring, SpringParams};
use glass_core::font::{FontWeight, UIFont};
use glass_core::geometry::Shape;
use glass_core::renderer::GlassRenderer;
use glass_core::{GlassSurface, Material, SharedGpu};
use std::sync::Arc;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::EventLoopWindowTarget;
use winit::window::{Window, WindowBuilder, WindowLevel};

pub const CC_W: u32 = 380;
pub const CC_H: u32 = 416;
const COMPACT_W: f32 = 82.0;
const COMPACT_H: f32 = 34.0;
const CARD_W: f32 = 356.0;
const CARD_H: f32 = 398.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CcAction {
    None,
    ToggleEco,
    CycleStyle,
    CycleTheme,
    OpenSession,
    OpenSettings,
    OsdVol(u32),
    OsdBright(u32),
}

pub struct RightCcWindow {
    pub window: Arc<Window>,
    pub renderer: GlassRenderer,
    pub font: UIFont,
    pub overlay: Vec<u8>,
    pub width: u32,
    pub height: u32,

    pub is_compact: bool,
    pub is_hovered: bool,
    pub dnd_on: bool,
    pub dragging_vol: bool,
    pub dragging_bright: bool,
    pub cursor_pos: [f32; 2],
    pub size_spring: Spring,

    pub theme_mode: u32,
    pub style_mode: f32,
    pub panel_layout: PanelLayout,
    pub sub_glass: SubGlassMode,
    pub power_save: bool,
    pub hover_effects: bool,
    pub accent_color: [u8; 3],
    pub blur_radius: f32,
    pub is_wallpaper_light: bool,
    pub pending_action: CcAction,
    pub needs_redraw: bool,
}

impl RightCcWindow {
    pub fn new<T>(
        elwt: &EventLoopWindowTarget<T>,
        gpu: &SharedGpu,
        screen_w: u32,
        wallpaper_buf: Option<&[u8]>,
        is_light: bool,
    ) -> Self {
        let pos_x = (screen_w as i32 - CC_W as i32 - 12).max(0);
        let pos_y = 8;
        let window = Arc::new(
            WindowBuilder::new()
                .with_title("Atlantis Control Center")
                .with_inner_size(LogicalSize::new(CC_W, CC_H))
                .with_position(LogicalPosition::new(pos_x, pos_y))
                .with_decorations(false)
                .with_transparent(true)
                .with_resizable(false)
                .with_window_level(WindowLevel::AlwaysOnTop)
                .build(elwt)
                .expect("create right_cc window"),
        );
        let mut renderer = gpu
            .create_renderer(window.clone(), CC_W, CC_H)
            .expect("create right_cc renderer");
        if let Some(bg) = wallpaper_buf {
            let crop = glass_platform::WallpaperManager::get_wallpaper_crop(
                bg,
                pos_x as u32,
                pos_y as u32,
                CC_W,
                CC_H,
            );
            renderer.update_background(CC_W, CC_H, &crop);
        }
        Self {
            window,
            renderer,
            font: UIFont::new(),
            overlay: vec![0; (CC_W * CC_H * 4) as usize],
            width: CC_W,
            height: CC_H,
            is_compact: true,
            is_hovered: false,
            dnd_on: false,
            dragging_vol: false,
            dragging_bright: false,
            cursor_pos: [-10.0, -10.0],
            size_spring: Spring::with_params(
                0.0,
                SpringParams {
                    stiffness: 220.0,
                    damping: 24.0,
                    mass: 1.0,
                    initial_velocity: 0.0,
                    epsilon: 0.002,
                },
            ),
            theme_mode: 0,
            style_mode: 2.0,
            panel_layout: PanelLayout::Unified,
            sub_glass: SubGlassMode::Flat,
            power_save: false,
            hover_effects: true,
            accent_color: [18, 108, 224],
            blur_radius: 0.0,
            is_wallpaper_light: is_light,
            pending_action: CcAction::None,
            needs_redraw: true,
        }
    }

    pub fn take_action(&mut self) -> CcAction {
        std::mem::replace(&mut self.pending_action, CcAction::None)
    }

    fn card_left(&self) -> f32 {
        self.width as f32 - CARD_W - 10.0
    }

    fn update_slider(&mut self, px: f32, stats: &mut SysStats) {
        let x0 = self.card_left() + 18.0;
        let full_w = CARD_W - 36.0;
        let rail_l = x0 + 18.0;
        let rail_w = (full_w - 36.0).max(80.0);
        let pct = (((px - rail_l) / rail_w).clamp(0.0, 1.0) * 100.0).round() as u32;
        if self.dragging_vol {
            let delta = pct as i32 - stats.vol_pct as i32;
            if delta.abs() >= 2 {
                win_os::adjust_volume(delta);
                stats.vol_pct = pct;
                self.pending_action = CcAction::OsdVol(pct);
                self.needs_redraw = true;
            }
        } else if self.dragging_bright {
            win_os::adjust_brightness(pct);
            stats.brightness_pct = pct;
            self.pending_action = CcAction::OsdBright(pct);
            self.needs_redraw = true;
        }
    }

    pub fn handle_event(&mut self, event: &WindowEvent, stats: &mut SysStats) {
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                let px = position.x as f32;
                let py = position.y as f32;
                self.cursor_pos = [px / self.width as f32, py / self.height as f32];
                self.is_hovered = true;
                if self.dragging_vol || self.dragging_bright {
                    self.update_slider(px, stats);
                }
            }
            WindowEvent::CursorLeft { .. } => {
                self.is_hovered = false;
                self.dragging_vol = false;
                self.dragging_bright = false;
                self.cursor_pos = [-10.0, -10.0];
                if !self.is_compact {
                    self.is_compact = true;
                    self.size_spring.set_target(0.0);
                }
                self.needs_redraw = true;
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => {
                self.dragging_vol = false;
                self.dragging_bright = false;
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                let px = self.cursor_pos[0] * self.width as f32;
                let py = self.cursor_pos[1] * self.height as f32;
                if self.is_compact {
                    if px >= self.width as f32 - COMPACT_W - 14.0 && py <= COMPACT_H + 10.0 {
                        self.is_compact = false;
                        self.size_spring.set_target(1.0);
                        self.needs_redraw = true;
                    }
                    return;
                }
                let lx = px - self.card_left();
                let x0 = 18.0f32;
                let full_w = CARD_W - 36.0;
                if (42.0..=104.0).contains(&py) {
                    if lx < self.card_left() + CARD_W * 0.5 - self.card_left() {
                        stats.wifi_enabled = !stats.wifi_enabled;
                    } else {
                        stats.bt_enabled = !stats.bt_enabled;
                    }
                    self.needs_redraw = true;
                } else if (118.0..=168.0).contains(&py) {
                    let slot_w = (full_w - 30.0) / 4.0;
                    let idx = ((lx - x0) / (slot_w + 10.0)).floor().clamp(0.0, 3.0) as usize;
                    match idx {
                        0 => stats.vol_muted = !stats.vol_muted,
                        1 => self.dnd_on = !self.dnd_on,
                        2 => self.pending_action = CcAction::ToggleEco,
                        _ => self.pending_action = CcAction::CycleStyle,
                    }
                    self.needs_redraw = true;
                } else if (182.0..=228.0).contains(&py) {
                    self.dragging_vol = true;
                    self.update_slider(px, stats);
                } else if (238.0..=284.0).contains(&py) {
                    self.dragging_bright = true;
                    self.update_slider(px, stats);
                } else if (294.0..=334.0).contains(&py) {
                    if lx > x0 + full_w - 50.0 {
                        self.pending_action = CcAction::OpenSession;
                        self.is_compact = true;
                        self.size_spring.set_target(0.0);
                    } else {
                        self.pending_action = CcAction::CycleTheme;
                    }
                    self.needs_redraw = true;
                } else if (346.0..=386.0).contains(&py) {
                    let seg_w = (full_w - 16.0) / 3.0;
                    let idx = ((lx - x0) / (seg_w + 8.0)).floor().clamp(0.0, 2.0) as usize;
                    match idx {
                        0 => win_os::take_screenshot(),
                        1 => self.pending_action = CcAction::OpenSettings,
                        _ => win_os::open_home_dir(),
                    }
                    self.is_compact = true;
                    self.size_spring.set_target(0.0);
                    self.needs_redraw = true;
                }
            }
            _ => {}
        }
    }

    pub fn update_physics(&mut self, dt: f32) -> bool {
        if self.power_save {
            let changed = !self.size_spring.is_at_rest();
            self.size_spring.snap_to_target();
            return changed;
        }
        self.size_spring.update(dt);
        if (self.size_spring.value - self.size_spring.target).abs() < 0.003
            && self.size_spring.velocity.abs() < 0.02
        {
            self.size_spring.snap_to_target();
        }
        !self.size_spring.is_at_rest()
    }

    pub fn draw(&mut self, stats: &SysStats) {
        let t = self.size_spring.value.clamp(0.0, 1.0);
        let is_light = match self.theme_mode {
            1 => false,
            2 => true,
            _ => self.is_wallpaper_light,
        };
        let sw = self.width as f32;
        let sh = self.height as f32;
        let ptr = if self.hover_effects && self.is_hovered {
            (self.cursor_pos[0], self.cursor_pos[1])
        } else {
            (-10.0, -10.0)
        };
        self.overlay.fill(0);

        if t <= 0.12 {
            let a = ((0.12 - t) / 0.12).clamp(0.0, 1.0);
            let ink = if is_light {
                [14, 18, 26, (255.0 * a) as u8]
            } else {
                [250, 252, 255, (255.0 * a) as u8]
            };
            let px = sw - COMPACT_W - 10.0;
            self.font.draw_text_centered(
                &mut self.overlay,
                self.width,
                self.height,
                "CC · ≡",
                px + COMPACT_W * 0.5,
                COMPACT_H * 0.5,
                12.0,
                ink,
                [0, 0, 0, 0],
                FontWeight::SemiBold,
            );
            self.renderer
                .update_overlay(self.width, self.height, &self.overlay);
            let pill = GlassSurface::new()
                .material(Material::LiquidGlass)
                .shape(Shape::Capsule)
                .bounds(px / sw, 0.0, COMPACT_W / sw, COMPACT_H / sh)
                .blur(self.blur_radius)
                .style_mode(self.style_mode)
                .tint(0.0, 0.0, 1.0, if is_light { 1.0 } else { 0.0 })
                .element_type(27.0)
                .pointer_pos(ptr.0, ptr.1);
            let _ = self.renderer.render(&[pill]);
            return;
        }

        let a_u8 = |v: f32| (v * t).round().clamp(0.0, 255.0) as u8;
        let is_frag = self.panel_layout == PanelLayout::Fragmented;
        let is_sub = self.sub_glass == SubGlassMode::Glass;
        let ink = if is_light {
            [14, 18, 26, a_u8(255.0)]
        } else {
            [250, 252, 255, a_u8(255.0)]
        };
        let sub = if is_light {
            [40, 48, 64, a_u8(200.0)]
        } else {
            [218, 226, 240, a_u8(195.0)]
        };
        let tile = if is_frag || is_sub {
            [0, 0, 0, 0]
        } else if is_light {
            [0, 0, 0, a_u8(14.0)]
        } else {
            [255, 255, 255, a_u8(20.0)]
        };
        let accent = [
            self.accent_color[0],
            self.accent_color[1],
            self.accent_color[2],
            a_u8(225.0),
        ];
        let accent_ink = crate::theme::contrast_ink(self.accent_color);
        let accent_ink = [accent_ink[0], accent_ink[1], accent_ink[2], a_u8(255.0)];
        let left = self.card_left();
        let x0 = left + 18.0;
        let full_w = CARD_W - 36.0;
        let buf = &mut self.overlay;
        let (w, h) = (self.width, self.height);

        self.font.draw_text_centered_y(
            buf,
            w,
            h,
            "Control Center",
            x0 + 4.0,
            24.0,
            13.0,
            sub,
            [0, 0, 0, 0],
            FontWeight::SemiBold,
        );

        // Row 1: Wi-Fi & Bluetooth
        let half = (full_w - 12.0) * 0.5;
        for (i, (title, on)) in [
            ("Wi-Fi", stats.wifi_enabled),
            ("Bluetooth", stats.bt_enabled),
        ]
        .iter()
        .enumerate()
        {
            let tx = x0 + i as f32 * (half + 12.0);
            UIFont::draw_rounded_rect_fill(
                buf,
                w,
                h,
                tx + half * 0.5,
                73.0,
                half * 0.5,
                30.0,
                20.0,
                if *on { accent } else { tile },
            );
            let fg = if *on { accent_ink } else { ink };
            self.font.draw_text_centered(
                buf,
                w,
                h,
                title,
                tx + half * 0.5,
                66.0,
                13.0,
                fg,
                [0, 0, 0, 0],
                FontWeight::SemiBold,
            );
            self.font.draw_text_centered(
                buf,
                w,
                h,
                if *on { "On" } else { "Off" },
                tx + half * 0.5,
                83.0,
                11.0,
                fg,
                [0, 0, 0, 0],
                FontWeight::Medium,
            );
        }

        // Row 2: Mute, DND, Eco, Style
        let style_lbl = if self.style_mode >= 1.5 {
            "Liquid"
        } else if self.style_mode >= 0.5 {
            "Frost"
        } else {
            "Solid"
        };
        let slot_w = (full_w - 30.0) / 4.0;
        for (i, (lbl, active)) in [
            (
                if stats.vol_muted { "Muted" } else { "Mute" },
                stats.vol_muted,
            ),
            ("DND", self.dnd_on),
            (
                if self.power_save { "Eco" } else { "Full" },
                self.power_save,
            ),
            (style_lbl, self.style_mode >= 1.5),
        ]
        .iter()
        .enumerate()
        {
            let cx = x0 + slot_w * 0.5 + i as f32 * (slot_w + 10.0);
            let bg = if i == 0 && *active {
                [255, 69, 58, a_u8(230.0)]
            } else if *active {
                accent
            } else {
                tile
            };
            UIFont::draw_rounded_rect_fill(buf, w, h, cx, 143.0, slot_w * 0.5, 24.0, 16.0, bg);
            let fg = if i == 0 && *active {
                [255, 255, 255, a_u8(255.0)]
            } else if *active {
                accent_ink
            } else {
                ink
            };
            self.font.draw_text_centered(
                buf,
                w,
                h,
                lbl,
                cx,
                143.0,
                11.5,
                fg,
                [0, 0, 0, 0],
                FontWeight::SemiBold,
            );
        }

        // Rows 3 & 4: Sound & Display sliders
        for (sy, lbl, pct) in [
            (205.0f32, "Sound", stats.vol_pct),
            (261.0f32, "Display", stats.brightness_pct),
        ] {
            self.font.draw_text_centered_y(
                buf,
                w,
                h,
                lbl,
                x0 + 18.0,
                sy - 9.0,
                11.5,
                sub,
                [0, 0, 0, 0],
                FontWeight::SemiBold,
            );
            let pct_s = format!("{pct}%");
            self.font.draw_text_centered(
                buf,
                w,
                h,
                &pct_s,
                x0 + full_w - 28.0,
                sy - 9.0,
                11.5,
                sub,
                [0, 0, 0, 0],
                FontWeight::SemiBold,
            );
            let rail_l = x0 + 18.0;
            let rail_w = full_w - 36.0;
            let frac = (pct as f32 / 100.0).clamp(0.0, 1.0);
            UIFont::draw_rounded_rect_fill(
                buf,
                w,
                h,
                rail_l + rail_w * 0.5,
                sy + 10.0,
                rail_w * 0.5,
                2.5,
                2.5,
                if is_light {
                    [0, 0, 0, a_u8(32.0)]
                } else {
                    [255, 255, 255, a_u8(42.0)]
                },
            );
            let fw = (rail_w * frac).max(5.0);
            UIFont::draw_rounded_rect_fill(
                buf,
                w,
                h,
                rail_l + fw * 0.5,
                sy + 10.0,
                fw * 0.5,
                2.5,
                2.5,
                ink,
            );
        }

        // Row 5: Appearance + Power button
        let theme_lbl = match self.theme_mode {
            1 => "Appearance: Dark",
            2 => "Appearance: Light",
            _ => "Appearance: Auto",
        };
        let app_w = full_w - 56.0;
        UIFont::draw_rounded_rect_fill(
            buf,
            w,
            h,
            x0 + app_w * 0.5,
            314.0,
            app_w * 0.5,
            19.0,
            15.0,
            tile,
        );
        self.font.draw_text_centered(
            buf,
            w,
            h,
            theme_lbl,
            x0 + app_w * 0.5,
            314.0,
            12.0,
            ink,
            [0, 0, 0, 0],
            FontWeight::SemiBold,
        );
        UIFont::draw_rounded_rect_fill(
            buf,
            w,
            h,
            x0 + full_w - 22.0,
            314.0,
            22.0,
            19.0,
            19.0,
            tile,
        );
        self.font.draw_text_centered(
            buf,
            w,
            h,
            "Pwr",
            x0 + full_w - 22.0,
            314.0,
            10.5,
            ink,
            [0, 0, 0, 0],
            FontWeight::SemiBold,
        );

        // Row 6: Shot, Settings, Files
        let seg_w = (full_w - 16.0) / 3.0;
        for (i, lbl) in ["Shot", "Settings", "Files"].iter().enumerate() {
            let cx = x0 + seg_w * 0.5 + i as f32 * (seg_w + 8.0);
            UIFont::draw_rounded_rect_fill(buf, w, h, cx, 366.0, seg_w * 0.5, 18.0, 14.0, tile);
            self.font.draw_text_centered(
                buf,
                w,
                h,
                lbl,
                cx,
                366.0,
                12.0,
                ink,
                [0, 0, 0, 0],
                FontWeight::SemiBold,
            );
        }

        self.renderer.update_overlay(w, h, &self.overlay);
        let mut surfaces = Vec::with_capacity(14);
        if !is_frag {
            surfaces.push(
                GlassSurface::new()
                    .material(Material::LiquidGlass)
                    .shape(Shape::RoundedRectangle { radius: 24.0 })
                    .bounds(left / sw, 0.0, CARD_W / sw, CARD_H / sh)
                    .blur(self.blur_radius)
                    .style_mode(self.style_mode)
                    .tint(0.0, 0.0, t, if is_light { 1.0 } else { 0.0 })
                    .element_type(27.0)
                    .pointer_pos(ptr.0, ptr.1),
            );
        }
        if is_frag || is_sub {
            let gp = GlassParams {
                surf_w: sw,
                surf_h: sh,
                blur_radius: self.blur_radius,
                style_mode: self.style_mode,
                is_light: if is_light { 1.0 } else { 0.0 },
                alpha: t,
                pointer: ptr,
            };
            let cx_px = if self.is_hovered {
                self.cursor_pos[0] * sw
            } else {
                -999.0
            };
            let cy_px = if self.is_hovered {
                self.cursor_pos[1] * sh
            } else {
                -999.0
            };
            let push_t = |v: &mut Vec<GlassSurface>, x: f32, y: f32, w: f32, h: f32, r: f32| {
                let hi = cx_px >= x && cx_px <= x + w && cy_px >= y && cy_px <= y + h;
                v.push(tile_surface(x, y, w, h, r, gp, is_frag, hi));
            };
            push_t(&mut surfaces, x0, 43.0, half, 60.0, 20.0);
            push_t(&mut surfaces, x0 + half + 12.0, 43.0, half, 60.0, 20.0);
            for i in 0..4 {
                let tx = x0 + i as f32 * (slot_w + 10.0);
                push_t(&mut surfaces, tx, 119.0, slot_w, 48.0, 16.0);
            }
            push_t(&mut surfaces, x0, 182.0, full_w, 46.0, 18.0);
            push_t(&mut surfaces, x0, 238.0, full_w, 46.0, 18.0);
            push_t(&mut surfaces, x0, 295.0, app_w, 38.0, 15.0);
            push_t(&mut surfaces, x0 + full_w - 44.0, 295.0, 44.0, 38.0, 19.0);
            for i in 0..3 {
                let tx = x0 + i as f32 * (seg_w + 8.0);
                push_t(&mut surfaces, tx, 348.0, seg_w, 36.0, 14.0);
            }
        }
        let _ = self.renderer.render(&surfaces);
    }
}
