#!/usr/bin/env python3
"""Screenshots of every screen of the game, for UI reviews (docs/UX.md).

Runs the development build of the game offscreen (Xvfb, Mesa's software
renderer) once per screen, language and window size, against a local server
full of made-up players (crates/server/examples/ux_seed.rs), and writes
`<out>/<size>/<lang>/<screen>.png`.

    cargo build -p snook-legend
    cargo build -p snook_legend_server --example ux_seed
    python3 tools/screens.py --out /tmp/shots                # everything
    python3 tools/screens.py --only menu,settings --langs en --sizes 1280x720

What moves (scrolling, a screen or a dialog coming in) is seen frame by
frame: --input plays the pointer from a script (interface units; frames
counted from the start) and --shots saves those frames too, as
`<screen>-<frame>.png`, at a fixed 60 frames a second whatever the renderer:

    python3 tools/screens.py --only ranking --langs en --sizes 1280x720 \
        --input "180:move 640 450;182:wheel -1" --shots 181,184,187,190,195

Needs Xvfb (`xvfb-run`). The binaries are looked for in $CARGO_TARGET_DIR
(or ./target)/debug. Release builds ignore the development switches used
here, so it must be a debug build.
"""

import argparse
import concurrent.futures
import os
import pathlib
import queue
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
PORT = 7979  # the first worker's server; the next ones count up

# name: (arguments, environment, online, frames)
# online: the game signs in as Ana on the local server. Her pinned message
# from the staff (a dialog until read) is kept off every screen but
# "staff-message" (SNOOK_LEGEND_QUIET_INBOX), where her new achievement's
# card waits behind it; the items her achievements brought, a dialog too,
# only on "staff-message" and "reward" (SNOOK_LEGEND_QUIET_REWARDS).
SCREENS = {
    "menu": ([], {}, False, 90),
    "menu-online": ([], {}, True, 150),
    # A game being played now, to watch.
    "menu-live": ([], {"SNOOK_LEGEND_FEATURED": "1"}, True, 150),
    "staff-message": ([], {"_loud": "1"}, True, 150),
    # The items an achievement brought ("Congratulations!").
    "reward": ([], {"_rewards": "1"}, True, 150),
    "whats-new": ([], {"SNOOK_LEGEND_WHATS_NEW": "1"}, False, 90),
    "rules": ([], {"SNOOK_LEGEND_WHATS_NEW": "rules"}, False, 90),
    "setup-free": (["--screen", "setup"], {}, False, 90),
    "setup-ladder": (["--screen", "ladder"], {}, False, 90),
    "setup-cup": (["--screen", "cup"], {}, False, 90),
    "setup-drills": (["--screen", "drills"], {}, True, 150),
    "setup-daily": (["--screen", "challenge"], {}, True, 150),
    "setup-clock": (["--screen", "clock"], {}, True, 150),
    "hotseat": (["--screen", "hotseat"], {}, False, 90),
    "lan": (["--screen", "lan"], {}, False, 90),
    "settings-video": (["--settings"], {}, False, 90),
    "settings-game": (["--settings"], {"SNOOK_LEGEND_SETTINGS_TAB": "game"}, False, 90),
    "settings-controls": (["--settings"], {"SNOOK_LEGEND_SETTINGS_TAB": "controls"}, False, 90),
    "settings-sound": (["--settings"], {"SNOOK_LEGEND_SETTINGS_TAB": "sound"}, False, 90),
    "settings-advanced": (["--settings"], {"SNOOK_LEGEND_SETTINGS_ADVANCED": "1"}, False, 90),
    "avatars": (["--screen", "avatars"], {}, False, 90),
    "signin": (["--online"], {}, False, 120),
    "lounge-players": (["--screen", "players"], {}, True, 200),
    "lounge-poll": (
        ["--screen", "players"],
        {"SNOOK_LEGEND_INPUT": "80:move 1152 675;82:down;83:up"},
        True,
        200,
    ),
    # A league reached: the ceremony, all in, and as the emblem lands.
    "league-up": (["--screen", "players"], {"SNOOK_LEGEND_LEAGUE_UP": "professional_1@2.6"}, True, 200),
    "league-up-legend": (["--screen", "players"], {"SNOOK_LEGEND_LEAGUE_UP": "legend@2.6"}, True, 200),
    "league-up-landing": (["--screen", "players"], {"SNOOK_LEGEND_LEAGUE_UP": "master_2@0.62"}, True, 200),
    # "Play now" finding nobody: the AI's offer. And the missions.
    "lounge-searching": (["--screen", "players"], {"SNOOK_LEGEND_SEARCHING": "24"}, True, 200),
    "lounge-missions": (["--screen", "players"], {"SNOOK_LEGEND_LOUNGE_SIDE": "missions"}, True, 200),
    "lounge-tables": (["--screen", "tables"], {}, True, 200),
    "lounge-tournaments": (["--screen", "tournaments"], {}, True, 200),
    "lounge-friends": (["--screen", "friends"], {}, True, 200),
    "lounge-daily": (["--screen", "daily"], {}, True, 200),
    "lounge-doubles": (["--screen", "doubles"], {}, True, 200),
    "inbox": (["--screen", "inbox"], {}, True, 200),
    "inbox-notes": (["--screen", "inbox"], {"SNOOK_LEGEND_INBOX": "notes"}, True, 200),
    "inbox-achievement": (["--screen", "inbox"], {"SNOOK_LEGEND_INBOX": "achievement"}, True, 200),
    # A long conversation, some messages answering others.
    "dm-long": (["--screen", "dm:Kenji"], {"SNOOK_LEGEND_OPEN": "dm:Kenji"}, True, 220),
    "dm": (["--screen", "dm:Bruno"], {"SNOOK_LEGEND_OPEN": "dm:Bruno"}, True, 220),
    # The question before a link to another site opens (over a conversation).
    "link-question": (
        ["--screen", "dm:Bruno"],
        {"SNOOK_LEGEND_OPEN": "dm:Bruno", "SNOOK_LEGEND_LINK": "youtube.com/watch?v=trickshot8"},
        True,
        220,
    ),
    "ranking": (["--screen", "ranking"], {}, True, 200),
    "ranking-friends": (["--screen", "ranking-friends"], {}, True, 200),
    "ranking-country": (["--screen", "ranking-country"], {}, True, 200),
    "ranking-doubles": (["--screen", "ranking-doubles"], {}, True, 200),
    "profile-games": (["--screen", "profile:Ana"], {}, True, 200),
    # Another player's profile: what can be done with them (a message too).
    "profile-other": (["--screen", "profile:Kenji"], {}, True, 200),
    "profile-rating": (["--screen", "profile:Ana"], {"SNOOK_LEGEND_PROFILE_PANE": "rating"}, True, 200),
    "profile-numbers": (["--screen", "profile:Ana"], {"SNOOK_LEGEND_PROFILE_PANE": "numbers"}, True, 200),
    "profile-analysis": (["--screen", "profile:Ana"], {"SNOOK_LEGEND_PROFILE_PANE": "analysis"}, True, 200),
    # What a player who isn't VIP sees there.
    "profile-analysis-pitch": (
        ["--screen", "profile:Ana"],
        {"SNOOK_LEGEND_PROFILE_PANE": "analysis", "SNOOK_LEGEND_PITCH": "1"},
        True,
        200,
    ),
    "profile-achievements": (["--screen", "profile:Ana"], {"SNOOK_LEGEND_PROFILE_PANE": "achievements"}, True, 200),
    # A medal and a reaction close up (a click on them in Achievements).
    "profile-medal": (
        ["--screen", "profile:Ana"],
        {"SNOOK_LEGEND_PROFILE_PANE": "achievements", "SNOOK_LEGEND_DETAIL": "achievement:streak_30"},
        True,
        200,
    ),
    "profile-medal-won": (
        ["--screen", "profile:Ana"],
        {"SNOOK_LEGEND_PROFILE_PANE": "achievements", "SNOOK_LEGEND_DETAIL": "achievement:rating_1500"},
        True,
        200,
    ),
    "profile-reaction": (
        ["--screen", "profile:Ana"],
        {"SNOOK_LEGEND_PROFILE_PANE": "achievements", "SNOOK_LEGEND_DETAIL": "reaction:thinking"},
        True,
        200,
    ),
    "account": (["--screen", "profile:Ana"], {"SNOOK_LEGEND_ACCOUNT": "1"}, True, 200),
    "account-delete": (["--screen", "profile:Ana"], {"SNOOK_LEGEND_ACCOUNT": "delete"}, True, 200),
    "profile-journey": (["--screen", "profile:Ana"], {"SNOOK_LEGEND_PROFILE_PANE": "journey"}, True, 200),
    "profile-other": (["--screen", "profile:Kenji"], {}, True, 200),
    "shop": (["--screen", "shop"], {}, True, 200),
    "shop-cues": (["--screen", "shop-cues"], {}, True, 200),
    "shop-balls": (["--screen", "shop-balls"], {}, True, 200),
    "shop-balls-2": (["--screen", "shop-balls"], {"SNOOK_LEGEND_INPUT": "60:move 760 400;70:wheel -6"}, True, 200),
    "shop-balls-3": (["--screen", "shop-balls"], {"SNOOK_LEGEND_INPUT": "60:move 760 400;70:wheel -12"}, True, 200),
    "shop-frames": (["--screen", "shop-frames"], {}, True, 200),
    "shop-effects": (["--screen", "shop-effects"], {}, True, 200),
    "shop-coins": (["--screen", "shop-coins"], {}, True, 200),
    "shop-vip": (["--screen", "shop-vip"], {}, True, 200),
    "shop-confirm": (["--screen", "shop-confirm"], {}, True, 200),
    "auctions": (["--screen", "shop-auctions"], {"SNOOK_LEGEND_OPEN": "auctions"}, True, 220),
    "credits": (["--screen", "shop-supporters"], {"SNOOK_LEGEND_OPEN": "credits"}, True, 220),
    "collection": (["--screen", "collection"], {}, True, 200),
    # A chalk close up and from low down (its base on the floor, the cue's tip).
    "showroom-chalk-low": (
        ["--screen", "showroom:chalk_black"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,pitch=4,dist=14"},
        True,
        200,
    ),
    "showroom-chalk-medium": (
        ["--screen", "showroom:chalk_black"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=0,pitch=6", "_ini": "quality=medium"},
        True,
        200,
    ),
    "showroom-cue-classic-joint": (
        ["--screen", "showroom:cue_classic"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=2"},
        True,
        200,
    ),
    "showroom-cue-classic-butt": (
        ["--screen", "showroom:cue_classic"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=3"},
        True,
        200,
    ),
    "showroom-cue-classic-tip": (
        ["--screen", "showroom:cue_classic"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=1"},
        True,
        200,
    ),
    "showroom-cue-classic-whole": (
        ["--screen", "showroom:cue_classic"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=0"},
        True,
        200,
    ),
    "showroom-cue-rosewood-joint": (
        ["--screen", "showroom:cue_rosewood"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=2"},
        True,
        200,
    ),
    "showroom-cue-rosewood-butt": (
        ["--screen", "showroom:cue_rosewood"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=3"},
        True,
        200,
    ),
    "showroom-cue-rosewood-tip": (
        ["--screen", "showroom:cue_rosewood"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=1"},
        True,
        200,
    ),
    "showroom-cue-rosewood-whole": (
        ["--screen", "showroom:cue_rosewood"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=0"},
        True,
        200,
    ),
    "showroom-cue-filigree-joint": (
        ["--screen", "showroom:cue_filigree"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=2"},
        True,
        200,
    ),
    "showroom-cue-filigree-butt": (
        ["--screen", "showroom:cue_filigree"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=3"},
        True,
        200,
    ),
    "showroom-cue-filigree-tip": (
        ["--screen", "showroom:cue_filigree"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=1"},
        True,
        200,
    ),
    "showroom-cue-filigree-whole": (
        ["--screen", "showroom:cue_filigree"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=0"},
        True,
        200,
    ),
    "showroom-cue-royal-joint": (
        ["--screen", "showroom:cue_royal"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=2"},
        True,
        200,
    ),
    "showroom-cue-royal-butt": (
        ["--screen", "showroom:cue_royal"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=3"},
        True,
        200,
    ),
    "showroom-cue-royal-tip": (
        ["--screen", "showroom:cue_royal"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=1"},
        True,
        200,
    ),
    "showroom-cue-royal-whole": (
        ["--screen", "showroom:cue_royal"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=0"},
        True,
        200,
    ),
    "showroom-cue-chrome-joint": (
        ["--screen", "showroom:cue_chrome"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=2"},
        True,
        200,
    ),
    "showroom-cue-chrome-butt": (
        ["--screen", "showroom:cue_chrome"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=3"},
        True,
        200,
    ),
    "showroom-cue-chrome-tip": (
        ["--screen", "showroom:cue_chrome"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=1"},
        True,
        200,
    ),
    "showroom-cue-chrome-whole": (
        ["--screen", "showroom:cue_chrome"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=0"},
        True,
        200,
    ),
    "showroom-balls-medium": (
        ["--screen", "showroom:balls_classic"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=2", "_ini": "quality=medium"},
        True,
        200,
    ),
    "match-8ball-medium": (["--vs", "medium"], {"_ini": "quality=medium"}, False, 150),
    "showroom-balls-tv": (
        ["--screen", "showroom:balls_tv"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=0"},
        True,
        200,
    ),
    "showroom-balls-vintage": (
        ["--screen", "showroom:balls_vintage"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=0"},
        True,
        200,
    ),
    "showroom-balls-earth": (
        ["--screen", "showroom:balls_earth"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=0"},
        True,
        200,
    ),
    "showroom-balls-pastel": (
        ["--screen", "showroom:balls_pastel"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=0"},
        True,
        200,
    ),
    "showroom-balls-ocean": (
        ["--screen", "showroom:balls_ocean"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=0"},
        True,
        200,
    ),
    "showroom-balls-sunset": (
        ["--screen", "showroom:balls_sunset"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=0"},
        True,
        200,
    ),
    "showroom-balls-forest": (
        ["--screen", "showroom:balls_forest"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=0"},
        True,
        200,
    ),
    "showroom-balls-neon": (
        ["--screen", "showroom:balls_neon"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=0"},
        True,
        200,
    ),
    "showroom-balls-candy": (
        ["--screen", "showroom:balls_candy"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=0"},
        True,
        200,
    ),
    "showroom-balls-royal": (
        ["--screen", "showroom:balls_royal"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=0"},
        True,
        200,
    ),
    "showroom-balls-glow": (
        ["--screen", "showroom:balls_glow"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=0"},
        True,
        200,
    ),
    "showroom-balls-galaxy": (
        ["--screen", "showroom:balls_galaxy"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=0"},
        True,
        200,
    ),
    "showroom-balls-world-cup": (
        ["--screen", "showroom:balls_world_cup"],
        {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=0"},
        True,
        200,
    ),
    "showroom-effect-flames-140": (
        ["--screen", "showroom:effect_flames"],
        {"SNOOK_LEGEND_SHOWROOM": "bare"},
        True,
        140,
    ),
    "showroom-effect-flames-190": (
        ["--screen", "showroom:effect_flames"],
        {"SNOOK_LEGEND_SHOWROOM": "bare"},
        True,
        190,
    ),
    "showroom-effect-fireworks-190": (
        ["--screen", "showroom:effect_fireworks"],
        {"SNOOK_LEGEND_SHOWROOM": "bare"},
        True,
        190,
    ),
    "match-8ball": (["--vs", "medium"], {}, False, 150),
    "match-official": (["--vs", "medium"], {"_ini": "rules=official"}, False, 150),
    "match-3d": (["--vs", "medium"], {"SNOOK_LEGEND_VIEW": "3d"}, False, 150),
    "match-pov": (["--vs", "medium"], {"SNOOK_LEGEND_VIEW": "3d", "_ini": "camera_pov=true"}, False, 150),
    "match-3d-ultra": (["--vs", "medium"], {"SNOOK_LEGEND_VIEW": "3d", "_ini": "quality=ultra"}, False, 150),
    "showroom-cue-royal-ultra": (["--screen", "showroom:cue_royal"], {"SNOOK_LEGEND_SHOWROOM": "still,bare,view=0", "_ini": "quality=ultra"}, True, 200),
    "match-3d-ultra-nopost": (["--vs", "medium"], {"SNOOK_LEGEND_VIEW": "3d", "SNOOK_LEGEND_NO_POST": "1", "_ini": "quality=ultra"}, False, 150),
    "match-3d-filigree": (
        ["--vs", "medium"],
        {"SNOOK_LEGEND_VIEW": "3d", "_ini": "cue=cue_filigree"},
        False,
        150,
    ),

    "match-call8": (["--vs", "medium", "--on-eight"], {"_ini": "rules=official"}, False, 150),
    "match-call8-br": (["--vs", "medium", "--on-eight"], {}, False, 150),
    "match-intro": (["--vs", "medium"], {"SNOOK_LEGEND_INTRO": "1"}, False, 90),
    # The introduction's animation midway: the cards sliding in, the VS
    # landing, the way out.
    "match-intro-in": (["--vs", "medium"], {"SNOOK_LEGEND_INTRO": "0.24s"}, False, 90),
    "match-intro-vs": (["--vs", "medium"], {"SNOOK_LEGEND_INTRO": "0.5s"}, False, 90),
    "match-intro-out": (["--vs", "medium"], {"SNOOK_LEGEND_INTRO": "3.2s"}, False, 140),
    # A game against the computer (a personality, and a classic level).
    "match-intro-computer": (["--vs", "viktor"], {"SNOOK_LEGEND_INTRO": "computer"}, False, 90),
    "match-intro-level": (["--vs", "medium"], {"SNOOK_LEGEND_INTRO": "computer"}, False, 90),
    # The shot clock running, and its last seconds.
    "match-clock": (["--vs", "medium"], {"_ini": "shot_clock=30"}, False, 150),
    "match-clock-low": (
        ["--vs", "medium"],
        {"_ini": "shot_clock=30", "SNOOK_LEGEND_CLOCK_LEFT": "16.6"},
        False,
        150,
    ),
    "match-paused": (["--vs", "medium"], {"SNOOK_LEGEND_PAUSED": "1"}, False, 120),
    "match-result": (["--vs", "medium"], {"SNOOK_LEGEND_RESIGN": "1"}, False, 260),
    "match-hotseat": (["--hotseat"], {}, False, 150),
    # Online games against the seed's players who take any invitation
    # (one each, so a game still closing on the server doesn't hold the next).
    "match-online": ([], {"SNOOK_LEGEND_AUTOINVITE": "Wei"}, True, 420),
    "match-chat": ([], {"SNOOK_LEGEND_AUTOINVITE": "Aisha", "SNOOK_LEGEND_CHAT_OPEN": "1"}, True, 420),
    "match-reactions": (
        [],
        {"SNOOK_LEGEND_AUTOINVITE": "Tomasz", "SNOOK_LEGEND_OPEN_REACTIONS": "1"},
        True,
        420,
    ),
    # The end of a rated online game (the seed's Emma and Sofia take an
    # invitation and resign): the league's bar filling, and, under the
    # official rules, the game that ends the provisional ones: a new league
    # and its ceremony. Timed by the game's start: --shots finds the moments.
    "match-online-result": ([], {"SNOOK_LEGEND_AUTOINVITE": "Emma"}, True, 600),
    "match-online-league-up": (
        [],
        {"SNOOK_LEGEND_AUTOINVITE": "Sofia", "_ini": "rules=official", "SNOOK_LEGEND_QUIET_INBOX": None},
        True,
        760,
    ),
    "replay": ([], {"SNOOK_LEGEND_SAMPLE_REPLAY": "1"}, False, 150),
    # A new player's first game, and its end (an account offered).
    "first-game": ([], {"SNOOK_LEGEND_FIRST_GAME": "1", "SNOOK_LEGEND_NO_INTRO": "1"}, False, 90),
    "first-game-over": (
        [],
        {"SNOOK_LEGEND_FIRST_GAME": "1", "SNOOK_LEGEND_NO_INTRO": "1", "SNOOK_LEGEND_FIRST_OVER": "1"},
        False,
        90,
    ),
    "spectator": ([], {"SNOOK_LEGEND_SAMPLE_REPLAY": "1", "SNOOK_LEGEND_TV": "1", "_ini": "tv_view = true"}, False, 150),
    "toasts": (["--screen", "toasts"], {}, True, 150),
}

LANGS = ["en", "pt-BR", "de", "ar"]
SIZES = ["1280x720", "1920x1080", "1024x600"]


def target_dir():
    return pathlib.Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "debug"


def start_server(tmp, port):
    """A seeded server of its own per worker: Ana signed in on two screens
    at once would sign herself out of the first."""
    tokens = pathlib.Path(tmp) / f"tokens-{port}.txt"
    exe = target_dir() / "examples" / "ux_seed"
    proc = subprocess.Popen(
        [str(exe), str(port), str(tokens)],
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        cwd=tmp,
    )
    for _ in range(200):
        if tokens.exists() and tokens.stat().st_size > 0:
            break
        time.sleep(0.1)
    time.sleep(1.5)
    found = dict(
        line.split("=", 1) for line in tokens.read_text().splitlines() if "=" in line
    )
    return proc, found


def settings(lang, online, token, port):
    server = f"ws://127.0.0.1:{port}/ws"
    lines = [
        f"language={lang}",
        "coached=true",
        "graphics_checked=true",
        "auto_update=false",
        "last_version=99.0.0",
        "player_name=Ana",
        f"server={server}",
        "quality=high",
    ]
    if online:
        lines += [f"username=Ana", f"token={token}", f"token_server={server}"]
        # Newer than the account's settings on the server: the language
        # (and the rest) set here stay, instead of the account's.
        lines += ["settings_account=Ana", "settings_changed_at=4102444800"]
    return "\n".join(lines) + "\n"


def shoot(job, slot):
    name, lang, size, out = job
    port, token = slot
    args, env_extra, online, frames = SCREENS[name]
    frames = int(os.environ.get("SCREENS_FRAMES") or frames)
    w, h = size.split("x")
    dest = pathlib.Path(out) / size / lang / f"{name}.png"
    dest.parent.mkdir(parents=True, exist_ok=True)
    home = tempfile.mkdtemp(prefix="screens-")
    try:
        cfg = pathlib.Path(home) / "snook-legend"
        cfg.mkdir()
        ini = settings(lang, online, token, port) + env_extra.get("_ini", "") + "\n"
        (cfg / "settings.ini").write_text(ini)
        env = dict(os.environ)
        env.update(
            {
                "XDG_CONFIG_HOME": home,
                "SNOOK_LEGEND_MANY": "1",
                "SNOOK_LEGEND_SEED": "7",
                "LIBGL_ALWAYS_SOFTWARE": "1",
            }
        )
        if online and "_loud" not in env_extra:
            env["SNOOK_LEGEND_QUIET_INBOX"] = "1"
            if "_rewards" not in env_extra:
                env["SNOOK_LEGEND_QUIET_REWARDS"] = "1"
        # A game against the computer opens with its introduction: only the
        # screens of the introduction show it.
        if "SNOOK_LEGEND_INTRO" not in env_extra:
            env["SNOOK_LEGEND_NO_INTRO"] = "1"
        env.update({k: v for k, v in env_extra.items() if not k.startswith("_") and v is not None})
        # (A variable given as None is taken away: a default of the above.)
        for k, v in env_extra.items():
            if v is None:
                env.pop(k, None)
        cmd = [
            "xvfb-run",
            "-a",
            "-s",
            f"-screen 0 {w}x{h}x24",
            str(target_dir() / "snook-legend"),
            "--window",
            size,
            "--screenshot",
            str(dest),
            "--frames",
            str(frames),
        ] + args
        # SCREENS_FPS=1: the frame rate the screen ran at (the game's --fps,
        # printed every 120 frames), beside the picture as <screen>.fps.txt.
        # Offscreen there is no vsync: it measures what a frame costs.
        fps = bool(os.environ.get("SCREENS_FPS"))
        if fps:
            cmd.append("--fps")
        r = subprocess.run(cmd, env=env, capture_output=True, timeout=int(os.environ.get("SCREENS_TIMEOUT", "240")))
        ok = dest.exists()
        if fps:
            rates = [l.split()[1] for l in r.stdout.decode(errors="replace").splitlines() if l.startswith("fps ")]
            dest.with_suffix(".fps.txt").write_text(" ".join(rates) + "\n")
        return name, lang, size, ok, (r.stderr.decode(errors="replace")[-400:] if not ok else "")
    except subprocess.TimeoutExpired:
        return name, lang, size, False, "timeout"
    finally:
        shutil.rmtree(home, ignore_errors=True)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--out", default="screens")
    p.add_argument("--only", default="")
    p.add_argument("--langs", default=",".join(LANGS))
    p.add_argument("--sizes", default=",".join(SIZES))
    p.add_argument("--jobs", type=int, default=3)
    p.add_argument("--port", type=int, default=PORT, help="the first server's port (two runs at once need different ones)")
    p.add_argument("--input", default="", help="the pointer's script: '40:move 600 300;42:down;43:up;50:wheel -1'")
    p.add_argument("--shots", default="", help="more frames to save on the way: '181,184,190'")
    p.add_argument("--frames", type=int, default=0, help="the last frame (the screenshot), instead of the screen's own")
    p.add_argument("--timeout", type=int, default=240, help="seconds a shot may take (a busy machine needs more)")
    a = p.parse_args()
    os.environ["SCREENS_TIMEOUT"] = str(a.timeout)
    if a.frames:
        os.environ["SCREENS_FRAMES"] = str(a.frames)
    if a.input or a.shots:
        # Frame by frame: time runs at 60 frames a second, however slow.
        os.environ["SNOOK_LEGEND_DT"] = "0.016667"
        if a.input:
            os.environ["SNOOK_LEGEND_INPUT"] = a.input
        if a.shots:
            os.environ["SNOOK_LEGEND_SHOTS"] = a.shots
    names = [n for n in a.only.split(",") if n] or list(SCREENS)
    for n in names:
        if n not in SCREENS:
            sys.exit(f"unknown screen {n}; known: {', '.join(SCREENS)}")
    tmp = tempfile.mkdtemp(prefix="screens-server-")
    servers = []
    slots = queue.Queue()
    online = any(SCREENS[n][2] for n in names)
    for k in range(a.jobs):
        port = a.port + k
        token = ""
        if online:
            proc, tokens = start_server(tmp, port)
            servers.append(proc)
            token = tokens.get("Ana", "")
        slots.put((port, token))

    def run(job):
        slot = slots.get()
        try:
            return shoot(job, slot)
        finally:
            slots.put(slot)

    jobs = [
        (n, lang, size, a.out)
        for size in a.sizes.split(",")
        for lang in a.langs.split(",")
        for n in names
    ]
    failed = 0
    try:
        with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
            for name, lang, size, ok, err in pool.map(run, jobs):
                print(f"{'ok ' if ok else 'ERR'} {size} {lang} {name} {err}", flush=True)
                failed += not ok
    finally:
        for proc in servers:
            proc.kill()
        shutil.rmtree(tmp, ignore_errors=True)
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
