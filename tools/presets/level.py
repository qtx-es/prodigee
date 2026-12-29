#!/usr/bin/env python3
"""Puts the written presets at the level of the others.

    cargo test --release -p prodigee-core --test presets -- --ignored --nocapture > loud.txt
    python3 tools/presets/level.py loud.txt

Only those that are more than 3 dB away are touched, and only their `level`. An
effect is not moved more than 6 dB: a filter that leaves little is to be quiet.
"""
import glob, os, re, sys

here = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../crates/prodigee-core/presets")
# their level is what they are for
ALONE = {"gain", "stereo", "channel", "output", "eq", "equalizer"}
EFFECTS = set()
kind = ""
for line in open(here + "/effects.txt"):
    if line.startswith("# "):
        EFFECTS.add(line[2:].strip())
far = {}
for line in open(sys.argv[1]):
    c = line.rstrip("\n").split("\t")
    if len(c) == 6 and c[2] not in ("-inf", "NaN"):
        far[c[0], c[1]] = tuple(map(float, c[2:]))
moved = 0
for f in sorted(glob.glob(here + "/*.txt")):
    kind, out = "", []
    for line in open(f).read().split("\n"):
        if line.startswith("# "):
            kind = line[2:]
        elif ":" in line and not line.startswith("=") and kind not in ALONE:
            name, params = line.split(":", 1)
            d, low, high, own = far.get((kind, name), (0, 0, 0, 0))
            # what is silent waits for something: a sample, or a voice
            if 3 < abs(d) < 30:
                m = re.search(r" level=(-?[\d.]+)", params)
                now = float(m[1]) if m else own
                step = max(-6, min(6, -d)) if kind in EFFECTS else -d
                new = round(min(max(now + step, low), high), 1)
                params = re.sub(r" level=-?[\d.]+", "", params) + (f" level={new:g}" if new != own else "")
                line = name + ":" + params
                moved += 1
                left = d + new - now
                if abs(left) > 4:
                    print(f"still {left:.1f} dB away: {kind} / {name}")
        out.append(line)
    open(f, "w").write("\n".join(out))
print(moved, "moved")
