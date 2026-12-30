//! Sheets of small pictures (the emoji, the reactions, the flags): one
//! bundled image with a picture in each cell, drawn at any size.
//!
//! A picture never shows a line of the one beside it. The graphics card
//! mixes neighbouring pixels when it scales, and the pictures of the
//! bundled images touch each other: at some sizes (a window full screen on
//! one monitor and not on another) the edge of the next one came along, a
//! thin coloured bar. Mipmaps of the whole image are no better: they mix
//! the cells themselves. So each cell is cut out, given room of its own on
//! every side, and halved by itself into smaller sheets; a picture is drawn
//! from the one just above the size it is shown at.

use macroquad::prelude::*;

/// Clear room round each picture, in pixels of its sheet. Shown at half its
/// size at the least, a picture is read up to one and a half pixels past
/// its edge: half a screen pixel out (a smoothed edge) and half a pixel of
/// filtering.
const ROOM: usize = 2;

/// What is round a picture in its cell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Edge {
    /// Nothing (a cut-out: an emoji).
    Clear,
    /// Its own edge again (a picture that fills its cell: a flag).
    Repeat,
}

/// How the pictures lie in a bundled image.
#[derive(Debug, Clone, Copy)]
pub struct Cells {
    /// A cell's size, and the clear margin already inside it.
    pub w: usize,
    pub h: usize,
    pub margin: usize,
    pub columns: usize,
    pub count: usize,
    pub edge: Edge,
}

/// One size of the pictures.
struct Level<T> {
    /// A picture's size here.
    w: usize,
    h: usize,
    image: T,
}

/// The pictures at each size, ready for the graphics card (made on any
/// thread).
pub struct Pixels {
    cells: Cells,
    levels: Vec<Level<Image>>,
}

/// A sheet on the graphics card.
pub struct Sheet {
    cells: Cells,
    levels: Vec<Level<Texture2D>>,
}

/// A picture alone, its colours weighted by how solid they are (so that
/// clear pixels, black in the file, never darken an edge).
struct Art {
    w: usize,
    h: usize,
    px: Vec<[f32; 4]>,
}

impl Art {
    fn cut(img: &Image, c: &Cells, i: usize) -> Art {
        let (w, h) = (c.w - 2 * c.margin, c.h - 2 * c.margin);
        let (x0, y0) = (i % c.columns * c.w + c.margin, i / c.columns * c.h + c.margin);
        let mut px = Vec::with_capacity(w * h);
        for y in y0..y0 + h {
            for x in x0..x0 + w {
                let j = (y * img.width as usize + x) * 4;
                let a = img.bytes[j + 3] as f32 / 255.0;
                let v = |k: usize| img.bytes[j + k] as f32 * a;
                px.push([v(0), v(1), v(2), a]);
            }
        }
        Art { w, h, px }
    }

    fn halved(&self) -> Art {
        let (w, h) = (self.w.div_ceil(2), self.h.div_ceil(2));
        let mut px = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let mut sum = [0.0; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let sx = (2 * x + dx).min(self.w - 1);
                    let sy = (2 * y + dy).min(self.h - 1);
                    for (s, v) in sum.iter_mut().zip(self.px[sy * self.w + sx]) {
                        *s += v / 4.0;
                    }
                }
                px.push(sum);
            }
        }
        Art { w, h, px }
    }

    /// Pixel (`x`, `y`) as a file has it; past the picture, what is round it.
    fn rgba(&self, x: isize, y: isize, edge: Edge) -> [u8; 4] {
        let cx = x.clamp(0, self.w as isize - 1);
        let cy = y.clamp(0, self.h as isize - 1);
        let at = |x: isize, y: isize| -> Option<[f32; 4]> {
            (x >= 0 && y >= 0 && x < self.w as isize && y < self.h as isize)
                .then(|| self.px[y as usize * self.w + x as usize])
        };
        let p = self.px[cy as usize * self.w + cx as usize];
        let inside = (cx, cy) == (x, y);
        let alpha = if inside || edge == Edge::Repeat { p[3] } else { 0.0 };
        // A clear pixel takes the colour of the solid ones by it: filtering
        // mixes in the colour of clear pixels too.
        let mut c = p;
        if p[3] <= 0.0 || !inside {
            c = [0.0; 4];
            for dy in -2..=2 {
                for dx in -2..=2 {
                    if let Some(n) = at(x + dx, y + dy) {
                        for (s, v) in c.iter_mut().zip(n) {
                            *s += v;
                        }
                    }
                }
            }
        }
        let c = if edge == Edge::Repeat { p } else { c };
        let v = |k: usize| if c[3] > 0.0 { (c[k] / c[3]).round().min(255.0) as u8 } else { 0 };
        [v(0), v(1), v(2), (alpha * 255.0).round() as u8]
    }
}

impl Pixels {
    /// Cuts the bundled image `png` into sheets.
    pub fn from_png(png: &[u8], cells: Cells) -> Option<Pixels> {
        let img = Image::from_file_with_format(png, None).ok()?;
        let rows = cells.count.div_ceil(cells.columns);
        if (img.width as usize) < cells.columns * cells.w || (img.height as usize) < rows * cells.h
        {
            return None;
        }
        let mut arts: Vec<Art> = (0..cells.count).map(|i| Art::cut(&img, &cells, i)).collect();
        let mut levels = Vec::new();
        loop {
            let (w, h) = (arts[0].w, arts[0].h);
            let (cw, ch) = (w + 2 * ROOM, h + 2 * ROOM);
            let (sw, sh) = (cells.columns * cw, rows * ch);
            let mut bytes = vec![0u8; sw * sh * 4];
            for (i, art) in arts.iter().enumerate() {
                let (x0, y0) = (i % cells.columns * cw, i / cells.columns * ch);
                for y in 0..ch {
                    for x in 0..cw {
                        let (ax, ay) = (x as isize - ROOM as isize, y as isize - ROOM as isize);
                        let j = ((y0 + y) * sw + x0 + x) * 4;
                        bytes[j..j + 4].copy_from_slice(&art.rgba(ax, ay, cells.edge));
                    }
                }
            }
            let image = Image { bytes, width: sw as u16, height: sh as u16 };
            levels.push(Level { w, h, image });
            if w.min(h) <= 8 {
                break;
            }
            arts = arts.iter().map(Art::halved).collect();
        }
        Some(Pixels { cells, levels })
    }

    pub fn upload(self) -> Sheet {
        let levels = self
            .levels
            .into_iter()
            .map(|l| {
                let image = Texture2D::from_image(&l.image);
                image.set_filter(FilterMode::Linear);
                Level { w: l.w, h: l.h, image }
            })
            .collect();
        Sheet { cells: self.cells, levels }
    }
}

/// A sheet of the game's, cut the first time one of its pictures is drawn,
/// on another thread: pictures drawn meanwhile, for a few frames, take
/// their room but show nothing.
pub struct Lazy {
    png: &'static [u8],
    cells: fn() -> Cells,
    state: std::cell::RefCell<State>,
}

enum State {
    Idle,
    Cutting(std::thread::JoinHandle<Option<Pixels>>),
    Ready(Sheet),
    Failed,
}

impl Lazy {
    pub const fn new(png: &'static [u8], cells: fn() -> Cells) -> Lazy {
        Lazy { png, cells, state: std::cell::RefCell::new(State::Idle) }
    }

    /// Draws picture `i` in `r`, turned by `rotation`.
    pub fn draw(&self, i: usize, r: Rect, color: Color, rotation: f32) {
        let mut state = self.state.borrow_mut();
        match &*state {
            State::Idle => {
                let (png, cells) = (self.png, self.cells);
                let job = std::thread::spawn(move || Pixels::from_png(png, cells()));
                *state = State::Cutting(job);
            }
            State::Cutting(job) if job.is_finished() => {
                if let State::Cutting(job) = std::mem::replace(&mut *state, State::Failed)
                    && let Some(pixels) = job.join().ok().flatten()
                {
                    *state = State::Ready(pixels.upload());
                }
            }
            _ => {}
        }
        if let State::Ready(sheet) = &*state {
            sheet.draw(i, r, color, rotation);
        }
    }
}

/// The sheet for a picture `full` pixels wide (at its largest) shown
/// `shown` pixels wide: never more than twice as large as it is shown,
/// while there is a smaller one.
fn level_for(full: usize, shown: f32, levels: usize) -> usize {
    let ratio = full as f32 / shown.max(0.5);
    (ratio.max(1.0).log2().floor() as usize).min(levels - 1)
}

/// Where picture `i` is in a sheet whose pictures are `w`×`h`.
fn source(columns: usize, i: usize, w: usize, h: usize) -> Rect {
    let (cw, ch) = (w + 2 * ROOM, h + 2 * ROOM);
    Rect::new(
        (i % columns * cw + ROOM) as f32,
        (i / columns * ch + ROOM) as f32,
        w as f32,
        h as f32,
    )
}

impl Sheet {
    /// Draws picture `i` in `r`, turned by `rotation`.
    pub fn draw(&self, i: usize, r: Rect, color: Color, rotation: f32) {
        let full = self.levels[0].w;
        let l = &self.levels[level_for(full, r.w * crate::ui::raster_scale(), self.levels.len())];
        draw_texture_ex(
            &l.image,
            r.x,
            r.y,
            color,
            DrawTextureParams {
                dest_size: Some(vec2(r.w, r.h)),
                source: Some(source(self.cells.columns, i, l.w, l.h)),
                rotation,
                ..Default::default()
            },
        );
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// What the graphics card reads at (`u`, `v`) of `img`, filtering:
    /// colour weighted by how solid it is, and how solid.
    fn read(img: &Image, u: f32, v: f32) -> [f32; 4] {
        let (x, y) = (u - 0.5, v - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let mut out = [0.0; 4];
        for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            let k = (1.0 - (x - x0 - dx).abs()) * (1.0 - (y - y0 - dy).abs());
            let px = (x0 + dx).clamp(0.0, img.width as f32 - 1.0) as usize;
            let py = (y0 + dy).clamp(0.0, img.height as f32 - 1.0) as usize;
            let j = (py * img.width as usize + px) * 4;
            for (o, b) in out.iter_mut().zip(&img.bytes[j..j + 4]) {
                *o += k * *b as f32;
            }
        }
        out
    }

    /// Every picture of a sheet, at every size it may be shown: what is
    /// read round its edge, half a screen pixel out included, is its own.
    /// Checked against the same picture on a sheet by itself.
    pub fn no_picture_shows_its_neighbour(png: &[u8], cells: Cells) {
        let all = Pixels::from_png(png, cells).expect("the bundled image");
        let img = Image::from_file_with_format(png, None).unwrap();
        for i in 0..cells.count {
            // Its cell alone in an image.
            let (x0, y0) = (i % cells.columns * cells.w, i / cells.columns * cells.h);
            let mut bytes = Vec::with_capacity(cells.w * cells.h * 4);
            for y in y0..y0 + cells.h {
                let j = (y * img.width as usize + x0) * 4;
                bytes.extend_from_slice(&img.bytes[j..j + cells.w * 4]);
            }
            let mut art = Art::cut(
                &Image { bytes, width: cells.w as u16, height: cells.h as u16 },
                &Cells { columns: 1, count: 1, ..cells },
                0,
            );
            for l in &all.levels {
                let src = source(cells.columns, i, l.w, l.h);
                // The most a pixel of the screen covers here: twice its own.
                let out = 1.0;
                for k in 0..=8 {
                    let f = k as f32 / 8.0;
                    for (u, v) in [
                        (-out, f * l.h as f32),
                        (l.w as f32 + out, f * l.h as f32),
                        (f * l.w as f32, -out),
                        (f * l.w as f32, l.h as f32 + out),
                    ] {
                        let got = read(&l.image, src.x + u, src.y + v);
                        let mut want = [0.0; 4];
                        let (x, y) = (u - 0.5, v - 0.5);
                        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                            let (px, py) = (x.floor() as isize + dx, y.floor() as isize + dy);
                            let w = (1.0 - (x - px as f32).abs()) * (1.0 - (y - py as f32).abs());
                            for (o, b) in want.iter_mut().zip(art.rgba(px, py, cells.edge)) {
                                *o += w * b as f32;
                            }
                        }
                        assert!(
                            (got[3] - want[3]).abs() < 1.5,
                            "picture {i}, {}×{}, at ({u}, {v}): {got:?}, alone {want:?}",
                            l.w,
                            l.h
                        );
                        if cells.edge == Edge::Clear {
                            assert!(got[3] < 1.0 || u >= -0.5 && v >= -0.5);
                        }
                    }
                }
                art = art.halved();
            }
        }
    }

    #[test]
    fn a_picture_is_read_at_most_twice_as_large_as_shown() {
        // 72 pixels, and halved: 36, 18, 9.
        for (shown, level) in [(100.0, 0), (72.0, 0), (37.0, 0), (36.0, 1), (17.0, 2), (3.0, 3)] {
            assert_eq!(level_for(72, shown, 4), level, "{shown}");
        }
    }
}
