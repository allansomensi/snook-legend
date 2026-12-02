#!/usr/bin/env python3
"""The game as a player sees it, for the trailer: stills of its screens
(tools/screens.py) and a game being played, filmed on a computer's window
and on a phone's screen (the same game, stroke for stroke: the computer
plays both seats from the same seed).

    cargo build -p snook-legend
    cargo build -p snook_legend_server --example ux_seed
    python3 tools/trailer/ui.py stills        # into $TRAILER_WORK/stills, stills_phone
    python3 tools/trailer/ui.py play          # into $TRAILER_WORK/ui/desk_<lang>.mp4, phone_<lang>.mp4
"""

import os
import pathlib
import shutil
import subprocess
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import lib  # noqa: E402

WORK = pathlib.Path(os.environ.get("TRAILER_WORK", "/tmp/snook-trailer"))
LANGS = ["en", "pt-BR"]
SCREENS = ("menu-online,match-intro-computer,setup-free,lounge-players,ranking,profile-rating,"
           "profile-achievements,setup-drills")
SHOWROOM = ("showroom-cue-royal-butt,showroom-cue-filigree-joint,showroom-cue-chrome-butt,"
            "showroom-balls-galaxy")
SECONDS = 12


def stills():
    screens = lib.ROOT / "tools" / "screens.py"
    raw = WORK / "stills_raw"
    env = dict(os.environ)
    subprocess.run([sys.executable, str(screens), "--out", str(raw), "--only", SCREENS, "--langs",
                    ",".join(LANGS), "--sizes", "1920x1080", "--jobs", "2", "--timeout", "900"],
                   env=env, check=False)
    # (The showroom's stage has no words on it: once.)
    subprocess.run([sys.executable, str(screens), "--out", str(raw), "--only", SHOWROOM, "--langs",
                    "pt-BR", "--sizes", "1920x1080", "--jobs", "2", "--timeout", "900"],
                   env=env, check=False)
    for lang in LANGS:
        dest = WORK / "stills" / lang
        dest.mkdir(parents=True, exist_ok=True)
        for f in (raw / "1920x1080" / lang).glob("*.png"):
            shutil.copy2(f, dest / f.name)


def play():
    out = WORK / "ui"
    out.mkdir(parents=True, exist_ok=True)
    for lang in LANGS:
        for name, size, extra in (
            ("desk", (1280, 720), {}),
            # A phone's screen: the interface made for thumbs.
            ("phone", (1600, 720), {"SNOOK_LEGEND_TOUCH": "1", "SNOOK_LEGEND_DPI": "280"}),
        ):
            dest = out / f"{name}_{lang}.mp4"
            if dest.exists():
                continue
            env = {"SNOOK_LEGEND_AUTOPLAY": "1", "SNOOK_LEGEND_SEED": "18",
                   "SNOOK_LEGEND_VIEW": "3d", "LP_NUM_THREADS": "2"}
            env.update(extra)
            script = lib.script_text(fps=30, log=out / f"{name}_{lang}.log")
            ini = {"language": lang, "quality": "high", "msaa": "4", "rules": "official",
                   "cue": "cue_royal", "player_name": "Ana"}
            lib.run_game(dest, script, ini, size=size, frames=SECONDS * 30,
                         args=["--vs", "viktor"], env=env)
            print(dest, flush=True)


if __name__ == "__main__":
    what = sys.argv[1] if len(sys.argv) > 1 else ""
    if what == "stills":
        stills()
    elif what == "play":
        play()
    else:
        sys.exit(__doc__)
