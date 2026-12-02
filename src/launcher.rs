//! Atlantis-Win 2-Card Spatial Liquid Glass Launcher.

use crate::win_os::{self, WinApp};
use glass_core::animation::{Spring, SpringParams};
use glass_core::font::{FontWeight, UIFont};
use glass_core::geometry::Shape;
use glass_core::renderer::GlassRenderer;
use glass_core::{GlassSurface, Material, SharedGpu};
use std::collections::HashMap;
use std::sync::Arc;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::EventLoopWindowTarget;
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{Window, WindowBuilder, WindowLevel};

pub const LAUNCHER_COMPACT_W: u32 = 620;
pub const LAUNCHER_WIDE_W: u32 = 860;
pub const LAUNCHER_H: u32 = 444;
const SEARCH_X: f32 = 10.0;
const SEARCH_Y: f32 = 8.0;
const SEARCH_H: f32 = 60.0;
const PANEL_X: f32 = 10.0;
const PANEL_Y: f32 = 80.0;
const PANEL_H: f32 = 354.0;
const PANEL_RADIUS: f32 = 28.0;
const LIST_X: f32 = 24.0;
const LIST_TOP_Y: f32 = 96.0;
const ROW_H: f32 = 60.0;
const FOOTER_TEXT_Y: f32 = 414.0;
const MAX_VISIBLE_ROWS: usize = 5;

struct WinLauncherLayout {
    search_w: f32,
    panel_w: f32,
    list_w: f32,
    detail_x: f32,
    detail_w: f32,
}

struct SearchPills {
    mode_cx: f32,
    mode_hw: f32,
    badge: String,
    det_cx: f32,
    det_hw: f32,
    det_lbl: &'static str,
    desc_cx: f32,
    desc_hw: f32,
    desc_lbl: &'static str,
}

#[derive(Debug, Clone)]
enum SearchResult {
    Calc { expr: String, value: String },
    App(WinApp),
}

pub struct LauncherWindow {
    pub window: Arc<Window>,
    pub renderer: GlassRenderer,
    pub font: UIFont,
    pub overlay: Vec<u8>,
    pub bg_wide_crop: Option<Vec<u8>>,
    pub screen_w: u32,
    pub width: u32,
    pub height: u32,
    pub pos_x: i32,
    pub pos_y: i32,

    pub is_open: bool,
    pub is_hovered: bool,
    pub hover_effects: bool,
    pub show_details: bool,
    pub show_descriptions: bool,
    pub power_save: bool,
    pub app_backdrop_solid: bool,
    pub is_window_overlapping: bool,
    pub style_mode: f32,
    pub theme_mode: u32,
    pub pure_bw: bool,
    pub accent_color: [u8; 3],
    pub blur_radius: f32,
    pub is_wallpaper_light: bool,
    pub cursor_pos: [f32; 2],
    pub modifiers: ModifiersState,

    pub open_spring: Spring,
    pub panel_spring: Spring,
    pub sel_y_spring: Spring,
    pub query: String,
    pub selected_idx: usize,
    pub scroll_offset: usize,
    pub apps: Vec<WinApp>,
    pub freq: HashMap<String, u32>,
    filtered: Vec<SearchResult>,
    pub needs_redraw: bool,
}

impl LauncherWindow {
    pub fn new<T>(
        elwt: &EventLoopWindowTarget<T>,
        gpu: &SharedGpu,
        screen_w: u32,
        screen_h: u32,
        wallpaper_buf: Option<&[u8]>,
        is_light: bool,
    ) -> Self {
        let wide_x = (screen_w as i32 - LAUNCHER_WIDE_W as i32) / 2;
        let pos_x = (screen_w as i32 - LAUNCHER_COMPACT_W as i32) / 2;
        let pos_y = ((screen_h as i32 - LAUNCHER_H as i32) / 3).max(80);
        let window = Arc::new(
            WindowBuilder::new()
                .with_title("Atlantis Launcher")
                .with_inner_size(LogicalSize::new(LAUNCHER_COMPACT_W, LAUNCHER_H))
                .with_position(LogicalPosition::new(pos_x, pos_y))
                .with_decorations(false)
                .with_transparent(true)
                .with_resizable(false)
                .with_window_level(WindowLevel::AlwaysOnTop)
                .with_visible(false)
                .build(elwt)
                .expect("create launcher window"),
        );
        let bg_wide_crop = wallpaper_buf.map(|bg| {
            glass_platform::WallpaperManager::get_wallpaper_crop(
                bg,
                wide_x.max(0) as u32,
                pos_y.max(0) as u32,
                LAUNCHER_WIDE_W,
                LAUNCHER_H,
            )
        });
        let mut renderer = gpu
            .create_renderer(window.clone(), LAUNCHER_COMPACT_W, LAUNCHER_H)
            .expect("create launcher renderer");
        if let Some(bg) = wallpaper_buf {
            let crop = glass_platform::WallpaperManager::get_wallpaper_crop(
                bg,
                pos_x.max(0) as u32,
                pos_y.max(0) as u32,
                LAUNCHER_COMPACT_W,
                LAUNCHER_H,
            );
            renderer.update_background(LAUNCHER_COMPACT_W, LAUNCHER_H, &crop);
        }

        let mut w = Self {
            window,
            renderer,
            font: UIFont::new(),
            overlay: vec![0; (LAUNCHER_COMPACT_W * LAUNCHER_H * 4) as usize],
            bg_wide_crop,
            screen_w,
            width: LAUNCHER_COMPACT_W,
            height: LAUNCHER_H,
            pos_x,
            pos_y,
            is_open: false,
            is_hovered: false,
            hover_effects: true,
            show_details: false,
            show_descriptions: false,
            power_save: false,
            app_backdrop_solid: true,
            is_window_overlapping: false,
            style_mode: 2.0,
            theme_mode: 0,
            pure_bw: true,
            accent_color: [0, 0, 0],
            blur_radius: 0.0,
            is_wallpaper_light: is_light,
            cursor_pos: [-10.0, -10.0],
            modifiers: ModifiersState::empty(),
            open_spring: Spring::with_params(
                0.0,
                SpringParams {
                    stiffness: 420.0,
                    damping: 41.0,
                    mass: 1.0,
                    initial_velocity: 0.0,
                    epsilon: 0.002,
                },
            ),
            panel_spring: Spring::with_params(
                0.0,
                SpringParams {
                    stiffness: 240.0,
                    damping: 30.0,
                    mass: 1.05,
                    initial_velocity: 0.0,
                    epsilon: 0.002,
                },
            ),
            sel_y_spring: Spring::with_params(
                LIST_TOP_Y + ROW_H * 0.5,
                SpringParams {
                    stiffness: 780.0,
                    damping: 44.0,
                    mass: 0.65,
                    initial_velocity: 0.0,
                    epsilon: 0.25,
                },
            ),
            query: String::new(),
            selected_idx: 0,
            scroll_offset: 0,
            apps: win_os::scan_apps(),
            freq: Self::load_freq(),
            filtered: Vec::new(),
            needs_redraw: false,
        };
        w.refilter();
        w
    }

    fn freq_path() -> std::path::PathBuf {
        win_os::data_dir().join("launcher_freq.json")
    }

    fn load_freq() -> HashMap<String, u32> {
        std::fs::read_to_string(Self::freq_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn save_freq(&self) {
        let path = Self::freq_path();
        if let Some(p) = path.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        if let Ok(json) = serde_json::to_string(&self.freq) {
            let _ = std::fs::write(path, json);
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

    pub fn toggle(&mut self) {
        if self.is_open {
            self.close();
        } else {
            self.open();
        }
    }

    fn layout(&self) -> WinLauncherLayout {
        if self.show_details {
            WinLauncherLayout {
                search_w: 840.0,
                panel_w: 480.0,
                list_w: 452.0,
                detail_x: 502.0,
                detail_w: 348.0,
            }
        } else {
            WinLauncherLayout {
                search_w: 600.0,
                panel_w: 600.0,
                list_w: 572.0,
                detail_x: 502.0,
                detail_w: 348.0,
            }
        }
    }

    fn apply_window_geometry(&mut self) {
        let target_w = if self.show_details {
            LAUNCHER_WIDE_W
        } else {
            LAUNCHER_COMPACT_W
        };
        if self.width == target_w {
            return;
        }
        self.width = target_w;
        self.pos_x = (self.screen_w as i32 - target_w as i32) / 2;
        let _ = self
            .window
            .request_inner_size(LogicalSize::new(target_w, LAUNCHER_H));
        self.window
            .set_outer_position(LogicalPosition::new(self.pos_x, self.pos_y));
        self.renderer.resize(target_w, LAUNCHER_H);
        self.overlay.resize((target_w * LAUNCHER_H * 4) as usize, 0);
        if let Some(wide) = &self.bg_wide_crop {
            if target_w == LAUNCHER_WIDE_W {
                self.renderer
                    .update_background(LAUNCHER_WIDE_W, LAUNCHER_H, wide);
            } else {
                let x_off = ((LAUNCHER_WIDE_W - LAUNCHER_COMPACT_W) / 2) as usize;
                let mut sub = Vec::with_capacity((LAUNCHER_COMPACT_W * LAUNCHER_H * 4) as usize);
                let wide_stride = (LAUNCHER_WIDE_W * 4) as usize;
                let sub_stride = (LAUNCHER_COMPACT_W * 4) as usize;
                for y in 0..LAUNCHER_H as usize {
                    let s = y * wide_stride + x_off * 4;
                    if s + sub_stride <= wide.len() {
                        sub.extend_from_slice(&wide[s..s + sub_stride]);
                    }
                }
                if sub.len() == (LAUNCHER_COMPACT_W * LAUNCHER_H * 4) as usize {
                    self.renderer
                        .update_background(LAUNCHER_COMPACT_W, LAUNCHER_H, &sub);
                }
            }
        }
    }

    fn target_sel_y(&self) -> f32 {
        let slot = self
            .selected_idx
            .saturating_sub(self.scroll_offset)
            .min(MAX_VISIBLE_ROWS - 1);
        LIST_TOP_Y + ROW_H * 0.5 + (slot as f32) * ROW_H
    }

    fn persist_config(&self) {
        let cfg_path = win_os::data_dir().join("config.json");
        if let Some(p) = cfg_path.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let mut root = std::fs::read_to_string(&cfg_path)
            .ok()
            .and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok())
            .unwrap_or_else(|| serde_json::json!({}));
        root["launcher_details"] = serde_json::json!(self.show_details);
        root["launcher_descriptions"] = serde_json::json!(self.show_descriptions);
        if let Ok(s) = serde_json::to_string_pretty(&root) {
            let _ = std::fs::write(&cfg_path, s);
        }
    }

    pub fn set_details(&mut self, enabled: bool, persist: bool) {
        if self.show_details == enabled {
            return;
        }
        self.show_details = enabled;
        self.apply_window_geometry();
        if persist {
            self.persist_config();
        }
        self.needs_redraw = true;
        if self.is_open {
            self.draw();
            self.needs_redraw = false;
        }
    }

    pub fn set_descriptions(&mut self, enabled: bool, persist: bool) {
        if self.show_descriptions == enabled {
            return;
        }
        self.show_descriptions = enabled;
        if persist {
            self.persist_config();
        }
        self.needs_redraw = true;
        if self.is_open {
            self.draw();
            self.needs_redraw = false;
        }
    }

    pub fn toggle_details(&mut self) {
        self.set_details(!self.show_details, true);
    }

    pub fn toggle_descriptions(&mut self) {
        self.set_descriptions(!self.show_descriptions, true);
    }

    pub fn open(&mut self) {
        self.is_open = true;
        self.is_window_overlapping = win_os::is_foreground_overlapping(
            self.pos_x,
            self.pos_y,
            self.width as i32,
            self.height as i32,
        );
        self.query.clear();
        self.selected_idx = 0;
        self.scroll_offset = 0;
        if self.apps.is_empty() {
            self.apps = win_os::scan_apps();
        }
        self.refilter();
        self.open_spring.set_target(1.0);
        self.panel_spring.set_target(1.0);
        if self.power_save {
            self.open_spring.snap_to_target();
            self.panel_spring.snap_to_target();
        }
        let start_y = LIST_TOP_Y + ROW_H * 0.5;
        self.sel_y_spring.set_target(start_y);
        self.sel_y_spring.snap_to_target();
        self.window.set_visible(true);
        self.window.focus_window();
        self.draw();
        self.needs_redraw = false;
    }

    pub fn close(&mut self) {
        self.is_open = false;
        self.is_hovered = false;
        self.cursor_pos = [-10.0, -10.0];
        self.open_spring.set_target(0.0);
        self.panel_spring.set_target(0.0);
        if self.power_save {
            self.open_spring.snap_to_target();
            self.panel_spring.snap_to_target();
            self.overlay.fill(0);
            self.renderer
                .update_overlay(self.width, self.height, &self.overlay);
            let _ = self.renderer.render(&[]);
            self.window.set_visible(false);
            self.needs_redraw = false;
        } else {
            self.needs_redraw = true;
        }
    }

    pub fn update_physics(&mut self, dt: f32) -> bool {
        if self.power_save {
            self.open_spring.snap_to_target();
            self.panel_spring.snap_to_target();
            self.sel_y_spring.snap_to_target();
            if !self.is_open {
                self.window.set_visible(false);
            }
            return false;
        }
        let eff_dt = dt.clamp(0.001, 0.033);
        let was_anim = !self.open_spring.is_at_rest()
            || !self.panel_spring.is_at_rest()
            || !self.sel_y_spring.is_at_rest();
        self.open_spring.update(eff_dt);
        self.panel_spring.update(eff_dt);
        self.sel_y_spring.update(eff_dt);
        if (self.open_spring.value - self.open_spring.target).abs() < 0.003 {
            self.open_spring.snap_to_target();
        }
        if (self.panel_spring.value - self.panel_spring.target).abs() < 0.003 {
            self.panel_spring.snap_to_target();
        }
        if (self.sel_y_spring.value - self.sel_y_spring.target).abs() < 0.35
            && self.sel_y_spring.velocity.abs() < 4.0
        {
            self.sel_y_spring.snap_to_target();
        }
        if !self.is_open && self.open_spring.value <= 0.005 {
            self.open_spring.snap_to_target();
            self.panel_spring.snap_to_target();
            self.window.set_visible(false);
        }
        let still_anim = !self.open_spring.is_at_rest()
            || !self.panel_spring.is_at_rest()
            || !self.sel_y_spring.is_at_rest();
        if was_anim || still_anim {
            self.needs_redraw = true;
        }
        still_anim
    }

    fn system_actions() -> Vec<WinApp> {
        vec![
            WinApp {
                name: "Lock Screen".into(),
                target: "__lock__".into(),
                comment: "Lock Windows session".into(),
                is_action: true,
            },
            WinApp {
                name: "Sleep".into(),
                target: "__sleep__".into(),
                comment: "Put PC to sleep".into(),
                is_action: true,
            },
            WinApp {
                name: "Reboot".into(),
                target: "__reboot__".into(),
                comment: "Restart Windows".into(),
                is_action: true,
            },
            WinApp {
                name: "Power Off".into(),
                target: "__poweroff__".into(),
                comment: "Shut down PC".into(),
                is_action: true,
            },
        ]
    }

    fn eval_math(expr: &str) -> Option<String> {
        let clean: String = expr.chars().filter(|c| !c.is_whitespace()).collect();
        if clean.is_empty()
            || !clean
                .chars()
                .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '*' | '/' | '.'))
            || !clean.chars().any(|c| matches!(c, '+' | '-' | '*' | '/'))
        {
            return None;
        }
        let val = eval_expr_add_sub(&clean)?;
        if val.is_finite() {
            if (val - val.round()).abs() < 1e-6 {
                Some(format!("{}", val.round() as i64))
            } else {
                Some(
                    format!("{:.4}", val)
                        .trim_end_matches('0')
                        .trim_end_matches('.')
                        .to_string(),
                )
            }
        } else {
            None
        }
    }

    fn refilter(&mut self) {
        self.filtered.clear();
        let q = self.query.trim().to_lowercase();
        if let Some(ans) = Self::eval_math(&self.query) {
            self.filtered.push(SearchResult::Calc {
                expr: self.query.trim().to_string(),
                value: ans,
            });
        }
        if let Some(cmd_q) = q.strip_prefix('>') {
            let cq = cmd_q.trim();
            for act in Self::system_actions() {
                if cq.is_empty() || act.name.to_lowercase().contains(cq) {
                    self.filtered.push(SearchResult::App(act));
                }
            }
        } else {
            let mut scored: Vec<(i32, &WinApp)> = self
                .apps
                .iter()
                .filter_map(|app| {
                    let nl = app.name.to_lowercase();
                    let fb = (*self.freq.get(&app.name).unwrap_or(&0) as i32) * 10;
                    if q.is_empty() {
                        Some((fb, app))
                    } else if nl.starts_with(&q) {
                        Some((1000 + fb, app))
                    } else if nl.contains(&q) {
                        Some((500 + fb, app))
                    } else {
                        None
                    }
                })
                .collect();
            scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
            for (_, app) in scored.into_iter().take(32) {
                self.filtered.push(SearchResult::App(app.clone()));
            }
        }
        if self.selected_idx >= self.filtered.len() {
            self.selected_idx = 0;
        }
        self.scroll_offset = 0;
        let ty = LIST_TOP_Y + ROW_H * 0.5;
        self.sel_y_spring.set_target(ty);
        self.sel_y_spring.snap_to_target();
    }

    fn activate_selected(&mut self) {
        let Some(item) = self.filtered.get(self.selected_idx).cloned() else {
            return;
        };
        match item {
            SearchResult::Calc { value, .. } => {
                win_os::copy_to_clipboard(&value);
                self.close();
            }
            SearchResult::App(app) => {
                *self.freq.entry(app.name.clone()).or_insert(0) += 1;
                self.save_freq();
                match app.target.as_str() {
                    "__lock__" => win_os::lock_screen(),
                    "__sleep__" => win_os::suspend(),
                    "__reboot__" => win_os::reboot(),
                    "__poweroff__" => win_os::poweroff(),
                    t => win_os::launch_app(t),
                }
                self.close();
            }
        }
    }

    fn pop_word(s: &mut String) {
        while s.ends_with(char::is_whitespace) {
            s.pop();
        }
        while s.ends_with(|c: char| !c.is_whitespace()) {
            s.pop();
        }
    }

    fn truncate_text(&self, text: &str, max_w: f32, size: f32, weight: FontWeight) -> String {
        if self.font.measure_text(text, size, weight) <= max_w {
            return text.to_string();
        }
        let mut out = String::new();
        for ch in text.chars() {
            let mut next = out.clone();
            next.push(ch);
            next.push('…');
            if self.font.measure_text(&next, size, weight) > max_w {
                break;
            }
            out.push(ch);
        }
        out.push('…');
        out
    }

    fn search_pills(&self, l: &WinLauncherLayout) -> SearchPills {
        let mode_lbl = if self.query.trim().starts_with('>') {
            "Actions"
        } else if Self::eval_math(&self.query).is_some() {
            "Math"
        } else {
            "Apps"
        };
        let badge = format!("{} · {}", mode_lbl, self.filtered.len());
        let bw = self.font.measure_text(&badge, 11.0, FontWeight::SemiBold);
        let mode_hw = (bw * 0.5 + 14.0).max(42.0);
        let mode_cx = SEARCH_X + l.search_w - 16.0 - mode_hw;

        let det_lbl = "Details";
        let dw = self.font.measure_text(det_lbl, 11.0, FontWeight::SemiBold);
        let det_hw = (dw * 0.5 + 13.0).max(36.0);
        let det_cx = mode_cx - mode_hw - 7.0 - det_hw;

        let desc_lbl = "Desc";
        let dsw = self.font.measure_text(desc_lbl, 11.0, FontWeight::SemiBold);
        let desc_hw = (dsw * 0.5 + 12.0).max(28.0);
        let desc_cx = det_cx - det_hw - 7.0 - desc_hw;

        SearchPills {
            mode_cx,
            mode_hw,
            badge,
            det_cx,
            det_hw,
            det_lbl,
            desc_cx,
            desc_hw,
            desc_lbl,
        }
    }

    fn ensure_selection_visible(&mut self) {
        if self.filtered.is_empty() {
            self.selected_idx = 0;
            self.scroll_offset = 0;
            let ty = LIST_TOP_Y + ROW_H * 0.5;
            self.sel_y_spring.set_target(ty);
            self.sel_y_spring.snap_to_target();
            return;
        }
        if self.selected_idx < self.scroll_offset {
            self.scroll_offset = self.selected_idx;
        } else if self.selected_idx >= self.scroll_offset + MAX_VISIBLE_ROWS {
            self.scroll_offset = self.selected_idx + 1 - MAX_VISIBLE_ROWS;
        }
        let ty = self.target_sel_y();
        self.sel_y_spring.set_target(ty);
        if self.power_save {
            self.sel_y_spring.snap_to_target();
        }
    }

    pub fn handle_event(&mut self, event: &WindowEvent) -> bool {
        if !self.is_open {
            return false;
        }
        match event {
            WindowEvent::ModifiersChanged(m) => {
                self.modifiers = m.state();
                false
            }
            WindowEvent::KeyboardInput { event: ke, .. } if ke.state == ElementState::Pressed => {
                let ctrl = self.modifiers.control_key();
                let alt = self.modifiers.alt_key();
                let logo = self.modifiers.super_key();
                match &ke.logical_key {
                    Key::Named(NamedKey::Escape) => {
                        self.close();
                        true
                    }
                    Key::Named(NamedKey::Enter) => {
                        self.activate_selected();
                        true
                    }
                    Key::Character(c)
                        if (ctrl || alt) && matches!(c.as_str(), "d" | "D" | "i" | "I") =>
                    {
                        self.toggle_details();
                        true
                    }
                    Key::Character(c) if (ctrl || alt) && matches!(c.as_str(), "e" | "E") => {
                        self.toggle_descriptions();
                        true
                    }
                    Key::Character(c) if ctrl && matches!(c.as_str(), "u" | "U") => {
                        if !self.query.is_empty() {
                            self.query.clear();
                            self.refilter();
                            self.needs_redraw = true;
                        }
                        true
                    }
                    Key::Named(NamedKey::ArrowDown) | Key::Named(NamedKey::Tab) => {
                        if !self.filtered.is_empty() {
                            self.selected_idx = (self.selected_idx + 1) % self.filtered.len();
                            self.ensure_selection_visible();
                        }
                        self.needs_redraw = true;
                        true
                    }
                    Key::Named(NamedKey::ArrowUp) => {
                        if !self.filtered.is_empty() {
                            self.selected_idx = if self.selected_idx == 0 {
                                self.filtered.len() - 1
                            } else {
                                self.selected_idx - 1
                            };
                            self.ensure_selection_visible();
                        }
                        self.needs_redraw = true;
                        true
                    }
                    Key::Named(NamedKey::PageDown) => {
                        if !self.filtered.is_empty() {
                            self.selected_idx =
                                (self.selected_idx + MAX_VISIBLE_ROWS).min(self.filtered.len() - 1);
                            self.ensure_selection_visible();
                        }
                        self.needs_redraw = true;
                        true
                    }
                    Key::Named(NamedKey::PageUp) => {
                        if !self.filtered.is_empty() {
                            self.selected_idx = self.selected_idx.saturating_sub(MAX_VISIBLE_ROWS);
                            self.ensure_selection_visible();
                        }
                        self.needs_redraw = true;
                        true
                    }
                    Key::Named(NamedKey::Backspace) => {
                        if !self.query.is_empty() {
                            if ctrl {
                                Self::pop_word(&mut self.query);
                            } else {
                                self.query.pop();
                            }
                            self.refilter();
                            self.needs_redraw = true;
                        }
                        true
                    }
                    Key::Named(NamedKey::Delete) => {
                        if !self.query.is_empty() {
                            self.query.pop();
                            self.refilter();
                            self.needs_redraw = true;
                        }
                        true
                    }
                    _ => {
                        if ctrl || alt || logo {
                            return false;
                        }
                        if let Some(txt) = &ke.text {
                            let mut pushed = false;
                            for ch in txt.chars() {
                                if !ch.is_control() {
                                    self.query.push(ch);
                                    pushed = true;
                                }
                            }
                            if pushed {
                                self.refilter();
                                self.needs_redraw = true;
                            }
                            pushed
                        } else {
                            false
                        }
                    }
                }
            }
            WindowEvent::CursorEntered { .. } => {
                self.is_hovered = true;
                if self.hover_effects {
                    self.needs_redraw = true;
                }
                self.hover_effects
            }
            WindowEvent::CursorLeft { .. } => {
                self.is_hovered = false;
                self.cursor_pos = [-10.0, -10.0];
                if self.hover_effects {
                    self.needs_redraw = true;
                }
                self.hover_effects
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.is_hovered = true;
                let lx = position.x as f32;
                let ly = position.y as f32;
                self.cursor_pos = [lx / self.width as f32, ly / self.height as f32];
                let l = self.layout();
                if lx >= LIST_X && lx <= LIST_X + l.list_w && ly >= LIST_TOP_Y {
                    let rel = ((ly - LIST_TOP_Y) / ROW_H).floor() as usize;
                    let idx = self.scroll_offset + rel;
                    if rel < MAX_VISIBLE_ROWS
                        && idx < self.filtered.len()
                        && self.selected_idx != idx
                    {
                        self.selected_idx = idx;
                        let ty = self.target_sel_y();
                        self.sel_y_spring.set_target(ty);
                        if self.power_save {
                            self.sel_y_spring.snap_to_target();
                        }
                        self.needs_redraw = true;
                    }
                }
                if self.hover_effects {
                    self.needs_redraw = true;
                }
                true
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                let lx = self.cursor_pos[0] * self.width as f32;
                let ly = self.cursor_pos[1] * self.height as f32;
                let l = self.layout();
                if lx >= LIST_X && lx <= LIST_X + l.list_w && ly >= LIST_TOP_Y {
                    let rel = ((ly - LIST_TOP_Y) / ROW_H).floor() as usize;
                    let idx = self.scroll_offset + rel;
                    if rel < MAX_VISIBLE_ROWS && idx < self.filtered.len() {
                        self.selected_idx = idx;
                        self.activate_selected();
                        return true;
                    }
                }
                let p = self.search_pills(&l);
                let scy = SEARCH_Y + SEARCH_H * 0.5;
                if (ly - scy).abs() <= 16.0 {
                    if (lx - p.desc_cx).abs() <= p.desc_hw {
                        self.toggle_descriptions();
                        return true;
                    }
                    if (lx - p.det_cx).abs() <= p.det_hw {
                        self.toggle_details();
                        return true;
                    }
                    if (lx - p.mode_cx).abs() <= p.mode_hw {
                        if self.query.trim().starts_with('>') {
                            self.query.clear();
                        } else {
                            self.query = ">".to_string();
                        }
                        self.refilter();
                        self.needs_redraw = true;
                        return true;
                    }
                }
                if self.show_details {
                    let d_cx = l.detail_x + l.detail_w * 0.5;
                    if (lx - d_cx).abs() <= 82.0 && (ly - (PANEL_Y + 306.0)).abs() <= 20.0 {
                        self.activate_selected();
                        return true;
                    }
                }
                false
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 24.0,
                };
                if dy < -0.2 && self.selected_idx + 1 < self.filtered.len() {
                    self.selected_idx += 1;
                    self.ensure_selection_visible();
                    self.needs_redraw = true;
                } else if dy > 0.2 && self.selected_idx > 0 {
                    self.selected_idx -= 1;
                    self.ensure_selection_visible();
                    self.needs_redraw = true;
                }
                true
            }
            _ => false,
        }
    }

    pub fn draw(&mut self) {
        let fade = self.open_spring.value.clamp(0.0, 1.0);
        if !self.is_open && fade <= 0.005 {
            self.overlay.fill(0);
            self.renderer
                .update_overlay(self.width, self.height, &self.overlay);
            let _ = self.renderer.render(&[]);
            self.window.set_visible(false);
            return;
        }

        self.render_overlay(1.0);
        self.renderer
            .update_overlay(self.width, self.height, &self.overlay);

        let is_light = if self.effective_is_light() { 1.0 } else { 0.0 };
        let eff_style = self.effective_style_mode();
        let w_total = self.width as f32;
        let h_total = self.height as f32;
        let l = self.layout();
        let (px, py) = if self.hover_effects && self.is_hovered {
            (self.cursor_pos[0], self.cursor_pos[1])
        } else {
            (-10.0, -10.0)
        };

        let mut surfaces = vec![
            GlassSurface::new()
                .material(Material::LiquidGlass)
                .shape(Shape::Capsule)
                .bounds(
                    SEARCH_X / w_total,
                    SEARCH_Y / h_total,
                    l.search_w / w_total,
                    SEARCH_H / h_total,
                )
                .curvature(24.0)
                .bevel(13.0)
                .refraction(16.0)
                .dispersion(0.11)
                .blur(self.blur_radius)
                .specular(1.25)
                .fresnel(0.60)
                .style_mode(eff_style)
                .tint(0.0, 0.0, fade, is_light)
                .element_type(27.0)
                .pointer_pos(px, py),
            GlassSurface::new()
                .material(Material::LiquidGlass)
                .shape(Shape::RoundedRectangle {
                    radius: PANEL_RADIUS,
                })
                .bounds(
                    PANEL_X / w_total,
                    PANEL_Y / h_total,
                    l.panel_w / w_total,
                    PANEL_H / h_total,
                )
                .curvature(24.0)
                .bevel(15.0)
                .refraction(18.0)
                .dispersion(0.12)
                .blur(self.blur_radius)
                .specular(1.20)
                .fresnel(0.60)
                .style_mode(eff_style)
                .tint(0.0, 0.0, fade, is_light)
                .element_type(27.0)
                .pointer_pos(px, py),
        ];

        if self.show_details {
            surfaces.push(
                GlassSurface::new()
                    .material(Material::LiquidGlass)
                    .shape(Shape::RoundedRectangle {
                        radius: PANEL_RADIUS,
                    })
                    .bounds(
                        l.detail_x / w_total,
                        PANEL_Y / h_total,
                        l.detail_w / w_total,
                        PANEL_H / h_total,
                    )
                    .curvature(24.0)
                    .bevel(15.0)
                    .refraction(18.0)
                    .dispersion(0.12)
                    .blur(self.blur_radius)
                    .specular(1.20)
                    .fresnel(0.60)
                    .style_mode(eff_style)
                    .tint(0.0, 0.0, fade, is_light)
                    .element_type(27.0)
                    .pointer_pos(px, py),
            );
        }

        let _ = self.renderer.render(&surfaces);
    }

    fn render_overlay(&mut self, t: f32) {
        self.overlay.fill(0);
        if t <= 0.02 {
            return;
        }
        let is_light = self.effective_is_light();
        let l = self.layout();
        let p = self.search_pills(&l);
        let a = (255.0 * t) as u8;
        let col_ink = if is_light {
            if self.pure_bw {
                [0, 0, 0, a]
            } else {
                [10, 14, 24, a]
            }
        } else if self.pure_bw {
            [255, 255, 255, a]
        } else {
            [245, 247, 252, a]
        };
        let col_dim = if is_light {
            if self.pure_bw {
                [0, 0, 0, (190.0 * t) as u8]
            } else {
                [42, 56, 76, (190.0 * t) as u8]
            }
        } else if self.pure_bw {
            [255, 255, 255, (195.0 * t) as u8]
        } else {
            [205, 218, 238, (195.0 * t) as u8]
        };
        let ac = self.accent_color;
        let col_acc = if self.pure_bw {
            if is_light {
                [0, 0, 0, (235.0 * t) as u8]
            } else if ac == [0, 0, 0] {
                [255, 255, 255, (235.0 * t) as u8]
            } else {
                [ac[0], ac[1], ac[2], (235.0 * t) as u8]
            }
        } else if is_light {
            [ac[0], ac[1], ac[2], (235.0 * t) as u8]
        } else {
            let lr = (ac[0] as u16 + 97).min(255) as u8;
            let lg = (ac[1] as u16 + 82).min(255) as u8;
            let lb = (ac[2] as u16 + 31).min(255) as u8;
            [lr, lg, lb, (235.0 * t) as u8]
        };
        let rim = if is_light {
            [0, 0, 0, (42.0 * t) as u8]
        } else {
            [255, 255, 255, (56.0 * t) as u8]
        };
        let sel_fill = if is_light {
            [0, 0, 0, (16.0 * t) as u8]
        } else {
            [255, 255, 255, (28.0 * t) as u8]
        };
        let sel_stroke = if is_light {
            [0, 0, 0, (44.0 * t) as u8]
        } else {
            [255, 255, 255, (72.0 * t) as u8]
        };
        let no_shadow = [0, 0, 0, 0];

        let scy = SEARCH_Y + SEARCH_H * 0.5;
        let mut owned_buf = std::mem::take(&mut self.overlay);
        let buf = &mut owned_buf;
        UIFont::draw_rounded_rect_stroke(
            buf,
            self.width,
            self.height,
            SEARCH_X + 28.5,
            scy - 1.5,
            5.5,
            5.5,
            5.5,
            1.5,
            col_acc,
        );
        UIFont::draw_segment(
            buf,
            self.width,
            self.height,
            (SEARCH_X + 32.8, scy + 2.8),
            (SEARCH_X + 37.2, scy + 7.2),
            1.6,
            col_acc,
        );

        let q_start = SEARCH_X + 56.0;
        let max_q_w = (p.desc_cx - p.desc_hw - 12.0 - q_start).max(120.0);
        let q_size = if self.query.is_empty() { 15.0 } else { 16.0 };
        let disp_q = if self.query.is_empty() {
            "Search apps, > commands, = math...".to_string()
        } else {
            self.truncate_text(&self.query, max_q_w, q_size, FontWeight::SemiBold)
        };
        let q_end = self.font.draw_text_centered_y(
            buf,
            self.width,
            self.height,
            &disp_q,
            q_start,
            scy,
            q_size,
            if self.query.is_empty() {
                col_dim
            } else {
                col_ink
            },
            no_shadow,
            FontWeight::SemiBold,
        );
        if !self.query.is_empty() {
            UIFont::draw_rounded_rect_fill(
                buf,
                self.width,
                self.height,
                q_end + 4.0,
                scy,
                1.2,
                11.0,
                0.6,
                col_acc,
            );
        }

        UIFont::draw_rounded_rect_stroke(
            buf,
            self.width,
            self.height,
            p.desc_cx,
            scy,
            p.desc_hw,
            14.0,
            14.0,
            if self.show_descriptions { 1.4 } else { 1.0 },
            if self.show_descriptions { col_acc } else { rim },
        );
        self.font.draw_text_centered(
            buf,
            self.width,
            self.height,
            p.desc_lbl,
            p.desc_cx,
            scy,
            11.0,
            if self.show_descriptions {
                col_ink
            } else {
                col_dim
            },
            no_shadow,
            FontWeight::SemiBold,
        );

        UIFont::draw_rounded_rect_stroke(
            buf,
            self.width,
            self.height,
            p.det_cx,
            scy,
            p.det_hw,
            14.0,
            14.0,
            if self.show_details { 1.4 } else { 1.0 },
            if self.show_details { col_acc } else { rim },
        );
        self.font.draw_text_centered(
            buf,
            self.width,
            self.height,
            p.det_lbl,
            p.det_cx,
            scy,
            11.0,
            if self.show_details { col_ink } else { col_dim },
            no_shadow,
            FontWeight::SemiBold,
        );

        UIFont::draw_rounded_rect_stroke(
            buf,
            self.width,
            self.height,
            p.mode_cx,
            scy,
            p.mode_hw,
            14.0,
            14.0,
            1.0,
            rim,
        );
        self.font.draw_text_centered(
            buf,
            self.width,
            self.height,
            &p.badge,
            p.mode_cx,
            scy,
            11.0,
            col_ink,
            no_shadow,
            FontWeight::SemiBold,
        );

        let row_cx = LIST_X + l.list_w * 0.5;
        if !self.filtered.is_empty()
            && self.selected_idx >= self.scroll_offset
            && self.selected_idx < self.scroll_offset + MAX_VISIBLE_ROWS
        {
            let sel_y = self.sel_y_spring.value.clamp(
                LIST_TOP_Y + ROW_H * 0.5,
                LIST_TOP_Y + ROW_H * (MAX_VISIBLE_ROWS as f32 - 0.5),
            );
            UIFont::draw_rounded_rect_fill(
                buf,
                self.width,
                self.height,
                row_cx,
                sel_y,
                l.list_w * 0.5 - 1.0,
                ROW_H * 0.5 - 3.0,
                16.0,
                sel_fill,
            );
            UIFont::draw_rounded_rect_stroke(
                buf,
                self.width,
                self.height,
                row_cx,
                sel_y,
                l.list_w * 0.5 - 1.0,
                ROW_H * 0.5 - 3.0,
                16.0,
                0.9,
                sel_stroke,
            );
            UIFont::draw_rounded_rect_fill(
                buf,
                self.width,
                self.height,
                LIST_X + 8.0,
                sel_y,
                1.8,
                12.5,
                1.8,
                col_acc,
            );
            if !self.show_details {
                if let Some(item) = self.filtered.get(self.selected_idx) {
                    let cta = match item {
                        SearchResult::Calc { .. } => "Copy  ↵",
                        SearchResult::App(a) => {
                            if a.is_action {
                                "Run  ↵"
                            } else {
                                "Open  ↵"
                            }
                        }
                    };
                    let cw = self.font.measure_text(cta, 12.0, FontWeight::SemiBold);
                    self.font.draw_text_centered_y(
                        buf,
                        self.width,
                        self.height,
                        cta,
                        LIST_X + l.list_w - 18.0 - cw,
                        sel_y,
                        12.0,
                        col_acc,
                        no_shadow,
                        FontWeight::SemiBold,
                    );
                }
            }
        }
        for slot in 0..MAX_VISIBLE_ROWS {
            let idx = self.scroll_offset + slot;
            let Some(item) = self.filtered.get(idx) else {
                break;
            };
            let ry = LIST_TOP_Y + ROW_H * 0.5 + (slot as f32) * ROW_H;
            let glyph = match item {
                SearchResult::Calc { .. } => "=",
                SearchResult::App(a) => {
                    if a.is_action {
                        ">"
                    } else {
                        "•"
                    }
                }
            };
            self.font.draw_text_centered(
                buf,
                self.width,
                self.height,
                glyph,
                LIST_X + 38.0,
                ry,
                if matches!(item, SearchResult::Calc { .. }) {
                    24.0
                } else {
                    18.0
                },
                col_acc,
                no_shadow,
                FontWeight::SemiBold,
            );
            match item {
                SearchResult::Calc { expr, value } => {
                    let res = self.truncate_text(
                        &format!("= {}", value),
                        (l.list_w - 200.0).max(160.0),
                        18.0,
                        FontWeight::SemiBold,
                    );
                    self.font.draw_text_centered_y(
                        buf,
                        self.width,
                        self.height,
                        &res,
                        LIST_X + 74.0,
                        ry,
                        18.0,
                        col_ink,
                        no_shadow,
                        FontWeight::SemiBold,
                    );
                    if self.show_details {
                        let cw = self.font.measure_text(expr, 13.0, FontWeight::SemiBold);
                        self.font.draw_text_centered_y(
                            buf,
                            self.width,
                            self.height,
                            expr,
                            LIST_X + l.list_w - 18.0 - cw,
                            ry,
                            13.0,
                            col_dim,
                            no_shadow,
                            FontWeight::SemiBold,
                        );
                    }
                }
                SearchResult::App(a) => {
                    let right_reserve = if !self.show_details { 96.0 } else { 24.0 };
                    let avail_w = (l.list_w - 76.0 - right_reserve).max(120.0);
                    if self.show_descriptions && !a.comment.is_empty() {
                        let t_tr = self.truncate_text(&a.name, avail_w, 14.0, FontWeight::SemiBold);
                        self.font.draw_text_centered_y(
                            buf,
                            self.width,
                            self.height,
                            &t_tr,
                            LIST_X + 74.0,
                            ry - 8.0,
                            14.0,
                            col_ink,
                            no_shadow,
                            FontWeight::SemiBold,
                        );
                        let d_tr =
                            self.truncate_text(&a.comment, avail_w, 11.0, FontWeight::SemiBold);
                        self.font.draw_text_centered_y(
                            buf,
                            self.width,
                            self.height,
                            &d_tr,
                            LIST_X + 74.0,
                            ry + 9.5,
                            11.0,
                            col_dim,
                            no_shadow,
                            FontWeight::SemiBold,
                        );
                    } else {
                        let t_tr = self.truncate_text(&a.name, avail_w, 14.5, FontWeight::SemiBold);
                        self.font.draw_text_centered_y(
                            buf,
                            self.width,
                            self.height,
                            &t_tr,
                            LIST_X + 74.0,
                            ry,
                            14.5,
                            col_ink,
                            no_shadow,
                            FontWeight::SemiBold,
                        );
                    }
                }
            }
        }

        if self.show_details {
            let insp_cx = l.detail_x + l.detail_w * 0.5;
            if let Some(sel) = self.filtered.get(self.selected_idx) {
                let (title, kind, desc, meta) = match sel {
                    SearchResult::Calc { expr, value } => (
                        format!("= {}", value),
                        "Calculator",
                        expr.clone(),
                        "Copy result to clipboard".to_string(),
                    ),
                    SearchResult::App(a) => {
                        let count = *self.freq.get(&a.name).unwrap_or(&0);
                        let m = if count > 0 {
                            format!("{}x launched", count)
                        } else {
                            a.target.clone()
                        };
                        (
                            a.name.clone(),
                            if a.is_action {
                                "System Action"
                            } else {
                                "Application"
                            },
                            a.comment.clone(),
                            m,
                        )
                    }
                };
                let ch = title
                    .chars()
                    .find(|c| c.is_alphanumeric())
                    .unwrap_or('•')
                    .to_uppercase()
                    .to_string();
                self.font.draw_text_centered(
                    buf,
                    self.width,
                    self.height,
                    &ch,
                    insp_cx,
                    PANEL_Y + 62.0,
                    32.0,
                    col_acc,
                    no_shadow,
                    FontWeight::SemiBold,
                );
                self.font.draw_text_centered(
                    buf,
                    self.width,
                    self.height,
                    kind,
                    insp_cx,
                    PANEL_Y + 104.0,
                    10.5,
                    col_acc,
                    no_shadow,
                    FontWeight::SemiBold,
                );
                let tr_t =
                    self.truncate_text(&title, l.detail_w - 38.0, 17.0, FontWeight::SemiBold);
                self.font.draw_text_centered(
                    buf,
                    self.width,
                    self.height,
                    &tr_t,
                    insp_cx,
                    PANEL_Y + 136.0,
                    17.0,
                    col_ink,
                    no_shadow,
                    FontWeight::SemiBold,
                );
                let tr_d = self.truncate_text(&desc, l.detail_w - 44.0, 12.0, FontWeight::SemiBold);
                self.font.draw_text_centered(
                    buf,
                    self.width,
                    self.height,
                    &tr_d,
                    insp_cx,
                    PANEL_Y + 174.0,
                    12.0,
                    col_dim,
                    no_shadow,
                    FontWeight::SemiBold,
                );
                let tr_m = self.truncate_text(&meta, l.detail_w - 44.0, 11.0, FontWeight::SemiBold);
                self.font.draw_text_centered(
                    buf,
                    self.width,
                    self.height,
                    &tr_m,
                    insp_cx,
                    PANEL_Y + 246.0,
                    11.0,
                    col_dim,
                    no_shadow,
                    FontWeight::SemiBold,
                );
                UIFont::draw_rounded_rect_stroke(
                    buf,
                    self.width,
                    self.height,
                    insp_cx,
                    PANEL_Y + 306.0,
                    78.0,
                    17.0,
                    17.0,
                    1.3,
                    rim,
                );
                self.font.draw_text_centered(
                    buf,
                    self.width,
                    self.height,
                    "Open  ↵",
                    insp_cx,
                    PANEL_Y + 306.0,
                    12.5,
                    col_ink,
                    no_shadow,
                    FontWeight::SemiBold,
                );
            }
        }

        let foot = if self.filtered.len() > MAX_VISIBLE_ROWS {
            let start = self.scroll_offset + 1;
            let end = (self.scroll_offset + MAX_VISIBLE_ROWS).min(self.filtered.len());
            format!(
                "↑↓ Move  ·  ↵ Open  ·  Ctrl+D Details  ·  Ctrl+E Desc  ·  {}-{} / {}",
                start,
                end,
                self.filtered.len()
            )
        } else {
            "↑↓ Move  ·  ↵ Open  ·  Ctrl+D Details  ·  Ctrl+E Desc  ·  Esc Close".to_string()
        };
        self.font.draw_text_centered(
            buf,
            self.width,
            self.height,
            &foot,
            PANEL_X + l.panel_w * 0.5,
            FOOTER_TEXT_Y,
            10.5,
            col_dim,
            no_shadow,
            FontWeight::SemiBold,
        );
        self.overlay = owned_buf;
    }
}

fn eval_expr_add_sub(s: &str) -> Option<f64> {
    let mut terms = Vec::new();
    let mut ops = Vec::new();
    let mut start = 0usize;
    let bytes = s.as_bytes();
    for i in 0..bytes.len() {
        if (bytes[i] == b'+' || bytes[i] == b'-') && i > start {
            terms.push(eval_expr_mul_div(&s[start..i])?);
            ops.push(bytes[i]);
            start = i + 1;
        }
    }
    terms.push(eval_expr_mul_div(&s[start..])?);
    let mut acc = terms[0];
    for (idx, &op) in ops.iter().enumerate() {
        if op == b'+' {
            acc += terms[idx + 1];
        } else {
            acc -= terms[idx + 1];
        }
    }
    Some(acc)
}

fn eval_expr_mul_div(s: &str) -> Option<f64> {
    let mut factors = Vec::new();
    let mut ops = Vec::new();
    let mut start = 0usize;
    let bytes = s.as_bytes();
    for i in 0..bytes.len() {
        if (bytes[i] == b'*' || bytes[i] == b'/') && i > start {
            factors.push(s[start..i].parse::<f64>().ok()?);
            ops.push(bytes[i]);
            start = i + 1;
        }
    }
    factors.push(s[start..].parse::<f64>().ok()?);
    let mut acc = factors[0];
    for (idx, &op) in ops.iter().enumerate() {
        if op == b'*' {
            acc *= factors[idx + 1];
        } else {
            if factors[idx + 1].abs() < 1e-12 {
                return None;
            }
            acc /= factors[idx + 1];
        }
    }
    Some(acc)
}
