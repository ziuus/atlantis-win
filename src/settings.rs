//! Centered in-shell Liquid Glass Settings Studio for `atlantis-win`.
//! Triggered with `F10` or `Ctrl+,`. Changes apply live to every widget and
//! persist automatically to `%LOCALAPPDATA%\atlantis\config.json`.

use crate::appearance::{tile_surface, GlassParams, PanelLayout, SubGlassMode};
use crate::glass_icons::DockIconStyle;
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

pub const SET_W: u32 = 540;
pub const SET_H: u32 = 432;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsAction {
    None,
    SetTheme(u32),
    SetStyle(u8),
    SetPanelLayout(PanelLayout),
    SetSubGlass(SubGlassMode),
    SetDockIcons(DockIconStyle),
    ToggleEco,
    ToggleHover,
    ToggleAppBg,
    OpenSession,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Close,
    Theme(u32),
    Style(u8),
    Layout(u8),
    SubGlass(u8),
    DockIcon(u8),
    Eco,
    Hover,
    AppBg,
    Session,
}

pub struct SettingsWindow {
    pub window: Arc<Window>,
    pub renderer: GlassRenderer,
    pub font: UIFont,
    pub overlay: Vec<u8>,
    pub width: u32,
    pub height: u32,

    pub is_open: bool,
    hovered: Option<Hit>,
    pub cursor_pos: [f32; 2],
    pub open_spring: Spring,

    pub theme_mode: u32,
    pub style_mode: f32,
    pub panel_layout: PanelLayout,
    pub sub_glass: SubGlassMode,
    pub dock_icon_style: DockIconStyle,
    pub power_save: bool,
    pub hover_effects: bool,
    pub app_backdrop_solid: bool,
    pub accent_color: [u8; 3],
    pub blur_radius: f32,
    pub is_wallpaper_light: bool,
    pub pending_action: SettingsAction,
    pub needs_redraw: bool,
}

impl SettingsWindow {
    pub fn new<T>(
        elwt: &EventLoopWindowTarget<T>,
        gpu: &SharedGpu,
        screen_w: u32,
        screen_h: u32,
        wallpaper_buf: Option<&[u8]>,
        is_light: bool,
    ) -> Self {
        let pos_x = ((screen_w as i32) - (SET_W as i32)) / 2;
        let pos_y = ((screen_h as i32) - (SET_H as i32)) / 2;
        let window = Arc::new(
            WindowBuilder::new()
                .with_title("Atlantis Settings")
                .with_inner_size(LogicalSize::new(SET_W, SET_H))
                .with_position(LogicalPosition::new(pos_x, pos_y))
                .with_decorations(false)
                .with_transparent(true)
                .with_resizable(false)
                .with_visible(false)
                .with_window_level(WindowLevel::AlwaysOnTop)
                .build(elwt)
                .expect("create settings window"),
        );
        let mut renderer = gpu
            .create_renderer(window.clone(), SET_W, SET_H)
            .expect("create settings renderer");
        if let Some(bg) = wallpaper_buf {
            let crop = glass_platform::WallpaperManager::get_wallpaper_crop(
                bg,
                pos_x as u32,
                pos_y as u32,
                SET_W,
                SET_H,
            );
            renderer.update_background(SET_W, SET_H, &crop);
        }
        Self {
            window,
            renderer,
            font: UIFont::new(),
            overlay: vec![0; (SET_W * SET_H * 4) as usize],
            width: SET_W,
            height: SET_H,
            is_open: false,
            hovered: None,
            cursor_pos: [-10.0, -10.0],
            open_spring: Spring::with_params(
                0.0,
                SpringParams {
                    stiffness: 260.0,
                    damping: 25.0,
                    mass: 0.9,
                    initial_velocity: 0.0,
                    epsilon: 0.002,
                },
            ),
            theme_mode: 0,
            style_mode: 2.0,
            panel_layout: PanelLayout::Unified,
            sub_glass: SubGlassMode::Flat,
            dock_icon_style: DockIconStyle::Color,
            power_save: false,
            hover_effects: true,
            app_backdrop_solid: true,
            accent_color: [18, 108, 224],
            blur_radius: 0.0,
            is_wallpaper_light: is_light,
            pending_action: SettingsAction::None,
            needs_redraw: false,
        }
    }

    pub fn toggle(&mut self) {
        if self.is_open {
            self.close();
        } else {
            self.is_open = true;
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
        self.hovered = None;
        self.open_spring.set_target(0.0);
        if self.power_save {
            self.open_spring.snap_to_target();
            self.window.set_visible(false);
        }
        self.needs_redraw = true;
    }

    pub fn take_action(&mut self) -> SettingsAction {
        std::mem::replace(&mut self.pending_action, SettingsAction::None)
    }

    fn hit_test(&self, px: f32, py: f32) -> Option<Hit> {
        if px >= self.width as f32 - 56.0 && py <= 58.0 {
            return Some(Hit::Close);
        }
        if (166.0..=512.0).contains(&px) {
            let seg3 = || ((px - 166.0) / (346.0 / 3.0)).floor().clamp(0.0, 2.0) as u8;
            let seg2 = || ((px - 166.0) / (346.0 / 2.0)).floor().clamp(0.0, 1.0) as u8;
            if (82.0..=118.0).contains(&py) {
                return Some(Hit::Theme(seg3() as u32));
            }
            if (128.0..=164.0).contains(&py) {
                return Some(Hit::Style(match seg3() {
                    0 => 2,
                    1 => 1,
                    _ => 0,
                }));
            }
            if (174.0..=210.0).contains(&py) {
                return Some(Hit::Layout(seg2()));
            }
            if (220.0..=256.0).contains(&py) {
                return Some(Hit::SubGlass(seg2()));
            }
            if (266.0..=302.0).contains(&py) {
                return Some(match seg3() {
                    0 => Hit::Eco,
                    1 => Hit::Hover,
                    _ => Hit::AppBg,
                });
            }
            if (322.0..=358.0).contains(&py) {
                return Some(Hit::DockIcon(seg2()));
            }
        }
        if (374.0..=412.0).contains(&py) && (28.0..=512.0).contains(&px) {
            return Some(Hit::Session);
        }
        None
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
                let hit = self.hit_test(px, py);
                if hit != self.hovered {
                    self.hovered = hit;
                    self.needs_redraw = true;
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                let Some(hit) = self.hovered else {
                    return;
                };
                match hit {
                    Hit::Close => self.close(),
                    Hit::Theme(t) => self.pending_action = SettingsAction::SetTheme(t),
                    Hit::Style(s) => self.pending_action = SettingsAction::SetStyle(s),
                    Hit::Layout(i) => {
                        self.pending_action = SettingsAction::SetPanelLayout(if i == 0 {
                            PanelLayout::Unified
                        } else {
                            PanelLayout::Fragmented
                        });
                    }
                    Hit::SubGlass(i) => {
                        self.pending_action = SettingsAction::SetSubGlass(if i == 0 {
                            SubGlassMode::Flat
                        } else {
                            SubGlassMode::Glass
                        });
                    }
                    Hit::DockIcon(i) => {
                        self.pending_action = SettingsAction::SetDockIcons(if i == 0 {
                            DockIconStyle::Color
                        } else {
                            DockIconStyle::Glass
                        });
                    }
                    Hit::Eco => self.pending_action = SettingsAction::ToggleEco,
                    Hit::Hover => self.pending_action = SettingsAction::ToggleHover,
                    Hit::AppBg => self.pending_action = SettingsAction::ToggleAppBg,
                    Hit::Session => {
                        self.pending_action = SettingsAction::OpenSession;
                        self.close();
                    }
                }
                self.needs_redraw = true;
            }
            WindowEvent::KeyboardInput { event: ke, .. }
                if ke.state == ElementState::Pressed
                    && ke.logical_key == Key::Named(NamedKey::Escape) =>
            {
                self.close();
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
        let is_frag = self.panel_layout == PanelLayout::Fragmented;
        let is_sub = self.sub_glass == SubGlassMode::Glass;
        let a_u8 = |v: f32| (v * t).round().clamp(0.0, 255.0) as u8;
        let ink = if is_light {
            [14, 18, 26, a_u8(255.0)]
        } else {
            [250, 252, 255, a_u8(255.0)]
        };
        let sub = if is_light {
            [40, 48, 64, a_u8(195.0)]
        } else {
            [218, 226, 240, a_u8(190.0)]
        };
        let tile = if is_frag || is_sub {
            [0, 0, 0, 0]
        } else if is_light {
            [0, 0, 0, a_u8(15.0)]
        } else {
            [255, 255, 255, a_u8(18.0)]
        };
        let pill_on = if is_light {
            [255, 255, 255, a_u8(210.0)]
        } else {
            [255, 255, 255, a_u8(48.0)]
        };
        let accent = [
            self.accent_color[0],
            self.accent_color[1],
            self.accent_color[2],
            a_u8(255.0),
        ];
        let accent_ink = crate::theme::contrast_ink(self.accent_color);
        let accent_ink = [accent_ink[0], accent_ink[1], accent_ink[2], a_u8(255.0)];

        self.overlay.fill(0);
        let buf = &mut self.overlay;
        let (w, h) = (self.width, self.height);

        self.font.draw_text_centered_y(
            buf,
            w,
            h,
            "Atlantis Settings",
            28.0,
            30.0,
            18.0,
            ink,
            [0, 0, 0, 0],
            FontWeight::SemiBold,
        );
        self.font.draw_text_centered_y(
            buf,
            w,
            h,
            "Live appearance controls · F10 or Ctrl+,",
            28.0,
            52.0,
            11.5,
            sub,
            [0, 0, 0, 0],
            FontWeight::Medium,
        );
        UIFont::draw_rounded_rect_fill(buf, w, h, 504.0, 34.0, 14.0, 14.0, 9.0, tile);
        self.font.draw_text_centered(
            buf,
            w,
            h,
            "x",
            504.0,
            33.5,
            14.0,
            ink,
            [0, 0, 0, 0],
            FontWeight::SemiBold,
        );

        let seg_row = |buf: &mut [u8], y: f32, label: &str, opts: &[(&str, bool)]| {
            self.font.draw_text_centered_y(
                buf,
                w,
                h,
                label,
                28.0,
                y,
                12.8,
                sub,
                [0, 0, 0, 0],
                FontWeight::SemiBold,
            );
            let track_x = 166.0f32;
            let track_w = 346.0f32;
            let sw = track_w / opts.len() as f32;
            UIFont::draw_rounded_rect_fill(
                buf,
                w,
                h,
                track_x + track_w * 0.5,
                y,
                track_w * 0.5,
                16.0,
                10.0,
                tile,
            );
            for (i, &(txt, active)) in opts.iter().enumerate() {
                let scx = track_x + sw * (i as f32 + 0.5);
                if active {
                    UIFont::draw_rounded_rect_fill(
                        buf,
                        w,
                        h,
                        scx,
                        y,
                        sw * 0.5 - 3.0,
                        13.0,
                        8.0,
                        pill_on,
                    );
                }
                self.font.draw_text_centered(
                    buf,
                    w,
                    h,
                    txt,
                    scx,
                    y,
                    12.0,
                    if active { ink } else { sub },
                    [0, 0, 0, 0],
                    FontWeight::SemiBold,
                );
            }
        };

        seg_row(
            buf,
            100.0,
            "Theme",
            &[
                ("Auto", self.theme_mode == 0),
                ("Dark", self.theme_mode == 1),
                ("Light", self.theme_mode == 2),
            ],
        );
        seg_row(
            buf,
            146.0,
            "Glass Style",
            &[
                ("Liquid", self.style_mode >= 1.5),
                ("Frost", self.style_mode >= 0.5 && self.style_mode < 1.5),
                ("Solid", self.style_mode < 0.5),
            ],
        );
        seg_row(
            buf,
            192.0,
            "Panel Layout",
            &[
                ("Unified", self.panel_layout == PanelLayout::Unified),
                ("Fragmented", self.panel_layout == PanelLayout::Fragmented),
            ],
        );
        seg_row(
            buf,
            238.0,
            "Sub-Controls",
            &[
                ("Flat", self.sub_glass == SubGlassMode::Flat),
                ("Glass", self.sub_glass == SubGlassMode::Glass),
            ],
        );

        self.font.draw_text_centered_y(
            buf,
            w,
            h,
            "Behavior",
            28.0,
            284.0,
            12.8,
            sub,
            [0, 0, 0, 0],
            FontWeight::SemiBold,
        );
        let tw = 346.0 / 3.0;
        for (i, (label, on)) in [
            ("Eco Mode", self.power_save),
            ("Hover FX", self.hover_effects),
            ("Solid on App", self.app_backdrop_solid),
        ]
        .iter()
        .enumerate()
        {
            let cx = 166.0 + tw * (i as f32 + 0.5);
            UIFont::draw_rounded_rect_fill(
                buf,
                w,
                h,
                cx,
                284.0,
                tw * 0.5 - 4.0,
                15.5,
                10.0,
                if *on { accent } else { tile },
            );
            self.font.draw_text_centered(
                buf,
                w,
                h,
                label,
                cx,
                284.0,
                11.8,
                if *on { accent_ink } else { ink },
                [0, 0, 0, 0],
                FontWeight::SemiBold,
            );
        }

        seg_row(
            buf,
            340.0,
            "Dock Icons",
            &[
                ("Color", self.dock_icon_style == DockIconStyle::Color),
                ("Glass", self.dock_icon_style == DockIconStyle::Glass),
            ],
        );

        UIFont::draw_rounded_rect_fill(buf, w, h, 270.0, 392.0, 242.0, 18.0, 11.0, tile);
        self.font.draw_text_centered(
            buf,
            w,
            h,
            "Open Session Menu (F9 / Ctrl+Alt+P)",
            270.0,
            392.0,
            12.2,
            ink,
            [0, 0, 0, 0],
            FontWeight::SemiBold,
        );

        self.renderer.update_overlay(w, h, &self.overlay);
        let ptr = if self.hover_effects && self.hovered.is_some() {
            (self.cursor_pos[0], self.cursor_pos[1])
        } else {
            (-10.0, -10.0)
        };
        let mut surfaces = Vec::with_capacity(10);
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
                surf_w: w as f32,
                surf_h: h as f32,
                blur_radius: self.blur_radius,
                style_mode: self.style_mode,
                is_light: if is_light { 1.0 } else { 0.0 },
                alpha: t,
                pointer: ptr,
            };
            if is_frag {
                surfaces.push(tile_surface(16.0, 12.0, 466.0, 52.0, 16.0, gp, true, false));
                surfaces.push(tile_surface(
                    14.0, 74.0, 512.0, 290.0, 20.0, gp, true, false,
                ));
            } else {
                for ry in [100.0f32, 146.0, 192.0, 238.0, 340.0] {
                    surfaces.push(tile_surface(
                        166.0,
                        ry - 16.0,
                        346.0,
                        32.0,
                        10.0,
                        gp,
                        false,
                        false,
                    ));
                }
            }
            surfaces.push(tile_surface(
                28.0,
                374.0,
                484.0,
                36.0,
                11.0,
                gp,
                is_frag,
                self.hovered == Some(Hit::Session),
            ));
        }
        let _ = self.renderer.render(&surfaces);
    }
}
