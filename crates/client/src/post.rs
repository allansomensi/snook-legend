//! Ultra's finishing touches over the 3D scene, as a camera would see it:
//! the scene is drawn into a picture of its own (with the window's
//! anti-aliasing), then laid on the window with a glow round what is
//! brightest (the lamps' glints on the balls, the bulbs, a white ball under
//! the light), a gently filmic contrast, a soft vignette and the faintest
//! grain. Nothing of the interface goes through it.
//!
//! Below Ultra, a phone draws the scene into a picture of its own too, in
//! fewer pixels than its screen has, stretched over it ([`Scaled`]).

use macroquad::prelude::*;

use crate::config::Quality;

const VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying mediump vec2 uv;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    uv = texcoord;
}
"#;

/// What is bright enough to glow, with a soft knee: only what is near
/// white (a lamp's glint, a bulb), by its brightness to the eye, so that a
/// yellow ball, the brass or the wood never glow whole (a haze over them
/// all reads as a blurred picture).
const BRIGHT: &str = r#"#version 100
precision mediump float;
varying mediump vec2 uv;
uniform sampler2D Texture;
void main() {
    vec3 c = texture2D(Texture, uv).rgb;
    float l = dot(c, vec3(0.2126, 0.7152, 0.0722));
    float k = smoothstep(0.82, 1.0, l);
    gl_FragColor = vec4(c * k * k, 1.0);
}
"#;

/// A Gaussian blur along `Step` (one texel, across or down).
const BLUR: &str = r#"#version 100
precision mediump float;
varying mediump vec2 uv;
uniform sampler2D Texture;
uniform vec4 Step;
void main() {
    vec2 d = Step.xy;
    vec3 c = texture2D(Texture, uv).rgb * 0.227;
    c += (texture2D(Texture, uv + d * 1.385).rgb + texture2D(Texture, uv - d * 1.385).rgb) * 0.316;
    c += (texture2D(Texture, uv + d * 3.231).rgb + texture2D(Texture, uv - d * 3.231).rgb) * 0.070;
    gl_FragColor = vec4(c, 1.0);
}
"#;

/// The scene and its glow on the window: a gently filmic contrast, a
/// little saturation, a soft vignette, the faintest grain.
const COMPOSITE: &str = r#"#version 100
precision mediump float;
varying mediump vec2 uv;
uniform sampler2D Texture;
uniform sampler2D Glow;
uniform vec4 Params; // x: glow, y: vignette, z: grain, w: time
// A noise that keeps every number small (a sine of thousands overflows
// where the card works at half precision, and blacks out half the picture).
float hash(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
void main() {
    vec3 c = texture2D(Texture, uv).rgb;
    vec3 g = texture2D(Glow, uv).rgb;
    c += g * Params.x;
    // A soft shoulder: what the glow pushed over white rolls off.
    c = c / (1.0 + max(c - 1.0, 0.0));
    // A gentle S-curve and a touch more colour.
    vec3 s = c * c * (3.0 - 2.0 * c);
    c = mix(c, s, 0.22);
    float l = dot(c, vec3(0.299, 0.587, 0.114));
    c = mix(vec3(l), c, 1.06);
    // The corners a little darker.
    vec2 q = uv - 0.5;
    float v = smoothstep(0.35, 0.85, length(q * vec2(1.25, 1.0)));
    c *= 1.0 - Params.y * v;
    // The faintest grain.
    c += (hash(floor(gl_FragCoord.xy) + floor(fract(Params.w) * 61.0) * 17.0) - 0.5) * Params.z;
    gl_FragColor = vec4(clamp(c, 0.0, 1.0), 1.0);
}
"#;

pub struct Post {
    size: (u32, u32),
    samples: i32,
    scene: Option<RenderTarget>,
    bright: Option<RenderTarget>,
    blur: Option<(RenderTarget, RenderTarget)>,
    bright_mat: Material,
    blur_mat: Material,
    composite: Material,
}

fn material(fragment: &str, uniforms: Vec<UniformDesc>, textures: Vec<String>) -> Option<Material> {
    load_material(
        ShaderSource::Glsl { vertex: VERTEX, fragment },
        MaterialParams { uniforms, textures, ..Default::default() },
    )
    .map_err(|e| eprintln!("post-processing off: {e:?}"))
    .ok()
}

/// The most samples the graphics card takes in a picture of its own (asked
/// once): a phone's often take 4, and asking for 8 left Ultra's scene
/// black there. 1 where it can't say (no multisampled pictures at all).
pub fn max_samples() -> i32 {
    static MAX: std::sync::OnceLock<i32> = std::sync::OnceLock::new();
    *MAX.get_or_init(|| {
        /// GL_MAX_SAMPLES (OpenGL 3, OpenGL ES 3).
        const MAX_SAMPLES: u32 = 0x8D57;
        let mut v: miniquad::gl::GLint = 0;
        // SAFETY: a query of the context the game draws with, on its thread.
        unsafe { miniquad::gl::glGetIntegerv(MAX_SAMPLES, &mut v) };
        v.max(1)
    })
}

fn target(w: u32, h: u32, samples: i32, depth: bool) -> RenderTarget {
    let rt =
        render_target_ex(w.max(1), h.max(1), RenderTargetParams { sample_count: samples, depth });
    rt.texture.set_filter(FilterMode::Linear);
    rt
}

/// Whether `rt` can be drawn into: some graphics cards (OpenGL ES 2
/// without depth textures, a sample count they don't take) make a picture
/// they can't draw in, which would leave the scene black.
fn drawable(rt: &RenderTarget) -> bool {
    let mut gl = unsafe { get_internal_gl() };
    gl.flush();
    let ctx = gl.quad_context;
    ctx.begin_pass(Some(rt.render_pass.raw_miniquad_id()), miniquad::PassAction::Nothing);
    // SAFETY: a query of the framebuffer just bound, on the game's thread.
    let status = unsafe { miniquad::gl::glCheckFramebufferStatus(miniquad::gl::GL_FRAMEBUFFER) };
    ctx.end_render_pass();
    status == miniquad::gl::GL_FRAMEBUFFER_COMPLETE
}

/// How much of the screen's resolution a phone draws its 3D scene at (1:
/// all of it), for `quality` on a screen `w` by `h` pixels: its shorter
/// side at most 600 pixels on Low, 768 on Medium and 1080 on High, so a
/// sharp phone screen doesn't cost a modest phone four times the work.
/// Ultra draws every pixel. Never less than half (it would read blurred).
pub fn phone_scene_scale(quality: Quality, w: f32, h: f32) -> f32 {
    let most = match quality {
        Quality::Low => 600.0,
        Quality::Medium => 768.0,
        Quality::High => 1080.0,
        Quality::Ultra => return 1.0,
    };
    (most / w.min(h).max(1.0)).clamp(0.5, 1.0)
}

/// A phone's 3D scene in fewer pixels than its screen has (see
/// [`phone_scene_scale`]): drawn into a picture of its own, then stretched
/// over the screen. The interface is drawn over it in the screen's own
/// pixels, so its text stays sharp.
#[derive(Default)]
pub struct Scaled {
    scene: Option<RenderTarget>,
    size: (u32, u32),
    samples: i32,
    /// The graphics card can't draw into such a picture: the scene goes
    /// straight to the screen, as before.
    broken: bool,
}

impl Scaled {
    /// The 3D scene goes into the picture from now on (`scale` of the
    /// screen's size, `samples` of anti-aliasing), cleared to `clear`.
    /// False when it can't (the scene then goes to the screen).
    pub fn begin(&mut self, clear: Color, samples: i32, scale: f32) -> bool {
        if self.broken {
            return false;
        }
        let w = (screen_width() * scale).round().max(1.0) as u32;
        let h = (screen_height() * scale).round().max(1.0) as u32;
        if self.scene.is_none() || self.size != (w, h) || self.samples != samples {
            self.size = (w, h);
            self.samples = samples;
            let rt = target(w, h, samples.max(1), true);
            if !drawable(&rt) {
                eprintln!("scene scaling off: the graphics card can't draw into a {w}x{h} picture");
                self.broken = true;
                self.scene = None;
                return false;
            }
            self.scene = Some(rt);
        }
        let Some(scene) = &self.scene else { return false };
        crate::gfx::set_scene_target(Some((scene.render_pass.clone(), (w, h))));
        set_camera(&Camera2D {
            render_target: Some(scene.clone()),
            ..Camera2D::from_display_rect(Rect::new(0.0, 0.0, w as f32, h as f32))
        });
        clear_background(clear);
        set_default_camera();
        true
    }

    /// The scene as a picture (see [`Post::picture`]).
    pub fn picture(&self) -> Option<Image> {
        Some(self.scene.as_ref()?.texture.get_texture_data())
    }

    /// The scene, stretched over the screen.
    pub fn finish(&self) {
        crate::gfx::set_scene_target(None);
        let Some(scene) = &self.scene else { return };
        set_default_camera();
        draw_texture_ex(
            &scene.texture,
            0.0,
            0.0,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(screen_width(), screen_height())),
                flip_y: true,
                ..Default::default()
            },
        );
    }
}

impl Post {
    /// The finishing touches (none if the graphics card can't compile them).
    pub fn new() -> Option<Post> {
        Some(Post {
            size: (0, 0),
            samples: 1,
            scene: None,
            bright: None,
            blur: None,
            bright_mat: material(BRIGHT, vec![], vec![])?,
            blur_mat: material(BLUR, vec![UniformDesc::new("Step", UniformType::Float4)], vec![])?,
            composite: material(
                COMPOSITE,
                vec![UniformDesc::new("Params", UniformType::Float4)],
                vec!["Glow".to_string()],
            )?,
        })
    }

    /// The 3D scene goes into the picture from now on, cleared to `clear`
    /// (with the window's anti-aliasing, `samples`).
    pub fn begin(&mut self, clear: Color, samples: i32) {
        let (w, h) = (screen_width() as u32, screen_height() as u32);
        if self.scene.is_none() || self.size != (w, h) || self.samples != samples {
            self.size = (w, h);
            self.samples = samples;
            self.scene = Some(target(w, h, samples.max(1), true));
            let (hw, hh) = ((w / 2).max(1), (h / 2).max(1));
            self.bright = Some(target(hw, hh, 1, false));
            self.blur = Some((target(hw, hh, 1, false), target(hw, hh, 1, false)));
        }
        let Some(scene) = &self.scene else { return };
        crate::gfx::set_scene_target(Some((scene.render_pass.clone(), (w, h))));
        set_camera(&Camera2D {
            render_target: Some(scene.clone()),
            ..Camera2D::from_display_rect(Rect::new(0.0, 0.0, w as f32, h as f32))
        });
        clear_background(clear);
        set_default_camera();
    }

    /// The scene, with its glow and finish, on the window.
    pub fn finish(&self) {
        crate::gfx::set_scene_target(None);
        let (Some(scene), Some(bright), Some((a, b))) = (&self.scene, &self.bright, &self.blur)
        else {
            return;
        };
        let (hw, hh) = (bright.texture.width(), bright.texture.height());
        let into = |rt: &RenderTarget, mat: &Material, src: &Texture2D, w: f32, h: f32| {
            set_camera(&Camera2D {
                render_target: Some(rt.clone()),
                ..Camera2D::from_display_rect(Rect::new(0.0, 0.0, w, h))
            });
            clear_background(BLACK);
            gl_use_material(mat);
            // (Each copy turned back the right way up.)
            draw_texture_ex(
                src,
                0.0,
                0.0,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(w, h)),
                    flip_y: true,
                    ..Default::default()
                },
            );
            gl_use_default_material();
        };
        // What glows, at half size; blurred across and down, twice (a wide,
        // soft glow).
        into(bright, &self.bright_mat, &scene.texture, hw, hh);
        let mut src = bright.texture.clone();
        for spread in [1.0, 2.2] {
            self.blur_mat.set_uniform("Step", vec4(spread / hw, 0.0, 0.0, 0.0));
            into(a, &self.blur_mat, &src, hw, hh);
            self.blur_mat.set_uniform("Step", vec4(0.0, spread / hh, 0.0, 0.0));
            into(b, &self.blur_mat, &a.texture, hw, hh);
            src = b.texture.clone();
        }
        self.compose(&scene.texture, &b.texture);
    }

    /// The finished scene as a picture (development: the window's own
    /// pixels are old or black while it is covered or the screen sleeps).
    pub fn picture(&self) -> Option<Image> {
        let (scene, (_, glow)) = (self.scene.as_ref()?, self.blur.as_ref()?);
        let (w, h) = self.size;
        let rt = target(w, h, 1, false);
        set_camera(&Camera2D {
            render_target: Some(rt.clone()),
            ..Camera2D::from_display_rect(Rect::new(0.0, 0.0, w as f32, h as f32))
        });
        self.compose_here(&scene.texture, &glow.texture);
        set_default_camera();
        Some(rt.texture.get_texture_data())
    }

    fn compose(&self, scene: &Texture2D, glow: &Texture2D) {
        // On the window.
        set_default_camera();
        self.compose_here(scene, glow);
    }

    fn compose_here(&self, scene: &Texture2D, glow: &Texture2D) {
        self.composite.set_texture("Glow", glow.clone());
        self.composite.set_uniform("Params", vec4(0.3, 0.16, 0.012, (get_time() % 100.0) as f32));
        gl_use_material(&self.composite);
        draw_texture_ex(
            scene,
            0.0,
            0.0,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(screen_width(), screen_height())),
                flip_y: true,
                ..Default::default()
            },
        );
        gl_use_default_material();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phone_draws_its_scene_in_fewer_pixels_below_ultra() {
        // A common phone, 2400 by 1080, held sideways.
        let scale = |q| phone_scene_scale(q, 2400.0, 1080.0);
        assert!((scale(Quality::Low) - 600.0 / 1080.0).abs() < 1e-6);
        assert!((scale(Quality::Medium) - 768.0 / 1080.0).abs() < 1e-6);
        assert_eq!(scale(Quality::High), 1.0);
        assert_eq!(scale(Quality::Ultra), 1.0);
        // A sharper one (1440 tall): High too, never below half.
        assert_eq!(phone_scene_scale(Quality::High, 3200.0, 1440.0), 0.75);
        assert_eq!(phone_scene_scale(Quality::Low, 3840.0, 2160.0), 0.5);
        // A modest one (720 tall): Medium at its own resolution.
        assert_eq!(phone_scene_scale(Quality::Medium, 1600.0, 720.0), 1.0);
        assert!(phone_scene_scale(Quality::Low, 1600.0, 720.0) < 1.0);
    }
}
