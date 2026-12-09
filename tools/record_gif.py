#!/usr/bin/env python3
"""Record nomnum's autoplay mode as an animated GIF.

Usage: tools/record_gif.py [--seed N] [--mode M] [--level L] [--cols 100]
           [--rows 32] [--secs 18] [--fps 10] [--skip 0] [--scale 1.0]
           [--out docs/nomnum.gif]

Runs the release build with --mute --autoplay in a private tmux server, with
config and data in a temp dir, captures the pane at a fixed rate, renders each
capture with ansi2png.render, merges identical neighbours and saves a looping
GIF. The same seed and size give the same frames. Needs tmux and PIL.
"""

import argparse
import os
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ansi2png  # noqa: E402
from PIL import Image  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def main():
    a = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    a.add_argument("--cols", type=int, default=100)
    a.add_argument("--rows", type=int, default=32)
    a.add_argument("--seed", type=int, default=1)
    a.add_argument("--mode")
    a.add_argument("--level", type=int)
    a.add_argument("--secs", type=float, default=18)
    a.add_argument("--fps", type=float, default=10)
    a.add_argument("--scale", type=float, default=1.0)
    a.add_argument("--skip", type=float, default=0, help="seconds to drop at the start")
    a.add_argument("--out", default=os.path.join(ROOT, "docs", "nomnum.gif"))
    a.add_argument("--bin", default=os.path.join(ROOT, "target", "release", "nomnum"))
    o = a.parse_args()

    sock = "nomnum-gif-%d" % os.getpid()
    tmux = ["tmux", "-L", sock]
    cmd = [o.bin, "--mute", "--autoplay", "--seed", str(o.seed)]
    if o.mode:
        cmd += ["--mode", o.mode]
    if o.level:
        cmd += ["--level", str(o.level)]
    frames = []  # [image, duration ms]
    with tempfile.TemporaryDirectory() as tmp:
        env = dict(os.environ, XDG_CONFIG_HOME=tmp + "/c", XDG_DATA_HOME=tmp + "/d",
                   TERM="xterm-256color", COLORTERM="truecolor")
        try:
            subprocess.run(tmux + ["new-session", "-d", "-s", "g", "-x", str(o.cols),
                                   "-y", str(o.rows)] + cmd, env=env, check=True)
            subprocess.run(tmux + ["set", "-g", "status", "off"], check=True)
            step = 1.0 / o.fps
            t0 = time.time()
            n = 0
            while n * step < o.skip + o.secs:
                time.sleep(max(0, t0 + n * step - time.time()))
                n += 1
                if n * step <= o.skip:
                    continue
                cap = subprocess.run(tmux + ["capture-pane", "-e", "-p", "-t", "g"],
                                     capture_output=True, text=True)
                if cap.returncode:
                    break
                img = ansi2png.render(cap.stdout, o.cols, o.rows)
                if o.scale != 1:
                    img = img.resize((round(img.width * o.scale), round(img.height * o.scale)),
                                     Image.BOX)
                ms = round(step * 1000)
                if frames and frames[-1][0].tobytes() == img.tobytes():
                    frames[-1][1] += ms
                else:
                    frames.append([img, ms])
        finally:
            subprocess.run(tmux + ["kill-server"], stderr=subprocess.DEVNULL)
    if not frames:
        sys.exit("no frames captured")
    # One shared palette (from a montage of sample frames) keeps pixels that
    # do not change identical from frame to frame, so PIL stores only the
    # changed region of each frame.
    w, h = frames[0][0].size
    sample = frames[:: max(1, len(frames) // 12)]
    sheet = Image.new("RGB", (w, h * len(sample)))
    for i, f in enumerate(sample):
        sheet.paste(f[0], (0, i * h))
    base = sheet.quantize(255, method=Image.MEDIANCUT, dither=Image.NONE)
    pal = [f[0].quantize(palette=base, dither=Image.NONE) for f in frames]
    pal[0].save(o.out, save_all=True, append_images=pal[1:], duration=[f[1] for f in frames],
                loop=0, optimize=True, disposal=1)
    print("%s: %d frames, %.1f KB" % (o.out, len(frames), os.path.getsize(o.out) / 1024))


if __name__ == "__main__":
    main()
