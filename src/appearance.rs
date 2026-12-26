//! Shared appearance modes for `atlantis-win` (`PanelLayout` & `SubGlassMode`).

use glass_core::geometry::Shape;
use glass_core::{GlassSurface, Material};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PanelLayout {
    #[default]
    Unified,
    Fragmented,
}

impl PanelLayout {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unified => "unified",
            Self::Fragmented => "fragmented",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "fragmented" | "split" | "floating" | "tiles" => Self::Fragmented,
            _ => Self::Unified,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Unified => Self::Fragmented,
            Self::Fragmented => Self::Unified,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SubGlassMode {
    #[default]
    Flat,
    Glass,
}

impl SubGlassMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Flat => "flat",
            Self::Glass => "glass",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "glass" | "liquid" | "nested" | "layered" => Self::Glass,
            _ => Self::Flat,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Flat => Self::Glass,
            Self::Glass => Self::Flat,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum EdgePosition {
    #[default]
    Middle,
    Bottom,
}

impl EdgePosition {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Middle => "middle",
            Self::Bottom => "bottom",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "bottom" | "bot" | "corner" | "corners" => Self::Bottom,
            _ => Self::Middle,
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::Middle => Self::Bottom,
            Self::Bottom => Self::Middle,
        }
    }
}

#[derive(Clone, Copy)]
pub struct GlassParams {
    pub surf_w: f32,
    pub surf_h: f32,
    pub blur_radius: f32,
    pub style_mode: f32,
    pub is_light: f32,
    pub alpha: f32,
    pub pointer: (f32, f32),
}

#[allow(clippy::too_many_arguments)]
pub fn tile_surface(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    p: GlassParams,
    fragmented: bool,
    highlighted: bool,
) -> GlassSurface {
    let r = radius.min(w * 0.5).min(h * 0.5).max(1.0);
    let boost = if highlighted { 0.28 } else { 0.0 };
    let (bevel, refr, disp, spec, rim) = if fragmented {
        (
            9.0,
            11.0 + boost * 8.0,
            0.09 + boost * 0.05,
            1.18 + boost,
            1.08 + boost,
        )
    } else {
        (
            6.0,
            7.5 + boost * 6.0,
            0.06 + boost * 0.04,
            1.30 + boost,
            1.18 + boost,
        )
    };
    GlassSurface::new()
        .material(Material::LiquidGlass)
        .shape(Shape::RoundedRectangle { radius: r })
        .bounds(x / p.surf_w, y / p.surf_h, w / p.surf_w, h / p.surf_h)
        .curvature((r * 0.68).clamp(5.0, 16.0))
        .bevel(bevel)
        .refraction(refr)
        .dispersion(disp)
        .blur(p.blur_radius)
        .tint(0.0, 0.0, p.alpha, p.is_light)
        .roughness(-1.0)
        .specular(spec)
        .fresnel(0.64 + boost * 0.3)
        .rim_boost(rim)
        .style_mode(p.style_mode)
        .element_type(27.0)
        .deformation(0.0)
        .pointer_pos(p.pointer.0, p.pointer.1)
}
