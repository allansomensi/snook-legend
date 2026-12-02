"""Instrument / sound-design voices for the Snook Legend trailer score.

Every function returns a stereo float64 array (2, n) whose sample 0 is the
note onset (the grid position).  All randomness comes from the passed rng.
"""
import numpy as np
from scipy import signal

from sl_dsp import (SR, TAU, ar_env, biq, bp, dbg, eq, fade, hp, k_norm, lp, m2f, noise, pan,
                    ramp_in, sat, saw_bank, sec, stereo, sweep, tvec, unison, width)


T_PK = 0.001   # all percussive voices put their transient peak this long after sample 0


# ----------------------------------------------------------------------------
# strings
# ----------------------------------------------------------------------------
def str_stac(f0, vel, rng, dur=0.105, nv=6, det=11.0, bright=1.0, spread=0.8):
    """Spiccato string-section note: detuned saw stack, per-player onset smear,
    fast attack, exponential decay, attack-brightness blend, bow-noise burst."""
    n = sec(dur + 0.13)
    t = tvec(n)
    on = rng.uniform(0.0, 0.006, nv)
    on[0] = 0.0
    tt = t[None, :] - on[:, None]
    a = 0.004
    att = np.clip(tt / a, 0.0, 1.0)
    att = 0.5 - 0.5 * np.cos(np.pi * att)
    tau = 0.050 * (0.8 + 0.4 * vel)
    env = att * (0.30 + 0.70 * np.exp(-np.maximum(tt - a, 0) / tau))
    env *= np.exp(-np.maximum(tt - dur, 0) / 0.022)
    x = unison(f0, n, nv, det, rng, spread=spread, env=env, core=0.55)
    fc = (1500.0 + 3200.0 * vel) * bright * (f0 / 147.0) ** 0.25
    dark = lp(x, fc, 2)
    brt = lp(x, min(2.4 * fc, 9500.0), 2)
    y = dark + (brt - dark) * (0.85 * np.exp(-t / 0.03))
    bow = bp(noise(rng, n, 2, 0.3), 1300.0, 5200.0, 1) * np.exp(-t / 0.011) * ramp_in(n, 0.002)
    y = k_norm(y, 0.05) + bow * 0.10 * (0.5 + vel) * 0.25
    return fade(y, 0.0, 0.02) * vel ** 1.4


def str_sus(f0, dur, vel, rng, att=0.25, rel=0.5, nv=7, det=10.0, vib=6.0, bright=1.0,
            trem=0.0, spread=0.9):
    """Sustained string section: slow attack, delayed vibrato per player, slow drift,
    brightness following the envelope. `trem` > 0 adds bowed-tremolo AM (depth 0..1)."""
    n = sec(dur + rel)
    t = tvec(n)
    rate = rng.uniform(5.1, 6.1, nv)[:, None]
    ph = rng.uniform(0, TAU, nv)[:, None]
    von = np.clip((t - 0.12) / 0.45, 0.0, 1.0)[None, :]
    drift = 2.5 * np.sin(TAU * rng.uniform(0.2, 0.7, nv)[:, None] * t[None, :] + rng.uniform(0, TAU, nv)[:, None])
    cents = vib * von * np.sin(TAU * rate * t[None, :] + ph) + drift
    pm = 2.0 ** (cents / 1200.0)
    venv = None
    if trem > 0:
        tr = rng.uniform(10.5, 13.5, nv)[:, None]
        venv = 1.0 - trem * (0.5 + 0.5 * np.sin(TAU * tr * t[None, :] + rng.uniform(0, TAU, nv)[:, None])) ** 2
    x = unison(f0, n, nv, det, rng, pm=pm, spread=spread, env=venv)
    e = np.ones(n)
    na, nr = min(sec(att), n), min(sec(rel), n)
    e[:na] = np.sin(0.5 * np.pi * np.arange(na) / na) ** 2
    e[n - nr:] *= 0.5 + 0.5 * np.cos(np.pi * (np.arange(nr) + 1) / nr)
    fd = max(1100.0, 2.2 * f0) * bright
    fb = min(max(3800.0, 5.5 * f0) * bright, 9500.0)
    dark = lp(x, fd, 2)
    brt = lp(x, fb, 2)
    b = (e ** 1.5) * (0.30 + 0.70 * vel)
    return (dark + (brt - dark) * b) * e * vel


# ----------------------------------------------------------------------------
# brass
# ----------------------------------------------------------------------------
def brass(f0, dur, vel, rng, att=0.03, rel=0.16, nv=3, det=6.0, spread=0.5):
    """Low/mid brass section voice: saw+pulse unison, pitch scoop, swept low-pass
    'blat', formant emphasis, level-dependent saturation."""
    n = sec(dur + rel)
    t = tvec(n)
    cents = -28.0 * np.exp(-t / 0.028) + 2.0 * np.sin(TAU * 4.8 * t) * np.clip((t - 0.3) / 0.5, 0, 1)
    pm = 2.0 ** (cents / 1200.0)
    on = rng.uniform(0.0, 0.008, nv)
    on[0] = 0.0
    tt = np.maximum(t[None, :] - on[:, None], 0.0)
    venv = 1.0 - np.exp(-tt / (att / 3.0))
    x = unison(f0, n, nv, det, rng, pm=pm[None, :], spread=spread, pulse=0.28, env=venv)
    e = np.exp(-t / 4.0) * (0.86 + 0.14 * np.exp(-t / 0.12))
    nr = min(sec(rel), n)
    e[n - nr:] *= 0.5 + 0.5 * np.cos(np.pi * (np.arange(nr) + 1) / nr)
    fs = (650.0 + 2100.0 * vel) * (f0 / 147.0) ** 0.35
    fc = fs * (0.30 + 0.70 * np.minimum(t / att, 1.0)) * (1.0 + 0.9 * np.exp(-t / 0.07))
    fc[n - nr:] *= 0.45 + 0.55 * (0.5 + 0.5 * np.cos(np.pi * (np.arange(nr) + 1) / nr))
    y = sweep(x, fc, 'lp', q=0.9, per_oct=3)
    y = lp(y, min(fs * 3.0, 9000.0), 1)
    y = eq(y, [('peak', 520.0, 1.3, 3.0), ('peak', 1250.0, 1.6, 3.0), ('hp', max(40.0, f0 * 0.6), 2)])
    y = sat(y * e, 1.2 + 2.2 * vel, os=2)
    return y * vel ** 1.2 * 2.0


def braam(notes, dur, rng, drive=5.0, bright=1.0, growl=0.14, weights=None, sub=True):
    """The trailer 'braam': stacked detuned saws on low D (+ fifth/octave/third),
    fast-opening / slowly-closing low-pass, heavy tanh drive, pitch fall, growl AM,
    sub sine and a noise burst that tears through the saturator."""
    n = sec(dur)
    t = tvec(n)
    cents = 55.0 * np.exp(-t / 0.07) - 14.0 * (t / dur)
    pm = 2.0 ** (cents / 1200.0)
    if weights is None:
        weights = [1.0] * len(notes)
    x = np.zeros((2, n))
    for m, w in zip(notes, weights):
        x += w * unison(m2f(m), n, 8, 17.0, rng, pm=pm[None, :], spread=0.9, pulse=0.15)
    x /= np.sqrt(sum(w * w for w in weights))
    tau = dur / 3.4
    e = ramp_in(n, 0.012) * (0.82 + 0.18 * np.minimum(t / 0.25, 1.0)) * np.exp(-np.maximum(t - 0.3, 0) / tau)
    fc = (200.0 + (2700.0 * bright - 200.0) * (1.0 - np.exp(-t / 0.028))) * np.exp(-t / (dur * 0.42))
    fc = np.maximum(fc, 260.0)
    y = sweep(x, fc, 'lp', q=1.1, per_oct=4)
    y = lp(y, 7000.0, 2)
    nb = bp(noise(rng, n, 2, 0.5), 250.0, 3200.0, 1) * np.exp(-t / 0.07) * ramp_in(n, 0.004) * 0.22
    g = 1.0 + growl * np.sin(TAU * 31.0 * t + 0.6 * np.sin(TAU * 0.7 * t))
    y = sat((y * g + nb) * e, drive, os=2, norm=False)
    y = eq(y, [('peak', 170.0, 1.0, 2.5), ('peak', 750.0, 1.2, 2.0), ('lp', 6500.0, 2), ('hp', 35.0, 2)])
    if sub:
        f_lo = m2f(min(notes))
        while f_lo > 50.0:
            f_lo /= 2.0
        s = np.sin(TAU * np.cumsum(f_lo * pm) / SR) * ramp_in(n, 0.015) * np.exp(-t / (tau * 0.9))
        y = y + stereo(np.tanh(s * 1.5) * 0.45)
    return fade(y, 0.0, min(0.4, dur * 0.2))


# ----------------------------------------------------------------------------
# keys / bells / choir / plucks
# ----------------------------------------------------------------------------
def felt_piano(f0, dur, vel, rng, B=0.0004, bright=1.0):
    """Additive felt piano: inharmonic partials f*n*sqrt(1+B n^2), three slightly
    detuned strings, two-stage decay per partial (higher = faster), soft attack."""
    n = sec(dur)
    t = tvec(n)
    npart = int(max(3, min(16, 8000.0 // f0)))
    tau1 = float(np.clip(2.6 * (220.0 / f0) ** 0.45, 0.8, 5.0))
    out = np.zeros((2, n))
    slope = 1.9 - 0.55 * vel * bright
    phs = rng.uniform(0, TAU, npart + 1)        # one hammer: the three strings start in phase
    for det, pn in ((-0.7, -0.3), (0.1, 0.0), (0.8, 0.3)):
        m = np.zeros(n)
        d = 2.0 ** (det / 1200.0)
        for k in range(1, npart + 1):
            fk = f0 * d * k * np.sqrt(1.0 + B * k * k)
            if fk > 12000:
                break
            ak = k ** (-slope)
            tk = tau1 / (1.0 + 0.32 * (k - 1))
            dec = 0.55 * np.exp(-t / (tk * 0.22)) + 0.45 * np.exp(-t / tk)
            m += ak * np.sin(TAU * fk * t + phs[k]) * dec
        out += pan(m, pn)
    out *= ramp_in(n, 0.007)
    th = lp(noise(rng, n, 1), 420.0, 2) * np.exp(-t / 0.018) * ramp_in(n, 0.003) * 0.25
    out += stereo(th)
    out = lp(out, 3800.0 * bright, 1)
    return fade(out, 0.0, min(0.3, dur * 0.3)) * vel * 0.35


def bell(f0, dur, vel, rng):
    """Soft glassy bell (celesta/glock-like) for doubling the piano motif."""
    n = sec(dur)
    t = tvec(n)
    ratios = [1.0, 2.0, 3.01, 4.17, 5.43, 6.8]
    amps = [1.0, 0.42, 0.20, 0.13, 0.07, 0.04]
    m = np.zeros((2, n))
    for i, (r, a) in enumerate(zip(ratios, amps)):
        f = f0 * r
        if f > 14000:
            break
        tk = 1.6 / (1.0 + 0.55 * i)
        p = a * np.sin(TAU * f * t + rng.uniform(0, TAU)) * np.exp(-t / tk)
        m += pan(p, rng.uniform(-0.5, 0.5))
    m *= ramp_in(n, 0.004)
    return fade(m, 0.0, min(0.2, dur * 0.3)) * vel * 0.3


_VOWELS = {
    'ah': [(700.0, 5.0, 1.0), (1100.0, 7.0, 0.55), (2600.0, 9.0, 0.28), (3300.0, 9.0, 0.14)],
    'oh': [(450.0, 5.0, 1.0), (800.0, 7.0, 0.5), (2500.0, 9.0, 0.16), (3200.0, 9.0, 0.08)],
    'oo': [(350.0, 5.0, 1.0), (700.0, 7.0, 0.32), (2400.0, 9.0, 0.08)],
}


def choir(f0, dur, vel, rng, vowel='ah', att=0.35, rel=0.6, nv=7):
    """Choir-ish pad: detuned saws + breath noise through parallel formant band-passes."""
    n = sec(dur + rel)
    t = tvec(n)
    rate = rng.uniform(4.6, 5.6, nv)[:, None]
    von = np.clip((t - 0.1) / 0.5, 0.0, 1.0)[None, :]
    cents = 9.0 * von * np.sin(TAU * rate * t[None, :] + rng.uniform(0, TAU, nv)[:, None]) \
        + 5.0 * np.sin(TAU * rng.uniform(0.15, 0.5, nv)[:, None] * t[None, :] + rng.uniform(0, TAU, nv)[:, None])
    x = unison(f0, n, nv, 14.0, rng, pm=2.0 ** (cents / 1200.0), spread=1.0, pulse=0.2)
    x = x + noise(rng, n, 2, 0.0) * 0.05
    y = lp(x, max(500.0, 1.6 * f0), 2) * 0.30
    for fc, q, a in _VOWELS[vowel]:
        y += biq(x, 'bp', fc, q) * a * 1.6
    e = np.ones(n)
    na, nr = min(sec(att), n), min(sec(rel), n)
    e[:na] = np.sin(0.5 * np.pi * np.arange(na) / na) ** 2
    e[n - nr:] *= 0.5 + 0.5 * np.cos(np.pi * (np.arange(nr) + 1) / nr)
    return lp(y, 7500.0, 1) * e * vel


def pluck(f0, vel, rng, dur=0.45, bright=1.0):
    """Bright synth pluck for the arpeggio."""
    n = sec(dur)
    t = tvec(n)
    x = unison(f0, n, 3, 8.0, rng, spread=0.5, pulse=0.35, core=0.45, phase0=0.0)
    x += stereo(np.sin(TAU * f0 * t)) * 0.5
    e = ramp_in(n, 0.002) * (0.12 * np.exp(-t / 0.30) + 0.88 * np.exp(-t / 0.085))
    dark = lp(x, 1500.0 * bright, 2)
    brt = lp(x, 7000.0 * bright, 2)
    y = dark + (brt - dark) * (0.15 + 0.85 * np.exp(-t / 0.07)) * (0.4 + 0.6 * vel)
    return fade(k_norm(y * e, 0.05), 0.0, 0.03) * vel


# ----------------------------------------------------------------------------
# bass
# ----------------------------------------------------------------------------
def pulse_bass(f0, dur, vel, rng):
    """Driving low pulse: saw+pulse, plucked 24 dB filter envelope, saturated. Mono."""
    n = sec(dur + 0.04)
    t = tvec(n)
    x = unison(f0, n, 1, 0.0, rng, pulse=0.4, mono=True, fmax=6000.0, phase0=0.0)   # phase-locked: steady lows
    x += 0.6 * np.sin(TAU * f0 * t)
    e = ramp_in(n, 0.003) * (0.45 + 0.55 * np.exp(-t / 0.07))
    k = min(sec(0.03), n)
    e[n - k:] *= 0.5 + 0.5 * np.cos(np.pi * (np.arange(k) + 1) / k)
    fc = 170.0 + (450.0 + 1100.0 * vel) * np.exp(-t / 0.055)
    y = sweep(x, fc, 'lp', q=0.9, per_oct=3)
    y = lp(y, 2500.0, 2)
    y = sat(y * e, 2.2, os=2)
    return stereo(y) * vel


def sub_note(f0, dur, rng, att=0.02, rel=0.12):
    """Sustained sub sine (+octave if very low, + soft 2nd/3rd harmonics). Mono."""
    n = sec(dur + rel)
    t = tvec(n)
    x = np.sin(TAU * f0 * t)
    if f0 < 46.0:
        x += 0.45 * np.sin(TAU * 2 * f0 * t + 0.3)
    x = np.tanh(1.4 * x) + 0.12 * np.tanh(3.0 * x) ** 2 - 0.06
    x = lp(hp(x, 20.0, 1), 300.0, 2)
    return stereo(x * ar_env(n, att, rel))


# ----------------------------------------------------------------------------
# drums / percussion
# ----------------------------------------------------------------------------
def taiko(vel, rng, f0=50.0, f_hit=145.0, tau=0.13, click=1.0, p=0.0, sweep_t=0.022):
    """Low epic drum: sine with pitch envelope, membrane partials, noise thump and
    stick transient, saturated. The transient peaks within ~1 ms of sample 0."""
    n = sec(tau * 7.5 + 0.05)
    t = tvec(n)
    f = f0 + (f_hit - f0) * np.exp(-t / sweep_t)
    ph = TAU * np.cumsum(f) / SR
    ph = ph - ph[sec(T_PK)]                      # every component peaks (positive) at T_PK
    body = np.cos(ph) * np.exp(-t / tau)
    for r, a, k in ((1.59, 0.30, 0.5), (2.14, 0.18, 0.35), (2.65, 0.10, 0.25)):
        body += a * np.cos(ph * r) * np.exp(-t / (tau * k))
    tp = t - T_PK                                  # skin / shell modes: mid-range body of the drum
    for fm, a, k in ((165.0, 0.34, 0.075), (232.0, 0.25, 0.055), (310.0, 0.18, 0.042), (395.0, 0.12, 0.032)):
        body += a * np.cos(TAU * fm * (f0 / 50.0) ** 0.5 * tp) * np.exp(-t / k)
    beater = 0.55 * click * np.exp(-((t - T_PK) / 0.00035) ** 2)
    thump = bp(noise(rng, n, 1), 70.0, 900.0, 1) * np.exp(-t / 0.028) * 0.35
    stick = bp(noise(rng, n, 1), 1500.0, 6000.0, 1) * np.exp(-t / 0.0045) * 0.52 * click
    x = np.tanh((body + thump) * ramp_in(n, T_PK) * (1.1 + 0.7 * vel)) / 1.1
    x = x + beater + stick * ramp_in(n, 0.0006)     # transient added after the saturator
    x = fade(x, 0.0, 0.03)
    y = pan(x, p)
    air = hp(noise(rng, n, 2, 0.2), 2500.0, 1) * np.exp(-t / 0.02) * 0.05 * click
    return (y + air * ramp_in(n, 0.001)) * vel


def sync_click():
    """Deterministic zero-phase attack click for the hard sync hits: a 0.35 ms pulse plus
    four short cosine bursts that all peak (positive) exactly at T_PK. Layered under the
    big hits so the transient maximum is on the grid regardless of the noise layers."""
    n = sec(0.006)
    tp = tvec(n) - T_PK
    x = 0.6 * np.exp(-(tp / 0.00035) ** 2)
    for f, a, k in ((1100.0, 0.25, 0.0006), (2300.0, 0.20, 0.0004), (3900.0, 0.13, 0.0003), (6100.0, 0.06, 0.0002)):
        x += a * np.cos(TAU * f * tp) * np.exp(-np.abs(tp) / k)
    x *= ramp_in(n, 0.0004)
    return stereo(fade(x, 0.0, 0.002))


def taiko_ens(vel, rng, f0=48.0, tau=0.15, click=1.0):
    """Three-drum ensemble hit; the centre drum is exactly on the grid."""
    c = taiko(vel, rng, f0, 150.0, tau, click, 0.0)
    n = c.shape[-1] + sec(0.03)
    out = np.zeros((2, n))
    out[:, :c.shape[-1]] += c
    for dt, g, fr, pn in ((0.009, 0.32, 1.13, -0.6), (0.017, 0.28, 0.9, 0.6)):
        d = taiko(vel * g, rng, f0 * fr, 150.0 * fr, tau * 0.9, click * 0.7, pn)
        i = sec(dt + rng.uniform(0, 0.003))
        m = min(d.shape[-1], n - i)
        out[:, i:i + m] += d[:, :m]
    return out


def sub_boom(vel, f_start=72.0, f_end=37.0, drop=0.10, tau=0.38):
    """Mono sub boom under the biggest hits (cosine start + 2 ms ramp)."""
    n = sec(tau * 7.0)
    t = tvec(n)
    f = f_end + (f_start - f_end) * np.exp(-t / drop)
    ph = TAU * np.cumsum(f) / SR
    x = np.cos(ph - ph[sec(T_PK)]) * np.exp(-t / tau) * ramp_in(n, T_PK)
    x = np.tanh(1.5 * x) / 1.0
    return stereo(fade(x, 0, 0.1)) * vel


def heartbeat(vel, rng):
    """Soft cold-open heartbeat: deep sine thud + faint second 'dub'."""
    n = sec(1.2)
    t = tvec(n)
    out = np.zeros(n)
    for dt, g, f1 in ((0.0, 1.0, 46.0), (0.27, 0.36, 52.0)):
        i = sec(dt)
        tt = t[:n - i]
        f = f1 + 30.0 * np.exp(-tt / 0.03)
        x = np.sin(TAU * np.cumsum(f) / SR) * np.exp(-tt / 0.16) * ramp_in(n - i, 0.008)
        x += lp(noise(rng, n - i, 1), 160.0, 2) * np.exp(-tt / 0.05) * 0.5 * ramp_in(n - i, 0.006)
        out[i:] += g * x
    out = np.tanh(out * 1.6) / 1.6
    return stereo(fade(out, 0, 0.1)) * vel


def snare_ens(vel, rng, players=4, spread_t=0.011, tau=0.055, exact=True):
    """Snare-ensemble hit: several slightly offset noise bursts + 180/330 Hz bodies."""
    n = sec(0.45)
    t = tvec(n)
    out = np.zeros((2, n))
    for k in range(players):
        off = 0.0 if (k == 0 and exact) else rng.uniform(0.001, spread_t)
        i = sec(off)
        m = n - i
        tt = t[:m]
        nz = noise(rng, m, 1)
        wires = bp(nz, rng.uniform(170, 230), rng.uniform(5200, 7200), 1) * np.exp(-tt / (tau * rng.uniform(0.85, 1.2)))
        crack = hp(nz, 2600.0, 1) * np.exp(-tt / 0.013) * 0.8
        fb = rng.uniform(172, 190)
        body = np.sin(TAU * np.cumsum(fb * (1 + 0.3 * np.exp(-tt / 0.012))) / SR) * np.exp(-tt / 0.05) * 0.75
        body += np.sin(TAU * 330.0 * rng.uniform(0.97, 1.03) * tt) * np.exp(-tt / 0.03) * 0.35
        x = (wires * 0.9 + crack + body) * ramp_in(m, 0.0008)
        pn = (k / max(players - 1, 1) - 0.5) * 1.2 if players > 1 else 0.0
        out[:, i:] += pan(x, pn) * (1.0 if k == 0 else rng.uniform(0.6, 0.85))
    out = np.tanh(out * (0.9 + 0.6 * vel)) / np.sqrt(players) * 1.6
    return fade(lp(out, 12000.0, 1), 0, 0.05) * vel


def tick(vel, rng, dur=0.03, fc=7000.0, p=0.0):
    """Hi-hat style tick: high-passed noise burst."""
    n = sec(dur * 4)
    t = tvec(n)
    x = hp(noise(rng, n, 1), fc, 2) * np.exp(-t / (dur / 2.5)) * ramp_in(n, 0.0006)
    x = lp(x, 15000.0, 2)
    return fade(pan(x, p), 0, 0.004) * vel


def clack(vel, rng, pitch=1.0, p=0.0):
    """Pool-ball 'clack': two hard phenolic spheres -> a few inharmonic damped sines
    (2-7.5 kHz, ~4-10 ms decays) plus a sub-millisecond noise transient."""
    n = sec(0.07)
    t = tvec(n)
    fs = np.array([2130.0, 3370.0, 4690.0, 5870.0, 7450.0]) * pitch * rng.uniform(0.97, 1.03, 5)
    taus = np.array([0.0095, 0.0075, 0.0058, 0.0046, 0.0036])
    amps = np.array([0.55, 1.0, 0.8, 0.5, 0.3])
    x = np.zeros(n)
    for f, tu, a in zip(fs, taus, amps):
        x += a * np.sin(TAU * f * t + rng.uniform(0, TAU)) * np.exp(-t / tu)
    x += 0.35 * np.sin(TAU * 880.0 * pitch * t) * np.exp(-t / 0.004)
    x += hp(noise(rng, n, 1), 3000.0, 1) * np.exp(-t / 0.0007) * 1.2
    x *= ramp_in(n, 0.00025)
    return fade(pan(lp(x, 14000.0, 2), p), 0, 0.01) * vel * 0.4


def crash(rng, dur=3.0, bright=1.0, vel=1.0, choke=None):
    """Crash cymbal: multi-band noise with band-dependent decay + inharmonic cluster."""
    n = sec(dur)
    t = tvec(n)
    nz = noise(rng, n, 2, 0.35)
    bands = [(350.0, 900.0, 0.22, 0.22), (900.0, 2500.0, 0.34, 0.5), (2500.0, 6000.0, 0.42, 1.0),
             (6000.0, 11000.0, 0.36, 0.85 * bright), (11000.0, 16000.0, 0.26, 0.45 * bright)]
    x = np.zeros((2, n))
    for lo, hi, tu, a in bands:
        x += bp(nz, lo, hi, 2) * np.exp(-t / (tu * dur / 3.0)) * a
    cl = np.zeros((2, n))
    for _ in range(36):
        f = 400.0 * (7500.0 / 400.0) ** rng.random()
        p = np.sin(TAU * f * t + rng.uniform(0, TAU)) * np.exp(-t / (rng.uniform(0.15, 0.5) * dur / 3.0))
        cl += pan(p, rng.uniform(-0.8, 0.8))
    x = x + cl * 0.035
    x *= ramp_in(n, 0.0012) * (1.0 + 1.0 * np.exp(-t / 0.018))
    if choke:
        k = sec(choke)
        x[:, k:] *= np.exp(-tvec(n - k) / 0.05)
    return fade(x, 0, min(0.5, dur * 0.2)) * vel * 0.3


# ----------------------------------------------------------------------------
# FX: risers, swells, impacts, whooshes
# ----------------------------------------------------------------------------
def riser(dur, rng, f_lo=300.0, f_hi=9000.0, saw_from=110.0, saw_to=880.0,
          trem=(4.0, 24.0), curve=2.4, tone=0.6):
    """Riser: band-passed noise with rising centre + rising detuned saw cluster +
    accelerating tremolo. Ends abruptly at its last sample (3 ms safety fade)."""
    n = sec(dur)
    t = tvec(n)
    u = t / dur
    amp = u ** curve
    nz = sweep(noise(rng, n, 2, 0.2), f_lo * (f_hi / f_lo) ** u, 'bp', q=1.6, per_oct=3)
    nz += 0.35 * sweep(noise(rng, n, 2, 0.2), 0.5 * f_lo * (f_hi / f_lo) ** u, 'lp', q=0.8, per_oct=2) * 0.3
    pm = (saw_to / saw_from) ** (u ** 1.4)
    sw = unison(saw_from, n, 7, 22.0, rng, pm=pm[None, :], spread=1.0)
    sw += 0.6 * unison(saw_from * 1.498, n, 5, 22.0, rng, pm=pm[None, :], spread=1.0)
    sw = sweep(sw, 500.0 * (12.0) ** u, 'lp', q=0.8, per_oct=2)
    rate = trem[0] * (trem[1] / trem[0]) ** u
    dep = 0.65 * u * (1.0 - np.clip((u - 0.82) / 0.15, 0.0, 1.0) ** 2)    # tremolo opens up at the very end
    am = 1.0 - dep * (0.5 + 0.5 * np.cos(TAU * np.cumsum(rate) / SR))
    y = (nz * 1.0 + sw * tone) * amp * am
    y = hp(y, 120.0, 2)
    return fade(y, 0.05, 0.003)


def reverse_swell(dur, rng, ir, bright=1.0):
    """Reverse cymbal/reverb swell ending exactly at its last sample."""
    from sl_dsp import convolve_ir
    n = sec(dur)
    c = crash(rng, min(dur, 3.0), bright)
    buf = np.zeros((2, n + sec(0.2)))
    buf[:, :c.shape[-1]] = c[:, :buf.shape[-1]]
    wet = convolve_ir(buf, ir)
    x = (buf * 0.5 + wet * 0.8)[:, :n][:, ::-1]
    u = tvec(n) / dur
    return fade(x * u ** 1.3, 0.02, 0.004)


def impact(rng, size=1.0, tail=3.0, drop=(85.0, 30.0, 0.4), crack=1.0, rumble=1.0, click=2.4):
    """Cinematic impact: sub drop + taiko ensemble + distorted noise crack + rumble.
    (The long tail comes from the hall send.)"""
    n = sec(tail)
    t = tvec(n)
    f0, f1, td = drop
    f = f1 + (f0 - f1) * np.exp(-t / (td / 3.0))
    ph = TAU * np.cumsum(f) / SR
    sub = np.cos(ph - ph[sec(T_PK)]) * np.exp(-t / (tail / 6.5)) * ramp_in(n, T_PK)
    sub = np.tanh(sub * 1.6)
    out = stereo(sub) * 0.9
    tk = taiko_ens(1.0, rng, 46.0, 0.17, click)
    m = min(n, tk.shape[-1])
    out[:, :m] += tk[:, :m] * 0.9
    cr = bp(noise(rng, n, 2, 0.5), 400.0, 6000.0, 1) * np.exp(-t / 0.012) * ramp_in(n, 0.0006)
    cr = np.tanh(cr * 4.0) * 0.5 * crack
    out += cr
    rm = bp(noise(rng, n, 2, 0.6), 45.0, 260.0, 2) * np.exp(-t / (tail / 5.0)) * ramp_in(n, 0.004) * 0.9 * rumble
    out += rm
    deb = hp(noise(rng, n, 2, 0.0), 1800.0, 1) * np.exp(-t / 0.16) * ramp_in(n, 0.002) * 0.05 * crack
    out += lp(deb, 12000.0, 1)
    return fade(out, 0, min(0.5, tail * 0.2)) * size


def whoosh(dur, rng, peak_at=0.55, f_lo=250.0, f_hi=5000.0, pan_from=-0.8, pan_to=0.8, q=1.1):
    """Pass-by whoosh: band-passed noise, centre frequency and level arc peaking at
    `peak_at` (fraction of the duration), panning across the stereo field."""
    n = sec(dur)
    u = tvec(n) / dur
    wl, wr = peak_at / 2.2, (1 - peak_at) / 2.6
    arc = np.where(u < peak_at, np.exp(-0.5 * ((u - peak_at) / wl) ** 2),
                   np.exp(-0.5 * ((u - peak_at) / wr) ** 2))
    fc = f_lo * (f_hi / f_lo) ** (arc ** 0.8)
    x = sweep(noise(rng, n, 1), fc, 'bp', q=q, per_oct=3)
    x += 0.5 * sweep(noise(rng, n, 1), fc * 0.5, 'lp', q=0.8, per_oct=2)
    x *= arc ** 1.6
    p = pan_from + (pan_to - pan_from) * np.clip((u - peak_at) * 1.6 + 0.5, 0, 1)
    a = (p + 1) * np.pi / 4
    y = np.stack([np.cos(a) * x, np.sin(a) * x])
    y += sweep(noise(rng, n, 2), fc, 'bp', q=q, per_oct=3) * (arc ** 1.6) * 0.3
    return fade(lp(y, 15000.0, 2), 0.01, 0.02)


def drone(dur, rng, notes=(26, 38), fc0=140.0, fc1=320.0, fifth=0.25):
    """Dark low drone: detuned saws through a slowly moving low-pass + sub sine."""
    n = sec(dur)
    t = tvec(n)
    x = np.zeros((2, n))
    for m in notes:
        x += unison(m2f(m), n, 6, 9.0, rng, spread=0.9, fmax=4000.0)
    if fifth:
        x += fifth * unison(m2f(notes[-1] + 7), n, 5, 9.0, rng, spread=1.0, fmax=4000.0)
    lfo = 0.5 + 0.5 * np.sin(TAU * 0.11 * t - 1.2)
    fc = fc0 + (fc1 - fc0) * (0.6 * (t / dur) + 0.4 * lfo)
    y = sweep(x, fc, 'lp', q=0.8, per_oct=4)
    y = lp(y, 900.0, 2)
    y += stereo(np.sin(TAU * m2f(notes[0]) * t) * 0.7)
    return y * (1.0 + 0.12 * np.sin(TAU * 0.23 * t))


def air(dur, rng, f0s=(86, 93, 98)):
    """Airy high texture: high-passed noise breath + faint shimmering partials."""
    n = sec(dur)
    t = tvec(n)
    x = bp(noise(rng, n, 2, 0.0), 5000.0, 13000.0, 1) * (0.6 + 0.4 * np.sin(TAU * 0.17 * t + rng.uniform(0, TAU, (2, 1))))
    sh = np.zeros((2, n))
    for m in f0s:
        for d in (-4.0, 3.0):
            f = m2f(m) * 2 ** (d / 1200)
            a = 0.5 + 0.5 * np.sin(TAU * rng.uniform(0.07, 0.19) * t + rng.uniform(0, TAU))
            sh += pan(np.sin(TAU * f * t + rng.uniform(0, TAU)) * a ** 2, rng.uniform(-0.9, 0.9))
    return x * 0.5 + sh * 0.12
