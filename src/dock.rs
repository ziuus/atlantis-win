//! Atlantis-Win Bottom Liquid Glass Dock.

use crate::win_os;
use glass_core::font::UIFont;
use glass_core::geometry::Shape;
use glass_core::renderer::GlassRenderer;
use glass_core::{GlassSurface, Material, SharedGpu};
use std::sync::Arc;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::EventLoopWindowTarget;
use winit::window::{Window, WindowBuilder, WindowLevel};

pub const DOCK_W: u32 = 460;
pub const DOCK_H: u32 = 84;

pub struct DockItem {
    pub icon: &'static str,
    pub target: &'static str,
}

pub struct DockWindow {
    pub window: Arc<Window>,
    pub renderer: GlassRenderer,
    pub overlay: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub power_save: bool,
    pub app_backdrop_solid: bool,
    pub is_window_overlapping: bool,
    pub hover_effects: bool,
    pub is_hovered: bool,
    pub style_mode: f32,
    pub theme_mode: u32,
    pub pure_bw: bool,
    pub accent_color: [u8; 3],
    pub blur_radius: f32,
    pub is_wallpaper_light: bool,
    pub cursor_pos: [f32; 2],
    pub hovered_idx: Option<usize>,
    pub items: Vec<DockItem>,
    pub icon_style: crate::glass_icons::DockIconStyle,
    pub glass_icon_cache: std::collections::HashMap<
        (String, crate::glass_icons::DockIconStyle, bool),
        crate::glass_icons::IconMip,
    >,
    pub needs_redraw: bool,
}

impl DockWindow {
    pub fn new<T>(
        elwt: &EventLoopWindowTarget<T>,
        gpu: &SharedGpu,
        screen_w: u32,
        screen_h: u32,
        wallpaper_buf: Option<&[u8]>,
        is_light: bool,
    ) -> Self {
        let pos_x = (screen_w as i32 - DOCK_W as i32) / 2;
        let pos_y = (screen_h as i32 - DOCK_H as i32 - 12).max(0);
        let window = Arc::new(
            WindowBuilder::new()
                .with_title("Atlantis Dock")
                .with_inner_size(LogicalSize::new(DOCK_W, DOCK_H))
                .with_position(LogicalPosition::new(pos_x, pos_y))
                .with_decorations(false)
                .with_transparent(true)
                .with_resizable(false)
                .with_window_level(WindowLevel::AlwaysOnTop)
                .build(elwt)
                .expect("create dock window"),
        );
        let mut renderer = gpu
            .create_renderer(window.clone(), DOCK_W, DOCK_H)
            .expect("create dock renderer");
        if let Some(bg) = wallpaper_buf {
            let crop = glass_platform::WallpaperManager::get_wallpaper_crop(
                bg,
                pos_x.max(0) as u32,
                pos_y.max(0) as u32,
                DOCK_W,
                DOCK_H,
            );
            renderer.update_background(DOCK_W, DOCK_H, &crop);
        }

        Self {
            window,
            renderer,
            overlay: vec![0; (DOCK_W * DOCK_H * 4) as usize],
            width: DOCK_W,
            height: DOCK_H,
            power_save: false,
            app_backdrop_solid: true,
            is_window_overlapping: false,
            hover_effects: true,
            is_hovered: false,
            style_mode: 2.0,
            theme_mode: 0,
            pure_bw: true,
            accent_color: [0, 0, 0],
            blur_radius: 0.0,
            is_wallpaper_light: is_light,
            cursor_pos: [-1.0, -1.0],
            hovered_idx: None,
            items: vec![
                DockItem {
                    icon: "terminal",
                    target: "wt.exe",
                },
                DockItem {
                    icon: "browser",
                    target: "msedge.exe",
                },
                DockItem {
                    icon: "folder",
                    target: "explorer.exe",
                },
                DockItem {
                    icon: "editor",
                    target: "code",
                },
                DockItem {
                    icon: "launcher",
                    target: "__launcher__",
                },
                DockItem {
                    icon: "settings",
                    target: "ms-settings:",
                },
            ],
            icon_style: crate::glass_icons::DockIconStyle::Color,
            glass_icon_cache: std::collections::HashMap::new(),
            needs_redraw: true,
        }
    }

    pub fn effective_is_light(&self) -> bool {
        match self.theme_mode {
            1 => false,
            2 => true,
            _ => self.is_wallpaper_light,
        }
    }

    pub fn effective_style_mode(&self) -> f32 {
        if self.app_backdrop_solid && self.is_window_overlapping {
            0.0
        } else {
            self.style_mode
        }
    }

    pub fn handle_event(&mut self, event: &WindowEvent) -> Option<&'static str> {
        match event {
            WindowEvent::CursorEntered { .. } => {
                self.is_hovered = true;
                if self.hover_effects {
                    self.needs_redraw = true;
                }
                None
            }
            WindowEvent::CursorMoved { position, .. } => {
                let px = position.x as f32;
                let py = position.y as f32;
                self.is_hovered = true;
                self.cursor_pos = [px / self.width as f32, py / self.height as f32];
                let step = (self.width as f32 - 48.0) / self.items.len() as f32;
                let idx = ((px - 24.0) / step).floor() as isize;
                let next = if idx >= 0 && (idx as usize) < self.items.len() {
                    Some(idx as usize)
                } else {
                    None
                };
                if next != self.hovered_idx || self.hover_effects {
                    self.hovered_idx = next;
                    self.needs_redraw = true;
                }
                None
            }
            WindowEvent::CursorLeft { .. } => {
                self.is_hovered = false;
                self.cursor_pos = [-10.0, -10.0];
                self.hovered_idx = None;
                self.needs_redraw = true;
                None
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                if let Some(i) = self.hovered_idx {
                    let target = self.items[i].target;
                    if target == "__launcher__" {
                        return Some("launcher");
                    }
                    win_os::launch_app(target);
                }
                None
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            } => {
                let mut next = self.icon_style.next();
                if next == crate::glass_icons::DockIconStyle::App {
                    next = crate::glass_icons::DockIconStyle::Color;
                }
                self.icon_style = next;
                eprintln!("[atlantis-win] dock icon_style = {}", next.as_str());
                self.needs_redraw = true;
                None
            }
            _ => None,
        }
    }

    pub fn draw(&mut self) {
        self.overlay.fill(0);
        let is_light = self.effective_is_light();
        let eff_style = self.effective_style_mode();
        let col = if is_light {
            if self.pure_bw {
                [0, 0, 0, 255]
            } else {
                [14, 18, 26, 255]
            }
        } else {
            if self.pure_bw {
                [255, 255, 255, 255]
            } else {
                [248, 250, 255, 255]
            }
        };
        let step = (self.width as f32 - 48.0) / self.items.len() as f32;
        let cy = self.height as f32 * 0.5;
        let _ = col;

        for (i, item) in self.items.iter().enumerate() {
            let cx = 24.0 + step * (i as f32 + 0.5);
            let hovered = self.hovered_idx == Some(i);
            let scale = if hovered { 1.14 } else { 1.0 };
            if hovered {
                let bg = if is_light {
                    [0, 0, 0, 16]
                } else {
                    [255, 255, 255, 26]
                };
                UIFont::draw_rounded_rect_fill(
                    &mut self.overlay,
                    self.width,
                    self.height,
                    cx,
                    cy - 2.0,
                    24.0 * scale,
                    24.0 * scale,
                    13.0 * scale,
                    bg,
                );
            }
            let style = self.icon_style;
            let key = (format!("{}|{}", item.icon, item.target), style, is_light);
            let mip = self.glass_icon_cache.entry(key).or_insert_with(|| {
                crate::glass_icons::render_dock_icon_mip(
                    item.icon,
                    item.icon,
                    item.target,
                    style,
                    is_light,
                )
            });
            crate::glass_icons::blit_icon_mip(
                &mut self.overlay,
                (self.width, self.height),
                mip,
                (cx.round(), if hovered { cy - 3.0 } else { cy.round() }),
                46.0 * scale,
                1.0,
            );
        }

        self.renderer
            .update_overlay(self.width, self.height, &self.overlay);
        let card = GlassSurface::new()
            .material(Material::LiquidGlass)
            .shape(Shape::Capsule)
            .bounds(0.02, 0.08, 0.96, 0.84)
            .blur(self.blur_radius)
            .style_mode(eff_style)
            .tint(0.0, 0.0, 1.0, if is_light { 1.0 } else { 0.0 })
            .element_type(27.0)
            .pointer_pos(
                if self.hover_effects && self.is_hovered {
                    self.cursor_pos[0]
                } else {
                    -10.0
                },
                if self.hover_effects && self.is_hovered {
                    self.cursor_pos[1]
                } else {
                    -10.0
                },
            );
        let _ = self.renderer.render(&[card]);
    }
}
