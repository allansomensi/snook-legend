#!/usr/bin/env python3
"""Snook Legend - 76 s cinematic trailer score, synthesised from scratch.

    python3 make_score.py            # regenerates everything deterministically

Outputs (in $TRAILER_AUDIO, or $TRAILER_WORK/audio): music_master.wav (24-bit),
music_master_f32.wav, stem_{drums,bass,tonal,fx}.wav, sfx/*.wav, timing.json.
Run verify.py afterwards for the measurements and the plots. Everything is
synthesised here (numpy, scipy): no samples, nothing recorded.
"""
import json
import os
import sys
import time

# single-threaded BLAS/OpenMP: light on a shared machine and no thread-order rounding differences
for _v in ('OMP_NUM_THREADS', 'OPENBLAS_NUM_THREADS', 'MKL_NUM_THREADS'):
    os.environ[_v] = '1'

import numpy as np
import soundfile as sf

import sl_inst as I
from sl_dsp import (SR, dbg, fade, m2f, pingpong, rng_for, sec, todb, true_peak_db, lufs_integrated)
from sl_mix import Mix, STEMS, master

HERE = os.path.dirname(os.path.abspath(__file__))
# Where it is all written: beside the trailer's other work.
OUT = os.environ.get('TRAILER_AUDIO') or os.path.join(os.environ.get('TRAILER_WORK', '/tmp/snook-trailer'), 'audio')
os.makedirs(OUT, exist_ok=True)
DUR = 76.0
BPM, BEAT, BAR, S16 = 120.0, 0.5, 2.0, 0.125
E = I.T_PK                      # percussive voices are placed this much early -> peak on the grid

# ----------------------------------------------------------------------------
# harmony (D minor).  MIDI numbers: D2 = 38, D3 = 50, D4 = 62, A4 = 69.
# ----------------------------------------------------------------------------
CH = {
    'Dm': dict(sub=26, ost=(50, 53, 57), stab=(38, 45, 50, 53, 57), pad=(50, 57, 62, 65, 69)),
    'Bb': dict(sub=34, ost=(50, 53, 58), stab=(34, 41, 46, 50, 53), pad=(50, 58, 62, 65, 70)),
    'F':  dict(sub=29, ost=(48, 53, 57), stab=(41, 48, 53, 57, 60), pad=(48, 57, 60, 65, 69)),
    'C':  dict(sub=36, ost=(48, 52, 55), stab=(36, 43, 48, 52, 55), pad=(48, 55, 60, 64, 67)),
    'Gm': dict(sub=31, ost=(50, 55, 58), stab=(43, 50, 55, 58, 62), pad=(50, 58, 62, 67, 70)),
    'A':  dict(sub=33, ost=(49, 52, 57), stab=(45, 52, 57, 61, 64), pad=(49, 57, 61, 64, 69)),
    'D5': dict(sub=26, ost=(50, 57, 62), stab=(38, 45, 50, 57, 62), pad=(50, 57, 62, 69, 74)),
}
ACT1 = ['Dm', 'Dm', 'Bb', 'C', 'Dm', 'Bb', 'F', 'C']
ACT2 = ['Dm', 'Bb', 'F', 'C', 'Dm', 'Bb', 'Gm', 'A']
PLAT = ['Bb', 'F', 'Gm', 'A']
CLIM = ['Dm', 'Bb', 'F', 'C']

# The motif ("call", 5 notes: D A | Bb A F) and its tonal answer (F C | D C G).
# (beat offset, length in beats, midi) in the D4 register.
CALL = [(0, 2, 62), (2, 2, 69), (4, 1.5, 70), (5.5, 0.5, 69), (6, 2, 65)]
ANSW = [(8, 2, 65), (10, 2, 72), (12, 1.5, 74), (13.5, 0.5, 72), (14, 2, 67)]
THEME = CALL + ANSW
THEME_VEL = [0.88, 0.92, 1.0, 0.86, 0.92, 0.9, 0.95, 1.0, 0.88, 0.95]

ACC = [1.0 if s in (0, 3, 6, 9, 12, 14) else 0.6 for s in range(16)]     # 3+3+3+3+2+2

PAT = {  # 16th-step -> velocity. lo = low taiko, sn = snare ensemble, tom = high taiko fill
    'A':  dict(lo={0: 1.0, 3: .45, 6: .7, 10: .6}, sn={8: 1.0}, tom={}),
    'A2': dict(lo={0: 1.0, 3: .45, 6: .7, 10: .6, 13: .4}, sn={8: 1.0}, tom={14: .55, 15: .65}),
    'B':  dict(lo={0: 1.0, 3: .5, 6: .75, 10: .65, 11: .4}, sn={8: 1.0, 15: .3}, tom={}),
    'B2': dict(lo={0: 1.0, 3: .5, 6: .75, 10: .65}, sn={8: 1.0, 12: .45, 13: .55, 14: .7, 15: .85},
               tom={10: .5, 11: .6}),
    'C':  dict(lo={0: 1.0, 3: .55, 6: .8, 9: .4, 10: .7, 13: .5}, sn={8: 1.0, 14: .4}, tom={15: .5}),
    'C2': dict(lo={0: 1.0, 3: .55, 6: .8, 10: .7}, sn={8: 1.0, 11: .4},
               tom={12: .5, 13: .6, 14: .7, 15: .8}),
    'D':  dict(lo={0: 1.0, 3: .6, 6: .85, 8: .5, 10: .75, 11: .5, 13: .55, 14: .6},
               sn={4: .35, 8: 1.0, 15: .45}, tom={}),
    'D2': dict(lo={0: 1.0, 3: .6, 6: .85, 8: .5, 10: .75}, sn={4: .35, 8: 1.0, 14: .6, 15: .75},
               tom={10: .55, 11: .65, 12: .6, 13: .7}),
}

_RNG = {}


def R(name):
    if name not in _RNG:
        _RNG[name] = rng_for(name)
    return _RNG[name]


# ----------------------------------------------------------------------------
# scene gates
# ----------------------------------------------------------------------------
def build_gates(n):
    t = np.arange(n) / SR

    def cosfade(t0, t1):           # 1 before t0 -> 0 after t1
        u = np.clip((t - t0) / (t1 - t0), 0, 1)
        return 0.5 + 0.5 * np.cos(np.pi * u)

    g = {}
    g['open'] = cosfade(11.738, 11.750)                       # dead silence from 11.750
    m = np.where(t < 11.95, 0.0, 1.0)
    tail = dbg(-78.0 * np.clip((t - 64.12) / 0.9, 0, 1))      # band stops: fast tail after 64.0
    g['main'] = m * tail * (t < 65.02)
    g['pre67'] = np.where(t < 64.2, 0.0, 1.0) * cosfade(66.888, 66.900)   # swell cuts at 66.9
    g['end'] = np.where(t < 66.95, 0.0, 1.0) * cosfade(72.8, 75.47) ** 1.2  # silence by 75.5
    return g


# ----------------------------------------------------------------------------
# track table: stem, scene, level (mode, dB), hall/room sends (dB), eq ...
# ----------------------------------------------------------------------------
STR_EQ = [('hp', 95.0, 2), ('peak', 420.0, 1.2, 1.5), ('peak', 2900.0, 1.2, 2.5), ('hishelf', 5000.0, 0.7, 2.0),
          ('lp', 10000.0, 2)]
SD = (6.0, 0.22)                # sync-duck (depth dB, release s) for sustained layers at hard sync hits


def declare(mix):
    T = mix.tr
    # ---- cold open / build (scene 'open')
    T('o_drone', 'bass', 'open', level=('rms', -27.0), hall=-20)
    T('o_air', 'fx', 'open', level=('rms', -43.0), hall=-14, width=1.4)
    T('o_heart', 'drums', 'open', level=('peak', -13.0), hall=-22, mono=True)
    T('o_piano', 'tonal', 'open', level=('peak', -17.0), hall=-5, eqs=[('hp', 110.0, 2)])
    T('o_bell', 'tonal', 'open', level=('peak', -30.0), hall=-6)
    T('o_pad', 'tonal', 'open', level=('rms', -25.0), hall=-8, eqs=STR_EQ, width=1.5)
    T('o_riser', 'fx', 'open', level=('rms', -20.5), hall=-14, width=1.3)
    T('o_rev', 'fx', 'open', level=('rms', -22.0), hall=-18)
    T('o_ticks', 'drums', 'open', level=('peak', -12.0), room=-10, hall=-18)
    T('o_snare', 'drums', 'open', level=('peak', -11.5), room=-9, hall=-18)
    T('o_boom', 'drums', 'open', level=('peak', -8.0), room=-18, hall=-22)
    # ---- main body
    T('taiko', 'drums', 'main', level=('rms', -14.0), room=-15, hall=-24, eqs=[('hishelf', 3000.0, 0.7, 2.5)])
    T('boom', 'drums', 'main', level=('rms', -17.0), mono=True)
    T('snare', 'drums', 'main', level=('rms', -15.5), room=-8, hall=-17)
    T('toms', 'drums', 'main', level=('rms', -19.0), room=-10, hall=-19)
    T('hats', 'drums', 'main', level=('peak', -10.0), room=-16)
    T('clack', 'drums', 'main', level=('peak', -9.0), room=-9, hall=-15)
    T('crash', 'drums', 'main', level=('peak', -7.0), hall=-12, eqs=[('hp', 300.0, 2)], width=1.3)
    T('kick_p', 'drums', 'main', level=('peak', -11.0), room=-18)
    T('heart', 'drums', 'main', level=('peak', -10.0), hall=-20, mono=True)
    T('sclick', 'drums', 'main', level=('gain', -1.5), room=-14, mono=True)
    T('sub', 'bass', 'main', level=('rms', -18.0), mono=True, duck=4.5)
    T('pbass', 'bass', 'main', level=('rms', -17.5), room=-24, mono=True, duck=3.5,
      eqs=[('hp', 45.0, 2), ('peak', 240.0, 1.0, -2.0)])
    T('ost_lo', 'tonal', 'main', level=('rms', -21.5), hall=-13, room=-12, eqs=STR_EQ, sduck=SD)
    T('ost_mid', 'tonal', 'main', level=('rms', -18.5), hall=-12, room=-12, eqs=STR_EQ, sduck=SD, width=1.3)
    T('ost_hi', 'tonal', 'main', level=('rms', -20.0), hall=-11, room=-12, eqs=STR_EQ, sduck=SD, width=1.5)
    T('pad', 'tonal', 'main', level=('rms', -22.5), hall=-9, eqs=STR_EQ, duck=1.5, sduck=SD, width=1.5)
    T('brass', 'tonal', 'main', level=('rms', -15.5), hall=-11, room=-15,
      eqs=[('hp', 60.0, 2), ('peak', 300.0, 1.0, -1.5), ('peak', 620.0, 1.5, -2.5), ('hishelf', 2500.0, 0.7, 2.0)],
      sduck=SD, width=1.25)
    T('stabs', 'tonal', 'main', level=('rms', -17.5), hall=-11, room=-14, eqs=[('hp', 55.0, 2)], sduck=SD, width=1.25)
    T('hstr', 'tonal', 'main', level=('rms', -17.5), hall=-8, eqs=STR_EQ + [('peak', 600.0, 2.5, -2.5)], sduck=SD, width=1.4)
    T('choir', 'tonal', 'main', level=('rms', -21.0), hall=-7, eqs=[('hp', 140.0, 2), ('peak', 660.0, 2.0, -3.5)],
      duck=1.0, sduck=SD, width=1.6)
    T('pluck', 'tonal', 'main', level=('rms', -20.5), hall=-11, eqs=[('hp', 150.0, 2), ('hishelf', 3000.0, 0.7, 3.0)],
      sduck=SD, width=1.5)
    T('lead', 'tonal', 'main', level=('rms', -19.5), hall=-7, eqs=[('hp', 150.0, 2), ('hishelf', 3000.0, 0.7, 3.0)], width=1.3)
    T('lowpno', 'tonal', 'main', level=('peak', -9.0), hall=-10, eqs=[('hp', 30.0, 2)], sduck=SD)
    T('impact', 'fx', 'main', level=('peak', 2.0), hall=-9)
    T('braam', 'fx', 'main', level=('rms', -9.5), hall=-9, sduck=(9.0, 0.4), width=1.2)
    T('riser', 'fx', 'main', level=('rms', -20.0), hall=-14, width=1.3)
    T('rev', 'fx', 'main', level=('rms', -21.0), hall=-18, width=1.3)
    # ---- 64.4-66.9 hush
    T('p_drone', 'bass', 'pre67', level=('rms', -42.0), hall=-20)
    T('p_swell', 'fx', 'pre67', level=('rms', -34.5), hall=-10, width=1.4)
    # ---- title slam / outro
    T('e_impact', 'fx', 'end', level=('peak', 3.0), hall=-8)
    T('e_braam', 'fx', 'end', level=('rms', -8.0), hall=-8, sduck=(9.0, 0.45), width=1.2)
    T('e_drums', 'drums', 'end', level=('peak', -1.0), hall=-12, room=-14)
    T('e_boom', 'drums', 'end', level=('peak', -8.0), mono=True)
    T('e_sclick', 'drums', 'end', level=('gain', -1.5), room=-14, mono=True)
    T('e_crash', 'drums', 'end', level=('peak', -7.0), hall=-10, eqs=[('hp', 300.0, 2)], width=1.3)
    T('e_pad', 'tonal', 'end', level=('rms', -17.0), hall=-7, eqs=STR_EQ, sduck=(6.0, 0.25), width=1.5)
    T('e_choir', 'tonal', 'end', level=('rms', -18.0), hall=-6, eqs=[('hp', 140.0, 2)], sduck=(6.0, 0.25), width=1.6)
    T('e_brass', 'tonal', 'end', level=('rms', -18.0), hall=-9, eqs=[('hp', 60.0, 2)], sduck=(6.0, 0.25), width=1.25)
    T('e_sub', 'bass', 'end', level=('rms', -18.0), mono=True, sduck=(6.0, 0.25))
    T('e_piano', 'tonal', 'end', level=('peak', -8.5), hall=-5, eqs=[('hp', 100.0, 2)])
    T('e_bell', 'tonal', 'end', level=('peak', -22.0), hall=-6)
    T('e_lowpno', 'tonal', 'end', level=('peak', -8.0), hall=-9, eqs=[('hp', 30.0, 2)], sduck=(4.0, 0.15))


# ----------------------------------------------------------------------------
# building blocks
# ----------------------------------------------------------------------------
def ost_bar(mix, t0, ch, vel, layers=('lo', 'mid'), bright=1.0, ch2=None, steps=range(16),
            vel_end=None, acc=ACC, gain_db=0.0):
    """One bar of 16th-note spiccato ostinato. Pattern on the mid/hi layer:
    pedal-pedal-mid-pedal-top-pedal-mid-pedal; the low layer hammers the root."""
    for s in steps:
        c = CH[ch2 if (ch2 and s >= 8) else ch]
        p, m, tp = c['ost']
        pat = [p, p, m, p, tp, p, m, p]
        t = t0 + s * S16
        vv = vel if vel_end is None else vel + (vel_end - vel) * s / 15.0
        for lay in layers:
            r = R('ost_' + lay)
            dt = 0.0 if s == 0 else float(np.clip(r.normal(0, 0.0025), -0.006, 0.006))
            v = vv * acc[s] * (1.0 if s % 2 == 0 else 0.93) * float(dbg(r.uniform(-1.5, 1.5)))
            note = {'lo': c['sub'] + 12, 'mid': pat[s % 8], 'hi': pat[s % 8] + 12}[lay]
            mix.tr('ost_' + lay).add(I.str_stac(m2f(note), min(v, 1.15), r, bright=bright), t + dt, gain=float(dbg(gain_db)))


def low_hit(mix, t, vel, track='taiko', ens=False, f0=50.0, duck=True, click=1.0):
    r = R('taiko')
    if ens:
        x = I.taiko_ens(vel, r, 48.0, 0.15, click)
    else:
        x = I.taiko(vel, r, f0 * r.uniform(0.97, 1.03), 145.0, 0.125, 1.0, r.uniform(-0.15, 0.15))
    mix.tr(track).add(x, t, early=E)
    if duck and vel >= 0.55:
        mix.duck_times.append((t, min(1.0, vel)))


def downbeat(mix, t, size=1.0, crash=True, boom=True, label=None, crash_dur=2.8, crash_vel=1.0, click=1.0):
    """Bar-downbeat accent: ensemble taiko + sub boom (+ crash). Exactly on the grid.
    Hard sync points get a sharper beater/stick transient (click > 1)."""
    low_hit(mix, t, size, ens=True, click=click)
    if boom:
        mix.tr('boom').add(I.sub_boom(size), t, early=E)
    if crash:
        mix.tr('crash').add(I.crash(R('crash'), crash_dur, vel=crash_vel), t, early=E)
    if label:
        mix.hit(t, label, 'downbeat')


def drums_bar(mix, t0, pat, vel=1.0, hats=True, clacks=1, down=True, crash=False, boom=True,
              label=None, hat_vel=1.0):
    p = PAT[pat]
    r = R('drums')
    for s, v in p['lo'].items():
        t = t0 + s * S16
        if s == 0:
            if down:
                downbeat(mix, t, vel, crash=crash, boom=boom, label=label,
                         click=1.9 if any(abs(t - q) < 1e-6 for q in SYNC) else 1.0)
            continue
        dt = float(np.clip(r.normal(0, 0.002), -0.004, 0.004))
        low_hit(mix, t + dt, v * vel * float(dbg(r.uniform(-1, 1))))
    for s, v in p['sn'].items():
        t = t0 + s * S16
        dt = 0.0 if s % 4 == 0 else float(np.clip(r.normal(0, 0.002), -0.004, 0.004))
        mix.tr('snare').add(I.snare_ens(v * vel, R('snare'), players=4 if v > 0.6 else 3), t + dt, early=E)
        if v >= 0.9:
            mix.tr('toms').add(I.taiko(0.8 * vel, R('toms'), 95.0, 210.0, 0.07, 0.6, 0.0), t, early=E)
    for i, (s, v) in enumerate(sorted(p['tom'].items())):
        t = t0 + s * S16 + float(np.clip(r.normal(0, 0.002), -0.004, 0.004))
        f = 128.0 - 9.0 * i
        mix.tr('toms').add(I.taiko(v * vel, R('toms'), f, f * 2.1, 0.075, 0.8, -0.5 + 0.25 * i), t, early=E)
    if hats:
        rh = R('hats')
        hv = [0.9, 0.35, 0.6, 0.35]
        for s in range(16):
            v = hv[s % 4] * hat_vel * float(dbg(rh.uniform(-1.5, 1.5)))
            dt = float(np.clip(rh.normal(0, 0.0015), -0.003, 0.003))
            mix.tr('hats').add(I.tick(v, rh, 0.022 if s % 4 else 0.03, 7000.0, 0.3 if s % 2 else -0.3),
                               t0 + s * S16 + dt, early=E)
    if clacks:
        rc = R('clack')
        cp = {3: .8, 11: .6, 14: .45} if clacks == 1 else {3: .7, 6: .5, 11: .75, 13: .4}
        for i, (s, v) in enumerate(cp.items()):
            pn = -0.55 if i % 2 == 0 else 0.55
            mix.tr('clack').add(I.clack(v, rc, rc.uniform(0.94, 1.06), pn), t0 + s * S16, early=E / 2)


def bass_bar(mix, t0, ch, vel=1.0, sixteenths=False, ch2=None, sub=True, sub_db=0.0):
    r = R('bass')
    steps = range(16) if sixteenths else range(0, 16, 2)
    for s in steps:
        c = CH[ch2 if (ch2 and s >= 8) else ch]
        a = 1.0 if s in (0, 6, 12) else (0.74 if s % 2 == 0 else 0.55)
        mix.tr('pbass').add(I.pulse_bass(m2f(c['sub'] + 12), 0.10 if sixteenths else 0.20, vel * a, r),
                            t0 + s * S16)
    if sub:
        if ch2:
            mix.tr('sub').add(I.sub_note(m2f(CH[ch]['sub']), BAR / 2 - 0.05, r), t0, gain=float(dbg(sub_db)))
            mix.tr('sub').add(I.sub_note(m2f(CH[ch2]['sub']), BAR / 2 - 0.05, r), t0 + BAR / 2, gain=float(dbg(sub_db)))
        else:
            mix.tr('sub').add(I.sub_note(m2f(CH[ch]['sub']), BAR - 0.06, r), t0, gain=float(dbg(sub_db)))


def pad_bar(mix, t0, ch, vel, dur=BAR, track='pad', att=0.18, rel=0.5, bright=1.0, notes=None, trem=0.0):
    r = R(track)
    for m in (notes or CH[ch]['pad']):
        mix.tr(track).add(I.str_sus(m2f(m), dur - 0.06, vel, r, att, rel, bright=bright, trem=trem),
                          t0, early=0.03)


def choir_bar(mix, t0, ch, vel, dur=BAR, vowel='ah', track='choir', att=0.25, rel=0.55, notes=None):
    r = R(track)
    for m in (notes or CH[ch]['pad'][1:]):
        mix.tr(track).add(I.choir(m2f(m), dur - 0.08, vel, r, vowel, att, rel), t0, early=0.05)


def play_line(mix, track, kind, notes, t0, tp, vel, velmap=None, gap=0.04, gain_db=0.0, **kw):
    r = R(track + kind)
    g = float(dbg(gain_db))
    for i, (b, d, m) in enumerate(notes):
        v = vel * (velmap[i] if velmap else 1.0)
        f = m2f(m + tp)
        dur = d * BEAT - gap
        if kind == 'brass':
            mix.tr(track).add(I.brass(f, dur, v, r, **kw), t0 + b * BEAT, gain=g, early=0.012)
        elif kind == 'strings':
            mix.tr(track).add(I.str_sus(f, dur, v, r, att=0.07, rel=0.22, vib=7.0, bright=1.25, **kw),
                              t0 + b * BEAT, early=0.02)
        elif kind == 'choir':
            mix.tr(track).add(I.choir(f, dur, v, r, 'ah', att=0.09, rel=0.3), t0 + b * BEAT, early=0.03)
        elif kind == 'piano':
            mix.tr(track).add(I.felt_piano(f, kw.get('ring', 5.0), v, r), t0 + b * BEAT)
        elif kind == 'bell':
            mix.tr(track).add(I.bell(f, kw.get('ring', 4.0), v, r), t0 + b * BEAT)


def pre_hit(mix, track, sig, T, gap=0.03):
    """Place a riser / reverse swell so it ends `gap` before the hit at T (a short breath)."""
    mix.tr(track).add(fade(sig, 0.0, 0.02), T - gap - sig.shape[-1] / SR)


def stab(mix, t, ch, dur, vel, track='stabs'):
    r = R('stabs')
    for m in CH[ch]['stab']:
        mix.tr(track).add(I.brass(m2f(m), dur, vel, r, att=0.018, rel=0.11), t, early=0.010)


def snare_roll(mix, t0, t1, step, v0, v1, track='snare', players=3):
    r = R('roll')
    ts = np.arange(t0, t1 - 1e-6, step)
    for i, t in enumerate(ts):
        v = v0 + (v1 - v0) * (i / max(len(ts) - 1, 1)) ** 1.4
        v *= (1.0 if i % 2 == 0 else 0.85)
        mix.tr(track).add(I.snare_ens(v, r, players=players, spread_t=0.006), t, early=E)


# ----------------------------------------------------------------------------
# sections
# ----------------------------------------------------------------------------
def cold_open_and_build(mix):
    r = R('open')
    # --- low D drone fading in from silence, swelling through the build
    d = I.drone(11.8, r)
    t = np.arange(d.shape[-1]) / SR
    env = 0.16 * (1.0 - np.exp(-t / 0.7)) + np.clip(t / 7.0, 0, 1) ** 2.2 * 0.42 \
        + np.clip((t - 7.5) / 4.25, 0, 1) ** 2 * 0.42        # audible within ~0.5 s, then a slow swell
    mix.tr('o_drone').add(d * env, 0.0)
    a = I.air(11.8, r)
    mix.tr('o_air').add(a * (0.1 * (1.0 - np.exp(-t / 1.0)) + np.clip(t / 6.0, 0, 1) ** 1.5 * 0.4
                             + np.clip((t - 8) / 3.75, 0, 1) ** 2 * 0.5), 0.0)
    # --- heartbeat booms
    for tt, v in ((2.0, 0.72), (4.0, 0.82), (6.0, 0.92)):
        mix.tr('o_heart').add(I.heartbeat(v, r), tt, early=0.008)
        mix.hit(tt, 'heartbeat', 'soft')
    # --- motif (call) at half speed on felt piano + faint bell an octave up
    vel = [0.55, 0.6, 0.68, 0.5, 0.62]
    for (b, dlen, m), v in zip(CALL, vel):
        tt = 1.0 + b * 1.0                       # one beat = 1 s here (half time)
        mix.tr('o_piano').add(I.felt_piano(m2f(m), 6.0, v, R('o_piano')), tt)
        mix.tr('o_bell').add(I.bell(m2f(m + 12), 4.5, v, R('o_bell')), tt + 0.012)
        mix.hit(tt, 'motif (felt piano)', 'note')
    mix.tr('o_piano').add(I.felt_piano(m2f(50), 6.0, 0.45, R('o_piano')), 1.0)       # low D3 under note 1
    # dotted-8th echo on the piano
    pb = mix.tr('o_piano').buf[:, :sec(11.8)].astype(float)
    mix.tr('o_piano').add(pingpong(pb, 0.375, fb=0.42, taps=5, lpf=2600.0, wet=0.22), 0.0)
    # --- pp strings entering under the open, crescendo + tremolo through the build
    for m, t_in, v in ((50, 3.5, 0.5), (57, 4.5, 0.5), (62, 6.0, 0.45)):
        x = I.str_sus(m2f(m), 11.75 - t_in, v, R('o_pad'), att=3.0, rel=0.1, bright=0.7)
        mix.tr('o_pad').add(x, t_in)
    for m in (62, 65, 69, 74, 76):               # Dm(add9) cluster, bowed tremolo, swelling
        x = I.str_sus(m2f(m), 3.75, 0.9, R('o_pad'), att=3.4, rel=0.05, bright=1.2, trem=0.75)
        tt = np.arange(x.shape[-1]) / SR
        mix.tr('o_pad').add(x * (0.25 + 1.6 * np.clip(tt / 3.75, 0, 1) ** 2), 8.0)
    # --- build 8.0 -> 11.75
    mix.tr('o_riser').add(I.riser(3.75, r, 250.0, 9000.0, 73.4, 587.3, (3.0, 26.0)), 8.0)
    mix.tr('o_rev').add(I.reverse_swell(3.0, r, mix.hall), 11.75 - 3.0)
    ticks = [8.0, 8.5] + [9.0 + 0.25 * i for i in range(4)] + [10.0 + 0.125 * i for i in range(8)] \
        + [11.0 + 0.0625 * i for i in range(12)]
    for i, tt in enumerate(ticks):
        u = (tt - 8.0) / 3.75
        v = 0.35 + 0.65 * u ** 1.3
        pn = -0.5 if i % 2 == 0 else 0.5
        mix.tr('o_ticks').add(I.clack(v, r, 1.0 + 0.10 * u, pn), tt, early=E / 2)
        mix.tr('o_ticks').add(I.tick(v * 0.35, r, 0.02, 7500.0, -pn), tt, early=E)
    mix.hit(8.0, 'build starts (ticks: quarter -> 8th -> 16th -> 32nd)', 'section')
    snare_roll(mix, 10.0, 11.0, 0.125, 0.16, 0.42, track='o_snare')
    snare_roll(mix, 11.0, 11.74, 0.0625, 0.42, 1.0, track='o_snare')
    for tt, v in ((8.0, 0.5), (9.0, 0.58), (10.0, 0.66), (10.5, 0.72), (11.0, 0.8), (11.25, 0.88), (11.5, 0.96)):
        mix.tr('o_boom').add(I.taiko(v, r, 48.0, 130.0, 0.14, 0.7), tt, early=E)
    mix.hit(11.75, 'cut to silence', 'cut')


def break_and_logo(mix):
    r = R('hits')
    # ---- 12.0 BREAK HIT
    mix.tr('impact').add(I.impact(r, 1.0, 3.0), 12.0, early=E)
    mix.tr('braam').add(I.braam([26, 38, 50], 1.95, r, drive=5.0, bright=0.9, weights=[1, 1, .6]) * 0.85, 12.0)
    mix.tr('crash').add(I.crash(R('crash'), 2.5, bright=0.6, vel=0.6), 12.0, early=E)
    low_hit(mix, 12.0, 1.0, ens=True, click=1.9, duck=False)                # the big drum
    mix.tr('boom').add(I.sub_boom(1.0, tau=0.45), 12.0, early=E)
    mix.hit(12.0, 'BREAK HIT (impact + braam D)', 'sync')
    mix.tr('heart').add(I.heartbeat(0.85, r), 13.0, early=0.008)          # slowed pulse
    mix.hit(13.0, 'slow pulse', 'soft')
    pre_hit(mix, 'rev', I.reverse_swell(0.9, r, mix.hall, bright=0.7) * 0.7, 14.0)
    # ---- 14.0 LOGO HIT
    mix.tr('impact').add(I.impact(r, 1.3, 3.5, drop=(90.0, 30.0, 0.45)), 14.0, early=E)
    mix.tr('braam').add(I.braam([26, 38, 45, 50, 53, 57], 1.95, r, drive=5.5, bright=1.05,
                                weights=[1, 1, .8, .7, .55, .4]), 14.0)
    mix.tr('crash').add(I.crash(R('crash'), 3.0), 14.0, early=E)
    low_hit(mix, 14.0, 1.0, ens=True, click=1.9, duck=False)
    mix.tr('boom').add(I.sub_boom(1.0, tau=0.5), 14.0, early=E)
    mix.tr('snare').add(I.snare_ens(0.9, R('snare')), 14.0 + 0.004, early=E)
    mix.tr('lowpno').add(I.felt_piano(m2f(26), 4.0, 1.0, r, bright=1.3) + I.felt_piano(m2f(38), 4.0, 1.0, r, bright=1.3),
                         14.0)
    choir_bar(mix, 14.0, 'Dm', 0.75, dur=1.9, vowel='oh', att=0.3, rel=0.5, notes=(50, 57, 62, 65))
    mix.hit(14.0, 'LOGO HIT (impact + braam Dm)', 'sync')
    pre_hit(mix, 'rev', I.reverse_swell(1.8, r, mix.hall), 16.0)
    pre_hit(mix, 'riser', I.riser(1.2, r, 400.0, 8000.0, 146.8, 440.0, (8.0, 24.0)) * 0.5, 16.0)


def act1(mix):
    T0 = 16.0
    for b, ch in enumerate(ACT1):
        t0 = T0 + b * BAR
        second = b >= 4
        ost_bar(mix, t0, ch, 0.86 if not second else 0.92, layers=('lo', 'mid') if not second else ('lo', 'mid', 'hi'),
                gain_db=0.0 if not second else -2.5)       # make room for the brass theme
        pat = ('A', 'A2', 'A', 'A2', 'B', 'B', 'B', 'B2')[b]
        drums_bar(mix, t0, pat, 1.0, clacks=1 + b % 2, crash=(b in (0, 4)), label=f'act1 bar {b + 1} downbeat')
        bass_bar(mix, t0, ch, 0.9)
        if b in (0, 2):
            stab(mix, t0, ch, 0.36, 1.0)
        elif b in (1, 3):
            stab(mix, t0, ch, 0.26, 0.72)
        if b < 4:
            for s in (6, 12):
                stab(mix, t0 + s * S16, ch, 0.12, 0.55)
            pad_bar(mix, t0, ch, 0.5, bright=0.8, notes=CH[ch]['pad'][:3])
        else:
            pad_bar(mix, t0, ch, 0.7)
    mix.tr('impact').add(I.impact(R('hits'), 0.8, 1.6, drop=(80.0, 36.0, 0.3), rumble=0.4), 16.0, early=E)
    mix.hit(16.0, 'ACT 1 downbeat (groove in)', 'sync')
    # motif in low brass from bar 5 (24.0): D3 register + octave below
    play_line(mix, 'brass', 'brass', THEME, 24.0, -12, 0.95, THEME_VEL, gain_db=2.0)
    play_line(mix, 'brass', 'brass', THEME, 24.0, -24, 0.85, THEME_VEL, gain_db=2.0)
    mix.hit(24.0, 'motif enters (low brass)', 'note')
    pre_hit(mix, 'rev', I.reverse_swell(2.0, R('fx'), mix.hall), 32.0)


def act2(mix):
    T0 = 32.0
    for b, ch in enumerate(ACT2[:6]):
        t0 = T0 + b * BAR
        ost_bar(mix, t0, ch, 0.97, layers=('lo', 'mid', 'hi'), bright=1.1, gain_db=-2.0)
        pat = ('C', 'C', 'C', 'C2', 'C', 'C2')[b]
        drums_bar(mix, t0, pat, 1.0, clacks=1 + b % 2, crash=(b in (0, 2, 4)), label=f'act2 bar {b + 1} downbeat',
                  hat_vel=1.15)
        bass_bar(mix, t0, ch, 1.0, sixteenths=True)
        pad_bar(mix, t0, ch, 0.8, bright=1.1)
        choir_bar(mix, t0, ch, 0.8)
        stab(mix, t0, ch, 0.3, 0.8 if b % 2 == 0 else 0.6)
    mix.tr('impact').add(I.impact(R('hits'), 0.85, 1.6, drop=(80.0, 36.0, 0.3), rumble=0.4), 32.0, early=E)
    mix.hit(32.0, 'ACT 2 downbeat (lift, crash)', 'sync')
    # motif an octave up: high strings (D4 + D5), choir doubling, brass underneath
    play_line(mix, 'hstr', 'strings', THEME, 32.0, 0, 0.9, THEME_VEL)
    play_line(mix, 'hstr', 'strings', THEME, 32.0, 12, 0.95, THEME_VEL)
    play_line(mix, 'choir', 'choir', THEME, 32.0, 0, 0.85, THEME_VEL)
    play_line(mix, 'brass', 'brass', THEME, 32.0, -12, 0.8, THEME_VEL, gain_db=1.0)
    # call again 40-44, horns join an octave higher
    play_line(mix, 'hstr', 'strings', CALL, 40.0, 0, 0.95, THEME_VEL)
    play_line(mix, 'hstr', 'strings', CALL, 40.0, 12, 1.0, THEME_VEL)
    play_line(mix, 'choir', 'choir', CALL, 40.0, 0, 0.9, THEME_VEL)
    play_line(mix, 'brass', 'brass', CALL, 40.0, -12, 0.85, THEME_VEL)
    play_line(mix, 'brass', 'brass', CALL, 40.0, 0, 0.8, THEME_VEL)

    # ---- 44.0-48.0 rapid-fire: accented 8ths, Gm -> A, rising line
    line = [67, 67, 70, 70, 74, 74, 79, 79, 69, 69, 73, 73, 76, 76, 81, 81]
    r = R('rapid')
    for k in range(16):
        t = 44.0 + k * 0.25
        ch = 'Gm' if k < 8 else 'A'
        cres = 0.74 + 0.26 * k / 15.0
        onb = (k % 2 == 0)
        low_hit(mix, t, cres * (1.0 if onb else 0.86), ens=True)
        mix.tr('snare').add(I.snare_ens(cres * (0.95 if onb else 0.8), R('snare')), t, early=E)
        if k % 4 == 0:
            mix.tr('boom').add(I.sub_boom(0.8 * cres), t, early=E)
        for m in CH[ch]['stab']:
            mix.tr('stabs').add(I.brass(m2f(m), 0.15, cres, R('stabs'), att=0.014, rel=0.07), t, early=0.008)
        top = line[k]
        mix.tr('brass').add(I.brass(m2f(top - 12), 0.16, cres, R('brassbrass'), att=0.014, rel=0.07), t, early=0.008)
        for tp, v in ((0, 1.0), (12, 0.9)):
            mix.tr('hstr').add(I.str_stac(m2f(top + tp), min(1.1, 1.1 * cres), R('hstrstrings'), dur=0.16, nv=7,
                                          bright=1.3) * 4.2, t)
        mix.hit(t, '8th-note accent', 'accent')
    for b, ch in ((6, 'Gm'), (7, 'A')):
        t0 = T0 + b * BAR
        acc8 = [0.85 if s % 2 == 0 else 0.45 for s in range(16)]
        ost_bar(mix, t0, ch, 0.95, layers=('lo', 'mid', 'hi'), bright=1.15, acc=acc8, gain_db=-1.0)
        bass_bar(mix, t0, ch, 1.0, sixteenths=False)
        choir_bar(mix, t0, ch, 0.85)
        rh = R('hats')
        for s in range(16):
            mix.tr('hats').add(I.tick(0.8 if s % 2 == 0 else 0.4, rh, 0.022, 7000.0, 0.3 if s % 2 else -0.3),
                               t0 + s * S16, early=E)
    mix.tr('crash').add(I.crash(R('crash'), 2.8), 44.0, early=E)
    mix.tr('crash').add(I.crash(R('crash'), 2.0, vel=0.8), 46.0, early=E)
    # 16th snare ghosts between the 8ths in the last bar, crescendo
    for i, s in enumerate(range(1, 16, 2)):
        mix.tr('snare').add(I.snare_ens(0.3 + 0.4 * i / 7.0, R('snare'), players=3), 46.0 + s * S16, early=E)
    pre_hit(mix, 'riser', I.riser(1.2, R('fx'), 500.0, 10000.0, 220.0, 880.0, (10.0, 32.0)), 48.0)
    pre_hit(mix, 'rev', I.reverse_swell(1.5, R('fx'), mix.hall) * 0.8, 48.0)


def platforms(mix):
    T0 = 48.0
    r = R('plat')
    arp = {'Bb': (58, 62, 65, 70, 74, 77), 'F': (57, 60, 65, 69, 72, 77),
           'Gm': (58, 62, 67, 70, 74, 79), 'A': (57, 61, 64, 69, 73, 76)}
    order = [0, 2, 3, 4, 2, 3, 4, 5, 3, 4, 2, 3, 4, 3, 2, 1]
    # one clean hit at 48.000, then space
    mix.tr('boom').add(I.sub_boom(0.95), T0, early=E)
    low_hit(mix, T0, 1.0, ens=True, click=1.9)
    mix.tr('crash').add(I.crash(R('crash'), 2.6, bright=1.1, vel=0.55), T0, early=E)
    mix.tr('impact').add(I.impact(R('hits'), 0.7, 1.2, drop=(75.0, 40.0, 0.25), rumble=0.2), T0, early=E)
    mix.hit(T0, 'PLATFORMS downbeat (clean hit)', 'sync')
    for b, ch in enumerate(PLAT):
        t0 = T0 + b * BAR
        build = max(0.0, (b - 2 + 1) / 2.0) if b >= 2 else 0.0      # 0, 0, .5, 1
        if b > 0:
            mix.tr('boom').add(I.sub_boom(0.7), t0, early=E)
            low_hit(mix, t0, 0.75, ens=False)
            mix.hit(t0, f'platforms bar {b + 1} accent', 'downbeat')
        # accent colour: low piano octave + bright pluck chord
        c = CH[ch]
        mix.tr('lowpno').add((I.felt_piano(m2f(c['sub'] + 12), 2.2, 0.9, r, bright=1.3)
                              + I.felt_piano(m2f(c['sub'] + 24), 2.2, 0.8, r, bright=1.3)) * 0.55, t0)
        for m in arp[ch][2:6]:
            mix.tr('pluck').add(I.pluck(m2f(m), 1.0, r, 0.6, bright=1.2) * 0.8, t0)
        # tight pulse
        for s in range(16):
            t = t0 + s * S16
            if s % 4 == 0 and s > 0:
                mix.tr('kick_p').add(I.taiko(0.7, r, 52.0, 125.0, 0.06, 0.55), t, early=E)
                mix.duck_times.append((t, 0.5))
            v = (1.5 if s % 4 == 2 else (0.9 if s % 4 == 0 else 0.6)) * (1.0 + 0.3 * build)
            mix.tr('hats').add(I.tick(v, R('hats'), 0.03 if s % 4 == 2 else 0.02, 8000.0, 0.3 if s % 2 else -0.3), t, early=E)
            if s in (4, 12):
                mix.tr('clack').add(I.clack(0.85, R('clack'), 1.0, 0.4 if s == 4 else -0.4), t, early=E / 2)
            if s in (7, 15):
                mix.tr('clack').add(I.clack(0.4, R('clack'), 1.08, -0.5 if s == 7 else 0.5), t, early=E / 2)
            # arpeggio (16ths)
            m = arp[ch][order[s]]
            av = (0.85 if s % 4 == 0 else 0.62) * float(dbg(r.uniform(-1, 1)))
            mix.tr('pluck').add(I.pluck(m2f(m), av, r, 0.4), t)
        pad_bar(mix, t0, ch, 0.7, bright=1.2)
        choir_bar(mix, t0, ch, 0.55, vowel='oh', notes=CH[ch]['pad'][1:4])
        bass_bar(mix, t0, ch, 0.62 + 0.25 * build, sub_db=-5.0 + 4.0 * build)
    # dotted-8th ping-pong on the arpeggio
    pk = mix.tr('pluck')
    seg = pk.buf[:, sec(48.0):sec(56.0)].astype(float)
    pk.add(pingpong(seg, 0.375, fb=0.4, taps=4, lpf=3200.0, wet=0.3)[:, :sec(8.0)], 48.0)
    # bright variant of the motif (same contour, in Bb): Bb F | G F C || G D | E D C#
    lead = [(0, 2, 70), (2, 2, 77), (4, 1.5, 79), (5.5, 0.5, 77), (6, 2, 72),
            (8, 2, 67), (10, 2, 74), (12, 1.5, 76), (13.5, 0.5, 74), (14, 2, 73)]
    for (bt, d, m) in lead:
        t = T0 + bt * BEAT
        mix.tr('lead').add(I.felt_piano(m2f(m), 2.5, 0.85, R('lead'), bright=1.4), t)
        mix.tr('lead').add(I.bell(m2f(m + 12), 2.5, 0.8, R('lead')), t)
        mix.tr('lead').add(I.pluck(m2f(m), 0.9, R('lead'), 0.8, bright=1.3) * 1.8, t)
    # bars 3-4: rebuild into 56.0
    pre_hit(mix, 'riser', I.riser(3.97, R('fx'), 250.0, 10000.0, 98.0, 587.3, (3.0, 30.0)), 56.0)
    pre_hit(mix, 'rev', I.reverse_swell(2.5, R('fx'), mix.hall), 56.0)
    ost_bar(mix, 52.0, 'Gm', 0.35, layers=('lo', 'mid'), vel_end=0.6)
    ost_bar(mix, 54.0, 'A', 0.6, layers=('lo', 'mid', 'hi'), vel_end=1.0)
    snare_roll(mix, 54.0, 55.0, 0.125, 0.2, 0.5)
    snare_roll(mix, 55.0, 55.94, 0.0625, 0.5, 0.85)
    for i in range(4):
        low_hit(mix, 55.0 + 0.25 * i, 0.6 + 0.12 * i, ens=False)
        mix.tr('toms').add(I.taiko(0.6 + 0.1 * i, R('toms'), 110.0, 230.0, 0.07, 0.8, -0.4 + 0.25 * i),
                           55.125 + 0.25 * i, early=E)
    play_line(mix, 'brass', 'brass', [(12, 4, 45), (12, 4, 57)], 48.0, 0, 0.55)      # A pedal swell


def climax(mix):
    T0 = 56.0
    for b, ch in enumerate(CLIM):
        t0 = T0 + b * BAR
        last = (b == 3)
        ch2 = 'A' if last else None
        ost_bar(mix, t0, ch, 1.05, layers=('lo', 'mid', 'hi'), bright=1.2, ch2=ch2, gain_db=-2.0)
        if not last:
            drums_bar(mix, t0, 'D' if b % 2 == 0 else 'D2', 1.0, clacks=2, crash=True,
                      label=f'climax bar {b + 1} downbeat', hat_vel=1.25)
        bass_bar(mix, t0, ch, 1.0, sixteenths=True, ch2=ch2)
        if not last:
            pad_bar(mix, t0, ch, 0.95, bright=1.25)
            choir_bar(mix, t0, ch, 1.0)
            stab(mix, t0, ch, 0.34, 0.95)
    mix.tr('impact').add(I.impact(R('hits'), 0.9, 1.8, drop=(85.0, 34.0, 0.35), rumble=0.5), 56.0, early=E)
    mix.hit(56.0, 'CLIMAX downbeat', 'sync')
    # theme fortissimo (first three bars as written)
    body = THEME[:7]
    for tp, v in ((-12, 1.0), (0, 0.95), (-24, 0.85)):
        play_line(mix, 'brass', 'brass', body, T0, tp, v, THEME_VEL)
    for tp, v in ((0, 0.95), (12, 1.0)):
        play_line(mix, 'hstr', 'strings', body, T0, tp, v, THEME_VEL)
        play_line(mix, 'choir', 'choir', body, T0, tp, 0.95 if tp == 0 else 0.8, THEME_VEL)
    # last bar: unison accents on every beat  C . C . A . A . -> D     melody D C E C#
    r = R('climax')
    last_line = [(74, 'C'), (72, 'C'), (76, 'A'), (73, 'A')]
    for k, (m, ch) in enumerate(last_line):
        t = 62.0 + k * BEAT
        downbeat(mix, t, 1.0, crash=True, boom=True, crash_dur=2.8 if k == 0 else 1.2,
                 crash_vel=1.0 if k == 0 else 0.7)
        mix.tr('snare').add(I.snare_ens(1.0, R('snare')), t, early=E)
        mix.hit(t, 'climax last-bar beat accent', 'accent')
        stab(mix, t, ch, 0.36, 1.0)
        for tp, v in ((-12, 1.0), (0, 0.95), (-24, 0.85)):
            mix.tr('brass').add(I.brass(m2f(m + tp), 0.44, v, R('brassbrass')), t, early=0.012)
        for tp in (0, 12):
            mix.tr('hstr').add(I.str_sus(m2f(m + tp), 0.44, 1.0, R('hstrstrings'), att=0.05, rel=0.15, bright=1.3), t,
                               early=0.02)
            mix.tr('choir').add(I.choir(m2f(m + tp), 0.42, 0.95, R('choirchoir'), 'ah', att=0.07, rel=0.2), t, early=0.03)
    rh = R('hats')
    for s in range(16):
        mix.tr('hats').add(I.tick(1.1 if s % 4 == 0 else 0.5, rh, 0.022, 7000.0, 0.3 if s % 2 else -0.3),
                           62.0 + s * S16, early=E)
    for i, s in enumerate([2, 3, 6, 7, 10, 11]):                   # snare pickups between the beats
        mix.tr('snare').add(I.snare_ens(0.4 + 0.07 * i, R('snare'), players=3), 62.0 + s * S16, early=E)
    for i, s in enumerate([13, 14, 15]):                           # tom/taiko run into 64
        mix.tr('toms').add(I.taiko(0.75 + 0.1 * i, R('toms'), 125.0 - 12 * i, 250.0, 0.075, 0.8, -0.4 + 0.4 * i),
                           62.0 + s * S16, early=E)
        low_hit(mix, 62.0 + s * S16, 0.6 + 0.12 * i)
        mix.tr('snare').add(I.snare_ens(0.6 + 0.12 * i, R('snare'), players=3), 62.0 + s * S16, early=E)
    pre_hit(mix, 'rev', I.reverse_swell(1.2, R('fx'), mix.hall) * 0.8, 64.0)

    # ---- 64.000 final groove hit, then the band stops dead
    t = 64.0
    mix.tr('impact').add(I.impact(R('hits'), 1.0, 1.4, drop=(80.0, 34.0, 0.3), rumble=0.5), t, early=E)
    low_hit(mix, t, 1.0, ens=True, click=1.9, duck=False)
    mix.tr('boom').add(I.sub_boom(0.9, tau=0.2), t, early=E)
    mix.tr('snare').add(I.snare_ens(1.0, R('snare')), t + 0.004, early=E)
    mix.tr('crash').add(I.crash(R('crash'), 1.6, choke=0.35), t, early=E)
    mix.duck_times.append((t, 1.0))
    for m in CH['D5']['stab']:
        mix.tr('stabs').add(I.brass(m2f(m), 0.30, 1.0, R('stabs'), att=0.016, rel=0.12), t, early=0.010)
    for m in (62, 69, 74, 81, 86):
        mix.tr('hstr').add(I.str_stac(m2f(m), 1.1, R('hstrstrings'), dur=0.22, nv=7, bright=1.3) * 2.7, t)
    for m in (62, 69, 74):
        mix.tr('choir').add(I.choir(m2f(m), 0.25, 1.0, R('choirchoir'), 'ah', att=0.05, rel=0.25), t, early=0.03)
    mix.hit(t, 'FINAL GROOVE HIT (band stops)', 'sync')


def hush_and_slam(mix):
    r = R('end')
    # ---- 64.4-66.9: almost nothing. very quiet drone, subtle rising swell from 65.5, cut at 66.9
    d = I.drone(2.5, r, fc0=110.0, fc1=200.0)
    mix.tr('p_drone').add(fade(d, 0.8, 0.02), 64.4)
    n = sec(1.4)
    tt = np.arange(n) / SR
    sw = np.zeros((2, n))
    for m in (74, 81, 86):
        sw += I.str_sus(m2f(m), 1.4, 0.8, r, att=1.3, rel=0.02, bright=1.0, trem=0.8)[:, :n]
    sw = sw * (tt / 1.4) ** 2
    a = I.air(1.4, r) * ((tt / 1.4) ** 2.5) * 2.0
    mix.tr('p_swell').add(sw + a, 65.5)
    mix.hit(65.5, 'tension swell starts', 'soft')
    mix.hit(66.9, 'swell cut', 'cut')

    # ---- 67.000 TITLE SLAM
    t = 67.0
    mix.tr('e_impact').add(I.impact(r, 1.2, 4.2, drop=(95.0, 29.0, 0.5)), t, early=E)
    mix.tr('e_braam').add(I.braam([26, 38, 45, 50, 57, 62], 3.8, r, drive=5.5, bright=1.1,
                                  weights=[1, 1, .85, .75, .5, .4]), t)
    mix.tr('e_drums').add(I.taiko_ens(1.0, r, 46.0, 0.17), t, early=E)
    mix.tr('e_drums').add(I.snare_ens(0.8, r) * 0.5, t + 0.004, early=E)
    mix.tr('e_boom').add(I.sub_boom(1.0, 75.0, 36.7, 0.12, 0.55), t, early=E)
    mix.tr('e_crash').add(I.crash(r, 4.0), t, early=E)
    mix.tr('e_lowpno').add(I.felt_piano(m2f(26), 6.0, 1.0, r, bright=1.3) + I.felt_piano(m2f(38), 6.0, 1.0, r, bright=1.3), t)
    mix.hit(t, 'TITLE SLAM (impact + braam + crash)', 'sync')
    # sustained, resolved open-D chord (D A D A D A D), minor colour comes from the motif's F.
    # It rings out exponentially so the motif echo has room.
    def ring(x, hold, tau):
        tt = np.arange(x.shape[-1]) / SR
        return x * np.exp(-np.maximum(tt - hold, 0.0) / tau)
    for m, v in ((38, 0.8), (45, 0.75), (50, 0.85), (57, 0.75), (62, 0.8), (69, 0.6), (74, 0.55)):
        mix.tr('e_pad').add(ring(I.str_sus(m2f(m), 5.0, v, r, att=0.12, rel=3.2, bright=1.0), 1.3, 2.4), t, early=0.02)
    for m, v in ((50, 0.9), (57, 0.8), (62, 0.9), (69, 0.7)):
        mix.tr('e_choir').add(ring(I.choir(m2f(m), 4.6, v, r, 'ah', att=0.08, rel=3.2), 1.2, 2.0), t, early=0.03)
    for m in (38, 45, 50):
        mix.tr('e_brass').add(ring(I.brass(m2f(m), 2.6, 0.7, r, att=0.03, rel=2.5), 0.8, 1.4), t, early=0.012)
    mix.tr('e_sub').add(ring(I.sub_note(m2f(26), 4.0, r, att=0.03, rel=3.5), 1.0, 2.2), t)
    # the motif once more, quietly, on the felt piano + bell (original tempo)
    for (b, dlen, m), v in zip(CALL, [0.6, 0.62, 0.7, 0.52, 0.66]):
        tt = 69.0 + b * BEAT
        mix.tr('e_piano').add(I.felt_piano(m2f(m), 6.0, v, r), tt)
        mix.tr('e_bell').add(I.bell(m2f(m + 12), 4.5, v, r), tt + 0.01)
        mix.hit(tt, 'motif echo (felt piano)', 'note')
    mix.tr('e_piano').add(I.felt_piano(m2f(50), 6.0, 0.5, r), 72.0)       # low D under the last note
    pb = mix.tr('e_piano').buf[:, sec(68.9):sec(75.9)].astype(float)
    mix.tr('e_piano').add(pingpong(pb, 0.375, fb=0.4, taps=4, lpf=2600.0, wet=0.2)[:, :sec(7.0)], 68.9)


def compose(mix):
    declare(mix)
    mix.sync_times = list(SYNC)
    steps = [cold_open_and_build, break_and_logo, act1, act2, platforms, climax, hush_and_slam]
    for f in steps:
        t0 = time.time()
        f(mix)
        print(f'composed {f.__name__:22s} {time.time() - t0:5.1f} s', flush=True)
    for t in SYNC:                      # deterministic attack click under every hard sync hit
        mix.tr('e_sclick' if t >= 67.0 else 'sclick').add(I.sync_click(), t, early=E)


SECTIONS = [
    (0.0, 8.0, 'COLD OPEN'), (8.0, 11.75, 'BUILD'), (11.75, 12.0, 'SILENCE (breath)'),
    (12.0, 14.0, 'BREAK HIT'), (14.0, 16.0, 'LOGO HIT'), (16.0, 32.0, 'ACT 1'),
    (32.0, 48.0, 'ACT 2'), (48.0, 56.0, 'PLATFORMS'), (56.0, 64.0, 'CLIMAX'),
    (64.0, 67.0, 'FINAL GROOVE HIT -> SILENCE'), (67.0, 76.0, 'TITLE SLAM / OUTRO'),
]
SYNC = [12.0, 14.0, 16.0, 32.0, 48.0, 56.0, 64.0, 67.0]


def write_wav(name, x, subtype='FLOAT'):
    path = os.path.join(OUT, name)
    sf.write(path, np.ascontiguousarray(x.T), SR, subtype=subtype)
    if subtype == 'FLOAT':              # libsndfile stamps the PEAK chunk with the wall clock:
        with open(path, 'r+b') as f:    # zero it so re-renders are byte-identical
            head = f.read(4096)
            i = head.find(b'PEAK')
            if i >= 0:
                f.seek(i + 12)
                f.write(b'\x00\x00\x00\x00')


def main():
    t_all = time.time()
    n = sec(DUR)
    mix = Mix(DUR, build_gates(n))
    compose(mix)
    print('rendering tracks / reverbs ...', flush=True)
    stems = mix.render()
    print('mastering ...', flush=True)
    out, pre, stems, info = master(stems)
    assert out.shape == (2, n) and np.isfinite(out).all()
    out[np.abs(out) < 1e-9] = 0.0
    write_wav('music_master_f32.wav', out, 'FLOAT')
    write_wav('music_master.wav', out, 'PCM_24')
    for s in STEMS:
        write_wav(f'stem_{s}.wav', stems[s], 'FLOAT')
    info['stems_sum_minus_premaster_peak_db'] = float(todb(np.abs(sum(stems.values()) - pre).max()))
    print(f'master: {lufs_integrated(out):.2f} LUFS, true peak {true_peak_db(out):.2f} dBTP', flush=True)

    import sl_sfx
    sfx_info = sl_sfx.build(os.path.join(OUT, 'sfx'), mix.hall)

    timing = dict(
        title='Snook Legend - trailer score', sample_rate=SR, duration_s=DUR, samples=n,
        bpm=BPM, time_signature='4/4', key='D minor', beat_s=BEAT, bar_s=BAR,
        motif=dict(call=['D4', 'A4', 'Bb4', 'A4', 'F4'], answer=['F4', 'C5', 'D5', 'C5', 'G4'],
                   rhythm_beats=[2, 2, 1.5, 0.5, 2]),
        progressions=dict(act1=ACT1, act2=ACT2, platforms=PLAT, climax=CLIM + ['(A on beats 3-4 of the last bar)'],
                          outro=['D5 (open fifth)']),
        sections=[dict(start=a, end=b, name=nm) for a, b, nm in SECTIONS],
        sync_points=SYNC,
        hits=[dict(time=t, sample=int(round(t * SR)), label=l, kind=k) for t, l, k in sorted(mix.hits)],
        sfx=sfx_info, master=info, tracks=mix.report,
    )
    with open(os.path.join(OUT, 'timing.json'), 'w') as f:
        json.dump(timing, f, indent=1)
    print(f'done in {time.time() - t_all:.1f} s', flush=True)


if __name__ == '__main__':
    main()
