//! Development aid: records the game into a video, frame by frame
//! (`SNOOK_LEGEND_RECORD=<file.mp4>`, see `tools/video.py`).
//!
//! Every frame moves the game's clock on by exactly 1/60 s, however long it
//! took to draw (Mesa's software renderer under Xvfb draws a few a second),
//! and its pixels go to `ffmpeg` through a pipe: a smooth 60 fps video of
//! what a player would see, without a picture per frame on the disk.
//!
//! - `SNOOK_LEGEND_RECORD_FRAMES=<n>`: how many frames (600 by default);
//!   then the game quits.
//! - `SNOOK_LEGEND_RECORD_FROM=<n>`: frames played (on the same clock)
//!   before the recording starts.
//! - `SNOOK_LEGEND_DIRECTOR=<file>`: a script that directs it (the camera
//!   of each frame, slow motion, a lens with depth of field and motion
//!   blur, a table laid out by hand): see `director.rs`.
//!
//! The file is H.264 of a high quality (4:4:4, nearly lossless), meant to be
//! cut and encoded again; the game's sounds, mixed at the frames they were
//! played, go beside it in a WAV file of the same name. Release builds
//! ignore all of it.

use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use macroquad::miniquad::date;

use crate::director::Director;
use crate::gfx::SceneCamera;

/// Frames a second of the video, unless the director says otherwise.
const FPS: f64 = 60.0;

/// What the recording hears: where the video is now (s, None before its
/// first frame), how fast the game runs in it (1: real time) and how much
/// slow motion lowers a sound, and the sounds mixed since (mono, at the
/// rate of the game's sounds).
struct Heard {
    at: Option<f64>,
    speed: f32,
    pitch: f32,
    mix: Vec<f32>,
}

static HEARD: Mutex<Heard> =
    Mutex::new(Heard { at: None, speed: 1.0, pitch: 0.0, mix: Vec::new() });

/// Whether a script directs the recording (see `director.rs`).
pub fn directed() -> bool {
    hears() && crate::dev::var("SNOOK_LEGEND_DIRECTOR").is_some_and(|p| !p.is_empty())
}

/// Whether the sounds are recorded (a recording was asked for).
pub fn hears() -> bool {
    crate::dev::var("SNOOK_LEGEND_RECORD").is_some_and(|p| !p.is_empty())
}

/// A sound the game plays now, at `volume`: mixed into the recording's
/// sound when one is going on. In slow motion it is lowered (and lasts
/// longer), as a film's sound is.
pub fn hear(samples: &[f32], volume: f32) {
    // (No samples are kept unless a recording was asked for.)
    if samples.is_empty() {
        return;
    }
    let mut heard = HEARD.lock().unwrap_or_else(|e| e.into_inner());
    let Some(at) = heard.at else { return };
    let at = (at * crate::audio::RATE as f64).round().max(0.0) as usize;
    // How much slower the sound plays (1: as it is).
    let rate = if heard.speed < 0.999 && heard.pitch > 0.0 {
        heard.speed.max(0.01).powf(heard.pitch).clamp(0.05, 1.0)
    } else {
        1.0
    };
    let len = (samples.len() as f32 / rate) as usize;
    if heard.mix.len() < at + len {
        heard.mix.resize(at + len, 0.0);
    }
    for (i, out) in heard.mix[at..at + len].iter_mut().enumerate() {
        let p = i as f32 * rate;
        let (j, f) = (p as usize, p.fract());
        let a = samples.get(j).copied().unwrap_or(0.0);
        let b = samples.get(j + 1).copied().unwrap_or(0.0);
        *out += (a + (b - a) * f) * volume;
    }
}

pub struct Recorder {
    path: String,
    ffmpeg: Option<Child>,
    size: (u16, u16),
    from: u32,
    frames: u32,
    /// Frames drawn since the clock was taken over, before the recording.
    drawn: u32,
    /// The clock now (taken over when the recorder was made).
    clock: f64,
    /// The clock when it was taken over.
    start: f64,
    /// Frames a second of the video.
    fps: f64,
    director: Option<Director>,
    /// Frames of the video finished, and the pictures of the next one
    /// drawn so far.
    out: u32,
    k: u32,
    /// The pictures of this frame of the video, summed in linear light.
    sum: Vec<u32>,
    to_linear: Vec<u32>,
    to_srgb: Vec<u8>,
    /// This frame's picture was taken already (before the interface).
    taken: bool,
    log: Option<std::io::BufWriter<std::fs::File>>,
    over: bool,
}

impl Recorder {
    /// A recorder if `SNOOK_LEGEND_RECORD` asks for one; from now on the
    /// clock only moves with [`Recorder::advance`].
    pub fn from_env() -> Option<Recorder> {
        let path = crate::dev::var("SNOOK_LEGEND_RECORD").filter(|p| !p.is_empty())?;
        let number =
            |name, default| crate::dev::var(name).and_then(|v| v.parse().ok()).unwrap_or(default);
        let start = date::now();
        date::set_fixed(Some(start));
        let director = Director::from_env();
        let mut frames = number("SNOOK_LEGEND_RECORD_FRAMES", 600).max(1);
        if let Some(d) = director.as_ref().filter(|d| !d.rows.is_empty()) {
            frames = d.rows.len() as u32;
        }
        let log = director.as_ref().and_then(|d| d.log.as_ref()).and_then(|p| {
            std::fs::File::create(p)
                .map_err(|e| eprintln!("recording: the log was not opened ({e})"))
                .ok()
                .map(std::io::BufWriter::new)
        });
        {
            let mut heard = HEARD.lock().unwrap_or_else(|e| e.into_inner());
            heard.pitch = director.as_ref().map_or(0.0, |d| d.pitch);
        }
        // sRGB to linear light and back (a gamma of 2.2 is near enough).
        let to_linear =
            (0..256).map(|v| ((v as f64 / 255.0).powf(2.2) * 65535.0).round() as u32).collect();
        let to_srgb = (0..4096)
            .map(|v| (((v as f64 + 0.5) / 4096.0).powf(1.0 / 2.2) * 255.0).round() as u8)
            .collect();
        let mut r = Recorder {
            path,
            ffmpeg: None,
            size: (0, 0),
            from: number("SNOOK_LEGEND_RECORD_FROM", 0),
            frames,
            drawn: 0,
            clock: start,
            start,
            fps: director.as_ref().and_then(|d| d.fps).unwrap_or(FPS),
            director,
            out: 0,
            k: 0,
            sum: Vec::new(),
            to_linear,
            to_srgb,
            taken: false,
            log,
            over: false,
        };
        if let Some(log) = r.log.as_mut() {
            let _ = writeln!(
                log,
                "H table_height {} ball_radius {}",
                crate::coords::TABLE_HEIGHT,
                snook_legend_core::TableSpec::default().ball_radius
            );
        }
        r.tell_sound();
        Some(r)
    }

    fn recording(&self) -> bool {
        self.drawn >= self.from
    }

    fn sub(&self) -> u32 {
        self.director.as_ref().map_or(1, |d| d.sub.max(1))
    }

    fn dry(&self) -> bool {
        self.director.as_ref().is_some_and(|d| d.dry)
    }

    /// The table is filmed without the interface over it.
    pub fn clean(&self) -> bool {
        self.director.as_ref().is_some_and(|d| d.clean)
    }

    /// Nothing of the 3D scene needs drawing this frame (it is not filmed).
    pub fn skip_scene(&self) -> bool {
        self.director.is_some() && (self.dry() || !self.recording())
    }

    pub fn hide_cue(&self) -> bool {
        self.director.as_ref().is_some_and(|d| d.hide_cue)
    }

    pub fn hide_guides(&self) -> bool {
        self.director.as_ref().is_some_and(|d| d.hide_guides)
    }

    /// The table the script lays out, if it does.
    pub fn layout(&self) -> Option<&crate::director::Layout> {
        self.director.as_ref().and_then(|d| d.table.as_ref())
    }

    /// The game's time this frame of the video takes (s).
    fn frame_dt(&self) -> f64 {
        match self.director.as_ref().filter(|_| self.recording()) {
            Some(d) if !d.rows.is_empty() => {
                d.rows[(self.out as usize).min(d.rows.len() - 1)].dt.max(0.0)
            }
            _ => 1.0 / self.fps,
        }
    }

    /// The script's camera for the picture about to be drawn, if it has one.
    pub fn camera(&self) -> Option<SceneCamera> {
        let d = self.director.as_ref()?;
        let n = d.sub.max(1);
        let open = if n > 1 { d.shutter as f64 * self.k as f64 / n as f64 } else { 0.0 };
        let at = if self.recording() { self.out as f64 + open } else { 0.0 };
        d.camera(at, self.k, n, self.out)
    }

    /// Where every ball is and what the game just sounded (before the
    /// sounds are played), for the log.
    pub fn log(&mut self, m: &crate::game::Match) {
        if self.k != 0 || !(self.recording() || self.dry()) {
            // (Only the events between frames of the video.)
            if self.log.is_some() && !m.sounds.is_empty() {
                self.log_sounds(m);
            }
            return;
        }
        let (video, game) = (self.video_time(), self.clock - self.start);
        let Some(log) = self.log.as_mut() else { return };
        let phase = match &m.phase {
            crate::game::Phase::Turn { .. } => "turn",
            crate::game::Phase::Simulating(_) => "sim",
            crate::game::Phase::Settling(_) => "settle",
            crate::game::Phase::Pause(_) => "pause",
            crate::game::Phase::GameOver => "over",
        };
        let _ = write!(
            log,
            "F {} {:.5} {:.5} {} {:.5} {:.3} {}",
            self.out, video, game, phase, m.aim.yaw, m.aim.power, m.aim.charging as u8
        );
        for b in m.balls() {
            let s = match b.status {
                snook_legend_core::BallStatus::InPlay => 'p',
                snook_legend_core::BallStatus::Pocketed(_) => 'x',
                snook_legend_core::BallStatus::OffTable => 'o',
            };
            let _ = write!(
                log,
                " {}:{:.4}:{:.4}:{:.4}:{}",
                b.id.0, b.position.x, b.position.y, b.position.z, s
            );
        }
        let _ = writeln!(log);
        self.log_sounds(m);
    }

    fn log_sounds(&mut self, m: &crate::game::Match) {
        let (video, game) = (self.video_time(), self.clock - self.start);
        let Some(log) = self.log.as_mut() else { return };
        for s in &m.sounds {
            let _ = writeln!(log, "E {:.5} {:.5} {:?} {:.3}", video, game, s.kind, s.speed);
        }
    }

    /// Where the video is (s), with the pictures of the frame being drawn.
    fn video_time(&self) -> f64 {
        (self.out as f64 + self.k as f64 / self.sub() as f64) / self.fps
    }

    fn tell_sound(&self) {
        let mut heard = HEARD.lock().unwrap_or_else(|e| e.into_inner());
        heard.at = (self.recording() && !self.over).then(|| self.video_time());
        heard.speed = (self.frame_dt() * self.fps) as f32;
    }

    /// Takes the picture on the screen now for the video: called before
    /// the interface is drawn for a clean picture, or once the frame is
    /// drawn (a picture taken already is not taken twice).
    pub fn capture(&mut self) {
        if self.taken || self.over || !self.recording() || self.dry() {
            return;
        }
        self.taken = true;
        let image = macroquad::texture::get_screen_data();
        let size = (image.width, image.height);
        if self.ffmpeg.is_none() {
            match ffmpeg(&self.path, size, self.fps) {
                Ok(child) => {
                    self.ffmpeg = Some(child);
                    self.size = size;
                }
                Err(e) => {
                    eprintln!("recording: ffmpeg did not start ({e})");
                    self.over = true;
                    return;
                }
            }
        }
        if size != self.size {
            eprintln!("recording: the window changed size, stopped");
            self.over = true;
            return;
        }
        let n = self.sub();
        let written = if n == 1 {
            self.write(&image.bytes)
        } else {
            // One more picture of this frame, in linear light.
            let pixels = size.0 as usize * size.1 as usize;
            if self.sum.len() != pixels * 3 {
                self.sum = vec![0; pixels * 3];
            }
            for (sum, px) in self.sum.chunks_exact_mut(3).zip(image.bytes.chunks_exact(4)) {
                sum[0] += self.to_linear[px[0] as usize];
                sum[1] += self.to_linear[px[1] as usize];
                sum[2] += self.to_linear[px[2] as usize];
            }
            if self.k + 1 < n {
                true
            } else {
                let mut bytes = vec![255u8; pixels * 4];
                let scale = n * 16;
                for (sum, px) in self.sum.chunks_exact_mut(3).zip(bytes.chunks_exact_mut(4)) {
                    px[0] = self.to_srgb[((sum[0] / scale) as usize).min(4095)];
                    px[1] = self.to_srgb[((sum[1] / scale) as usize).min(4095)];
                    px[2] = self.to_srgb[((sum[2] / scale) as usize).min(4095)];
                    sum.fill(0);
                }
                self.write(&bytes)
            }
        };
        if !written {
            eprintln!("recording: ffmpeg stopped");
            self.over = true;
        }
    }

    fn write(&mut self, bytes: &[u8]) -> bool {
        self.ffmpeg
            .as_mut()
            .and_then(|c| c.stdin.as_mut())
            .is_some_and(|pipe| pipe.write_all(bytes).is_ok())
    }

    /// Once a frame is drawn (just before `next_frame`): its picture is
    /// taken if it wasn't, and the clock moves on. False when the
    /// recording is over (and the file written): time to quit.
    pub fn advance(&mut self) -> bool {
        self.capture();
        self.taken = false;
        if self.over {
            return self.finish();
        }
        if !self.recording() {
            // (What isn't filmed yet is played at the game's own pace.)
            self.drawn += 1;
            self.clock += 1.0 / FPS;
        } else {
            // The shutter is open for a part of the frame's time: its
            // pictures are spread over that, and the rest goes by after
            // the last.
            let (n, dt) = (self.sub(), self.frame_dt());
            let open = self.director.as_ref().map_or(0.0, |d| d.shutter as f64);
            if self.k + 1 < n {
                self.clock += dt * open / n as f64;
                self.k += 1;
            } else {
                self.clock += dt * (1.0 - open * (n - 1) as f64 / n as f64);
                self.k = 0;
                self.out += 1;
                if self.out.is_multiple_of(30) {
                    // (How far it is; whoever started it may be gone.)
                    let _ =
                        writeln!(std::io::stderr(), "recording: {} of {}", self.out, self.frames);
                }
            }
        }
        date::set_fixed(Some(self.clock));
        if self.out >= self.frames {
            return self.finish();
        }
        self.tell_sound();
        true
    }

    /// Closes the pipe and waits for ffmpeg to write the file; writes the
    /// sound.
    fn finish(&mut self) -> bool {
        self.over = true;
        if let Some(mut child) = self.ffmpeg.take() {
            drop(child.stdin.take());
            let _ = child.wait();
        }
        if let Some(mut log) = self.log.take() {
            let _ = log.flush();
        }
        let mut heard = HEARD.lock().unwrap_or_else(|e| e.into_inner());
        heard.at = None;
        if self.dry() {
            return false;
        }
        let mut mix = std::mem::take(&mut heard.mix);
        // As long as the video, and never clipped.
        mix.resize((self.out as f64 / self.fps * crate::audio::RATE as f64) as usize, 0.0);
        let peak = mix.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        if peak > 1.0 {
            mix.iter_mut().for_each(|s| *s /= peak);
        }
        let path = std::path::Path::new(&self.path).with_extension("wav");
        if let Err(e) = std::fs::write(&path, crate::audio::wav(&mix)) {
            eprintln!("recording: the sound was not written ({e})");
        }
        false
    }
}

/// ffmpeg reading raw frames (RGBA, bottom row first, as OpenGL reads them).
fn ffmpeg(path: &str, (w, h): (u16, u16), fps: f64) -> std::io::Result<Child> {
    let size = format!("{w}x{h}");
    let rate = fps.to_string();
    Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba"])
        .args(["-s", &size, "-r", &rate, "-i", "-", "-vf", "vflip"])
        .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "10", "-pix_fmt", "yuv444p"])
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
}
