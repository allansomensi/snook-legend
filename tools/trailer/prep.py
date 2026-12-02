#!/usr/bin/env python3
"""Gets everything the trailer's stage shows ready in the work directory:
each shot as graded pictures (frames/<shot>/00001.jpg…), the stills of the
game's screens (stills/<lang>/), and the list of it all (manifest.js).

    python3 tools/trailer/prep.py            # what isn't there yet
    python3 tools/trailer/prep.py --again draw jump

The work directory is $TRAILER_WORK (shots.py films into its film/).
"""

import json
import os
import pathlib
import shutil
import subprocess
import sys

WORK = pathlib.Path(os.environ.get("TRAILER_WORK", "/tmp/snook-trailer"))

# The grade of the filmed shots: a little glow round what is brightest,
# deeper contrast, the shadows a touch cool and the lights warm, darker
# corners. (Ultra's own finish is in the pictures already; the High preset's
# shots get a stronger hand.)
GRADE = (
    "format=gbrp,split=2[a][b];"
    "[b]curves=all='0/0 0.72/0 1/1',gblur=sigma=22[glow];"
    "[a][glow]blend=all_mode=screen:all_opacity={glow},"
    "eq=contrast={contrast}:saturation={sat}:gamma={gamma},"
    "colorbalance=rs=-0.025:bs=0.035:rh=0.03:bh=-0.03,"
    "vignette=angle=PI/{vig},format=yuvj444p"
)
ULTRA = dict(glow=0.22, contrast=1.06, sat=1.08, gamma=1.0, vig=5.5)
HIGH = dict(glow=0.30, contrast=1.14, sat=1.16, gamma=0.96, vig=4.6)


def run(*cmd):
    subprocess.run(list(cmd), check=True)


def count(d):
    return len(list(d.glob("*.jpg")))


def shot_frames(name, again=False, grade=True):
    src = WORK / "film" / f"{name}.mp4"
    dest = WORK / "frames" / name
    if not src.exists():
        return None
    if dest.exists() and (again or src.stat().st_mtime > dest.stat().st_mtime):
        shutil.rmtree(dest)
    if not dest.exists():
        tmp = dest.with_name(dest.name + ".tmp")
        shutil.rmtree(tmp, ignore_errors=True)
        tmp.mkdir(parents=True)
        quick = name.startswith(("hall_", "c_"))
        vf = GRADE.format(**(HIGH if quick else ULTRA)) if grade else "format=yuvj444p"
        run("ffmpeg", "-y", "-loglevel", "error", "-i", str(src), "-filter_complex", vf,
            "-q:v", "2", "-start_number", "1", str(tmp / "%05d.jpg"))
        tmp.rename(dest)
    return count(dest)


def heard(wav):
    """When things are heard in a shot (s into its video): each sound that
    stands out, a while after the last. In very slow motion this is the
    only exact word on when a contact is seen: the takes' logs note a
    sound to 1/60 s of the game's time, which is many frames there."""
    import numpy as np
    import soundfile as sf
    x, rate = sf.read(str(wav), dtype="float32", always_2d=True)
    x = np.abs(x).max(axis=1)
    if not len(x) or x.max() < 1e-3:
        return []
    out, last = [], -1.0
    for i in np.flatnonzero(x > 0.2 * x.max()):
        t = i / rate
        if t - last > 0.15:
            out.append(round(t, 3))
        last = t
    return out


def main():
    args = sys.argv[1:]
    again = set(args[1:]) if args[:1] == ["--again"] else set()
    manifest = {}
    for src in sorted((WORK / "film").glob("*.mp4")):
        name = src.stem
        if name.endswith(".part"):
            continue
        try:
            n = shot_frames(name, name in again)
        except subprocess.CalledProcessError:
            continue
        entry = {"frames": n}
        meta = src.with_suffix(".json")
        if meta.exists():
            entry.update(json.loads(meta.read_text()))
        if src.with_suffix(".wav").exists():
            entry["sounds"] = heard(src.with_suffix(".wav"))
        manifest[name] = entry
    # The game filmed as a player sees it (tools/trailer/ui.py): as it is.
    for src in sorted((WORK / "ui").glob("*.mp4")) if (WORK / "ui").exists() else []:
        name = src.stem
        dest = WORK / "frames" / name
        if dest.exists() and (name in again or src.stat().st_mtime > dest.stat().st_mtime):
            shutil.rmtree(dest)
        if not dest.exists():
            tmp = dest.with_name(dest.name + ".tmp")
            shutil.rmtree(tmp, ignore_errors=True)
            tmp.mkdir(parents=True)
            try:
                run("ffmpeg", "-y", "-loglevel", "error", "-i", str(src), "-vf", "format=yuvj444p",
                    "-q:v", "2", "-start_number", "1", str(tmp / "%05d.jpg"))
            except subprocess.CalledProcessError:
                # (Still being filmed.)
                shutil.rmtree(tmp, ignore_errors=True)
                continue
            tmp.rename(dest)
        manifest[name] = {"frames": count(dest)}
    (WORK / "manifest.js").write_text("window.MANIFEST = " + json.dumps(manifest, indent=1) + ";\n")
    print(f"{len(manifest)} shots; {sum(v['frames'] or 0 for v in manifest.values())} frames")


if __name__ == "__main__":
    main()
