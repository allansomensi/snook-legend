"""Plots for the report: log-frequency spectrogram and waveform + loudness."""
import os

import matplotlib
matplotlib.use('Agg')
import matplotlib.pyplot as plt
import numpy as np
from matplotlib.colors import LinearSegmentedColormap
from scipy import signal

from sl_dsp import SR, lufs_series, sec

SURFACE, INK, INK2, GRID = '#ffffff', '#191919', '#666666', '#e4e4e4'
BLUE, ORANGE = '#257de0', '#f47230'
SEQ = LinearSegmentedColormap.from_list('seq_blue', ['#ffffff', '#d7e6f8', '#8fb9ec', '#257de0', '#0f3f7d', '#061a36'])
MARKS = [(0.0, 'COLD OPEN'), (8.0, 'BUILD'), (12.0, 'BREAK'), (14.0, 'LOGO'), (16.0, 'ACT 1'), (32.0, 'ACT 2'),
         (48.0, 'PLATFORMS'), (56.0, 'CLIMAX'), (64.0, 'HUSH'), (67.0, 'TITLE SLAM')]


def _style(ax):
    ax.set_facecolor(SURFACE)
    for sp in ('top', 'right'):
        ax.spines[sp].set_visible(False)
    for sp in ('left', 'bottom'):
        ax.spines[sp].set_color(GRID)
    ax.tick_params(colors=INK2, labelsize=8, length=3)


def _sections(ax, labels=True, y=1.01):
    up = False
    for i, (t, nm) in enumerate(MARKS):
        ax.axvline(t, color=INK2, lw=0.6, alpha=0.55)
        if labels:                                  # stagger the label after a section shorter than 3 s
            up = i > 0 and t - MARKS[i - 1][0] < 3.0 and not up
            ax.text(t + 0.15, y + (0.045 if up else 0.0), nm, transform=ax.get_xaxis_transform(), fontsize=7,
                    color=INK, va='bottom', ha='left')


def spectrogram(x, path):
    m = 0.5 * (x[0] + x[1])
    f, t, z = signal.stft(m, SR, nperseg=4096, noverlap=4096 - 512, window='hann', padded=False, boundary=None)
    p = np.abs(z) ** 2 * 4.0                       # ~ dBFS for a full-scale sine
    edges = np.geomspace(20.0, 22000.0, 361)
    out = np.empty((360, p.shape[1]), np.float32)
    for i in range(360):
        lo, hi = edges[i], edges[i + 1]
        j0, j1 = np.searchsorted(f, lo), np.searchsorted(f, hi)
        if j1 > j0:
            out[i] = p[j0:j1].max(axis=0)
        else:                                      # below the bin spacing: interpolate
            fc = np.sqrt(lo * hi)
            j = min(max(np.searchsorted(f, fc), 1), len(f) - 1)
            w = (fc - f[j - 1]) / (f[j] - f[j - 1])
            out[i] = p[j - 1] * (1 - w) + p[j] * w
    k = 2
    out = out[:, :out.shape[1] // k * k].reshape(360, -1, k).max(axis=2)
    db = 10 * np.log10(out + 1e-14)
    fig, ax = plt.subplots(figsize=(15, 6.2), dpi=120, facecolor=SURFACE)
    _style(ax)
    im = ax.pcolormesh(np.linspace(t[0], t[-1], db.shape[1]), np.sqrt(edges[:-1] * edges[1:]), db, cmap=SEQ,
                       vmin=-96, vmax=-18, shading='auto', rasterized=True)
    ax.set_yscale('log')
    ax.set_ylim(20, 22000)
    ax.set_yticks([30, 60, 120, 250, 500, 1000, 2000, 4000, 8000, 14000, 18000])
    ax.set_yticklabels(['30', '60', '120', '250', '500', '1k', '2k', '4k', '8k', '14k', '18k'])
    ax.set_xlim(0, 76)
    ax.set_xticks(np.arange(0, 77, 4))
    ax.set_xlabel('time (s)', color=INK2, fontsize=9)
    ax.set_ylabel('frequency (Hz, log)', color=INK2, fontsize=9)
    _sections(ax)
    ax.set_title('Snook Legend trailer score - master, log-frequency spectrogram (L+R)/2', color=INK, fontsize=11,
                 loc='left', pad=24)
    cb = fig.colorbar(im, ax=ax, pad=0.01, fraction=0.03)
    cb.set_label('level (dBFS per bin)', color=INK2, fontsize=8)
    cb.ax.tick_params(colors=INK2, labelsize=7)
    cb.outline.set_edgecolor(GRID)
    fig.tight_layout()
    fig.savefig(path, facecolor=SURFACE)
    plt.close(fig)


def waveform_loudness(x, path):
    n = x.shape[-1]
    hop = sec(0.01)
    e = np.abs(x).max(axis=0)[:n // hop * hop].reshape(-1, hop)
    tt = (np.arange(e.shape[0]) + 0.5) * hop / SR
    mx = x[0][:n // hop * hop].reshape(-1, hop).max(axis=1)
    mn = x[0][:n // hop * hop].reshape(-1, hop).min(axis=1)
    ts, st = lufs_series(x, 3.0, 0.1)
    tm, mo = lufs_series(x, 0.4, 0.05)
    fig, (a1, a2) = plt.subplots(2, 1, figsize=(15, 7.2), dpi=120, sharex=True, facecolor=SURFACE,
                                 gridspec_kw=dict(height_ratios=[1, 1.15], hspace=0.12))
    for a in (a1, a2):
        _style(a)
        a.grid(True, axis='y', color=GRID, lw=0.6)
        a.set_axisbelow(True)
    a1.fill_between(tt, mn, mx, color=BLUE, lw=0)
    a1.set_ylim(-1.02, 1.02)
    a1.set_ylabel('amplitude (L)', color=INK2, fontsize=9)
    _sections(a1)
    a1.set_title('Snook Legend trailer score - waveform and loudness (master)', color=INK, fontsize=11, loc='left', pad=24)
    a2.plot(tm, np.maximum(mo, -60), color=ORANGE, lw=1.0, label='momentary (400 ms)')
    a2.plot(ts, np.maximum(st, -60), color=BLUE, lw=2.0, label='short-term (3 s)')
    a2.axhline(-14, color=INK2, lw=0.8, ls=(0, (4, 3)))
    a2.text(0.3, -13.6, 'integrated target -14 LUFS', color=INK2, fontsize=7.5, ha='left', va='bottom')
    a2.set_ylim(-50, -5)
    a2.set_ylabel('loudness (LUFS)', color=INK2, fontsize=9)
    a2.set_xlabel('time (s)', color=INK2, fontsize=9)
    a2.set_xlim(0, 76)
    a2.set_xticks(np.arange(0, 77, 4))
    _sections(a2, labels=False)
    leg = a2.legend(loc='lower center', fontsize=8, frameon=False, ncol=2)
    for txt in leg.get_texts():
        txt.set_color(INK)
    fig.savefig(path, facecolor=SURFACE, bbox_inches='tight')
    plt.close(fig)


if __name__ == '__main__':
    import soundfile as sf
    here = os.path.dirname(os.path.abspath(__file__))
    x, _ = sf.read(os.path.join(here, 'music_master.wav'), dtype='float64', always_2d=True)
    spectrogram(x.T, os.path.join(here, 'spectrogram.png'))
    waveform_loudness(x.T, os.path.join(here, 'waveform_loudness.png'))
