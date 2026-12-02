#!/usr/bin/env python3
"""The trailer's shots of the table: what is played and how it is filmed.

    python3 tools/trailer/shots.py preview break_impact draw   # small and quick
    python3 tools/trailer/shots.py sheet break_impact          # + a contact sheet
    python3 tools/trailer/shots.py film --jobs 2 [names...]    # the real thing
    python3 tools/trailer/shots.py list

The work goes to $TRAILER_WORK (default: /tmp/snook-trailer): takes/ (the
shots played dry), preview/, film/. A shot filmed already is kept (delete
its file to film it again).
"""

import concurrent.futures
import math
import os
import pathlib
import shutil
import subprocess
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import lib  # noqa: E402
from lib import (BALL_R, HALF_L, HALF_W, dist, ease_in, ease_out, keys, lerp, orbit,  # noqa: E402,F401
                 smooth, smoother, spline)

WORK = pathlib.Path(os.environ.get("TRAILER_WORK", "/tmp/snook-trailer"))
FPS = lib.FPS

# ------------------------------------------------------------------- looks

POOL = {}
DARK = {"focused_scene": "true"}
ARENA = {"hall": "hall_arena", "table": "table_tournament", "cloth": "cloth_arena",
         "balls": "balls_tv", "cue": "cue_carbon"}
LOFT = {"hall": "hall_loft", "table": "table_industrial", "cloth": "cloth_charcoal",
        "cue": "cue_obsidian"}
CLUB = {"hall": "hall_club", "table": "table_club", "cloth": "cloth_burgundy",
        "balls": "balls_vintage", "cue": "cue_rosewood"}
BEACH = {"hall": "hall_beach", "table": "table_beach", "cloth": "cloth_teal",
         "balls": "balls_ocean", "cue": "cue_maple"}
LODGE = {"hall": "hall_lodge", "table": "table_heritage", "cloth": "cloth_forest",
         "cue": "cue_walnut"}
ARCADE = {"hall": "hall_arcade", "table": "table_neon", "cloth": "cloth_purple",
          "balls": "balls_neon", "cue": "cue_galaxy"}
DECO = {"hall": "hall_deco", "table": "table_deco", "cloth": "cloth_emerald",
        "balls": "balls_gold", "cue": "cue_midas"}
PENTHOUSE = {"hall": "hall_penthouse", "table": "table_carbon", "cloth": "cloth_navy",
             "balls": "balls_chrome", "cue": "cue_chrome"}

# ------------------------------------------------------------------- takes

FR, FL = (HALF_L, -HALF_W), (HALF_L, HALF_W)

TAKES = {
    # The break that makes three balls (found with the lab).
    "break": dict(layout="rack", strokes=[(-10.091, 6.2, 0, 0, 0, None, -0.62, 0.2)], seconds=12),
    # The table racked, nobody at it.
    "rack": dict(layout="rack", strokes=[], seconds=2),
    # A long draw: the 3 goes down, the cue ball comes back a table's length.
    "draw": dict(layout={0: (0.27007, -0.08136), 3: (0.75, -0.35), 8: (0.2, 0.3),
                         11: (-0.5, -0.2), 14: (0.9, 0.35)},
                 strokes=[(-29.39, 3.5, 0, -0.8, 0)], seconds=11),
    # A jump over the 12 to make the 5.
    "jump": dict(layout={0: (-0.3, 0.15), 12: (-0.03149, 0.22940), 5: (0.80280, 0.47609),
                         8: (-0.75, -0.2), 2: (0.55, -0.42)},
                 strokes=[(16.27, 4.1, 0, -0.3, 40)], seconds=9),
    # A massé round the 13 to make the 2.
    "masse": dict(layout={0: (0.3, -0.25), 13: (0.575, -0.339), 2: (1.085, -0.505),
                          8: (-0.4, 0.3), 6: (0.0, 0.1)},
                  strokes=[(18.0, 3.2, 1.0, -0.5, 55)], seconds=9),
    # The 4 off a cushion into the corner.
    "bank": dict(layout={0: (-0.55, -0.25), 4: (0.30, 0.12), 8: (0.8, -0.3), 10: (-0.3, 0.4),
                         15: (0.75, 0.3)},
                 strokes=[(21.12, 3.2, 0, -0.4, 0)], seconds=10),
    # A long pot down the table.
    "long": dict(layout={0: (-0.85, 0.30), 1: (0.35, -0.10), 8: (0.6, 0.3), 9: (-0.2, -0.35),
                         14: (0.1, 0.4), 6: (0.95, 0.1)},
                 strokes=[(-17.964, 2.6, 0, 0.3, 0)], seconds=10),
    # The 8 rolled slowly into the corner: the game.
    "final": dict(layout={0: (0.15, 0.10), 8: (0.72, -0.30), 11: (-0.6, 0.25), 14: (0.3, 0.42),
                          9: (-0.9, -0.3)},
                  strokes=[(-35.5, 0.8, 0, 0, 0, "fr")], seconds=12),
}

_takes = {}


def take(name):
    if name not in _takes:
        t = TAKES[name]
        log = WORK / "takes" / f"{name}.log"
        if log.exists() and log.stat().st_size > 100:
            _takes[name] = lib.Take(log)
        else:
            _takes[name] = lib.dry(name, WORK / "takes", t["seconds"], t["layout"], t["strokes"])
    return _takes[name]


# ------------------------------------------------------------------- shots
# name: dict(take, look, seconds, sub, make(take) -> (camera, speed, start))
SHOTS = {}


def shot(name, take_, seconds, look=POOL, sub=12, **more):
    def add(fn):
        SHOTS[name] = dict(take=take_, seconds=seconds, look=look, sub=sub, make=fn, **more)
        return fn
    return add


def ball_w(t, i, g, z=None):
    """Ball `i` at game time `g`, table coordinates (its centre)."""
    p = t.ball(i, g)
    return (p[0], p[1], p[2] if z is None else z)


def const(v):
    return lambda *_: v


def plan(name):
    """A shot's rows, where the game is when it starts, and its take."""
    s = SHOTS[name]
    t = take(s["take"])
    camera, speed, start = s["make"](t)
    rows_, times = lib.rows(s["seconds"], camera, speed, start=start)
    return s, rows_, times, start


def meta(name):
    """When things happen in a shot's video (s): the stroke, the first
    contact, each ball down."""
    import json
    s, rows_, times, start = plan(name)
    t = take(s["take"])

    def at(g):
        if g is None or g < times[0] or g > times[-1]:
            return None
        k = max(i for i, x in enumerate(times) if x <= g)
        return round(k / FPS, 3)
    out = {"seconds": s["seconds"], "strike": at((t.strikes() or [None])[0]),
           "hit": at((t.times("Ball") or [None])[0]),
           "down": {str(i): at(t.down(i)) for i in range(16) if at(t.down(i)) is not None}}
    (WORK / "film").mkdir(parents=True, exist_ok=True)
    (WORK / "film" / f"{name}.json").write_text(json.dumps(out))
    return out


def run(name, mode):
    s, rows_, times, start = plan(name)
    if s.get("quick"):
        # (Only its first two thirds of a second are ever shown.)
        rows_ = rows_[:round(0.68 * FPS)]
    if mode == "film":
        meta(name)
    tk = TAKES[s["take"]]
    look = dict(s["look"])
    if s.get("quick"):
        # (On the screen for half a second: the High preset, which starts
        # much sooner than Ultra.)
        look["quality"] = "high"
    opts = {k: s[k] for k in ("cue", "guides", "shutter") if k in s}
    if mode == "preview":
        out_dir, size, sub = WORK / "preview", (640, 360), 2
        look.update({"quality": "high"})
        rows_ = rows_[::2]
        rows_ = [(r[0] * 2, *r[1:]) for r in rows_]
        env = {"LP_NUM_THREADS": "2"}
        fps = FPS // 2
    elif mode == "sound":
        # Only what is heard (a shot whose sound was lost): small and plain.
        out_dir, size, sub = WORK / "sound", (320, 180), 1
        look.update({"quality": "low"})
        env = {"LP_NUM_THREADS": "1"}
        fps = FPS
    else:
        out_dir, size, sub = WORK / "film", (1920, 1080), s["sub"]
        env = {"LP_NUM_THREADS": os.environ.get("TRAILER_THREADS", "1")}
        fps = FPS
    out = out_dir / f"{name}.mp4"
    if mode == "film":
        # Filmed already, or being filmed by another run of this script.
        if out.exists():
            return out
        out_dir.mkdir(parents=True, exist_ok=True)
        try:
            os.close(os.open(out_dir / f"{name}.lock", os.O_CREAT | os.O_EXCL))
        except FileExistsError:
            return None
    saved = lib.FPS
    lib.FPS = fps
    try:
        # (Under another name until it is whole.)
        part = lib.film(name + (".part" if mode == "film" else ""), out_dir, rows_, tk["layout"],
                        tk["strokes"], ini=look,
                        skip=round(start * 60), sub=sub, size=size, env=env, **opts)
        if mode == "film":
            if part.with_suffix(".wav").exists():
                part.with_suffix(".wav").replace(out.with_suffix(".wav"))
            part.replace(out)
    finally:
        lib.FPS = saved
        if mode == "film":
            (out_dir / f"{name}.lock").unlink(missing_ok=True)
    if mode == "sound":
        shutil.copy2(out.with_suffix(".wav"), WORK / "film" / f"{name}.wav")
    return out


def sheet(name, mode="preview", n=8):
    src = (WORK / mode / f"{name}.mp4")
    out = WORK / mode / f"{name}.jpg"
    frames = int(subprocess.run(
        ["ffprobe", "-v", "error", "-count_frames", "-select_streams", "v:0", "-show_entries",
         "stream=nb_read_frames", "-of", "csv=p=0", str(src)],
        capture_output=True, text=True).stdout.strip() or 1)
    step = max(1, frames // n)
    cols = 4
    subprocess.run(
        ["ffmpeg", "-y", "-loglevel", "error", "-i", str(src), "-vf",
         f"select='not(mod(n\\,{step}))',scale=480:-1,tile={cols}x{math.ceil(n / cols)}",
         "-frames:v", "1", "-q:v", "3", str(out)], check=True)
    return out


# ---- helpers ---------------------------------------------------------------

BREAK_YAW = math.radians(-10.091)
FWD = (math.cos(BREAK_YAW), math.sin(BREAK_YAW))
SIDE = (-FWD[1], FWD[0])


def off(p, along=0.0, across=0.0, z=None, fwd=FWD):
    """`p` moved `along` a direction and `across` it (to its left)."""
    side = (-fwd[1], fwd[0])
    return (p[0] + fwd[0] * along + side[0] * across, p[1] + fwd[1] * along + side[1] * across,
            p[2] if z is None else z)


def heading(t, i, g, d=0.05):
    """The direction ball `i` is moving in at game time `g` (unit, table)."""
    a, b = t.ball(i, g), t.ball(i, g + d)
    dx, dy = b[0] - a[0], b[1] - a[1]
    n = math.hypot(dx, dy)
    return (dx / n, dy / n) if n > 1e-6 else (1.0, 0.0)


def focus_on(eye, p):
    return dist(lib.W(*eye), lib.W(*p))


# ---- the cold open -------------------------------------------------------

@shot("open_glide", "rack", 3.0, look=POOL, sub=14)
def _(t):
    # Along the cloth towards the rack, the focus coming to it.
    rack = (0.60, 0.0, BALL_R)

    def cam(v, g):
        k = smooth(v / 3.0)
        eye = lerp((-0.80, 0.12, 0.040), (0.02, 0.04, 0.046), k)
        focus = lerp(0.22, focus_on(eye, rack), smoother((v - 0.3) / 2.2))
        return dict(eye=eye, target=(0.75, 0.0, 0.115), fov=22, focus=focus, aperture=0.008)
    return cam, const(1.0), 0.0


@shot("open_hall", "rack", 3.0, look=POOL, sub=6)
def _(t):
    # The hall, the table under its lamp.
    def cam(v, g):
        k = smooth(v / 3.0)
        eye = lerp((-2.75, -1.75, 1.05), (-2.45, -2.0, 0.92), k)
        return dict(eye=eye, target=(0.0, 0.0, 0.10), fov=40, aperture=0.004)
    return cam, const(1.0), 0.0


@shot("open_top", "rack", 2.5, look=DARK, sub=6)
def _(t):
    # Straight down, turning slowly, coming in.
    def cam(v, g):
        k = v / 2.5
        h = lerp(3.5, 3.15, smooth(k))
        return dict(eye=(0.0, 0.0, h), target=(0.0, 0.001, 0.0), fov=30, roll=lerp(-7, 3, k))
    return cam, const(1.0), 0.0


@shot("open_cue", "break", 2.5, look=POOL, sub=16)
def _(t):
    # The tip behind the cue ball, lined up; seen from ahead of it.
    s = t.strikes()[0]
    cue = t.ball(0, s - 0.5)

    def cam(v, g):
        k = smooth(v / 2.5)
        eye = lerp(off(cue, 0.20, 0.13, 0.045), off(cue, 0.17, 0.07, 0.050), k)
        tip = off(cue, -0.07, 0.0, 0.032)
        focus = lerp(focus_on(eye, cue) - 0.03, focus_on(eye, tip), smoother((v - 0.5) / 1.5))
        return dict(eye=eye, target=off(cue, -0.04, 0.0, 0.034), fov=24, focus=focus,
                    aperture=0.0035)
    # (While the cue lies on its line, before it is drawn back.)
    return cam, const(0.18), s - 1.93


# ---- the build and the break ---------------------------------------------

@shot("build_draw", "break", 1.6, look=POOL, sub=10)
def _(t):
    # The cue drawn back, close.
    s = t.strikes()[0]
    cue = t.ball(0, s - 0.5)

    def cam(v, g):
        k = smooth(v / 1.6)
        eye = lerp(off(cue, 0.06, -0.30, 0.060), off(cue, -0.02, -0.33, 0.070), k)
        return dict(eye=eye, target=off(cue, -0.13, 0.0, 0.035), fov=30,
                    focus=focus_on(eye, cue), aperture=0.004)
    return cam, const(0.7), s - 1.47


@shot("build_over", "break", 1.25, look=POOL, sub=10)
def _(t):
    # Over the shooter's shoulder, down the cue to the rack.
    s = t.strikes()[0]
    cue = t.ball(0, s - 0.5)

    def cam(v, g):
        k = smooth(v / 1.25)
        eye = lerp(off(cue, -0.92, 0.13, 0.20), off(cue, -0.80, 0.11, 0.17), k)
        return dict(eye=eye, target=off(cue, 0.9, 0.02, 0.0), fov=30, focus=focus_on(eye, cue),
                    aperture=0.006)
    return cam, const(0.5), s - 0.68


@shot("build_strike", "break", 1.1, look=POOL, sub=12)
def _(t):
    # The stroke: the ball leaves in slow motion.
    s = t.strikes()[0]
    cue = t.ball(0, s - 0.5)

    def cam(v, g):
        k = smooth(v / 1.1)
        eye = lerp(off(cue, 0.26, -0.30, 0.045), off(cue, 0.30, -0.28, 0.050), k)
        return dict(eye=eye, target=off(cue, 0.10, 0.0, 0.030), fov=30, focus=focus_on(eye, cue),
                    aperture=0.004)

    def speed(v, g):
        return keys([(s - 0.06, 0.5), (s - 0.006, 0.045), (s + 0.040, 0.045), (s + 0.08, 0.6)])(g)
    return cam, speed, s - 0.10


@shot("break_impact", "break", 1.5, look=POOL, sub=16)
def _(t):
    # The cue ball into the rack, almost stopped in time, then let go.
    hit = t.times("Ball")[0]

    def cam(v, g):
        k = smooth(v / 1.5)
        eye = lerp((0.40, -0.17, 0.040), (0.33, -0.24, 0.075), k)
        return dict(eye=eye, target=(0.66, 0.0, 0.036), fov=32, aperture=0.005)

    def speed(v, g):
        return keys([(hit - 0.010, 0.03), (hit + 0.012, 0.03), (hit + 0.14, 0.5)])(g)
    return cam, speed, hit - 0.011


@shot("break_top", "break", 1.6, look=DARK, sub=6)
def _(t):
    # From above: the rack bursting open.
    hit = t.times("Ball")[0]

    def cam(v, g):
        k = v / 1.6
        return dict(eye=(0.45, 0.0, lerp(1.9, 3.1, ease_out(k, 2))), target=(0.45, 0.001, 0.0),
                    fov=30, roll=lerp(5, -3, k))

    def speed(v, g):
        return keys([(hit, 0.10), (hit + 0.45, 1.0)])(g)
    return cam, speed, hit - 0.004


@shot("break_wide", "break", 2.0, look=POOL, sub=8)
def _(t):
    # The whole table in the hall, the balls running.
    hit = t.times("Ball")[0]

    def cam(v, g):
        k = smooth(v / 2.0)
        eye = orbit((0.25, 0.0), 1.95, lerp(0.58, 0.50, k), lerp(-127, -117, k))
        return dict(eye=eye, target=(0.35, 0.0, 0.0), fov=38, aperture=0.004)
    return cam, const(0.75), hit + 0.02


# ---- the shots of act one -------------------------------------------------

@shot("long_pot", "long", 2.0, look=POOL, sub=10)
def _(t):
    # From beyond the corner pocket: the 1 coming all the way in.
    hit = t.times("Ball")[0]
    down = t.down(1)

    def cam(v, g):
        k = smooth(v / 2.0)
        eye = lerp((HALF_L + 0.34, -HALF_W - 0.10, 0.17), (HALF_L + 0.26, -HALF_W - 0.20, 0.20), k)
        b = ball_w(t, 1, min(g, down - 0.01))
        return dict(eye=eye, target=lerp(b, (HALF_L - 0.1, -HALF_W + 0.1, 0.0), 0.35), fov=26,
                    focus=focus_on(eye, b), aperture=0.007)

    def speed(v, g):
        return keys([(hit - 0.4, 1.0), (down - 0.22, 1.0), (down - 0.06, 0.30), (down + 0.2, 0.5)])(g)
    return cam, speed, hit - 0.50


@shot("draw", "draw", 2.4, look=LOFT, sub=10)
def _(t):
    # The cue ball stops dead on the 3 and screws back the way it came.
    hit = t.times("Ball")[0]
    at = t.ball(0, hit)
    d = heading(t, 0, hit - 0.1, 0.05)

    def cam(v, g):
        k = smooth(v / 2.4)
        eye = lerp(off(at, 0.10, 0.50, 0.085, d), off(at, -0.08, 0.46, 0.11, d), k)
        look = lerp(off(at, -0.02, 0.0, 0.02, d), off(at, -0.20, 0.0, 0.02, d), k)
        return dict(eye=eye, target=look, fov=36, focus=focus_on(eye, ball_w(t, 0, g)),
                    aperture=0.005)

    def speed(v, g):
        return keys([(hit - 0.10, 1.0), (hit - 0.012, 0.10), (hit + 0.03, 0.10), (hit + 0.22, 0.8)])(g)
    return cam, speed, hit - 0.22


@shot("masse", "masse", 2.0, look=CLUB, sub=8)
def _(t):
    # From straight above: the curve round the 13.
    s = t.strikes()[0]

    def cam(v, g):
        k = v / 2.0
        return dict(eye=(0.70, -0.36, lerp(1.20, 1.32, smooth(k))), target=(0.70, -0.359, 0.0),
                    fov=34, roll=lerp(-4, 3, k))
    return cam, const(0.46), s - 0.06


@shot("masse_cue", "masse", 1.0, look=CLUB, sub=10)
def _(t):
    # The cue raised over the ball.
    s = t.strikes()[0]
    cue = t.ball(0, 0.0)

    def cam(v, g):
        k = smooth(v / 1.0)
        eye = lerp((cue[0] + 0.34, cue[1] + 0.30, 0.14), (cue[0] + 0.28, cue[1] + 0.34, 0.17), k)
        return dict(eye=eye, target=(cue[0] - 0.03, cue[1] - 0.02, 0.12), fov=34,
                    focus=focus_on(eye, cue), aperture=0.005)
    return cam, const(0.9), s - 1.95


@shot("jump", "jump", 2.0, look=ARCADE, sub=12)
def _(t):
    # Side on, low: the cue ball over the 12.
    s = t.strikes()[0]

    def cam(v, g):
        k = smooth(v / 2.0)
        eye = lerp((0.00, -0.52, 0.040), (0.22, -0.48, 0.055), k)
        look = lerp((-0.02, 0.21, 0.08), (0.24, 0.30, 0.08), k)
        return dict(eye=eye, target=look, fov=36, aperture=0.004)

    def speed(v, g):
        return keys([(s - 0.12, 1.0), (s - 0.01, 0.10), (s + 0.16, 0.10), (s + 0.36, 0.5)])(g)
    return cam, speed, s - 0.22


@shot("bank", "bank", 2.0, look=PENTHOUSE, sub=8)
def _(t):
    # The 4 to the cushion and back across into the corner.
    s = t.strikes()[0]
    down = t.down(4)

    def cam(v, g):
        k = smooth(v / 2.0)
        eye = lerp((-0.30, -0.95, 0.50), (0.05, -1.02, 0.40), k)
        look = lerp((0.3, 0.1, 0.0), ball_w(t, 4, min(g, down - 0.02), 0.0), smooth((g - s) / 0.5))
        return dict(eye=eye, target=look, fov=34, aperture=0.004)

    def speed(v, g):
        return keys([(s, 1.0), (down - 0.3, 1.15), (down - 0.08, 0.45)])(g)
    return cam, speed, s - 0.15


# ---- the end ---------------------------------------------------------------

@shot("final_roll", "final", 2.0, look=POOL, sub=12)
def _(t):
    # Beside the 8 as it rolls for the corner.
    hit = t.times("Ball")[0]
    down = t.down(8)
    d = heading(t, 8, hit + 0.1, 0.3)

    def cam(v, g):
        b = ball_w(t, 8, min(g, down - 0.01))
        k = smooth(v / 2.0)
        eye = off(b, lerp(0.16, 0.26, k), lerp(0.24, 0.16, k), lerp(0.036, 0.046, k), d)
        return dict(eye=eye, target=(b[0], b[1], 0.030), fov=26, focus=focus_on(eye, b),
                    aperture=0.006)

    def speed(v, g):
        return keys([(hit - 0.03, 0.2), (hit + 0.06, 0.55), (hit + 0.9, 0.6)])(g)
    return cam, speed, hit - 0.012


@shot("final_drop", "final", 3.2, look=POOL, sub=12)
def _(t):
    # From beyond the pocket: the 8 comes on, slower and slower, and falls.
    down = t.down(8)

    def cam(v, g):
        b = ball_w(t, 8, min(g, down - 0.01))
        k = smooth(v / 3.2)
        eye = lerp((HALF_L + 0.20, -HALF_W - 0.02, 0.105), (HALF_L + 0.13, -HALF_W - 0.13, 0.125), k)
        return dict(eye=eye, target=lerp(b, (HALF_L - 0.03, -HALF_W + 0.03, 0.0), 0.5), fov=28,
                    focus=focus_on(eye, b), aperture=0.006)

    def speed(v, g):
        return keys([(down - 0.8, 0.5), (down - 0.25, 0.25), (down + 0.08, 0.25), (down + 0.3, 1.0)])(g)
    return cam, speed, down - 0.62


# ---- the halls, one after another on the beat -------------------------------

HALLS = [
    POOL, BEACH, CLUB, LOFT, LODGE, ARCADE, DECO, PENTHOUSE,
    {"hall": "hall_arena", "table": "table_tournament", "cloth": "cloth_arena"},
    {"hall": "hall_club", "table": "table_royal", "cloth": "cloth_midnight", "balls": "balls_royal"},
    {"hall": "hall_penthouse", "table": "table_marble", "cloth": "cloth_ice", "balls": "balls_pearl"},
    {"hall": "hall_lodge", "table": "table_rustic", "cloth": "cloth_wine"},
    {"hall": "hall_loft", "table": "table_copper", "cloth": "cloth_orange", "balls": "balls_sunset"},
    {"hall": "hall_arcade", "table": "table_volcano", "cloth": "cloth_black", "balls": "balls_glow"},
    {"hall": "hall_beach", "table": "table_ice", "cloth": "cloth_cobalt", "balls": "balls_crystal"},
    {"hall": "hall_deco", "table": "table_modern", "cloth": "cloth_rose", "balls": "balls_candy"},
]


def _hall(i):
    def make(t):
        def cam(v, g):
            # One move round the table, picked up in each hall where the
            # last one left it.
            k = (i * 0.25 + v) / 4.25
            eye = orbit((0.0, 0.0), lerp(2.45, 2.15, k), lerp(1.02, 0.82, k), lerp(-152, -62, k))
            return dict(eye=eye, target=(0.05, 0.0, 0.08), fov=40, aperture=0.004)
        return cam, const(1.0), 0.0
    return make


for _i, _look in enumerate(HALLS):
    SHOTS[f"hall_{_i:02d}"] = dict(take="rack", seconds=0.34, look=_look, sub=6, make=_hall(_i), quick=True)


@shot("arena", "break", 2.0, look=ARENA, sub=8)
def _(t):
    # The arena: down from the lights to the table as the rack opens.
    hit = t.times("Ball")[0]

    def cam(v, g):
        k = smooth(v / 2.0)
        eye = lerp((-2.5, -1.5, 2.05), (-2.15, -1.75, 1.05), k)
        return dict(eye=eye, target=(0.1, 0.0, 0.05), fov=38, aperture=0.004)
    return cam, const(0.7), hit - 0.25


# ---- more angles, for the fast cuts ------------------------------------------

@shot("c_break_side", "break", 0.9, look=ARCADE, sub=8, quick=True)
def _(t):
    hit = t.times("Ball")[0]

    def cam(v, g):
        k = smooth(v / 0.9)
        eye = lerp((0.95, -0.52, 0.10), (1.02, -0.46, 0.12), k)
        return dict(eye=eye, target=(0.62, 0.0, 0.02), fov=40, aperture=0.004)
    return cam, const(0.28), hit - 0.03


@shot("c_jump_front", "jump", 0.9, look=LODGE, sub=8, quick=True)
def _(t):
    s = t.strikes()[0]

    def cam(v, g):
        k = smooth(v / 0.9)
        eye = lerp((0.58, 0.22, 0.045), (0.62, 0.26, 0.055), k)
        return dict(eye=eye, target=ball_w(t, 0, g), fov=30, focus=focus_on(eye, ball_w(t, 0, g)),
                    aperture=0.005)
    return cam, const(0.30), s + 0.02


@shot("c_pot_loft", "draw", 0.9, look=BEACH, sub=8, quick=True)
def _(t):
    down = t.down(3)

    def cam(v, g):
        k = smooth(v / 0.9)
        eye = lerp((HALF_L + 0.24, -HALF_W - 0.06, 0.14), (HALF_L + 0.18, -HALF_W - 0.14, 0.16), k)
        b = ball_w(t, 3, min(g, down - 0.005))
        return dict(eye=eye, target=lerp(b, (HALF_L - 0.05, -HALF_W + 0.05, 0.0), 0.4), fov=28,
                    focus=focus_on(eye, b), aperture=0.006)
    return cam, const(0.45), down - 0.26


@shot("c_masse_low", "masse", 0.9, look=DECO, sub=8, quick=True)
def _(t):
    s = t.strikes()[0]

    def cam(v, g):
        k = smooth(v / 0.9)
        eye = lerp((1.02, -0.30, 0.05), (0.98, -0.26, 0.06), k)
        b = ball_w(t, 0, g)
        return dict(eye=eye, target=lerp(b, (0.6, -0.36, 0.03), 0.5), fov=32,
                    focus=focus_on(eye, b), aperture=0.005)
    return cam, const(0.6), s + 0.12


@shot("c_bank_rail", "bank", 0.9, look=CLUB, sub=8, quick=True)
def _(t):
    rail = [g for g, k, _ in t.events if k == "Cushion"][0]
    at = t.ball(4, rail)

    def cam(v, g):
        k = smooth(v / 0.9)
        eye = lerp((at[0] - 0.34, at[1] - 0.12, 0.05), (at[0] - 0.30, at[1] - 0.18, 0.06), k)
        return dict(eye=eye, target=(at[0] + 0.02, at[1], 0.03), fov=32, aperture=0.005)
    return cam, const(0.40), rail - 0.09


@shot("c_long_chase", "long", 0.9, look=ARENA, sub=8, quick=True)
def _(t):
    s = t.strikes()[0]
    d = heading(t, 0, s + 0.05, 0.05)

    def cam(v, g):
        b = ball_w(t, 0, g)
        eye = off(b, -0.34, 0.05, 0.085, d)
        return dict(eye=eye, target=off(b, 0.5, 0.0, 0.0, d), fov=40, focus=focus_on(eye, b),
                    aperture=0.004)
    return cam, const(0.55), s + 0.01


@shot("c_strike", "bank", 0.9, look=PENTHOUSE, sub=10, quick=True)
def _(t):
    s = t.strikes()[0]
    cue = t.ball(0, s - 0.2)
    d = heading(t, 0, s + 0.02, 0.03)

    def cam(v, g):
        k = smooth(v / 0.9)
        eye = lerp(off(cue, 0.22, -0.26, 0.05, d), off(cue, 0.26, -0.24, 0.055, d), k)
        return dict(eye=eye, target=off(cue, 0.08, 0.0, 0.03, d), fov=30, focus=focus_on(eye, cue),
                    aperture=0.004)

    def speed(v, g):
        return keys([(s - 0.05, 0.6), (s - 0.005, 0.06), (s + 0.05, 0.06), (s + 0.12, 0.6)])(g)
    return cam, speed, s - 0.10


@shot("c_final_top", "final", 0.9, look=LOFT, sub=6, quick=True)
def _(t):
    down = t.down(8)

    def cam(v, g):
        k = v / 0.9
        return dict(eye=(0.92, -0.42, lerp(1.0, 0.86, k)), target=(0.92, -0.419, 0.0), fov=32,
                    roll=lerp(-20, -14, k))
    return cam, const(0.8), down - 0.75


def main():
    args = sys.argv[1:]
    if not args or args[0] == "list":
        for n, s in SHOTS.items():
            print(f"{n:16} {s['take']:8} {s['seconds']:.2f}s sub {s['sub']}")
        return
    mode, names = args[0], [a for a in args[1:] if not a.startswith("--")]
    jobs = 2
    if "--jobs" in args:
        jobs = int(args[args.index("--jobs") + 1])
        names = [n for n in names if n != str(jobs)]
    names = names or list(SHOTS)
    for n in names:
        if n not in SHOTS:
            sys.exit(f"unknown shot {n}")
    # (The takes first, one at a time: each is played dry once.)
    for n in names:
        take(SHOTS[n]["take"])
    kind = "preview" if mode in ("preview", "sheet") else "sound" if mode == "sound" else "film"
    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        for n, out in zip(names, pool.map(lambda n: run(n, kind), names)):
            if out is None:
                continue
            if mode == "sheet" or kind == "film":
                try:
                    out = sheet(n, kind)
                except subprocess.CalledProcessError as e:
                    print(f"{n}: no sheet ({e})", flush=True)
            print(out, flush=True)


if __name__ == "__main__":
    main()
