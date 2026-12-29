use serde::{Deserialize, Serialize};

use super::geometry::Rect;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum FitMode {
    /// Cover the target, cropping whatever overflows.
    #[default]
    Fill,
    /// Show the whole source, letterboxed.
    Fit,
    /// Ignore the aspect ratio.
    Stretch,
    /// Original pixel size, centred.
    Center,
}

impl FitMode {
    pub fn as_str(self) -> &'static str {
        match self {
            FitMode::Fill => "fill",
            FitMode::Fit => "fit",
            FitMode::Stretch => "stretch",
            FitMode::Center => "center",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "fill" => FitMode::Fill,
            "fit" => FitMode::Fit,
            "stretch" => FitMode::Stretch,
            "center" => FitMode::Center,
            _ => return None,
        })
    }
    /// CSS `object-fit` equivalent used by the video player.
    pub fn object_fit(self) -> &'static str {
        match self {
            FitMode::Fill => "cover",
            FitMode::Fit => "contain",
            FitMode::Stretch => "fill",
            FitMode::Center => "none",
        }
    }
}

/// Where a scaled source lands on a canvas. May extend beyond the canvas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Places a source of `src` pixels on a canvas of `canvas` pixels.
pub fn place(src: (u32, u32), canvas: (u32, u32), fit: FitMode) -> Placement {
    let (sw, sh) = (src.0.max(1) as f64, src.1.max(1) as f64);
    let (cw, ch) = (canvas.0 as f64, canvas.1 as f64);
    let (width, height) = match fit {
        FitMode::Fill => {
            let s = (cw / sw).max(ch / sh);
            (sw * s, sh * s)
        }
        FitMode::Fit => {
            let s = (cw / sw).min(ch / sh);
            (sw * s, sh * s)
        }
        FitMode::Stretch => (cw, ch),
        FitMode::Center => (sw, sh),
    };
    Placement { x: (cw - width) / 2.0, y: (ch - height) / 2.0, width, height }
}

/// Shifts a placement on the virtual desktop into one monitor's own coordinates.
/// This is what keeps a spanned image continuous across displays.
pub fn slice(p: Placement, monitor: &Rect, virtual_desktop: &Rect) -> Placement {
    let local = monitor.relative_to(virtual_desktop);
    Placement { x: p.x - local.x as f64, y: p.y - local.y as f64, ..p }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_crops_and_centres() {
        let p = place((1920, 1080), (3440, 1440), FitMode::Fill);
        assert_eq!((p.width, p.height), (3440.0, 1935.0));
        assert_eq!((p.x, p.y), (0.0, -247.5));
    }

    #[test]
    fn fit_letterboxes() {
        let p = place((1000, 1000), (1920, 1080), FitMode::Fit);
        assert_eq!(p, Placement { x: 420.0, y: 0.0, width: 1080.0, height: 1080.0 });
    }

    #[test]
    fn stretch_and_center() {
        let s = place((10, 10), (1920, 1080), FitMode::Stretch);
        assert_eq!((s.width, s.height), (1920.0, 1080.0));
        let c = place((100, 50), (200, 200), FitMode::Center);
        assert_eq!(c, Placement { x: 50.0, y: 75.0, width: 100.0, height: 50.0 });
    }

    #[test]
    fn slices_are_continuous_across_monitors() {
        let a = Rect::new(-1080, -240, 1080, 1920);
        let b = Rect::new(0, 0, 2560, 1440);
        let v = crate::core::geometry::virtual_bounds(&[a, b]).unwrap();
        let p = place((6000, 2000), (v.width as u32, v.height as u32), FitMode::Fill);
        let (pa, pb) = (slice(p, &a, &v), slice(p, &b, &v));
        // The same source pixel must map to the same desktop position on either monitor.
        assert_eq!(pa.x + a.x as f64, pb.x + b.x as f64);
        assert_eq!(pa.y + a.y as f64, pb.y + b.y as f64);
        assert_eq!((pa.width, pa.height), (pb.width, pb.height));
    }

    #[test]
    fn round_trips_names() {
        for f in [FitMode::Fill, FitMode::Fit, FitMode::Stretch, FitMode::Center] {
            assert_eq!(FitMode::parse(f.as_str()), Some(f));
        }
        assert_eq!(FitMode::parse("tile"), None);
    }
}
