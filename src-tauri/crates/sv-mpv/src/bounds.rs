use crate::types::{CssBounds, PhysicalBounds};

fn sanitize_factor(value: f64) -> f64 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        1.0
    }
}

/// Converts CSS viewport bounds (`getBoundingClientRect()`) into Win32 physical pixels
/// by scaling all four edges once (`zoom_factor * display_scale_factor`) and rounding once,
/// preventing 1px seams at 125% / 150% / 200% Windows DPI scaling.
pub fn bounds_to_physical(
    css_bounds: CssBounds,
    zoom_factor: f64,
    display_scale_factor: f64,
) -> PhysicalBounds {
    let scale = sanitize_factor(zoom_factor) * sanitize_factor(display_scale_factor);
    let x = if css_bounds.x.is_finite() { css_bounds.x } else { 0.0 };
    let y = if css_bounds.y.is_finite() { css_bounds.y } else { 0.0 };
    let w = if css_bounds.width.is_finite() && css_bounds.width > 0.0 {
        css_bounds.width
    } else {
        0.0
    };
    let h = if css_bounds.height.is_finite() && css_bounds.height > 0.0 {
        css_bounds.height
    } else {
        0.0
    };

    let left = (x * scale).round() as i32;
    let top = (y * scale).round() as i32;
    let right = ((x + w) * scale).round() as i32;
    let bottom = ((y + h) * scale).round() as i32;

    PhysicalBounds {
        x: left,
        y: top,
        width: (right - left).max(1),
        height: (bottom - top).max(1),
    }
}
