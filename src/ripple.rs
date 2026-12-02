//! Full-screen click-through underwater optical touch wave overlay for Atlantis-Win.

use crate::win_os;
use glass_core::geometry::Shape;
use glass_core::material::Material;
use glass_core::renderer::GlassRenderer;
use glass_core::{GlassSurface, SharedGpu};
use std::sync::Arc;
use std::time::Instant;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event_loop::EventLoopWindowTarget;
use winit::window::{Window, WindowBuilder, WindowLevel};

const RIPPLE_DURATION_SECS: f32 = 1.55;

pub struct RippleWindow {
    pub window: Arc<Window>,
    pub renderer: GlassRenderer,
    pub width: u32,
    pub height: u32,
    pub active: bool,
    pub started_at: Instant,
    pub origin: [f32; 2],
    pub needs_redraw: bool,
    bg_rgba: Vec<u8>,
}

impl RippleWindow {
    pub fn new<T>(
        elwt: &EventLoopWindowTarget<T>,
        gpu: &SharedGpu,
        screen_w: u32,
        screen_h: u32,
    ) -> Self {
        let width = screen_w.max(1280);
        let height = screen_h.max(720);
        let window = Arc::new(
            WindowBuilder::new()
                .with_title("Atlantis Ripple")
                .with_inner_size(LogicalSize::new(width, height))
                .with_position(LogicalPosition::new(0, 0))
                .with_decorations(false)
                .with_transparent(true)
                .with_resizable(false)
                .with_window_level(WindowLevel::AlwaysOnTop)
                .with_visible(false)
                .build(elwt)
                .expect("create ripple window"),
        );
        let _ = window.set_cursor_hittest(false);
        let renderer = gpu
            .create_renderer(window.clone(), width, height)
            .expect("create ripple renderer");

        Self {
            window,
            renderer,
            width,
            height,
            active: false,
            started_at: Instant::now(),
            origin: [0.5, 0.5],
            needs_redraw: false,
            bg_rgba: Vec::new(),
        }
    }

    pub fn trigger(&mut self, origin_norm: Option<[f32; 2]>, fallback_wp: Option<&[u8]>) {
        self.origin = origin_norm.unwrap_or([0.5, 0.5]);
        if !self.active || self.bg_rgba.is_empty() {
            if let Some(captured) = win_os::capture_screen_rgba(self.width, self.height) {
                self.bg_rgba = captured;
            } else if let Some(wp) = fallback_wp {
                self.bg_rgba = glass_platform::WallpaperManager::get_wallpaper_crop(
                    wp,
                    0,
                    0,
                    self.width,
                    self.height,
                );
            } else {
                let mut solid = vec![0u8; (self.width * self.height * 4) as usize];
                for px in solid.as_chunks_mut::<4>().0 {
                    px[0] = 22;
                    px[1] = 30;
                    px[2] = 44;
                    px[3] = 255;
                }
                self.bg_rgba = solid;
            }
        }
        self.renderer
            .update_background(self.width, self.height, &self.bg_rgba);
        self.active = true;
        self.started_at = Instant::now();
        self.needs_redraw = true;
        self.window.set_visible(true);
        let _ = self.window.set_cursor_hittest(false);
    }

    pub fn update_physics(&mut self) -> bool {
        if !self.active {
            return false;
        }
        if self.started_at.elapsed().as_secs_f32() >= RIPPLE_DURATION_SECS {
            self.active = false;
            self.needs_redraw = true;
            return true;
        }
        true
    }

    pub fn draw(&mut self) -> bool {
        if !self.active {
            let _ = self.renderer.render(&[]);
            self.window.set_visible(false);
            self.needs_redraw = false;
            return false;
        }

        let age = self.started_at.elapsed().as_secs_f32();
        if age >= RIPPLE_DURATION_SECS {
            self.active = false;
            self.needs_redraw = false;
            let _ = self.renderer.render(&[]);
            self.window.set_visible(false);
            return false;
        }

        let fade = 1.0 - ((age - 1.05).max(0.0) / 0.50).clamp(0.0, 1.0);
        let wave = GlassSurface::new()
            .material(Material::LiquidGlass)
            .shape(Shape::RoundedRectangle { radius: 0.0 })
            .bounds(0.0, 0.0, 1.0, 1.0)
            .curvature(0.0)
            .bevel(12.0)
            .refraction(36.0)
            .dispersion(0.16)
            .blur(0.0)
            .specular(1.30)
            .fresnel(0.65)
            .style_mode(2.0)
            .tint(age, fade, 1.0, 0.0)
            .element_type(29.0)
            .pointer_pos(self.origin[0], self.origin[1]);
        let _ = self.renderer.render(&[wave]);
        self.needs_redraw = false;
        true
    }
}
