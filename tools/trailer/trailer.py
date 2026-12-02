#!/usr/bin/env python3
"""The trailer, from what was filmed to the finished video.

    python3 tools/trailer/trailer.py --lang pt-BR --out /tmp/trailer

1. `prep.py` grades the shots and lays them out as pictures.
2. `comp/render.js` photographs the stage (the cut and the titles,
   comp/stage.js), in several parts at once.
3. `mix.py` mixes the sound.
4. ffmpeg joins it all, with a little grain over the whole picture, as
   H.264 (1920x1080, 30 frames a second) and AAC.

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


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--lang", default="en", help="en or pt-BR")
    p.add_argument("--out", default="trailer")
    p.add_argument("--parts", type=int, default=4, help="how many parts are photographed at once")
    p.add_argument("--from", dest="first", type=int, default=0)
    p.add_argument("--to", dest="last", type=int, default=FRAMES)
    p.add_argument("--no-prep", action="store_true")
    p.add_argument("--crf", default="16")
    a = p.parse_args()
    out = pathlib.Path(a.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    tag = a.lang.split("-")[0].lower()
    if not a.no_prep:
        subprocess.run([sys.executable, str(HERE / "prep.py")], check=True)

    # The picture, in parts.
    span = a.last - a.first
    edges = [a.first + span * i // a.parts for i in range(a.parts + 1)]
    parts = [out / f"part-{tag}-{i}.mp4" for i in range(a.parts)]

    def photograph(i):
        subprocess.run(["node", str(HERE / "comp" / "render.js"), a.lang, str(WORK), str(parts[i]),
                        str(edges[i]), str(edges[i + 1])], check=True)

    with concurrent.futures.ThreadPoolExecutor(a.parts) as pool:
        list(pool.map(photograph, range(a.parts)))
    listing = out / f"parts-{tag}.txt"
    listing.write_text("".join(f"file '{x}'\n" for x in parts))

    # The sound.
    wav = out / f"sound-{tag}.wav"
    subprocess.run([sys.executable, str(HERE / "mix.py"), str(parts[0]) + ".edl.json", str(wav)],
                   check=True)

    # Together: a little grain over everything, so the game's pictures
    # and the titles are one film.
    final = out / f"snook-legend-trailer-{tag}.mp4"
    start = a.first / 30
    subprocess.run(
        ["ffmpeg", "-y", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i", str(listing),
         "-ss", f"{start:.4f}", "-i", str(wav),
         "-vf", "noise=alls=5:allf=t+u,format=yuv420p",
         "-c:v", "libx264", "-preset", "slow", "-crf", a.crf, "-profile:v", "high", "-level", "4.2",
         "-bf", "2", "-g", "60", "-pix_fmt", "yuv420p", "-color_primaries", "bt709", "-color_trc",
         "bt709", "-colorspace", "bt709", "-movflags", "+faststart",
         "-c:a", "aac", "-b:a", "256k", "-ar", "48000", "-shortest", str(final)], check=True)
    print(final)


if __name__ == "__main__":
    main()
