//! What moves in the halls on High and Ultra: water, fire, painted views
//! whose sea rolls and whose clouds drift, and what floats in the air
//! (snow, rain, dust, embers, bubbles, spray).
//!
//! Nothing here is worked out on the processor while the game runs: the
//! geometry is sent once (see [`crate::gfx::Kit`]) and the shaders move it
//! from one number, the time. Holding that number still is how the
//! "Animated scenery" setting stops it all, with the same picture.
//!
//! Like the rest of the game the shaders are GLSL 100 (OpenGL 2.1, OpenGL
//! ES 2), without extensions. A card that can't compile them keeps the
//! still flames, water and views of the lower qualities (see [`ready`]).

use std::sync::atomic::{AtomicBool, Ordering};

use macroquad::miniquad::{
    self as mq, BlendFactor, BlendState, BlendValue, Comparison, CullFace, Equation,
    PipelineParams, UniformDesc, UniformType,
};
use macroquad::prelude::*;

use crate::gfx::MeshBuilder;

/// Whether the card draws the living scenery (known once the first scene
/// has been made, before any hall is).
static READY: AtomicBool = AtomicBool::new(false);

pub fn ready() -> bool {
    READY.load(Ordering::Relaxed)
}

/// What every shader here shares: precision, the uniforms and a smooth
/// noise that keeps its numbers small (a sine of thousands breaks where a
/// card works at half precision).
const COMMON: &str = r#"
uniform HP mat4 Projection;
uniform HP vec4 Eye;     // the camera, w = time (seconds)
uniform HP vec4 A;
uniform HP vec4 B;
uniform HP vec4 C;
uniform HP vec4 D;
uniform HP vec4 E;
uniform HP vec4 Clear;   // the box over the table nothing is drawn in
HP float hash(HP vec2 p) {
    HP vec3 q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
HP float noise(HP vec2 p) {
    HP vec2 i = floor(p);
    HP vec2 f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}
"#;

const HEAD_VERTEX: &str = r#"#version 100
#define HP highp
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying highp vec2 uv;
varying highp vec4 color;
varying highp vec3 world;
varying highp vec4 extra;
"#;

const HEAD_FRAGMENT: &str = r#"#version 100
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#define HP highp
#else
precision mediump float;
#define HP mediump
#endif
varying HP vec2 uv;
varying HP vec4 color;
varying HP vec3 world;
varying HP vec4 extra;
uniform sampler2D Texture;
uniform HP vec4 Fade;    // x = in a floor's reflection: how fast it fades with height
// (Light over what is behind it fades whole; what covers only darkens.)
vec4 reflected(vec4 c) {
    if (Fade.x > 0.0) {
        // (Nothing below the floor is mirrored in it.)
        if (world.y < -0.02) {
            discard;
        }
        HP float k = exp(-max(world.y, 0.0) * Fade.x);
        return Fade.y > 0.5 ? c * k : vec4(c.rgb * k, c.a);
    }
    return c;
}
"#;

// --- Water ---------------------------------------------------------------------

/// A: x = swell (m), y = ripples' slope, z = scale of the waves (1 = a
/// pond, 0.3 = the open sea), w = speed.
/// B: rgb = what the water mirrors at the horizon, w = how much it mirrors.
/// C: rgb = the sun's (the lamps') glitter, w = its sharpness.
/// D: xyz = where that light comes from, w = how much the bed shows
/// through, bent by the waves.
/// E: rgb = what the water mirrors overhead, w = caustics on the bed.
const WATER_VERTEX: &str = r#"
void main() {
    HP vec3 p = position;
    HP float t = Eye.w * A.w;
    p.y += A.x * (sin(p.x * 0.9 + t * 0.9) * 0.5 + sin(p.z * 1.3 - p.x * 0.4 + t * 1.2) * 0.3
        + sin((p.x + p.z) * 2.1 - t * 1.7) * 0.2);
    world = p;
    uv = texcoord;
    color = color0 / 255.0;
    extra = normal;
    gl_Position = Projection * vec4(p, 1.0);
}
"#;

const WATER_FRAGMENT: &str = r#"
// The slope of the surface at p: trains of waves running different ways,
// bent by a slow noise so that no pattern repeats, and finer ripples that
// fade out with distance (or they would shimmer).
HP vec2 slope(HP vec2 p, HP float t, HP float far) {
    HP vec2 bend = vec2(noise(p * 0.7 + t * 0.11), noise(p * 0.7 + 19.0 - t * 0.09)) * 2.4;
    HP vec2 q = p + bend * 0.35;
    HP vec2 s = vec2(0.0);
    HP vec2 d;
    d = vec2(0.94, 0.34);  s += d * cos(dot(d, q) * 2.3 + t * 1.5) * 0.34;
    d = vec2(-0.42, 0.91); s += d * cos(dot(d, q) * 3.7 + t * 1.9) * 0.28;
    d = vec2(0.64, -0.77); s += d * cos(dot(d, q) * 6.1 + t * 2.5) * 0.22;
    HP float fine = 1.0 / (1.0 + far * 0.22);
    d = vec2(-0.87, -0.5); s += d * cos(dot(d, q) * 10.3 + t * 3.2) * 0.17 * fine;
    d = vec2(0.17, 0.98);  s += d * cos(dot(d, q) * 16.9 + t * 4.1) * 0.13 * fine;
    HP vec2 r = p * 7.0 + vec2(t * 0.6, -t * 0.45);
    HP float n0 = noise(r);
    s += vec2(noise(r + vec2(0.35, 0.0)) - n0, noise(r + vec2(0.0, 0.35)) - n0) * 1.1 * fine * fine;
    return s;
}
void main() {
    HP vec3 to_eye = Eye.xyz - world;
    HP float dist = length(to_eye);
    HP vec3 v = to_eye / dist;
    HP float t = Eye.w * A.w;
    HP vec2 s = slope(world.xz / A.z, t, dist / A.z) * A.y;
    HP vec3 n = normalize(vec3(-s.x, 1.0, -s.y));
    HP float ndv = max(dot(n, v), 0.02);
    // The water's own colour and the bed seen through it, bent.
    vec3 base = texture2D(Texture, uv + s * D.w).rgb * color.rgb;
    // Light gathered by the waves on the bed: thin bright webs.
    if (E.w > 0.0) {
        HP vec2 c = world.xz * 2.6 / A.z + s * 0.6;
        HP float w1 = abs(noise(c + t * 0.35) - 0.5);
        HP float w2 = abs(noise(c * 1.27 + 7.0 - t * 0.31) - 0.5);
        HP float web = 1.0 - smoothstep(0.0, 0.16, w1 + w2);
        base += base * web * web * E.w;
    }
    // Towards the light a wave lets it through: the crests are paler.
    base *= 0.9 + 0.35 * clamp(s.x + s.y, -0.4, 0.8);
    HP vec3 r = reflect(-v, n);
    r.y = abs(r.y);
    vec3 sky = mix(B.rgb, E.rgb, smoothstep(0.02, 0.6, r.y));
    HP float fresnel = 0.02 + 0.98 * pow(1.0 - ndv, 5.0);
    vec3 c = mix(base, sky, clamp(fresnel * B.w, 0.0, 1.0));
    HP vec3 l = normalize(D.xyz - world);
    HP float glit = max(dot(r, l), 0.0);
    c += C.rgb * (pow(glit, C.w) + 0.12 * pow(glit, C.w * 0.12));
    gl_FragColor = reflected(vec4(c, color.a));
}
"#;

// --- Painted views ---------------------------------------------------------------

/// A: x = the horizon (v, over 1: no sea), y = the sea's motion, z = how
/// fast the clouds drift, w = how much the stars (the city's windows)
/// twinkle.
/// B: xy = the band of v where the clouds are, z = the picture's width
/// over its height, w = lightning (0: none).
/// C: x = heat rising (a desert, a fire outside), y = an aurora, zw = the
/// whole picture carried along (textures a second). D: x = wavering.
const VIEW_VERTEX: &str = r#"
void main() {
    world = position;
    uv = texcoord;
    color = color0 / 255.0;
    extra = normal;
    gl_Position = Projection * vec4(position, 1.0);
}
"#;

const VIEW_FRAGMENT: &str = r#"
void main() {
    HP float t = Eye.w;
    HP vec2 at = uv + fract(C.zw * t);
    if (D.x > 0.0) {
        at += (vec2(noise(uv * 7.0 + t * 0.4), noise(uv * 7.0 + 31.0 - t * 0.35)) - 0.5) * 0.06 * D.x;
    }
    vec3 c;
    if (uv.y > A.x) {
        // The sea: the picture bent by waves that grow towards the eye,
        // its painted path of light breaking up and glittering.
        HP float d = (at.y - A.x) / max(1.0 - A.x, 0.01);
        HP float z = 1.0 / (d + 0.05);
        HP vec2 p = vec2((at.x - 0.5) * B.z * z * 3.0, z * 2.2);
        HP float w1 = noise(p * vec2(1.0, 2.4) + vec2(t * 0.25, t * 0.9));
        HP float w2 = noise(p * vec2(2.3, 5.1) + vec2(-t * 0.35, t * 1.3) + 11.0);
        HP float w = w1 * 0.62 + w2 * 0.38 - 0.5;
        at += vec2(w * 0.022, w * 0.05 * d) * A.y * smoothstep(0.0, 0.12, d);
        at.y = max(at.y, A.x + 0.002);
        c = texture2D(Texture, at).rgb;
        HP float l = dot(c, vec3(0.3, 0.59, 0.11));
        HP float spark = smoothstep(0.66, 0.9, w2 * 0.6 + w1 * 0.4);
        c *= 1.0 + w * 0.5 * A.y;
        c += c * spark * smoothstep(0.2, 0.7, l) * 1.3 * A.y;
    } else {
        HP float band = smoothstep(B.x, B.x + 0.08, at.y) * (1.0 - smoothstep(B.y - 0.1, B.y, at.y));
        if (C.x > 0.0) {
            at.x += (noise(vec2(at.x * 40.0, at.y * 24.0 + t * 1.6)) - 0.5) * 0.004 * C.x
                * smoothstep(A.x - 0.3, A.x, at.y);
        }
        if (A.z > 0.0 && band > 0.0) {
            // Clouds: the picture carried along twice, half a beat apart,
            // each copy fading out before it starts again, so they drift
            // for ever and the picture never leaves its place.
            HP float f = fract(t * 0.045);
            HP float g = fract(f + 0.5);
            HP float swirl = (noise(at * vec2(5.0, 9.0) + t * 0.03) - 0.5) * 0.012;
            HP vec2 o = vec2(A.z * band, swirl * band * A.z * 20.0);
            vec3 a = texture2D(Texture, at + vec2(o.x * (f - 0.5), o.y * (f - 0.5))).rgb;
            vec3 b = texture2D(Texture, at + vec2(o.x * (g - 0.5), o.y * (g - 0.5))).rgb;
            c = mix(a, b, abs(2.0 * f - 1.0));
        } else {
            HP float shine = 1.0;
            if (E.z > 0.0) {
                HP vec2 o = (uv - E.xy) / E.zw;
                HP float in_pond = 1.0 - smoothstep(0.7, 1.0, dot(o, o));
                HP vec2 p = vec2(uv.x * B.z * 22.0, uv.y * 190.0);
                HP float w = noise(p + vec2(t * 0.5, t * 1.1))
                    + 0.5 * noise(p * vec2(2.1, 1.7) + vec2(-t * 0.9, t * 0.8)) - 0.75;
                at += vec2(w * 0.012, w * 0.006) * in_pond;
                shine += w * 0.55 * in_pond;
            }
            c = texture2D(Texture, at).rgb * shine;
        }
        if (C.y > 0.0) {
            // Curtains of light: folds running along them, rays up them.
            HP float fold = noise(vec2(at.x * 7.0 + t * 0.07, t * 0.11));
            HP float ray = noise(vec2(at.x * 60.0 + fold * 9.0 + t * 0.5, t * 0.35));
            HP float l = max(c.g - c.r * 0.9, 0.0);
            c += c * l * ((fold - 0.45) * 2.2 + (ray - 0.5) * 1.3) * C.y;
        }
    }
    if (A.w > 0.0) {
        // (Each spark of light by itself: the stars, a city's windows.)
        HP vec2 cell = floor(uv * vec2(B.z, 1.0) * 130.0);
        HP float k = hash(cell);
        HP float l = dot(c, vec3(0.3, 0.59, 0.11));
        c *= 1.0 + A.w * smoothstep(0.35, 0.8, l) * sin(t * (1.0 + k * 3.0) + k * 40.0) * 0.5;
    }
    if (B.w > 0.0) {
        // Lightning now and then: two quick flashes far off in the clouds.
        HP float beat = floor(t / 7.0);
        HP float s = t - beat * 7.0 - hash(vec2(beat, 3.0)) * 4.0;
        HP float flash = exp(-max(s, 0.0) * 9.0) * step(0.0, s)
            + 0.7 * exp(-max(s - 0.22, 0.0) * 7.0) * step(0.22, s);
        HP float where_x = hash(vec2(beat, 8.0)) * 0.8 + 0.1;
        HP float near = exp(-abs(uv.x - where_x) * 4.0);
        c += (c * 1.8 + vec3(0.10, 0.11, 0.16)) * flash * near * B.w
            * (1.0 - smoothstep(A.x - 0.05, A.x + 0.1, uv.y) * 0.5);
    }
    gl_FragColor = reflected(vec4(c * color.rgb, color.a));
}
"#;

// --- Falling water and lava ---------------------------------------------------------

/// A sheet or a jet of falling water. `uv`: across (-1..1) and how far it
/// has come (m). A: x = speed (m/s), y = how wide it is (m), z = how broken
/// into drops, w = length after which it thins out (m). B: rgb = its light.
const STREAM_VERTEX: &str = VIEW_VERTEX;

const STREAM_FRAGMENT: &str = r#"
void main() {
    HP float t = Eye.w;
    // (Falling things speed up: the streaks draw out as they go down.)
    HP float run = sqrt(uv.y + 0.02) * 1.6 - t * A.x * 0.55;
    HP float across = uv.x * A.y;
    HP float n1 = noise(vec2(across * 46.0, run * 4.0));
    HP float n2 = noise(vec2(across * 110.0 + 5.0, run * 9.0 + 3.0));
    HP float n = n1 * 0.6 + n2 * 0.4;
    // A wide sheet is made of ropes of water with thin films between them;
    // the wall behind shows through the films.
    HP float wide = smoothstep(0.15, 0.4, A.y);
    HP float rope = noise(vec2(across * 17.0 + 3.0 + sin(run * 0.9) * 0.25, run * 1.1));
    HP float edge = 1.0 - smoothstep(0.55 + 0.35 * n - 0.3 * wide, 1.0, abs(uv.x));
    HP float gaps = smoothstep(A.z * 0.55, A.z * 0.55 + 0.3, n + 0.25 * (1.0 - A.z));
    HP float a = edge * mix(0.45, 1.0, n) * mix(1.0, gaps, min(uv.y / max(A.w, 0.01), 1.0));
    HP float glint = smoothstep(0.62, 0.85, n);
    vec3 c = B.rgb * color.rgb * (0.55 + 0.6 * n + glint * 0.8);
    // (Curtains of droplets let go of the ropes and fall in arcs.)
    HP float veil = noise(vec2(across * 9.0 + 7.0, run * 2.6 + across * 3.0));
    HP float body = smoothstep(0.25, 0.75, rope * 0.5 + veil * 0.3 + n * 0.2);
    a = mix(a, edge * (0.12 + 0.62 * body * body + 0.2 * n * veil), wide);
    c = mix(c, B.rgb * color.rgb * (0.2 + 0.62 * body + 0.22 * n), wide);
    a *= color.a;
    gl_FragColor = reflected(vec4(c * a, a * 0.55));
}
"#;

/// Molten rock. A: x = the flow's speed (textures a second), y = how hard it
/// glows, z = the size of its crust's plates, w = how much crust there is.
/// B: xy = which way it runs (in the texture's coordinates).
const LAVA_FRAGMENT: &str = r#"
void main() {
    HP float t = Eye.w;
    // Carried along twice, half a beat apart, each copy fading before it
    // starts again: the crust stretches and heals without ever jumping.
    HP vec2 bend = vec2(noise(uv * 1.7 * A.z), noise(uv * 1.7 * A.z + 31.0)) - 0.5;
    HP vec2 way = (B.xy + bend * 0.9) * A.x * 7.0;
    HP float f = fract(t / 7.0);
    HP float g = fract(f + 0.5);
    vec3 c1 = texture2D(Texture, uv + way * (f - 0.5)).rgb;
    vec3 c2 = texture2D(Texture, uv + way * (g - 0.5) + 0.37).rgb;
    vec3 c = mix(c1, c2, abs(2.0 * f - 1.0)) * color.rgb;
    HP vec2 p = uv * 5.0 * A.z + bend * 1.5;
    HP float crack = 1.0 - smoothstep(0.0, 0.11, abs(noise(p - way * 0.35 * sin(t * 0.07)) - 0.5));
    HP float crust = smoothstep(0.35, 0.65, noise(p * 0.5 + t * 0.03)) * A.w;
    c *= 1.0 - crust * 0.65;
    HP float beat = 0.8 + 0.4 * noise(uv * 2.0 + t * 0.25);
    c += vec3(1.0, 0.38, 0.06) * crack * crack * beat * A.y * 0.7;
    c += c * smoothstep(0.35, 0.9, c.r) * (beat - 0.8) * A.y;
    gl_FragColor = reflected(vec4(c, color.a));
}
"#;

// --- Fire ------------------------------------------------------------------------

/// Each flame a card that turns to the camera: `position` its foot, `uv`
/// the corner (-1..1 across, 0..1 up), `normal` its half width, its
/// height, a seed and how ragged it is (0 a candle's, 1 a bonfire's).
const FIRE_VERTEX: &str = r#"
void main() {
    HP vec3 to = Eye.xyz - position;
    HP vec3 side = normalize(vec3(to.z, 0.0, -to.x) + vec3(0.0001, 0.0, 0.0));
    // (A little towards the eye, out of the wick and the logs.)
    HP vec3 p = position + side * texcoord.x * normal.x + vec3(0.0, texcoord.y * normal.y, 0.0)
        + normalize(to) * normal.x * 0.5;
    world = p;
    uv = texcoord;
    color = color0 / 255.0;
    extra = normal;
    gl_Position = Projection * vec4(p, 1.0);
}
"#;

const FIRE_FRAGMENT: &str = r#"
void main() {
    HP float seed = extra.z;
    HP float wild = extra.w;
    HP float t = Eye.w * mix(1.0, 1.35, wild) + seed * 31.0;
    HP float y = uv.y;
    HP float x = uv.x;
    // The draught: the whole flame leans and comes back; a fire's tongues
    // are pulled about as they rise.
    HP float lean = (noise(vec2(t * 0.9, seed * 9.0)) - 0.5) * 0.7 + (noise(vec2(t * 3.1, seed * 5.0)) - 0.5) * 0.25;
    x += lean * y * y * mix(0.9, 1.3, wild);
    HP float n1 = noise(vec2(x * 2.2 + seed * 7.0, y * 2.4 - t * 2.1));
    HP float n2 = noise(vec2(x * 5.1 - seed * 3.0, y * 5.2 - t * 3.7));
    HP float n = n1 * 0.65 + n2 * 0.35;
    x += (n - 0.5) * y * 1.5 * wild;
    // A candle's teardrop; a fire is broad at its foot.
    HP float drop = 1.5 * sqrt(max(y, 0.0)) * (1.0 - y) * (1.0 - 0.35 * y);
    HP float broad = (0.95 - 0.55 * y) * smoothstep(0.0, 0.07, y) * (1.0 - y * y);
    HP float breath = 0.93 + 0.14 * noise(vec2(t * 2.3, seed));
    HP float w = mix(drop, broad, wild) * breath;
    HP float body = 1.0 - abs(x) / max(w, 0.001);
    HP float heat = clamp(body * mix(1.9, 1.7, wild), 0.0, 1.0);
    // Ragged holes eat into it as it rises.
    heat = clamp(heat - wild * max(n * 1.55 - 0.42, 0.0) * smoothstep(0.05, 0.85, y) * 1.5, 0.0, 1.0);
    heat *= 1.0 - smoothstep(0.82, 1.0, y);
    vec3 c = mix(vec3(0.85, 0.12, 0.01), vec3(1.0, 0.45, 0.07), smoothstep(0.05, 0.45, heat));
    c = mix(c, vec3(1.0, 0.82, 0.38), smoothstep(0.4, 0.75, heat));
    c = mix(c, vec3(1.0, 0.97, 0.82), smoothstep(0.72, 1.0, heat) * (1.0 - 0.6 * y));
    // The blue foot of a candle's flame.
    c = mix(c, vec3(0.16, 0.3, 0.9), (1.0 - wild) * (1.0 - smoothstep(0.0, 0.2, y)) * 0.75);
    HP float a = smoothstep(0.0, 0.35, heat);
    c *= color.rgb;
    // (Light over what is behind it: it adds more than it hides.)
    gl_FragColor = reflected(vec4(c * a * (0.9 + 0.35 * heat), a * 0.55) * color.a);
}
"#;

// --- What floats in the air --------------------------------------------------------

/// Motes, each a small card facing the camera. `uv` its corner, `normal`:
/// two random numbers, its size (m) and its own pace.
/// A: x = the kind of motion (0 drifting in a box, 1 rising from
/// `position`, 2 thrown from it and falling), y = stretched along its way
/// (rain, sparks), z = the shape (0 soft, 1 a ring: a bubble, 2 a leaf,
/// 3 a crisp flake), w = how much it glows (0 covers, 1 only adds light).
/// B: xyz = the box's corner. C: its size. D: the velocity (m/s), w = life
/// (s, for what rises). E: x = swirl (m), y = its rate, z = growth, w =
/// twinkle.
const MOTES_VERTEX: &str = r#"
void main() {
    HP float t = Eye.w;
    HP float pace = normal.w;
    HP vec3 p;
    HP float fade = 1.0;
    HP float size = normal.z;
    HP vec3 way = D.xyz;
    if (A.x < 0.5) {
        HP vec3 q = position * C.xyz + D.xyz * t * pace;
        q.xz += vec2(sin(t * E.y * pace + normal.x * 50.0), cos(t * E.y * 0.83 * pace + normal.y * 50.0)) * E.x;
        q.y += sin(t * E.y * 0.57 + normal.x * 90.0) * E.x * 0.5;
        HP vec3 f = fract(q / C.xyz);
        p = B.xyz + f * C.xyz;
        // (Nothing pops in or out at the sides of the box.)
        HP vec3 e = smoothstep(vec3(0.0), vec3(0.06), f) * smoothstep(vec3(0.0), vec3(0.06), 1.0 - f);
        fade = e.x * e.y * e.z;
    } else {
        HP float age = fract(t * pace / D.w + normal.x);
        HP float turn = floor(t * pace / D.w + normal.x);
        HP float r1 = hash(vec2(turn, normal.y * 91.0)) - 0.5;
        HP float r2 = hash(vec2(turn + 7.0, normal.y * 57.0)) - 0.5;
        HP float s = age * D.w;
        if (A.x < 1.5) {
            p = position + D.xyz * s;
            p.x += (r1 * 1.6 + sin(s * E.y + normal.y * 40.0) * 0.5) * E.x * (0.2 + age);
            p.z += (r2 * 1.6 + cos(s * E.y * 1.2 + normal.y * 70.0) * 0.5) * E.x * (0.2 + age);
            fade = smoothstep(0.0, 0.12, age) * (1.0 - age) * (1.0 - age * 0.4);
        } else {
            HP vec3 v0 = vec3(D.x + r1 * E.x, D.y * (0.85 + 0.3 * normal.y), D.z + r2 * E.x);
            p = position + v0 * s - vec3(0.0, 4.9 * s * s, 0.0);
            way = v0 - vec3(0.0, 9.8 * s, 0.0);
            fade = smoothstep(0.0, 0.05, age) * (1.0 - smoothstep(0.85, 1.0, age));
        }
        size *= 1.0 + E.z * age;
    }
    if (E.w > 0.0) {
        fade *= mix(1.0, smoothstep(-0.2, 0.9, sin(t * (0.6 + normal.y) * 2.0 + normal.x * 60.0)), E.w);
    }
    HP vec3 to = Eye.xyz - p;
    HP float dist = length(to);
    to /= dist;
    // (Nothing right against the lens, nor over the table seen from above.)
    fade *= smoothstep(0.25, 0.7, dist);
    if (Clear.w > Clear.z && abs(p.x) < Clear.x && abs(p.z) < Clear.y && p.y > Clear.z && p.y < Clear.w) {
        fade = 0.0;
    }
    HP vec3 up = A.y > 0.0 ? normalize(way + vec3(0.0, 0.0001, 0.0)) : vec3(0.0, 1.0, 0.0);
    HP vec3 side = normalize(cross(up, to) + vec3(0.00001, 0.0, 0.0));
    if (A.y <= 0.0) {
        up = cross(to, side);
    }
    HP vec2 k = texcoord;
    if (A.z > 1.5 && A.z < 2.5) {
        // A leaf turns over as it falls.
        HP float a = t * pace * 1.7 + normal.x * 30.0;
        k.x *= 0.25 + 0.75 * abs(cos(a * 1.3));
        k = vec2(k.x * cos(a) - k.y * sin(a), k.x * sin(a) + k.y * cos(a));
    }
    // (Never thinner than about a pixel: it pales instead of flickering.)
    HP float least = dist * 0.0009;
    HP float wide = max(size, least);
    fade *= min(size / least, 1.0);
    p += side * k.x * wide + up * k.y * (A.y > 0.0 ? wide + A.y : wide);
    world = p;
    uv = texcoord;
    color = vec4(color0.rgb / 255.0, color0.a / 255.0 * fade);
    extra = normal;
    gl_Position = fade > 0.002 ? Projection * vec4(p, 1.0) : vec4(2.0, 2.0, 2.0, 1.0);
}
"#;

const MOTES_FRAGMENT: &str = r#"
void main() {
    HP float r = length(uv);
    HP float a;
    vec3 c = color.rgb;
    if (A.z < 0.5) {
        a = 1.0 - smoothstep(0.0, 1.0, r);
        a *= a;
    } else if (A.z < 1.5) {
        a = smoothstep(0.62, 0.9, r) * (1.0 - smoothstep(0.9, 1.0, r)) * 0.8
            + (1.0 - smoothstep(0.0, 0.26, length(uv - vec2(-0.35, 0.4))));
    } else if (A.z < 2.5) {
        HP float w = 0.55 * (1.0 - uv.y * uv.y);
        a = 1.0 - smoothstep(w - 0.1, w + 0.02, abs(uv.x));
        c *= 0.8 + 0.3 * smoothstep(0.0, 0.1, abs(uv.x));
    } else {
        a = 1.0 - smoothstep(0.45, 1.0, r);
    }
    a *= color.a;
    gl_FragColor = reflected(vec4(c * a, a * (1.0 - A.w)));
}
"#;

// --- Shafts of light ---------------------------------------------------------------

/// Sheets through a shaft of light. `uv`: across (-1..1) and how far it has
/// fallen (0..1); dust drifts through it.
const SHAFT_FRAGMENT: &str = r#"
void main() {
    HP float t = Eye.w;
    HP float soft = 1.0 - uv.x * uv.x;
    HP vec2 p = vec2(world.x + world.z * 0.7, world.y * 0.8 + world.z * 0.3);
    HP float n = noise(p * 1.3 + vec2(t * 0.05, t * 0.02)) * 0.6
        + noise(p * 3.7 + vec2(-t * 0.07, t * 0.05)) * 0.4;
    HP float a = color.a * soft * soft * (1.0 - uv.y) * (1.0 - uv.y * 0.3) * (0.45 + 1.1 * n);
    a *= smoothstep(0.3, 1.1, length(Eye.xyz - world));
    gl_FragColor = reflected(vec4(color.rgb * a, a * 0.25));
}
"#;

// --- What swims ------------------------------------------------------------------------

/// Each fish on its own loop: `position` a point of its body (x towards
/// its nose, y up, z across), `normal` the loop's middle and its phase,
/// `uv` half the loop's length (m) and the speed (m/s, back if negative),
/// the colour's alpha its length (of 2 m).
/// A: xyz = the way along the tank, w = half the loop's depth. B: xyz = the
/// way out of it.
const SWIM_VERTEX: &str = r#"
void main() {
    HP float t = Eye.w;
    HP float body = max(color0.a / 255.0 * 2.0, 0.05);
    HP float a = normal.w + t * texcoord.y / texcoord.x;
    HP float dir = texcoord.y < 0.0 ? -1.0 : 1.0;
    HP vec2 at = vec2(cos(a) * texcoord.x, sin(a) * A.w);
    HP vec2 way = normalize(vec2(-sin(a) * texcoord.x, cos(a) * A.w)) * dir;
    // The tail beats, the faster the smaller the fish; the nose hardly.
    HP float back = clamp(0.35 - position.x / body, 0.0, 1.0);
    HP float beat = sin(t * (1.5 + 1.6 / sqrt(body)) + normal.w * 7.0 + position.x / body * 5.0);
    HP float z = position.z + beat * back * back * body * 0.17;
    HP vec3 ahead = A.xyz * way.x + B.xyz * way.y;
    HP vec3 side = A.xyz * -way.y + B.xyz * way.x;
    HP vec3 p = normal.xyz + A.xyz * at.x + B.xyz * at.y + ahead * position.x + side * z;
    p.y += position.y + sin(t * 0.37 + normal.w * 3.0) * 0.07;
    world = p;
    uv = texcoord;
    color = vec4(color0.rgb / 255.0, 1.0);
    extra = normal;
    gl_Position = Projection * vec4(p, 1.0);
}
"#;

const SWIM_FRAGMENT: &str = r#"
void main() {
    // (The light falling through the waves runs over their backs.)
    HP float web = 1.0 - smoothstep(0.0, 0.22, abs(noise(world.xz * 4.0 + Eye.w * 0.4) - 0.5));
    gl_FragColor = reflected(vec4(color.rgb * (0.9 + 0.45 * web), 1.0));
}
"#;

// --- On the Rust side --------------------------------------------------------------

/// What a living part is, and its numbers (A to E of its shader).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Water,
    View,
    Lava,
    Swim,
    Shaft,
    Stream,
    Fire,
    Motes,
}

impl Kind {
    /// Drawn with the solid things (the rest is light or spray, over them).
    pub fn solid(self) -> bool {
        matches!(self, Kind::Water | Kind::View | Kind::Lava | Kind::Swim)
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Params(pub [[f32; 4]; 5]);

pub struct LivePart {
    pub kind: Kind,
    pub mesh: MeshBuilder,
    pub tex: Option<usize>,
    pub params: Params,
    /// Drawn again in a polished floor.
    pub mirrored: bool,
    /// Part of the lamp over the table: hidden with it.
    pub lamp: bool,
}

/// Turns what was added to `mb` since `first`, drawn at `at` heading along
/// `along` (`inward` across it), into something that swims a loop round
/// `at`: `reach` metres each way, at `speed`, starting at `phase`.
pub fn swims(
    mb: &mut MeshBuilder,
    first: usize,
    (at, along, inward): (Vec3, Vec3, Vec3),
    (reach, speed, phase): (f32, f32, f32),
    long: f32,
) {
    for v in &mut mb.vertices[first..] {
        let d = v.position - at;
        v.position = vec3(d.dot(along), d.y, d.dot(inward));
        v.normal = at.extend(phase);
        v.uv = vec2(reach.max(0.1), speed);
        v.color[3] = (long / 2.0 * 255.0).clamp(1.0, 255.0) as u8;
    }
}

/// How what [`swims`] swims: along the tank, out of it, half the depth of
/// its loops.
pub fn tank(along: Vec3, inward: Vec3, deep: f32) -> Params {
    Params([
        [along.x, along.y, along.z, deep],
        [inward.x, inward.y, inward.z, 0.0],
        [0.0; 4],
        [0.0; 4],
        [0.0; 4],
    ])
}

/// How a sheet of water looks.
#[derive(Debug, Clone, Copy)]
pub struct Water {
    /// How high the swell lifts it (m), and how steep its ripples are.
    pub swell: f32,
    pub ripple: f32,
    /// The size of its waves (1: a pond's) and their speed.
    pub scale: f32,
    pub speed: f32,
    /// What it mirrors: at the horizon, overhead, and how much.
    pub horizon: Vec3,
    pub zenith: Vec3,
    pub mirror: f32,
    /// The light that glitters on it, where it is, and how sharp.
    pub glitter: Vec3,
    pub light: Vec3,
    pub sharp: f32,
    /// How far the bed seen through it is bent, and the light webs on it.
    pub bend: f32,
    pub caustics: f32,
}

impl Water {
    /// A still basin indoors.
    pub const POOL: Water = Water {
        swell: 0.0,
        ripple: 0.10,
        scale: 0.35,
        speed: 0.8,
        horizon: Vec3::new(0.35, 0.38, 0.40),
        zenith: Vec3::new(0.16, 0.17, 0.18),
        mirror: 0.8,
        glitter: Vec3::new(0.9, 0.8, 0.6),
        light: Vec3::new(0.0, 2.6, 0.0),
        sharp: 400.0,
        bend: 0.03,
        caustics: 0.5,
    };
    /// The open sea under a sky.
    pub const SEA: Water = Water {
        swell: 0.05,
        ripple: 0.22,
        scale: 1.3,
        speed: 1.0,
        horizon: Vec3::new(0.75, 0.5, 0.35),
        zenith: Vec3::new(0.25, 0.25, 0.4),
        mirror: 1.0,
        glitter: Vec3::new(1.0, 0.75, 0.45),
        light: Vec3::new(-16.0, 4.0, 2.0),
        sharp: 180.0,
        bend: 0.05,
        caustics: 0.35,
    };

    pub fn params(&self) -> Params {
        let (h, z, g, l) = (self.horizon, self.zenith, self.glitter, self.light);
        Params([
            [self.swell, self.ripple, self.scale, self.speed],
            [h.x, h.y, h.z, self.mirror],
            [g.x, g.y, g.z, self.sharp],
            [l.x, l.y, l.z, self.bend],
            [z.x, z.y, z.z, self.caustics],
        ])
    }
}

/// How a painted view moves.
#[derive(Debug, Clone, Copy)]
pub struct View {
    /// Where the sea begins (v, from the top; over 1: no sea) and how much
    /// it moves.
    pub horizon: f32,
    pub sea: f32,
    /// How far the clouds drift (the share of the picture, each beat) and
    /// the band they are in (v).
    pub drift: f32,
    pub clouds: (f32, f32),
    /// How much bright specks twinkle.
    pub twinkle: f32,
    /// The picture's width over its height.
    pub wide: f32,
    pub lightning: f32,
    pub heat: f32,
    pub aurora: f32,
    /// The whole picture (one that tiles) carried along: textures a second.
    pub scroll: Vec2,
    /// Wavering, as seen through water.
    pub waver: f32,
    /// A pond in the picture: its middle and its half sizes (textures).
    pub pond: [f32; 4],
}

impl View {
    pub const STILL: View = View {
        horizon: 1000.0,
        sea: 0.0,
        drift: 0.0,
        clouds: (0.0, 1.0),
        twinkle: 0.0,
        wide: 2.0,
        lightning: 0.0,
        heat: 0.0,
        aurora: 0.0,
        scroll: Vec2::ZERO,
        waver: 0.0,
        pond: [0.0; 4],
    };

    pub fn params(&self) -> Params {
        Params([
            [self.horizon, self.sea, self.drift, self.twinkle],
            [self.clouds.0, self.clouds.1, self.wide, self.lightning],
            [self.heat, self.aurora, self.scroll.x, self.scroll.y],
            [self.waver, 0.0, 0.0, 0.0],
            self.pond,
        ])
    }
}

/// How what floats in the air looks and moves.
#[derive(Debug, Clone, Copy)]
pub struct Motes {
    /// 0 drifting in a box, 1 rising from a point, 2 thrown and falling.
    pub motion: f32,
    /// Drawn out along its way (m).
    pub streak: f32,
    /// 0 soft, 1 a bubble, 2 a leaf, 3 a crisp flake.
    pub shape: f32,
    /// 0 covers what is behind it, 1 only adds light.
    pub glow: f32,
    /// The box (corner and size) of what drifts.
    pub from: Vec3,
    pub size: Vec3,
    pub velocity: Vec3,
    /// How long what rises lives (s).
    pub life: f32,
    pub swirl: f32,
    pub rate: f32,
    pub growth: f32,
    pub twinkle: f32,
}

impl Motes {
    pub const DRIFT: Motes = Motes {
        motion: 0.0,
        streak: 0.0,
        shape: 0.0,
        glow: 1.0,
        from: Vec3::new(-5.3, 0.1, -3.8),
        size: Vec3::new(10.6, 2.9, 7.6),
        velocity: Vec3::new(0.02, -0.012, 0.01),
        life: 1.0,
        swirl: 0.12,
        rate: 0.4,
        growth: 0.0,
        twinkle: 0.0,
    };

    fn params(&self) -> Params {
        let (f, s, v) = (self.from, self.size, self.velocity);
        Params([
            [self.motion, self.streak, self.shape, self.glow],
            [f.x, f.y, f.z, 0.0],
            [s.x, s.y, s.z, 0.0],
            [v.x, v.y, v.z, self.life],
            [self.swirl, self.rate, self.growth, self.twinkle],
        ])
    }
}

/// How molten rock runs: textures a second, which way, how hard it glows,
/// the size of its plates (1: as large as the texture's) and how much crust.
pub fn lava(speed: f32, way: Vec2, glow: f32, plates: f32, crust: f32) -> Params {
    Params([[speed, glow, plates, crust], [way.x, way.y, 0.0, 0.0], [0.0; 4], [0.0; 4], [0.0; 4]])
}

/// Falling water along `path`, `width` wide (each point its own) across
/// `side`: a sheet, or a jet when `side` is zero (two sheets, crossed).
/// `broken` (0..1): how far it breaks up into drops on its way.
pub fn stream(path: &[(Vec3, f32)], side: Vec3, broken: f32, light: Vec3) -> LivePart {
    let mut mesh = MeshBuilder::default();
    let sides = if side == Vec3::ZERO { vec![Vec3::X, Vec3::Z] } else { vec![side] };
    let length: f32 = path.windows(2).map(|w| w[0].0.distance(w[1].0)).sum();
    for side in sides {
        let first = mesh.len() as u16;
        let mut run = 0.0;
        for (k, (p, w)) in path.iter().enumerate() {
            if k > 0 {
                run += p.distance(path[k - 1].0);
            }
            // (It comes out of the spout and meets the water without a hard
            // edge.)
            let t = run / length.max(0.001);
            let fade = (t / 0.04).min(1.0).min((1.0 - t) / 0.06 + 0.35).clamp(0.0, 1.0);
            for s in [-1.0f32, 1.0] {
                let at = *p + side * s * *w / 2.0;
                mesh.push(at, vec2(s, run), Vec3::Y, Color::new(1.0, 1.0, 1.0, fade));
            }
        }
        for k in 0..path.len() as u16 - 1 {
            let a = first + 2 * k;
            mesh.indices.extend_from_slice(&[a, a + 1, a + 3, a, a + 3, a + 2]);
        }
    }
    let wide = path.iter().map(|p| p.1).fold(0.0, f32::max);
    let params = Params([
        [1.6, wide.max(0.03), broken, length],
        [light.x, light.y, light.z, 0.0],
        [0.0; 4],
        [0.0; 4],
        [0.0; 4],
    ]);
    LivePart { kind: Kind::Stream, mesh, tex: None, params, mirrored: false, lamp: false }
}

/// A flame to draw: its foot, its height, its half width and how ragged
/// it is (0 a candle's, 1 a bonfire's).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fire {
    pub at: Vec3,
    pub height: f32,
    pub half_width: f32,
    pub wild: f32,
}

impl Fire {
    /// A candle's flame on its wick at `at`.
    pub fn candle(at: Vec3) -> Fire {
        Fire { at, height: 0.075, half_width: 0.022, wild: 0.0 }
    }

    /// A torch's, a brazier's: ragged, `height` tall.
    pub fn torch(at: Vec3, height: f32, half_width: f32) -> Fire {
        Fire { at, height, half_width, wild: 0.8 }
    }
}

/// Light falling from an opening (`top`, its corners in turn) to where it
/// lands (`foot`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shaft {
    pub top: [Vec3; 4],
    pub foot: [Vec3; 4],
    pub color: Color,
}

/// The sheets that draw `shafts`: three each way through each.
pub fn shafts(shafts: &[Shaft]) -> LivePart {
    let mut mesh = MeshBuilder::default();
    for s in shafts {
        let across = |q: &[Vec3; 4], u: f32, v: f32| q[0].lerp(q[1], u).lerp(q[3].lerp(q[2], u), v);
        let color = Color { a: (s.color.a * 1.5).min(1.0), ..s.color };
        for k in 0..6 {
            let at = [0.25, 0.5, 0.75][k % 3];
            let ends = if k < 3 { [(0.0, at), (1.0, at)] } else { [(at, 0.0), (at, 1.0)] };
            let first = mesh.len() as u16;
            for (q, run) in [(&s.top, 0.0), (&s.foot, 1.0)] {
                for (j, (u, v)) in ends.into_iter().enumerate() {
                    // (A little wider than the opening: its edges are soft.)
                    let middle =
                        across(q, 0.5 * (ends[0].0 + ends[1].0), 0.5 * (ends[0].1 + ends[1].1));
                    let p = middle + (across(q, u, v) - middle) * 1.25;
                    mesh.push(p, vec2(j as f32 * 2.0 - 1.0, run), Vec3::Y, color);
                }
            }
            mesh.indices.extend_from_slice(&[
                first,
                first + 1,
                first + 3,
                first,
                first + 3,
                first + 2,
            ]);
        }
    }
    let params = Params::default();
    LivePart { kind: Kind::Shaft, mesh, tex: None, params, mirrored: false, lamp: false }
}

fn random(k: usize, seed: u32) -> f32 {
    crate::textures::hash(k as i32, 31, 7219 + seed)
}

/// Drops thrown up where falling water lands: `each` from every place, up
/// to `up` metres a second.
pub fn spray(lands: &[Vec3], each: usize, up: f32) -> LivePart {
    let look = Motes {
        motion: 2.0,
        glow: 0.6,
        velocity: Vec3::new(0.0, up, 0.0),
        life: up / 4.9,
        swirl: up * 0.9,
        ..Motes::DRIFT
    };
    let colors = [Color::new(0.85, 0.95, 1.0, 0.8), Color::new(0.85, 0.95, 1.0, 0.5)];
    motes_from(look, lands, each, (0.0025, 0.0055), &colors)
}

/// A card: its four corners share `position` and `normal`.
fn card(mb: &mut MeshBuilder, position: Vec3, normal: Vec4, corners: [Vec2; 4], color: Color) {
    let i = corners.map(|uv| {
        let i = mb.push(position, uv, Vec3::ZERO, color);
        mb.vertices[i as usize].normal = normal;
        i
    });
    mb.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
}

/// The cards of `fires`, the farther ones from the middle first (from
/// inside the hall they are mostly behind the nearer).
pub fn fires(fires: &[Fire]) -> LivePart {
    let mut mesh = MeshBuilder::default();
    for (k, f) in fires.iter().enumerate() {
        let corners = [vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(-1.0, 1.0)];
        let normal = vec4(f.half_width, f.height, random(k, 1), f.wild);
        card(&mut mesh, f.at, normal, corners, WHITE);
    }
    let params = Params::default();
    LivePart { kind: Kind::Fire, mesh, tex: None, params, mirrored: true, lamp: false }
}

const SQUARE: [Vec2; 4] =
    [Vec2::new(-1.0, -1.0), Vec2::new(1.0, -1.0), Vec2::new(1.0, 1.0), Vec2::new(-1.0, 1.0)];

/// `count` motes of `size` metres (from, to) and `colors`, drifting in the
/// box of `look`.
pub fn motes(look: Motes, count: usize, size: (f32, f32), colors: &[Color]) -> LivePart {
    motes_from(look, &[Vec3::ZERO], count, size, colors)
}

/// `count` motes from each of `sources` (rising or thrown).
pub fn motes_from(
    look: Motes,
    sources: &[Vec3],
    count: usize,
    size: (f32, f32),
    colors: &[Color],
) -> LivePart {
    let mut mesh = MeshBuilder::default();
    // (Indices are 16 bits: 16000 cards at most.)
    let total = (count * sources.len()).min(16_000);
    for k in 0..total {
        let position = if look.motion < 0.5 {
            vec3(random(k, 2), random(k, 3), random(k, 4))
        } else {
            sources[k % sources.len()]
        };
        let s = size.0 + (size.1 - size.0) * random(k, 5).powi(2);
        let normal = vec4(random(k, 6), random(k, 7), s, 0.75 + 0.5 * random(k, 8));
        card(&mut mesh, position, normal, SQUARE, colors[k % colors.len()]);
    }
    let params = look.params();
    LivePart { kind: Kind::Motes, mesh, tex: None, params, mirrored: false, lamp: false }
}

/// The uniforms as the shaders declare them (tightly packed floats).
#[repr(C)]
struct Uniforms {
    projection: [f32; 16],
    eye: [f32; 4],
    params: [[f32; 4]; 5],
    clear: [f32; 4],
    fade: [f32; 4],
}

struct Gpu {
    bindings: mq::Bindings,
    count: i32,
}

/// A living part on the graphics card.
pub struct Living {
    pub kind: Kind,
    pub mirrored: bool,
    pub lamp: bool,
    params: Params,
    gpu: Gpu,
    /// (Kept alive as long as the part is drawn.)
    _texture: Texture2D,
}

impl Living {
    pub fn new(part: LivePart, texture: &Texture2D) -> Option<Living> {
        if part.mesh.indices.is_empty() {
            return None;
        }
        let ctx = unsafe { get_internal_gl() }.quad_context;
        let vb = ctx.new_buffer(
            mq::BufferType::VertexBuffer,
            mq::BufferUsage::Immutable,
            mq::BufferSource::slice(&part.mesh.vertices),
        );
        let ib = ctx.new_buffer(
            mq::BufferType::IndexBuffer,
            mq::BufferUsage::Immutable,
            mq::BufferSource::slice(&part.mesh.indices),
        );
        let bindings = mq::Bindings {
            vertex_buffers: vec![vb],
            index_buffer: ib,
            images: vec![texture.raw_miniquad_id()],
        };
        Some(Living {
            kind: part.kind,
            mirrored: part.mirrored,
            lamp: part.lamp,
            params: part.params,
            gpu: Gpu { bindings, count: part.mesh.indices.len() as i32 },
            _texture: texture.clone(),
        })
    }
}

impl Drop for Living {
    fn drop(&mut self) {
        let ctx = unsafe { get_internal_gl() }.quad_context;
        ctx.delete_buffer(self.gpu.bindings.vertex_buffers[0]);
        ctx.delete_buffer(self.gpu.bindings.index_buffer);
    }
}

/// The pipelines of the living scenery.
pub struct Stage {
    water: mq::Pipeline,
    view: mq::Pipeline,
    lava: mq::Pipeline,
    swim: mq::Pipeline,
    shaft: mq::Pipeline,
    stream: mq::Pipeline,
    fire: mq::Pipeline,
    motes: mq::Pipeline,
}

/// What a frame of the living scenery is drawn with.
pub struct Frame {
    pub projection: Mat4,
    pub eye: Vec3,
    pub time: f32,
    pub clear: Vec4,
    /// In a floor's reflection: how fast it fades with height (0: not one).
    pub fade: f32,
    /// The picture drawn into (none: the window) and its size.
    pub target: Option<(mq::RenderPass, i32, i32)>,
}

impl Stage {
    /// Compiles the shaders; none if the card can't (or in the safe mode).
    pub fn new() -> Option<Stage> {
        let stage =
            if crate::dev::flag("SNOOK_LEGEND_SAFE_GRAPHICS") { None } else { Stage::compile() };
        READY.store(stage.is_some(), Ordering::Relaxed);
        stage
    }

    fn compile() -> Option<Stage> {
        let ctx = unsafe { get_internal_gl() }.quad_context;
        let solid = PipelineParams {
            depth_test: Comparison::LessOrEqual,
            depth_write: true,
            cull_face: CullFace::Nothing,
            ..Default::default()
        };
        // Colours already multiplied by how much they cover: one pass both
        // hides what is behind (a flake) and adds light to it (a spark).
        let light = PipelineParams {
            depth_write: false,
            color_blend: Some(BlendState::new(
                Equation::Add,
                BlendFactor::One,
                BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
            )),
            ..solid
        };
        let mut make = |name: &str, vertex: &str, fragment: &str, params: PipelineParams| {
            let uniforms = vec![
                UniformDesc::new("Projection", UniformType::Mat4),
                UniformDesc::new("Eye", UniformType::Float4),
                UniformDesc::new("A", UniformType::Float4),
                UniformDesc::new("B", UniformType::Float4),
                UniformDesc::new("C", UniformType::Float4),
                UniformDesc::new("D", UniformType::Float4),
                UniformDesc::new("E", UniformType::Float4),
                UniformDesc::new("Clear", UniformType::Float4),
                UniformDesc::new("Fade", UniformType::Float4),
            ];
            let meta = mq::ShaderMeta {
                images: vec!["Texture".to_string()],
                uniforms: mq::UniformBlockLayout { uniforms },
            };
            let (upper, lower) = (name.to_uppercase(), "living.rs");
            let vertex = crate::dev::shader(lower, &format!("{upper}_VERTEX"), vertex);
            let fragment = crate::dev::shader(lower, &format!("{upper}_FRAGMENT"), fragment);
            let vertex = format!("{HEAD_VERTEX}{COMMON}{vertex}");
            let fragment = format!("{HEAD_FRAGMENT}{COMMON}{fragment}");
            let source = mq::ShaderSource::Glsl { vertex: &vertex, fragment: &fragment };
            let shader = ctx
                .new_shader(source, meta)
                .map_err(|e| eprintln!("living scenery off ({name}): {e:?}"))
                .ok()?;
            let attributes = [
                mq::VertexAttribute::new("position", mq::VertexFormat::Float3),
                mq::VertexAttribute::new("texcoord", mq::VertexFormat::Float2),
                mq::VertexAttribute::new("color0", mq::VertexFormat::Byte4),
                mq::VertexAttribute::new("normal", mq::VertexFormat::Float4),
            ];
            Some(ctx.new_pipeline(&[mq::BufferLayout::default()], &attributes, shader, params))
        };
        Some(Stage {
            water: make("water", WATER_VERTEX, WATER_FRAGMENT, solid)?,
            view: make("view", VIEW_VERTEX, VIEW_FRAGMENT, solid)?,
            lava: make("lava", VIEW_VERTEX, LAVA_FRAGMENT, solid)?,
            swim: make("swim", SWIM_VERTEX, SWIM_FRAGMENT, solid)?,
            shaft: make("shaft", VIEW_VERTEX, SHAFT_FRAGMENT, light)?,
            stream: make("stream", STREAM_VERTEX, STREAM_FRAGMENT, light)?,
            fire: make("fire", FIRE_VERTEX, FIRE_FRAGMENT, light)?,
            motes: make("motes", MOTES_VERTEX, MOTES_FRAGMENT, light)?,
        })
    }

    /// Draws those of `parts` that `wanted` picks.
    pub fn draw(&self, parts: &[Living], frame: &Frame, wanted: impl Fn(&Living) -> bool) {
        if !parts.iter().any(&wanted) {
            return;
        }
        let mut gl = unsafe { get_internal_gl() };
        // Whatever macroquad has batched goes first, to keep the order.
        gl.flush();
        let ctx = gl.quad_context;
        let (w, h) = match frame.target {
            Some((pass, w, h)) => {
                ctx.begin_pass(Some(pass), mq::PassAction::Nothing);
                (w, h)
            }
            None => {
                ctx.begin_default_pass(mq::PassAction::Nothing);
                let (w, h) = mq::window::screen_size();
                (w as i32, h as i32)
            }
        };
        for part in parts.iter().filter(|p| wanted(p)) {
            ctx.apply_pipeline(match part.kind {
                Kind::Water => &self.water,
                Kind::View => &self.view,
                Kind::Lava => &self.lava,
                Kind::Swim => &self.swim,
                Kind::Shaft => &self.shaft,
                Kind::Stream => &self.stream,
                Kind::Fire => &self.fire,
                Kind::Motes => &self.motes,
            });
            ctx.apply_viewport(0, 0, w, h);
            ctx.apply_scissor_rect(0, 0, w, h);
            ctx.apply_bindings(&part.gpu.bindings);
            let u = Uniforms {
                projection: frame.projection.to_cols_array(),
                eye: frame.eye.extend(frame.time).to_array(),
                params: part.params.0,
                clear: frame.clear.to_array(),
                fade: [frame.fade, !part.kind.solid() as u8 as f32, 0.0, 0.0],
            };
            ctx.apply_uniforms(mq::UniformsSource::table(&u));
            ctx.draw(0, part.gpu.count, 1);
        }
        ctx.end_render_pass();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flame_is_one_card_on_its_foot() {
        let f = Fire { at: vec3(1.0, 2.0, 3.0), height: 0.4, half_width: 0.1, wild: 1.0 };
        let part = fires(&[f, f]);
        assert_eq!((part.mesh.vertices.len(), part.mesh.indices.len()), (8, 12));
        assert!(part.mesh.vertices.iter().all(|v| v.position == f.at && v.normal.y == 0.4));
    }

    #[test]
    fn a_jet_is_two_crossed_sheets() {
        let path = [(vec3(0.0, 1.0, 0.0), 0.02), (vec3(0.1, 0.6, 0.0), 0.02), (Vec3::X, 0.03)];
        let jet = stream(&path, Vec3::ZERO, 0.5, Vec3::ONE);
        assert_eq!((jet.mesh.vertices.len(), jet.mesh.indices.len()), (12, 24));
        assert!(!jet.kind.solid() && Kind::Water.solid());
    }

    #[test]
    fn a_fish_keeps_its_shape_on_its_loop() {
        let (at, along, inward) = (vec3(1.0, 2.0, 3.0), Vec3::Z, Vec3::X);
        let mut mb = MeshBuilder::default();
        mb.push(at + Vec3::Z * 0.1, Vec2::ZERO, Vec3::Y, WHITE);
        swims(&mut mb, 0, (at, along, inward), (1.5, -0.3, 2.0), 0.5);
        let v = &mb.vertices[0];
        assert!((v.position - Vec3::X * 0.1).length() < 1e-5);
        assert_eq!((v.normal, v.uv, v.color[3]), (at.extend(2.0), vec2(1.5, -0.3), 63));
    }

    #[test]
    fn motes_fit_sixteen_bit_indices_and_start_apart() {
        let part = motes(Motes::DRIFT, 90_000, (0.001, 0.002), &[WHITE]);
        assert!(part.mesh.vertices.len() <= u16::MAX as usize);
        // In the box (0..1 of it), not all in one place.
        let xs: Vec<f32> = part.mesh.vertices.iter().map(|v| v.position.x).collect();
        assert!(xs.iter().all(|x| (0.0..=1.0).contains(x)));
        assert!(xs.iter().any(|x| *x < 0.2) && xs.iter().any(|x| *x > 0.8));
    }

    #[test]
    fn what_rises_starts_at_its_sources() {
        let at = [vec3(1.0, 0.0, 0.0), vec3(-1.0, 0.0, 0.0)];
        let look = Motes { motion: 1.0, ..Motes::DRIFT };
        let part = motes_from(look, &at, 5, (0.01, 0.02), &[WHITE]);
        assert_eq!(part.mesh.vertices.len(), 2 * 5 * 4);
        assert!(part.mesh.vertices.iter().all(|v| at.contains(&v.position)));
    }
}
