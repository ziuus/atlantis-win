# 🔱 Atlantis for Windows (`atlantis-win`)

[![Windows CI](https://img.shields.io/github/actions/workflow/status/ziuus/atlantis-win/ci-release.yml?style=flat-square&label=Windows%20CI)](https://github.com/ziuus/atlantis-win/actions)
[![Engine](https://img.shields.io/badge/Engine-Liquid--Glass-blue?style=flat-square)](https://github.com/ziuus/liquid-glass)
[![License](https://img.shields.io/badge/License-MIT-black?style=flat-square)](LICENSE)

Physical optical **Liquid Glass** desktop shell for **Windows 10 / 11**, powered by [`liquid-glass`](https://github.com/ziuus/liquid-glass) (`glass-core` + `glass-platform`) and `winit` (DX12 / Vulkan via WGPU).

## Features (10-Widget Shell)
- **Top-Center Dynamic Island**: Notifications, Control Center (`Eco` Power Save, `App BG: Solid`, `Theme`, Volume), System Overview.
- **Standalone Control Center**: Top-right compact pill expanding into Wi-Fi/BT toggles, Mute/DND/Eco/Style row, Sound & Display sliders, Appearance switcher, Power button, and Shot/Settings/Files footer.
- **Top-Left Control Hub**: 4 pinned modular boxes + smooth **`More (4)`** expansion + **`Customize`** reorder/visibility (`Audio`, `Display`, `Connectivity`, `System Tools`).
- **Right-Edge Tasks**: Compact pill + interactive task checklist (`%LOCALAPPDATA%\atlantis\todos.json`).
- **Bottom Dock**: Glass dock with crisp `Lanczos3`-mipmapped **`Color`** (default) and pure monochrome Clear **`Glass`** squircle icons (right-click dock to toggle live, or `atlantis-win dock-icons <color|glass|toggle>`).
- **2-Card Spatial Launcher**: Start Menu `.lnk` search, live inspector, math evaluator, and `>` system actions (`F2` or Dock button).
- **Settings Studio**: In-shell live appearance panel (`F10` or `Ctrl+,`) controlling Theme, Glass Style, Panel Layout, Sub-Controls, Behavior toggles, and Dock Icons.
- **Floating OSD HUD**: Volume / Mute / Brightness Liquid Glass pill with smooth spring fade (`AudioVolumeUp` / `AudioVolumeDown` / `AudioVolumeMute` + Control Center sliders).
- **Session Menu**: Centered 5-action Lock / Sleep / Sign Out / Reboot / Power Off panel with two-step confirmation (`F9` or `Ctrl+Alt+P`).
- **Appearance Modes & Theme CLI**: Configurable `panel_layout` (`unified` | `fragmented`), `sub_glass` (`flat` | `glass`), `style <liquid|frost|solid>`, `theme <auto|dark|light>`, and `eco <on|off|toggle>`.

## Ecosystem

| OS | Repository |
|---|---|
| **Linux / Wayland** | [`ziuus/atlantis`](https://github.com/ziuus/atlantis) |
| **Windows 10 / 11** | [`ziuus/atlantis-win`](https://github.com/ziuus/atlantis-win) |
| **Core Engine** | [`ziuus/liquid-glass`](https://github.com/ziuus/liquid-glass) |

## Quick Start (Windows)

```powershell
cargo build --release
cargo run --release
```

CLI configuration commands report a nonzero exit if the existing JSON is malformed or a save fails, rather than overwrite unreadable settings or report success. Check and back up `%LOCALAPPDATA%\atlantis\config.json` before manually repairing it. The CLI uses temporary-file replacement; graphical settings persistence is not covered by this check.
