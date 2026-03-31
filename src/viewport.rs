#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Viewport {
    pub col: u16,
    pub row: u16,
    pub cols: u16,
    pub rows: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FramebufferSize {
    pub width: u32,
    pub height: u32,
    pub pixels_per_cell_x: u32,
    pub pixels_per_cell_y: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    Low,
    Medium,
    High,
}

impl Quality {
    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            "low" => Some(Self::Low),
            "medium" | "med" => Some(Self::Medium),
            "high" => Some(Self::High),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }

    fn profile(self) -> (u32, u32, u32) {
        match self {
            Self::Low => (3, 6, 140_000),
            Self::Medium => (4, 8, 260_000),
            Self::High => (5, 10, 420_000),
        }
    }
}

impl Viewport {
    pub fn new(col: u16, row: u16, cols: u16, rows: u16) -> Self {
        Self {
            col,
            row,
            cols: cols.max(1),
            rows: rows.max(1),
        }
    }

    pub fn full_screen(cols: u16, rows: u16, reserved_bottom_rows: u16) -> Self {
        let render_rows = rows.saturating_sub(reserved_bottom_rows).max(1);
        Self::new(0, 0, cols.max(1), render_rows)
    }

    pub fn terminal_aligned_framebuffer(self, quality: Quality) -> FramebufferSize {
        let (base_cell_w, base_cell_h, max_pixels) = quality.profile();
        let cols = u32::from(self.cols.max(1));
        let rows = u32::from(self.rows.max(1));

        let mut pixels_per_cell_x = base_cell_w;
        let mut pixels_per_cell_y = base_cell_h;
        let pixels = cols
            .saturating_mul(rows)
            .saturating_mul(base_cell_w)
            .saturating_mul(base_cell_h);

        if pixels > max_pixels {
            let scale = (max_pixels as f32 / pixels as f32).sqrt();
            pixels_per_cell_x = ((base_cell_w as f32 * scale).floor() as u32).max(1);
            pixels_per_cell_y = ((base_cell_h as f32 * scale).floor() as u32).max(1);
        }

        FramebufferSize {
            width: cols * pixels_per_cell_x,
            height: rows * pixels_per_cell_y,
            pixels_per_cell_x,
            pixels_per_cell_y,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Quality, Viewport};

    #[test]
    fn full_screen_reserves_bottom_rows() {
        let viewport = Viewport::full_screen(120, 40, 2);
        assert_eq!(viewport.col, 0);
        assert_eq!(viewport.row, 0);
        assert_eq!(viewport.cols, 120);
        assert_eq!(viewport.rows, 38);
    }

    #[test]
    fn framebuffer_stays_viewport_aligned_after_scaling() {
        let viewport = Viewport::new(5, 3, 146, 79);
        let size = viewport.terminal_aligned_framebuffer(Quality::Low);
        assert_eq!(size.width % 146, 0);
        assert_eq!(size.height % 79, 0);
        assert!(size.width * size.height <= 140_000);
    }

    #[test]
    fn framebuffer_uses_at_least_one_pixel_per_cell() {
        let viewport = Viewport::new(0, 0, 7, 3);
        let size = viewport.terminal_aligned_framebuffer(Quality::Low);
        assert_eq!(size.width % 7, 0);
        assert_eq!(size.height % 3, 0);
        assert!(size.width >= 7);
        assert!(size.height >= 3);
    }
}
