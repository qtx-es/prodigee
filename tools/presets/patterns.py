#!/usr/bin/env python3
"""Writes `presets/notes.txt`: the presets of the modules that play notes. The
rhythms are drawn here with a character for each sixteenth, and there they are
numbers. x is a hit, X a hard one, o a soft one, r a hit with a flam, . nothing.

    python3 tools/presets/patterns.py
"""
import os

out = []
def kind(name): out.append("# " + name)
def group(name): out.append("= " + name)
def add(name, params): out.append(f"{name}: {params}".rstrip())
def bits(row, chars): return sum(1 << i for i, c in enumerate(row.replace(" ", "")) if c in chars)

ROWS = dict(kick=1, snare=2, clap=3, hat=4, open=5, tom=6, rim=7, crash=8)
def beat(name, *bars, **more):
    p = [f"{k}={v}" for k, v in more.items()]
    if len(bars) > 1: p.append(f"chain={len(bars)}")
    for letter, bar in zip("abcdefgh", bars):
        for row, n in ROWS.items():
            line = bar.get(row, "")
            assert len(line.replace(" ", "")) in (0, more.get("length", 16)), (name, row, line)
            for key, chars in dict(hit="xr", hard="X", soft="o", flam="r").items():
                own = {"a1_hit": 4369, "a2_hard": 4112, "a4_hit": 21845}.get(f"{letter}{n}_{key}", 0)
                b = bits(line, chars)
                if b != own: p.append(f"{letter}{n}_{key}={b}")
    add(name, " ".join(p))

kind("beat")
group("House")
beat("Deep house", dict(kick="X...X...X...X...", clap="....x.......x...", hat="o.o.o.o.o.o.o.o.", open="..x...x...x...x.", rim=".......o..o....."), shuffle=0.2)
beat("Garage, two steps", dict(kick="X.........x.....", snare="....X.......X...", hat="x.ox.ox.x.ox.ox.", rim=".......x.......o", open="......x........."), shuffle=0.45)
beat("Disco", dict(kick="X...X...X...X...", snare="....X.......X...", hat="x.o.x.o.x.o.x.o.", open="..X...X...X...X."))
beat("Jackin", dict(kick="X...X...X...X..x", clap="....X..o....X...", hat="oxoxoxoxoxoxoxox", open="..x...x...x...x.", tom="...........x..x."), shuffle=0.25)
beat("Afro circle", dict(kick="X...X...X...X...", rim="x..x..x...x.x...", tom="..o...x..o....x.", hat="o.xoo.xoo.xoo.xo", clap="............x..."), shuffle=0.15)
group("Techno")
beat("Warehouse floor", dict(kick="X...X...X...X...", hat="..x...x...x...x.", clap="............x...", rim="...o..o....o..o."))
beat("Hypnosis", dict(kick="X...X...X...X...", hat="oooooooooooooooo", rim="x..x..x..x..x..x", open="..x...x...x...x."))
beat("Broken techno", dict(kick="X..x..X...x..X..", snare="....x.......x...", hat="x.x.x.x.x.x.x.x.", rim=".o....o..o.....o"))
beat("Rolling", dict(kick="X.ooX.ooX.ooX.oo", hat="..x...x...x...x.", clap="....x.......x...", open="..............x."))
group("Hip hop")
beat("Head nod", dict(kick="X......x..x.....", snare="....X.......X...", hat="x.x.x.x.x.x.x.x."), dict(kick="X......x..x..x..", snare="....X.......X..o", hat="x.x.x.x.x.x.x...", open="..............x."), shuffle=0.4)
beat("Lazy Sunday", dict(kick="X..x......x.....", snare="....X.......X...", hat="x...x..ox...x..o", rim="..........o....."), shuffle=0.5)
beat("Trap, slow", dict(kick="X.......x.x.....", clap="........X.......", hat="x.x.x.xxx.x.xxxx", open="..............x."))
beat("Trap, rolls", dict(kick="X..x......x..x..", clap="........X.......", hat="xoxoxoxxxxxoxoxr", rim="......o........."), dict(kick="X......x..x.....", clap="........X......x", hat="xoxoxxxxxoxoxxxx", open="......x........."))
beat("Drill", dict(kick="X......x...x....", snare="......x.......X.", hat="x..x..x.x..x..x.", rim="..........o....."))
beat("West side", dict(kick="X.....x.x.......", clap="....X.......X...", hat="x.x.x.x.x.x.x.x.", rim="...o......o....."), shuffle=0.2)
group("Rock")
beat("Four and eight", dict(kick="X.......X.x.....", snare="....X.......X...", hat="x.x.x.x.x.x.x.x."))
beat("Verse and fill", dict(kick="X.......x.x.....", snare="....X.......X...", hat="x.x.x.x.x.x.x.x.", crash="x..............."), dict(kick="X.......x.x.....", snare="....X.......X...", hat="x.x.x.x.x.x.x.x."), dict(kick="X.......x.x.....", snare="....X.......X...", hat="x.x.x.x.x.x.x.x."), dict(kick="X.......x.......", snare="....X...x.xxXxXX", hat="x.x.x.x.........", tom="..........oo...."))
beat("Punk", dict(kick="X.....x.X.....x.", snare="..X...X...X...X.", hat="x.x.x.x.x.x.x.x."))
beat("Half time, heavy", dict(kick="X..x..x.......x.", snare="........X.......", crash="x...x...x...x..."))
beat("Shuffle", dict(kick="X.....x.X.....x.", snare="....X.......X...", hat="x..xx..xx..xx..x"), shuffle=0.6)
beat("Two feet, fast", dict(kick="XoXoXoXoXoXoXoXo", snare="....X.......X...", crash="x...x...x...x..."))
group("Funk and soul")
beat("On the one", dict(kick="X.x.......x..x..", snare="....X..o.o..X..o", hat="xoxoxoxoxoxoxoxo", open=".......x........"), shuffle=0.12)
beat("Ghost town", dict(kick="X......x..x.....", snare=".o..X.o..o.oX.o.", hat="x.x.x.x.x.x.x.x."), shuffle=0.2)
beat("Slow soul", dict(kick="X......xx.......", rim="....X.......X...", hat="x.x.x.x.x.x.x.x."), shuffle=0.3)
beat("Linear", dict(kick="X..x......x..x..", snare="....X..o....X..o", hat=".xx..xx.xx.x..x."))
group("Broken")
beat("Jungle", dict(kick="X.x.......x.....", snare="....X..o.o..X..o", hat="x.x.x.x.x.x.x.x."), dict(kick="X.x.......x.....", snare="....X..o.oX...X.", hat="x.x.x.x.x.x.x.x.", crash="..........x....."))
beat("Two steps, fast", dict(kick="X.........x.....", snare="....X.......X...", hat="x.xox.xox.xox.xo"))
beat("Halftime, 170", dict(kick="X.....x...x.....", snare="........X.......", hat="x.xxx.xxx.xxx.xx", rim="...o......o..o.."))
beat("Broken beat", dict(kick="X..x...x..x.....", snare="....X..o.x..X...", hat="x.xx.xx.x.xx.xx.", open="......x........."), shuffle=0.3)
group("Of the world")
beat("Reggaeton, hard", dict(kick="X...X...X...X...", snare="...x..x....x..x.", hat="x.x.x.x.x.x.x.x.", clap="......x.......x."))
beat("One drop", dict(kick="........X.......", rim="........x.......", hat="x.o.x.o.x.o.x.o."), shuffle=0.35)
beat("Steppers", dict(kick="X...X...X...X...", rim="....x..o....x...", hat="..x...x...x...x."))
beat("Samba", dict(kick="x..oX..ox..oX..o", rim="x.x..x.x.x.x..x.", hat="oxxooxxooxxooxxo", tom="........X......."))
beat("Cumbia", dict(kick="X.......X.......", rim="x.oxx.oxx.oxx.ox", hat="..x...x...x...x.", tom="......x.......xx"))
beat("Rumba flamenca", dict(kick="X.....x...x.....", clap="x..x..x...x.x...", rim="..o.o...o.o...o.", hat="x.xxx.xxx.xxx.xx"))
beat("Son", dict(rim="x..x..x...x.x...", kick="......x.....x...", hat="x.xxx.xxx.xxx.xx", tom="....o.......o.xx"))
group("In other bars")
beat("In three", dict(kick="X...........", snare="....x...x...", hat="x.x.x.x.x.x."), length=12)
beat("In five", dict(kick="X.....x...", snare="....X...X.", hat="x.x.x.x.x."), length=10)
beat("In seven", dict(kick="X.....x.......", snare="....X.....X...", hat="x.x.x.x.x.x.x."), length=14)
beat("Slow blues, in twelve", dict(kick="X.....x.....", snare="...X.....X..", hat="xxxxxxxxxxxx"), length=12, rate="1/8T")

# lines: a note for each step in semitones, - is a silence, ~ goes on from the one before
def steps(name, notes, accents="", **more):
    cells = notes.split()
    p = [f"{k}={v}" for k, v in more.items()]
    if len(cells) != 16: p.append(f"length={len(cells)}")
    for i, c in enumerate(cells, 1):
        if c == "-": p.append(f"a_v{i}=0"); continue
        slide, n = c.endswith("~"), int(c.rstrip("~"))
        if n: p.append(f"a_n{i}={n}")
        v = {"X": 1, "o": 0.45}.get(accents[i - 1] if i <= len(accents) else "", 0.8)
        if v != 0.8: p.append(f"a_v{i}={v}")
        if slide: p.append(f"a_t{i}=on")
    add(name, " ".join(p))

kind("steps")
group("Basses")
steps("Acid two", "0 0 12~ 0 3 - 0 10~ 12 - 0 0 -2~ 0 7 0", "X..oX.......X..o", root=36)
steps("Acid, half asleep", "0 - - 12~ 0 - 1~ 0 - - 0 - 10~ 12 - -", "X.......o...X...", root=36, gate=0.6)
steps("Sixteenths", "0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0", "X.o.X.o.X.o.X.o.", root=36, gate=0.45)
steps("Root and fifth", "0 - - - 7 - 0 - 0 - - - 7 - 10 -", "X...............", root=36, gate=0.8)
steps("Rolling triplets", "0 0 0 0 0 0 0 0 12 0 0 7", "X..X..X..X..", root=36, rate="1/16T", gate=0.5)
steps("Electro line", "0 - 0 12 - 0 - 3 0 - 0 10 - 12 - 7", "X..X....X..X....", root=36, gate=0.4)
steps("Funk line", "0 - - 0 - 10 12 - - 0 - 3 4 - 7 -", "X.....X.....X...", root=36, gate=0.45)
steps("Low and dark", "0 - - - - - 1 - 0 - - - - - -2 -", "X.......X.......", root=33, gate=1)
group("Lines")
steps("Major stairs", "0 4 7 12 16 12 7 4 0 4 7 12 16 19 16 12", "X...X...X...X...", root=60)
steps("Three against four", "0 7 12", "X.o", root=60)
steps("Five steps", "0 3 7 10 14", "X.o.o", root=60)
steps("Seven steps", "0 7 5 3 10 7 2", "X..X.o.", root=60)
steps("Question", "0 - 3 5 7 - 10 7 - - - - - - - -", "X...X...........", root=60, gate=0.7)
steps("Spanish", "0 1 4 5 7 5 4 1 0 1 4 7 8 7 4 1", "X...X...X...X...", root=64)
steps("Five notes, down", "12 10 7 5 3 0 3 5 12 10 7 5 3 0 -2 0", "X..o..X.X..o..X.", root=60)
steps("Pulse of glass", "0 12 0 12 7 12 0 12 3 12 0 12 10 12 7 12", "XoXoXoXoXoXoXoXo", root=60, gate=0.35)
steps("Siren", "0 6 0 6 0 6 0 6", "X.X.X.X.", root=60, rate="1/8", gate=1, smooth=0.6)
steps("Anywhere", "0 3 5 7 10 12 15 17", "X.o.X.o.", root=60, order="random")

# chords: degrees of the scale, from 1
def stacked(name, cells, **more):
    p = [f"{k}={v}" for k, v in more.items()]
    own = {1: 21, 4: 21, 7: 42, 9: 42, 12: 84, 15: 84}
    for i in range(1, 17):
        notes, long = cells.get(i, ([], 1))
        mask = sum(1 << (n - 1) for n in notes)
        if mask != own.get(i, 0): p.append(f"a_s{i}={mask}")
        if long != 1: p.append(f"a_l{i}={long}")
    add(name, " ".join(p))

kind("stacked")
group("Steps")
i_, iii, iv, v, vi, vii = [1, 3, 5], [3, 5, 7], [4, 6, 8], [5, 7, 9], [6, 8, 10], [7, 9, 11]
stacked("Off beats", {n: (i_, 1) for n in (3, 7, 11, 15)}, gate=0.6)
stacked("Slow four", {1: (i_, 4), 5: (vi, 4), 9: (iv, 4), 13: (v, 4)}, gate=0.95, strum=10)
stacked("Organ of the house", {1: (i_, 1), 4: (i_, 1), 7: (i_, 1), 11: (iv, 1), 14: (iv, 1)}, scale="minor", gate=0.6)
stacked("Two chords and air", {1: ([1, 3, 5, 7], 6), 9: ([4, 6, 8, 10], 6)}, scale="dorian", gate=0.95, strum=18)
stacked("Broken by hand", {n: ([d], 2) for n, d in zip(range(1, 17), [1, 5, 8, 10, 8, 5, 6, 10, 12, 10, 8, 6, 5, 9, 11, 9])}, gate=0.9)
stacked("Tresillo", {1: (i_, 2), 4: (i_, 2), 7: (vi, 2), 9: (iv, 2), 12: (iv, 2), 15: (v, 2)}, scale="minor", gate=0.7)
stacked("Bass and answer", {1: ([1], 2), 4: ([5, 8, 10], 1), 6: ([5, 8, 10], 1), 9: ([4], 2), 12: ([6, 8, 11], 1), 14: ([6, 8, 11], 1)}, scale="minor", low=48, gate=0.7)
stacked("Trance gate", {n: ([1, 3, 5, 8], 1) for n in (1, 2, 4, 5, 7, 8, 10, 11, 13, 14, 16)}, scale="minor", gate=0.4)
stacked("Hymn", {1: ([1, 5, 8, 10], 4), 5: ([4, 6, 8, 11], 4), 9: ([5, 7, 9, 12], 4), 13: ([1, 5, 8, 10], 4)}, gate=1, low=48)
stacked("Only fifths", {1: ([1, 5], 3), 4: ([1, 5], 3), 7: ([7, 11], 2), 9: ([6, 10], 3), 12: ([6, 10], 3), 15: ([5, 9], 2)}, scale="minor", low=48, gate=0.9)

def lanes(name, n=None, v=None, g=None, c=None, **more):
    p = [f"{k}={x}" for k, x in more.items()]
    for key, row, own in (("n", n, 0), ("v", v, 0.8), ("g", g, 0.6), ("c", c, 1)):
        if row:
            p.append(f"{key}_len={len(row)}")
            p += [f"{key}{i}={x}" for i, x in enumerate(row, 1) if x != own]
    add(name, " ".join(p))

kind("lanes")
group("Lanes")
lanes("Three, five and seven", [0, 7, 12], [1, 0.4, 0.7, 0.4, 0.6], [0.3, 0.3, 0.9, 0.3, 0.6, 0.3, 1.2])
lanes("Slow turn", [0, 5, 7, 12, 10], [1, 0.5, 0.6], [1.5, 0.5], rate="1/8")
lanes("Eleven", [0, 0, 12, 0, 7, 0, 0, 10, 0, 5, 3], [1, 0.5, 0.7, 0.5])
group("Lines")
lanes("Gallop", [0, 0, 12, 0], [1, 0, 0.7, 0.8], [0.4])
lanes("Octaves", [0, 12], [1, 0.6], [0.4])
lanes("Bass, one of three", [0, 0, 0, 12, 0, 0, -2, 0], [1, 0, 0, 0.9, 0, 0, 0.9, 0], [0.8])
lanes("Falls", [12, 10, 7, 5, 3, 0], [1, 0.8, 0.7, 0.6, 0.5, 0.4], [0.5])
group("Chance")
lanes("One yes, one maybe", None, [1, 0.6], [0.5], [1, 0.4])
lanes("Mostly silence", [0, 7, 12, 5, 10], None, [1], [0.3, 0.15, 0.5, 0.2, 0.1, 0.4, 0.2])
lanes("Sparks", [0, 12, 24, 7, 19], [0.9, 0.5, 0.7], [0.25], [0.7, 0.4, 0.9, 0.3], rate="1/32")

HAND = """
# arp
= Simple
Down: order=down
Up and down, slow: order=up_down rate=1/8 octaves=2 gate=0.8
Three octaves: octaves=3 gate=0.5
Sixteenths in chords: order=chord gate=0.35
Thirty-seconds: rate=1/32 octaves=2 gate=0.5
As they were played: order=as_played gate=0.6
Each one twice: repeat=2 gate=0.4
Stays when you let go: hold=on octaves=2 order=up_down
Long and tied: rate=1/8 gate=1.5 octaves=2
With a shuffle: shuffle=0.5 octaves=2 gate=0.5
Dotted: rate=1/16. octaves=2 gate=0.6
= Rhythm
Gallop: order=chord length=4 gate=0.4 s2_on=off
Three, three, two: length=8 gate=0.6 octaves=2 s2_on=off s3_on=off s5_on=off s6_on=off s8_on=off s1_vel=1 s4_vel=1 s7_vel=1
Five in the air: length=5 octaves=2 gate=0.5 s1_vel=1 s3_on=off
Seven: length=7 octaves=2 gate=0.5 s1_vel=1 s4_on=off s5_vel=1
Last one climbs: length=8 gate=0.5 s8_move=12 s1_vel=1
Off the beat: length=4 order=chord gate=0.5 s1_on=off s2_on=off s4_on=off
= Pattern
Low and the rest: order=pattern length=4 rate=1/8 gate=0.7 s1_notes=1 s2_notes=2+3 s3_notes=1 s4_notes=2+3
Waltz: order=pattern length=6 rate=1/8 gate=0.8 s1_notes=1 s2_notes=none s3_notes=2+3 s4_notes=none s5_notes=2+3 s6_notes=none
Harp: order=pattern length=8 gate=2.5 s1_notes=1 s2_notes=2 s3_notes=3 s4_notes=4 s5_notes=1 s5_move=12 s6_notes=4 s7_notes=3 s8_notes=2
Old piano: order=pattern length=8 rate=1/8 gate=1 s1_notes=1 s2_notes=3 s3_notes=2 s4_notes=3 s5_notes=1 s6_notes=3 s7_notes=2 s8_notes=3
# chords
= Chords
Ninths: voices=5 open=on lead=on
Minor, close: scale=minor voices=3 lead=on
Minor ninths: scale=minor voices=5 open=on lead=on bass=on
Six voices: voices=6 open=on lead=on bass=on soften=0.3
First inversion: inversion=1
Second inversion: inversion=2
With an octave on top: top=on bass=on
Strummed up: strum=-30 voices=4 soften=0.2
Slow roll: strum=90 voices=5 open=on lead=on
With colour: voices=4 color=on lead=on
Altered: voices=4 alter=on lead=on scale=harmonic_minor
Jazz hand: scale=dorian voices=4 inversion=2 color=on lead=on soften=0.2
Lydian air: scale=lydian voices=5 open=on lead=on strum=20
Spanish: scale=spanish voices=4 bass=on strum=25
= Scale
Minor: chord=off scale=minor
Dorian: chord=off scale=dorian
Spanish line: chord=off scale=spanish
Major pentatonic: chord=off scale=major_pentatonic
Whole tones: chord=off scale=whole_tone
Harmonic minor: chord=off scale=harmonic_minor
What is wrong is silent: chord=off wrong=remove
# note_echo
= Echo
Eighths: sync=1/8 repeats=4
Triplets: sync=1/8T repeats=5
Long tail: sync=1/8. repeats=12 decay=0.85
Down in octaves: pitch=-12 repeats=3 sync=1/8
Fourths: pitch=5 repeats=4 sync=1/16 decay=0.8
Semitones that climb: pitch=1 repeats=8 sync=1/16 decay=0.9
It gets louder: decay=1.25 repeats=5 sync=1/16
Only the echo: dry=mute sync=1/8. repeats=3
Flam: sync=free time=28 repeats=1 decay=0.6
Roll: sync=1/32 repeats=7 decay=0.88
Quarters: sync=1/4 repeats=4 decay=0.6
# note_tool
= Notes
Octave up: octave=1
Two octaves down: octave=-2
A fifth up: transpose=7
Softer: vel_scale=0.7
Louder: vel_add=0.2
Half of the dynamics: vel_scale=0.5 vel_add=0.4
Long: length=at_least steps=4
All of a sixteenth: length=always steps=1
One at a time: limit=1
One, the lowest: limit=1 keep=the_lowest
Four at most: limit=4
Upper half: low=60
Lower half: high=59
# chance
= Human
Hardly: velocity=0.12 late=5 length=0.08
Tired: velocity=0.3 late=24 length=0.3
Machine with a cold: velocity=0.5
Slow fingers: late=30 velocity=0.15 length=0.15
= Chance
Half of them: play=0.5
Nearly all: play=0.85 velocity=0.2
Few and precious: play=0.25 velocity=0.4 length=0.4
Fifths and octaves: pitch=0.35 pitch_to=fifths_and_octaves velocity=0.2
An octave up, at times: pitch=0.2 pitch_to=octave_up velocity=0.2
Wrong notes: pitch=0.25 pitch_to=semitones pitch_range=2
Never the same twice: each=new_each_time play=0.7 pitch=0.2 pitch_to=octaves velocity=0.4 late=8
= Turns
The last of four: turns=4 t1=off t4=on
One of four: turns=4
Three of eight: turns=8 t4=on t7=on
All but the last of eight: turns=8 t2=on t3=on t4=on t5=on t6=on t7=on
# drummer
= Drums
Straight and plain: x=0.05 y=0.05 chaos=0 kick=0.4 snare=0.4 hat=0.45
Busy hats: x=0.2 y=0.3 hat=0.85 kick=0.45 snare=0.4 hat_ghost=0.3
Only kicks: x=0.1 y=0.5 kick=0.6 snare=0 hat=0.1
Slow and wide: x=0.6 y=0.7 rate=1/8 kick=0.45 snare=0.4 hat=0.5
Loose hands: x=0.5 y=0.4 chaos=0.45 kick=0.5 snare=0.5 hat=0.6 perc=0.3 snare_ghost=0.4
Broken glass: x=0.85 y=0.8 chaos=0.3 kick=0.55 snare=0.6 hat=0.7 perc=0.4
Jungle at dawn: x=0.75 y=0.35 chaos=0.2 kick=0.5 snare=0.6 hat=0.75 snare_ghost=0.5
Latin air: x=0.35 y=0.75 kick=0.4 snare=0.25 hat=0.6 perc=0.7 shuffle=0.15
Techno, with rims: x=0 y=0.6 kick=0.5 snare=0.1 hat=0.6 perc=0.5 chaos=0.05
Seven against it: x=0.3 y=0.5 length=14 kick=0.5 snare=0.45 hat=0.6
Shuffled: x=0.25 y=0.25 shuffle=0.5 kick=0.5 snare=0.45 hat=0.6
Full of ghosts: x=0.4 y=0.3 snare=0.4 snare_ghost=0.8 hat_ghost=0.4 kick=0.45 hat=0.5
Fill for ever: x=0.9 y=0.5 chaos=0.6 kick=0.7 snare=0.8 hat=0.8 perc=0.6
Heartbeat: x=0.05 y=0.9 kick=0.3 snare=0.05 hat=0.05 chaos=0
Another drummer: x=0.45 y=0.15 seed=77 chaos=0.25 kick=0.5 snare=0.5 hat=0.55 perc=0.25
# progress
= Progressions
Sunrise: scale=major mood=bright c1=IV c2=I c3=V c4=VI hand=each_beat
Pop of any summer: scale=major c1=VI c2=IV c3=I c4=V hand=eighths
Anthem: scale=major mood=epic c1=I c2=IV c3=VI c4=V c1_kind=sus_2 c2_kind=sus_2 hand=held open=on
Fifties: scale=major c1=I c2=VI c3=IV c4=V hand=bass_and_chord
Blues in twelve: many=8 scale=mixolydian c1=I c2=IV c3=I c4=I c5=IV c6=I c7=V c8=I c1_kind=seventh c2_kind=seventh c3_kind=seventh c4_kind=seventh c5_kind=seventh c6_kind=seventh c7_kind=seventh c8_kind=seventh c1_change=dominant c2_change=dominant c7_change=dominant hand=off_beat
Lament: scale=minor mood=dark c1=I c2=VII c3=VI c4=V c4_change=dominant hand=broken_down
Andalusian night: scale=spanish mood=tense c1=IV c2=III c3=II c4=I c4_change=major hand=stabs gate=0.6
Two chords, all night: many=2 scale=dorian c1=I c2=IV c1_kind=ninth c2_kind=ninth c1_long=8 c2_long=8 hand=off_beat
One chord: many=1 c1_long=16 c1_kind=ninth hand=slow_roll open=on
Trip at midnight: scale=minor mood=dark c1=I c2=IV c3=VI c4=V c1_kind=ninth c2_kind=seventh c3_kind=seventh c4_kind=seventh hand=slow_roll middle=57
Trance, at the top: scale=minor mood=epic c1=VI c2=VII c3=I c4=I hand=off_beat gate=0.5
Neo soul: scale=major c1=IV c2=III c3=II c4=I c1_kind=ninth c2_kind=seventh c3_kind=ninth c4_kind=ninth hand=stabs human=0.5 open=on
Film, last scene: scale=minor mood=epic c1=I c2=III c3=VII c4=IV c4_change=major c1_long=8 c2_long=8 c3_long=8 c4_long=8 open=on hand=held
Lullaby: scale=major mood=dreamy c1=I c2=V c3=IV c4=I c1_kind=sixth c3_kind=sixth hand=broken_up middle=67 vel=0.5
Waltz of the snow: scale=minor mood=dreamy c1=I c2=IV c3=VII c4=III c1_long=3 c2_long=3 c3_long=3 c4_long=3 hand=bass_and_chord
Fourths in the air: scale=dorian c1=I c2=II c3=IV c4=II c1_kind=sus_4 c2_kind=sus_4 c3_kind=sus_4 c4_kind=sus_4 hand=up_and_down
Power: scale=minor c1=I c2=VI c3=VII c4=I c1_kind=fifth c2_kind=fifth c3_kind=fifth c4_kind=fifth hand=eighths middle=48
Six chords: many=6 scale=major c1=I c2=III c3=VI c4=IV c5=II c6=V hand=broken_up
# low_line
= Lines
Sleeper: style=only_the_root gate=1 busy=0.2 jump=0 fill=never
Marching: style=eighths busy=1 gate=0.45 accent=0.6
Disco fever: style=octaves busy=1 gate=0.4 accent=0.6 fill=4_bars
Slap and run: style=funk busy=1 jump=0.4 gate=0.35 accent=0.9
Bubbles: style=acid busy=1 slide=0.5 jump=0.5 gate=0.4 scale=minor_pentatonic
Sub and silence: style=hip_hop busy=0.3 gate=1 slide=0.3 fill=8_bars
Old boom: style=hip_hop busy=0.6 shuffle=0.4 gate=0.7
Cuba: style=tumbao busy=0.6 gate=0.7 pass=0.3
Fast and broken: style=broken busy=0.8 jump=0.3 gate=0.5
Walks and laughs: style=walks shuffle=0.6 pass=0.9 jump=0.2 gate=0.85
Island: style=dub busy=0.6 gate=0.7 shuffle=0.3 scale=dorian
Iron horse: style=gallop busy=1 gate=0.4 accent=0.8 fill=2_bars
Trance: style=off_the_beat busy=1 gate=0.45 jump=0.2
Two octaves: style=octaves busy=0.5 jump=0.6 gate=0.6 pass=0.3
# four_minds
= Generators
Slow bells: scale=major_pentatonic m1_rate=1/2 m1_steps=5 m1_hits=3 m1_gate=3 m1_low=72 m2_rate=1/4. m2_steps=7 m2_hits=3 m2_gate=3 m2_low=84
Bass and shadow: scale=minor m1_rate=1/8 m1_steps=8 m1_hits=5 m1_low=36 m1_range=5 m1_again=8 m2_rate=1/16 m2_steps=16 m2_hits=6 m2_low=60 m2_again=16
One that repeats itself: m2_on=off m1_rate=1/16 m1_steps=16 m1_hits=9 m1_again=16 m1_way=far_apart scale=minor
Upward, always: m1_way=up m1_rate=1/16 m1_steps=8 m1_hits=8 m1_range=16 m2_on=off
Falling leaves: m1_way=down m1_rate=1/8 m1_range=16 m1_low=60 m1_chance=0.7 m2_way=down m2_rate=1/8T m2_chance=0.6 human=0.5
Fast and small: m1_rate=1/32 m1_steps=16 m1_hits=7 m1_range=3 m1_low=84 m1_vel=0.5 m2_rate=1/16 m2_steps=12 m2_hits=5 m2_range=3 scale=major_pentatonic
Three pulses: m1_rate=1/8 m1_steps=3 m1_hits=2 m2_rate=1/8 m2_steps=5 m2_hits=2 m3_on=on m3_rate=1/8 m3_steps=7 m3_hits=2 m3_low=48 m3_range=5
Blues that wanders: scale=blues m1_rate=1/8 m1_way=wanders shuffle=0.6 m1_steps=8 m1_hits=5 m2_on=off human=0.5
Spanish guitar alone: scale=spanish m1_rate=1/16 m1_way=up_and_down m1_steps=16 m1_hits=11 m1_low=52 m1_range=12 m2_on=off human=0.4
Whole tones: scale=whole_tone m1_rate=1/8 m1_steps=7 m1_hits=4 m1_way=wanders m2_rate=1/8 m2_steps=5 m2_hits=3 m2_way=up human=0.3
Nearly nothing: m1_rate=1/2 m1_steps=7 m1_hits=2 m1_gate=2 m1_chance=0.7 m2_on=off
# mutator
= Lines
Only the octaves: pitch=0 rest=0 more=0 twice=0 octave=0.8 vel=0.2 change=0.35
Only the silences: pitch=0 octave=0 more=0 twice=0 rest=0.8 change=0.35
Only the notes: pitch=0.9 octave=0 rest=0 more=0 twice=0 vel=0.2 change=0.35
More and more: more=0.9 twice=0.6 rest=0 change=0.5 back=8_turns
Less and less: rest=0.9 more=0 twice=0 change=0.5 back=8_turns
Blues hands: scale=blues change=0.35 pitch=0.7 twice=0.3 far=5
Five notes only: scale=minor_pentatonic change=0.4 pitch=0.8 far=5
Stutter: twice=1 pitch=0.1 octave=0 rest=0.1 change=0.4
Far away: far=14 pitch=1 octave=0.5 change=0.4
Slow river: long=4_bars change=0.2 back=16_turns
= Drums
Small fills: pitch=0 octave=0 rest=0 more=0.8 twice=0.4 vel=0.5 change=0.2 long=2_bars back=2_turns
Only the strength: pitch=0 octave=0 rest=0 more=0 twice=0 vel=1 change=0.7
Holes: pitch=0 octave=0 rest=0.7 more=0.1 twice=0.2 vel=0.4 change=0.25
"""
here = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../crates/prodigee-core/presets/notes.txt")
open(here, "w").write("\n".join(out) + "\n" + HAND.lstrip("\n"))
