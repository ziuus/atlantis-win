//! Atlantis for Windows — Full Multi-Widget Liquid Glass Desktop Shell.
//! Parity shell with Linux Atlantis: Dynamic Island, 8-Box Control Hub, Tasks, Dock, and 2-Card Launcher.

use glass_core::font::UIFont;
use glass_core::SharedGpu;
use glass_platform::WallpaperManager;
use std::time::{Duration, Instant};
use winit::event::{ElementState, Event, WindowEvent};
use winit::event_loop::{ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};

mod appearance;
mod calculator;
mod clock;
mod dock;
mod glass_icons;
mod island;
mod launcher;
mod osd;
mod packs;
mod power_menu;
mod right_cc;
mod ripple;
mod settings;
mod telemetry;
mod theme;
mod todo;
mod win_os;

use clock::ClockWindow;
use dock::DockWindow;
use island::{IslandAction, IslandWindow};
use launcher::LauncherWindow;
use osd::OsdWindow;
use power_menu::PowerMenuWindow;
use right_cc::{CcAction, RightCcWindow};
use ripple::RippleWindow;
use settings::{SettingsAction, SettingsWindow};
use telemetry::SysStats;
use todo::TodoWindow;

fn parse_color(val: &serde_json::Value) -> Option<[u8; 3]> {
    if let Some(arr) = val.as_array() {
        if arr.len() >= 3 {
            return Some([
                arr[0].as_u64()? as u8,
                arr[1].as_u64()? as u8,
                arr[2].as_u64()? as u8,
            ]);
        }
    }
    if let Some(s) = val.as_str() {
        let s = s.trim_start_matches('#');
        if s.len() == 6 {
            let r = u8::from_str_radix(&s[0..2], 16).ok()?;
            let g = u8::from_str_radix(&s[2..4], 16).ok()?;
            let b = u8::from_str_radix(&s[4..6], 16).ok()?;
            return Some([r, g, b]);
        }
    }
    None
}

fn handle_cli_if_present() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        return None;
    }
    match args[0].as_str() {
        "-v" | "-V" | "--version" | "version" => {
            println!("atlantis-win {}", env!("CARGO_PKG_VERSION"));
            Some(0)
        }
        "-h" | "--help" | "help" => {
            println!(
                "atlantis-win {} — Liquid Glass Windows Desktop Shell\n\n\
                 Most users never need the CLI:\n  \
                   Press F10 or Ctrl+, (or click Settings in Control Center)\n  \
                   to adjust everything visually. Press F2 for Launcher, F9 for Session.\n\n\
                 Optional CLI overrides:\n  \
                   status | --version | theme <auto|dark|light>\n  \
                   style <liquid|frost|solid> | layout <unified|fragmented>\n  \
                   sub-glass <flat|glass> | dock-icons <color|glass>\n  \
                   edges <middle|bottom> | eco <on|off> | hover <on|off>",
                env!("CARGO_PKG_VERSION")
            );
            Some(0)
        }
        "status" => {
            let cfg_path = win_os::data_dir().join("config.json");
            let raw = std::fs::read_to_string(&cfg_path).unwrap_or_else(|_| "{}".into());
            println!(
                "atlantis-win {}\nconfig: {}\n{}",
                env!("CARGO_PKG_VERSION"),
                cfg_path.display(),
                raw
            );
            Some(0)
        }
        "eco" | "power-mode" | "power_save" => {
            let arg = args.get(1).map(|s| s.as_str()).unwrap_or("toggle");
            let cfg_path = win_os::data_dir().join("config.json");
            if let Some(p) = cfg_path.parent() {
                let _ = std::fs::create_dir_all(p);
            }
            let mut root = std::fs::read_to_string(&cfg_path)
                .ok()
                .and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok())
                .unwrap_or_else(|| serde_json::json!({}));
            if let Some(obj) = root.as_object_mut() {
                let cur = obj
                    .get("power_save")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let next = match arg {
                    "on" | "true" | "1" => true,
                    "off" | "false" | "0" => false,
                    _ => !cur,
                };
                obj.insert("power_save".into(), serde_json::json!(next));
                if let Ok(s) = serde_json::to_string_pretty(&root) {
                    let _ = std::fs::write(&cfg_path, s);
                }
                println!("power_save: {}", if next { "ON" } else { "OFF" });
            }
            Some(0)
        }
        "style" | "mode" | "solid" | "transparency" => {
            let arg = args
                .get(1)
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_else(|| "solid".to_string());
            let (mode_num, label) = match arg.as_str() {
                "solid" | "opaque" | "0" | "off" => (0.0f64, "Solid"),
                "frost" | "frosted" | "blur" | "1" => (1.0f64, "Frost"),
                _ => (2.0f64, "Liquid"),
            };
            let cfg_path = win_os::data_dir().join("config.json");
            if let Some(p) = cfg_path.parent() {
                let _ = std::fs::create_dir_all(p);
            }
            let mut root = std::fs::read_to_string(&cfg_path)
                .ok()
                .and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok())
                .unwrap_or_else(|| serde_json::json!({}));
            root["style_mode"] = serde_json::json!(mode_num);
            if let Ok(s) = serde_json::to_string_pretty(&root) {
                let _ = std::fs::write(&cfg_path, s);
            }
            println!("style_mode: {label} ({mode_num})");
            Some(0)
        }
        "theme" => {
            let arg = args
                .get(1)
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_else(|| "auto".to_string());
            let (mode_num, label) = match arg.as_str() {
                "dark" | "1" => (1u64, "Dark"),
                "light" | "2" => (2u64, "Light"),
                _ => (0u64, "Auto"),
            };
            let cfg_path = win_os::data_dir().join("config.json");
            if let Some(p) = cfg_path.parent() {
                let _ = std::fs::create_dir_all(p);
            }
            let mut root = std::fs::read_to_string(&cfg_path)
                .ok()
                .and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok())
                .unwrap_or_else(|| serde_json::json!({}));
            root["theme_mode"] = serde_json::json!(mode_num);
            if let Ok(s) = serde_json::to_string_pretty(&root) {
                let _ = std::fs::write(&cfg_path, s);
            }
            println!("theme_mode: {label} ({mode_num})");
            Some(0)
        }
        "layout" | "panel-layout" | "panel_layout" => {
            let arg = args
                .get(1)
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_else(|| "toggle".to_string());
            let cfg_path = win_os::data_dir().join("config.json");
            if let Some(p) = cfg_path.parent() {
                let _ = std::fs::create_dir_all(p);
            }
            let mut root = std::fs::read_to_string(&cfg_path)
                .ok()
                .and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok())
                .unwrap_or_else(|| serde_json::json!({}));
            let cur = root
                .get("panel_layout")
                .and_then(|v| v.as_str())
                .map(appearance::PanelLayout::from_str)
                .unwrap_or_default();
            let next = match arg.as_str() {
                "unified" | "card" | "single" => appearance::PanelLayout::Unified,
                "fragmented" | "split" | "floating" => appearance::PanelLayout::Fragmented,
                _ => cur.next(),
            };
            root["panel_layout"] = serde_json::json!(next.as_str());
            if let Ok(s) = serde_json::to_string_pretty(&root) {
                let _ = std::fs::write(&cfg_path, s);
            }
            println!("panel_layout: {}", next.as_str());
            Some(0)
        }
        "sub-glass" | "sub_glass" | "subglass" => {
            let arg = args
                .get(1)
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_else(|| "toggle".to_string());
            let cfg_path = win_os::data_dir().join("config.json");
            if let Some(p) = cfg_path.parent() {
                let _ = std::fs::create_dir_all(p);
            }
            let mut root = std::fs::read_to_string(&cfg_path)
                .ok()
                .and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok())
                .unwrap_or_else(|| serde_json::json!({}));
            let cur = root
                .get("sub_glass")
                .and_then(|v| v.as_str())
                .map(appearance::SubGlassMode::from_str)
                .unwrap_or_default();
            let next = match arg.as_str() {
                "flat" | "fill" => appearance::SubGlassMode::Flat,
                "glass" | "liquid" | "nested" => appearance::SubGlassMode::Glass,
                _ => cur.next(),
            };
            root["sub_glass"] = serde_json::json!(next.as_str());
            if let Ok(s) = serde_json::to_string_pretty(&root) {
                let _ = std::fs::write(&cfg_path, s);
            }
            println!("sub_glass: {}", next.as_str());
            Some(0)
        }
        "edges" | "edge-pos" | "edge_position" => {
            let arg = args
                .get(1)
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_else(|| "toggle".to_string());
            let cfg_path = win_os::data_dir().join("config.json");
            if let Some(p) = cfg_path.parent() {
                let _ = std::fs::create_dir_all(p);
            }
            let mut root = std::fs::read_to_string(&cfg_path)
                .ok()
                .and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok())
                .unwrap_or_else(|| serde_json::json!({}));
            let cur = root
                .get("edge_position")
                .and_then(|v| v.as_str())
                .map(appearance::EdgePosition::from_str)
                .unwrap_or_default();
            let next = match arg.as_str() {
                "middle" | "mid" | "center" => appearance::EdgePosition::Middle,
                "bottom" | "bot" | "corner" | "corners" => appearance::EdgePosition::Bottom,
                _ => cur.toggle(),
            };
            root["edge_position"] = serde_json::json!(next.as_str());
            if let Ok(s) = serde_json::to_string_pretty(&root) {
                let _ = std::fs::write(&cfg_path, s);
            }
            println!("edge_position: {}", next.as_str());
            Some(0)
        }
        "dock-icons" | "dock_icons" => {
            let arg = args
                .get(1)
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_else(|| "toggle".to_string());
            let cfg_path = win_os::data_dir().join("config.json");
            if let Some(p) = cfg_path.parent() {
                let _ = std::fs::create_dir_all(p);
            }
            let mut root = std::fs::read_to_string(&cfg_path)
                .ok()
                .and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok())
                .unwrap_or_else(|| serde_json::json!({}));
            if let Some(obj) = root.as_object_mut() {
                let dock_entry = obj.entry("dock").or_insert_with(|| serde_json::json!({}));
                if let Some(dock_obj) = dock_entry.as_object_mut() {
                    let cur = dock_obj
                        .get("icon_style")
                        .and_then(|v| v.as_str())
                        .unwrap_or("color");
                    let next = match arg.as_str() {
                        "color" | "colour" => "color",
                        "glass" | "liquid" | "clear" => "glass",
                        _ => {
                            if cur == "glass" {
                                "color"
                            } else {
                                "glass"
                            }
                        }
                    };
                    dock_obj.insert("icon_style".into(), serde_json::json!(next));
                    if let Ok(s) = serde_json::to_string_pretty(&root) {
                        let _ = std::fs::write(&cfg_path, s);
                    }
                    println!("dock.icon_style: {next}");
                }
            }
            Some(0)
        }
        "hover" | "hover_effects" | "hover-effects" | "water" => {
            let arg = args.get(1).map(|s| s.as_str()).unwrap_or("toggle");
            let cfg_path = win_os::data_dir().join("config.json");
            if let Some(p) = cfg_path.parent() {
                let _ = std::fs::create_dir_all(p);
            }
            let mut root = std::fs::read_to_string(&cfg_path)
                .ok()
                .and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok())
                .unwrap_or_else(|| serde_json::json!({}));
            if let Some(obj) = root.as_object_mut() {
                let cur = obj
                    .get("hover_effects")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                let next = match arg {
                    "on" | "true" | "1" => true,
                    "off" | "false" | "0" => false,
                    _ => !cur,
                };
                obj.insert("hover_effects".into(), serde_json::json!(next));
                if let Ok(s) = serde_json::to_string_pretty(&root) {
                    let _ = std::fs::write(&cfg_path, s);
                }
                println!("hover_effects: {}", if next { "ON" } else { "OFF" });
            }
            Some(0)
        }
        "launcher-descriptions" | "launcher_descriptions" | "descriptions" | "desc" => {
            let arg = args.get(1).map(|s| s.as_str()).unwrap_or("toggle");
            let cfg_path = win_os::data_dir().join("config.json");
            if let Some(p) = cfg_path.parent() {
                let _ = std::fs::create_dir_all(p);
            }
            let mut root = std::fs::read_to_string(&cfg_path)
                .ok()
                .and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok())
                .unwrap_or_else(|| serde_json::json!({}));
            if let Some(obj) = root.as_object_mut() {
                let cur = obj
                    .get("launcher_descriptions")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let next = match arg {
                    "on" | "true" | "1" => true,
                    "off" | "false" | "0" => false,
                    _ => !cur,
                };
                obj.insert("launcher_descriptions".into(), serde_json::json!(next));
                if let Ok(s) = serde_json::to_string_pretty(&root) {
                    let _ = std::fs::write(&cfg_path, s);
                }
                println!("launcher_descriptions: {}", if next { "ON" } else { "OFF" });
            }
            Some(0)
        }
        "launcher-details" | "launcher_details" | "details" => {
            let arg = args.get(1).map(|s| s.as_str()).unwrap_or("toggle");
            let cfg_path = win_os::data_dir().join("config.json");
            if let Some(p) = cfg_path.parent() {
                let _ = std::fs::create_dir_all(p);
            }
            let mut root = std::fs::read_to_string(&cfg_path)
                .ok()
                .and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok())
                .unwrap_or_else(|| serde_json::json!({}));
            if let Some(obj) = root.as_object_mut() {
                let cur = obj
                    .get("launcher_details")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                let next = match arg {
                    "on" | "true" | "1" => true,
                    "off" | "false" | "0" => false,
                    _ => !cur,
                };
                obj.insert("launcher_details".into(), serde_json::json!(next));
                if let Ok(s) = serde_json::to_string_pretty(&root) {
                    let _ = std::fs::write(&cfg_path, s);
                }
                println!("launcher_details: {}", if next { "ON" } else { "OFF" });
            }
            Some(0)
        }
        "pack" | "packs" => {
            let sub = args.get(1).map(|s| s.as_str()).unwrap_or("list");
            match sub {
                "list" | "ls" => {
                    let found = packs::list_available_packs();
                    if found.is_empty() {
                        println!("No packs found");
                    } else {
                        for (p, dir) in found {
                            println!(
                                "{:<18} {:<18} [{}]  {}",
                                p.id,
                                p.name,
                                dir.display(),
                                p.tagline
                            );
                        }
                    }
                    Some(0)
                }
                "apply" => {
                    let Some(target) = args.get(2) else {
                        eprintln!("usage: atlantis-win pack apply <id-or-path>");
                        return Some(2);
                    };
                    match packs::resolve_pack(target) {
                        Ok((pack, _wp_opt)) => {
                            let cfg_path = win_os::data_dir().join("config.json");
                            if let Some(p) = cfg_path.parent() {
                                let _ = std::fs::create_dir_all(p);
                            }
                            let mut root = std::fs::read_to_string(&cfg_path)
                                .ok()
                                .and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok())
                                .unwrap_or_else(|| serde_json::json!({}));
                            if let Some(obj) = root.as_object_mut() {
                                for (k, v) in &pack.settings {
                                    obj.insert(k.clone(), v.clone());
                                }
                                if let Ok(s) = serde_json::to_string_pretty(&root) {
                                    let _ = std::fs::write(&cfg_path, s);
                                }
                            }
                            println!("applied pack '{}' ({})", pack.name, pack.id);
                            Some(0)
                        }
                        Err(e) => {
                            eprintln!("pack apply failed: {e}");
                            Some(1)
                        }
                    }
                }
                "export" => {
                    let Some(id) = args.get(2) else {
                        eprintln!("usage: atlantis-win pack export <id> [name] [tagline]");
                        return Some(2);
                    };
                    let name = args.get(3).map(|s| s.as_str()).unwrap_or(id.as_str());
                    let tagline = args
                        .get(4)
                        .map(|s| s.as_str())
                        .unwrap_or("Custom Atlantis Living Desktop Pack");
                    match packs::export_current_pack(id, name, tagline) {
                        Ok(path) => {
                            println!("exported pack manifest: {}", path.display());
                            Some(0)
                        }
                        Err(e) => {
                            eprintln!("pack export failed: {e}");
                            Some(1)
                        }
                    }
                }
                _ => {
                    eprintln!("usage: atlantis-win pack <list | apply <id-or-path> | export <id> [name] [tagline]>");
                    Some(2)
                }
            }
        }
        _ => None,
    }
}

fn main() {
    if let Some(code) = handle_cli_if_present() {
        std::process::exit(code);
    }
    UIFont::set_global_scale(1.08);
    let event_loop = EventLoop::new().expect("create winit event loop");
    let gpu = pollster::block_on(SharedGpu::new()).expect("init SharedGpu");

    let (screen_w, screen_h) = event_loop
        .primary_monitor()
        .or_else(|| event_loop.available_monitors().next())
        .map(|m| {
            let s = m.size();
            (s.width.max(1280), s.height.max(720))
        })
        .unwrap_or((1920, 1080));

    let mut wallpaper_mgr = WallpaperManager::new();
    let _ = wallpaper_mgr.check_update();
    let wp_buf = wallpaper_mgr.cached_buffer().map(|v| v.to_vec());
    let is_light = wp_buf
        .as_deref()
        .map(|b| WallpaperManager::is_buffer_light_hysteresis(b, false))
        .unwrap_or(false);
    wallpaper_mgr.release_full_buffer();

    let mut stats = SysStats::new();
    let mut island = IslandWindow::new(&event_loop, &gpu, screen_w, wp_buf.as_deref(), is_light);
    let mut clock = ClockWindow::new(&event_loop, &gpu, wp_buf.as_deref(), is_light);
    let mut todo = TodoWindow::new(
        &event_loop,
        &gpu,
        screen_w,
        screen_h,
        wp_buf.as_deref(),
        is_light,
    );
    let mut right_cc = RightCcWindow::new(&event_loop, &gpu, screen_w, wp_buf.as_deref(), is_light);
    let mut dock = DockWindow::new(
        &event_loop,
        &gpu,
        screen_w,
        screen_h,
        wp_buf.as_deref(),
        is_light,
    );
    let mut launcher = LauncherWindow::new(
        &event_loop,
        &gpu,
        screen_w,
        screen_h,
        wp_buf.as_deref(),
        is_light,
    );
    let mut osd = OsdWindow::new(
        &event_loop,
        &gpu,
        screen_w,
        screen_h,
        wp_buf.as_deref(),
        is_light,
    );
    let mut power_menu = PowerMenuWindow::new(
        &event_loop,
        &gpu,
        screen_w,
        screen_h,
        wp_buf.as_deref(),
        is_light,
    );
    let mut settings = SettingsWindow::new(
        &event_loop,
        &gpu,
        screen_w,
        screen_h,
        wp_buf.as_deref(),
        is_light,
    );
    let mut ripple = RippleWindow::new(&event_loop, &gpu, screen_w, screen_h);
    let mut startup_accent = theme::DEFAULT_ACCENT;
    if let Some(wp) = wp_buf.as_deref() {
        let auto_accent = theme::extract_wallpaper_accent(wp, screen_w, screen_h);
        startup_accent = auto_accent;
        island.accent_color = auto_accent;
        clock.accent_color = auto_accent;
        todo.accent_color = auto_accent;
        dock.accent_color = auto_accent;
        launcher.accent_color = auto_accent;
        right_cc.accent_color = auto_accent;
    }

    let cfg_path = win_os::data_dir().join("config.json");
    if let Ok(content) = std::fs::read_to_string(&cfg_path) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&content) {
            if let Some(tm) = val.get("theme_mode").and_then(|v| v.as_u64()) {
                let t = tm as u32;
                island.theme_mode = t;
                clock.theme_mode = t;
                todo.theme_mode = t;
                dock.theme_mode = t;
                launcher.theme_mode = t;
                osd.theme_mode = t;
                power_menu.theme_mode = t;
                settings.theme_mode = t;
                right_cc.theme_mode = t;
            }
            if let Some(sm) = val.get("style_mode").and_then(|v| v.as_f64()) {
                let s = sm as f32;
                island.style_mode = s;
                clock.style_mode = s;
                todo.style_mode = s;
                dock.style_mode = s;
                launcher.style_mode = s;
                osd.style_mode = s;
                power_menu.style_mode = s;
                settings.style_mode = s;
                right_cc.style_mode = s;
            }
            if let Some(pl_s) = val.get("panel_layout").and_then(|v| v.as_str()) {
                let pl = appearance::PanelLayout::from_str(pl_s);
                island.panel_layout = pl;
                todo.panel_layout = pl;
                power_menu.panel_layout = pl;
                settings.panel_layout = pl;
                right_cc.panel_layout = pl;
            }
            if let Some(sg_s) = val.get("sub_glass").and_then(|v| v.as_str()) {
                let sg = appearance::SubGlassMode::from_str(sg_s);
                island.sub_glass = sg;
                todo.sub_glass = sg;
                power_menu.sub_glass = sg;
                settings.sub_glass = sg;
                right_cc.sub_glass = sg;
            }
            if let Some(ep_s) = val.get("edge_position").and_then(|v| v.as_str()) {
                todo.set_edge_position(appearance::EdgePosition::from_str(ep_s));
            }
            if let Some(ct) = val.get("color_theme").and_then(|v| v.as_str()) {
                let (bw, ac) = match ct.to_lowercase().as_str() {
                    "bw" | "black_white" | "monochrome" | "default" => (true, [0, 0, 0]),
                    "slate" | "glass" => (false, [18, 108, 224]),
                    "ocean" | "blue" => (false, [30, 144, 255]),
                    "purple" | "violet" => (false, [140, 108, 255]),
                    "emerald" | "green" => (false, [34, 197, 94]),
                    "crimson" | "red" => (false, [239, 68, 68]),
                    "amber" | "gold" => (false, [245, 158, 11]),
                    "wallpaper" | "auto" | "dynamic" => (false, startup_accent),
                    _ => (true, [0, 0, 0]),
                };
                island.pure_bw = bw;
                clock.pure_bw = bw;
                todo.pure_bw = bw;
                dock.pure_bw = bw;
                launcher.pure_bw = bw;
                island.accent_color = ac;
                clock.accent_color = ac;
                todo.accent_color = ac;
                dock.accent_color = ac;
                launcher.accent_color = ac;
            }
            if let Some(ac) = val.get("accent_color").and_then(parse_color) {
                island.accent_color = ac;
                clock.accent_color = ac;
                todo.accent_color = ac;
                dock.accent_color = ac;
                launcher.accent_color = ac;
            }
            if let Some(bw) = val.get("pure_bw").and_then(|v| v.as_bool()) {
                island.pure_bw = bw;
                clock.pure_bw = bw;
                todo.pure_bw = bw;
                dock.pure_bw = bw;
                launcher.pure_bw = bw;
            }
            let he = val
                .get("hover_effects")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            island.hover_effects = he;
            clock.hover_effects = he;
            todo.hover_effects = he;
            dock.hover_effects = he;
            launcher.hover_effects = he;
            if let Some(st) = val
                .get("dock")
                .and_then(|d| d.get("icon_style"))
                .and_then(|v| v.as_str())
            {
                dock.icon_style = glass_icons::DockIconStyle::from_str(st);
            }
            let ld = val
                .get("launcher_details")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            launcher.set_details(ld, false);
            let ldesc = val
                .get("launcher_descriptions")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            launcher.set_descriptions(ldesc, false);
        }
    }

    let mut global_mods = winit::keyboard::ModifiersState::empty();
    let mut last_frame = Instant::now();
    let mut last_overlap_check = Instant::now() - Duration::from_secs(10);

    let _ = event_loop.run(move |event, elwt| match event {
        Event::WindowEvent { window_id, event } => {
            if let WindowEvent::CloseRequested = event {
                elwt.exit();
                return;
            }
            if let WindowEvent::ModifiersChanged(m) = &event {
                global_mods = m.state();
            }
            if let WindowEvent::KeyboardInput { event: ref ke, .. } = event {
                if ke.state == ElementState::Pressed {
                    if ke.logical_key == Key::Named(NamedKey::F2) {
                        launcher.toggle();
                        return;
                    }
                    if ke.logical_key == Key::Named(NamedKey::F9)
                        || (global_mods.control_key()
                            && global_mods.alt_key()
                            && matches!(ke.logical_key, Key::Character(ref c) if c.eq_ignore_ascii_case("p")))
                    {
                        power_menu.toggle();
                        return;
                    }
                    if ke.logical_key == Key::Named(NamedKey::F10)
                        || (global_mods.control_key()
                            && matches!(ke.logical_key, Key::Character(ref c) if c.as_str() == ","))
                    {
                        settings.theme_mode = island.theme_mode;
                        settings.style_mode = island.style_mode;
                        settings.panel_layout = island.panel_layout;
                        settings.sub_glass = island.sub_glass;
                        settings.dock_icon_style = dock.icon_style;
                        settings.power_save = island.power_save;
                        settings.hover_effects = island.hover_effects;
                        settings.app_backdrop_solid = island.app_backdrop_solid;
                        settings.accent_color = island.accent_color;
                        settings.toggle();
                        return;
                    }
                    if ke.logical_key == Key::Named(NamedKey::AudioVolumeUp) {
                        win_os::adjust_volume(5);
                        osd.show(osd::OsdKind::Volume, (osd.value + 5).min(100));
                        return;
                    }
                    if ke.logical_key == Key::Named(NamedKey::AudioVolumeDown) {
                        win_os::adjust_volume(-5);
                        osd.show(osd::OsdKind::Volume, osd.value.saturating_sub(5));
                        return;
                    }
                    if ke.logical_key == Key::Named(NamedKey::AudioVolumeMute) {
                        osd.show(osd::OsdKind::Mute, 0);
                        return;
                    }
                    if global_mods.control_key()
                        && (global_mods.shift_key() || global_mods.alt_key())
                        && matches!(ke.logical_key, Key::Character(ref c) if c.eq_ignore_ascii_case("w"))
                    {
                        ripple.trigger(None, wp_buf.as_deref());
                        return;
                    }
                }
            }
            if window_id == launcher.window.id() {
                launcher.handle_event(&event);
            } else if window_id == right_cc.window.id() {
                right_cc.handle_event(&event, &mut stats);
                let act = right_cc.take_action();
                if act != CcAction::None {
                    let mut root = std::fs::read_to_string(&cfg_path)
                        .ok()
                        .and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok())
                        .unwrap_or_else(|| serde_json::json!({}));
                    let mut save = false;
                    match act {
                        CcAction::ToggleEco => {
                            let ps = !island.power_save;
                            island.power_save = ps;
                            clock.power_save = ps;
                            todo.power_save = ps;
                            dock.power_save = ps;
                            launcher.power_save = ps;
                            osd.power_save = ps;
                            power_menu.power_save = ps;
                            settings.power_save = ps;
                            right_cc.power_save = ps;
                            root["power_save"] = serde_json::json!(ps);
                            save = true;
                            right_cc.needs_redraw = true;
                            island.needs_redraw = true;
                        }
                        CcAction::CycleStyle => {
                            let s = if right_cc.style_mode >= 1.5 {
                                1.0
                            } else if right_cc.style_mode >= 0.5 {
                                0.0
                            } else {
                                2.0
                            };
                            island.style_mode = s;
                            clock.style_mode = s;
                            todo.style_mode = s;
                            dock.style_mode = s;
                            launcher.style_mode = s;
                            osd.style_mode = s;
                            power_menu.style_mode = s;
                            settings.style_mode = s;
                            right_cc.style_mode = s;
                            root["style_mode"] = serde_json::json!(s);
                            save = true;
                            right_cc.needs_redraw = true;
                            island.needs_redraw = true;
                            clock.needs_redraw = true;
                            todo.needs_redraw = true;
                            dock.needs_redraw = true;
                        }
                        CcAction::CycleTheme => {
                            let t = (right_cc.theme_mode + 1) % 3;
                            island.theme_mode = t;
                            clock.theme_mode = t;
                            todo.theme_mode = t;
                            dock.theme_mode = t;
                            launcher.theme_mode = t;
                            osd.theme_mode = t;
                            power_menu.theme_mode = t;
                            settings.theme_mode = t;
                            right_cc.theme_mode = t;
                            root["theme_mode"] = serde_json::json!(t);
                            save = true;
                            right_cc.needs_redraw = true;
                            island.needs_redraw = true;
                            clock.needs_redraw = true;
                            todo.needs_redraw = true;
                            dock.needs_redraw = true;
                        }
                        CcAction::OpenSession => power_menu.toggle(),
                        CcAction::OpenSettings => {
                            settings.theme_mode = island.theme_mode;
                            settings.style_mode = island.style_mode;
                            settings.panel_layout = island.panel_layout;
                            settings.sub_glass = island.sub_glass;
                            settings.dock_icon_style = dock.icon_style;
                            settings.power_save = island.power_save;
                            settings.hover_effects = island.hover_effects;
                            settings.app_backdrop_solid = island.app_backdrop_solid;
                            settings.accent_color = island.accent_color;
                            settings.toggle();
                        }
                        CcAction::OsdVol(v) => osd.show(osd::OsdKind::Volume, v),
                        CcAction::OsdBright(b) => osd.show(osd::OsdKind::Brightness, b),
                        CcAction::None => {}
                    }
                    if save {
                        if let Ok(s) = serde_json::to_string_pretty(&root) {
                            let _ = std::fs::write(&cfg_path, s);
                        }
                    }
                }
            } else if window_id == power_menu.window.id() {
                power_menu.handle_event(&event);
            } else if window_id == settings.window.id() {
                settings.handle_event(&event);
                let act = settings.take_action();
                if act != SettingsAction::None {
                    let mut root = std::fs::read_to_string(&cfg_path)
                        .ok()
                        .and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok())
                        .unwrap_or_else(|| serde_json::json!({}));
                    match act {
                        SettingsAction::SetTheme(t) => {
                            island.theme_mode = t;
                            clock.theme_mode = t;
                            todo.theme_mode = t;
                            dock.theme_mode = t;
                            launcher.theme_mode = t;
                            osd.theme_mode = t;
                            power_menu.theme_mode = t;
                            settings.theme_mode = t;
                            right_cc.theme_mode = t;
                            root["theme_mode"] = serde_json::json!(t);
                        }
                        SettingsAction::SetStyle(sm) => {
                            let s = sm as f32;
                            island.style_mode = s;
                            clock.style_mode = s;
                            todo.style_mode = s;
                            dock.style_mode = s;
                            launcher.style_mode = s;
                            osd.style_mode = s;
                            power_menu.style_mode = s;
                            settings.style_mode = s;
                            right_cc.style_mode = s;
                            root["style_mode"] = serde_json::json!(s);
                        }
                        SettingsAction::SetPanelLayout(pl) => {
                            island.panel_layout = pl;
                            todo.panel_layout = pl;
                            power_menu.panel_layout = pl;
                            settings.panel_layout = pl;
                            right_cc.panel_layout = pl;
                            root["panel_layout"] = serde_json::json!(pl.as_str());
                        }
                        SettingsAction::SetSubGlass(sg) => {
                            island.sub_glass = sg;
                            todo.sub_glass = sg;
                            power_menu.sub_glass = sg;
                            settings.sub_glass = sg;
                            right_cc.sub_glass = sg;
                            root["sub_glass"] = serde_json::json!(sg.as_str());
                        }
                        SettingsAction::SetDockIcons(st) => {
                            dock.icon_style = st;
                            settings.dock_icon_style = st;
                            let entry = root
                                .as_object_mut()
                                .map(|o| o.entry("dock").or_insert_with(|| serde_json::json!({})));
                            if let Some(d) = entry.and_then(|v| v.as_object_mut()) {
                                d.insert("icon_style".into(), serde_json::json!(st.as_str()));
                            }
                        }
                        SettingsAction::ToggleEco => {
                            let ps = !island.power_save;
                            island.power_save = ps;
                            clock.power_save = ps;
                            todo.power_save = ps;
                            dock.power_save = ps;
                            launcher.power_save = ps;
                            osd.power_save = ps;
                            power_menu.power_save = ps;
                            settings.power_save = ps;
                            root["power_save"] = serde_json::json!(ps);
                        }
                        SettingsAction::ToggleHover => {
                            let he = !island.hover_effects;
                            island.hover_effects = he;
                            clock.hover_effects = he;
                            todo.hover_effects = he;
                            dock.hover_effects = he;
                            launcher.hover_effects = he;
                            power_menu.hover_effects = he;
                            settings.hover_effects = he;
                            root["hover_effects"] = serde_json::json!(he);
                        }
                        SettingsAction::ToggleAppBg => {
                            let ab = !island.app_backdrop_solid;
                            island.app_backdrop_solid = ab;
                            clock.app_backdrop_solid = ab;
                            todo.app_backdrop_solid = ab;
                            dock.app_backdrop_solid = ab;
                            launcher.app_backdrop_solid = ab;
                            settings.app_backdrop_solid = ab;
                            root["app_backdrop_solid"] = serde_json::json!(ab);
                        }
                        SettingsAction::OpenSession => power_menu.toggle(),
                        SettingsAction::None => {}
                    }
                    if let Ok(s) = serde_json::to_string_pretty(&root) {
                        let _ = std::fs::write(&cfg_path, s);
                    }
                    island.needs_redraw = true;
                    clock.needs_redraw = true;
                    todo.needs_redraw = true;
                    dock.needs_redraw = true;
                    power_menu.needs_redraw = true;
                    settings.needs_redraw = true;
                    right_cc.needs_redraw = true;
                }
            } else if window_id == island.window.id() {
                match island.handle_event(&event, &mut stats) {
                    IslandAction::ToggleEco(ps) => {
                        clock.power_save = ps;
                        todo.power_save = ps;
                        dock.power_save = ps;
                        launcher.power_save = ps;
                        island.renderer.set_power_save(ps);
                        clock.renderer.set_power_save(ps);
                        todo.renderer.set_power_save(ps);
                        dock.renderer.set_power_save(ps);
                        launcher.renderer.set_power_save(ps);
                        island.needs_redraw = true;
                        clock.needs_redraw = true;
                        todo.needs_redraw = true;
                        dock.needs_redraw = true;
                    }
                    IslandAction::ToggleHoverEffects(he) => {
                        clock.hover_effects = he;
                        todo.hover_effects = he;
                        dock.hover_effects = he;
                        launcher.hover_effects = he;
                        let mut root = std::fs::read_to_string(&cfg_path)
                            .ok()
                            .and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok())
                            .unwrap_or_else(|| serde_json::json!({}));
                        root["hover_effects"] = serde_json::json!(he);
                        if let Ok(s) = serde_json::to_string_pretty(&root) {
                            let _ = std::fs::write(&cfg_path, s);
                        }
                        island.needs_redraw = true;
                        clock.needs_redraw = true;
                        todo.needs_redraw = true;
                        dock.needs_redraw = true;
                        if launcher.is_open {
                            launcher.needs_redraw = true;
                        }
                    }
                    IslandAction::ToggleAppBg(ab) => {
                        clock.app_backdrop_solid = ab;
                        todo.app_backdrop_solid = ab;
                        dock.app_backdrop_solid = ab;
                        launcher.app_backdrop_solid = ab;
                        clock.needs_redraw = true;
                        todo.needs_redraw = true;
                        dock.needs_redraw = true;
                    }
                    IslandAction::CycleTheme(tm) => {
                        clock.theme_mode = tm;
                        todo.theme_mode = tm;
                        dock.theme_mode = tm;
                        launcher.theme_mode = tm;
                        clock.needs_redraw = true;
                        todo.needs_redraw = true;
                        dock.needs_redraw = true;
                    }
                    IslandAction::ToggleLauncher => launcher.toggle(),
                    IslandAction::TriggerRipple => ripple.trigger(None, wp_buf.as_deref()),
                    IslandAction::None => {}
                }
            } else if window_id == clock.window.id() {
                clock.handle_event(&event, &mut stats);
                if clock.pending_ripple {
                    clock.pending_ripple = false;
                    ripple.trigger(None, wp_buf.as_deref());
                }
                if clock.power_changed {
                    clock.power_changed = false;
                    let ps = clock.power_save;
                    island.power_save = ps;
                    todo.power_save = ps;
                    dock.power_save = ps;
                    launcher.power_save = ps;
                    island.renderer.set_power_save(ps);
                    clock.renderer.set_power_save(ps);
                    todo.renderer.set_power_save(ps);
                    dock.renderer.set_power_save(ps);
                    launcher.renderer.set_power_save(ps);
                    island.needs_redraw = true;
                    clock.needs_redraw = true;
                    todo.needs_redraw = true;
                    dock.needs_redraw = true;
                }
            } else if window_id == todo.window.id() {
                todo.handle_event(&event);
            } else if window_id == dock.window.id() {
                if let Some("launcher") = dock.handle_event(&event) {
                    launcher.toggle();
                }
            }
        }
        Event::AboutToWait => {
            let now = Instant::now();
            let dt = (now - last_frame).as_secs_f32().clamp(0.001, 0.05);
            last_frame = now;

            stats.poll(island.power_save);
            todo.reload_if_changed();

            if last_overlap_check.elapsed() >= Duration::from_secs(2) {
                last_overlap_check = now;
                let ov_i = win_os::is_foreground_overlapping(
                    island.pos_x,
                    island.pos_y,
                    island.width as i32,
                    island.height as i32,
                );
                if ov_i != island.is_window_overlapping {
                    island.is_window_overlapping = ov_i;
                    island.needs_redraw = true;
                }
                let ov_c = win_os::is_foreground_overlapping(
                    clock.pos_x,
                    clock.pos_y,
                    clock.width as i32,
                    clock.height as i32,
                );
                if ov_c != clock.is_window_overlapping {
                    clock.is_window_overlapping = ov_c;
                    clock.needs_redraw = true;
                }
            }

            let a_i = island.update_physics(dt);
            let a_c = clock.update_physics(dt);
            let a_t = todo.update_physics(dt);
            let a_l = launcher.update_physics(dt);
            let a_o = osd.update_physics(dt);
            let a_p = power_menu.update_physics(dt);
            let a_s = settings.update_physics(dt);
            let a_cc = right_cc.update_physics(dt);
            let a_r = ripple.update_physics();

            if a_i || island.needs_redraw {
                island.draw(&stats);
                island.needs_redraw = false;
            }
            if a_c || clock.needs_redraw {
                clock.draw(&stats);
                clock.needs_redraw = false;
            }
            if a_t || todo.needs_redraw {
                todo.draw();
                todo.needs_redraw = false;
            }
            if dock.needs_redraw {
                dock.draw();
                dock.needs_redraw = false;
            }
            if a_l || launcher.needs_redraw {
                launcher.draw();
                launcher.needs_redraw = false;
            }
            if a_o || osd.needs_redraw {
                osd.draw();
                osd.needs_redraw = false;
            }
            if a_p || power_menu.needs_redraw {
                power_menu.draw();
                power_menu.needs_redraw = false;
            }
            if a_s || settings.needs_redraw {
                settings.draw();
                settings.needs_redraw = false;
            }
            if a_cc || right_cc.needs_redraw {
                right_cc.draw(&stats);
                right_cc.needs_redraw = false;
            }
            if a_r || ripple.needs_redraw {
                ripple.draw();
            }

            let animating = a_i || a_c || a_t || a_l || a_r;
            if animating {
                elwt.set_control_flow(ControlFlow::WaitUntil(now + Duration::from_millis(16)));
            } else {
                let idle_ms = if island.power_save { 3000 } else { 1000 };
                elwt.set_control_flow(ControlFlow::WaitUntil(now + Duration::from_millis(idle_ms)));
            }
        }
        _ => {}
    });
}
