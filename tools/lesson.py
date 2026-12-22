#!/usr/bin/env python3
"""A lesson for the social networks, in Portuguese, vertical (1080x1920,
about 80 s), with captions and music and no narration: what the cue ball
does when the tip strikes it low (the draw), high (the follow), just under
the centre (the stop) and to one side, and why: each idea drawn from the
side and slowed down, then the stroke played by the game itself, and where
to try it in the game (docs/UX.md, "A captioned lesson").

    cargo build -p snook-legend
    apt-get install fluidsynth fluid-soundfont-gm
    pip install mido soundfile numpy pillow
    python3 tools/lesson.py --out /tmp/lesson

writes /tmp/lesson/snook-legend-efeitos-bola-branca.mp4 and its cover
(-capa.jpg). It is made in steps, each one's pieces kept in <out>/work and
made again only when missing (delete a piece to redo it; --only runs some
of the steps):

- clips: the development build plays each stroke of CLIPS by itself
  (SNOOK_LEGEND_DEMO_POS, SNOOK_LEGEND_DEMO_SHOT) under one fixed camera
  and records it frame by frame (SNOOK_LEGEND_RECORD, with
  SNOOK_LEGEND_RECORD_SCENE: the table without the interface, and where
  each ball is in each frame), offscreen under Xvfb and Mesa's software
  renderer: about ten frames a second. One more clip is the stroke made in
  the game's own interface, by a scripted pointer (SNOOK_LEGEND_INPUT).
- edit: what is on the screen and what is heard, second by second
  (work/timeline.js, work/sound.json). The captions (CAPTIONS) set the
  pace: each card stays as long as it takes to read, and everything comes
  in on the grid of the music, half a beat: the cards, the cuts, the
  frames in which the balls meet.
- frames: tools/lesson/page.html draws each frame (the side view of each
  idea; the game's frames, the cue balls of the other takes of the same
  stroke laid over them, the trails, the diagram, the captions, the
  cards), photographed by Playwright's Chromium (tools/lesson/frames.js).
- sound: the music, written here for this edit (compose(): a bossa groove
  that follows the lesson's parts and marks what comes onto the screen)
  and played by FluidSynth with a General MIDI sound font (--soundfont);
  over it the game's own sounds and a whoosh on the cuts; -14 LUFS.
- cut: the frames and the sound in one H.264 file, and the cover.

The same camera in every take is what lets three endings of one stroke be
shown at once: outside the balls, the takes are the same picture.

A new stroke is tried without the picture first, with
`cargo run --release -p snook_legend_core --example shot_sim -- <balls>
<yaw> <tip x> <tip y> <speed>`. Release builds ignore the development
switches, so the game must be a debug build.
"""

import argparse
import json
import math
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

ROOT = pathlib.Path(__file__).resolve().parent.parent
HERE = ROOT / "tools" / "lesson"
NAME = "snook-legend-efeitos-bola-branca"
FPS = 60
W, H = 1080, 1920

# The camera of every take (SNOOK_LEGEND_CAM: the eye, then where it
# looks): high over the head rail, the table upright in the frame. FOVY is
# the 3D view's lens in a window this tall.
EYE, TARGET, FOVY = (-1.75, 3.05, 0.0), (-0.08, 0.74, 0.0), 48.0
# The height of the cloth and a ball's radius, in metres.
CLOTH, BALL = 0.762 - 0.046, 0.028575

# The strokes. A position is "ball:x,y;…" (0 is the cue ball; the table's
# centre is 0,0, x along it); a stroke is "yaw,tip x,tip y,speed": the
# direction in radians, the tip from -1 to 1 (right and up positive) and
# metres a second.
# One straight pot into the far corner, three ways.
LINE = "0:-0.35,-0.15;1:0.19,0.1115"
YAW = 0.4510443610921958
# Straight at the far cushion and back. (With the cue ball alone the game
# rings the pockets, as on the 8: a ball waits by a corner, and the page
# paints the cloth over it.)
ALONE = "0:-0.3,0.0;3:-1.12,0.55"
# name: (position, strokes one after the other, frames played first, frames recorded)
CLIPS = {
    "draw": (LINE, f"{YAW},0,-0.8,2.8", 170, 400),
    "follow": (LINE, f"{YAW},0,0.8,1.6", 170, 400),
    # (Struck at the very centre, the cue ball rolls on a little.)
    "stop": (LINE, f"{YAW},0,-0.18,3.0", 170, 330),
    "side_c": (ALONE, "0,0,0,1.4", 170, 480),
    "side_r": (ALONE, "0,0.6,0,1.7", 170, 480),
    "side_l": (ALONE, "0,-0.6,0,1.7", 170, 480),
    # The draw again, and the ball it leaves by the middle pocket.
    "run": (LINE + ";2:-0.166,-0.366", f"{YAW},0,-0.8,2.8|-0.95284858345607,0,-0.2,1.8", 170, 700),
}

# The same draw made by hand in the game's interface, recorded at
# 1920x1080 with the interface at 1.3 (1.93 px to one of its units). In its
# units: the Efeito button, the dot dragged down in "Contato na bola
# branca", the power pulled up, the stroke; and the frames of each.
UI_SIZE, UI_SCALE = 1.3, 1.93
UI_FROM, UI_FRAMES = 90, 460
EFEITO, DOT, DOT_TO = (129.5, 520), (134.7, 379.3), (134.7, 424)
POWER, POWER_TO, STROKE = (634, 520), (770, 520), (949, 520)
F_OPEN, F_DRAG, F_DRAG_END, F_POWER, F_POWER_END, F_STROKE = 125, 165, 206, 240, 275, 313

# The music's pace. What is seen comes in on its grid, half a beat: the
# captions, the cuts, the balls meeting.
BPM = 100
BEAT = 60 / BPM
GRID = BEAT / 2

# The captions: (name, cards). A card is one or two lines ("|" between
# them, *…* in gold) and stays as long as it takes to read (reading()).
# Whole sentences, as someone explaining it at the table would say them.
CAPTIONS = [
    ("h1", ["Três tacadas *iguais*:", "mesma força,|mesma direção."]),
    ("h2", ["Numa, a branca *para*.", "Na outra, *volta*.", "Na terceira,|*segue em frente*."]),
    ("h3", ["Não é sorte:", "é *o ponto* em que|o taco toca nela."]),
    ("d1", ["Bateu *embaixo*,", "ela vai para a frente,|mas *girando para trás*."]),
    (
        "d2",
        [
            "Na batida,|a *força* passa adiante,",
            "e o *giro* que sobrou|traz a branca *de volta*.",
        ],
    ),
    ("d3", ["Essa é a *puxada*."]),
    (
        "f1",
        [
            "Bateu *em cima*,|é o contrário:",
            "ela vai *girando|para a frente*",
            "e, depois da batida,|continua *atrás da bola*.",
        ],
    ),
    ("f3", ["Essa é a *seguida*."]),
    ("s1", ["E para ela *parar*|no lugar?", "Um pouco *abaixo|do centro*, com firmeza."]),
    ("s2", ["Ela chega *sem giro*,|entrega toda a força", "e fica ali, *parada*."]),
    ("s3", ["Essa é a *bola parada*."]),
    ("e1", ["Já o efeito *de lado*|aparece *na tabela*."]),
    ("e2", ["Taco na *direita*,", "a branca abre|para a *direita*."]),
    ("e3", ["Na *esquerda*,|para a *esquerda*."]),
    ("w1", ["Para que serve?", "Para deixar a branca|*onde você quer*."]),
    ("w2", ["Com a *puxada*,|ela voltou pronta", "para a *próxima bola*."]),
    (
        "c1",
        [
            "No *Snook Legend*|funciona igual:",
            "toque em *Efeito*,",
            "escolha *o ponto*",
            "e dê a *tacada*.",
        ],
    ),
    ("c2", ["Tem um *treino*|para cada efeito."]),
]

CORAL, GOLD, SKY, CREAM = "#ff6f61", "#f2c14e", "#5cc8ff", "#f3e7cf"
STEPS = ["clips", "edit", "frames", "sound", "cut"]


def target_dir():
    return pathlib.Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "debug"


# ───────────────────────── the game ─────────────────────────


def play(game, size, ui_size, args, env_extra):
    """Runs the game offscreen with a player's settings of its own; what it
    printed."""
    w, h = size
    home = tempfile.mkdtemp(prefix="lesson-")
    try:
        cfg = pathlib.Path(home) / "snook-legend"
        cfg.mkdir()
        lines = [
            "language=pt-BR",
            "coached=true",
            "graphics_checked=true",
            "auto_update=false",
            "last_version=99.0.0",
            "quality=high",
            "rules=brazilian",
            "focused_scene=false",
            "tv_view=false",
            "shot_camera=false",
            "player_name=Você",
            "avatar=pic_crown",
            "server=ws://127.0.0.1:9/ws",
            f"ui_size={ui_size}",
        ]
        (cfg / "settings.ini").write_text("\n".join(lines) + "\n")
        env = dict(os.environ)
        env.update(
            {
                "XDG_CONFIG_HOME": home,
                "SNOOK_LEGEND_MANY": "1",
                "SNOOK_LEGEND_SEED": "18",
                "SNOOK_LEGEND_NO_INTRO": "1",
                "LIBGL_ALWAYS_SOFTWARE": "1",
            }
        )
        env.update(env_extra)
        cmd = [
            "xvfb-run",
            "-a",
            "-s",
            f"-screen 0 {w}x{h}x24",
            str(game),
            "--window",
            f"{w}x{h}",
        ] + args
        r = subprocess.run(cmd, env=env, capture_output=True, text=True, errors="replace")
        return r.stdout + r.stderr
    finally:
        shutil.rmtree(home, ignore_errors=True)


def pointer():
    """The stroke in the interface, as SNOOK_LEGEND_INPUT plays it."""
    s = [f"100:move {EFEITO[0]} {EFEITO[1]}", f"{F_OPEN}:down", f"{F_OPEN + 3}:up"]
    s += [f"150:move {DOT[0]} {DOT[1]}", f"{F_DRAG}:down"]
    n = 18
    for i in range(1, n + 1):
        s.append(f"{F_DRAG + 2 * i}:move {DOT[0]} {DOT[1] + (DOT_TO[1] - DOT[1]) * i / n:.1f}")
    s += [f"{F_DRAG_END}:up", f"222:move {POWER[0]} {POWER[1]}", f"{F_POWER}:down"]
    n = 15
    for i in range(1, n + 1):
        s.append(
            f"{F_POWER + 2 * i}:move {POWER[0] + (POWER_TO[0] - POWER[0]) * i / n:.1f} {POWER[1]}"
        )
    s += [
        f"{F_POWER_END}:up",
        f"292:move {STROKE[0]} {STROKE[1]}",
        f"{F_STROKE - 1}:down",
        f"{F_STROKE + 2}:up",
    ]
    return ";".join(s)


def record(name, clips, game):
    """One clip: <name>.mp4, the game's sounds in <name>.wav, the balls of
    each frame in <name>.json and a JPEG a frame in <name>/."""
    dest = clips / f"{name}.mp4"
    if name == "ui":
        env = {"SNOOK_LEGEND_DEMO_POS": LINE, "SNOOK_LEGEND_INPUT": pointer()}
        size, ui_size, first, frames = (1920, 1080), UI_SIZE, UI_FROM, UI_FRAMES
    else:
        position, strokes, first, frames = CLIPS[name]
        env = {
            "SNOOK_LEGEND_DEMO_POS": position,
            "SNOOK_LEGEND_DEMO_SHOT": strokes,
            "SNOOK_LEGEND_CAM": ",".join(str(v) for v in EYE + TARGET),
            "SNOOK_LEGEND_VIEW": "3d",
            "SNOOK_LEGEND_RECORD_SCENE": "1",
            # (No lamp between this camera and the table.)
            "SNOOK_LEGEND_NO_LAMP": "1",
        }
        size, ui_size = (W, H), 1.5
    env.update(
        {
            "SNOOK_LEGEND_RECORD": str(dest),
            "SNOOK_LEGEND_RECORD_FROM": str(first),
            "SNOOK_LEGEND_RECORD_FRAMES": str(frames),
        }
    )
    said = play(game, size, ui_size, ["--hotseat"], env)
    if not dest.exists():
        sys.exit(f"{name}: nothing recorded")
    # "POS <frame> <a stroke in progress> <ball>:<x>,<y>,<z>;…"
    rows = []
    for line in said.splitlines():
        if line.startswith("POS "):
            _, frame, moving, balls = (line.split(" ", 3) + [""])[:4]
            at = {}
            for b in balls.split(";"):
                if ":" in b:
                    ball, p = b.split(":")
                    at[ball] = [float(v) for v in p.split(",")]
            rows.append({"f": int(frame), "m": int(moving), "b": at})
    (clips / f"{name}.json").write_text(json.dumps({"from": first, "rows": rows}))
    stills = clips / name
    shutil.rmtree(stills, ignore_errors=True)
    stills.mkdir()
    cmd = [
        "ffmpeg",
        "-y",
        "-loglevel",
        "error",
        "-i",
        str(dest),
        "-q:v",
        "2",
        str(stills / "%04d.jpg"),
    ]
    subprocess.run(cmd, check=True)


def drills_shot(dest, game):
    """The game's list of drills with "Puxada" picked, for the card near
    the end: the panel, cut out of the screen."""
    from PIL import Image

    with tempfile.TemporaryDirectory(prefix="lesson-") as tmp:
        png = pathlib.Path(tmp) / "drills.png"
        env = {"SNOOK_LEGEND_DT": "0.016667", "SNOOK_LEGEND_INPUT": "60:move 140 588;70:down;72:up"}
        play(
            game,
            (W, H),
            1.5,
            ["--screen", "drills", "--screenshot", str(png), "--frames", "150"],
            env,
        )
        if not png.exists():
            sys.exit("drills: no screenshot")
        Image.open(png).convert("RGB").crop((24, 502, 1056, 1414)).save(dest, quality=92)


def clips_step(work, game):
    clips = work / "clips"
    clips.mkdir(exist_ok=True)
    missing = [n for n in list(CLIPS) + ["ui"] if not (clips / f"{n}.json").exists()]
    if missing:
        print("clips:", ", ".join(missing), flush=True)
        with ThreadPoolExecutor(2) as pool:
            list(pool.map(lambda n: record(n, clips, game), missing))
    if not (work / "drills.jpg").exists():
        drills_shot(work / "drills.jpg", game)


# ───────────────────────── the edit ─────────────────────────


def camera():
    """A point of the scene (x, height, z) to the pixel it is drawn at,
    and its distance along the camera's axis."""
    import numpy as np

    eye, target, up = np.array(EYE), np.array(TARGET), np.array([0.0, 1.0, 0.0])
    f = target - eye
    f /= np.linalg.norm(f)
    s = np.cross(f, up)
    s /= np.linalg.norm(s)
    u = np.cross(s, f)
    t = math.tan(math.radians(FOVY) / 2)

    def project(p):
        d = np.array(p, float) - eye
        x, y, z = d @ s, d @ u, d @ f
        return (W / 2 + (x / z) / (t * W / H) * (W / 2), H / 2 - (y / z) / t * (H / 2), z)

    return project


def reading(card):
    """How long a card of the captions stays, in half beats: a reader's
    pace (17 letters a second, and a moment to find it), two beats at
    least."""
    letters = len(card.replace("*", ""))
    return max(4, round((letters / 17 + 0.2) / GRID))


def snap(t, step=GRID):
    """t on the music's grid, never earlier."""
    return math.ceil(t / step - 1e-6) * step


def edit_step(work):
    """work/timeline.js (the picture) and work/sound.json (the sound)."""
    project = camera()

    def screen(ball):
        """A ball on the table (x, y, its height over the cloth): its
        centre on the screen and its radius there."""
        x, y, z = ball
        u, v, d = project((x, CLOTH + z, -y))
        return [
            round(u, 1),
            round(v, 1),
            round(BALL / d / math.tan(math.radians(FOVY / 2)) * (H / 2), 1),
        ]

    def load(name):
        d = json.loads((work / "clips" / f"{name}.json").read_text())
        rows = [r for r in d["rows"] if r["f"] >= d["from"]]
        c = {"n": len(rows), "raw": rows}
        ids = sorted({i for r in rows for i in r["b"]})
        c["balls"] = {i: [screen(r["b"][i]) if i in r["b"] else None for r in rows] for i in ids}
        # The strokes: (first, last) frames of the clip with balls moving.
        runs, start, prev = [], None, None
        for k in [k for k, r in enumerate(rows) if r["m"] == 1]:
            if start is None:
                start = k
            elif k != prev + 1:
                runs.append((start, prev))
                start = k
            prev = k
        if start is not None:
            runs.append((start, prev))
        c["strike"], c["end"] = runs[0]
        c["runs"] = runs
        return c

    C = {n: load(n) for n in CLIPS}
    for n in ("draw", "follow", "stop", "run"):
        # The frame in which the object ball is first moved.
        c = C[n]
        p0 = c["raw"][0]["b"]["1"]
        c["contact"] = next(
            k
            for k, r in enumerate(c["raw"])
            if "1" not in r["b"] or abs(r["b"]["1"][0] - p0[0]) + abs(r["b"]["1"][1] - p0[1]) > 1e-4
        )
    for n in ("side_c", "side_r", "side_l"):
        # The frame at the far cushion.
        xs = [r["b"]["0"][0] for r in C[n]["raw"]]
        C[n]["contact"] = xs.index(max(xs))
    C["run"]["strike2"], C["run"]["end2"] = C["run"]["runs"][1]

    # The captions: when each card of each sentence begins, from the
    # sentence's own beginning.
    U = {}
    for name, cards in CAPTIONS:
        starts = [0.0]
        for card in cards:
            starts.append(starts[-1] + reading(card) * GRID)
        U[name] = {"cards": cards, "starts": starts}

    TL = {
        "fps": FPS,
        "video": [],
        "caps": [],
        "labels": [],
        "stamps": [],
        "diag": [],
        "minis": [],
        "titles": [],
        "progress": [],
        "dims": [],
        "taps": [],
        "lines": [],
        "heads": [],
        "cards": [],
    }
    SOUND = []
    # What the music is told: where each part of the lesson begins (and
    # what part it is), the moments to mark with a note, with a flourish.
    PARTS, NOTES, FLOURISHES = [], [], []

    def part(t, kind):
        PARTS.append({"t": round(t, 3), "kind": kind})

    def say(unit, t):
        """A sentence from t on, a card at a time; when it ends."""
        u = U[unit]
        u["t"] = t
        for card, a, b in zip(u["cards"], u["starts"], u["starts"][1:]):
            html = re.sub(r"\*(.+?)\*", r"<b>\1</b>", card, flags=re.S).replace("|", "<br>")
            TL["caps"].append({"t0": round(t + a, 3), "t1": round(t + b, 3), "html": html})
        return t + u["starts"][-1]

    def line(unit, i):
        """When card i of a sentence comes in."""
        return U[unit]["t"] + U[unit]["starts"][i]

    def said(unit, i):
        """When card i of a sentence goes."""
        return U[unit]["t"] + U[unit]["starts"][i + 1]

    def clip_sound(name, t_anchor, i_anchor, lo, hi, gain=1.0):
        """The game's own sounds for frames lo..hi of a clip."""
        SOUND.append(
            {
                "t": round(t_anchor + (lo - i_anchor) / FPS, 3),
                "file": f"clips/{name}.wav",
                "gain": gain,
                "kind": "game",
                "start": round(lo / FPS, 3),
                "dur": round((hi - lo) / FPS, 3),
            }
        )

    def video(t0, t1, clip, t_anchor, i_anchor, lo, hi, **more):
        """A clip on the screen from t0 to t1, its frame i_anchor shown at
        t_anchor, never before frame lo or past frame hi."""
        v = {
            "t0": round(t0, 3),
            "t1": round(t1, 3),
            "kind": "clip",
            "clip": clip,
            "ta": round(t_anchor, 3),
            "ia": i_anchor,
            "lo": lo,
            "hi": hi,
        }
        v.update(more)
        TL["video"].append(v)

    def label(t0, t1, x, y, text, color, note=True, **more):
        d = {"t0": round(t0, 3), "t1": round(t1, 3), "x": x, "y": y, "text": text, "color": color}
        d.update(more)
        TL["labels"].append(d)
        if note:
            NOTES.append(round(t0, 3))

    # The diagram of the cue ball seen from the cue: large in the middle
    # while the spot is named, small in the corner (centre x, y, diameter).
    BIG, DOCK = (540, 640, 400), (892, 425, 176)

    def diag(t, where, dot, text, alpha=1.0, dim=0.0):
        """A key of the diagram: where it is at t, where its dot is (the
        tip), its words, and how dark the picture behind it."""
        TL["diag"].append(
            {
                "t": round(t, 3),
                "cx": where[0],
                "cy": where[1],
                "d": where[2],
                "dx": dot[0],
                "dy": dot[1],
                "label": text,
                "a": alpha,
                "dim": dim,
            }
        )

    def ball_at(clip, i, ball="0"):
        arr = C[clip]["balls"][ball]
        return arr[max(0, min(len(arr) - 1, i))]

    # The hook: the stop, with the cue balls of the draw and of the follow
    # laid over it from the contact on, all three ending on the screen. At
    # once as it is played; then again at half the speed, each ending named
    # as its caption comes.
    base, g1, g2 = C["stop"], C["draw"], C["follow"]

    def endings(t0, t1, contact_t, rate):
        """The three endings from t0 to t1, the balls meeting at contact_t;
        when the cue ball is struck."""
        ghosts, trails = [], []
        for name, color in (("draw", CORAL), ("follow", SKY)):
            g = C[name]
            d = g["contact"] - base["contact"]
            ghosts.append(
                {
                    "clip": name,
                    "d": d,
                    "from": base["contact"] + 1,
                    "max": g["end"] + 4,
                    "color": color,
                }
            )
            trails.append(
                {"clip": name, "d": d, "from": g["contact"], "color": color, "max": g["end"] + 4}
            )
        strike_t = contact_t - (base["contact"] - base["strike"]) / FPS / rate
        lo = max(0, base["strike"] - int((strike_t - t0) * FPS * rate))
        video(
            t0,
            t1,
            "stop",
            strike_t,
            base["strike"],
            lo,
            10**6,
            rate=rate,
            ghosts=ghosts,
            trails=trails,
            rings=[{"clip": "stop", "at": base["contact"] + 8, "color": GOLD}],
            hold=max(
                base["end"],
                g1["end"] - (g1["contact"] - base["contact"]),
                g2["end"] - (g2["contact"] - base["contact"]),
            )
            + 4,
            freeze_base=base["end"] + 4,
        )
        return strike_t, lo

    part(0, "intro")
    again = say("h1", GRID)
    strike_t, lo = endings(0, again, BEAT, 1.0)
    clip_sound("stop", strike_t, base["strike"], lo, base["end"] + 30, 1.0)
    TL["titles"].append({"t0": 0, "t1": again, "l1": "MESMA TACADA.", "l2": "3 FINAIS."})
    part(again, "replay")
    e2 = say("h2", again + GRID)
    SLOW = 0.5
    contact_t = snap(line("h2", 0) + 0.8, BEAT)
    e3 = say("h3", e2 + GRID)
    hook_end = snap(e3, 2 * BEAT)
    strike_t, _ = endings(again, hook_end, contact_t, SLOW)
    clip_sound("stop", strike_t, base["strike"], base["strike"] - 1, base["strike"] + 6, 0.8)
    clip_sound("stop", contact_t, base["contact"], base["contact"] - 1, base["contact"] + 20, 0.9)
    label(
        again + 0.15,
        U["h3"]["t"] - 0.1,
        540,
        330,
        "DE NOVO, EM CÂMERA LENTA",
        CREAM,
        note=False,
        align="center",
    )
    for when, clip, text, color in (
        (contact_t + GRID, "stop", "PARA", GOLD),
        (snap(line("h2", 1) + 0.5, BEAT), "draw", "VOLTA", CORAL),
        (snap(line("h2", 2) + 0.5, BEAT), "follow", "SEGUE", SKY),
    ):
        p = ball_at(clip, C[clip]["end"] + 4)
        label(
            when,
            hook_end,
            p[0] + 46,
            p[1] - 4,
            text,
            color,
            align="left",
            follow={"clip": clip, "d": C[clip]["contact"] - base["contact"], "dx": 46, "dy": -4},
        )
    h3 = U["h3"]["t"]
    part(h3, "build")
    TL["titles"].append(
        {"t0": h3 - 0.05, "t1": hook_end - 0.1, "l1": "SÓ MUDA", "l2": "ONDE O TACO TOCA."}
    )
    spots = line("h3", 1) + GRID
    TL["hookdiag"] = {
        "t0": round(h3 + 0.1, 3),
        "t1": round(hook_end - 0.05, 3),
        "cx": 812,
        "cy": 612,
        "d": 296,
        "dots": [
            {"dx": 0, "dy": 0.8, "color": SKY, "t": round(spots, 3)},
            {"dx": 0, "dy": -0.18, "color": GOLD, "t": round(spots + GRID, 3)},
            {"dx": 0, "dy": -0.8, "color": CORAL, "t": round(spots + 2 * GRID, 3)},
        ],
    }
    NOTES.extend(dot["t"] for dot in TL["hookdiag"]["dots"])
    TL["progress"].append({"t": 0, "i": -1})
    # (The cover is the end of the hook: the three endings named, and the
    # three spots.)
    cover = hook_end - 0.5
    t = hook_end

    # The three lessons on that one line. Each is the idea first, drawn from
    # the side and slowed down as the captions explain it (where the tip
    # touches, how the ball turns on its way, what the turning does after
    # the contact), and then the stroke itself, with its name.
    lessons = [
        {
            "clip": "draw",
            "say": ["d1", "d2"],
            "name": "d3",
            "dot": (0, -0.8),
            "where": "EMBAIXO",
            "stamp": "PUXADA",
            "color": CORAL,
            "head": ("BATEU EMBAIXO", "Por que ela volta?"),
            "tags": {
                "tip": "EMBAIXO",
                "spin": "GIRANDO PARA TRÁS",
                "force": "A FORÇA PASSA ADIANTE",
                "after": "O GIRO TRAZ DE VOLTA",
            },
        },
        {
            "clip": "follow",
            "say": ["f1"],
            "name": "f3",
            "dot": (0, 0.8),
            "where": "EM CIMA",
            "stamp": "SEGUIDA",
            "color": SKY,
            "head": ("BATEU EM CIMA", "Por que ela segue?"),
            "tags": {
                "tip": "EM CIMA",
                "spin": "GIRANDO PARA A FRENTE",
                "force": "A FORÇA PASSA ADIANTE",
                "after": "CONTINUA ANDANDO",
            },
        },
        {
            "clip": "stop",
            "say": ["s1", "s2"],
            "name": "s3",
            "dot": (0, -0.18),
            "where": "LOGO ABAIXO|DO CENTRO",
            "stamp": "BOLA PARADA",
            "color": GOLD,
            "head": ("PARAR NO LUGAR", "Como ela para?"),
            "tags": {
                "tip": "LOGO ABAIXO DO CENTRO",
                "spin": "O GIRO VAI ACABANDO",
                "none": "CHEGA SEM GIRO",
                "force": "ENTREGA TODA A FORÇA",
                "after": "FICA PARADA",
            },
        },
    ]
    for i, lesson in enumerate(lessons):
        clip, color = lesson["clip"], lesson["color"]
        c = C[clip]
        t0 = t
        part(t0, "explain")
        TL["progress"].append({"t": t0, "i": i})
        a = t0 + GRID
        for unit in lesson["say"]:
            a = say(unit, a)
        t1 = snap(a + GRID, BEAT)
        # The drawing's moments, by the cards that tell them. (The tip is
        # drawn a little nearer the centre than it is struck: the same
        # place as the dot of the other diagram.)
        e = {"aim": t0 + 0.2, "tip": lesson["dot"][1] * 0.78, "end": a - GRID}
        if clip == "draw":
            e["hit"] = said("d1", 0) - GRID
            e["spin"] = line("d1", 1) + BEAT
            e["contact"] = line("d2", 0) + BEAT
            e["after"] = line("d2", 1) + 2 * BEAT
        elif clip == "follow":
            e["hit"] = line("f1", 0) + 3 * GRID
            e["spin"] = line("f1", 1)
            e["contact"] = line("f1", 2) + BEAT
            e["after"] = e["contact"] + GRID
        else:
            e["aim"] = line("s1", 1) - 0.1
            e["tip"] = -0.24
            e["hit"] = line("s1", 1) + 5 * GRID
            e["spin"] = e["hit"] + 0.2
            e["contact"] = line("s2", 0) + 2 * BEAT
            e["none"] = line("s2", 0)
            e["after"] = line("s2", 1)
        TL["video"].append(
            {
                "t0": round(t0, 3),
                "t1": round(t1, 3),
                "kind": "explain",
                "clip": clip,
                "bg": 0,
                "mode": clip,
                "color": color,
                "tags": lesson["tags"],
                **{k: round(x, 3) for k, x in e.items()},
            }
        )
        kicker, words = lesson["head"]
        TL["heads"].append({"t0": t0 + 0.1, "t1": t1 - 0.1, "kicker": kicker, "text": words})
        # (The game's own sounds for the cue and for the balls.)
        clip_sound(clip, e["hit"], c["strike"], c["strike"] - 1, c["strike"] + 6, 0.9)
        clip_sound(clip, e["contact"], c["contact"], c["contact"] - 1, c["contact"] + 18, 0.9)
        NOTES.append(round(e["after"], 3))

        # The stroke: the balls meet on the beat, its name lands on the next.
        t0 = t1
        part(t0, "stroke")
        contact_t = t0 + BEAT
        strike_t = contact_t - (c["contact"] - c["strike"]) / FPS
        named = say(lesson["name"], t0 + GRID)
        stamp_t = contact_t + BEAT
        t1 = snap(max(named + GRID, contact_t + (c["end"] - c["contact"]) / FPS * 0.72), 2 * BEAT)
        lo = max(0, c["strike"] - int((strike_t - t0) * FPS))
        hi = c["end"] + 5
        video(
            t0,
            t1,
            clip,
            strike_t,
            c["strike"],
            lo,
            hi,
            trails=[{"clip": clip, "d": 0, "from": c["contact"], "color": color, "max": hi}],
            rings=(
                [{"clip": clip, "at": c["contact"] + 8, "color": color}] if clip == "stop" else []
            ),
        )
        clip_sound(clip, strike_t, c["strike"], lo, min(c["n"] - 1, hi + 20))
        dot, where = lesson["dot"], lesson["where"]
        diag(t0, DOCK, dot, where, alpha=0.0)
        diag(t0 + 0.25, DOCK, dot, where)
        diag(t1 - 0.15, DOCK, dot, where)
        diag(t1, DOCK, dot, where, alpha=0.0)
        if clip == "stop":
            p = ball_at("stop", c["end"] + 4)
            label(
                contact_t + GRID,
                t1 - 0.05,
                p[0] + 50,
                p[1] - 2,
                "PAROU AQUI",
                GOLD,
                note=False,
                align="left",
            )
        TL["stamps"].append(
            {
                "t0": stamp_t,
                "t1": t1 - 0.05,
                "text": lesson["stamp"],
                "color": color,
                "x": 1020,
                "y": 668,
            }
        )
        FLOURISHES.append(round(stamp_t, 3))
        t = t1

    # To one side: the plain stroke, with the two cue balls struck off
    # centre laid over it. They part at the far cushion, on a beat.
    t0 = t
    part(t0, "side")
    TL["progress"].append({"t": t0, "i": 3})
    base, gr, gl = C["side_c"], C["side_r"], C["side_l"]
    a = say("e1", t0 + GRID)
    cushion_t = snap(a + 1.2, BEAT)
    strike_t = cushion_t - (base["contact"] - base["strike"]) / FPS
    b = say("e2", a)
    c3 = say("e3", b)
    stamp_t = snap(c3, BEAT)
    t1 = stamp_t + 2 * BEAT
    lo = max(0, base["strike"] - int((strike_t - t0) * FPS))
    hold = (
        max(
            base["end"],
            gr["end"] - (gr["strike"] - base["strike"]),
            gl["end"] - (gl["strike"] - base["strike"]),
        )
        + 4
    )
    ghosts = []
    trails = [
        {"clip": "side_c", "d": 0, "from": base["strike"], "color": CREAM, "max": base["end"] + 4}
    ]
    for name, color in (("side_r", CORAL), ("side_l", SKY)):
        g = C[name]
        d = g["strike"] - base["strike"]
        ghosts.append(
            {"clip": name, "d": d, "from": base["strike"] + 6, "max": g["end"] + 4, "color": color}
        )
        trails.append(
            {"clip": name, "d": d, "from": g["contact"], "color": color, "max": g["end"] + 4}
        )
    video(
        t0,
        t1,
        "side_c",
        strike_t,
        base["strike"],
        lo,
        10**6,
        ghosts=ghosts,
        trails=trails,
        hold=hold,
        freeze_base=base["end"] + 4,
    )
    clip_sound("side_c", strike_t, base["strike"], lo, min(base["n"] - 1, base["end"] + 20), 0.9)
    clip_sound(
        "side_r", strike_t, gr["strike"], gr["strike"] + 2, min(gr["n"] - 1, gr["end"] + 20), 0.6
    )
    right_t, left_t = line("e2", 0) + GRID, line("e3", 0) + GRID
    diag(t0, BIG, (0, 0), "DE LADO", alpha=0.0)
    diag(t0 + 0.25, BIG, (0, 0), "DE LADO", dim=0.42)
    diag(t0 + 0.6, BIG, (0, 0), "DE LADO", dim=0.42)
    diag(t0 + 1.0, BIG, (0.6, 0), "DE LADO", dim=0.42)
    diag(t0 + 1.4, BIG, (0.6, 0), "DE LADO", dim=0.42)
    diag(t0 + 1.85, BIG, (-0.6, 0), "DE LADO", dim=0.42)
    diag(a - 0.5, BIG, (-0.6, 0), "DE LADO", dim=0.42)
    diag(a - 0.15, BIG, (0, 0), "DE LADO", dim=0.42)
    diag(a + 0.25, DOCK, (0, 0), "DE LADO")
    diag(right_t - 0.05, DOCK, (0, 0), "DE LADO")
    diag(right_t + 0.3, DOCK, (0.6, 0), "NA DIREITA")
    diag(left_t - 0.05, DOCK, (0.6, 0), "NA DIREITA")
    diag(left_t + 0.3, DOCK, (-0.6, 0), "NA ESQUERDA")
    diag(t1 - 0.01, DOCK, (-0.6, 0), "NA ESQUERDA")
    pr = ball_at("side_r", gr["end"] + 4)
    pl = ball_at("side_l", gl["end"] + 4)
    label(
        right_t,
        t1,
        pr[0] - 6,
        pr[1] - 78,
        "DIREITA",
        CORAL,
        align="center",
        follow={"clip": "side_r", "d": gr["strike"] - base["strike"]},
    )
    label(
        left_t,
        t1,
        pl[0] + 6,
        pl[1] - 78,
        "ESQUERDA",
        SKY,
        align="center",
        follow={"clip": "side_l", "d": gl["strike"] - base["strike"]},
    )
    label(
        left_t + 2 * BEAT,
        t1,
        540,
        1000,
        "SEM EFEITO",
        CREAM,
        align="center",
        follow={"clip": "side_c", "d": 0},
    )
    TL["stamps"].append(
        {
            "t0": stamp_t,
            "t1": t1 - 0.05,
            "text": "EFEITO LATERAL",
            "color": GOLD,
            "x": 540,
            "y": 1236,
            "center": True,
        }
    )
    FLOURISHES.append(round(stamp_t, 3))
    t = t1

    # What it is for: the draw leaves the next ball easy, and it is potted
    # as the captions end.
    t0 = t
    part(t0, "why")
    TL["progress"].append({"t": t0, "i": 4})
    c = C["run"]
    a = say("w1", t0 + GRID)
    contact_t = t0 + 2 * BEAT
    strike_t = contact_t - (c["contact"] - c["strike"]) / FPS
    first_end = strike_t + (c["end"] - c["strike"]) / FPS + 0.12
    b = say("w2", snap(max(a, first_end - 1.2)))
    strike2_t = snap(max(first_end + 0.6, b - 1.2), BEAT)
    t1 = snap(max(b + GRID, strike2_t + (c["end2"] - c["strike2"]) / FPS + 0.5), 2 * BEAT)
    lo = max(0, c["strike"] - int((strike_t - t0) * FPS))
    video(
        t0,
        first_end,
        "run",
        strike_t,
        c["strike"],
        lo,
        c["end"] + 5,
        trails=[{"clip": "run", "d": 0, "from": c["contact"], "color": CORAL, "max": c["end"] + 5}],
    )
    clip_sound("run", strike_t, c["strike"], lo, c["end"] + 8)
    lo2 = c["strike2"] - int((strike2_t - first_end) * FPS)
    video(first_end, t1, "run", strike2_t, c["strike2"], lo2, c["end2"] + 5, cut="soft")
    clip_sound("run", strike2_t, c["strike2"], lo2, min(c["n"] - 1, c["end2"] + 20))
    diag(t0, DOCK, (0, -0.8), "EMBAIXO", alpha=0.0)
    diag(t0 + 0.3, DOCK, (0, -0.8), "EMBAIXO")
    diag(first_end + 0.2, DOCK, (0, -0.8), "EMBAIXO")
    diag(first_end + 0.45, DOCK, (0, -0.8), "EMBAIXO", alpha=0.0)
    cue = ball_at("run", c["end"] + 5)
    next_ball = ball_at("run", c["end"] + 5, "2")
    pocket = screen((0.0, -0.60, BALL))
    easy = snap(first_end - 0.3)
    TL["lines"].append(
        {
            "t0": easy - 0.05,
            "t1": strike2_t + 0.1,
            "pts": [cue[:2], next_ball[:2], pocket[:2]],
            "color": GOLD,
        }
    )
    label(easy, strike2_t + 0.25, 770, 915, "PRÓXIMA BOLA: FÁCIL", GOLD, align="right")
    t = t1

    # In the game: its own screen in a frame, closing in on what the
    # pointer does (x, y and width of what is seen, by the clip's frame).
    # The Efeito button is pressed as its caption comes.
    t0 = t
    part(t0, "game")
    a = say("c1", t0 + GRID)

    def K(frame):
        """A frame of the game to a frame of the clip."""
        return frame - UI_FROM

    ia = K(F_OPEN)
    ta = line("c1", 1) + 0.1
    last = K(F_STROKE) + 66
    ui_end = snap(max(a + GRID, ta + (last - ia) / FPS), 2 * BEAT)
    TL["video"].append(
        {
            "t0": round(t0, 3),
            "t1": round(ui_end, 3),
            "kind": "ui",
            "clip": "ui",
            "ta": round(ta, 3),
            "ia": ia,
            "lo": 0,
            "hi": last,
            "crop": [
                {"k": -200, "x": 0, "y": 0, "w": 1920},
                {"k": K(F_OPEN) - 46, "x": 0, "y": 150, "w": 1650},
                {"k": K(F_OPEN) - 14, "x": 0, "y": 500, "w": 1030},
                {"k": K(F_DRAG_END) + 8, "x": 0, "y": 500, "w": 1030},
                {"k": K(F_POWER) - 4, "x": 760, "y": 428, "w": 1160},
                {"k": K(F_STROKE) + 6, "x": 760, "y": 428, "w": 1160},
                {"k": K(F_STROKE) + 40, "x": 0, "y": 0, "w": 1920},
            ],
        }
    )
    first = max(0, ia - int((ta - t0) * FPS))
    SOUND.append(
        {
            "t": round(ta + (first - ia) / FPS, 3),
            "file": "clips/ui.wav",
            "gain": 1.0,
            "kind": "game",
            "start": round(first / FPS, 3),
            "dur": round((last - first) / FPS, 3),
        }
    )

    def tap(first, end, points):
        """A ring where the pointer presses, in the game's screen."""
        TL["taps"].append(
            {
                "k0": K(first),
                "k1": K(end),
                "pts": [[round(x * UI_SCALE, 1), round(y * UI_SCALE, 1)] for x, y in points],
            }
        )

    tap(F_OPEN - 8, F_OPEN + 6, [EFEITO])
    tap(F_DRAG - 6, F_DRAG_END + 4, [DOT, DOT_TO])
    tap(F_POWER - 6, F_POWER_END + 4, [POWER, POWER_TO])
    tap(F_STROKE - 8, F_STROKE + 6, [STROKE])
    TL["heads"].append(
        {"t0": t0 + 0.05, "t1": ui_end - 0.05, "kicker": "NO JOGO", "text": "Funciona igual"}
    )
    steps = [
        ("1", "Toque em Efeito", F_OPEN - 6),
        ("2", "Escolha o ponto", F_DRAG - 4),
        ("3", "Dê a tacada", F_POWER - 4),
    ]
    TL["steps"] = [
        {"n": n, "text": text, "t": round(ta + (K(f) - ia) / FPS, 3), "t1": round(ui_end - 0.05, 3)}
        for n, text, f in steps
    ]
    TL["progress"].append({"t": t0, "i": 5})
    t = ui_end

    # The drills, then where to get the game and the question that asks for
    # a comment, on the music's last chord.
    t0 = t
    part(t0, "drills")
    free = snap(say("c2", t0 + GRID), 2 * BEAT)
    part(free, "end")
    TL["cards"].append({"t0": round(t0, 3), "t1": round(free, 3), "kind": "drills"})
    TL["cards"].append({"t0": round(free, 3), "t1": round(free + 8 * BEAT, 3), "kind": "end"})
    TL["dur"] = round(free + 8 * BEAT, 3)

    # A whoosh on each cut.
    cuts = {v["t0"] for v in TL["video"] if v["t0"] > 0.1 and v.get("cut") != "soft"} | {
        c["t0"] for c in TL["cards"]
    }
    for cut in sorted(cuts):
        SOUND.append({"t": round(cut - 0.12, 3), "kind": "whoosh"})
    for stamp in TL["stamps"]:
        stamp["t0"], stamp["t1"] = round(stamp["t0"], 3), round(stamp["t1"], 3)

    data = {n: {"n": c["n"], "balls": c["balls"]} for n, c in C.items()}
    data["ui"] = {"n": UI_FRAMES, "balls": {}}
    (work / "timeline.js").write_text(
        "window.TL="
        + json.dumps(TL, ensure_ascii=False)
        + ";\nwindow.DATA="
        + json.dumps(data)
        + ";\n"
    )
    plan = {
        "dur": TL["dur"],
        "cover": round(cover, 3),
        "events": SOUND,
        "music": {"parts": PARTS, "notes": sorted(NOTES), "flourishes": FLOURISHES},
    }
    (work / "sound.json").write_text(json.dumps(plan, indent=1))
    return TL["dur"]


# ───────────────────────── the picture ─────────────────────────


def frames_step(work, seconds, jobs):
    out = work / "frames"
    total = round(seconds * FPS)
    if out.exists() and len(list(out.glob("*.jpg"))) == total:
        return
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir()
    print(f"frames: {total}", flush=True)
    js = HERE / "frames.js"
    edges = [round(total * k / jobs) for k in range(jobs + 1)]
    procs = [
        subprocess.Popen(["node", str(js), str(work), "frames", str(out), str(a), str(b)])
        for a, b in zip(edges, edges[1:])
    ]
    if any(p.wait() for p in procs) or len(list(out.glob("*.jpg"))) != total:
        sys.exit("frames: not all drawn")


# ───────────────────────── the sound ─────────────────────────

RATE = 48000
BAR, STEP = 4 * BEAT, BEAT / 4

# The music: a bossa groove of four bars, a chord a bar (ii V I VI in C),
# played by a General MIDI sound font. For each chord: the bass's root and
# fifth, the electric piano's voicing (without the root), and three notes
# of it, higher, for the marimba and for the vibraphone that marks what
# comes onto the screen.
CHORDS = [
    (38, 45, (53, 57, 60, 64), (74, 77, 81)),  # Dm9
    (43, 38, (53, 57, 59, 64), (74, 79, 83)),  # G13
    (36, 43, (52, 55, 59, 62), (72, 76, 79)),  # Cmaj9
    (33, 40, (55, 58, 61, 64), (73, 76, 81)),  # A7(b9)
]
# Who plays in each part of the lesson: the groove from the first frame,
# held chords and long bass notes while the hook is seen again slowed
# down, more of the band from one stroke to the next, less of it for the
# game's own screen.
BAND = {
    "intro": "keys shaker rim hat bass kick",
    "replay": "pad shaker rim long",
    "build": "pad shaker hat long four",
    "explain": "keys shaker rim hat bass kick",
    "stroke": "keys shaker rim hat bass kick conga marimba",
    "side": "keys shaker rim hat bass kick conga marimba",
    "why": "keys shaker rim hat bass kick conga marimba",
    "game": "keys shaker rim hat bass clave",
    "drills": "keys shaker rim hat bass kick conga marimba",
    "end": "",
}
# Each instrument: its channel, its General MIDI program, where between
# left (0) and right (127), how much of the room's echo, and how loud in
# the mix (each is played into a file of its own, work/music-<name>.wav).
PLAYERS = {
    "drums": (9, 0, 64, 24, 2.8),
    "bass": (0, 33, 64, 0, 1.6),
    "keys": (1, 4, 50, 52, 0.55),
    "marimba": (2, 12, 82, 60, 1.3),
    "vibes": (3, 11, 70, 80, 2.0),
}
# The drums' keys.
KICK, RIM, SNARE, HAT, OPEN_HAT, CRASH, SPLASH, MARACAS, CLAVES = 36, 37, 38, 42, 46, 49, 55, 70, 75
# By sixteenth of the bar: the bossa's bass drum, the congas (key, how
# hard), the bass (root or fifth, how hard, how long in sixteenths), the
# marimba (which of the chord's three notes, how hard).
KICKS = {0: 104, 6: 84, 8: 96, 14: 80}
CONGAS = {3: (62, 52), 6: (63, 70), 7: (63, 58), 11: (62, 50), 14: (64, 68)}
BASS = {0: (0, 102, 5), 6: (1, 84, 2), 8: (1, 94, 5), 14: (0, 82, 2)}
MARIMBA = {0: (0, 74), 3: (1, 66), 6: (2, 78), 8: (1, 62), 11: (0, 66), 14: (1, 70)}


def compose(plan):
    """The music for the lesson's parts: {player: [(when, key, how hard,
    how long)]}, in seconds."""
    import random

    rng = random.Random(7)
    parts, last = plan["music"]["parts"], plan["dur"]
    ending = next(p["t"] for p in parts if p["kind"] == "end")
    notes = {name: [] for name in PLAYERS}

    def play(who, t, key, hard, length=0.12, loose=True):
        if loose:
            t, hard = t + rng.uniform(-0.004, 0.004), hard + rng.randint(-5, 5)
        notes[who].append((max(0.0, t), key, max(1, min(127, round(hard))), length))

    def chord(t):
        # (The last bar before the end is the dominant; the end, home.)
        if t >= ending - 1e-6:
            return CHORDS[2]
        if t >= ending - BAR - 1e-6:
            return CHORDS[1]
        return CHORDS[int((t + 1e-6) // BAR) % 4]

    def part(t):
        return [p for p in parts if p["t"] <= t + 1e-6][-1]

    lessons = 0
    for k in range(round(ending / STEP)):
        t, s, bar = k * STEP, k % 16, k // 16
        now = part(t)
        band = BAND[now["kind"]].split()
        if now["kind"] == "explain":
            # (The marimba joins from the second lesson on.)
            lessons = sum(1 for p in parts if p["kind"] == "explain" and p["t"] <= t + 1e-6)
            if lessons > 1:
                band.append("marimba")
        soft = now["kind"] in ("intro", "explain", "game")
        root, fifth, voicing, tones = chord(t)
        # (Held notes begin with the bar, and with the part.)
        held = s == 0 or abs(t - now["t"]) < 1e-6
        if "shaker" in band:
            play("drums", t, MARACAS, (62, 36, 50, 36)[s % 4])
        if "hat" in band and s % 2 == 0:
            play("drums", t, HAT, 72 if s % 4 == 0 else 50)
        if "rim" in band and s in (4, 12):
            play("drums", t, RIM, 62 if now["kind"] == "intro" else 88)
        if "kick" in band and s in KICKS:
            play("drums", t, KICK, KICKS[s])
        if "four" in band and s % 4 == 0:
            # (Four to the bar, rising to the first lesson.)
            after = [p["t"] for p in parts if p["t"] > now["t"]][0]
            play("drums", t, KICK, 72 + 30 * (t - now["t"]) / (after - now["t"]))
        if "conga" in band and s in CONGAS:
            play("drums", t, *CONGAS[s])
        if "clave" in band and s in ((0, 6, 12) if bar % 2 == 0 else (4, 10)):
            play("drums", t, CLAVES, 74)
        if "long" in band and held:
            play("bass", t, root, 96, (14 - s) * STEP)
        if "bass" in band and s in BASS:
            which, hard, length = BASS[s]
            play("bass", t, (root, fifth)[which], hard, length * STEP)
        if "keys" in band and s in (0, 6, 12):
            for j, key in enumerate(voicing):
                hard = (80, 68, 72)[s // 6] - (8 if soft else 0)
                play("keys", t + j * 0.009, key, hard, (5, 5, 3)[s // 6] * STEP)
        if "pad" in band and held:
            for key in voicing:
                play("keys", t, key, 62, (15 - s) * STEP)
        if "marimba" in band and s in MARIMBA:
            which, hard = MARIMBA[s]
            play("marimba", t, tones[which], hard - (14 if soft else 0), 0.3)

    # The first frame: a bass drum and a high note with the chord.
    play("drums", 0, KICK, 100, loose=False)
    play("vibes", 0, CHORDS[0][3][2], 84, 1.2, loose=False)
    # Into each lesson, into the side spin and into the end: a roll on the
    # snare and a cymbal. The other parts open on an open hi-hat.
    for i, p in enumerate(parts):
        t = p["t"]
        if p["kind"] in ("explain", "side", "end"):
            long = p["kind"] == "end" or parts[i - 1]["kind"] == "build"
            count = 8 if long else 4
            for j in range(count):
                play("drums", t - (count - j) * STEP, SNARE, 56 + 46 * (j + 1) / count)
            play("drums", t, CRASH, 96 if long else 84)
        elif t > 0 and p["kind"] != "build":
            play("drums", t, OPEN_HAT, 84)
    # A note of the chord for each thing that comes onto the screen, going
    # up while they come one after the other.
    run, before = 0, -9.0
    for t in plan["music"]["notes"]:
        run = run + 1 if t - before < 1.5 else 0
        before = t
        play("vibes", t, chord(t)[3][run % 3] + (12 if run >= 3 else 0), 90, 0.9, loose=False)
    # A flourish for each name: three notes up to the beat, the piano's
    # chord an octave higher, a small cymbal.
    for t in plan["music"]["flourishes"]:
        _, _, voicing, tones = chord(t)
        for j, key in enumerate(tones):
            play("vibes", t - (2 - j) * STEP, key, (78, 88, 106)[j], 1.4 if j == 2 else 0.2, False)
        for key in voicing:
            play("keys", t, key + 12, 98, 1.0, loose=False)
        play("drums", t, SPLASH, 82, loose=False)
    # The end: home, held, the vibraphone going up it, and the shaker dying
    # out for a bar.
    root, _, voicing, tones = CHORDS[2]
    play("drums", ending, KICK, 108, loose=False)
    play("bass", ending, root, 104, 3.4, loose=False)
    for key in voicing:
        play("keys", ending, key, 92, 3.4, loose=False)
    for j, key in enumerate((72, 76, 79, 83, 86)):
        play("vibes", ending + j * STEP, key, 82 + 5 * j, 3.0 if j == 4 else 0.4, loose=False)
    for j in range(16):
        play("drums", ending + j * STEP, MARACAS, (62, 36, 50, 36)[j % 4] * (1 - j / 18))
    for j in (4, 12):
        play("drums", ending + j * STEP, RIM, 70 - 2 * j)
    return {who: [n for n in played if n[0] < last] for who, played in notes.items()}


def music_step(work, plan, soundfont, samples):
    """The music, as long as the lesson: each player's notes as
    work/music-<name>.mid, played into a .wav by FluidSynth, and all of
    them together."""
    import mido
    import numpy as np
    import soundfile as sf

    def ticks(t):
        return round(t / BEAT * 480)

    out = np.zeros((samples, 2), np.float32)
    for who, played in compose(plan).items():
        channel, program, pan, room, gain = PLAYERS[who]
        track = mido.MidiTrack()
        track.append(mido.MetaMessage("set_tempo", tempo=mido.bpm2tempo(BPM), time=0))
        track.append(mido.Message("program_change", channel=channel, program=program, time=0))
        for control, value in ((7, 100), (10, pan), (91, room)):
            track.append(
                mido.Message("control_change", channel=channel, control=control, value=value)
            )
        events = []
        for t, key, hard, length in played:
            on = mido.Message("note_on", channel=channel, note=key, velocity=hard)
            events.append((ticks(t), 1, on))
            events.append(
                (ticks(t + length), 0, mido.Message("note_off", channel=channel, note=key))
            )
        # (A last message after the end: the file runs until the notes have died.)
        last = mido.Message("control_change", channel=channel, control=7, value=100)
        events.append((ticks(plan["dur"] + 2.0), 0, last))
        at = 0
        for tick, _, message in sorted(events, key=lambda e: e[:2]):
            track.append(message.copy(time=tick - at))
            at = tick
        song = mido.MidiFile(ticks_per_beat=480)
        song.tracks.append(track)
        song.save(work / f"music-{who}.mid")
        wav = work / f"music-{who}.wav"
        cmd = ["fluidsynth", "-ni", "-q", "-F", str(wav), "-r", str(RATE), "-g", "0.5"]
        subprocess.run(cmd + [soundfont, str(work / f"music-{who}.mid")], check=True)
        heard, _ = sf.read(wav, dtype="float32")
        k = min(samples, len(heard))
        out[:k] += heard[:k] * gain
    return out


def sound_step(work, soundfont):
    """work/mix.wav: the music, the game's own sounds and a whoosh on the
    cuts."""
    import numpy as np
    import soundfile as sf

    plan = json.loads((work / "sound.json").read_text())
    n = int(plan["dur"] * RATE)
    rng = np.random.default_rng(7)
    files = {}

    def load(path):
        if path not in files:
            tmp = work / "_48k.wav"
            cmd = ["ffmpeg", "-y", "-loglevel", "error", "-i", str(work / path)]
            subprocess.run(cmd + ["-ar", str(RATE), "-ac", "1", str(tmp)], check=True)
            files[path], _ = sf.read(tmp, dtype="float32")
            tmp.unlink()
        return files[path]

    def put(track, a, t, gain=1.0):
        i = int(t * RATE)
        if i < 0:
            a, i = a[-i:], 0
        k = min(len(a), len(track) - i)
        if k > 0:
            track[i : i + k] += a[:k] * gain

    def fade(a, start=0.004, end=0.02):
        a = a.copy()
        i, o = int(start * RATE), int(end * RATE)
        if i and len(a) > i:
            a[:i] *= np.linspace(0, 1, i)
        if o and len(a) > o:
            a[-o:] *= np.linspace(1, 0, o)
        return a

    def lowpass(x, cutoff):
        k = np.exp(-2 * np.pi * cutoff / RATE)
        y = np.empty_like(x)
        s = 0.0
        for i in range(len(x)):
            s = (1 - k) * x[i] + k * s
            y[i] = s
        return y

    def whoosh():
        # A band of noise that swells and dies.
        k = int(0.34 * RATE)
        t = np.arange(k) / RATE
        x = rng.standard_normal(k).astype(np.float32)
        y = lowpass(x, 5200) - lowpass(x, 700)
        return (y * np.sin(np.pi * np.clip(t / 0.34, 0, 1)) ** 2.2 * 0.5).astype(np.float32)

    game, effects = np.zeros(n, np.float32), np.zeros(n, np.float32)
    swell = whoosh()
    for e in plan["events"]:
        if e["kind"] == "game":
            a = load(e["file"])
            first = int(e["start"] * RATE)
            cut = fade(a[max(0, first) : first + int(e["dur"] * RATE)], 0.01, 0.05)
            put(game, cut, e["t"], e["gain"])
        else:
            put(effects, swell, e["t"])

    # The music at one level (its loud passages at -20 dB), the balls
    # clearly over it, the whooshes under it; the last half second fades.
    music = music_step(work, plan, soundfont, n)
    loud = np.sqrt((music**2).mean(axis=1))
    music *= 0.1 / np.sqrt((loud[loud > 0.01] ** 2).mean())
    game *= 0.62 / (float(np.max(np.abs(game))) or 1.0)
    mix = music + (game + effects * 0.16)[:, None]
    tail = int(0.5 * RATE)
    mix[-tail:] *= np.linspace(1, 0, tail)[:, None] ** 1.5
    premix = work / "premix.wav"
    sf.write(premix, mix / max(1.0, float(np.max(np.abs(mix))) * 1.02), RATE)
    # To -14 LUFS, what the networks play at, by the measured loudness.
    glue = "highpass=f=30,acompressor=threshold=-16dB:ratio=2:attack=20:release=200:makeup=1"
    pressed = work / "pressed.wav"
    cmd = ["ffmpeg", "-y", "-loglevel", "error", "-i", str(premix), "-af", glue, str(pressed)]
    subprocess.run(cmd, check=True)
    cmd = ["ffmpeg", "-hide_banner", "-i", str(pressed), "-af", "ebur128", "-f", "null", "-"]
    said = subprocess.run(cmd, capture_output=True, text=True).stderr
    gain = -14.0 - float(re.findall(r"I:\s+(-?[\d.]+) LUFS", said)[-1])
    cmd = ["ffmpeg", "-y", "-loglevel", "error", "-i", str(pressed), "-af"]
    cmd += [
        f"volume={gain}dB,alimiter=limit=0.8:attack=3:release=60:level=disabled",
        str(work / "mix.wav"),
    ]
    subprocess.run(cmd, check=True)


# ───────────────────────── the file ─────────────────────────


def cut_step(work, out):
    dest = out / f"{NAME}.mp4"
    # (The frames are JPEGs, full range and BT.601: the file is BT.709, and says so.)
    scale = "scale=in_range=full:in_color_matrix=bt601:out_range=tv:out_color_matrix=bt709"
    cmd = (
        [
            "ffmpeg",
            "-y",
            "-loglevel",
            "error",
            "-framerate",
            str(FPS),
            "-i",
            str(work / "frames" / "%05d.jpg"),
        ]
        + [
            "-i",
            str(work / "mix.wav"),
            "-vf",
            f"{scale}:flags=accurate_rnd+full_chroma_int,format=yuv420p",
        ]
        + [
            "-c:v",
            "libx264",
            "-preset",
            "slow",
            "-crf",
            "14",
            "-profile:v",
            "high",
            "-level",
            "4.2",
        ]
        + ["-g", str(2 * FPS), "-bf", "3", "-colorspace", "bt709", "-color_primaries", "bt709"]
        + [
            "-color_trc",
            "bt709",
            "-color_range",
            "tv",
            "-c:a",
            "aac",
            "-b:a",
            "192k",
            "-ar",
            "48000",
            "-ac",
            "2",
        ]
        + ["-shortest", "-movflags", "+faststart", str(dest)]
    )
    subprocess.run(cmd, check=True)
    # The cover: the hook with its three endings named, without the caption.
    cover = out / f"{NAME}-capa.jpg"
    at = json.loads((work / "sound.json").read_text())["cover"]
    subprocess.run(
        ["node", str(HERE / "frames.js"), str(work), "still", str(cover), str(at)], check=True
    )
    print(dest, flush=True)
    print(cover, flush=True)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--out", default="lesson")
    p.add_argument("--game", default=str(target_dir() / "snook-legend"))
    p.add_argument("--only", default="", help="some of the steps: " + ",".join(STEPS))
    p.add_argument("--jobs", type=int, default=3, help="browsers drawing the frames at once")
    p.add_argument("--soundfont", default="/usr/share/sounds/sf2/FluidR3_GM.sf2")
    a = p.parse_args()
    steps = [s for s in a.only.split(",") if s] or STEPS
    for s in steps:
        if s not in STEPS:
            sys.exit(f"--only: {s}? ({', '.join(STEPS)})")
    out = pathlib.Path(a.out).resolve()
    work = out / "work"
    work.mkdir(parents=True, exist_ok=True)
    if "clips" in steps:
        clips_step(work, a.game)
    if "edit" in steps:
        print("edit:", edit_step(work), "s", flush=True)
    if "frames" in steps:
        frames_step(work, json.loads((work / "sound.json").read_text())["dur"], a.jobs)
    if "sound" in steps:
        sound_step(work, a.soundfont)
    if "cut" in steps:
        cut_step(work, out)


if __name__ == "__main__":
    main()
