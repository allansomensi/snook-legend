// The trailer's cut: what is on the stage (stage.html) at each frame.
// 30 frames a second, 120 beats a minute: a beat is 15 frames, a bar 2 s.
// Two layouts of the same cut: wide (1920x1080) and vertical (1080x1920,
// a phone held upright: the titles stacked and kept clear of what the
// phone's apps draw over the top and the bottom of a video).
'use strict';
const FPS = 30;
const Q = new URLSearchParams(location.search);
const WORK = 'file://' + Q.get('work');
const LANG = Q.get('lang') || 'en';
const PT = LANG === 'pt-BR';
const VERT = Q.get('format') === 'vertical';
const SW = VERT ? 1080 : 1920, SH = VERT ? 1920 : 1080;
const L = (en, pt) => (PT ? pt : en);
// Its words for each layout: one line across, or lines stacked.
const T2 = (wide, lines) => (VERT ? lines : wide);
// How wide a text is, in ems of its font (the fonts are loaded already).
const measure = document.createElement('canvas').getContext('2d');
function em(text, weight = 900, family = 'Display', spacing = 0) {
  measure.font = `${weight} 100px ${family}`;
  return measure.measureText(text.toUpperCase()).width / 100 + spacing * [...text].length;
}
// The size at which a line is `max` wide, `cap` at most.
const fit = (text, max, cap, weight, family, spacing) => Math.min(cap, max / em(text, weight, family, spacing));
const M = window.MANIFEST || {};
const ASSETS = '../../../crates/client/assets';
const G = document.getElementById('G');
const V = document.getElementById('V');
const items = [];
// What the sound is mixed from (tools/trailer/mix.py): the shots' own
// sounds where they are shown, and the effects under the titles.
const EDL = { clips: [], sfx: [] };
let pending = [];

// ------------------------------------------------------------------ easing
const clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x));
const lerp = (a, b, k) => a + (b - a) * k;
const eo = (k, p = 3) => 1 - Math.pow(1 - clamp(k), p);
const ei = (k, p = 3) => Math.pow(clamp(k), p);
const eio = (k) => { k = clamp(k); return k * k * (3 - 2 * k); };
const expo = (k) => { k = clamp(k); return k >= 1 ? 1 : 1 - Math.pow(2, -10 * k); };
const rnd = (i) => { const x = Math.sin(i * 127.1 + 311.7) * 43758.5453; return x - Math.floor(x); };

// --------------------------------------------------------------- the stage
function E(html, parent) {
  const d = document.createElement('div');
  d.innerHTML = html.trim();
  const el = d.firstElementChild;
  el.classList.add('dyn');
  (parent || G).appendChild(el);
  return el;
}
const show = (el) => { el.style.display = 'block'; };
function at(t0, t1, fn) { items.push({ t0, t1, fn }); }
function sfx(name, t, gain = 1) { EDL.sfx.push({ name, t, gain }); }
const pad = (i) => String(i).padStart(5, '0');
const frameUrl = (name, i) => `${WORK}/frames/${name}/${pad(i)}.jpg`;
const still = (name) => `${WORK}/stills/${LANG}/${name}.png`;
const phoneStill = (name) => `${WORK}/stills_phone/${LANG}/${name}.png`;
function setImg(img, url) {
  if (img.dataset.u !== url) { img.dataset.u = url; img.src = url; }
  pending.push(img.decode().catch(() => {}));
}
const frames = (name) => (M[name] || {}).frames || 1;
const frameAt = (name, s) => clamp(Math.floor(s * FPS + 1e-4) + 1, 1, frames(name));
// When something happens in a shot's video (s): 'hit', 'strike', 'down.8',
// or the first (second…) thing heard in it: 'sounds.0'.
function ev(name, what, fallback = 0) {
  let v = M[name] || {};
  for (const k of what.split('.')) v = v == null ? v : v[k];
  return typeof v === 'number' ? v : fallback;
}

const tracks = { a: document.getElementById('va'), b: document.getElementById('vb') };
// Upright, a shot fills the height and shows a third of its width: which
// third (0 the left, 1 the right; the middle unless said)…
const VX = {
  open_hall: 0.45, open_cue: 0.36, build_draw: 1.0, build_strike: 0.55, break_impact: 0.36, break_wide: 0.62,
  draw: 0.38, masse_cue: 0.74, jump: 0.36, long_pot: 0.66, c_pot_loft: 0.6, c_masse_low: 0.45, c_strike: 0.34,
  c_bank_rail: 0.62, final_roll: 0.52, final_drop: 0.53,
};
// …and the shots from straight above are turned a quarter instead: the
// table is as tall as the picture.
const TURNED = new Set(['open_top', 'break_top', 'masse', 'c_final_top']);
// A shot on the stage from t0 to t1, from `from` seconds into it.
function clip(name, t0, t1, o = {}) {
  const from = Math.max(0, o.from || 0), rate = o.rate || 1;
  EDL.clips.push({ name, t0, t1, from, rate, gain: o.gain == null ? 1 : o.gain });
  at(t0, t1, (t, d) => {
    const img = tracks[o.track || 'a'];
    setImg(img, frameUrl(name, frameAt(name, from + t * rate)));
    img.style.display = 'block';
    const k = t / d;
    const z = o.zoom ? lerp(o.zoom[0], o.zoom[1], k) : 1;
    const px = o.pan ? lerp(o.pan[0], o.pan[2], k) : 0;
    const py = o.pan ? lerp(o.pan[1], o.pan[3], k) : 0;
    // (A punch on the cut: a little larger for a few frames.)
    const punch = o.punch ? 1 + o.punch * (1 - expo(t / 0.35)) : 1;
    if (VERT && TURNED.has(name)) {
      img.style.width = '1920px'; img.style.height = '1080px';
      img.style.left = (SW - 1920) / 2 + 'px'; img.style.top = (SH - 1080) / 2 + 'px';
      img.style.transformOrigin = '50% 50%';
      img.style.transform = `rotate(90deg) scale(${Math.min(z, 1.3) * punch})`;
    } else if (VERT) {
      const w = (1920 * SH) / 1080, left = -(w - SW) * (o.vx == null ? (VX[name] == null ? 0.5 : VX[name]) : o.vx);
      img.style.width = w + 'px'; img.style.height = SH + 'px';
      img.style.left = left + 'px'; img.style.top = '0px';
      img.style.transformOrigin = `${(SW / 2 - left).toFixed(1)}px 50%`;
      img.style.transform = `scale(${z * punch})`;
    } else {
      img.style.transform = `translate(${px}px,${py}px) scale(${z * punch})`;
    }
    let f = '';
    if (o.dim != null) f += `brightness(${o.dim}) `;
    if (o.blur) f += `blur(${o.blur}px) `;
    img.style.filter = f || 'none';
    img.style.opacity = 1;
  });
}

const flashes = [], shakes = [];
const flash = (t, dur = 0.24, a = 0.7, color = '255,244,220') => flashes.push({ t, dur, a, color });
const shake = (t, dur = 0.5, amp = 14) => shakes.push({ t, dur, amp });

// The bars of the wide picture: on for the opening, away as the game
// opens up, back for the last ball.
const BAR = 138;
function barsAt(T) {
  if (VERT) return 0;
  if (T < 16.0) return BAR;
  if (T < 16.5) return BAR * (1 - eio((T - 16.0) / 0.5));
  if (T < 63.75) return 0;
  if (T < 64.0) return BAR * eio((T - 63.75) / 0.25);
  if (T < 67.0) return BAR;
  if (T < 67.35) return BAR * (1 - eio((T - 67.0) / 0.35));
  return 0;
}
function fadeAt(T) {
  if (T < 1.4) return 1 - eio(T / 1.4);
  if (T >= 11.75 && T < 12.0) return 1;
  if (T >= 74.0) return eio((T - 74.0) / 0.9);
  return 0;
}

async function render(frame) {
  const T = frame / FPS + 1e-6;
  pending = [];
  for (const el of document.querySelectorAll('.dyn')) el.style.display = 'none';
  tracks.a.style.display = 'none';
  tracks.b.style.display = 'none';
  for (const it of items) if (T >= it.t0 && T < it.t1) it.fn(T - it.t0, it.t1 - it.t0, T);
  let sx = 0, sy = 0;
  for (const s of shakes) {
    if (T >= s.t && T < s.t + s.dur) {
      const k = 1 - (T - s.t) / s.dur;
      sx += s.amp * k * k * (rnd(frame * 2.3) - 0.5) * 2;
      sy += s.amp * k * k * (rnd(frame * 3.7 + 9) - 0.5) * 2;
    }
  }
  V.style.transform = `translate(${sx.toFixed(2)}px,${sy.toFixed(2)}px) scale(${sx || sy ? 1.03 : 1})`;
  let fa = 0, fc = '255,244,220';
  for (const f of flashes) {
    if (T >= f.t && T < f.t + f.dur) {
      const a = f.a * (1 - eo((T - f.t) / f.dur, 2));
      if (a > fa) { fa = a; fc = f.color; }
    }
  }
  document.getElementById('flash').style.background = `rgba(${fc},${fa.toFixed(3)})`;
  const b = barsAt(T);
  document.getElementById('bt').style.height = b + 'px';
  document.getElementById('bb').style.height = b + 'px';
  document.getElementById('fade').style.opacity = fadeAt(T);
  await Promise.all(pending);
}
window.render = render;
window.EDL = EDL;

// --------------------------------------------------------------------- type
const chars = (text, cls = '') => [...text].map((c) => `<span class="ch ${cls}">${c}</span>`).join('');
function rise(el, t, d, o = {}) {
  // Letters coming up one after another; gone quickly at the end.
  const cs = el.querySelectorAll('.ch');
  const step = o.step == null ? 0.022 : o.step, dur = o.dur || 0.42;
  cs.forEach((c, i) => {
    const k = expo((t - i * step) / dur);
    c.style.transform = `translateY(${((1 - k) * 0.6).toFixed(3)}em)`;
    c.style.opacity = clamp((t - i * step) / 0.07);
  });
}
const outK = (t, d, len = 0.16) => clamp((d - t) / len);

// A line of the opening: small, wide, breathing in and out.
function tag(text, t0, t1, y = 512, vy = 1340) {
  const el = E(VERT ? `<div class="tag" style="top:${vy}px;font-size:36px">${text}</div>` : `<div class="tag" style="top:${y}px">${text}</div>`);
  at(t0, t1, (t, d) => {
    show(el);
    const a = Math.min(eio(t / 0.9), eio((d - t) / 0.7));
    const ls = lerp(0.5, 0.68, t / d).toFixed(3) + 'em';
    el.style.opacity = a;
    el.style.letterSpacing = ls;
    el.style.paddingLeft = ls;
    el.style.filter = `blur(${((1 - a) * 7).toFixed(2)}px)`;
  });
}

// A title across the middle of the picture.
// (`text`: a line, or lines stacked; `gold`: false for white, or which
// lines are gold. Upright the lines are fitted to the picture's width.)
function bigTitle(text, t0, t1, o = {}) {
  const lines = Array.isArray(text) ? text : [text];
  const sizes = lines.map((l) => (VERT ? fit(l, 940, o.vcap || 200, 900, 'Display', -0.012) : o.size || 190));
  const y = VERT ? (o.vy == null ? 560 : o.vy) : o.y == null ? 430 : o.y;
  const isGold = (i) => (Array.isArray(o.gold) ? o.gold[i] : o.gold !== false);
  const el = E(`<div class="title shadow" style="top:${y}px;color:#fff">${lines.map((l, i) => `<div style="font-size:${sizes[i].toFixed(1)}px;line-height:1">${chars(l, isGold(i) ? 'gold' : '')}</div>`).join('')}</div>`);
  const below = y + sizes.reduce((a, b) => a + b, 0) + sizes[sizes.length - 1] * 0.06;
  const rule = E(`<div class="rule" style="top:${below + (VERT ? 12 : 0)}px"></div>`);
  const sub = o.sub ? E(`<div class="sub" style="top:${below + (VERT ? 46 : 40)}px${VERT ? ';font-size:25px' : ''}">${o.sub}</div>`) : null;
  if (o.sfx !== false) sfx('whoosh_short', t0 + 0.05, 0.8);
  at(t0, t1, (t, d) => {
    show(el); show(rule);
    const out = outK(t, d);
    rise(el, t, d);
    const s = lerp(1.1, 1.0, expo(t / 0.5)) * lerp(1, 1.035, t / d);
    el.style.transform = `scale(${s.toFixed(4)})`;
    el.style.opacity = out;
    el.style.filter = `drop-shadow(0 10px 40px rgba(0,0,0,.75)) blur(${((1 - out) * 10).toFixed(2)}px)`;
    const w = (o.rule || 360) * expo((t - 0.12) / 0.5);
    rule.style.width = w + 'px';
    rule.style.left = SW / 2 - w / 2 + 'px';
    rule.style.opacity = out;
    if (sub) {
      show(sub);
      const a = eio((t - 0.28) / 0.4) * out;
      const ls = (VERT ? lerp(0.2, 0.28, eo((t - 0.28) / 1.2)) : lerp(0.3, 0.44, eo((t - 0.28) / 1.2))).toFixed(3) + 'em';
      sub.style.opacity = a;
      sub.style.letterSpacing = ls;
      sub.style.paddingLeft = ls;
    }
  });
}

// A caption in a corner: a line of gold, a word under it.
// (Upright: at the left, above what a phone's app draws at the bottom.)
function caption(kick, big, t0, t1, o = {}) {
  const right = o.right && !VERT;
  const size = VERT ? fit(big, 930, Math.min(o.size || 150, 136), 900, 'Display', -0.01) : o.size || 150;
  const el = E(`<div class="cap ${right ? 'right' : ''}"${VERT ? ' style="left:66px;bottom:470px"' : ''}><div class="shade"></div>
    <div class="kick"${VERT ? ' style="font-size:24px;letter-spacing:.36em"' : ''}>${kick}</div>
    <div class="line"></div><div class="big" style="font-size:${size.toFixed(1)}px">${chars(big)}</div></div>`);
  const [shade, k, line, b] = el.children;
  if (o.sfx !== false) sfx('whoosh_short', t0 + 0.05, 0.55);
  at(t0, t1, (t, d) => {
    show(el);
    const out = outK(t, d);
    shade.style.opacity = eio(t / 0.3) * out;
    const kk = expo(t / 0.45);
    k.style.clipPath = right ? `inset(0 0 0 ${(100 * (1 - kk)).toFixed(2)}%)` : `inset(0 ${(100 * (1 - kk)).toFixed(2)}% 0 0)`;
    k.style.opacity = out;
    line.style.transform = `scaleX(${expo((t - 0.05) / 0.4).toFixed(4)})`;
    line.style.opacity = out;
    rise(b, t - 0.08, d);
    b.style.opacity = out;
  });
}

// A word that fills the picture, on the beat.
function word(text, t0, t1, o = {}) {
  const lines = Array.isArray(text) ? text : [text];
  const sizes = lines.map((l) => (VERT ? fit(l, 960, 330, 900, 'Display', -0.02) : o.size || 300));
  const top = VERT ? 800 - sizes.reduce((a, b) => a + b, 0) / 2 : o.y == null ? 390 : o.y;
  const el = E(`<div class="word" style="top:${top}px">${lines.map((l, i) => `<div style="font-size:${sizes[i].toFixed(1)}px;line-height:.98">${l}</div>`).join('')}</div>`);
  at(t0, t1, (t, d) => {
    show(el);
    const s = lerp(1.7, 1.0, expo(t / 0.3)) * lerp(1, 1.05, t / d);
    el.style.transform = `scale(${s.toFixed(4)})`;
    el.style.opacity = Math.min(clamp(t / 0.06), outK(t, d, 0.14));
    el.style.letterSpacing = lerp(0.06, -0.02, expo(t / 0.4)).toFixed(4) + 'em';
  });
}

// ------------------------------------------------------------------- scenes
function dust(n, seed) {
  let h = '';
  for (let i = 0; i < n; i++) {
    const s = 2 + rnd(seed + i * 3.1) * 5;
    h += `<div class="dust" data-i="${i}" style="width:${s.toFixed(1)}px;height:${s.toFixed(1)}px"></div>`;
  }
  return h;
}
function moveDust(sc, t, seed) {
  sc.querySelectorAll('.dust').forEach((p) => {
    const i = +p.dataset.i;
    const x = rnd(seed + i * 7.7) * SW + Math.sin(t * 0.6 + i) * 14;
    const y = ((rnd(seed + i * 1.3) * SH - t * (14 + rnd(i) * 30)) % SH + SH) % SH;
    p.style.left = x.toFixed(1) + 'px';
    p.style.top = y.toFixed(1) + 'px';
    p.style.opacity = (0.15 + 0.5 * (0.5 + 0.5 * Math.sin(t * 2 + i * 1.7))) * rnd(seed + i);
  });
}

// The game's name: across, or (upright) its two words one over the other,
// each cut from the wordmark (SNOOK is its first 958 px of 2048, LEGEND
// the rest from 990).
function wordmark(top, width) {
  if (!VERT) {
    return `<div class="wm" style="top:${top}px;width:${width}px"><img src="${ASSETS}/wordmark.png"><div class="shine"></div></div>`;
  }
  const k = 940 / 1058, h = 256 * k;
  const half = (x, w, up) => `<div style="margin:${up}px auto 0;width:${(w * k).toFixed(1)}px;height:${h.toFixed(1)}px;`
    + `background:url(${ASSETS}/wordmark.png) ${(-x * k).toFixed(1)}px 0/${(2048 * k).toFixed(1)}px ${h.toFixed(1)}px no-repeat;`
    + 'filter:drop-shadow(0 16px 44px rgba(0,0,0,.8))"></div>';
  return `<div class="wm" style="top:${top}px;width:940px;aspect-ratio:auto;height:${(2 * h - 30).toFixed(1)}px">${half(0, 958, 0)}${half(990, 1058, -30)}<div class="shine" style="display:none"></div></div>`;
}

// The name, landing.
function logo(t0, t1, subText) {
  const sc = E(`<div class="scene"><div class="fill bg-dark"></div><div class="glow"${VERT ? ' style="top:800px"' : ''}></div>${dust(46, 3)}
    <div class="streak"${VERT ? ' style="top:800px"' : ''}></div>${wordmark(VERT ? 800 : 540, 1300)}
    <div class="sub" style="top:${VERT ? 1075 : 655}px${VERT ? ';font-size:28px' : ''}">${subText}</div></div>`);
  const glow = sc.querySelector('.glow'), streak = sc.querySelector('.streak');
  const wm = sc.querySelector('.wm'), shine = sc.querySelector('.shine'), sub = sc.querySelector('.sub');
  sfx('shimmer', t0 + 0.55, 0.5);
  at(t0, t1, (t, d) => {
    show(sc);
    moveDust(sc, t, 3);
    glow.style.opacity = eio(t / 0.5);
    const s = lerp(1.55, 1.0, expo(t / 0.4)) * lerp(1, 1.045, t / d);
    wm.style.transform = `translate(-50%,-50%) scale(${s.toFixed(4)})`;
    wm.style.opacity = clamp(t / 0.07);
    wm.style.filter = `blur(${((1 - expo(t / 0.3)) * 14).toFixed(2)}px)`;
    streak.style.opacity = Math.max(0, 1 - eo((t - 0.02) / 0.9, 2)) * clamp(t / 0.03);
    streak.style.transform = `scaleX(${lerp(0.3, 1.5, expo(t / 0.6)).toFixed(3)}) scaleY(${lerp(3, 1, expo(t / 0.5)).toFixed(3)})`;
    const k = eio((t - 0.55) / 0.9);
    shine.style.backgroundPosition = `${(100 - 100 * k).toFixed(2)}% 0`;
    shine.style.opacity = t > 0.5 && t < 1.5 ? 1 : 0;
    const a = eio((t - 0.5) / 0.5);
    const ls = (VERT ? lerp(0.24, 0.36, eo((t - 0.5) / 1.4)) : lerp(0.3, 0.46, eo((t - 0.5) / 1.4))).toFixed(3) + 'em';
    sub.style.opacity = a;
    sub.style.letterSpacing = ls;
    sub.style.paddingLeft = ls;
  });
}

// A screen of the game, floating over a soft picture of the table.
// crop: the part of the 1920x1080 still shown; w: its width on the stage;
// x, y: its centre; ry, rx: how it is turned (degrees, from → to).
// (o.v: the same for the upright layout, where it differs.)
function panelScene(src, t0, t1, o) {
  if (VERT) o = { ...o, dx: 0, ...(o.v || {}) };
  const [cx, cy, cw, ch] = o.crop || [0, 0, 1920, 1080];
  const w = o.w, h = (w * ch) / cw, k = w / cw;
  const bg = o.bg || ['open_top', 1.0];
  const back = o.bgSrc || frameUrl(bg[0], frameAt(bg[0], bg[1]));
  const sc = E(`<div class="scene"><img class="footbg" src="${back}" style="width:${SW + 120}px;height:${SH + 120}px;object-fit:cover">
    <div class="vig"></div><div class="persp"><div class="panel" style="left:${o.x - w / 2}px;top:${o.y - h / 2}px;width:${w}px;height:${h}px">
    <img src="${src}" style="left:${-cx * k}px;top:${-cy * k}px;width:${1920 * k}px"></div></div></div>`);
  const panel = sc.querySelector('.panel'), img = panel.querySelector('img'), fbg = sc.querySelector('.footbg');
  const ry = o.ry || [0, 0], rx = o.rx || [0, 0];
  at(t0, t1, (t, d) => {
    show(sc);
    const kk = t / d, inn = expo(t / 0.5);
    const out = o.cutOut ? 1 : outK(t, d, 0.12);
    panel.style.opacity = clamp(t / 0.1) * out;
    panel.style.transform = `translate3d(${((o.dx || 0) * (1 - inn)).toFixed(2)}px,${(70 * (1 - inn)).toFixed(2)}px,${(-260 * (1 - inn)).toFixed(2)}px)`
      + ` rotateY(${lerp(ry[0], ry[1], kk).toFixed(3)}deg) rotateX(${lerp(rx[0], rx[1], kk).toFixed(3)}deg) scale(${lerp(1, o.grow || 1.04, kk).toFixed(4)})`;
    if (o.scroll) img.style.transform = `translateY(${(-o.scroll * k * eio((t - 0.3) / (d - 0.5))).toFixed(2)}px)`;
    fbg.style.transform = `translate(-60px,-60px) scale(${lerp(1.0, 1.08, kk).toFixed(4)})`;
  });
  return sc;
}

// A number that fills a side of the picture, with its word.
function count(num, label, t0, t1, o = {}) {
  const x = o.x == null ? 150 : o.x;
  const el = VERT ? E(`<div style="position:absolute;left:0;right:0;top:200px;text-align:center">
    <div class="gold" style="font:900 300px/0.9 Display;letter-spacing:-.03em;filter:drop-shadow(0 12px 40px rgba(0,0,0,.7))">${num}</div>
    <div style="height:5px;width:150px;background:var(--gold);border-radius:3px;margin:26px auto 26px"></div>
    <div style="font:900 ${fit(label, 900, 92).toFixed(1)}px/1 Display;text-transform:uppercase;white-space:nowrap">${chars(label)}</div>
    ${o.sub ? `<div style="font:600 24px/1 Inter;letter-spacing:.3em;padding-left:.3em;color:#d9cdb4;text-transform:uppercase;margin-top:28px;white-space:nowrap">${o.sub}</div>` : ''}</div>`)
    : E(`<div style="position:absolute;left:${x}px;top:${o.y == null ? 250 : o.y}px;width:${o.w || 700}px">
    <div class="gold" style="font:900 ${o.size || 420}px/0.9 Display;letter-spacing:-.03em;filter:drop-shadow(0 12px 40px rgba(0,0,0,.7))">${num}</div>
    <div style="height:5px;width:150px;background:var(--gold);border-radius:3px;margin:26px 0 26px 8px;transform-origin:0 50%"></div>
    <div style="font:900 ${o.lsize || 86}px/1 Display;text-transform:uppercase;margin-left:6px;white-space:nowrap">${chars(label)}</div>
    ${o.sub ? `<div style="font:600 30px/1 Inter;letter-spacing:.36em;color:#d9cdb4;text-transform:uppercase;margin:28px 0 0 8px;white-space:nowrap">${o.sub}</div>` : ''}</div>`);
  const [n, line, lab, sub] = el.children;
  sfx('text_slam', t0, 0.7);
  at(t0, t1, (t, d) => {
    show(el);
    const out = outK(t, d, 0.12);
    el.style.opacity = out;
    n.style.transform = `scale(${lerp(1.35, 1, expo(t / 0.35)).toFixed(4)})`;
    n.style.transformOrigin = VERT ? '50% 60%' : '20% 60%';
    n.style.opacity = clamp(t / 0.06);
    line.style.transform = `scaleX(${expo((t - 0.1) / 0.4).toFixed(4)})`;
    rise(lab, t - 0.12, d);
    if (sub) sub.style.opacity = eio((t - 0.35) / 0.35);
  });
}

// ---------------------------------------------------------------- the words
const W = {
  tag1: L('Every legend', 'Toda lenda'), tag2: L('starts with', 'começa com'), tag3: L('one shot', 'uma tacada'),
  logoSub: L('3D pool · online', 'sinuca 3D · online'),
  physics: L('REAL PHYSICS', 'FÍSICA DE VERDADE'), physicsSub: L('spin · draw · follow · jump · massé', 'efeito · puxada · seguida · salto · massé'),
  cue: L('Full cue control', 'Controle total do taco'),
  draw: L('DRAW', 'PUXADA'), masse: L('MASSÉ', 'MASSÉ'), jump: L('JUMP', 'SALTO'), bank: L('BANK', 'TABELA'),
  opp: L('OPPONENTS', 'ADVERSÁRIOS'), oppSub: L('each with a style', 'cada um com seu estilo'),
  vsK: L('The tour', 'O circuito'), vs: L('BEAT THEM ALL', 'VENÇA TODOS'),
  rules: L('TWO RULE SETS', 'DUAS REGRAS'),
  r1k: L('Bars and pool halls', 'Bares e salões'), r1: L('Brazilian', 'Brasileira'), r1d: L('Penalty balls.<br>The 8 in a called pocket.', 'Bolas de penalidade.<br>A 8 na caçapa cantada.'),
  r2k: L('World Pool Association', 'Regra da WPA'), r2: L('Official', 'Oficial'), r2d: L('Ball in hand after a foul.<br>Its own rating and ranking.', 'Bola na mão após a falta.<br>Rating e ranking próprios.'),
  online1: L('PLAY', 'JOGUE'), online2: L('ONLINE', 'ONLINE'), onlineSub: L('lounge · chat · friends', 'salão · chat · amigos'),
  ratedK: L('Rated matches', 'Partidas valendo rating'), rated: L('CLIMB', 'SUBA'),
  tourK: L('4, 8 or 16 players', '4, 8 ou 16 jogadores'), tour: L('TOURNAMENTS', 'TORNEIOS'),
  rank1: L('WORLD', 'RANKING'), rank2: L('RANKING', 'MUNDIAL'),
  ach: L('ACHIEVEMENTS', 'CONQUISTAS'), drills: L('DRILLS', 'TREINOS'), drillsSub: L('up to three stars each', 'até três estrelas cada'),
  styleK: L('Cues · balls · cloths · tables', 'Tacos · bolas · panos · mesas'), style: L('YOUR STYLE', 'SEU ESTILO'),
  halls: L('PICK YOUR HALL', 'ESCOLHA SEU SALÃO'),
  any: L('PLAY ANYWHERE', 'JOGUE ONDE QUISER'),
  cross1: L('PC AND PHONE', 'PC E CELULAR'), cross2: L('AT THE SAME TABLE', 'NA MESMA MESA'), crossSub: L('one account · one ranking', 'uma conta · um ranking'),
  chips: L(['Mouse', 'Keyboard', 'Controller', 'Touch'], ['Mouse', 'Teclado', 'Controle', 'Toque']),
  langs: L('27 LANGUAGES', '27 IDIOMAS'),
  w1: L('AIM.', 'MIRE.'), w2: L('SHOOT.', 'BATA.'), w3: L('SINK.', 'ENCAÇAPE.'), w4: L('BE A LEGEND.', 'VIRE LENDA.'),
  free: L('PLAY FREE', 'JOGUE GRÁTIS'),
};

// ------------------------------------------------------------------ the cut

// 0–8: the hall, the table, the cue.
clip('open_hall', 0.0, 2.6, { zoom: [1.0, 1.05] });
clip('open_glide', 2.6, 5.2, { from: 0.25 });
clip('open_top', 5.2, 7.0, { from: 0.5, zoom: [1.06, 1.1] });
clip('open_cue', 7.0, 8.0, { from: 0.1 });
tag(W.tag1, 0.9, 3.1, 800);
tag(W.tag2, 3.3, 5.15, 800, 1040);
tag(W.tag3, 5.3, 6.95, 800, 1010);

// 8–11.75: the stroke coming, faster and faster.
clip('build_draw', 8.0, 9.25, { from: 0.0 });
clip('build_over', 9.25, 10.25, { from: 0.1 });
clip('open_top', 10.25, 10.75, { from: 1.6, zoom: [1.5, 1.56], pan: [-260, 0, -250, 0] });
clip('build_draw', 10.75, 11.25, { from: 1.05 });
clip('build_strike', 11.25, 11.75, { from: ev('build_strike', 'sounds.0', 0.3) - 0.3 });

// 12–14: the break.
clip('break_impact', 12.0, 13.2, { from: ev('break_impact', 'sounds.0', 0.43) - 0.07, zoom: [1.04, 1.0] });
flash(12.0, 0.3, 0.85);
shake(12.05, 0.7, 20);
clip('break_top', 13.2, 14.0, { from: 0.25, punch: 0.05 });
shake(13.2, 0.3, 8);

// 14–16: the name.
logo(14.0, 16.0, W.logoSub);
flash(14.0, 0.32, 0.9);

// 16–26: the physics.
clip('break_wide', 16.0, 18.0, { punch: 0.04 });
flash(16.0, 0.25, 0.6);
bigTitle(T2(W.physics, L(['REAL', 'PHYSICS'], ['FÍSICA', 'DE VERDADE'])), 16.15, 17.85, { size: PT ? 150 : 190, y: 420, vy: 520, sub: W.physicsSub, rule: 420 });
clip('draw', 18.0, 19.6, { from: ev('draw', 'hit', 0.4) - 0.42, punch: 0.03 });
caption(W.cue, W.draw, 18.1, 19.5);
clip('masse_cue', 19.6, 20.4, { from: 0.1 });
clip('masse', 20.4, 22.0, { from: 0.15 });
caption(W.cue, W.masse, 19.7, 21.9);
clip('jump', 22.0, 24.0, { from: 0.0, punch: 0.03 });
caption(W.cue, W.jump, 22.1, 23.9);
clip('bank', 24.0, 25.4, { from: 0.35 });
caption(W.cue, W.bank, 24.1, 25.3);
clip('long_pot', 25.4, 26.0, { from: ev('long_pot', 'down.1', 1.5) - 0.42 });

// 26–32: the opponents, the rules.
panelScene(still('setup-free'), 26.0, 28.0, { crop: [212, 46, 1500, 990], w: 1080, x: 1300, y: 545, ry: [-16, -9], rx: [3, 1], dx: 240, bg: ['open_top', 0.5],
  v: { crop: [232, 160, 856, 850], w: 960, x: 540, y: 1190, ry: [0, 0], rx: [6, 2] } });
count('15', W.opp, 26.0, 28.0, { x: 120, y: 240, sub: W.oppSub, lsize: PT ? 72 : 80 });
flash(26.0, 0.2, 0.3);
if (VERT) {
  panelScene(still('match-intro-computer'), 28.0, 30.0, { crop: [262, 250, 1396, 560], w: 1010, x: 540, y: 850, rx: [5, 1], grow: 1.06, bgSrc: still('match-intro-computer') });
} else {
  at(28.0, 30.0, (() => {
    const sc = E(`<div class="scene"><img src="${still('match-intro-computer')}" style="position:absolute;left:0;top:-80px;width:1920px;transform-origin:50% 36%"><div class="vig"></div></div>`);
    const img = sc.querySelector('img');
    return (t, d) => { show(sc); img.style.transform = `scale(${(lerp(1.2, 1.08, expo(t / 0.5)) * lerp(1, 1.03, t / d)).toFixed(4)})`; };
  })());
}
flash(28.0, 0.22, 0.3);
caption(W.vsK, W.vs, 28.15, 29.9, { size: 110 });
at(30.0, 32.0, (() => {
  const place = (i) => (VERT ? `left:80px;top:${560 + i * 400}px;width:920px;height:350px;padding:46px 54px` : `left:${230 + i * 760}px`);
  const sc = E(`<div class="scene"><img class="footbg" src="${frameUrl('break_top', frameAt('break_top', 1.2))}" style="width:${SW + 120}px;height:${SH + 120}px;object-fit:cover"><div class="vig"></div>
    <div class="rcard" style="${place(0)}"><div class="k">${W.r1k}</div><div class="n gold">${W.r1}</div><div class="d">${W.r1d}</div></div>
    <div class="rcard" style="${place(1)}"><div class="k">${W.r2k}</div><div class="n gold">${W.r2}</div><div class="d">${W.r2d}</div></div></div>`);
  const cards = sc.querySelectorAll('.rcard');
  return (t, d) => {
    show(sc);
    cards.forEach((c, i) => {
      const k = expo((t - 0.12 - i * 0.14) / 0.5), dir = i ? 1 : -1;
      c.style.transform = `translateX(${(dir * 260 * (1 - k)).toFixed(2)}px) scale(${lerp(1, 1.025, t / d).toFixed(4)})`;
      c.style.opacity = clamp((t - 0.12 - i * 0.14) / 0.12) * outK(t, d, 0.12);
    });
  };
})());
bigTitle(W.rules, 30.0, 31.95, { size: 110, y: 130, vy: 320, vcap: 130, rule: 300 });

// 32–44: online.
panelScene(still('lounge-players'), 32.0, 34.0, { crop: [0, 0, 1920, 1080], w: 1010, x: 1395, y: 560, ry: [-15, -8], rx: [3, 1], dx: 260, bg: ['open_hall', 1.0],
  v: { crop: [0, 0, 880, 1010], w: 900, x: 540, y: 1310, ry: [0, 0], rx: [6, 2] } });
flash(32.0, 0.25, 0.65);
sfx('text_slam', 32.0, 0.8);
if (VERT) bigTitle([W.online1, W.online2], 32.0, 34.0, { vy: 230, vcap: 210, gold: [false, true], sub: W.onlineSub, sfx: false });
if (!VERT) at(32.0, 34.0, (() => {
  const el = E(`<div style="position:absolute;left:112px;top:270px"><div style="font:900 190px/0.95 Display;color:#fff;filter:drop-shadow(0 10px 40px rgba(0,0,0,.8))">${chars(W.online1)}</div>
    <div style="font:900 190px/0.95 Display;filter:drop-shadow(0 10px 40px rgba(0,0,0,.8))">${chars(W.online2, 'gold')}</div>
    <div style="height:5px;width:150px;background:var(--gold);border-radius:3px;margin:34px 0 28px 6px;transform-origin:0 50%"></div>
    <div style="font:600 30px/1 Inter;letter-spacing:.36em;color:#d9cdb4;text-transform:uppercase;margin-left:8px;white-space:nowrap">${W.onlineSub}</div></div>`);
  const [a, b, line, sub] = el.children;
  return (t, d) => {
    show(el);
    el.style.opacity = outK(t, d, 0.12);
    rise(a, t, d); rise(b, t - 0.1, d);
    line.style.transform = `scaleX(${expo((t - 0.2) / 0.4).toFixed(4)})`;
    sub.style.opacity = eio((t - 0.4) / 0.35);
  };
})());
panelScene(still('profile-rating'), 34.0, 36.0, { crop: [240, 28, 1440, 1022], w: 980, x: 590, y: 545, ry: [14, 8], rx: [3, 1], dx: -260, bg: ['break_wide', 1.2],
  v: { w: 1000, x: 540, y: 820, ry: [0, 0], rx: [6, 2] } });
caption(W.ratedK, W.rated, 34.1, 35.9, { right: true, size: 170 });
clip('arena', 36.0, 38.0, { from: 0.0, punch: 0.03 });
flash(36.0, 0.2, 0.3);
caption(W.tourK, W.tour, 36.1, 37.9, { size: PT ? 150 : 130 });
panelScene(still('ranking'), 38.0, 40.0, { crop: [300, 48, 1320, 984], w: 960, x: 1400, y: 545, ry: [-14, -8], rx: [3, 1], dx: 240, bg: ['arena', 1.5],
  v: { w: 1000, x: 540, y: 1150, ry: [0, 0], rx: [6, 2] } });
if (VERT) bigTitle([W.rank1, W.rank2], 38.0, 40.0, { vy: 240, vcap: 190, gold: [false, true], sfx: false });
if (!VERT) at(38.0, 40.0, (() => {
  const el = E(`<div style="position:absolute;left:112px;top:330px"><div style="font:900 150px/0.98 Display;color:#fff;filter:drop-shadow(0 10px 40px rgba(0,0,0,.8))">${chars(W.rank1)}</div>
    <div style="font:900 150px/0.98 Display;filter:drop-shadow(0 10px 40px rgba(0,0,0,.8))">${chars(W.rank2, 'gold')}</div>
    <div style="height:5px;width:150px;background:var(--gold);border-radius:3px;margin:34px 0 0 6px;transform-origin:0 50%"></div></div>`);
  const [a, b, line] = el.children;
  return (t, d) => {
    show(el);
    el.style.opacity = outK(t, d, 0.12);
    rise(a, t, d); rise(b, t - 0.1, d);
    line.style.transform = `scaleX(${expo((t - 0.2) / 0.4).toFixed(4)})`;
  };
})());
sfx('whoosh_short', 38.05, 0.6);
panelScene(still('profile-achievements'), 40.0, 41.0, { crop: [250, 496, 1420, 470], w: 1120, x: 1300, y: 560, ry: [-13, -9], rx: [3, 1], dx: 200, bg: ['break_wide', 0.6], cutOut: true,
  v: { w: 1010, x: 540, y: 1090, ry: [0, 0], rx: [6, 2] } });
count('68', W.ach, 40.0, 41.0, { x: 120, y: 250, size: 400, lsize: PT ? 78 : 64 });
panelScene(still('setup-drills'), 41.0, 42.0, { crop: [212, 46, 1500, 990], w: 1060, x: 1330, y: 545, ry: [-13, -9], rx: [3, 1], dx: 200, bg: ['open_top', 2.0], cutOut: true,
  v: { w: 1000, x: 540, y: 1200, ry: [0, 0], rx: [6, 2] } });
count('24', W.drills, 41.0, 42.0, { x: 120, y: 250, size: 400, sub: W.drillsSub });
// The showroom: three cues close up, a set of balls.
at(42.0, 44.0, (() => {
  // (Its picture, where it is looked at, and upright the part of its width shown.)
  const shots = [['showroom-cue-royal-butt', '30% 45%', 0.1], ['showroom-cue-filigree-joint', '45% 45%', 0.2],
    ['showroom-cue-chrome-butt', '30% 45%', 0.1], ['showroom-balls-galaxy', '72% 68%', 0.75]];
  const wide = (1920 * SH) / 1080;
  const sc = E(`<div class="scene" style="background:#000">${shots.map(([n, o, vx]) => (VERT
    ? `<img src="${WORK}/stills/pt-BR/${n}.png" style="position:absolute;left:${(-(wide - SW) * vx).toFixed(1)}px;top:0;width:${wide.toFixed(1)}px;max-width:none;transform-origin:${((SW / 2 + (wide - SW) * vx) / wide * 100).toFixed(2)}% 30%">`
    : `<img src="${WORK}/stills/pt-BR/${n}.png" style="position:absolute;left:0;top:0;width:1920px;transform-origin:${o}">`)).join('')}<div class="vig"></div></div>`);
  const imgs = sc.querySelectorAll('img');
  return (t, d) => {
    show(sc);
    const n = shots.length, i = Math.min(n - 1, Math.floor(t / (d / n))), lt = t - i * (d / n), k = lt / (d / n);
    imgs.forEach((im, j) => { im.style.display = j === i ? 'block' : 'none'; });
    const z = VERT ? lerp(1.12, 1.04, expo(lt / 0.35)) * lerp(1, 1.04, k)
      : i === n - 1 ? lerp(1.5, 1.38, expo(lt / 0.4)) * lerp(1, 1.04, k) : lerp(1.3, 1.2, expo(lt / 0.35)) * lerp(1, 1.04, k);
    imgs[i].style.transform = `translateX(${(i === n - 1 ? 0 : lerp(60, -60, k)).toFixed(2)}px) scale(${z.toFixed(4)})`;
  };
})());
flash(42.0, 0.2, 0.25);
caption(W.styleK, W.style, 42.1, 43.9, { size: 140 });

// 44–48: the halls, one on each half beat.
for (let i = 0; i < 16; i++) clip(`hall_${String(i).padStart(2, '0')}`, 44 + i * 0.25, 44 + (i + 1) * 0.25, { punch: 0.02 });
bigTitle(T2(W.halls, L(['PICK', 'YOUR HALL'], ['ESCOLHA', 'SEU SALÃO'])), 44.0, 47.75, { size: PT ? 132 : 160, y: 440, vy: 640, gold: false, rule: 420, sfx: false });
flash(44.0, 0.2, 0.35);

// 48–56: every platform.
(() => {
  const dk = `desk_${LANG}`, ph = `phone_${LANG}`;
  // (Where each stands: its middle, the floor under it, its screen's width.)
  const DEV = VERT ? [
    { kind: 'monitor', name: 'WINDOWS', x: 285, f: 900, w: 440, src: still('menu-online') },
    { kind: 'monitor', name: 'LINUX', x: 795, f: 900, w: 440, src: still('lounge-players') },
    { kind: 'laptop', name: 'macOS', x: 290, f: 1300, w: 400, video: dk },
    { kind: 'phone', name: 'ANDROID', x: 800, f: 1300, w: 440, video: ph, h: 198 },
  ] : [
    { kind: 'monitor', name: 'WINDOWS', x: 240, f: 690, w: 420, src: still('menu-online') },
    { kind: 'monitor', name: 'LINUX', x: 699, f: 690, w: 420, src: still('lounge-players') },
    { kind: 'laptop', name: 'macOS', x: 1184, f: 690, w: 408, video: dk },
    { kind: 'phone', name: 'ANDROID', x: 1675, f: 690, w: 400, video: ph, h: 180 },
  ];
  let h = `<div class="scene"><div class="fill" style="background:radial-gradient(ellipse 80% 62% at 50% 58%,#1b3323 0%,#0b120d 52%,#030303 100%)"></div>
    <div class="glow" style="top:64%;opacity:.5"></div>${dust(36, 11)}<div id="world" style="position:absolute;inset:0;transform-origin:${VERT ? '540px 1150px' : '1430px 560px'}">`;
  DEV.forEach((v, i) => {
    const FLOOR = v.f;
    const sh = v.h || Math.round((v.w * 9) / 16);
    const inner = `<div class="scr" style="width:${v.w}px;height:${sh}px"><img ${v.src ? `src="${v.src}"` : ''}><div class="gl"></div></div>`;
    const body = v.kind === 'monitor' ? `<div class="body">${inner}</div><div class="neck"></div><div class="base"></div>`
      : v.kind === 'laptop' ? `<div class="body">${inner}</div><div class="deck"></div>` : `<div class="body">${inner}</div>`;
    h += `<div class="dev ${v.kind}" data-i="${i}" style="left:${v.x}px;bottom:${SH - FLOOR}px;transform:translateX(-50%)">${body}</div>
      <div class="dlabel" data-i="${i}" style="left:${v.x - 220}px;width:440px;top:${FLOOR + (VERT ? 40 : 50)}px">${v.name}</div>
      <div class="dtick" data-i="${i}" style="left:${v.x - 40}px;width:80px;top:${FLOOR + (VERT ? 100 : 112)}px"></div>`;
  });
  const anyLines = L(['PLAY', 'ANYWHERE'], ['JOGUE', 'ONDE QUISER']);
  h += VERT ? `</div>
    <div id="anyT" class="title shadow" style="top:600px">${anyLines.map((l) => `<div style="font-size:${fit(l, 940, 210, 900, 'Display', -0.012).toFixed(1)}px;line-height:1">${chars(l, 'gold')}</div>`).join('')}</div>
    <div id="cross" style="position:absolute;left:0;right:0;top:230px;text-align:center">
      <div class="title shadow" style="position:relative"><div style="color:#fff;font-size:${fit(W.cross1, 940, 124).toFixed(1)}px;line-height:1">${chars(W.cross1)}</div><div style="font-size:${fit(W.cross2, 940, 124).toFixed(1)}px;line-height:1.04">${chars(W.cross2, 'gold')}</div></div>
      <div style="height:5px;width:260px;background:var(--gold);border-radius:3px;margin:24px auto 24px"></div>
      <div style="font:600 24px/1 Inter;letter-spacing:.32em;padding-left:.32em;color:#d9cdb4;text-transform:uppercase;white-space:nowrap">${W.crossSub}</div></div>
    <div id="chips" style="position:absolute;left:0;right:0;top:1428px;display:flex;justify-content:center;gap:14px"></div>
    <div id="langs" class="title shadow" style="top:270px;font-size:${fit(W.langs, 900, 136).toFixed(1)}px">${chars(W.langs, 'gold')}</div></div>` : `</div>
    <div id="anyT" class="title shadow" style="top:400px;font-size:${PT ? 150 : 176}px">${chars(W.any, 'gold')}</div>
    <div id="cross" style="position:absolute;left:0;top:96px;width:1920px;text-align:center">
      <div class="title shadow" style="position:relative;font-size:${PT ? 104 : 96}px"><span style="color:#fff">${chars(W.cross1)}</span><span class="ch"> </span><span>${chars(W.cross2, 'gold')}</span></div>
      <div style="height:5px;width:300px;background:var(--gold);border-radius:3px;margin:26px auto 26px"></div>
      <div style="font:600 30px/1 Inter;letter-spacing:.4em;padding-left:.4em;color:#d9cdb4;text-transform:uppercase;white-space:nowrap">${W.crossSub}</div></div>
    <div id="chips" style="position:absolute;left:0;top:872px;width:1920px;display:flex;justify-content:center;gap:34px"></div>
    <div id="langs" class="title shadow" style="top:120px;font-size:120px">${chars(W.langs, 'gold')}</div></div>`;
  const sc = E(h);
  const world = sc.querySelector('#world'), anyT = sc.querySelector('#anyT'), cross = sc.querySelector('#cross');
  const devs = [...sc.querySelectorAll('.dev')], labels = [...sc.querySelectorAll('.dlabel')], ticks = [...sc.querySelectorAll('.dtick')];
  const langs = sc.querySelector('#langs'), chipBox = sc.querySelector('#chips');
  const chipEls = W.chips.map((c) => {
    const e = document.createElement('div');
    e.className = 'chip'; e.style.position = 'relative'; e.textContent = c;
    if (VERT) { e.style.font = '700 21px/1 Inter'; e.style.letterSpacing = '.22em'; e.style.padding = '15px 20px 15px 25px'; }
    chipBox.appendChild(e);
    return e;
  });
  const vids = DEV.map((v, i) => (v.video ? devs[i].querySelector('.scr img') : null));
  sfx('text_slam', 48.0, 0.9);
  [50.0, 50.5, 51.0, 51.5].forEach((t) => sfx('text_tick', t, 0.9));
  sfx('whoosh_mid', 52.05, 0.7);
  sfx('whoosh_mid', 53.95, 0.6);
  [54.0, 54.25, 54.5, 54.75].forEach((t) => sfx('text_tick', t, 0.7));
  at(48.0, 56.0, (t, d) => {
    show(sc);
    moveDust(sc, t, 11);
    // The same game on the laptop and on the phone.
    DEV.forEach((v, i) => { if (v.video) setImg(vids[i], frameUrl(v.video, frameAt(v.video, 3.2 + t * 0.8))); });
    // The title, then up and away to make room.
    rise(anyT, t, d);
    const up = eio((t - 1.05) / 0.6);
    anyT.style.transform = VERT
      ? `translateY(${(-420 * up).toFixed(2)}px) scale(${(lerp(1.1, 1, expo(t / 0.5)) * lerp(1, 0.7, up)).toFixed(4)})`
      : `translateY(${(-290 * up).toFixed(2)}px) scale(${(lerp(1.1, 1, expo(t / 0.5)) * lerp(1, 0.56, up)).toFixed(4)})`;
    anyT.style.opacity = 1 - eio((t - 3.75) / 0.25);
    // The devices come up one after another.
    devs.forEach((dv, i) => {
      const k = expo((t - 1.05 - i * 0.1) / 0.6);
      const dim = t > 4 && t < 6 && i < 2 ? lerp(1, 0.22, eio((t - 4) / 0.3)) * 1 + (t > 5.75 ? eio((t - 5.75) / 0.25) * 0.78 : 0) : 1;
      dv.style.transform = `translateX(-50%) translateY(${(140 * (1 - k)).toFixed(2)}px) scale(${lerp(0.9, 1, k).toFixed(4)})`;
      dv.style.opacity = clamp((t - 1.05 - i * 0.1) / 0.15) * dim;
      dv.querySelector('.scr').style.filter = `brightness(${lerp(0.15, 1, eio((t - 1.3 - i * 0.1) / 0.4)).toFixed(3)})`;
      // Its name, on the beat.
      const lt = t - (2.0 + i * 0.5), lk = expo(lt / 0.3);
      labels[i].style.opacity = clamp(lt / 0.05) * dim;
      labels[i].style.transform = `translateY(${(26 * (1 - lk)).toFixed(2)}px) scale(${lerp(1.25, 1, lk).toFixed(4)})`;
      labels[i].style.color = lt >= 0 && lt < 0.5 ? '#fff' : '#f6ecd6';
      ticks[i].style.transform = `scaleX(${expo((lt - 0.05) / 0.3).toFixed(4)})`;
      ticks[i].style.opacity = (lt > 0 ? 1 : 0) * dim;
    });
    // In on the laptop and the phone: the same table.
    const zin = eio((t - 3.8) / 0.55), zout = eio((t - 5.7) / 0.5);
    const z = lerp(1, VERT ? 1.04 : 1.26, zin - zout);
    world.style.transform = VERT ? `scale(${z.toFixed(4)})`
      : `translate(${(-150 * (zin - zout)).toFixed(2)}px,${(70 * (zin - zout)).toFixed(2)}px) scale(${z.toFixed(4)})`;
    const cin = t - 4.15;
    cross.style.display = cin > 0 && t < 5.85 ? 'block' : 'none';
    if (cin > 0) {
      const [a, line, sub] = cross.children;
      rise(a, cin, d, { step: 0.014 });
      line.style.transform = `scaleX(${expo((cin - 0.2) / 0.4).toFixed(4)})`;
      sub.style.opacity = eio((cin - 0.4) / 0.35);
      cross.style.opacity = clamp((5.85 - t) / 0.12);
    }
    // (The two that share the table, lit.)
    const pulse = cin > 0 && t < 5.8 ? 0.5 + 0.5 * Math.sin(cin * 9) : 0;
    [2, 3].forEach((i) => {
      devs[i].querySelector('.body').style.boxShadow = `0 0 0 ${(1.5 + 2.5 * pulse).toFixed(2)}px rgba(232,194,106,${(0.14 + 0.8 * pulse).toFixed(3)}),0 0 ${(50 * pulse).toFixed(1)}px rgba(232,186,96,${(0.5 * pulse).toFixed(3)}),0 30px 70px rgba(0,0,0,.7)`;
    });
    // How it is played, and in how many languages.
    chipEls.forEach((c, i) => {
      const lt = t - (6.0 + i * 0.25), k = expo(lt / 0.3);
      c.style.opacity = clamp(lt / 0.05);
      c.style.transform = `translateY(${(30 * (1 - k)).toFixed(2)}px) scale(${lerp(1.2, 1, k).toFixed(4)})`;
    });
    const lt = t - 6.0;
    langs.style.display = lt > 0 ? 'block' : 'none';
    if (lt > 0) { rise(langs, lt, d); langs.style.transform = `scale(${lerp(1.12, 1, expo(lt / 0.4)).toFixed(4)})`; }
  });
  sfx('text_slam', 54.0, 0.8);
})();
flash(48.0, 0.3, 0.8);
flash(52.0, 0.18, 0.18);

// 56–64: everything at once, on every beat.
const FAST = [
  ['c_break_side', 0.05], ['c_jump_front', 0.1], ['c_pot_loft', 0.16], ['c_masse_low', 0.1],
  ['c_strike', 0.16], ['c_long_chase', 0.1], ['c_bank_rail', 0.1], ['long_pot', ev('long_pot', 'down.1', 1.5) - 0.3],
  ['break_impact', ev('break_impact', 'sounds.0', 0.43) + 0.3], ['jump', 0.6], ['arena', 1.2], ['c_final_top', 0.16],
  ['draw', ev('draw', 'hit', 0.4) - 0.1], ['masse', 1.3], ['break_top', 0.55], ['bank', 1.45],
];
FAST.forEach(([n, from], i) => clip(n, 56 + i * 0.5, 56.5 + i * 0.5, { from, punch: 0.05, gain: 0.8 }));
[56, 58, 60, 62].forEach((t) => flash(t, 0.22, t === 56 ? 0.65 : 0.38));
word(W.w1, 56.0, 57.0);
word(W.w2, 58.0, 59.0);
word(W.w3, 60.0, 61.0, { size: PT ? 250 : 300, y: PT ? 410 : 390 });
word(T2(W.w4, L(['BE A', 'LEGEND.'], ['VIRE', 'LENDA.'])), 62.0, 63.75, { size: PT ? 230 : 200, y: 420 });
[56, 58, 60, 62].forEach((t) => sfx('text_slam', t, 0.8));

// 64–67: the 8, alone.
clip('final_roll', 64.0, 65.0, { from: ev('final_roll', 'sounds.0', 0.04) - 0.04, gain: 1.6 });
clip('final_drop', 65.0, 67.0, { from: ev('final_drop', 'sounds.0', 2.15) - 1.73, gain: 1.6 });
flash(64.0, 0.25, 0.5);

// 67–75: the name, and where to get it.
(() => {
  const sc = VERT ? E(`<div class="scene"><div class="fill bg-dark"></div><div class="glow" style="top:560px"></div>${dust(50, 21)}
    <div class="streak" style="top:560px"></div>${wordmark(560, 940)}
    <div class="free" style="top:840px;font-size:${fit(W.free, 900, 132).toFixed(1)}px">${chars(W.free)}</div>
    <div class="plat" style="top:1030px;font-size:34px;line-height:1.9">WINDOWS<i>·</i>macOS<br>LINUX<i>·</i>ANDROID</div>
    <div class="url" style="top:1230px;font-size:84px">snooklegend.app</div></div>`)
    : E(`<div class="scene"><div class="fill bg-dark"></div><div class="glow" style="top:42%"></div>${dust(50, 21)}
    <div class="streak" style="top:340px"></div>${wordmark(340, 1240)}
    <div class="free" style="top:500px">${chars(W.free)}</div>
    <div class="plat" style="top:690px">WINDOWS<i>·</i>macOS<i>·</i>LINUX<i>·</i>ANDROID</div>
    <div class="url" style="top:800px">snooklegend.app</div></div>`);
  const glow = sc.querySelector('.glow'), streak = sc.querySelector('.streak'), wm = sc.querySelector('.wm');
  const shine = sc.querySelector('.shine'), free = sc.querySelector('.free'), plat = sc.querySelector('.plat'), url = sc.querySelector('.url');
  sfx('shimmer', 69.3, 0.5);
  sfx('whoosh_short', 67.6, 0.5);
  sfx('text_tick', 68.2, 0.6);
  sfx('text_tick', 68.8, 0.6);
  at(67.0, 76.0, (t, d) => {
    show(sc);
    moveDust(sc, t, 21);
    glow.style.opacity = eio(t / 0.5) * 0.9;
    const s = lerp(1.6, 1.0, expo(t / 0.42)) * lerp(1, 1.03, t / 8);
    wm.style.transform = `translate(-50%,-50%) scale(${s.toFixed(4)})`;
    wm.style.opacity = clamp(t / 0.07);
    wm.style.filter = `blur(${((1 - expo(t / 0.3)) * 14).toFixed(2)}px)`;
    streak.style.opacity = Math.max(0, 1 - eo((t - 0.02) / 0.9, 2)) * clamp(t / 0.03);
    streak.style.transform = `scaleX(${lerp(0.3, 1.5, expo(t / 0.6)).toFixed(3)}) scaleY(${lerp(3, 1, expo(t / 0.5)).toFixed(3)})`;
    const k = eio((t - 2.3) / 1.0);
    shine.style.backgroundPosition = `${(100 - 100 * k).toFixed(2)}% 0`;
    shine.style.opacity = t > 2.25 && t < 3.4 ? 1 : 0;
    rise(free, t - 0.55, d);
    free.style.color = '#fff';
    const pk = expo((t - 1.2) / 0.5);
    plat.style.opacity = clamp((t - 1.2) / 0.25);
    plat.style.transform = `translateY(${(22 * (1 - pk)).toFixed(2)}px)`;
    const uk = expo((t - 1.8) / 0.5);
    url.style.opacity = clamp((t - 1.8) / 0.25);
    url.style.transform = `translateY(${(22 * (1 - uk)).toFixed(2)}px) scale(${lerp(1, 1.02, t / 8).toFixed(4)})`;
  });
})();
flash(67.0, 0.4, 0.95);
