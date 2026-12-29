use serde::{Deserialize, Serialize};

/// Rectangle in physical pixels. Coordinates are in virtual desktop space, so they can be negative.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self { x, y, width, height }
    }
    pub const fn right(&self) -> i32 {
        self.x + self.width
    }
    pub const fn bottom(&self) -> i32 {
        self.y + self.height
    }
    pub fn contains(&self, other: &Rect) -> bool {
        self.x <= other.x
            && self.y <= other.y
            && self.right() >= other.right()
            && self.bottom() >= other.bottom()
    }
    /// The same rectangle expressed relative to another rectangle's top-left corner.
    pub const fn relative_to(&self, origin: &Rect) -> Rect {
        Rect::new(self.x - origin.x, self.y - origin.y, self.width, self.height)
    }
}

/// Smallest rectangle that encloses every monitor. `None` when there are no monitors.
pub fn virtual_bounds(monitors: &[Rect]) -> Option<Rect> {
    let left = monitors.iter().map(|r| r.x).min()?;
    let top = monitors.iter().map(|r| r.y).min()?;
    let right = monitors.iter().map(Rect::right).max()?;
    let bottom = monitors.iter().map(Rect::bottom).max()?;
    Some(Rect::new(left, top, right - left, bottom - top))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horizontal_pair() {
        let m = [Rect::new(0, 0, 1920, 1080), Rect::new(1920, 0, 1920, 1080)];
        assert_eq!(virtual_bounds(&m), Some(Rect::new(0, 0, 3840, 1080)));
    }

    #[test]
    fn vertical_pair() {
        let m = [Rect::new(0, 0, 1920, 1080), Rect::new(0, 1080, 1920, 1080)];
        assert_eq!(virtual_bounds(&m), Some(Rect::new(0, 0, 1920, 2160)));
    }

    #[test]
    fn mixed_resolution_with_vertical_offset() {
        let m = [Rect::new(0, 0, 3440, 1440), Rect::new(3440, 359, 1920, 1080)];
        assert_eq!(virtual_bounds(&m), Some(Rect::new(0, 0, 5360, 1440)));
    }

    #[test]
    fn negative_coordinates_and_portrait() {
        let m = [
            Rect::new(0, 0, 2560, 1440),
            Rect::new(-1080, -240, 1080, 1920),
        ];
        let v = virtual_bounds(&m).unwrap();
        assert_eq!(v, Rect::new(-1080, -240, 3640, 1920));
        assert_eq!(m[0].relative_to(&v), Rect::new(1080, 240, 2560, 1440));
        assert_eq!(m[1].relative_to(&v), Rect::new(0, 0, 1080, 1920));
    }

    #[test]
    fn no_monitors() {
        assert_eq!(virtual_bounds(&[]), None);
    }

    #[test]
    fn containment() {
        let m = Rect::new(-1920, 0, 1920, 1080);
        assert!(Rect::new(-1928, -8, 1936, 1096).contains(&m));
        assert!(!Rect::new(-1920, 0, 1920, 1040).contains(&m));
    }
}
