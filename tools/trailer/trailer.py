#!/usr/bin/env python3
"""The trailer, from what was filmed to the finished videos.

    python3 tools/trailer/trailer.py --lang pt-BR --out /tmp/trailer
    python3 tools/trailer/trailer.py --lang en --format vertical --out /tmp/trailer

Two formats of the same cut (both unless --format says one):

- wide, 1920x1080, for YouTube and the stores' pages
  (snook-legend-trailer-<lang>-youtube.mp4, encoded as YouTube asks of an
  upload: H.264 high profile, two B-frames, a closed GOP of half a second,
  AAC at 384 kbit/s, 48 kHz);
- vertical, 1080x1920, for Instagram's Reels, Stories and the like
  (snook-legend-trailer-<lang>-reels.mp4): the stage laid out upright,
  its titles clear of what the apps draw over a video.

1. `prep.py` grades the shots and lays them out as pictures.
2. `comp/render.js` photographs the stage (the cut and the titles,
   comp/stage.js), in several parts at once.
3. `mix.py` mixes the sound (the same for both formats).
4. ffmpeg joins it all, with a little grain over the whole picture.

Before it: `shots.py film` (the table), `ui.py` (the game's screens) and
`score/make_score.py` (the music). The work is in $TRAILER_WORK.
"""

import argparse
import concurrent.futures
import os
import pathlib
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
WORK = pathlib.Path(os.environ.get("TRAILER_WORK", "/tmp/snook-trailer"))
FRAMES = 2250  # 75 s
# format: (the file's last word, x264's quality, the sound's bit rate)
FORMATS = {"wide": ("youtube", "16", "384k"), "vertical": ("reels", "18", "384k")}


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--lang", default="en", help="en or pt-BR")
    p.add_argument("--format", default="wide,vertical", help="wide, vertical or both (a,b)")
    p.add_argument("--out", default="trailer")
    p.add_argument("--parts", type=int, default=4, help="how many parts are photographed at once")
    p.add_argument("--from", dest="first", type=int, default=0)
    p.add_argument("--to", dest="last", type=int, default=FRAMES)
    p.add_argument("--no-prep", action="store_true")
    a = p.parse_args()
    out = pathlib.Path(a.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    tag = a.lang.split("-")[0].lower()
    if not a.no_prep:
        subprocess.run([sys.executable, str(HERE / "prep.py")], check=True)
    wav = out / f"sound-{tag}.wav"
    mixed = False
    for kind in a.format.split(","):
        if kind not in FORMATS:
            sys.exit(f"--format: {kind}? ({', '.join(FORMATS)})")
        name, crf, sound = FORMATS[kind]

        # The picture, in parts.
        span = a.last - a.first
        edges = [a.first + span * i // a.parts for i in range(a.parts + 1)]
        parts = [out / f"part-{tag}-{kind}-{i}.mp4" for i in range(a.parts)]
        env = dict(os.environ, TRAILER_FORMAT=kind)

        def photograph(i):
            subprocess.run(["node", str(HERE / "comp" / "render.js"), a.lang, str(WORK),
                            str(parts[i]), str(edges[i]), str(edges[i + 1])], check=True, env=env)

        with concurrent.futures.ThreadPoolExecutor(a.parts) as pool:
            list(pool.map(photograph, range(a.parts)))
        listing = out / f"parts-{tag}-{kind}.txt"
        listing.write_text("".join(f"file '{x}'\n" for x in parts))

        # The sound (the cut is the same whatever the format).
        if not mixed:
            subprocess.run([sys.executable, str(HERE / "mix.py"), str(parts[0]) + ".edl.json",
                            str(wav)], check=True)
            mixed = True

        # Together: a little grain over everything, so the game's pictures
        # and the titles are one film.
        final = out / f"snook-legend-trailer-{tag}-{name}.mp4"
        subprocess.run(
            ["ffmpeg", "-y", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i", str(listing),
             "-ss", f"{a.first / 30:.4f}", "-i", str(wav),
             "-vf", "noise=alls=3:allf=t+u,format=yuv420p",
             "-c:v", "libx264", "-preset", "slow", "-crf", crf, "-profile:v", "high",
             "-level", "4.2", "-bf", "2", "-g", "15", "-keyint_min", "15", "-sc_threshold", "0",
             "-flags", "+cgop", "-pix_fmt", "yuv420p", "-color_primaries", "bt709",
             "-color_trc", "bt709", "-colorspace", "bt709", "-movflags", "+faststart",
             "-c:a", "aac", "-b:a", sound, "-ar", "48000", "-shortest", str(final)], check=True)
        for x in parts:
            x.unlink(missing_ok=True)
        print(final, flush=True)


if __name__ == "__main__":
    main()
