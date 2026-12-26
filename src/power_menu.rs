//! Centered 5-action Liquid Glass Session Menu for `atlantis-win`.
//! Supports Lock, Sleep, Sign Out, Reboot, and Shut Down with two-step confirmation
//! for destructive actions, keyboard navigation, and `PanelLayout`/`SubGlassMode`.

use crate::appearance::{tile_surface, GlassParams, PanelLayout, SubGlassMode};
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
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowBuilder, WindowLevel};

pub const PM_W: u32 = 600;
pub const PM_H: u32 = 196;
const BTN_COUNT: usize = 5;

pub struct PowerMenuWindow {
    pub window: Arc<Window>,
    pub renderer: GlassRenderer,
    pub font: UIFont,
    pub overlay: Vec<u8>,
    pub width: u32,
    pub height: u32,

    pub is_open: bool,
    pub selected: usize,
    pub armed: Option<usize>,
    pub hovered: Option<usize>,
    pub cursor_pos: [f32; 2],
    pub open_spring: Spring,

    pub style_mode: f32,
    pub panel_layout: PanelLayout,
    pub sub_glass: SubGlassMode,
    pub theme_mode: u32,
    pub blur_radius: f32,
    pub power_save: bool,
    pub hover_effects: bool,
    pub is_wallpaper_light: bool,
    pub needs_redraw: bool,
}

impl PowerMenuWindow {
    pub fn new<T>(
        elwt: &EventLoopWindowTarget<T>,
        gpu: &SharedGpu,
        screen_w: u32,
        screen_h: u32,
        wallpaper_buf: Option<&[u8]>,
        is_light: bool,
    ) -> Self {
        let pos_x = ((screen_w as i32) - (PM_W as i32)) / 2;
        let pos_y = ((screen_h as i32) - (PM_H as i32)) / 2;
        let window = Arc::new(
            WindowBuilder::new()
                .with_title("Atlantis Session")
                .with_inner_size(LogicalSize::new(PM_W, PM_H))
                .with_position(LogicalPosition::new(pos_x, pos_y))
                .with_decorations(false)
                .with_transparent(true)
                .with_resizable(false)
                .with_visible(false)
                .with_window_level(WindowLevel::AlwaysOnTop)
                .build(elwt)
                .expect("create power menu window"),
        );
        let mut renderer = gpu
            .create_renderer(window.clone(), PM_W, PM_H)
            .expect("create power menu renderer");
        if let Some(bg) = wallpaper_buf {
            let crop = glass_platform::WallpaperManager::get_wallpaper_crop(
                bg,
                pos_x as u32,
                pos_y as u32,
                PM_W,
                PM_H,
            );
            renderer.update_background(PM_W, PM_H, &crop);
        }
        Self {
            window,
            renderer,
            font: UIFont::new(),
            overlay: vec![0; (PM_W * PM_H * 4) as usize],
            width: PM_W,
            height: PM_H,
            is_open: false,
            selected: 0,
            armed: None,
            hovered: None,
            cursor_pos: [-10.0, -10.0],
            open_spring: Spring::with_params(
                0.0,
                SpringParams {
                    stiffness: 260.0,
                    damping: 24.0,
                    mass: 1.0,
                    initial_velocity: 0.0,
                    epsilon: 0.002,
                },
            ),
            style_mode: 2.0,
            panel_layout: PanelLayout::Unified,
            sub_glass: SubGlassMode::Flat,
            theme_mode: 0,
            blur_radius: 0.0,
            power_save: false,
            hover_effects: true,
            is_wallpaper_light: is_light,
            needs_redraw: false,
        }
    }

    pub fn toggle(&mut self) {
        if self.is_open {
            self.close();
        } else {
            self.is_open = true;
            self.armed = None;
            self.open_spring.set_target(1.0);
            if self.power_save {
                self.open_spring.snap_to_target();
            }
            self.window.set_visible(true);
            self.window.focus_window();
            self.needs_redraw = true;
        }
    }

    pub fn close(&mut self) {
        self.is_open = false;
        self.armed = None;
        self.hovered = None;
        self.open_spring.set_target(0.0);
        if self.power_save {
            self.open_spring.snap_to_target();
            self.window.set_visible(false);
        }
        self.needs_redraw = true;
    }

    fn slot_geom(&self, idx: usize) -> (f32, f32, f32, f32) {
        let gap = 14.0f32;
        let pad_x = 24.0f32;
        let sw =
            (self.width as f32 - pad_x * 2.0 - gap * (BTN_COUNT as f32 - 1.0)) / BTN_COUNT as f32;
        let x = pad_x + idx as f32 * (sw + gap);
        (x, 62.0, sw, 108.0)
    }

    fn hit_slot(&self, px: f32, py: f32) -> Option<usize> {
        for i in 0..BTN_COUNT {
            let (x, y, w, h) = self.slot_geom(i);
            if px >= x && px <= x + w && py >= y && py <= y + h {
                return Some(i);
            }
        }
        None
    }

    fn execute(&mut self, idx: usize) {
        let needs_confirm = matches!(idx, 3 | 4);
        if needs_confirm && self.armed != Some(idx) {
            self.armed = Some(idx);
            self.needs_redraw = true;
            return;
        }
        self.close();
        match idx {
            0 => win_os::lock_screen(),
            1 => win_os::suspend(),
            2 => {
                #[cfg(windows)]
                let _ = std::process::Command::new("shutdown").args(["/l"]).spawn();
            }
            3 => win_os::reboot(),
            _ => win_os::poweroff(),
        }
    }

    pub fn handle_event(&mut self, event: &WindowEvent) {
        if !self.is_open {
            return;
        }
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                let px = position.x as f32;
                let py = position.y as f32;
                self.cursor_pos = [px / self.width as f32, py / self.height as f32];
                let hit = self.hit_slot(px, py);
                if hit != self.hovered {
                    self.hovered = hit;
                    if let Some(i) = hit {
                        self.selected = i;
                    }
                    self.needs_redraw = true;
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                if let Some(i) = self.hovered {
                    self.execute(i);
                } else {
                    self.close();
                }
            }
            WindowEvent::KeyboardInput { event: ke, .. } if ke.state == ElementState::Pressed => {
                match ke.logical_key {
                    Key::Named(NamedKey::Escape) => self.close(),
                    Key::Named(NamedKey::ArrowLeft) => {
                        self.selected = (self.selected + BTN_COUNT - 1) % BTN_COUNT;
                        self.armed = None;
                        self.needs_redraw = true;
                    }
                    Key::Named(NamedKey::ArrowRight) => {
                        self.selected = (self.selected + 1) % BTN_COUNT;
                        self.armed = None;
                        self.needs_redraw = true;
                    }
                    Key::Named(NamedKey::Enter) => self.execute(self.selected),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    pub fn update_physics(&mut self, dt: f32) -> bool {
        if self.power_save {
            self.open_spring.snap_to_target();
            if !self.is_open {
                self.window.set_visible(false);
            }
            return false;
        }
        self.open_spring.update(dt);
        if !self.is_open && self.open_spring.value <= 0.02 {
            self.open_spring.snap_to_target();
            self.window.set_visible(false);
            return false;
        }
        !self.open_spring.is_at_rest()
    }

    pub fn draw(&mut self) {
        let t = self.open_spring.value.clamp(0.0, 1.0);
        if !self.is_open && t <= 0.02 {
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
        let a_u8 = |v: f32| (v * t).round().clamp(0.0, 255.0) as u8;
        let ink = if is_light {
            [14, 18, 26, a_u8(255.0)]
        } else {
            [250, 252, 255, a_u8(255.0)]
        };
        let sub = if is_light {
            [40, 48, 64, a_u8(200.0)]
        } else {
            [218, 226, 240, a_u8(200.0)]
        };
        let header = match self.armed {
            Some(3) => "Click Reboot again to confirm",
            Some(4) => "Click Power Off again to confirm",
            _ => "Session",
        };
        self.font.draw_text_centered_y(
            &mut self.overlay,
            self.width,
            self.height,
            header,
            28.0,
            30.0,
            13.5,
            if self.armed.is_some() {
                [255, 110, 96, a_u8(255.0)]
            } else {
                sub
            },
            [0, 0, 0, 0],
            FontWeight::SemiBold,
        );
        let labels = ["Lock", "Sleep", "Sign Out", "Reboot", "Power Off"];
        let is_frag = self.panel_layout == PanelLayout::Fragmented;
        let is_sub = self.sub_glass == SubGlassMode::Glass;
        for (i, label) in labels.iter().enumerate() {
            let (x, y, w, h) = self.slot_geom(i);
            let is_armed = self.armed == Some(i);
            let is_sel = self.selected == i || self.hovered == Some(i);
            let bg = if is_armed {
                [232, 64, 58, a_u8(215.0)]
            } else if is_frag || is_sub {
                [0, 0, 0, 0]
            } else if is_sel {
                if is_light {
                    [0, 0, 0, a_u8(26.0)]
                } else {
                    [255, 255, 255, a_u8(34.0)]
                }
            } else if is_light {
                [0, 0, 0, a_u8(10.0)]
            } else {
                [255, 255, 255, a_u8(14.0)]
            };
            UIFont::draw_rounded_rect_fill(
                &mut self.overlay,
                self.width,
                self.height,
                x + w * 0.5,
                y + h * 0.5,
                w * 0.5,
                h * 0.5,
                16.0,
                bg,
            );
            let fg = if is_armed {
                [255, 255, 255, a_u8(255.0)]
            } else {
                ink
            };
            self.font.draw_text_centered(
                &mut self.overlay,
                self.width,
                self.height,
                label,
                x + w * 0.5,
                y + h * 0.5,
                12.5,
                fg,
                [0, 0, 0, 0],
                FontWeight::SemiBold,
            );
        }
        self.renderer
            .update_overlay(self.width, self.height, &self.overlay);
        let ptr = if self.hover_effects && self.hovered.is_some() {
            (self.cursor_pos[0], self.cursor_pos[1])
        } else {
            (-10.0, -10.0)
        };
        let mut surfaces = Vec::with_capacity(6);
        if !is_frag {
            surfaces.push(
                GlassSurface::new()
                    .material(Material::LiquidGlass)
                    .shape(Shape::RoundedRectangle { radius: 24.0 })
                    .bounds(0.0, 0.0, 1.0, 1.0)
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
            for i in 0..BTN_COUNT {
                let (x, y, w, h) = self.slot_geom(i);
                let hi = self.selected == i || self.hovered == Some(i);
                surfaces.push(tile_surface(x, y, w, h, 16.0, gp, is_frag, hi));
            }
        }
        let _ = self.renderer.render(&surfaces);
    }
}
