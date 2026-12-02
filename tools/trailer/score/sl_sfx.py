"""SFX kit for the Snook Legend trailer (all synthesised, peak-normalised to -3 dBFS)."""
import os

import numpy as np
import soundfile as sf

import sl_inst as I
from sl_dsp import (SR, TAU, biq, bp, convolve_ir, dbg, fade, hp, lp, m2f, make_ir, noise, pan, ramp_in,
                    rng_for, sec, stereo, sweep, todb, tvec)


def _wet(x, ir, wet_db, tail):
    """Bake reverb into a one-shot: returns dry + wet with `tail` seconds of ring-out."""
    n = x.shape[-1] + sec(tail)
    buf = np.zeros((2, n))
    buf[:, :x.shape[-1]] = x
    return buf + convolve_ir(buf, ir) * dbg(wet_db)


def _clean(x):
    """Sub-sonic HP, mono lows, 18 kHz band limit (same clean-up as the score)."""
    x = hp(x, 25.0, 4)
    m, s = 0.5 * (x[0] + x[1]), 0.5 * (x[0] - x[1])
    s = hp(s, 125.0, 4)
    return lp(np.stack([m + s, m - s]), 18000.0, 8)


def _env_peak_time(x, smooth=0.003):
    """Time of the maximum of the smoothed stereo envelope."""
    e = np.abs(x).max(axis=0)
    k = max(1, sec(smooth))
    e = np.convolve(e, np.ones(k) / k, 'same')
    return float(np.argmax(e) / SR)


def text_slam(rng):
    n = sec(0.42)
    t = tvec(n)
    f = 46.0 + 70.0 * np.exp(-t / 0.03)
    ph = TAU * np.cumsum(f) / SR
    sub = np.cos(ph - ph[sec(I.T_PK)]) * np.exp(-t / 0.075) * ramp_in(n, I.T_PK)
    x = stereo(np.tanh(sub * 2.0))
    met = np.zeros((2, n))
    for _ in range(14):                                   # tight inharmonic metal cluster
        fm = 700.0 * (5200.0 / 700.0) ** rng.random()
        p = np.sin(TAU * fm * t + rng.uniform(0, TAU)) * np.exp(-t / rng.uniform(0.02, 0.07))
        met += pan(p, rng.uniform(-0.7, 0.7))
    x += met * 0.09 * ramp_in(n, 0.0008)
    x += bp(noise(rng, n, 2, 0.4), 800.0, 9000.0, 1) * np.exp(-t / 0.006) * ramp_in(n, 0.0005) * 0.7
    x += stereo(0.5 * np.exp(-((t - I.T_PK) / 0.00035) ** 2))
    return fade(x, 0, 0.08)


def text_tick(rng):
    n = sec(0.04)
    t = tvec(n)
    x = I.clack(1.0, rng, 1.25, 0.0)[:, :n]
    x += stereo(hp(noise(rng, n, 1), 6000.0, 2) * np.exp(-t / 0.003) * ramp_in(n, 0.0004)) * 0.25
    return fade(x, 0, 0.012)


def shimmer(rng):
    n = sec(1.5)
    t = tvec(n)
    u = t / 1.5
    x = np.zeros((2, n))
    base = [86, 90, 93, 98, 102, 105, 110]                # D6 .. D8, D-major-ish sparkle (logo shine)
    for _ in range(46):
        f = float(m2f(rng.choice(base))) * 2 ** (rng.uniform(-8, 8) / 1200) * rng.choice([1, 1, 2])
        if f > 13000:
            f /= 2
        t0 = rng.uniform(0.0, 1.05) ** 1.3
        i = sec(t0)
        tt = t[:n - i]
        g = np.sin(TAU * f * tt + rng.uniform(0, TAU)) * np.exp(-tt / rng.uniform(0.08, 0.35)) * ramp_in(n - i, 0.004)
        x[:, i:] += pan(g, rng.uniform(-1, 1)) * rng.uniform(0.4, 1.0) * (0.4 + 0.6 * np.exp(-((t0 - 0.35) / 0.4) ** 2))
    airy = bp(noise(rng, n, 2, 0.0), 6500.0, 14000.0, 1) * np.sin(np.pi * np.clip(u, 0, 1)) ** 2 \
        * np.exp(-((u - 0.35) / 0.3) ** 2)
    x = x * 0.12 + airy * 0.35
    return fade(hp(x, 2500.0, 2), 0.03, 0.35)


def glitch_stutter(rng):
    """Digital stutter: a bright grain repeated with shrinking length, sample-and-hold
    decimation on the later repeats, hard gates in between."""
    n = sec(0.25)
    src_n = sec(0.06)
    t = tvec(src_n)
    src = I.unison(m2f(74), src_n, 5, 20.0, rng, spread=0.9, pulse=0.5)
    src += bp(noise(rng, src_n, 2, 0.3), 1500.0, 9000.0, 1) * 0.8
    src = lp(src, 9000.0, 2)
    out = np.zeros((2, n))
    lens = [0.040, 0.040, 0.030, 0.030, 0.020, 0.020, 0.015, 0.015, 0.010, 0.010, 0.010, 0.010]
    pos = 0.0
    for k, L in enumerate(lens):
        m = sec(L * 0.8)
        g = src[:, :m].copy()
        if k >= 4:                                         # bit of sample-rate crush on later grains
            h = 2 + (k - 4) // 2
            g = lp(np.repeat(g[:, ::h], h, axis=1)[:, :m], 12000.0, 4)
        g = fade(g, 0.0005, 0.0015)
        if k % 2:
            g = g[::-1]                                    # swap L/R on alternate grains
        i = sec(pos)
        if i + m > n:
            break
        out[:, i:i + m] += g * (1.0 - 0.04 * k)
        pos += L
    return fade(out, 0, 0.004)


def sub_drop(rng):
    n = sec(2.0)
    t = tvec(n)
    f = 28.0 + (95.0 - 28.0) * np.exp(-t / 0.45)
    ph = TAU * np.cumsum(f) / SR
    x = np.cos(ph - ph[sec(I.T_PK)]) * ramp_in(n, I.T_PK) * np.exp(-t / 0.75)
    x = np.tanh(x * 1.8) + 0.15 * np.sin(2 * ph) * np.exp(-t / 0.4)
    return fade(stereo(x), 0, 0.5)


def impact_soft(rng):
    n = sec(1.0)
    t = tvec(n)
    f = 40.0 + 45.0 * np.exp(-t / 0.05)
    x = np.sin(TAU * np.cumsum(f) / SR) * np.exp(-t / 0.2) * ramp_in(n, 0.006)
    x += lp(noise(rng, n, 1), 220.0, 2) * np.exp(-t / 0.07) * ramp_in(n, 0.005) * 0.8
    y = stereo(np.tanh(x * 1.5))
    y += lp(noise(rng, n, 2, 0.5), 700.0, 1) * np.exp(-t / 0.04) * ramp_in(n, 0.004) * 0.15
    return fade(y, 0, 0.3)


def build(outdir, hall=None):
    os.makedirs(outdir, exist_ok=True)
    hall = hall if hall is not None else make_ir(3.3, seed=101, predelay=0.032, lo_cut=160.0, hi_cut=6500.0, corr=0.7)
    room = make_ir(0.85, seed=202, predelay=0.012, lo_cut=180.0, hi_cut=8500.0)
    R = lambda name: rng_for('sfx_' + name)
    kit = {}

    def put(name, x, desc, kind='transient', trim_end=None):
        """kind: 'transient' (peak = attack transient), 'pass' (peak = pass-by of the 25 ms
        envelope), 'swell' (peak of the 25 ms envelope), 'end' (builds to its last sample)."""
        x = _clean(np.asarray(x, float))
        if trim_end is not None:
            x = fade(x[:, :sec(trim_end)], 0, min(0.3, trim_end * 0.25))
        x = x * (dbg(-3.0) / np.abs(x).max())
        sf.write(os.path.join(outdir, name + '.wav'), np.ascontiguousarray(x.T), SR, subtype='PCM_24')
        dur = x.shape[-1] / SR
        t_samp = float(np.abs(x).max(axis=0).argmax() / SR)
        t_env = _env_peak_time(x, 0.025)
        peak = {'transient': t_samp, 'pass': t_env, 'swell': t_env, 'end': dur}[kind]
        align = {'transient': 'put peak_time_s (the attack transient) on the cut',
                 'pass': 'put peak_time_s (the pass-by, loudest point) on the cut',
                 'swell': 'peak_time_s is the loudest point of the swell',
                 'end': 'builds to its last sample: put the END of the file (peak_time_s = duration) on the cut'}[kind]
        kit[name] = dict(file=f'sfx/{name}.wav', duration_s=round(dur, 4), samples=int(x.shape[-1]), kind=kind,
                         peak_time_s=round(peak, 4), sample_peak_time_s=round(t_samp, 4),
                         envelope_peak_time_s=round(t_env, 4), peak_dbfs=-3.0, starts_at_sample_0=True,
                         align=align, description=desc)

    put('whoosh_short', I.whoosh(0.35, R('ws'), 0.5, 500.0, 7000.0, -0.9, 0.9), 'fast pass-by, L->R', 'pass')
    put('whoosh_mid', I.whoosh(0.7, R('wm'), 0.55, 300.0, 5500.0, -0.9, 0.9), 'pass-by whoosh, L->R', 'pass')
    put('whoosh_long', I.whoosh(1.4, R('wl'), 0.6, 180.0, 4200.0, 0.9, -0.9), 'slow pass-by, R->L', 'pass')
    put('impact_big', _wet(I.impact(R('ib'), 1.0, 3.0), hall, -9.0, 0.3), 'cinematic boom (sub drop + big drum + crack), ~3 s tail',
        trim_end=3.3)
    put('impact_mid', _wet(I.impact(R('im'), 1.0, 1.6, drop=(75.0, 38.0, 0.25), rumble=0.5), room, -8.0, 0.2),
        'tighter impact, ~1.8 s', trim_end=1.8)
    put('impact_soft', impact_soft(R('is')), 'deep soft thud, ~1 s (soft 6 ms attack, peak about 13 ms in)')
    put('sub_drop', sub_drop(R('sd')), 'falling sub 95 -> 28 Hz, ~2 s')
    for d, nm in ((1.0, 'riser_1s'), (2.0, 'riser_2s'), (4.0, 'riser_4s')):
        put(nm, I.riser(d, R(nm), 300.0, 10000.0, 110.0, 880.0, (4.0, 28.0)),
            'riser (noise sweep + rising saw cluster + accelerating tremolo), 3 ms safety fade at the end', 'end')
    put('braam', _wet(I.braam([26, 38, 45], 3.2, R('br'), drive=5.0, weights=[1, 1, .7]), hall, -9.0, 0.3),
        'single D braam (D1+D2+A2), ~3.5 s; onset at 0, blare peaks a little later', 'swell', trim_end=3.5)
    put('reverse_swell_2s', I.reverse_swell(2.0, R('rs'), hall), 'reverse cymbal / reverb swell', 'end')
    put('text_slam', text_slam(R('ts')), 'short tight metallic / sub punch for a title landing')
    put('text_tick', text_tick(R('tt')), 'tiny crisp UI tick (pool-ball clack family)')
    put('shimmer', shimmer(R('sh')), 'airy bright sparkle for a logo shine', 'swell')
    put('glitch_stutter', glitch_stutter(R('gs')), 'digital stutter for a fast cut')
    return kit


if __name__ == '__main__':
    import json
    out = os.environ.get('TRAILER_AUDIO') or os.path.join(os.environ.get('TRAILER_WORK', '/tmp/snook-trailer'), 'audio')
    print(json.dumps(build(os.path.join(out, 'sfx')), indent=1))
