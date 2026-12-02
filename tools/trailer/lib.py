"""What the trailer's shots are made with: the game filmed by its own
recorder under a director's script (crates/client/src/director.rs), offscreen
(Xvfb, Mesa's software renderer), and the numbers a shot is planned from.

A shot is planned in three steps:

1. `dry(...)` plays it without drawing anything and returns its `Take`:
   where every ball is at each 1/60 s, and when things are heard (the
   stroke, every contact, every ball down).
2. A camera is written against that: a function of the video's time giving
   the eye, the target, the lens. `rows(...)` turns it, with the speed of
   the game at each moment (slow motion), into the script's rows.
3. `film(...)` draws it.

Table coordinates: x along the table (the rack at +x), y across, z up from
the cloth, metres. `W(x, y, z)` is that point in the world.
"""

import bisect
import math
import os
import pathlib
import shutil
import subprocess
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
FPS = 30
TABLE_HEIGHT = 0.762 - 0.046
BALL_R = 0.028575
HALF_L, HALF_W = 2.3368 / 2, 1.1684 / 2


def target_dir():
    return pathlib.Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "debug"


GAME = target_dir() / "snook-legend"


def W(x, y, z=0.0):
    """A point of the table (z above the cloth) in the world."""
    return (x, z + TABLE_HEIGHT, -y)


# ----------------------------------------------------------------- settings

BASE_INI = {
    "language": "en",
    "coached": "true",
    "graphics_checked": "true",
    "auto_update": "false",
    "last_version": "99.0.0",
    "quality": "ultra",
    # (The lens's many pictures per frame smooth the edges already.)
    "msaa": "1",
    "rules": "official",
    "focused_scene": "false",
    "vignette": "false",
    "tv_view": "true",
    "shot_camera": "true",
    "player_name": "Lucas",
    "avatar": "pic_crown",
    "server": "ws://127.0.0.1:9/ws",
}


def ini_text(extra=None):
    values = dict(BASE_INI)
    values.update(extra or {})
    return "".join(f"{k}={v}\n" for k, v in values.items())


def script_text(layout=None, strokes=(), rows=None, **opts):
    """The director's script. `layout`: "rack" or {ball: (x, y)}; strokes:
    (yaw°, speed, tip x, tip y, elevation°[, pocket[, cue x, cue y]])."""
    out = []
    for k, v in opts.items():
        if v is None:
            continue
        if isinstance(v, bool):
            v = int(v)
        out.append(f"{k} {v}")
    if layout == "rack":
        out.append("rack")
    elif layout:
        for ball, (x, y) in layout.items():
            out.append(f"ball {ball} {x:.5f} {y:.5f}")
    for s in strokes:
        s = list(s)
        words = [f"{v:.6f}" for v in s[:5]]
        if len(s) > 5:
            words.append(str(s[5] or "-"))
        if len(s) > 7:
            words += [f"{s[6]:.5f}", f"{s[7]:.5f}"]
        out.append("stroke " + " ".join(words))
    for r in rows or ():
        out.append("row " + " ".join(f"{v:.6f}" for v in r))
    return "\n".join(out) + "\n"


def run_game(out, script=None, ini=None, size=(1920, 1080), frames=None, skip=0,
             args=(), env=None, timeout=None, quiet=True):
    """Runs the game recording into `out` (.mp4, its sounds beside it)."""
    w, h = size
    home = tempfile.mkdtemp(prefix="trailer-")
    try:
        cfg = pathlib.Path(home) / "snook-legend"
        cfg.mkdir()
        (cfg / "settings.ini").write_text(ini_text(ini))
        e = dict(os.environ)
        e.update({
            "XDG_CONFIG_HOME": home,
            "XDG_DATA_HOME": home,
            "SNOOK_LEGEND_MANY": "1",
            "LIBGL_ALWAYS_SOFTWARE": "1",
            "SNOOK_LEGEND_RECORD": str(out),
            "SNOOK_LEGEND_RECORD_FROM": str(int(skip)),
            "SNOOK_LEGEND_QUIET_INBOX": "1",
            "SNOOK_LEGEND_QUIET_REWARDS": "1",
            "SNOOK_LEGEND_NO_INTRO": "1",
        })
        if frames:
            e["SNOOK_LEGEND_RECORD_FRAMES"] = str(int(frames))
        if script is not None:
            path = pathlib.Path(home) / "director.txt"
            path.write_text(script)
            e["SNOOK_LEGEND_DIRECTOR"] = str(path)
        e.update(env or {})
        for k in [k for k, v in e.items() if v is None]:
            del e[k]
        cmd = ["xvfb-run", "-a", "-s", f"-screen 0 {w}x{h}x24", str(GAME),
               "--window", f"{w}x{h}"] + list(args)
        r = subprocess.run(cmd, env=e, capture_output=quiet, timeout=timeout)
        return r
    finally:
        shutil.rmtree(home, ignore_errors=True)


# --------------------------------------------------------------------- takes

class Take:
    """A shot played dry: the balls at each frame and what was heard."""

    def __init__(self, path):
        self.t = []       # game time of each frame
        self.phase = []
        self.aim = []     # (yaw, power, charging)
        self.balls = []   # {id: (x, y, z, status)}
        self.events = []  # (game time, kind, speed)
        t0 = None
        for line in open(path):
            p = line.split()
            if not p:
                continue
            if p[0] == "F":
                g = float(p[3])
                if t0 is None:
                    t0 = g
                self.t.append(g - t0)
                self.phase.append(p[4])
                self.aim.append((float(p[5]), float(p[6]), p[7] == "1"))
                row = {}
                for b in p[8:]:
                    i, x, y, z, s = b.split(":")
                    row[int(i)] = (float(x), float(y), float(z), s)
                self.balls.append(row)
            elif p[0] == "E":
                g = float(p[2])
                self.events.append((g - (t0 or 0.0), p[3], float(p[4])))

    def strikes(self):
        return [t for t, k, _ in self.events if k == "Cue"]

    def times(self, kind):
        return [t for t, k, _ in self.events if k == kind]

    def ball(self, i, t):
        """Where ball `i` is at game time `t` (table coordinates), between
        the frames it was noted at."""
        k = bisect.bisect_right(self.t, t) - 1
        k = max(0, min(k, len(self.t) - 1))
        a = self.balls[k].get(i)
        if a is None:
            return None
        if k + 1 < len(self.t) and self.t[k + 1] > self.t[k]:
            b = self.balls[k + 1].get(i)
            if b is not None and a[3] == "p" and b[3] == "p":
                f = (t - self.t[k]) / (self.t[k + 1] - self.t[k])
                f = max(0.0, min(1.0, f))
                return tuple(a[j] + (b[j] - a[j]) * f for j in range(3))
        return a[:3]

    def down(self, i):
        """When ball `i` went down (None if it didn't)."""
        for k, row in enumerate(self.balls):
            if row.get(i, (0, 0, 0, "p"))[3] != "p":
                return self.t[k]
        return None


def dry(name, work, seconds, layout=None, strokes=(), ini=None, args=(), env=None, **opts):
    """Plays a shot without drawing it; its Take."""
    work = pathlib.Path(work)
    work.mkdir(parents=True, exist_ok=True)
    log = work / f"{name}.log"
    # (Noted every 1/60 s, whatever the video's rate.)
    script = script_text(layout, strokes, dry=True, log=log, fps=60, **opts)
    r = run_game(work / f"{name}-dry.mp4", script, ini, size=(640, 360),
                 frames=round(seconds * 60), args=args, env=env)
    if not log.exists() or log.stat().st_size < 100:
        raise RuntimeError(f"{name}: nothing logged\n{r.stderr.decode(errors='replace')[-800:]}")
    return Take(log)


# -------------------------------------------------------------------- cameras

def lerp(a, b, f):
    if isinstance(a, (tuple, list)):
        return tuple(x + (y - x) * f for x, y in zip(a, b))
    return a + (b - a) * f


def smooth(f):
    f = max(0.0, min(1.0, f))
    return f * f * (3 - 2 * f)


def smoother(f):
    f = max(0.0, min(1.0, f))
    return f * f * f * (f * (f * 6 - 15) + 10)


def ease_out(f, p=3):
    f = max(0.0, min(1.0, f))
    return 1 - (1 - f) ** p


def ease_in(f, p=3):
    f = max(0.0, min(1.0, f))
    return f ** p


def keys(points, ease=smooth):
    """A value moving through `points` [(t, value), ...], eased between
    each two (held before the first and after the last)."""
    ts = [p[0] for p in points]

    def at(t):
        k = bisect.bisect_right(ts, t) - 1
        if k < 0:
            return points[0][1]
        if k >= len(points) - 1:
            return points[-1][1]
        (t0, a), (t1, b) = points[k], points[k + 1]
        return lerp(a, b, ease((t - t0) / (t1 - t0)))

    return at


def spline(points):
    """A point moving smoothly through `points` [(t, (x, y, z)), ...]
    (Catmull-Rom: no stop at each one)."""
    ts = [p[0] for p in points]

    def at(t):
        n = len(points)
        k = bisect.bisect_right(ts, t) - 1
        if k < 0:
            return points[0][1]
        if k >= n - 1:
            return points[-1][1]
        p0 = points[max(k - 1, 0)][1]
        p1, p2 = points[k][1], points[k + 1][1]
        p3 = points[min(k + 2, n - 1)][1]
        f = (t - ts[k]) / (ts[k + 1] - ts[k])
        out = []
        for a, b, c, d in zip(p0, p1, p2, p3):
            out.append(0.5 * ((2 * b) + (-a + c) * f + (2 * a - 5 * b + 4 * c - d) * f * f
                              + (-a + 3 * b - 3 * c + d) * f ** 3))
        return tuple(out)

    return at


def dist(a, b):
    return math.sqrt(sum((x - y) ** 2 for x, y in zip(a, b)))


def orbit(center, radius, height, angle):
    """A point `radius` from `center` (table coordinates) at `angle`°
    round it, `height` above the cloth."""
    a = math.radians(angle)
    return (center[0] + radius * math.cos(a), center[1] + radius * math.sin(a), height)


def rows(seconds, camera, speed=None, start=0.0):
    """The script's rows for `seconds` of video. `camera(v, g)` gives, at
    video time v and game time g, a dict: eye, target (table coordinates),
    fov (°), and optionally focus (m; default: the target), aperture (m),
    roll (°). `speed(v, g)` is the game's speed there (1 by default).
    Returns (rows, the game time of each frame)."""
    out, times = [], []
    g = start
    for i in range(round(seconds * FPS)):
        v = i / FPS
        s = 1.0 if speed is None else speed(v, g)
        c = camera(v, g)
        eye, target = W(*c["eye"]), W(*c["target"])
        focus = c.get("focus") or dist(eye, target)
        out.append((s / FPS, *eye, *target, c.get("fov", 35.0), focus,
                    c.get("aperture", 0.0), c.get("roll", 0.0)))
        times.append(g)
        g += s / FPS
    return out, times


def film(name, work, rows_, layout=None, strokes=(), ini=None, skip=0, sub=8, shutter=0.5,
         size=(1920, 1080), args=(), env=None, clean=True, **opts):
    """Draws a shot into <work>/<name>.mp4."""
    work = pathlib.Path(work)
    work.mkdir(parents=True, exist_ok=True)
    out = work / f"{name}.mp4"
    script = script_text(layout, strokes, rows_, fps=FPS, sub=sub, shutter=shutter,
                         clean=clean, **opts)
    r = run_game(out, script, ini, size=size, skip=skip, args=args, env=env)
    if not out.exists():
        raise RuntimeError(f"{name}: nothing filmed\n{r.stderr.decode(errors='replace')[-800:]}")
    return out


# ------------------------------------------------------------------ the lab

LAB = ROOT / "target" / "release" / "examples" / "shot_lab"
POCKETS = {
    "head left corner": (-HALF_L, HALF_W), "head right corner": (-HALF_L, -HALF_W),
    "left side": (0.0, HALF_W), "right side": (0.0, -HALF_W),
    "foot left corner": (HALF_L, HALF_W), "foot right corner": (HALF_L, -HALF_W),
}


def lab(layout, shots, sample=0.0):
    """Tries `shots` [(yaw°, speed, tip x, tip y, elevation°), ...] on
    `layout` ("rack" or {ball: (x, y)}); what each did (crates/core/examples/
    shot_lab.rs): events [kind, time, ...], rest, path."""
    import json
    if layout == "rack":
        text = "rack"
    elif isinstance(layout, tuple):
        text = "rack," + ",".join(f"{b}:{x}:{y}" for b, (x, y) in layout[1].items())
    else:
        text = ",".join(f"{b}:{x}:{y}" for b, (x, y) in layout.items())
    args = [str(LAB), text]
    for s in shots:
        args += [repr(float(v)) for v in s[:5]]
    if sample:
        args.append(repr(float(sample)))
    out = subprocess.run(args, capture_output=True, text=True, check=True).stdout
    return [json.loads(line) for line in out.splitlines() if line.strip()]


def pots(result):
    return [(e[2], e[3], e[1]) for e in result["events"] if e[0] == "pot"]


def ghost_yaw(cue, ball, pocket):
    """The yaw (°) that sends `ball` towards `pocket` with a plain shot
    from `cue` (the ghost ball's line; throw and squirt aside)."""
    dx, dy = pocket[0] - ball[0], pocket[1] - ball[1]
    d = math.hypot(dx, dy)
    gx, gy = ball[0] - 2 * BALL_R * dx / d, ball[1] - 2 * BALL_R * dy / d
    return math.degrees(math.atan2(gy - cue[1], gx - cue[0]))
