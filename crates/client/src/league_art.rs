//! The leagues' emblems: a badge for each league with one big object from
//! a pool hall standing out of it, grander as the leagues go up.
//!
//! The Rookie has a cube of chalk on a stone badge. The Amateur has a cue,
//! then two crossed, on bronze; the Skilled the triangle, then the balls
//! racked in it, on silver over the cloth's green; the Professional the
//! 9-ball, then the 9-ball on fire, on gold; the Master a silver cup, then
//! a gold one; the Grandmaster a crown, then one set with jewels; and the
//! Legend the 8-ball, crowned and winged, over a sunburst. One star at the
//! badge's foot is division I, two are division II.
//!
//! The pictures are drawn by `emblem` (a small vector illustrator: flat
//! colours, a thick outline, a soft shadow), once per size they are shown
//! at, and kept as textures. The big ones take a moment, so they are drawn
//! on another thread and a smaller one stands in until they are ready.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, channel};

use macroquad::prelude::*;
use snook_legend_proto::{Family, Tier};

mod emblem;

/// The sizes (pixels) an emblem is rendered at; the smallest that covers
/// the size on screen is used.
const STEPS: [u32; 11] = [16, 20, 24, 32, 48, 64, 96, 128, 192, 288, 400];

/// Up to this size an emblem is rendered at once (a few milliseconds);
/// above it, on another thread.
const AT_ONCE: u32 = 64;

/// How many are rendered at once in one frame (a list of players can show
/// every league for the first time together).
const PER_FRAME: u32 = 2;

enum Slot {
    Ready(Texture2D),
    Coming(Receiver<Vec<u8>>),
}

thread_local! {
    static CACHE: RefCell<HashMap<(Tier, bool, u32), Slot>> = RefCell::new(HashMap::new());
    /// The frame's time and how many were rendered in it.
    static BUDGET: Cell<u32> = const { Cell::new(0) };
}

fn step_for(size: f32) -> u32 {
    // (In the screen's pixels: a page drawn larger, a phone's, counts.)
    let pixels = size * crate::ui::raster_scale();
    STEPS.iter().copied().find(|s| *s as f32 >= pixels * 0.95).unwrap_or(STEPS[STEPS.len() - 1])
}

/// Draws the emblem of `tier`, `size` high (the picture is square), centred
/// on `c`.
pub fn draw(c: Vec2, size: f32, tier: Tier) {
    draw_faded(c, size, tier, false, 1.0);
}

/// [`draw`]; `locked`: in grey, faint (a league not reached yet); `alpha`
/// opaque (times the layer's opacity).
pub fn draw_faded(c: Vec2, size: f32, tier: Tier, locked: bool, alpha: f32) {
    draw_turned(c, size, tier, locked, 0.0, alpha);
}

/// [`draw_faded`], turned by `turn` radians (a ceremony's emblem landing).
pub fn draw_turned(c: Vec2, size: f32, tier: Tier, locked: bool, turn: f32, alpha: f32) {
    let Some(texture) = texture(tier, locked, step_for(size)) else { return };
    draw_texture_ex(
        &texture,
        c.x - size / 2.0,
        c.y - size / 2.0,
        Color::new(1.0, 1.0, 1.0, (alpha * crate::paint::alpha()).clamp(0.0, 1.0)),
        DrawTextureParams {
            dest_size: Some(vec2(size, size)),
            rotation: turn,
            ..Default::default()
        },
    );
}

/// Starts rendering the emblem of `tier` at `size` (so that it is ready
/// when a ceremony shows it).
pub fn prepare(tier: Tier, size: f32) {
    let _ = texture(tier, false, step_for(size));
}

/// The emblem of `tier` as `size`×`size` RGBA pixels (straight alpha).
pub fn render(tier: Tier, locked: bool, size: u32) -> Vec<u8> {
    emblem::render(tier.index(), locked, size)
}

fn upload(rgba: &[u8], step: u32) -> Texture2D {
    let t = Texture2D::from_rgba8(step as u16, step as u16, rgba);
    t.set_filter(FilterMode::Linear);
    t
}

/// Whether one more picture may be rendered in this frame.
fn within_budget() -> bool {
    let n = BUDGET.get();
    BUDGET.set(n + 1);
    n < PER_FRAME
}

/// A new frame begins: its budget of pictures is whole again.
pub fn new_frame() {
    BUDGET.set(0);
}

/// The picture of `tier` at `step` pixels, or the best one there is while
/// it is being drawn (none for a frame or two when many are asked for at
/// once).
fn texture(tier: Tier, locked: bool, step: u32) -> Option<Texture2D> {
    // Screenshots and tests wait for the picture itself.
    let still = crate::dev::flag("SNOOK_LEGEND_DT");
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        let key = (tier, locked, step);
        // A picture that was being drawn and is done.
        if let Some(Slot::Coming(rx)) = cache.get(&key)
            && let Ok(rgba) = rx.try_recv()
        {
            cache.insert(key, Slot::Ready(upload(&rgba, step)));
        }
        match cache.get(&key) {
            Some(Slot::Ready(t)) => return Some(t.clone()),
            Some(Slot::Coming(_)) => {}
            None if still || (step <= AT_ONCE && within_budget()) => {
                let t = upload(&render(tier, locked, step), step);
                cache.insert(key, Slot::Ready(t.clone()));
                return Some(t);
            }
            None if step <= AT_ONCE => {}
            None => {
                let (tx, rx) = channel();
                std::thread::spawn(move || {
                    let _ = tx.send(render(tier, locked, step));
                });
                cache.insert(key, Slot::Coming(rx));
            }
        }
        // Meanwhile: the biggest one that is ready.
        let ready = STEPS.iter().rev().find_map(|s| match cache.get(&(tier, locked, *s)) {
            Some(Slot::Ready(t)) => Some(t.clone()),
            _ => None,
        });
        if ready.is_some() || !within_budget() {
            return ready;
        }
        let t = upload(&render(tier, locked, AT_ONCE), AT_ONCE);
        cache.insert((tier, locked, AT_ONCE), Slot::Ready(t.clone()));
        Some(t)
    })
}

/// The colour a family of leagues is written in (names, bars, glows).
pub fn color(family: Family) -> Color {
    let [r, g, b] = match family {
        Family::Rookie => [0.74, 0.78, 0.86],
        Family::Amateur => [0.86, 0.69, 0.57],
        Family::Skilled => [0.42, 0.90, 0.58],
        Family::Professional => [0.44, 0.72, 1.00],
        Family::Master => [0.80, 0.60, 1.00],
        // (Never red: a red name is an administrator's, and theirs alone.)
        Family::Grandmaster => [1.00, 0.61, 0.20],
        Family::Legend => [1.00, 0.84, 0.32],
    };
    Color::new(r, g, b, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A red name is an administrator's alone: no league is written in a
    /// colour near it.
    #[test]
    fn no_league_is_written_in_red() {
        let red = crate::ui::ADMIN_RED;
        for tier in Tier::ALL {
            let c = color(tier.family());
            let far = (c.r - red.r).abs() + (c.g - red.g).abs() + (c.b - red.b).abs();
            assert!(far > 0.35 && c.g > 0.55, "{tier:?}");
        }
    }

    #[test]
    fn emblems_are_opaque_in_the_middle_and_clear_in_the_corners() {
        for tier in Tier::ALL {
            let px = render(tier, false, 32);
            let at = |x: usize, y: usize| px[(y * 32 + x) * 4 + 3];
            assert_eq!(at(0, 0), 0, "{tier:?}");
            assert_eq!(at(31, 0), 0, "{tier:?}");
            assert!(at(16, 16) > 250, "{tier:?}");
        }
    }

    /// Every league has its own picture, a locked one is grey, and a family
    /// has its own colour.
    #[test]
    fn every_league_has_its_own_emblem() {
        let pictures: Vec<Vec<u8>> = Tier::ALL.iter().map(|t| render(*t, false, 48)).collect();
        for (i, a) in pictures.iter().enumerate() {
            for b in &pictures[i + 1..] {
                assert!(a != b);
            }
        }
        let locked = render(Tier::Professional1, true, 48);
        assert!(locked.chunks(4).all(|p| p[0] == p[1] && p[1] == p[2]));
        let mut colours: Vec<[u8; 3]> = Family::ALL
            .iter()
            .map(|f| {
                let c = color(*f);
                [(c.r * 255.0) as u8, (c.g * 255.0) as u8, (c.b * 255.0) as u8]
            })
            .collect();
        colours.sort();
        colours.dedup();
        assert_eq!(colours.len(), Family::ALL.len());
    }

    /// Writes every emblem as PNG files to look at, and one file for each
    /// league (what the site shows):
    /// `cargo test -p snook-legend export_leagues -- --ignored`
    /// (into `$SNOOK_LEGEND_LEAGUES_OUT`, by default the system's temporary
    /// folder).
    #[test]
    #[ignore]
    fn export_leagues() {
        let dir = std::env::var("SNOOK_LEGEND_LEAGUES_OUT")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir());
        let save = |name: String, w: u32, h: u32, data: &[u8]| {
            let file = std::fs::File::create(dir.join(name)).unwrap();
            let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(data).unwrap();
        };
        for size in [20u32, 32, 64, 128, 288] {
            // All twelve side by side, then locked, over a panel's brown.
            let n = Tier::ALL.len() as u32;
            let w = size * n;
            let mut sheet = vec![0u8; (w * size * 2 * 4) as usize];
            for (i, tier) in Tier::ALL.into_iter().enumerate() {
                for (row, locked) in [false, true].into_iter().enumerate() {
                    let px = render(tier, locked, size);
                    for y in 0..size {
                        for x in 0..size {
                            let s = ((y * size + x) * 4) as usize;
                            let d =
                                (((y + row as u32 * size) * w + i as u32 * size + x) * 4) as usize;
                            let a = px[s + 3] as f32 / 255.0;
                            let bg = [24.0, 15.0, 10.0];
                            for k in 0..3 {
                                sheet[d + k] = (px[s + k] as f32 * a + bg[k] * (1.0 - a)) as u8;
                            }
                            sheet[d + 3] = 255;
                        }
                    }
                }
            }
            save(format!("leagues-{size}.png"), w, size * 2, &sheet);
        }
        for tier in Tier::ALL {
            save(format!("{}.png", tier.code()), 256, 256, &render(tier, false, 256));
        }
    }
}
