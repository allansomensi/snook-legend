#!/usr/bin/env python3
"""A narrated lesson for the social networks, in Portuguese, vertical
(1080x1920, about 75 s): what the cue ball does when the tip strikes it low
(the draw), high (the follow), just under the centre (the stop) and to one
side, and why: each idea drawn from the side and slowed down, then the
stroke played by the game itself, and where to try it in the game
(docs/UX.md, "A narrated lesson").

    cargo build -p snook-legend
    pip install sherpa-onnx soundfile numpy pillow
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
- voice: the narration, a sentence at a time (UNITS), spoken by Supertonic
  (sherpa-onnx; its model and Whisper's, which checks each take, are
  downloaded once to work/models). --voice chooses another narrator.
- edit: what is on the screen and what is heard, second by second, timed
  by the narration (each sentence's length and the pauses in it) and by
  the frames in which the balls are struck, meet and stop
  (work/timeline.js, work/sound.json).
- frames: tools/lesson/page.html draws each frame (the side view of each
  idea; the game's frames, the cue balls of the other takes of the same
  stroke laid over them, the trails, the diagram, the captions, the
  cards), photographed by Playwright's Chromium (tools/lesson/frames.js).
- sound: the voice, the game's own sounds, a tick or a whoosh on the cuts
  and a quiet bed of music made here, mixed by ffmpeg at -14 LUFS.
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

# The narration: (name, what is said, the caption's lines; *…* in gold).
# Whole sentences, as someone explaining it at the table would say them: a
# sentence cut in pieces is spoken like a list.
UNITS = [
    (
        "h1",
        "Três tacadas iguais: mesma força, mesma direção.",
        ["Três tacadas *iguais*:", "mesma força,", "mesma direção."],
    ),
    (
        "h2",
        "Numa, a branca para. Na outra, volta. Na terceira, segue em frente.",
        ["Numa, a branca *para*.", "Na outra, *volta*.", "Na terceira,", "*segue em frente*."],
    ),
    (
        "h3",
        "Não é sorte: é o ponto em que o taco toca nela.",
        ["Não é sorte:", "é *o ponto* em que", "o taco toca nela."],
    ),
    (
        "d1",
        "Bateu embaixo, a branca vai para a frente, mas girando para trás.",
        ["Bateu *embaixo*,", "a branca vai", "para a frente,", "mas *girando para trás*."],
    ),
    (
        "d2",
        "Quando ela acerta a outra bola, a força passa adiante,"
        " e o giro que sobrou traz a branca de volta.",
        [
            "Quando ela acerta",
            "a outra bola,",
            "a *força* passa adiante,",
            "e o *giro* que sobrou",
            "traz a branca *de volta*.",
        ],
    ),
    ("d3", "Essa é a puxada.", ["Essa é a *puxada*."]),
    (
        "f1",
        "Bateu em cima, é o contrário: ela vai girando para a frente"
        " e, depois da batida, continua andando atrás da bola.",
        [
            "Bateu *em cima*,",
            "é o contrário:",
            "ela vai *girando*",
            "*para a frente* e,",
            "depois da batida,",
            "continua andando",
            "*atrás da bola*.",
        ],
    ),
    ("f3", "Essa é a seguida.", ["Essa é a *seguida*."]),
    (
        "s1",
        "E para ela parar no lugar? Um pouco abaixo do centro, com firmeza.",
        ["E para ela *parar*", "no lugar?", "Um pouco *abaixo*", "*do centro*,", "com firmeza."],
    ),
    (
        "s2",
        "Ela chega sem giro, entrega toda a força e fica ali, parada.",
        ["Ela chega *sem giro*,", "entrega toda a força", "e fica ali, *parada*."],
    ),
    (
        "e1",
        "Já o efeito de lado aparece na tabela.",
        ["Já o efeito *de lado*", "aparece *na tabela*."],
    ),
    (
        "e2",
        "Taco na direita, a branca abre para a direita.",
        ["Taco na *direita*,", "a branca abre", "para a *direita*."],
    ),
    ("e3", "Na esquerda, para a esquerda.", ["Na *esquerda*,", "para a *esquerda*."]),
    (
        "w1",
        "E para que serve tudo isso? Para deixar a branca onde você quer.",
        ["E para que serve", "tudo isso?", "Para deixar a branca", "*onde você quer*."],
    ),
    (
        "w2",
        "Com a puxada, ela voltou e ficou pronta para a próxima bola.",
        ["Com a *puxada*,", "ela voltou e ficou", "pronta para a", "*próxima bola*."],
    ),
    (
        "c1",
        "No Snook Legend funciona igual: toque em Efeito, escolha o ponto e dê a tacada.",
        [
            "No *Snook Legend*",
            "funciona igual:",
            "toque em *Efeito*,",
            "escolha *o ponto*",
            "e dê a *tacada*.",
        ],
    ),
    (
        "c2",
        "Tem um treino para cada efeito, e o jogo é grátis.",
        ["Tem um *treino*", "para cada efeito,", "e o jogo é *grátis*."],
    ),
    ("c3", "Qual deles você usa mais?", ["Qual deles", "você *usa mais*?"]),
]
# The voice: Supertonic 3 (its Portuguese is Brazil's), run by sherpa-onnx.
# Its sixth voice is the lively man ("M1"); a little faster than it speaks
# by itself. The generator starts from noise, so no two takes are the same,
# and now and then one swallows a word: TAKES of each sentence are made,
# and the one Whisper transcribes closest to the text is kept.
MODELS = "https://github.com/k2-fsa/sherpa-onnx/releases/download/"
SUPERTONIC = "tts-models/sherpa-onnx-supertonic-3-tts-int8-2026-05-11"
WHISPER = "asr-models/sherpa-onnx-whisper-small"
SPEAKER, SPEED, TAKES = 5, 1.12, 4

CORAL, GOLD, SKY, CREAM = "#ff6f61", "#f2c14e", "#5cc8ff", "#f3e7cf"
STEPS = ["clips", "voice", "edit", "frames", "sound", "cut"]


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


# ───────────────────────── the voice ─────────────────────────


def model(folder, path):
    """A model from sherpa-onnx's releases, downloaded once."""
    name = path.split("/")[-1]
    if not (folder / name).exists():
        print("voice: downloading", name, flush=True)
        archive = folder / (name + ".tar.bz2")
        url = MODELS + path + ".tar.bz2"
        subprocess.run(["curl", "-L", "--fail", "-sS", "-o", str(archive), url], check=True)
        subprocess.run(["tar", "xf", str(archive), "-C", str(folder)], check=True)
        archive.unlink()
    return folder / name


def plain(text):
    """Only the words, to compare what was heard with what was written."""
    return " ".join(re.sub(r"[^\w\s]", " ", text.lower()).split())


def voice_step(work, speaker):
    out = work / "voice"
    out.mkdir(exist_ok=True)
    missing = [u for u in UNITS if not (out / f"{u[0]}.wav").exists()]
    if not missing:
        return
    import difflib

    import numpy as np
    import sherpa_onnx
    import soundfile as sf

    models = work / "models"
    models.mkdir(exist_ok=True)
    d = model(models, SUPERTONIC)
    tts = sherpa_onnx.OfflineTts(
        sherpa_onnx.OfflineTtsConfig(
            model=sherpa_onnx.OfflineTtsModelConfig(
                supertonic=sherpa_onnx.OfflineTtsSupertonicModelConfig(
                    duration_predictor=str(d / "duration_predictor.int8.onnx"),
                    text_encoder=str(d / "text_encoder.int8.onnx"),
                    vector_estimator=str(d / "vector_estimator.int8.onnx"),
                    vocoder=str(d / "vocoder.int8.onnx"),
                    tts_json=str(d / "tts.json"),
                    unicode_indexer=str(d / "unicode_indexer.bin"),
                    voice_style=str(d / "voice.bin"),
                ),
                num_threads=2,
            )
        )
    )
    d = model(models, WHISPER)
    ears = sherpa_onnx.OfflineRecognizer.from_whisper(
        encoder=str(d / "small-encoder.int8.onnx"),
        decoder=str(d / "small-decoder.int8.onnx"),
        tokens=str(d / "small-tokens.txt"),
        language="pt",
        task="transcribe",
        num_threads=2,
    )
    how = sherpa_onnx.GenerationConfig()
    how.sid, how.speed, how.num_steps, how.extra = speaker, SPEED, 24, {"lang": "pt"}
    for name, text, _ in missing:
        best = None
        for _ in range(TAKES):
            audio = tts.generate(text, how)
            samples, rate = np.array(audio.samples, dtype=np.float32), audio.sample_rate
            stream = ears.create_stream()
            stream.accept_waveform(rate, samples)
            ears.decode_stream(stream)
            heard = stream.result.text.strip()
            score = difflib.SequenceMatcher(None, plain(text), plain(heard)).ratio()
            if best is None or score > best[0]:
                best = (score, heard, samples, rate)
        score, heard, samples, rate = best
        # Without the silence around it (20 ms kept on each side), and
        # every sentence as loud as the others.
        loud = np.where(np.abs(samples) > 0.004)[0]
        pad = int(0.02 * rate)
        samples = samples[max(0, loud[0] - pad) : min(len(samples), loud[-1] + pad)]
        level = np.sqrt(np.mean(samples[np.abs(samples) > 0.02] ** 2))
        samples = np.clip(samples * (0.11 / level), -0.98, 0.98)
        sf.write(out / f"{name}.wav", samples, rate)
        print(f"voice: {name} {len(samples) / rate:.2f} s, heard {score:.2f}: {heard}", flush=True)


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


def pauses(path):
    """The silences of a sentence, (start, end) in seconds: where its
    commas and full stops are heard."""
    import numpy as np
    import soundfile as sf

    a, rate = sf.read(path, dtype="float32")
    hop = rate // 100
    k = len(a) // hop
    level = np.sqrt((a[: k * hop].reshape(k, hop) ** 2).mean(axis=1))
    found, start = [], None
    for i, quiet in enumerate(list(level < 0.012) + [False]):
        if quiet and start is None:
            start = i
        elif not quiet and start is not None:
            if i - start >= 10:
                found.append((start / 100, i / 100))
            start = None
    return found


def edit_step(work):
    """work/timeline.js (the picture) and work/sound.json (the sound)."""
    import soundfile as sf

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

    # The sentences: how long each is, and when each line of its caption
    # begins, by the line's share of the letters and, after a comma or a
    # full stop, by the pause heard there (the longest within 0.45 s).
    U = {}
    for name, _, caption in UNITS:
        path = work / "voice" / f"{name}.wav"
        info = sf.info(str(path))
        dur = info.frames / info.samplerate
        weights = [max(len(re.sub(r"[^\wÀ-ÿ]", "", c)), 3) for c in caption]
        quiet = pauses(path)
        starts, stops, at = [0.0], [], 0.0
        for i, words in enumerate(caption[:-1]):
            stop = begin = at + (dur - at) * weights[i] / sum(weights[i:])
            if words.rstrip("*")[-1] in ",.:;?!":
                near = [p for p in quiet if p[0] > at and abs((p[0] + p[1]) / 2 - begin) <= 0.45]
                if near:
                    stop, begin = max(near, key=lambda p: p[1] - p[0])
                    begin -= 0.06
            starts.append(begin)
            stops.append(stop)
            at = begin
        U[name] = {"cap": caption, "dur": round(dur, 3), "starts": starts, "stops": stops + [dur]}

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

    def say(unit, t):
        """A sentence from t on, its caption a line at a time; when it ends."""
        u = U[unit]
        u["t"] = t
        SOUND.append({"t": round(t, 3), "file": f"voice/{unit}.wav", "gain": 1.0, "kind": "vo"})
        edges = u["starts"] + [u["dur"]]
        for c, a, b in zip(u["cap"], edges, edges[1:]):
            html = re.sub(r"\*(.+?)\*", r"<b>\1</b>", c)
            TL["caps"].append({"t0": round(t + a, 3), "t1": round(t + b, 3), "html": html})
        return t + u["dur"]

    def line(unit, i):
        """When line i of a sentence's caption begins to be said."""
        return U[unit]["t"] + U[unit]["starts"][i]

    def said(unit, i):
        """When line i of a sentence's caption has been said."""
        return U[unit]["t"] + U[unit]["stops"][i]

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

    def label(t0, t1, x, y, text, color, **more):
        d = {"t0": round(t0, 3), "t1": round(t1, 3), "x": x, "y": y, "text": text, "color": color}
        d.update(more)
        TL["labels"].append(d)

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
    # as the narration names it.
    base, g1, g2 = C["stop"], C["draw"], C["follow"]

    def endings(t0, t1, strike_t, rate):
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
        return lo

    e1 = say("h1", 0.30)
    e2 = say("h2", e1 + 0.30)
    e3 = say("h3", e2 + 0.28)
    hook_end = e3 + 0.45
    again = U["h2"]["t"] - 0.2
    lo = endings(0, again, 0.40, 1.0)
    clip_sound("stop", 0.40, base["strike"], lo, base["end"] + 30, 1.0)
    TL["titles"].append({"t0": 0, "t1": again, "l1": "MESMA TACADA.", "l2": "3 FINAIS."})
    # (The contact as "para" is said.)
    SLOW = 0.5
    contact_t = said("h2", 0) - 0.3
    strike_t = contact_t - (base["contact"] - base["strike"]) / FPS / SLOW
    endings(again, hook_end, strike_t, SLOW)
    clip_sound("stop", strike_t, base["strike"], base["strike"] - 1, base["strike"] + 6, 0.8)
    clip_sound("stop", contact_t, base["contact"], base["contact"] - 1, base["contact"] + 20, 0.9)
    label(
        again + 0.15,
        U["h3"]["t"] - 0.1,
        540,
        330,
        "DE NOVO, EM CÂMERA LENTA",
        CREAM,
        align="center",
    )
    for when, clip, text, color in (
        (contact_t + 0.15, "stop", "PARA", GOLD),
        (said("h2", 1) - 0.4, "draw", "VOLTA", CORAL),
        (line("h2", 3), "follow", "SEGUE", SKY),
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
    TL["titles"].append(
        {"t0": h3 - 0.05, "t1": hook_end - 0.1, "l1": "SÓ MUDA", "l2": "ONDE O TACO TOCA."}
    )
    TL["hookdiag"] = {
        "t0": round(h3 + 0.1, 3),
        "t1": round(hook_end - 0.05, 3),
        "cx": 812,
        "cy": 612,
        "d": 296,
        "dots": [
            {"dx": 0, "dy": 0.8, "color": SKY, "t": round(line("h3", 1), 3)},
            {"dx": 0, "dy": -0.18, "color": GOLD, "t": round(line("h3", 1) + 0.3, 3)},
            {"dx": 0, "dy": -0.8, "color": CORAL, "t": round(line("h3", 1) + 0.6, 3)},
        ],
    }
    for dot in TL["hookdiag"]["dots"]:
        SOUND.append({"t": dot["t"], "kind": "pop"})
    TL["progress"].append({"t": 0, "i": -1})
    # (The cover is the end of the hook: the three endings named, and the
    # three spots.)
    cover = hook_end - 0.5
    t = hook_end

    # The three lessons on that one line. Each is the idea first, drawn from
    # the side and slowed down as the narration explains it (where the tip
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
            "name": None,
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
        TL["progress"].append({"t": t0, "i": i})
        a = t0 + 0.45
        for unit in lesson["say"]:
            a = say(unit, a) + 0.2
        t1 = a + 0.1
        # The drawing's moments, by the words that tell them. (The tip is
        # drawn a little nearer the centre than it is struck: the same
        # place as the dot of the other diagram.)
        first = lesson["say"][0]
        e = {"aim": t0 + 0.2, "tip": lesson["dot"][1] * 0.78, "end": t1 - 0.4}
        if clip == "draw":
            e["hit"] = said("d1", 0) - 0.15
            e["spin"] = line("d1", 3) - 0.1
            e["contact"] = said("d2", 1) - 0.1
            e["after"] = line("d2", 4) - 0.2
        elif clip == "follow":
            e["hit"] = said("f1", 0) - 0.15
            e["spin"] = line("f1", 2) - 0.1
            e["contact"] = line("f1", 4) + 0.15
            e["after"] = e["contact"] + 0.35
        else:
            e["aim"] = line("s1", 2) - 0.1
            e["tip"] = -0.24
            e["hit"] = line("s1", 4) + 0.25
            e["spin"] = e["hit"] + 0.2
            e["contact"] = line("s2", 1) + 0.1
            e["none"] = e["contact"] - 0.6
            e["after"] = line("s2", 2) - 0.05
        e["hit"] = max(e["hit"], U[first]["t"] + 0.55, t0 + 1.05)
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
        for moment in ("spin", "none", "after"):
            if lesson["tags"].get(moment):
                SOUND.append({"t": round(e[moment], 3), "kind": "pop"})

        # The stroke.
        t0 = t1
        strike_t = t0 + 0.3
        contact_t = strike_t + (c["contact"] - c["strike"]) / FPS
        if lesson["name"]:
            named = say(lesson["name"], t0 + 0.3)
            stamp_t = named - U[lesson["name"]]["dur"] * 0.55
            t1 = max(named + 0.6, contact_t + (c["end"] - c["contact"]) / FPS * 0.72)
        else:
            stamp_t = contact_t + 0.45
            t1 = contact_t + 1.9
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
            label(contact_t + 0.3, t1 - 0.05, p[0] + 50, p[1] - 2, "PAROU AQUI", GOLD, align="left")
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
        t = t1

    # To one side: the plain stroke, with the two cue balls struck off
    # centre laid over it. They part at the far cushion.
    t0 = t
    TL["progress"].append({"t": t0, "i": 3})
    base, gr, gl = C["side_c"], C["side_r"], C["side_l"]
    a = say("e1", t0 + 0.25)
    strike_t = a + 0.22
    b = say("e2", a + 0.24)
    c3 = say("e3", b + 0.3)
    t1 = c3 + 1.0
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
    right_t, left_t = line("e2", 0) + 0.1, line("e3", 0) + 0.05
    diag(t0, BIG, (0, 0), "DE LADO", alpha=0.0)
    diag(t0 + 0.25, BIG, (0, 0), "DE LADO", dim=0.42)
    diag(t0 + 0.6, BIG, (0, 0), "DE LADO", dim=0.42)
    diag(t0 + 1.0, BIG, (0.6, 0), "DE LADO", dim=0.42)
    diag(t0 + 1.3, BIG, (0.6, 0), "DE LADO", dim=0.42)
    diag(t0 + 1.75, BIG, (-0.6, 0), "DE LADO", dim=0.42)
    diag(a - 0.2, BIG, (-0.6, 0), "DE LADO", dim=0.42)
    diag(a + 0.02, BIG, (0, 0), "DE LADO", dim=0.42)
    diag(a + 0.4, DOCK, (0, 0), "DE LADO")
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
        left_t + 0.9,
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
            "t0": c3 + 0.12,
            "t1": t1 - 0.05,
            "text": "EFEITO LATERAL",
            "color": GOLD,
            "x": 540,
            "y": 1236,
            "center": True,
        }
    )
    t = t1

    # What it is for: the draw leaves the next ball easy, and it is potted
    # as the narration ends.
    t0 = t
    TL["progress"].append({"t": t0, "i": 4})
    c = C["run"]
    a = say("w1", t0 + 0.25)
    strike_t = said("w1", 1) - 0.35
    first_end = strike_t + (c["end"] - c["strike"]) / FPS + 0.12
    b = say("w2", max(a + 0.25, first_end - 1.2))
    strike2_t = max(first_end + 0.6, b - 1.0)
    t1 = max(b + 0.5, strike2_t + (c["end2"] - c["strike2"]) / FPS + 0.5)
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
    TL["lines"].append(
        {
            "t0": first_end - 0.25,
            "t1": strike2_t + 0.1,
            "pts": [cue[:2], next_ball[:2], pocket[:2]],
            "color": GOLD,
        }
    )
    label(first_end - 0.2, strike2_t + 0.25, 770, 915, "PRÓXIMA BOLA: FÁCIL", GOLD, align="right")
    t = t1

    # In the game: its own screen in a frame, closing in on what the
    # pointer does (x, y and width of what is seen, by the clip's frame).
    # The Efeito button is pressed as the narration names it.
    t0 = t
    a = say("c1", t0 + 0.3)

    def K(frame):
        """A frame of the game to a frame of the clip."""
        return frame - UI_FROM

    ia = K(F_OPEN)
    ta = line("c1", 2) + 0.05
    last = K(F_STROKE) + 66
    ui_end = max(a + 0.4, ta + (last - ia) / FPS)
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
    for step in TL["steps"]:
        SOUND.append({"t": step["t"], "kind": "pop"})
    TL["progress"].append({"t": t0, "i": 5})
    t = ui_end

    # The drills, then where to get the game (as "grátis" is said) and the
    # question that asks for a comment.
    t0 = t
    e = say("c2", t0 + 0.3)
    free = line("c2", 2) - 0.1
    e = say("c3", e + 0.35)
    TL["cards"].append({"t0": round(t0, 3), "t1": round(free, 3), "kind": "drills"})
    TL["cards"].append({"t0": round(free, 3), "t1": round(e + 2.2, 3), "kind": "end"})
    TL["dur"] = round(e + 2.2, 3)

    # A whoosh on each cut, a tick on each stamp, a pop on each label.
    cuts = {v["t0"] for v in TL["video"] if v["t0"] > 0.1 and v.get("cut") != "soft"} | {
        c["t0"] for c in TL["cards"]
    }
    for cut in sorted(cuts):
        SOUND.append({"t": round(cut - 0.12, 3), "kind": "whoosh"})
    for stamp in TL["stamps"]:
        stamp["t0"], stamp["t1"] = round(stamp["t0"], 3), round(stamp["t1"], 3)
        SOUND.append({"t": stamp["t0"], "kind": "tick"})
    for lab in TL["labels"]:
        SOUND.append({"t": lab["t0"], "kind": "pop"})

    data = {n: {"n": c["n"], "balls": c["balls"]} for n, c in C.items()}
    data["ui"] = {"n": UI_FRAMES, "balls": {}}
    (work / "timeline.js").write_text(
        "window.TL="
        + json.dumps(TL, ensure_ascii=False)
        + ";\nwindow.DATA="
        + json.dumps(data)
        + ";\n"
    )
    plan = {"dur": TL["dur"], "cover": round(cover, 3), "events": SOUND}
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
# How loud the music is under the voice (it also ducks under each sentence).
MUSIC = 0.16


def sound_step(work):
    """work/mix.wav: the voice, the game, the effects and the music."""
    import numpy as np
    import soundfile as sf

    plan = json.loads((work / "sound.json").read_text())
    n = int((plan["dur"] + 0.3) * RATE)
    rng = np.random.default_rng(7)
    files = {}

    def load(path):
        if path not in files:
            tmp = work / "_48k.wav"
            cmd = [
                "ffmpeg",
                "-y",
                "-loglevel",
                "error",
                "-i",
                str(work / path),
                "-ar",
                str(RATE),
                "-ac",
                "1",
            ]
            subprocess.run(cmd + [str(tmp)], check=True)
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

    def tick():
        t = np.arange(int(0.16 * RATE)) / RATE
        y = (
            np.sin(2 * np.pi * 880 * t) * np.exp(-t * 26) * 0.5
            + np.sin(2 * np.pi * 1320 * t) * np.exp(-t * 34) * 0.3
        )
        y += np.sin(2 * np.pi * 110 * t) * np.exp(-t * 40) * 0.5
        return fade(y.astype(np.float32), 0.002, 0.02)

    def pop():
        t = np.arange(int(0.09 * RATE)) / RATE
        f = 520 + 380 * t / 0.09
        y = np.sin(2 * np.pi * np.cumsum(f) / RATE) * np.exp(-t * 38) * 0.45
        return fade(y.astype(np.float32), 0.002, 0.01)

    voice, game, effects = (np.zeros(n, np.float32) for _ in range(3))
    made = {"whoosh": (whoosh(), 0.55), "tick": (tick(), 0.6), "pop": (pop(), 0.5)}
    for e in plan["events"]:
        if e["kind"] == "vo":
            put(voice, fade(load(e["file"])), e["t"], e["gain"])
        elif e["kind"] == "game":
            a = load(e["file"])
            first = int(e["start"] * RATE)
            put(
                game,
                fade(a[max(0, first) : first + int(e["dur"] * RATE)], 0.01, 0.05),
                e["t"],
                e["gain"],
            )
        else:
            put(effects, made[e["kind"]][0], e["t"], made[e["kind"]][1])

    # The music: a pad, a soft bass and kick, sparse plucks (A minor, 96
    # beats a minute: Am7, Fmaj7, Cmaj7, G, two bars each).
    beat = 60 / 96.0
    bar = 4 * beat
    music = np.zeros(n + RATE, np.float32)

    def hz(semitones):
        return 220.0 * 2 ** (semitones / 12)

    chords = [
        ([-12, 0, 3, 7, 10], -24),
        ([-16, -4, 0, 3, 8], -28),
        ([-9, 3, 7, 10, 14], -21),
        ([-14, -2, 2, 5, 10], -26),
    ]

    def note(f, t0, dur, amp, attack=0.01, release=0.3, shape="pad"):
        i = int(t0 * RATE)
        if i >= len(music):
            return
        k = min(int((dur + release) * RATE), len(music) - i)
        t = np.arange(k) / RATE
        w = 2 * np.pi * f * t
        if shape == "pad":
            y = (
                np.sin(w)
                + 0.35 * np.sin(2 * w + 0.3)
                + 0.5 * np.sin(w * 1.004)
                + 0.12 * np.sin(3 * w)
            )
            env = np.minimum(1, t / attack) * np.minimum(
                1, np.maximum(0, (dur + release - t) / release)
            )
        elif shape == "pluck":
            y = (
                np.sin(w)
                + 0.4 * np.sin(2 * w) * np.exp(-t * 9)
                + 0.2 * np.sin(3 * w) * np.exp(-t * 14)
            )
            env = np.minimum(1, t / 0.004) * np.exp(-t * 5.5)
        else:
            y = np.sin(w) + 0.25 * np.sin(2 * w)
            env = np.minimum(1, t / 0.012) * np.exp(-t * 3.2)
        music[i : i + k] += (y * env * amp).astype(np.float32)

    def kick(t0, amp):
        k = int(0.22 * RATE)
        t = np.arange(k) / RATE
        f = 46 + 70 * np.exp(-t * 28)
        y = np.sin(2 * np.pi * np.cumsum(f) / RATE) * np.exp(-t * 15)
        i = int(t0 * RATE)
        if i + k < len(music):
            music[i : i + k] += (y * amp).astype(np.float32)

    def hat(t0, amp):
        k = int(0.05 * RATE)
        t = np.arange(k) / RATE
        y = np.diff(np.concatenate([[0], rng.standard_normal(k)])) * np.exp(-t * 90)
        i = int(t0 * RATE)
        if i + k < len(music):
            music[i : i + k] += (y * amp).astype(np.float32)

    arpeggio = [0, 2, 3, 2, 4, 2, 3, 1]
    for b in range(int((plan["dur"] + 0.3) / bar) + 1):
        notes, root = chords[(b // 2) % 4]
        t0 = b * bar
        if b % 2 == 0:
            for s in notes[1:]:
                note(hz(s), t0, 2 * bar - 0.3, 0.05, attack=0.5, release=0.9, shape="pad")
        for q in (0, 1.5, 2.5):
            note(hz(root), t0 + q * beat, beat, 0.2, shape="bass")
        # (The beat comes in after the hook.)
        for q in range(4):
            if b >= 2 and q in (0, 2):
                kick(t0 + q * beat, 0.3)
            if b >= 2:
                hat(t0 + (q + 0.5) * beat, 0.035)
        for eighth in range(8):
            if b >= 1 and (eighth + b) % 2 == 0:
                s = notes[1:][arpeggio[eighth] % 4] + 12
                note(hz(s), t0 + eighth * beat / 2, 0.3, 0.05, shape="pluck")
    music = music[:n]
    tail = int(2.2 * RATE)
    music[-tail:] *= np.linspace(1, 0, tail) ** 1.5
    music[: int(0.05 * RATE)] *= np.linspace(0, 1, int(0.05 * RATE))

    stems = []
    for name, track in (("voice", voice), ("game", game), ("effects", effects), ("music", music)):
        peak = float(np.max(np.abs(track))) or 1.0
        stems.append(work / f"stem-{name}.wav")
        sf.write(stems[-1], track / max(1.0, peak * 1.02), RATE)
    # The voice cleared and levelled; the music gives way under it.
    graph = (
        "[0:a]highpass=f=75,equalizer=f=220:t=q:w=1.2:g=-2,equalizer=f=3200:t=q:w=1.1:g=3,treble=g=2.5:f=7500,"
        "acompressor=threshold=-20dB:ratio=3:attack=6:release=120:makeup=4,volume=1.0,asplit=2[vo][key];"
        "[1:a]volume=1.35[game];[2:a]volume=0.5[fx];"
        f"[3:a]volume={MUSIC}[bed];[bed][key]sidechaincompress=threshold=0.03:ratio=3:attack=15:release=320[music];"
        "[vo][game][fx][music]amix=inputs=4:normalize=0,aresample=48000,pan=stereo|c0=c0|c1=c0[out]"
    )
    cmd = ["ffmpeg", "-y", "-loglevel", "error"]
    for stem in stems:
        cmd += ["-i", str(stem)]
    premix = work / "premix.wav"
    subprocess.run(cmd + ["-filter_complex", graph, "-map", "[out]", str(premix)], check=True)
    # To -14 LUFS, what the networks play at, by the measured loudness.
    cmd = ["ffmpeg", "-hide_banner", "-i", str(premix), "-af", "ebur128", "-f", "null", "-"]
    said = subprocess.run(cmd, capture_output=True, text=True).stderr
    gain = -14.0 - float(re.findall(r"I:\s+(-?[\d.]+) LUFS", said)[-1])
    cmd = ["ffmpeg", "-y", "-loglevel", "error", "-i", str(premix), "-af"]
    cmd += [
        f"volume={gain}dB,alimiter=limit=0.84:attack=3:release=60:level=disabled",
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
    p.add_argument("--voice", type=int, default=SPEAKER, help="the narrator: 0-4 women, 5-9 men")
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
    if "voice" in steps:
        voice_step(work, a.voice)
    if "edit" in steps:
        print("edit:", edit_step(work), "s", flush=True)
    if "frames" in steps:
        frames_step(work, json.loads((work / "sound.json").read_text())["dur"], a.jobs)
    if "sound" in steps:
        sound_step(work)
    if "cut" in steps:
        cut_step(work, out)


if __name__ == "__main__":
    main()
