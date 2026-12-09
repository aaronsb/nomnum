//! An indexed-colour framebuffer at sextant resolution: 2 pixels wide and
//! 3 pixels tall per terminal cell. Every drawing call clips, so callers
//! may draw partly or wholly off the image.
//!
//! Beside each pixel's colour the image keeps a hint for the packer's
//! smoothing step (see [`super::mosaic::hint`]). Plain drawing clears it;
//! only the `_hinted` calls and a sprite's marks set it.

use super::sprites::{Sprite, TRANSPARENT};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Framebuffer {
    w: usize,
    h: usize,
    px: Vec<u8>,
    hints: Vec<u8>,
}

impl Framebuffer {
    /// A `w × h` pixel image filled with palette index `fill`.
    pub fn new(w: usize, h: usize, fill: u8) -> Framebuffer {
        Framebuffer {
            w,
            h,
            px: vec![fill; w * h],
            hints: vec![0; w * h],
        }
    }

    /// An image covering `cols × rows` terminal cells.
    pub fn for_cells(cols: u16, rows: u16, fill: u8) -> Framebuffer {
        Framebuffer::new(cols as usize * 2, rows as usize * 3, fill)
    }

    pub fn width(&self) -> usize {
        self.w
    }

    pub fn height(&self) -> usize {
        self.h
    }

    pub fn pixels(&self) -> &[u8] {
        &self.px
    }

    /// The pixel at (x, y), or `None` off the image.
    pub fn get(&self, x: i32, y: i32) -> Option<u8> {
        self.index(x, y).map(|i| self.px[i])
    }

    /// The smoothing hint at (x, y); 0 off the image.
    pub fn hint(&self, x: i32, y: i32) -> u8 {
        self.index(x, y).map_or(0, |i| self.hints[i])
    }

    pub fn set(&mut self, x: i32, y: i32, c: u8) {
        self.set_hinted(x, y, c, 0);
    }

    /// Set a pixel and its smoothing hint.
    pub fn set_hinted(&mut self, x: i32, y: i32, c: u8, hint: u8) {
        if let Some(i) = self.index(x, y) {
            self.px[i] = c;
            self.hints[i] = hint;
        }
    }

    pub fn fill(&mut self, c: u8) {
        self.px.fill(c);
        self.hints.fill(0);
    }

    /// Fill the rectangle at (x, y) of size w × h.
    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u8) {
        self.fill_rect_hinted(x, y, w, h, c, 0);
    }

    /// Fill a rectangle and set its smoothing hint.
    pub fn fill_rect_hinted(&mut self, x: i32, y: i32, w: i32, h: i32, c: u8, hint: u8) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.w as i32);
        let y1 = (y + h).min(self.h as i32);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        for row in y0..y1 {
            let start = row as usize * self.w;
            let span = start + x0 as usize..start + x1 as usize;
            self.px[span.clone()].fill(c);
            self.hints[span].fill(hint);
        }
    }

    /// Draw `sprite` with its top-left at (x, y); transparent pixels keep
    /// what is underneath. With `marks`, the sprite's smoothing marks
    /// become hints; without, its pixels carry none.
    pub fn blit(&mut self, sprite: &Sprite, x: i32, y: i32, marks: bool) {
        for sy in 0..sprite.h {
            for sx in 0..sprite.w {
                let i = sy * sprite.w + sx;
                let c = sprite.px[i];
                if c != TRANSPARENT {
                    let hint = if marks { sprite.marks[i] } else { 0 };
                    self.set_hinted(x + sx as i32, y + sy as i32, c, hint);
                }
            }
        }
    }

    /// The smoothing hints of terminal cell (cx, cy)'s pixels, or-ed.
    pub fn cell_hints(&self, cx: usize, cy: usize) -> u8 {
        let (x, y) = (cx as i32 * 2, cy as i32 * 3);
        (0..6).fold(0, |acc, k| acc | self.hint(x + k % 2, y + k / 2))
    }

    /// The six pixels of terminal cell (cx, cy), row-major: top-left,
    /// top-right, middle-left, middle-right, bottom-left, bottom-right.
    /// Pixels off the image read as `outside`.
    pub fn cell(&self, cx: usize, cy: usize, outside: u8) -> [u8; 6] {
        let x = cx * 2;
        let y = cy * 3;
        if x + 1 < self.w && y + 2 < self.h {
            let w = self.w;
            let i = y * w + x;
            let p = &self.px;
            return [
                p[i],
                p[i + 1],
                p[i + w],
                p[i + w + 1],
                p[i + 2 * w],
                p[i + 2 * w + 1],
            ];
        }
        let mut out = [outside; 6];
        for (k, o) in out.iter_mut().enumerate() {
            let px = (x + k % 2) as i32;
            let py = (y + k / 2) as i32;
            if let Some(c) = self.get(px, py) {
                *o = c;
            }
        }
        out
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            None
        } else {
            Some(y as usize * self.w + x as usize)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawing_clips_at_every_edge() {
        let mut fb = Framebuffer::new(4, 3, 0);
        fb.fill_rect(-2, -2, 4, 4, 1);
        fb.fill_rect(3, 2, 10, 10, 2);
        fb.set(-1, 0, 9);
        fb.set(4, 0, 9);
        assert_eq!(fb.pixels(), &[1, 1, 0, 0, 1, 1, 0, 0, 0, 0, 0, 2]);
    }

    #[test]
    fn cell_reads_six_pixels_row_major() {
        let mut fb = Framebuffer::for_cells(2, 1, 0);
        for (k, (x, y)) in [(2, 0), (3, 0), (2, 1), (3, 1), (2, 2), (3, 2)]
            .into_iter()
            .enumerate()
        {
            fb.set(x, y, k as u8 + 1);
        }
        assert_eq!(fb.cell(1, 0, 0), [1, 2, 3, 4, 5, 6]);
        assert_eq!(fb.cell(0, 0, 0), [0; 6]);
        assert_eq!(fb.cell(2, 0, 7), [7; 6]);
    }

    #[test]
    fn plain_drawing_clears_hints() {
        let mut fb = Framebuffer::for_cells(2, 1, 0);
        fb.fill_rect_hinted(0, 0, 4, 3, 1, 5);
        assert_eq!(fb.hint(3, 2), 5);
        assert_eq!(fb.cell_hints(1, 0), 5);
        fb.fill_rect(0, 0, 2, 3, 2);
        assert_eq!(fb.cell_hints(0, 0), 0);
        assert_eq!(fb.cell_hints(1, 0), 5);
        fb.set(2, 0, 3);
        fb.fill_rect(2, 1, 2, 2, 3);
        assert_eq!(fb.cell_hints(1, 0), 5, "pixel (3, 0) keeps its hint");
        fb.set(3, 0, 3);
        assert_eq!(fb.cell_hints(1, 0), 0);
        assert_eq!(fb.hint(-1, 0), 0);
    }

    #[test]
    fn blit_carries_marks_only_when_asked() {
        use crate::gfx::mosaic::hint::{FALLING, RISING};
        let s = Sprite::parse(&["#/", r"\."], 7);
        let mut fb = Framebuffer::new(2, 2, 0);
        fb.blit(&s, 0, 0, true);
        assert_eq!(fb.pixels(), &[7, 7, 7, 0]);
        assert_eq!(
            [fb.hint(0, 0), fb.hint(1, 0), fb.hint(0, 1), fb.hint(1, 1)],
            [0, RISING, FALLING, 0]
        );
        fb.blit(&s, 0, 0, false);
        assert_eq!(fb.cell_hints(0, 0), 0);
    }
}
