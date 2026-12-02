#!/usr/bin/env python3
"""Objective checks for the Snook Legend trailer score.

    python3 verify.py            # prints the numbers, writes verify.json and the plots
"""
import json
import os
import re
import subprocess
import sys

import numpy as np
import soundfile as sf
from scipy import signal

from sl_dsp import SR, bp, hp, kweight, lp, lufs_integrated, lufs_range, lufs_series, sec, todb, true_peak_db

HERE = os.path.dirname(os.path.abspath(__file__))
# Where it is all written: beside the trailer's other work.
OUT = os.environ.get('TRAILER_AUDIO') or os.path.join(os.environ.get('TRAILER_WORK', '/tmp/snook-trailer'), 'audio')
os.makedirs(OUT, exist_ok=True)
SYNC = [12.0, 14.0, 16.0, 32.0, 48.0, 56.0, 64.0, 67.0]
SECTIONS = [
    (0.0, 8.0, 'COLD OPEN'), (8.0, 11.75, 'BUILD'), (11.76, 11.99, 'SILENCE (breath)'),
    (12.0, 14.0, 'BREAK HIT'), (14.0, 16.0, 'LOGO HIT'), (16.0, 32.0, 'ACT 1'),
    (32.0, 48.0, 'ACT 2'), (48.0, 56.0, 'PLATFORMS'), (56.0, 64.0, 'CLIMAX'),
    (64.0, 64.6, 'FINAL GROOVE HIT'), (64.6, 66.9, 'HUSH'), (67.0, 71.0, 'TITLE SLAM'),
    (71.0, 75.5, 'OUTRO FADE'),
]
BANDS = [(30, 60, 'sub 30-60'), (60, 120, 'bass 60-120'), (120, 250, 'low-mid 120-250'),
         (250, 500, '250-500'), (500, 1000, '500-1k'), (1000, 2000, '1k-2k'), (2000, 4000, '2k-4k'),
         (4000, 8000, '4k-8k'), (8000, 14000, 'air 8k-14k'), (14000, 18000, '14k-18k'),
         (18000, 24000, '>18k')]


def load(name):
    x, sr = sf.read(os.path.join(OUT, name), dtype='float64', always_2d=True)
    assert sr == SR, (name, sr)
    return x.T


def rms_dbfs(x):
    return float(10 * np.log10(max(np.mean(x ** 2), 1e-20)))


def ffmpeg_ebur128(path):
    p = subprocess.run(['ffmpeg', '-hide_banner', '-nostats', '-i', path, '-af', 'ebur128=peak=true',
                        '-f', 'null', '-'], capture_output=True, text=True)
    s = p.stderr[p.stderr.rfind('Summary:'):]
    g = lambda pat: float(re.search(pat, s).group(1))
    return dict(I=g(r'I:\s+(-?[\d.]+) LUFS'), LRA=g(r'LRA:\s+(-?[\d.]+) LU'),
                true_peak=g(r'Peak:\s+(-?[\d.]+) dBFS'), raw=s.strip())


def sync_check(x, t0, win=0.06):
    """Three independent estimates of where the hit transient sits (ms relative to t0)."""
    a, b = sec(t0 - win), sec(t0 + win)
    seg = x[:, a:b]
    e = np.abs(seg).max(axis=0)
    t_abs = (a + int(np.argmax(e))) / SR
    k = sec(0.001)
    es = np.convolve(e, np.ones(k) / k, 'same')
    t_env = (a + int(np.argmax(es))) / SR
    # onset: largest positive jump of the 2 ms energy envelope (log domain), i.e. the attack
    p = (seg ** 2).sum(axis=0)
    k2 = sec(0.002)
    c = np.concatenate([[0.0], np.cumsum(p)])
    post = (c[k2:] - c[:-k2]) / k2                       # energy in [i, i+2ms)
    pre_e = np.concatenate([np.full(k2, post[0]), post[:-k2]])   # energy in [i-2ms, i)
    flux = 10 * np.log10((post + 1e-9) / (pre_e + 1e-9))
    i_on = int(np.argmax(flux))
    t_on = (a + i_on) / SR
    # half-rise: first sample where the 1 ms envelope reaches 50 % of its window maximum
    i_half = int(np.argmax(es >= 0.5 * es.max()))
    t_half = (a + i_half) / SR
    # 5 ms RMS envelope (centred window), +-100 ms search
    a2, b2 = sec(t0 - 0.1), sec(t0 + 0.1)
    p2 = (x[:, a2:b2] ** 2).sum(axis=0)
    k5 = sec(0.005)
    r5 = np.convolve(p2, np.ones(k5) / k5, 'same')
    t_r5 = (a2 + int(np.argmax(r5))) / SR
    e2 = np.abs(x[:, a2:b2]).max(axis=0)
    t_abs100 = (a2 + int(np.argmax(e2))) / SR
    # margin: peak within +-1.5 ms of the grid vs. the largest peak elsewhere in +-100 ms
    ti = np.arange(a2, b2) / SR - t0
    near = np.abs(ti) <= 0.0015
    far = np.abs(ti) > 0.003
    margin = float(todb(e2[near].max()) - todb(e2[far].max()))
    far5 = np.abs(ti) > 0.006
    margin5 = float(10 * np.log10(r5[np.abs(ti) <= 0.003].max() / max(r5[far5].max(), 1e-20)))
    return dict(target=t0, abs_peak_ms=round((t_abs - t0) * 1000, 3), env_peak_ms=round((t_env - t0) * 1000, 3),
                abs_peak_100ms_ms=round((t_abs100 - t0) * 1000, 3), rms5_peak_ms=round((t_r5 - t0) * 1000, 3),
                margin_db=round(margin, 2), rms5_margin_db=round(margin5, 2),
                onset_ms=round((t_on - t0) * 1000, 3), half_rise_ms=round((t_half - t0) * 1000, 3),
                peak_dbfs=round(float(todb(e.max())), 2),
                pre_rms_db=round(rms_dbfs(x[:, sec(t0 - 0.05):sec(t0 - 0.005)]), 1),
                post_rms_db=round(rms_dbfs(x[:, sec(t0):sec(t0 + 0.05)]), 1))


def band_levels(x, t0, t1):
    seg = x[:, sec(t0):sec(t1)]
    f, p = signal.welch(seg, SR, nperseg=16384, axis=-1)
    p = p.sum(axis=0)
    df = f[1] - f[0]
    out = {}
    for lo, hi, nm in BANDS:
        m = (f >= lo) & (f < hi)
        out[nm] = float(10 * np.log10(max(p[m].sum() * df, 1e-20)))
    return out


def main():
    res = {}
    x = load('music_master.wav')
    xf = load('music_master_f32.wav')
    n = x.shape[-1]
    res['format'] = dict(samples=n, duration_s=n / SR, sample_rate=SR, channels=x.shape[0],
                         exact_76s=bool(n == 76 * SR))
    info24 = sf.info(os.path.join(OUT, 'music_master.wav'))
    res['format']['master_subtype'] = info24.subtype
    res['format']['f32_subtype'] = sf.info(os.path.join(OUT, 'music_master_f32.wav')).subtype

    # --- loudness / peaks (ffmpeg is the reference; own meter as cross-check)
    eb = ffmpeg_ebur128(os.path.join(OUT, 'music_master.wav'))
    res['ebur128_ffmpeg'] = {k: eb[k] for k in ('I', 'LRA', 'true_peak')}
    res['own_meter'] = dict(I=round(lufs_integrated(x), 2), true_peak_4x=round(true_peak_db(x), 2),
                            true_peak_8x=round(true_peak_db(x, 8), 2), sample_peak=round(float(todb(np.abs(x).max())), 2))

    # --- sync points
    res['sync'] = [sync_check(x, t) for t in SYNC]
    stems = {s: load(f'stem_{s}.wav') for s in ('drums', 'bass', 'tonal', 'fx')}
    ssum = sum(stems.values())                      # = the pre-limiter mix
    res['sync_premaster'] = [sync_check(ssum, t) for t in SYNC]

    # --- silences
    res['silence'] = dict(
        gap_11p78_11p98_rms_db=round(rms_dbfs(x[:, sec(11.78):sec(11.98)]), 1),
        gap_11p78_11p98_peak_db=round(float(todb(np.abs(x[:, sec(11.78):sec(11.98)]).max())), 1),
        hush_64p6_66p8_rms_db=round(rms_dbfs(x[:, sec(64.6):sec(66.8)]), 1),
        hush_worst_100ms_rms_db=round(max(rms_dbfs(x[:, sec(t):sec(t + 0.1)]) for t in np.arange(64.6, 66.75, 0.05)), 1),
        pre_slam_66p91_66p99_rms_db=round(rms_dbfs(x[:, sec(66.91):sec(66.99)]), 1),
        tail_last_0p5s_peak_db=round(float(todb(np.abs(x[:, sec(75.5):]).max())), 1),
        tail_last_0p5s_all_zero=bool(not np.any(x[:, sec(75.5):])),
        level_at_75p0_75p5_rms_db=round(rms_dbfs(x[:, sec(75.0):sec(75.5)]), 1),
        first_sample_abs=float(np.abs(x[:, 0]).max()),
    )

    # --- loudness per section
    ts, st = lufs_series(x, 3.0, 0.1)
    tm, mo = lufs_series(x, 0.4, 0.05)
    sec_rows = []
    for a, b, nm in SECTIONS:
        ms = (tm >= a + 0.4) & (tm <= b) if b - a > 0.45 else (tm > a + 0.2) & (tm <= b)
        ss = (ts >= min(a + 3.0, b)) & (ts <= b)
        row = dict(section=nm, start=a, end=b, loudness_lufs=round(lufs_range(x, a, b), 1),
                   momentary_max=round(float(mo[ms].max()), 1) if ms.any() else None,
                   shortterm_max=round(float(st[ss].max()), 1) if ss.any() else None,
                   shortterm_min=round(float(st[ss].min()), 1) if ss.any() else None,
                   rms_dbfs=round(rms_dbfs(x[:, sec(a):sec(b)]), 1),
                   peak_dbfs=round(float(todb(np.abs(x[:, sec(a):sec(b)]).max())), 1))
        sec_rows.append(row)
    res['sections'] = sec_rows
    res['shortterm_at'] = {f'{t:.0f}s': round(float(st[np.argmin(np.abs(ts - t))]), 1)
                           for t in (4, 8, 11.7, 15, 20, 24, 28, 32, 36, 40, 44, 48, 52, 56, 60, 64, 66.9, 70, 74)}

    # --- spectral balance of the loud sections
    res['spectrum'] = {nm: band_levels(x, a, b) for a, b, nm in
                       [(16.0, 32.0, 'ACT 1'), (32.0, 48.0, 'ACT 2'), (48.0, 56.0, 'PLATFORMS'),
                        (56.0, 64.0, 'CLIMAX'), (0.0, 8.0, 'COLD OPEN')]}

    # --- stereo
    def corr(a, b):
        d = np.sqrt((a ** 2).sum() * (b ** 2).sum())
        return float((a * b).sum() / d) if d > 0 else 1.0
    low = lp(x, 120.0, 4)
    mid, side = 0.5 * (x[0] + x[1]), 0.5 * (x[0] - x[1])
    res['stereo'] = dict(
        corr_overall=round(corr(x[0], x[1]), 3),
        corr_below_120hz=round(corr(low[0], low[1]), 4),
        side_to_mid_db=round(rms_dbfs(side) - rms_dbfs(mid), 1),
        side_to_mid_below_120hz_db=round(rms_dbfs(0.5 * (low[0] - low[1])) - rms_dbfs(0.5 * (low[0] + low[1])), 1),
        mono_fold_loss_db=round(lufs_integrated(np.stack([mid, mid])) - lufs_integrated(x), 2),
        corr_by_section={nm: round(corr(x[0, sec(a):sec(b)], x[1, sec(a):sec(b)]), 3)
                         for a, b, nm in SECTIONS if b - a > 0.3 and nm != 'SILENCE (breath)'},
        min_corr_1s=round(min(corr(x[0, sec(t):sec(t + 1)], x[1, sec(t):sec(t + 1)])
                              for t in np.arange(0.5, 74.0, 0.5)
                              if rms_dbfs(x[:, sec(t):sec(t + 1)]) > -50), 3),
    )

    # --- hygiene
    d = np.abs(np.diff(x, axis=-1))
    imax = int(d.max(axis=0).argmax())
    # "edge click" detector: jump much larger than the local high-passed level right before/after
    res['hygiene'] = dict(
        nan_or_inf=bool(not np.isfinite(xf).all()),
        dc_offset=[float(x[0].mean()), float(x[1].mean())],
        clipped_samples_ge_0dbfs=int((np.abs(xf) >= 1.0).sum()),
        max_sample_step=round(float(d.max()), 4), max_sample_step_time_s=round(imax / SR, 4),
        steps_over_0p5=int((d > 0.5).sum()),
        f32_vs_24bit_max_diff=float(np.abs(x - xf).max()),
    )

    # --- stems
    st_info = {s: dict(samples=v.shape[-1], peak_dbfs=round(float(todb(np.abs(v).max())), 2),
                       lufs=round(lufs_integrated(v), 2)) for s, v in stems.items()}
    st_info['sum_peak_dbfs'] = round(float(todb(np.abs(ssum).max())), 2)
    st_info['sum_lufs'] = round(lufs_integrated(ssum), 2)
    tj = os.path.join(OUT, 'timing.json')
    if os.path.exists(tj):
        mi = json.load(open(tj)).get('master', {})
        st_info['sum_minus_premaster_peak_db'] = round(mi.get('stems_sum_minus_premaster_peak_db', float('nan')), 1)
        res['master_chain'] = mi
    resid = ssum - xf
    st_info['sum_vs_master_residual_rms_db'] = round(rms_dbfs(resid), 1)
    st_info['master_rms_db'] = round(rms_dbfs(xf), 1)
    res['stems'] = st_info

    # --- SFX kit
    sfx = {}
    sdir = os.path.join(OUT, 'sfx')
    for fn in sorted(os.listdir(sdir)):
        if fn.endswith('.wav'):
            y, sr = sf.read(os.path.join(sdir, fn), dtype='float64', always_2d=True)
            y = y.T
            e = np.abs(y).max(axis=0)
            sfx[fn] = dict(sr=sr, ch=y.shape[0], dur_s=round(y.shape[-1] / sr, 4), peak_dbfs=round(float(todb(e.max())), 2),
                           peak_time_s=round(float(e.argmax() / sr), 4), first=float(e[0]), last=float(e[-1]),
                           dc=round(float(np.abs(y.mean(axis=1)).max()), 5))
    res['sfx'] = sfx

    with open(os.path.join(OUT, 'verify.json'), 'w') as f:
        json.dump(res, f, indent=1)

    # ---------------- console summary
    print('FORMAT', res['format'])
    print('EBU R128 (ffmpeg):', res['ebur128_ffmpeg'], '| own:', res['own_meter'])
    for key in ('sync', 'sync_premaster'):
        if key not in res:
            continue
        print(key.upper(), ' target  abs(+-60)  abs(+-100)  env1ms  rms5ms  onset  half_rise  margin_dB  peak dBFS  pre/post rms')
        for s in res[key]:
            print(f"  {s['target']:6.1f}  {s['abs_peak_ms']:+7.2f}  {s['abs_peak_100ms_ms']:+7.2f}  {s['env_peak_ms']:+7.2f}  {s['rms5_peak_ms']:+7.2f}  "
                  f"{s['onset_ms']:+7.2f}  {s['half_rise_ms']:+7.2f}   {s['margin_db']:+6.2f} ({s['rms5_margin_db']:+5.2f})  {s['peak_dbfs']:6.2f}   {s['pre_rms_db']:6.1f} / {s['post_rms_db']:6.1f}")
    print('SILENCE', json.dumps(res['silence']))
    print('SECTIONS')
    for r in sec_rows:
        print(f"  {r['section']:20s} {r['start']:5.2f}-{r['end']:5.2f}  L {r['loudness_lufs']:6.1f} LUFS  Mmax {r['momentary_max']}  "
              f"Smax {r['shortterm_max']}  Smin {r['shortterm_min']}  rms {r['rms_dbfs']:6.1f}  peak {r['peak_dbfs']:6.1f}")
    print('SHORT-TERM @', res['shortterm_at'])
    print('SPECTRUM (dB, relative to bass 60-120)')
    for nm, bl in res['spectrum'].items():
        ref = bl['bass 60-120']
        print(f'  {nm:10s} ' + '  '.join(f'{k.split()[0]}:{v - ref:+5.1f}' for k, v in bl.items()))
    print('STEREO', json.dumps(res['stereo']))
    print('HYGIENE', json.dumps(res['hygiene']))
    print('STEMS', json.dumps(res['stems']))
    bad = {k: v for k, v in sfx.items() if abs(v['peak_dbfs'] + 3.0) > 0.05 or v['first'] > 1e-3}
    print('SFX files:', len(sfx), 'all -3 dBFS & clean starts' if not bad else f'CHECK {bad}')
    if '--no-plots' not in sys.argv:
        import plots
        plots.spectrogram(x, os.path.join(OUT, 'spectrogram.png'))
        plots.waveform_loudness(x, os.path.join(OUT, 'waveform_loudness.png'))
    return res


if __name__ == '__main__':
    main()
