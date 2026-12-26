//! Floating Liquid Glass On-Screen Display (OSD) HUD for `atlantis-win`.
//! Displays Volume, Mute, and Brightness feedback with smooth spring fade-in/out.

use glass_core::animation::{Spring, SpringParams};
use glass_core::font::{FontWeight, UIFont};
use glass_core::geometry::Shape;
use glass_core::renderer::GlassRenderer;
use glass_core::{GlassSurface, Material, SharedGpu};
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event_loop::EventLoopWindowTarget;
use winit::window::{Window, WindowBuilder, WindowLevel};

pub const OSD_W: u32 = 300;
pub const OSD_H: u32 = 56;
const PILL_W: f32 = 272.0;
const PILL_H: f32 = 42.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsdKind {
    Volume,
    Mute,
    #[allow(dead_code)]
    Brightness,
}

pub struct OsdWindow {
    pub window: Arc<Window>,
    pub renderer: GlassRenderer,
    pub font: UIFont,
    pub overlay: Vec<u8>,
    pub width: u32,
    pub height: u32,

    pub kind: OsdKind,
    pub value: u32,
    pub visible: bool,
    pub hide_at: Instant,
    pub alpha_spring: Spring,
    pub value_spring: Spring,

    pub style_mode: f32,
    pub theme_mode: u32,
    pub blur_radius: f32,
    pub power_save: bool,
    pub is_wallpaper_light: bool,
    pub needs_redraw: bool,
}

impl OsdWindow {
    pub fn new<T>(
        elwt: &EventLoopWindowTarget<T>,
        gpu: &SharedGpu,
        screen_w: u32,
        screen_h: u32,
        wallpaper_buf: Option<&[u8]>,
        is_light: bool,
    ) -> Self {
        let pos_x = ((screen_w as i32) - (OSD_W as i32)) / 2;
        let pos_y = (screen_h as i32 - OSD_H as i32 - 96).max(0);
        let window = Arc::new(
            WindowBuilder::new()
                .with_title("Atlantis OSD")
                .with_inner_size(LogicalSize::new(OSD_W, OSD_H))
                .with_position(LogicalPosition::new(pos_x, pos_y))
                .with_decorations(false)
                .with_transparent(true)
                .with_resizable(false)
                .with_visible(false)
                .with_window_level(WindowLevel::AlwaysOnTop)
                .build(elwt)
                .expect("create osd window"),
        );
        let mut renderer = gpu
            .create_renderer(window.clone(), OSD_W, OSD_H)
            .expect("create osd renderer");
        if let Some(bg) = wallpaper_buf {
            let crop = glass_platform::WallpaperManager::get_wallpaper_crop(
                bg,
                pos_x as u32,
                pos_y as u32,
                OSD_W,
                OSD_H,
            );
            renderer.update_background(OSD_W, OSD_H, &crop);
        }
        Self {
            window,
            renderer,
            font: UIFont::new(),
            overlay: vec![0; (OSD_W * OSD_H * 4) as usize],
            width: OSD_W,
            height: OSD_H,
            kind: OsdKind::Volume,
            value: 50,
            visible: false,
            hide_at: Instant::now() - Duration::from_secs(10),
            alpha_spring: Spring::with_params(
                0.0,
                SpringParams {
                    stiffness: 320.0,
                    damping: 26.0,
                    mass: 1.0,
                    initial_velocity: 0.0,
                    epsilon: 0.004,
                },
            ),
            value_spring: Spring::with_params(
                0.5,
                SpringParams {
                    stiffness: 260.0,
                    damping: 24.0,
                    mass: 1.0,
                    initial_velocity: 0.0,
                    epsilon: 0.002,
                },
            ),
            style_mode: 2.0,
            theme_mode: 0,
            blur_radius: 0.0,
            power_save: false,
            is_wallpaper_light: is_light,
            needs_redraw: false,
        }
    }

    pub fn show(&mut self, kind: OsdKind, value: u32) {
        self.kind = kind;
        self.value = value.min(100);
        self.visible = true;
        self.hide_at = Instant::now() + Duration::from_millis(1650);
        self.alpha_spring.set_target(1.0);
        self.value_spring.set_target(self.value as f32 / 100.0);
        if self.power_save {
            self.alpha_spring.snap_to_target();
            self.value_spring.snap_to_target();
        }
        self.window.set_visible(true);
        self.needs_redraw = true;
    }

    pub fn update_physics(&mut self, dt: f32) -> bool {
        if self.visible && Instant::now() >= self.hide_at {
            self.visible = false;
            self.alpha_spring.set_target(0.0);
        }
        if self.power_save {
            let changed = !self.alpha_spring.is_at_rest() || !self.value_spring.is_at_rest();
            self.alpha_spring.snap_to_target();
            self.value_spring.snap_to_target();
            if !self.visible {
                self.window.set_visible(false);
            }
            return changed;
        }
        self.alpha_spring.update(dt);
        self.value_spring.update(dt);
        let active = !self.alpha_spring.is_at_rest() || !self.value_spring.is_at_rest();
        if !self.visible && self.alpha_spring.value <= 0.02 {
            self.alpha_spring.snap_to_target();
            self.window.set_visible(false);
            return false;
        }
        active
    }

    pub fn draw(&mut self) {
        let a = self.alpha_spring.value.clamp(0.0, 1.0);
        if a <= 0.01 {
            let _ = self.renderer.render(&[]);
            return;
        }
        let is_light = match self.theme_mode {
            1 => false,
            2 => true,
            _ => self.is_wallpaper_light,
        };
        self.overlay.fill(0);
        let sw = self.width as f32;
        let sh = self.height as f32;
        let px = (sw - PILL_W) * 0.5;
        let py = (sh - PILL_H) * 0.5;
        let cy = sh * 0.5;
        let ink = if is_light {
            [14, 18, 26, (255.0 * a) as u8]
        } else {
            [250, 252, 255, (255.0 * a) as u8]
        };
        let track = if is_light {
            [0, 0, 0, (28.0 * a) as u8]
        } else {
            [255, 255, 255, (38.0 * a) as u8]
        };
        let label = match self.kind {
            OsdKind::Volume => "VOL",
            OsdKind::Mute => "MUTE",
            OsdKind::Brightness => "BRT",
        };
        self.font.draw_text_centered_y(
            &mut self.overlay,
            self.width,
            self.height,
            label,
            px + 18.0,
            cy,
            11.0,
            ink,
            [0, 0, 0, 0],
            FontWeight::SemiBold,
        );
        let bar_l = px + 62.0;
        let bar_w = 152.0f32;
        let ratio = self.value_spring.value.clamp(0.0, 1.0);
        UIFont::draw_rounded_rect_fill(
            &mut self.overlay,
            self.width,
            self.height,
            bar_l + bar_w * 0.5,
            cy,
            bar_w * 0.5,
            3.0,
            3.0,
            track,
        );
        let fill_w = (bar_w * ratio).max(6.0);
        UIFont::draw_rounded_rect_fill(
            &mut self.overlay,
            self.width,
            self.height,
            bar_l + fill_w * 0.5,
            cy,
            fill_w * 0.5,
            3.0,
            3.0,
            ink,
        );
        let pct = format!("{}%", self.value);
        self.font.draw_text_centered(
            &mut self.overlay,
            self.width,
            self.height,
            &pct,
            px + PILL_W - 28.0,
            cy,
            11.5,
            ink,
            [0, 0, 0, 0],
            FontWeight::SemiBold,
        );
        self.renderer
            .update_overlay(self.width, self.height, &self.overlay);
        let card = GlassSurface::new()
            .material(Material::LiquidGlass)
            .shape(Shape::Capsule)
            .bounds(px / sw, py / sh, PILL_W / sw, PILL_H / sh)
            .blur(self.blur_radius)
            .style_mode(self.style_mode)
            .tint(0.0, 0.0, a, if is_light { 1.0 } else { 0.0 })
            .element_type(27.0);
        let _ = self.renderer.render(&[card]);
    }
}
