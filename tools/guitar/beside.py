"""Prepares what somebody really played, to hear it beside our recorded guitar.

    pip install numpy soundfile
    python3 -I tools/guitar/beside.py folder out

`folder` has pairs of direct signal and MIDI whose names end with the same number, as the
music of the Guitar-TECHS collection (CC BY 4.0): `...directinput_01.wav` and `...midi_01.mid`.
`out` is left with what `crates/prodigee-core/tests/beside.rs` reads. All that our guitar adds
by itself (vibrato, looseness, strums) is taken away: here only the notes of the player speak."""
import glob, json, os, re, struct, sys
import numpy as np
import soundfile as sf

GUITAR = dict(vib=0, loose=0, under=0, scratch=0, ties='off', strum=0, person=0)


def notes_of(path):
    """(start, end, key, velocity from 0 to 127, channel), in seconds."""
    d = open(path, 'rb').read()
    div, at, notes, tempos = struct.unpack('>H', d[12:14])[0], 14, [], [(0, 500000)]
    while at < len(d):
        n = struct.unpack('>I', d[at + 4:at + 8])[0]
        t, at, i, time, status, on = d[at + 8:at + 8 + n], at + 8 + n, 0, 0, 0, {}

        def number():
            nonlocal i
            v = 0
            while True:
                b = t[i]
                i += 1
                v = v << 7 | b & 127
                if b < 128:
                    return v

        while i < len(t):
            time += number()
            if t[i] & 128:
                status = t[i]
                i += 1
            if status == 255:
                kind = t[i]
                i += 1
                size = number()
                if kind == 0x51:
                    tempos.append((time, int.from_bytes(t[i:i + 3], 'big')))
                i += size
            elif status >= 240:
                i += number()
            else:
                a = t[i]
                i += 1
                v = 0
                if status & 240 not in (0xC0, 0xD0):
                    v = t[i]
                    i += 1
                who = status & 15, a
                if status & 240 == 0x90 and v:
                    on.setdefault(who, []).append((time, v))
                elif status & 240 in (0x80, 0x90) and on.get(who):
                    start, force = on[who].pop(0)
                    notes.append((start, time, a, force, who[0]))
    tempos.sort()

    def seconds(x):
        s, p, q = 0, 0, 500000
        for a, b in tempos:
            if a >= x:
                break
            s += (a - p) * q / 1e6 / div
            p, q = a, b
        return s + (x - p) * q / 1e6 / div

    return sorted((seconds(a), seconds(b), *rest) for a, b, *rest in notes)


def main(folder, out):
    os.makedirs(out, exist_ok=True)
    sounds = {re.search(r'(\d+)\.wav$', f)[1]: f for f in glob.glob(folder + '/*directinput_*.wav') if re.search(r'(\d+)\.wav$', f)}
    for f in sorted(glob.glob(folder + '/*.mid')):
        name = re.search(r'(\d+)\.mid$', f)
        if not name or name[1] not in sounds:
            continue
        name = name[1]
        x, sr = sf.read(sounds[name], always_2d=True)
        # both sides are the same jack
        x = x[:, 0] / np.abs(x[:, 0]).max() * 0.5
        # very short and very weak ones are mistakes of who wrote them down
        notes = [n for n in notes_of(f) if n[1] - n[0] > 0.05 or n[3] > 20]
        notes = [[round(a, 4), k, round(max(b - a, 0.05), 4), round(0.35 + 0.6 * v / 127, 3)] for a, b, k, v, _ in notes]
        # the MIDI of some pieces ends after their sound
        long = max(len(x) / sr, max(n[0] + n[2] for n in notes))
        json.dump(dict(len=long, guitar=GUITAR, notes=notes), open(f'{out}/{name}.json', 'w'))
        sf.write(f'{out}/{name}.di.wav', np.stack([x, x], 1), sr, subtype='PCM_24')
        print(f'{name}: {len(notes)} notes, {len(x) / sr:.0f} s')


if __name__ == '__main__':
    main(*sys.argv[1:3])
