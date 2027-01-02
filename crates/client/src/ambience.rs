//! The sound of each hall: its fire, its water, the wind at its windows, a
//! bird or a drop now and then, and how long a knock rings in it.
//!
//! Made from code like every other sound (see [`crate::audio`]), on a
//! thread of its own when a hall is first heard: a stereo loop (the bed),
//! a few single sounds (the calls) played at odd moments so the loop is
//! never noticed, and the echo of each kind of knock in that room.
//!
//! No clocks, no bells and no wooden knocks in any of them: those mean
//! something in the game (the shot clock, the turn, a ball).

use std::thread::JoinHandle;

use macroquad::audio::{
    PlaySoundParams, Sound, load_sound_from_bytes, play_sound, set_sound_volume, stop_sound,
};
use snook_legend_proto::shop::HallStyle;

use crate::audio::{BALL, Biquad, CUE, CUSHION, LINER, Noise, RATE, impact, wav};

const TAU: f32 = std::f32::consts::TAU;

/// The bed's length (s), and how much of its end melts into its start.
const LOOP: f32 = 14.0;
const SEAM: f32 = 1.5;
/// How loud every bed is with the setting at its loudest: as the ear hears
/// it (RMS without the lows, which it hardly hears), and at most this much
/// of anything (a rumble is not made huge to be heard).
const LOUDNESS: f32 = 0.05;
const LOUDEST: f32 = 0.09;
/// No snap of a fire gets above this: it isn't a ball.
const PEAK: f32 = 0.32;
/// Seconds for a hall to be heard whole, or to fall silent.
const FADE: f32 = 1.6;

// --- What a hall sounds like ---------------------------------------------------

/// One thing heard all the time in a hall. Every gain is beside the others:
/// the whole bed is brought to [`LOUDNESS`].
#[derive(Debug, Clone, Copy)]
enum Layer {
    /// Air, wind, surf or rain: noise between two frequencies (Hz), which
    /// swells and falls by `depth` (0 to 1) about every `period` seconds.
    Wash { band: (f32, f32), gain: f32, period: f32, depth: f32 },
    /// Sparks of a fire, or raindrops: so many a second, each a tiny knock
    /// somewhere in the band, `length` seconds long.
    Crackle { rate: f32, band: (f32, f32), length: f32, gain: f32 },
    /// Running water, or something boiling: so many bubbles a second, each
    /// a note that rises as it closes.
    Bubbles { rate: f32, band: (f32, f32), gain: f32 },
    /// A machine: a low note with its overtones.
    Hum { note: f32, gain: f32 },
    /// Crickets far off.
    Crickets { gain: f32 },
}

/// Something heard now and then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Call {
    Drip,
    /// Timber giving.
    Creak,
    Bird,
    Owl,
    Thunder,
    /// A train passing somewhere under the city.
    Train,
    /// A heavy bubble bursting in lava.
    Blob,
    /// A log settling in the fire.
    Ember,
}

/// The room a knock rings in.
#[derive(Debug, Clone, Copy)]
struct Room {
    /// Seconds for the echo to die away (by 60 dB).
    ring: f32,
    /// How loud it is beside the knock.
    wet: f32,
    /// Nothing above this echoes (Hz): stone is bright, cloth and books dull.
    bright: f32,
}

struct Recipe {
    layers: &'static [Layer],
    /// How loud this hall is beside the others: a closed room with nothing
    /// in it that sounds is nearly silent.
    loud: f32,
    /// The calls, and the shortest and longest wait between two (s).
    calls: &'static [Call],
    wait: (f32, f32),
    room: Room,
}

/// The fires: a hearth or a stove near by, and torches or braziers.
const HEARTH: [Layer; 3] = [
    Layer::Wash { band: (45.0, 260.0), gain: 1.0, period: 1.7, depth: 0.45 },
    Layer::Wash { band: (300.0, 1400.0), gain: 0.16, period: 0.9, depth: 0.5 },
    Layer::Crackle { rate: 9.0, band: (900.0, 5200.0), length: 0.006, gain: 0.39 },
];

fn recipe(hall: HallStyle) -> Recipe {
    use Layer::*;
    let of = |layers, calls, wait, (ring, wet, bright)| Recipe {
        layers,
        loud: match hall {
            HallStyle::Pool | HallStyle::Jazz | HallStyle::Deco | HallStyle::Casino => 0.35,
            HallStyle::Museum | HallStyle::Theatre | HallStyle::Arena => 0.35,
            HallStyle::Arcade | HallStyle::Garage | HallStyle::Cellar => 0.5,
            HallStyle::Diner | HallStyle::Penthouse | HallStyle::Loft => 0.6,
            _ => 1.0,
        },
        calls,
        wait,
        room: Room { ring, wet, bright },
    };
    /// The air of a closed room: hardly there.
    const AIR: Layer = Wash { band: (60.0, 420.0), gain: 1.0, period: 9.0, depth: 0.2 };
    const NONE: (f32, f32) = (30.0, 60.0);
    match hall {
        // A fan and the bar's fridge.
        HallStyle::Pool => {
            of(&[AIR, Hum { note: 60.0, gain: 0.35 }], &[], NONE, (0.5, 0.10, 3200.0))
        }
        // The sea past the deck.
        HallStyle::Beach => of(
            &[
                Wash { band: (120.0, 900.0), gain: 1.0, period: 7.3, depth: 0.85 },
                Wash { band: (900.0, 5200.0), gain: 0.5, period: 7.3, depth: 0.95 },
                Wash { band: (200.0, 700.0), gain: 0.2, period: 4.1, depth: 0.5 },
            ],
            &[],
            NONE,
            (0.25, 0.05, 3000.0),
        ),
        HallStyle::Club => of(&HEARTH, &[Call::Ember], (9.0, 26.0), (0.45, 0.08, 2200.0)),
        HallStyle::Loft => of(
            &[
                Wash { band: (50.0, 320.0), gain: 1.0, period: 8.0, depth: 0.35 },
                Wash { band: (400.0, 1200.0), gain: 0.1, period: 5.0, depth: 0.5 },
            ],
            &[Call::Train],
            (35.0, 80.0),
            (1.0, 0.16, 3600.0),
        ),
        // Snow outside: the fire, and the wind in the eaves.
        HallStyle::Lodge => of(
            &[
                HEARTH[0],
                HEARTH[1],
                HEARTH[2],
                Wash { band: (260.0, 620.0), gain: 0.5, period: 6.3, depth: 0.9 },
            ],
            &[Call::Ember, Call::Creak],
            (10.0, 28.0),
            (0.45, 0.08, 2600.0),
        ),
        HallStyle::Arcade => of(
            &[AIR, Hum { note: 60.0, gain: 0.8 }, Hum { note: 120.0, gain: 0.3 }],
            &[],
            NONE,
            (0.6, 0.12, 3600.0),
        ),
        HallStyle::Deco => of(&[AIR], &[], NONE, (1.1, 0.16, 4200.0)),
        // The city far below.
        HallStyle::Penthouse => of(
            &[
                Wash { band: (45.0, 240.0), gain: 1.0, period: 10.0, depth: 0.3 },
                Wash { band: (300.0, 900.0), gain: 0.18, period: 6.0, depth: 0.7 },
            ],
            &[],
            NONE,
            (0.6, 0.10, 3600.0),
        ),
        HallStyle::Arena => of(
            &[
                Wash { band: (60.0, 500.0), gain: 1.0, period: 8.0, depth: 0.25 },
                Hum { note: 100.0, gain: 0.18 },
            ],
            &[],
            NONE,
            (1.9, 0.22, 3000.0),
        ),
        HallStyle::Cellar => of(
            &[Wash { band: (55.0, 300.0), gain: 1.0, period: 9.0, depth: 0.3 }],
            &[Call::Drip],
            (5.0, 17.0),
            (1.4, 0.24, 2600.0),
        ),
        // The desert's wind through the swing doors, and the stove.
        HallStyle::Saloon => of(
            &[
                Wash { band: (220.0, 760.0), gain: 1.0, period: 6.8, depth: 0.85 },
                Crackle { rate: 2.5, band: (900.0, 4200.0), length: 0.006, gain: 0.44 },
            ],
            &[Call::Creak],
            (12.0, 34.0),
            (0.45, 0.09, 2600.0),
        ),
        HallStyle::Greenhouse => of(
            &[
                Bubbles { rate: 46.0, band: (480.0, 1900.0), gain: 1.0 },
                Wash { band: (900.0, 4800.0), gain: 0.22, period: 3.0, depth: 0.2 },
                Wash { band: (200.0, 900.0), gain: 0.25, period: 6.0, depth: 0.6 },
            ],
            &[Call::Bird],
            (4.0, 13.0),
            (0.9, 0.14, 5000.0),
        ),
        // A garden at night.
        HallStyle::Pavilion => of(
            &[
                Crickets { gain: 0.3 },
                Bubbles { rate: 20.0, band: (420.0, 1300.0), gain: 0.7 },
                Wash { band: (250.0, 1100.0), gain: 0.5, period: 7.0, depth: 0.7 },
            ],
            &[Call::Owl],
            (22.0, 55.0),
            (0.3, 0.05, 2600.0),
        ),
        HallStyle::Castle => of(
            &[
                HEARTH[0],
                Crackle { rate: 5.0, band: (900.0, 4200.0), length: 0.006, gain: 0.5 },
                Wash { band: (180.0, 520.0), gain: 0.5, period: 7.7, depth: 0.9 },
            ],
            &[Call::Ember],
            (12.0, 30.0),
            (2.2, 0.28, 3000.0),
        ),
        // The sea against the hull, and the hull.
        HallStyle::Cabin => of(
            &[
                Wash { band: (70.0, 420.0), gain: 1.0, period: 5.2, depth: 0.8 },
                Wash { band: (420.0, 1700.0), gain: 0.25, period: 5.2, depth: 0.9 },
                Bubbles { rate: 7.0, band: (260.0, 800.0), gain: 0.5 },
            ],
            &[Call::Creak],
            (5.0, 15.0),
            (0.35, 0.07, 2400.0),
        ),
        HallStyle::Tomb => of(
            &[
                HEARTH[0],
                Crackle { rate: 4.0, band: (900.0, 4200.0), length: 0.006, gain: 0.44 },
                Wash { band: (120.0, 340.0), gain: 0.5, period: 8.8, depth: 0.8 },
            ],
            &[Call::Ember],
            (14.0, 34.0),
            (1.9, 0.26, 2800.0),
        ),
        // Under water.
        HallStyle::Aquarium => of(
            &[
                Wash { band: (40.0, 210.0), gain: 1.0, period: 7.0, depth: 0.4 },
                Bubbles { rate: 9.0, band: (190.0, 620.0), gain: 0.8 },
            ],
            &[],
            NONE,
            (1.3, 0.2, 3600.0),
        ),
        HallStyle::Ice => of(
            &[
                Wash { band: (300.0, 820.0), gain: 1.0, period: 6.1, depth: 0.9 },
                Wash { band: (60.0, 240.0), gain: 0.5, period: 9.0, depth: 0.5 },
            ],
            &[Call::Drip],
            (11.0, 30.0),
            (1.8, 0.25, 5600.0),
        ),
        HallStyle::Station => of(
            &[
                Hum { note: 55.0, gain: 1.0 },
                Wash { band: (70.0, 520.0), gain: 0.9, period: 11.0, depth: 0.15 },
                Wash { band: (1400.0, 3800.0), gain: 0.07, period: 11.0, depth: 0.15 },
            ],
            &[],
            NONE,
            (0.7, 0.13, 4200.0),
        ),
        // Rain on the tall window.
        HallStyle::Library => of(
            &[
                Wash { band: (500.0, 3200.0), gain: 1.0, period: 6.0, depth: 0.3 },
                Crackle { rate: 42.0, band: (1100.0, 4200.0), length: 0.003, gain: 0.7 },
                Wash { band: (60.0, 300.0), gain: 0.5, period: 8.0, depth: 0.3 },
            ],
            &[Call::Thunder],
            (30.0, 75.0),
            (0.7, 0.09, 2000.0),
        ),
        HallStyle::Jazz => {
            of(&[AIR, Hum { note: 60.0, gain: 0.3 }], &[], NONE, (0.5, 0.09, 2200.0))
        }
        // Neon, a fridge and the highway.
        HallStyle::Diner => of(
            &[
                Hum { note: 60.0, gain: 0.6 },
                AIR,
                Wash { band: (110.0, 620.0), gain: 0.7, period: 7.7, depth: 0.95 },
            ],
            &[],
            NONE,
            (0.6, 0.12, 4200.0),
        ),
        HallStyle::Treehouse => of(
            &[
                Wash { band: (700.0, 4600.0), gain: 1.0, period: 5.3, depth: 0.75 },
                Wash { band: (160.0, 600.0), gain: 0.6, period: 7.1, depth: 0.7 },
            ],
            &[Call::Bird, Call::Creak, Call::Bird],
            (4.0, 13.0),
            (0.25, 0.05, 2600.0),
        ),
        HallStyle::Metro => of(
            &[
                Wash { band: (45.0, 260.0), gain: 1.0, period: 9.0, depth: 0.4 },
                Hum { note: 100.0, gain: 0.25 },
            ],
            &[Call::Train, Call::Drip],
            (18.0, 45.0),
            (2.1, 0.28, 4000.0),
        ),
        HallStyle::Garage => of(
            &[AIR, Hum { note: 100.0, gain: 0.4 }, Crickets { gain: 0.06 }],
            &[],
            NONE,
            (0.8, 0.15, 3800.0),
        ),
        HallStyle::Longhouse => of(
            &[
                HEARTH[0],
                HEARTH[1],
                HEARTH[2],
                Wash { band: (220.0, 560.0), gain: 0.35, period: 7.0, depth: 0.9 },
            ],
            &[Call::Ember, Call::Creak],
            (8.0, 24.0),
            (0.6, 0.11, 2600.0),
        ),
        HallStyle::Mine => of(
            &[
                Wash { band: (45.0, 260.0), gain: 1.0, period: 8.5, depth: 0.5 },
                Bubbles { rate: 5.0, band: (420.0, 1200.0), gain: 0.3 },
            ],
            &[Call::Drip, Call::Drip, Call::Creak],
            (3.5, 12.0),
            (2.0, 0.28, 3000.0),
        ),
        // The fountain, and the evening.
        HallStyle::Riad => of(
            &[
                Bubbles { rate: 64.0, band: (520.0, 2100.0), gain: 1.0 },
                Wash { band: (1000.0, 5200.0), gain: 0.35, period: 2.6, depth: 0.15 },
                Crickets { gain: 0.07 },
            ],
            &[],
            NONE,
            (0.9, 0.15, 4200.0),
        ),
        // A storm on the sea.
        HallStyle::Lighthouse => of(
            &[
                Wash { band: (90.0, 700.0), gain: 1.0, period: 6.4, depth: 0.8 },
                Wash { band: (280.0, 760.0), gain: 0.7, period: 4.3, depth: 0.9 },
                Wash { band: (900.0, 5000.0), gain: 0.3, period: 5.0, depth: 0.5 },
                Crackle { rate: 40.0, band: (1300.0, 4800.0), length: 0.003, gain: 0.35 },
            ],
            &[Call::Thunder],
            (16.0, 42.0),
            (0.8, 0.14, 4600.0),
        ),
        HallStyle::Casino => of(&[AIR], &[], NONE, (0.9, 0.13, 2600.0)),
        HallStyle::Museum => of(
            &[Wash { band: (50.0, 340.0), gain: 1.0, period: 10.0, depth: 0.3 }],
            &[],
            NONE,
            (2.3, 0.26, 4000.0),
        ),
        HallStyle::Temple => of(
            &[
                Wash { band: (350.0, 4200.0), gain: 1.0, period: 3.1, depth: 0.12 },
                Bubbles { rate: 38.0, band: (380.0, 1500.0), gain: 0.5 },
                Crickets { gain: 0.05 },
            ],
            &[Call::Bird, Call::Bird, Call::Drip],
            (3.5, 11.0),
            (1.3, 0.2, 3400.0),
        ),
        HallStyle::Observatory => of(
            &[
                Wash { band: (160.0, 560.0), gain: 1.0, period: 8.0, depth: 0.8 },
                Crickets { gain: 0.1 },
            ],
            &[Call::Owl],
            (28.0, 70.0),
            (1.7, 0.22, 3600.0),
        ),
        HallStyle::Theatre => of(
            &[Wash { band: (50.0, 300.0), gain: 1.0, period: 10.0, depth: 0.3 }],
            &[Call::Creak],
            (20.0, 50.0),
            (1.6, 0.2, 2600.0),
        ),
        // Rivers of lava.
        HallStyle::Forge => of(
            &[
                Wash { band: (32.0, 170.0), gain: 1.0, period: 4.4, depth: 0.5 },
                Bubbles { rate: 4.0, band: (75.0, 210.0), gain: 0.8 },
                Crackle { rate: 5.0, band: (700.0, 3600.0), length: 0.007, gain: 0.39 },
            ],
            &[Call::Blob],
            (3.0, 9.0),
            (1.6, 0.22, 2600.0),
        ),
        // The cauldron in the hearth.
        HallStyle::Wizard => of(
            &[
                HEARTH[0],
                Bubbles { rate: 13.0, band: (170.0, 620.0), gain: 1.0 },
                Crackle { rate: 5.0, band: (900.0, 4600.0), length: 0.006, gain: 0.44 },
            ],
            &[Call::Ember, Call::Owl],
            (16.0, 40.0),
            (1.1, 0.18, 3200.0),
        ),
        // The tide in a cave.
        HallStyle::Cove => of(
            &[
                Wash { band: (80.0, 620.0), gain: 1.0, period: 6.2, depth: 0.85 },
                Wash { band: (700.0, 3800.0), gain: 0.35, period: 6.2, depth: 0.95 },
                Bubbles { rate: 10.0, band: (300.0, 1000.0), gain: 0.5 },
            ],
            &[Call::Drip, Call::Creak, Call::Drip],
            (4.0, 14.0),
            (1.8, 0.26, 3400.0),
        ),
        // Rain on the paving.
        HallStyle::Alley => of(
            &[
                Wash { band: (700.0, 5600.0), gain: 1.0, period: 5.0, depth: 0.25 },
                Crackle { rate: 60.0, band: (1200.0, 5200.0), length: 0.003, gain: 0.6 },
                Bubbles { rate: 12.0, band: (600.0, 1800.0), gain: 0.3 },
                Hum { note: 60.0, gain: 0.2 },
            ],
            &[Call::Thunder],
            (35.0, 85.0),
            (0.6, 0.1, 4000.0),
        ),
        // The wind on a mountain top, a fountain, birds.
        HallStyle::Olympus => of(
            &[
                Wash { band: (200.0, 800.0), gain: 1.0, period: 6.9, depth: 0.7 },
                Bubbles { rate: 40.0, band: (520.0, 1900.0), gain: 0.5 },
            ],
            &[Call::Bird],
            (6.0, 18.0),
            (0.8, 0.13, 5000.0),
        ),
    }
}

// --- Making it -----------------------------------------------------------------

/// Left and right.
type Stereo = [Vec<f32>; 2];

/// An even draw between 0 and 1.
fn draw(noise: &mut Noise) -> f32 {
    noise.next() * 0.5 + 0.5
}

/// A draw between `a` and `b`, as the ear spaces frequencies.
fn between((a, b): (f32, f32), noise: &mut Noise) -> f32 {
    a * (b / a).powf(draw(noise))
}

fn rms(x: &Stereo) -> f32 {
    let n = (x[0].len() + x[1].len()).max(1) as f32;
    (x.iter().flatten().map(|v| v * v).sum::<f32>() / n).sqrt()
}

/// The loudness of `x` as the ear hears it, near enough: the lows count
/// for little.
fn heard(x: &Stereo) -> f32 {
    let without_lows = |side: &Vec<f32>| {
        let mut high = Biquad::highpass(320.0);
        side.iter().map(|v| high.run(*v)).collect::<Vec<f32>>()
    };
    rms(&[without_lows(&x[0]), without_lows(&x[1])])
}

/// Adds `sound` to `out` from sample `at`, from the left (-1) to the right (1).
fn place(out: &mut Stereo, at: usize, pan: f32, sound: impl Iterator<Item = f32>) {
    let gains = [(1.0 - pan).min(1.0), (1.0 + pan).min(1.0)];
    for (i, v) in sound.enumerate() {
        let Some(l) = out[0].get_mut(at + i) else { return };
        *l += v * gains[0];
        out[1][at + i] += v * gains[1];
    }
}

/// The moments of things that happen `rate` times a second at random over
/// `n` samples.
fn moments(rate: f32, n: usize, noise: &mut Noise) -> Vec<usize> {
    let mut at = 0.0;
    let mut out = Vec::new();
    loop {
        at += -(draw(noise).max(1e-5)).ln() / rate * RATE as f32;
        if at >= n as f32 {
            return out;
        }
        out.push(at as usize);
    }
}

fn layer(layer: Layer, n: usize, seed: u32) -> Stereo {
    let mut noise = Noise::new(seed);
    let mut out: Stereo = [vec![0.0; n], vec![0.0; n]];
    let rate = RATE as f32;
    let gain = match layer {
        Layer::Wash { band, gain, period, depth } => {
            // Two swells that never fall in step, the second side a little
            // behind the first: it comes from somewhere and goes by.
            let (p0, p1) = (draw(&mut noise) * TAU, draw(&mut noise) * TAU);
            for (side, out) in out.iter_mut().enumerate() {
                let mut low = [Biquad::lowpass(band.1), Biquad::lowpass(band.1)];
                let mut high = Biquad::highpass(band.0);
                let lag = side as f32 * 0.6;
                let mut swell = 1.0;
                for (i, v) in out.iter_mut().enumerate() {
                    // (The swell is slow: worked out now and then.)
                    if i % 64 == 0 {
                        let t = i as f32 / rate * TAU;
                        let s = 0.6 * (t / period + p0 - lag).sin()
                            + 0.4 * (t / (period * 0.618) + p1 - lag).sin();
                        swell = (1.0 - depth * (0.5 - 0.5 * s)).powi(2);
                    }
                    let [a, b] = &mut low;
                    *v = high.run(b.run(a.run(noise.next()))) * swell;
                }
            }
            gain
        }
        Layer::Crackle { rate: per_second, band, length, gain } => {
            for at in moments(per_second, n, &mut noise) {
                // Most are faint; a few snap.
                let loud = draw(&mut noise).powi(2) * 0.9 + 0.05;
                let mut body = Biquad::bandpass(between(band, &mut noise), 2.0);
                let length = length * (0.5 + draw(&mut noise)) * rate;
                let pan = noise.next() * 0.7;
                let mut spark = Noise::new(at as u32 ^ seed.rotate_left(7));
                let sound = (0..(length * 6.0) as usize)
                    .map(|i| body.run(spark.next()) * (-(i as f32) / length).exp() * loud);
                place(&mut out, at, pan, sound);
            }
            gain
        }
        Layer::Bubbles { rate: per_second, band, gain } => {
            for at in moments(per_second, n, &mut noise) {
                let f = between(band, &mut noise);
                // (A small bubble is high, short and faint.)
                let length = (9.0 / f).clamp(0.004, 0.06) * (0.7 + 0.6 * draw(&mut noise));
                let loud = (0.15 + draw(&mut noise).powi(2)) * (band.0 / f).sqrt();
                let pan = noise.next() * 0.55;
                let rise = 0.25 + 0.5 * draw(&mut noise);
                let mut phase = 0.0f32;
                let sound = (0..(length * 6.0 * rate) as usize).map(move |i| {
                    let t = i as f32 / rate / length;
                    phase += TAU * f * (1.0 + rise * t * 0.25) / rate;
                    phase.sin() * (t * 12.0).min(1.0) * (-t).exp() * loud
                });
                place(&mut out, at, pan, sound);
            }
            gain
        }
        Layer::Hum { note, gain } => {
            for (side, out) in out.iter_mut().enumerate() {
                for (k, level) in [(1.0, 1.0), (2.0, 0.5), (3.0, 0.2), (4.0, 0.12), (6.0, 0.04)] {
                    // (A hair apart on each side: it fills the room.)
                    let f = note * k * (1.0 + side as f32 * 0.0011);
                    let start = draw(&mut noise) * TAU;
                    for (i, v) in out.iter_mut().enumerate() {
                        *v += ((i as f32 / rate * f).fract() * TAU + start).sin() * level;
                    }
                }
            }
            gain
        }
        Layer::Crickets { gain } => {
            // A few of them, each with its own note, place and rhythm.
            for k in 0..4 {
                let f = 3900.0 + 260.0 * k as f32 + 90.0 * noise.next();
                let pan = [-0.8, 0.7, -0.25, 0.35][k];
                let loud = [1.0, 0.7, 0.45, 0.35][k];
                let every = 0.62 + 0.17 * draw(&mut noise);
                let mut at = draw(&mut noise) * every;
                while at * rate < n as f32 {
                    // A chirp: three quick pulses.
                    let sound = (0..(0.075 * rate) as usize).map(|i| {
                        let t = i as f32 / rate;
                        let pulse = (t / 0.025 * std::f32::consts::PI).sin().powi(2);
                        (TAU * f * t).sin() * pulse * loud
                    });
                    place(&mut out, (at * rate) as usize, pan, sound);
                    at += every * (1.0 + 0.1 * noise.next());
                }
            }
            gain
        }
    };
    // (Brought to the same level first: a gain means the same for all.)
    let k = gain / rms(&out).max(1e-6);
    out.iter_mut().flatten().for_each(|v| *v *= k);
    out
}

/// The loop of a hall, its end melting into its start, left and right in turn.
fn bed(recipe: &Recipe, seed: u32) -> Vec<f32> {
    let (n, seam) = ((LOOP * RATE as f32) as usize, (SEAM * RATE as f32) as usize);
    let mut all: Stereo = [vec![0.0; n + seam], vec![0.0; n + seam]];
    for (k, l) in recipe.layers.iter().enumerate() {
        let made = layer(*l, n + seam, seed * 31 + k as u32 * 7 + 5);
        for (all, made) in all.iter_mut().zip(made) {
            all.iter_mut().zip(made).for_each(|(a, v)| *a += v);
        }
    }
    for side in &mut all {
        for i in 0..seam {
            // (Two different stretches of noise: their powers add up.)
            let k = i as f32 / seam as f32 * std::f32::consts::FRAC_PI_2;
            side[i] = side[i] * k.sin() + side[n + i] * k.cos();
        }
        side.truncate(n);
    }
    let k = recipe.loud * (LOUDNESS / heard(&all).max(1e-6)).min(LOUDEST / rms(&all).max(1e-6));
    // (A rare snap of the fire is rounded off, not clipped.)
    weave(&all, |v| (v * k / PEAK).tanh() * PEAK)
}

/// Left and right in turn, as a sound file has them.
fn weave(x: &Stereo, f: impl Fn(f32) -> f32) -> Vec<f32> {
    x[0].iter().zip(&x[1]).flat_map(|(l, r)| [f(*l), f(*r)]).collect()
}

/// `dry` as it rings in `room`: thousands of faint copies of it, sparser
/// than the ear can tell, each side its own, the later the duller. Only the
/// echo, not the knock itself.
fn ring(dry: &[f32], room: Room, seed: u32) -> Stereo {
    /// Copies a second.
    const DENSITY: f32 = 1500.0;
    let rate = RATE as f32;
    let n = dry.len() + (room.ring * rate) as usize;
    let mut noise = Noise::new(seed ^ 0x51ed_270b);
    let first = room.wet * (13.8 / (DENSITY * room.ring)).sqrt();
    [0, 1].map(|_| {
        // (Early, middle and late, each through a duller filter.)
        let mut parts = [vec![0.0f32; n], vec![0.0f32; n], vec![0.0f32; n]];
        for at in moments(DENSITY, (room.ring * rate) as usize, &mut noise) {
            let t = at as f32 / rate;
            // The walls are a few metres away: nothing before that.
            if t < 0.011 {
                continue;
            }
            let along = t / room.ring;
            let gain = first * 10f32.powf(-3.0 * along) * noise.next().signum();
            let part = &mut parts[(along * 6.0).min(2.0) as usize];
            for (o, v) in part[at..].iter_mut().zip(dry) {
                *o += v * gain;
            }
        }
        let mut out = vec![0.0f32; n];
        for (k, part) in parts.iter().enumerate() {
            let mut dull = Biquad::lowpass(room.bright / (1.0 + 0.8 * k as f32));
            for (o, v) in out.iter_mut().zip(part) {
                *o += dull.run(*v);
            }
        }
        out
    })
}

/// A call as it is heard in the hall: itself and its echo.
fn call(kind: Call, room: Room, seed: u32) -> Vec<f32> {
    let rate = RATE as f32;
    let mut noise = Noise::new(seed * 977 + kind as u32 * 131 + 3);
    let mut out = vec![0.0f32; 0];
    // How loud it is at its loudest, and how much of it is echo (things far
    // away are mostly echo).
    let (loud, far) = match kind {
        Call::Drip => {
            let f = 850.0 + 500.0 * draw(&mut noise);
            let mut phase = 0.0f32;
            out.extend((0..(0.09 * rate) as usize).map(|i| {
                let t = i as f32 / rate;
                phase += TAU * f * (1.0 + 5.0 * t) / rate;
                phase.sin() * (t / 0.002).min(1.0) * (-t / 0.016).exp()
            }));
            (0.13, 2.6)
        }
        Call::Creak => {
            // Wood that sticks and slips: a run of small jerks, faster and
            // slower, through the plank's own notes.
            let length = 0.7 + 0.7 * draw(&mut noise);
            let pace = 34.0 + 30.0 * draw(&mut noise);
            let bend = 0.5 + 0.5 * draw(&mut noise);
            let mut plank = [(310.0, 9.0), (640.0, 11.0), (1150.0, 9.0), (1900.0, 7.0)]
                .map(|(f, q): (f32, f32)| Biquad::bandpass(f * (1.0 + 0.15 * noise.next()), q));
            let mut phase = 0.0f32;
            out.extend((0..(length * rate) as usize).map(|i| {
                let t = i as f32 / rate / length;
                phase += pace * (1.0 + bend * (t * 3.1).sin()) * (1.0 + 0.5 * noise.next()) / rate;
                let jerk = if phase >= 1.0 {
                    phase -= 1.0;
                    0.6 + 0.4 * noise.next()
                } else {
                    0.0
                };
                let body: f32 =
                    plank.iter_mut().zip([1.0, 0.8, 0.5, 0.25]).map(|(b, g)| b.run(jerk) * g).sum();
                body * (t * std::f32::consts::PI).sin().max(0.0).powf(0.7)
            }));
            (0.07, 1.2)
        }
        Call::Bird => {
            // A short phrase: a note or two, said again.
            let (base, notes) = (2500.0 + 1300.0 * draw(&mut noise), 2 + (seed % 3) as usize);
            let (slide, step) = (0.22 * noise.next(), 0.12 * noise.next());
            let mut at = 0.0f32;
            for k in 0..notes {
                let length = 0.07 + 0.07 * draw(&mut noise);
                let f = base * (1.0 + step * k as f32);
                let start = (at * rate) as usize;
                let n = (length * rate) as usize;
                out.resize(start + n, 0.0);
                let mut phase = 0.0f32;
                for i in 0..n {
                    let t = i as f32 / n as f32;
                    phase += TAU * f * (1.0 + slide * t + 0.03 * (t * 40.0).sin()) / rate;
                    out[start + i] += phase.sin() * (t * std::f32::consts::PI).sin().powi(2);
                }
                at += length + 0.05 + 0.06 * draw(&mut noise);
            }
            (0.045, 3.0)
        }
        Call::Owl => {
            let f = 330.0 + 50.0 * draw(&mut noise);
            for (at, length) in [(0.0f32, 0.34f32), (0.62, 0.16), (0.86, 0.5)] {
                let (start, n) = ((at * rate) as usize, (length * rate) as usize);
                out.resize(start + n, 0.0);
                let mut phase = 0.0f32;
                for i in 0..n {
                    let t = i as f32 / n as f32;
                    phase += TAU * f * (1.0 + 0.05 * (t * 3.0).sin() - 0.04 * t) / rate;
                    let breath = (t * std::f32::consts::PI).sin().powf(0.8);
                    out[start + i] += (phase.sin() + 0.12 * (2.0 * phase).sin()) * breath;
                }
            }
            (0.04, 3.0)
        }
        Call::Thunder | Call::Train => {
            let thunder = kind == Call::Thunder;
            let length = if thunder { 5.5 } else { 7.5 };
            let mut low = [(); 2].map(|_| Biquad::lowpass(if thunder { 110.0 } else { 85.0 }));
            let mut high = Biquad::highpass(28.0);
            // Thunder rolls: a few swells, each at its own moment.
            let rolls: Vec<(f32, f32)> = (0..5)
                .map(|k| (0.1 + 0.15 * k as f32 * draw(&mut noise), draw(&mut noise)))
                .collect();
            let mut wheels = 0.0f32;
            out.extend((0..(length * rate) as usize).map(|i| {
                let t = i as f32 / rate / length;
                let [a, b] = &mut low;
                let rumble = high.run(b.run(a.run(noise.next())));
                if thunder {
                    let swell: f32 = rolls
                        .iter()
                        .map(|(at, g)| {
                            let d = t - at;
                            if d < 0.0 { 0.0 } else { (d * 40.0).min(1.0) * (-d * 7.0).exp() * g }
                        })
                        .sum();
                    rumble * swell * (1.0 - t)
                } else {
                    wheels += 2.6 / rate;
                    let beat = 0.75 + 0.25 * (wheels * TAU).sin();
                    rumble * beat * (t * std::f32::consts::PI).sin().powi(2)
                }
            }));
            (0.16, 0.5)
        }
        Call::Blob => {
            let f = 62.0 + 60.0 * draw(&mut noise);
            let mut phase = 0.0f32;
            let mut low = Biquad::lowpass(420.0);
            out.extend((0..(0.5 * rate) as usize).map(|i| {
                let t = i as f32 / rate;
                phase += TAU * f * (1.0 + 2.2 * t) / rate;
                let skin = low.run(noise.next()) * (-t / 0.03).exp();
                (phase.sin() * (-t / 0.11).exp() + skin) * (t / 0.006).min(1.0)
            }));
            (0.16, 1.0)
        }
        Call::Ember => {
            // A snap, and a handful of small ones after it.
            out.resize((0.5 * rate) as usize, 0.0);
            let mut at = 0.0f32;
            let mut level = 1.0f32;
            for _ in 0..(4 + seed as usize % 5) {
                let mut body = Biquad::bandpass(between((900.0, 3600.0), &mut noise), 1.8);
                let start = (at * rate) as usize;
                for (i, o) in out.iter_mut().skip(start).take((0.05 * rate) as usize).enumerate() {
                    *o += body.run(noise.next()) * (-(i as f32) / (0.005 * rate)).exp() * level;
                }
                at += 0.02 + 0.09 * draw(&mut noise);
                level *= 0.5 + 0.35 * draw(&mut noise);
            }
            (0.11, 1.0)
        }
    };
    let peak = out.iter().fold(0.0f32, |m, v| m.max(v.abs())).max(1e-6);
    out.iter_mut().for_each(|v| *v *= loud / peak);
    // (A long rumble has no use for a room of its own.)
    if out.len() > 3 * RATE as usize {
        let both = [out.clone(), out];
        return weave(&both, |v| v);
    }
    let wet = Room { wet: (room.wet * far).min(0.9), ..room };
    let mut both = ring(&out, wet, seed);
    let pan = noise.next() * 0.7;
    place(&mut both, 0, pan, out.into_iter());
    weave(&both, |v| v.clamp(-1.0, 1.0))
}

/// The knocks that echo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Knock {
    Cue,
    Ball,
    Cushion,
    Pocket,
}

impl Knock {
    const ALL: [Knock; 4] = [Knock::Cue, Knock::Ball, Knock::Cushion, Knock::Pocket];
}

/// The echo of a knock in `room`, beside the knock played at full volume.
fn echo(knock: Knock, room: Room) -> Vec<f32> {
    let (recipe, hardness) = match knock {
        Knock::Cue => (&CUE, 0.6),
        Knock::Ball => (&BALL, 0.7),
        Knock::Cushion => (&CUSHION, 0.6),
        Knock::Pocket => (&LINER, 0.7),
    };
    let mut dry = impact(5 + knock as u32, recipe, hardness, 1);
    // (The knock itself: the rest is its own small room.)
    dry.truncate((0.045 * RATE as f32) as usize);
    weave(&ring(&dry, room, knock as u32 * 17 + 1), |v| v.clamp(-1.0, 1.0))
}

/// Balls rolling on the cloth: a soft, low rush, the same all along.
fn rolling_sound() -> Vec<f32> {
    let recipe = Recipe {
        layers: &[
            Layer::Wash { band: (90.0, 340.0), gain: 1.0, period: 0.31, depth: 0.22 },
            Layer::Wash { band: (340.0, 1500.0), gain: 0.28, period: 0.23, depth: 0.25 },
        ],
        loud: 1.0,
        calls: &[],
        wait: (0.0, 0.0),
        room: Room { ring: 0.0, wet: 0.0, bright: 0.0 },
    };
    let mut all = bed(&recipe, 77);
    // (A shorter loop than a hall's does.)
    let (n, seam) = (6 * RATE as usize, RATE as usize / 2);
    for i in 0..seam {
        let k = i as f32 / seam as f32 * std::f32::consts::FRAC_PI_2;
        for side in 0..2 {
            all[2 * i + side] = all[2 * i + side] * k.sin() + all[2 * (n + i) + side] * k.cos();
        }
    }
    all.truncate(2 * n);
    all
}

// --- Playing it ----------------------------------------------------------------

/// A sound made off the main thread: the file the mixer reads, and the
/// samples while a video is recorded.
struct Cut {
    file: Vec<u8>,
    pcm: Vec<f32>,
}

impl Cut {
    fn new(samples: Vec<f32>) -> Cut {
        let file = wav(&samples, 2);
        Cut { file, pcm: if crate::record::hears() { samples } else { Vec::new() } }
    }
}

enum Part {
    Bed,
    Call,
    Echo(Knock),
}

/// A sound the mixer has (left and right).
struct Ready {
    sound: Sound,
    pcm: Vec<f32>,
}

impl Ready {
    async fn load(cut: Cut) -> Option<Ready> {
        let sound = load_sound_from_bytes(&cut.file).await.ok()?;
        Some(Ready { sound, pcm: cut.pcm })
    }

    fn once(&self, volume: f32) {
        play_sound(&self.sound, PlaySoundParams { looped: false, volume });
        crate::record::hear(&self.pcm, 2, [volume; 2]);
    }
}

/// A sound that goes round and round, at a volume that changes.
struct Loop {
    ready: Ready,
    /// The volume the mixer has (none: not playing).
    playing: Option<f32>,
    /// Where a recording is in it (samples).
    at: usize,
}

impl Loop {
    fn new(ready: Ready) -> Loop {
        Loop { ready, playing: None, at: 0 }
    }

    fn set(&mut self, volume: f32, dt: f32) {
        match self.playing {
            None if volume > 0.0005 => {
                play_sound(&self.ready.sound, PlaySoundParams { looped: true, volume });
                self.playing = Some(volume);
            }
            Some(_) if volume <= 0.0005 => {
                stop_sound(&self.ready.sound);
                self.playing = None;
            }
            // (Told only what the ear could notice.)
            Some(was) if (volume - was).abs() > 0.01 * was.max(0.02) => {
                set_sound_volume(&self.ready.sound, volume);
                self.playing = Some(volume);
            }
            _ => {}
        }
        if let Some(v) = self.playing
            && !self.ready.pcm.is_empty()
        {
            let pcm = &self.ready.pcm;
            let n = 2 * (dt * RATE as f32).round() as usize;
            let chunk: Vec<f32> = (0..n).map(|i| pcm[(self.at + i) % pcm.len()]).collect();
            self.at = (self.at + n) % pcm.len();
            crate::record::hear(&chunk, 2, [v; 2]);
        }
    }
}

impl Drop for Loop {
    fn drop(&mut self) {
        // (A sound let go of stops by itself.)
        self.playing = None;
    }
}

/// A hall as it is heard.
struct Hall {
    style: HallStyle,
    bed: Option<Loop>,
    calls: Vec<Ready>,
    echoes: Vec<(Knock, Ready)>,
    /// What is made and not yet given to the mixer: one a frame, so that no
    /// frame waits for all of them.
    waiting: Cuts,
    /// How much of the bed is heard (0 to 1).
    level: f32,
    /// Seconds until the next call, and the last one played.
    next_call: f32,
    last: usize,
}

/// Everything a hall is heard with.
type Cuts = Vec<(Part, Cut)>;

fn make(style: HallStyle) -> Cuts {
    let recipe = recipe(style);
    let mut out = vec![(Part::Bed, Cut::new(bed(&recipe, style as u32 + 1)))];
    // (Each call in a few versions: no two in a row are the same.)
    for (k, kind) in recipe.calls.iter().enumerate() {
        for version in 0..3 {
            let seed = k as u32 * 10 + version + 1;
            out.push((Part::Call, Cut::new(call(*kind, recipe.room, seed))));
        }
    }
    for knock in Knock::ALL {
        out.push((Part::Echo(knock), Cut::new(echo(knock, recipe.room))));
    }
    out.reverse();
    out
}

/// The hall heard round the table, and the balls rolling on it.
#[derive(Default)]
pub struct Ambience {
    hall: Option<Hall>,
    work: Option<(HallStyle, JoinHandle<Cuts>)>,
    rolling: Option<Loop>,
    roll_work: Option<JoinHandle<Cut>>,
    roll_asked: bool,
    /// How loud the balls roll now (it follows them, a little behind).
    roll: f32,
    noise: Option<Noise>,
}

impl Ambience {
    /// Plays a frame: the sound of `hall` at `bed` while it is `heard` (the
    /// room falls silent when it no longer is), and the balls `rolling` (the
    /// speeds of all of them, added up, m/s) at `volume`; both from 0 to 1,
    /// as the ear hears them. A hall not heard yet is made ready all the
    /// same: giving it to the mixer takes a frame or two, better spent in
    /// the menu than as a game starts.
    pub async fn update(
        &mut self,
        dt: f32,
        hall: Option<HallStyle>,
        heard: bool,
        bed: f32,
        rolling: f32,
        volume: f32,
    ) {
        let wanted = hall.filter(|_| volume > 0.0);
        // The hall heard until now fades before another is.
        if let Some(h) = self.hall.as_mut() {
            let on = heard && wanted == Some(h.style);
            let to = if on { 1.0 } else { 0.0 };
            h.level += (to - h.level).clamp(-dt / FADE, dt / FADE);
            let loud = h.level * h.level * (3.0 - 2.0 * h.level) * bed;
            if let Some(b) = h.bed.as_mut() {
                b.set(loud, dt);
            }
            if let Some((part, cut)) = h.waiting.pop()
                && let Some(ready) = Ready::load(cut).await
            {
                match part {
                    Part::Bed => h.bed = Some(Loop::new(ready)),
                    Part::Call => h.calls.push(ready),
                    Part::Echo(knock) => h.echoes.push((knock, ready)),
                }
            }
            if on && !h.calls.is_empty() {
                h.next_call -= dt;
                if h.next_call <= 0.0 {
                    let noise = self.noise.get_or_insert_with(|| Noise::new(0x2545_f491));
                    let wait = recipe(h.style).wait;
                    h.next_call = wait.0 + (wait.1 - wait.0) * draw(noise);
                    // (Any but the last one.)
                    let n = h.calls.len();
                    let step = 1 + (draw(noise) * (n - 1) as f32) as usize;
                    h.last = (h.last + step.min(n.max(2) - 1)) % n;
                    if loud > 0.001 {
                        // (A call is beside its bed, as the hall has it.)
                        h.calls[h.last].once(loud * (0.6 + 0.4 * draw(noise)));
                    }
                }
            }
            // Between games a hall's sounds stay; another one takes their
            // place.
            if wanted.is_some_and(|w| w != h.style) && h.level <= 0.0 {
                self.hall = None;
            }
        }
        if self.hall.is_none()
            && self.work.is_none()
            && let Some(style) = wanted
        {
            let made = std::thread::Builder::new().spawn(move || make(style));
            self.work = made.ok().map(|t| (style, t));
        }
        if self.hall.is_none()
            && let Some((style, thread)) = finished(&mut self.work, |w| &w.1)
        {
            self.hall = Some(Hall {
                style,
                bed: None,
                calls: Vec::new(),
                echoes: Vec::new(),
                waiting: thread.join().unwrap_or_default(),
                level: 0.0,
                next_call: recipe(style).wait.0 * 0.7,
                last: 0,
            });
        }
        // The balls: made the first time some roll.
        if rolling > 0.0 && volume > 0.0 && !self.roll_asked {
            self.roll_asked = true;
            self.roll_work = std::thread::Builder::new().spawn(|| Cut::new(rolling_sound())).ok();
        }
        if let Some(thread) = finished(&mut self.roll_work, |w| w)
            && let Ok(cut) = thread.join()
        {
            self.rolling = Ready::load(cut).await.map(Loop::new);
        }
        let to = roll_gain(rolling);
        self.roll += (to - self.roll) * (1.0 - (-dt * 14.0).exp());
        if to == 0.0 && self.roll < 0.004 {
            self.roll = 0.0;
        }
        if let Some(r) = self.rolling.as_mut() {
            r.set(self.roll * volume, dt);
        }
    }

    /// Nothing is heard (the game is off the screen): at once.
    pub fn hush(&mut self) {
        self.roll = 0.0;
        for l in self.hall.iter_mut().filter_map(|h| h.bed.as_mut()).chain(&mut self.rolling) {
            l.set(0.0, 0.0);
        }
        if let Some(h) = self.hall.as_mut() {
            h.level = 0.0;
        }
    }

    /// The echo of a knock played at `volume`, in the hall heard now.
    pub fn echo(&self, knock: Knock, volume: f32) {
        let Some(h) = &self.hall else { return };
        if let Some((_, ready)) = h.echoes.iter().find(|(k, _)| *k == knock)
            && volume * h.level > 0.02
        {
            ready.once(volume * h.level);
        }
    }
}

/// The thread's work, once it is done (a recording waits for it: the same
/// video every time).
fn finished<T, R>(work: &mut Option<T>, thread: impl Fn(&T) -> &JoinHandle<R>) -> Option<T> {
    let done = work.as_ref().is_some_and(|w| thread(w).is_finished() || crate::record::hears());
    if done { work.take() } else { None }
}

/// How loud balls rolling are, by their speeds added up (m/s): one rolling
/// slowly is barely there, a break is a soft rush under the knocks.
fn roll_gain(speeds: f32) -> f32 {
    if speeds < 0.03 { 0.0 } else { 0.4 * (speeds / 9.0).min(1.0).sqrt() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every hall, from the shop's own list.
    fn halls() -> Vec<HallStyle> {
        let all: Vec<HallStyle> = snook_legend_proto::shop::ITEMS
            .iter()
            .filter_map(|i| match i.look {
                snook_legend_proto::shop::Look::Hall(style) => Some(style),
                _ => None,
            })
            .collect();
        assert!(all.len() >= 30);
        all
    }

    #[test]
    fn every_hall_makes_a_loop_without_a_seam() {
        // (A few kinds of them: each takes a while to make.)
        for style in [HallStyle::Lodge, HallStyle::Riad, HallStyle::Station, HallStyle::Forge] {
            let bed = bed(&recipe(style), 3);
            assert_eq!(bed.len(), 2 * (LOOP * RATE as f32) as usize);
            assert!(bed.iter().all(|v| v.is_finite() && v.abs() <= 1.0), "{style:?}");
            let level = (bed.iter().map(|v| v * v).sum::<f32>() / bed.len() as f32).sqrt();
            assert!((0.02..LOUDEST * 1.05).contains(&level), "{style:?}: {level}");
            // No click where it goes round: the step there is like the others.
            let step = |i: usize, j: usize| (bed[2 * i] - bed[2 * j]).abs();
            let n = bed.len() / 2;
            let usual = (1..n).map(|i| step(i, i - 1)).fold(0.0, f32::max);
            assert!(step(0, n - 1) <= usual, "{style:?}");
        }
    }

    #[test]
    fn rooms_ring_as_long_as_they_say() {
        for style in halls() {
            let r = recipe(style);
            assert!(!r.layers.is_empty() && r.wait.0 < r.wait.1, "{style:?}");
            assert!((0.2..3.0).contains(&r.room.ring) && r.room.wet < 0.35, "{style:?}");
        }
        let energy = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>();
        let castle = echo(Knock::Ball, recipe(HallStyle::Castle).room);
        let beach = echo(Knock::Ball, recipe(HallStyle::Beach).room);
        assert!(castle.len() > 4 * beach.len());
        assert!(energy(&castle) > 4.0 * energy(&beach), "stone rings, a deck doesn't");
        // It dies away.
        let (head, tail) = castle.split_at(castle.len() / 2);
        assert!(energy(tail) < 0.05 * energy(head));
    }

    #[test]
    fn calls_are_soft_and_end_in_silence() {
        for kind in [
            Call::Drip,
            Call::Creak,
            Call::Bird,
            Call::Owl,
            Call::Thunder,
            Call::Train,
            Call::Blob,
            Call::Ember,
        ] {
            for seed in 1..=3 {
                let s = call(kind, recipe(HallStyle::Mine).room, seed);
                let peak = s.iter().fold(0.0f32, |m, v| m.max(v.abs()));
                assert!((0.02..0.35).contains(&peak), "{kind:?}: {peak}");
                let end = &s[s.len() - 200..];
                assert!(end.iter().all(|v| v.abs() < 0.01), "{kind:?} is cut off");
            }
        }
    }

    #[test]
    fn faster_balls_are_louder() {
        assert_eq!(roll_gain(0.0), 0.0);
        assert!(roll_gain(0.3) < roll_gain(2.0) && roll_gain(2.0) < roll_gain(20.0));
        assert!(roll_gain(200.0) <= 1.0);
    }

    /// To listen to them: every hall for twenty seconds, its calls come
    /// sooner than in the game, and three knocks with their echo at the end,
    /// into the folder $HALLS_OUT.
    ///
    ///     HALLS_OUT=/tmp/halls cargo test -p snook-legend -- --ignored halls_to_listen_to
    #[test]
    #[ignore = "writes files to listen to"]
    fn halls_to_listen_to() {
        let out = std::path::PathBuf::from(std::env::var("HALLS_OUT").expect("HALLS_OUT"));
        std::fs::create_dir_all(&out).unwrap();
        for style in halls() {
            let started = std::time::Instant::now();
            let r = recipe(style);
            let bed = bed(&r, style as u32 + 1);
            let n = 20 * RATE as usize;
            let mut all: Vec<f32> = (0..2 * n).map(|i| bed[i % bed.len()]).collect();
            let mut add = |at: f32, sound: &[f32], gain: f32| {
                let from = 2 * (at * RATE as f32) as usize;
                for (o, v) in all.iter_mut().skip(from).zip(sound) {
                    *o += v * gain;
                }
            };
            for k in 0..r.calls.len().min(3) {
                add(3.0 + 4.0 * k as f32, &call(r.calls[k], r.room, k as u32 * 10 + 1), 1.0);
            }
            for (k, knock) in [Knock::Cue, Knock::Ball, Knock::Pocket].into_iter().enumerate() {
                let recipe = [&CUE, &BALL, &LINER][k];
                let dry = impact(5 + knock as u32, recipe, 0.6, 1);
                let dry: Vec<f32> = dry.iter().flat_map(|v| [*v, *v]).collect();
                add(16.0 + 1.0 * k as f32, &dry, 0.5);
                add(16.0 + 1.0 * k as f32, &echo(knock, r.room), 0.5);
            }
            // (As loud as the bed is beside the knocks in the game.)
            std::fs::write(out.join(format!("{style:?}.wav")), wav(&all, 2)).unwrap();
            println!("{style:?}: {} ms", started.elapsed().as_millis());
        }
    }
}
