#!/usr/bin/env python3
"""The trailer's sound: the score, the game's own sounds under the shots
they belong to, and the effects under the titles, mixed and mastered.

    python3 tools/trailer/mix.py <cut.edl.json> <out.wav>

The cut's list (written by comp/render.js) says which shot is on the stage
when, and where the titles land. The score and the effects are in
$TRAILER_AUDIO (default: $TRAILER_WORK/audio; tools/trailer/score/
make_score.py writes them), the shots' sounds beside their videos in
$TRAILER_WORK/film.
"""

import json
import os
import pathlib
import subprocess
import sys

import numpy as np
import soundfile as sf
from scipy import signal

WORK = pathlib.Path(os.environ.get("TRAILER_WORK", "/tmp/snook-trailer"))
AUDIO = pathlib.Path(os.environ.get("TRAILER_AUDIO", WORK / "audio"))
RATE = 48000
SECONDS = 76.0

# How loud each effect sits under the score (the kit's files peak at -3 dB).
LEVEL = {"whoosh_short": 0.30, "whoosh_mid": 0.34, "whoosh_long": 0.34, "text_slam": 0.42,
         "text_tick": 0.30, "shimmer": 0.26, "impact_soft": 0.5, "impact_mid": 0.5,
         "impact_big": 0.6, "sub_drop": 0.5, "braam": 0.5, "glitch_stutter": 0.3}
# These are placed by their loudest moment, not their start.
BY_PEAK = ("whoosh_", "riser_", "reverse_swell")
GAME = 0.55   # the game's sounds
MUSIC = 0.94


def load(path):
    x, r = sf.read(str(path), dtype="float32", always_2d=True)
    if x.shape[1] == 1:
        x = np.repeat(x, 2, axis=1)
    if r != RATE:
        x = signal.resample_poly(x, RATE, r, axis=0).astype(np.float32)
    return x


def place(mix, x, t, gain=1.0):
    i = int(round(t * RATE))
    if i < 0:
        x, i = x[-i:], 0
    n = min(len(x), len(mix) - i)
    if n > 0:
        mix[i:i + n] += x[:n] * gain


def room(seconds=1.3, seed=7):
    """A room for the game's sounds: decaying noise, darker as it dies."""
    rng = np.random.default_rng(seed)
    n = int(seconds * RATE)
    t = np.arange(n) / RATE
    ir = rng.standard_normal((n, 2)).astype(np.float32) * np.exp(-t * 6.9 / seconds)[:, None]
    sos = signal.butter(2, [180, 5200], "bandpass", fs=RATE, output="sos")
    ir = signal.sosfilt(sos, ir, axis=0)
    ir[: int(0.012 * RATE)] = 0.0
    return (ir / np.sqrt((ir ** 2).sum(axis=0)).max()).astype(np.float32)


def rolling(t0, t1, seed=3):
    """A ball rolling slowly over the cloth, slower and slower: a low hiss."""
    rng = np.random.default_rng(seed)
    n = int((t1 - t0) * RATE)
    x = rng.standard_normal(n)
    sos = signal.butter(2, [70, 420], "bandpass", fs=RATE, output="sos")
    x = signal.sosfilt(sos, x)
    t = np.arange(n) / RATE
    k = t / (t1 - t0)
    env = (1 - k) ** 0.6 * np.minimum(1, t / 0.25) * np.minimum(1, (t1 - t0 - t) / 0.08)
    env *= 1 + 0.25 * np.sin(2 * np.pi * (9 - 6 * k) * t)
    x = x / np.abs(x).max() * env
    return np.stack([x, x], axis=1).astype(np.float32)


def limit(x, ceiling=0.84, ahead=0.004, release=0.12):
    """A look-ahead limiter: the gain comes down before a peak and back
    slowly after it. (The ceiling leaves room for what AAC adds to a
    peak: the encoded sound stays under -1 dB.)"""
    peak = np.abs(x).max(axis=1)
    n = int(ahead * RATE)
    from scipy.ndimage import maximum_filter1d, uniform_filter1d
    held = maximum_filter1d(peak, size=2 * n + 1, mode="constant")
    need = np.minimum(1.0, ceiling / np.maximum(held, 1e-9))
    # Slow back up: the smallest gain of the recent past, smoothed.
    rel = int(release * RATE)
    need = np.minimum(need, uniform_filter1d(
        -maximum_filter1d(-need, size=rel, origin=-(rel // 2), mode="nearest"), size=rel, mode="nearest"))
    need = uniform_filter1d(need, size=n, mode="nearest")
    y = x * need[:, None]
    return np.clip(y, -ceiling * 1.02, ceiling * 1.02)


def loudness(path):
    out = subprocess.run(["ffmpeg", "-hide_banner", "-nostats", "-i", str(path), "-af",
                          "ebur128=peak=true", "-f", "null", "-"], capture_output=True, text=True).stderr
    tail = out[out.rfind("Summary:"):]
    get = lambda key: float(tail.split(key)[1].split()[0])  # noqa: E731
    return get("I:"), get("Peak:")


def main():
    edl = json.loads(pathlib.Path(sys.argv[1]).read_text())
    out = pathlib.Path(sys.argv[2])
    n = int(SECONDS * RATE)
    music = load(AUDIO / "music_master_f32.wav")[:n] * MUSIC
    mix = np.zeros((n, 2), np.float32)
    mix[: len(music)] += music

    # The game's sounds, where their shots are on the stage.
    game = np.zeros((n, 2), np.float32)
    for c in edl["clips"]:
        wav = WORK / "film" / f"{c['name']}.wav"
        if not wav.exists() or not c.get("gain"):
            continue
        x = load(wav)
        a = int(c["from"] * RATE)
        b = a + int((c["t1"] - c["t0"]) * c.get("rate", 1) * RATE)
        seg = x[a:b].copy()
        if len(seg) < 64:
            continue
        fade = min(len(seg) // 2, int(0.05 * RATE))
        seg[-fade:] *= np.linspace(1, 0, fade)[:, None]
        seg[: int(0.003 * RATE)] *= np.linspace(0, 1, int(0.003 * RATE))[:, None]
        place(game, seg, c["t0"], GAME * c["gain"])
    # The last ball: the cloth under it.
    place(game, rolling(64.15, 66.7), 64.15, 0.05)
    wet = signal.fftconvolve(game, room(), mode="full", axes=0)[:n]
    mix += game + wet.astype(np.float32) * 0.30

    # The effects under the titles.
    timing = json.loads((AUDIO / "timing.json").read_text()) if (AUDIO / "timing.json").exists() else {}
    peaks = {}
    for k, v in (timing.get("sfx") or {}).items():
        if isinstance(v, dict):
            peaks[k.replace(".wav", "")] = v.get("peak_time_s")
    for e in edl["sfx"]:
        path = AUDIO / "sfx" / f"{e['name']}.wav"
        if not path.exists():
            continue
        x = load(path)
        t = e["t"]
        if e["name"].startswith(BY_PEAK):
            at = peaks.get(e["name"])
            if at is None:
                at = np.abs(x).max(axis=1).argmax() / RATE
            t -= at
        place(mix, x, t, LEVEL.get(e["name"], 0.3) * e.get("gain", 1.0))

    # Mastered: under the ceiling, at the loudness asked of online video.
    tmp = out.with_suffix(".pre.wav")
    y = limit(mix)
    sf.write(str(tmp), y, RATE, subtype="FLOAT")
    lufs, peak = loudness(tmp)
    y = limit(y * 10 ** ((-14.0 - lufs) / 20))
    fade = int(0.5 * RATE)
    y[-fade:] = 0.0
    sf.write(str(out), y, RATE, subtype="PCM_24")
    tmp.unlink()
    lufs, peak = loudness(out)
    print(f"{out}: {lufs:.1f} LUFS, true peak {peak:.1f} dBFS")


if __name__ == "__main__":
    main()
