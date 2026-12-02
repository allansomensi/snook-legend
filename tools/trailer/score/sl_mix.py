"""Mixer, scene gating, stems and mastering chain."""
import os

import numpy as np
from scipy import signal

from sl_dsp import (SR, biq, convolve_ir, dbg, eq, glue_gain, hp, kweight, limiter, lp, lufs_integrated,
                    make_ir, max_rms_db, sec, softclip, todb, true_peak_db)

STEMS = ('drums', 'bass', 'tonal', 'fx')
DEBUG_WINDOWS = [(0, 8), (8, 11.75), (12, 14), (14, 16), (16, 24), (24, 32), (32, 40), (40, 44), (44, 48),
                 (48, 52), (52, 56), (56, 62), (62, 64), (67, 71), (71, 75.5)]


class Track:
    def __init__(self, mix, name, stem, scene, level=('gain', 0.0), hall=None, room=None,
                 dry=0.0, eqs=None, duck=0.0, mono=False, drive=None, sduck=None, width=None):
        self.mix, self.name, self.stem, self.scene = mix, name, stem, scene
        self.level, self.hall, self.room, self.dry = level, hall, room, dry
        self.eqs, self.duck, self.mono, self.drive, self.sduck = eqs, duck, mono, drive, sduck
        self.width = width
        self.buf = np.zeros((2, mix.n), np.float32)
        self.count = 0

    def add(self, sig, t, gain=1.0, early=0.0):
        """Mix `sig` (2, m) into the track with its sample 0 at time t - early."""
        i0 = sec(t - early)
        m = sig.shape[-1]
        a, b = max(i0, 0), min(i0 + m, self.mix.n)
        if b > a:
            self.buf[:, a:b] += (sig[:, a - i0:b - i0] * gain).astype(np.float32)
        self.count += 1


class Mix:
    def __init__(self, dur, gates):
        self.n = sec(dur)
        self.dur = dur
        self.gates = gates                      # scene -> gain array (n,)
        self.tracks = {}
        self.hits = []                          # (time, label, kind)
        self.duck_times = []                    # (time, weight)
        self.sync_times = []                    # hard sync hits (for sduck)
        self.report = []
        self.debug = {}
        self.hall = make_ir(3.3, seed=101, predelay=0.032, lo_cut=160.0, hi_cut=6500.0, corr=0.7)
        self.room = make_ir(0.85, seed=202, predelay=0.012, lo_cut=180.0, hi_cut=8500.0)

    def tr(self, name, stem=None, scene=None, **kw):
        if name not in self.tracks:
            self.tracks[name] = Track(self, name, stem, scene, **kw)
        return self.tracks[name]

    def hit(self, t, label, kind='hit'):
        self.hits.append((round(float(t), 6), label, kind))

    # ------------------------------------------------------------------
    def render(self, verbose=True):
        """-> dict stem -> (2, n) float64, pre-master (after scene gates)."""
        from sl_dsp import duck_env, sync_duck_env, punch_env
        sduck_cache = {}
        n = self.n
        dry, hall, room = {}, {}, {}
        duck_cache = {}
        for name, tk in self.tracks.items():
            x = tk.buf.astype(np.float64)
            if tk.count == 0 or not np.any(x):
                continue
            if tk.mono:
                m = 0.5 * (x[0] + x[1])
                x = np.stack([m, m])
            if tk.width:                    # mid/side width (mid untouched -> mono sum unchanged)
                mid, side = 0.5 * (x[0] + x[1]), 0.5 * (x[0] - x[1]) * tk.width
                x = np.stack([mid + side, mid - side])
            if tk.eqs:
                x = eq(x, tk.eqs)
            if tk.drive:                    # peak-normalised tanh soft saturation
                pk0 = max(float(np.abs(x).max()), 1e-9)
                x = np.tanh(x * (tk.drive / pk0)) * (pk0 / np.tanh(tk.drive))
            if tk.duck:
                if tk.duck not in duck_cache:
                    duck_cache[tk.duck] = duck_env(n, self.duck_times, depth_db=tk.duck)
                x = x * duck_cache[tk.duck]
            if tk.sduck:                    # (depth_db, release_s) around hard sync hits
                key_s = tuple(tk.sduck)
                if key_s not in sduck_cache:
                    sduck_cache[key_s] = sync_duck_env(n, self.sync_times, depth_db=key_s[0], release=key_s[1])
                x = x * sduck_cache[key_s]
            mode, val = tk.level
            pk = float(np.abs(x).max())
            rm = max_rms_db(x, 0.4)
            if mode == 'peak':
                g = dbg(val) / max(pk, 1e-9)
            elif mode == 'rms':
                g = dbg(val - rm)
            else:
                g = dbg(val)
            x *= g
            key = (tk.stem, tk.scene)
            for d in (dry, hall, room):
                if key not in d:
                    d[key] = np.zeros((2, n))
            dry[key] += x * dbg(tk.dry)
            if tk.hall is not None:
                hall[key] += x * dbg(tk.hall)
            if tk.room is not None:
                room[key] += x * dbg(tk.room)
            if os.environ.get('SL_DEBUG'):          # dry per-track loudness per section (balance check)
                xk = kweight(x)
                p = (xk ** 2).sum(axis=0)
                self.debug[name] = [float(-0.691 + 10 * np.log10(max(p[sec(a):sec(b)].mean(), 1e-12)))
                                    for a, b in DEBUG_WINDOWS]
            self.report.append(dict(track=name, stem=tk.stem, scene=tk.scene, events=tk.count,
                                    gain_db=round(float(todb(g)), 2),
                                    peak_db=round(float(todb(pk * g)), 2),
                                    rms400_db=round(rm + float(todb(g)), 2)))
            if verbose:
                r = self.report[-1]
                print(f"  {name:14s} {tk.stem:5s} {tk.scene:6s} ev {tk.count:4d}  gain {r['gain_db']:7.2f}"
                      f"  peak {r['peak_db']:6.1f}  rms400 {r['rms400_db']:6.1f}", flush=True)
            tk.buf = None
        stems = {s: np.zeros((2, n)) for s in STEMS}
        for key in dry:
            stem, scene = key
            x = dry[key]
            if np.any(hall[key]):
                x = x + convolve_ir(hall[key], self.hall)
            if np.any(room[key]):
                x = x + convolve_ir(room[key], self.room)
            x = bus_filters(x, stem)
            stems[stem] += x * self.gates[scene][None, :]
        if self.debug:
            print('  per-track dry loudness (LUFS) per window ' + ' '.join(f'{a:g}-{b:g}' for a, b in DEBUG_WINDOWS))
            for name, v in self.debug.items():
                print(f'  {name:10s}' + ''.join(f'{x:7.1f}' if x > -80 else '      .' for x in v))
        if self.sync_times:
            pe = punch_env(n, self.sync_times)
            for k in stems:
                stems[k] *= pe[None, :]
        return stems


def bus_filters(x, stem):
    """Linear, causal clean-up applied per stem and scene *before* gating, so the
    gates leave true digital silence: 25 Hz sub-sonic high-pass, mono below ~120 Hz
    (side-channel high-pass), 18 kHz band limit."""
    x = hp(x, 25.0, 4)
    m = 0.5 * (x[0] + x[1])
    s = 0.5 * (x[0] - x[1])
    s = hp(s, 125.0, 4)
    x = np.stack([m + s, m - s])
    return lp(x, 18000.0, 8)


def master(stems, target_lufs=-14.0, ceil_db=-1.2, knee_db=-6.5, glue=True, verbose=True):
    """Glue compression (same gain applied to every stem), then a loudness-targeted
    soft clipper (monotonic -> transient peaks stay where they are) and a true-peak
    safety limiter on the sum. Returns (master, premaster, stems, info)."""
    mix = sum(stems.values())
    info = {}
    if glue:
        ref = max_rms_db(mix, 3.0)        # normalise so the threshold tracks the loudest section
        g = glue_gain(mix * dbg(-14.0 - ref), thresh_db=-17.0, ratio=1.6, knee_db=8.0, max_gr_db=3.5)
        info['glue_max_gr_db'] = float(-todb(g.min()))
        mix = mix * g
        stems = {k: v * g for k, v in stems.items()}
    gain = dbg(target_lufs - lufs_integrated(mix))
    out = None
    for it in range(8):
        y = softclip(mix * gain, knee_db=knee_db, ceil_db=ceil_db, os=4)
        out, gr = limiter(y, ceiling_db=ceil_db + 0.12, release_db_s=30.0)
        l = lufs_integrated(out)
        if verbose:
            print(f'  master pass {it}: gain {float(todb(gain)):6.2f} dB -> {l:6.2f} LUFS, '
                  f'premaster peak {float(todb(np.abs(mix * gain).max())):5.2f} dBFS, limiter GR max {gr.max():.2f} dB', flush=True)
        if abs(l - target_lufs) < 0.03:
            break
        gain *= dbg(target_lufs - l)
    pre = mix * gain
    a = np.abs(pre).max(axis=0)
    info.update(premaster_gain_db=float(todb(gain)), premaster_peak_dbfs=float(todb(a.max())),
                softclip_knee_db=knee_db, softclip_ceiling_db=ceil_db,
                samples_above_knee_pct=float((a > dbg(knee_db)).mean() * 100),
                samples_above_ceiling_pct=float((a > dbg(ceil_db)).mean() * 100),
                limiter_max_gr_db=float(gr.max()), limiter_active_pct=float((gr > 0.05).mean() * 100))
    stems = {k: v * gain for k, v in stems.items()}
    return out, pre, stems, info
