"""What six people did with each note: the table that the rest of step 1 is made with.

    python -I tools/guitar/hand/prepare.py guitarset/notes guitarset/hex table.npz

GuitarSet (CC BY 4.0, https://zenodo.org/records/3371780): `notes` has its `.jams` and `hex` the
original sound, a side for each string. Written is what a score would have: the beat, rounded, the
length, rounded, the string and the fret. Played is what is measured: how late, how strong, how
out of tune, the vibrato and the stop. What could not be measured is NaN."""
import glob, json, os, sys
os.environ.setdefault('OPENBLAS_NUM_THREADS', '1')
from concurrent.futures import ProcessPoolExecutor
import numpy as np
import soundfile as sf

OPEN = np.array([40, 45, 50, 55, 59, 64])
# all of their notes were written this much late: issue 5 of the collection
# they were written after the blow, from 5 to 35 ms: only the blow is of use
LAG = .013
LATE = {'04_BN3-154-E_comp': .409, '04_Jazz1-200-B_comp': .309}
WRITTEN = ['piece', 'player', 'solo', 'string', 'fret', 'key', 'beat', 'length', 'tempo', 'chord', 'place', 'many', 'tied', 'grid']
PLAYED = ['late', 'strum', 'force', 'press', 'settle', 'depth', 'rate', 'begins', 'stop', 'falls']
db = lambda v: 20 * np.log10(np.abs(v) + 1e-7)


def grid_of(beats):
    """Which grid a piece is in: sixteenths or triplets, the one that leaves less over."""
    best = None
    for n in (4, 3):
        rest = beats * n - np.round(beats * n)
        shift = np.angle(np.exp(2j * np.pi * rest).mean()) / (2 * np.pi)
        rest = rest - shift
        rest -= np.round(rest)
        # measured in its own steps, so that a finer one does not win by being finer
        s = np.abs(rest).mean()
        if best is None or s < best[0]:
            best = s, n, shift / n
    return best


def vibrato(t, c):
    """Depth (cents, from the middle to one side), rate and when it begins."""
    if len(t) < 50 or t[-1] - t[0] < .35:
        return np.nan, np.nan, np.nan
    even = np.arange(t[0], t[-1], .0058)
    v = np.interp(even, t, c)
    slow = np.convolve(np.pad(v, 25, mode='edge'), np.ones(51) / 51, 'valid')
    v = (v - slow)[17:]  # the blow is not a vibrato
    at = even[17:] - t[0]
    f = np.arange(3.5, 8.6, .25)
    w = np.hanning(len(v))
    X = np.abs((v * w) @ np.exp(-2j * np.pi * np.outer(at, f))) / w.sum() * 2
    k = int(np.argmax(X))
    share = X[k] ** 2 / 2 / (np.average(v ** 2, weights=w) + 1e-9)
    if k in (0, len(f) - 1) or share < .35 or X[k] < 2.5:
        return 0.0, np.nan, np.nan
    move = np.abs(np.convolve(v * np.exp(-2j * np.pi * f[k] * at), np.ones(35) / 35, 'same')) * 2
    return float(X[k]), float(f[k]), float(at[np.argmax(move > X[k] * .5)])


def one(job):
    path, hexes, number = job
    name = os.path.basename(path)[:-5]
    j = json.load(open(path))
    sound, sr = sf.read(hexes[name], always_2d=True, dtype='float32')
    of = lambda kind: [a for a in j['annotations'] if a['namespace'] == kind]
    tempo = of('tempo')[0]['data'][0]['value']
    beats = np.array([b['time'] for b in of('beat_position')[0]['data']])
    first = of('beat_position')[0]['data'][0]['value']['position'] - 1
    # a millisecond is not a whole number of samples: with 44 the clock was 34 ms off at 15 s
    n = int(len(sound) / sr * 1000)
    edges = np.round(np.arange(n) * sr / 1000).astype(int)
    count = np.diff(edges, append=len(sound))
    each = lambda v: np.add.reduceat(v, edges) / count
    rows = []
    for s in range(6):
        x = sound[:, s]
        x = x.astype(float)
        fast = np.sqrt(each(x ** 2) + 1e-14)
        edge = np.sqrt(np.convolve(each(np.diff(x, prepend=x[:1]) ** 2), np.ones(3) / 3, 'same') + 1e-14)
        # as strong as it is in 20 ms: a turn of the lowest string and more
        slow = db(np.sqrt(np.convolve(fast ** 2, np.ones(20) / 20, 'same')))
        burst = db(edge)
        rise = np.zeros(n)
        rise[4:] = burst[4:] - np.minimum.reduce([burst[4 - k:n - k] for k in (3, 4)])
        c = of('pitch_contour')[s]['data']
        voiced = np.array([v['voiced'] and v['frequency'] > 0 for v in c['value']], bool)
        ct = np.array(c['time'])[voiced] - LATE.get(name, 0)
        ck = np.array([69 + 12 * np.log2(v['frequency'] / 440) for v, ok in zip(c['value'], voiced) if ok])
        notes = sorted((d['time'] - LATE.get(name, 0), d['duration'], d['value']) for d in of('note_midi')[s]['data'])
        # one was written twice: issue 4
        notes = [m for i, m in enumerate(notes) if i == 0 or m[0] - notes[i - 1][0] > .01]
        end_before, key_before = -9, 0
        for i, (t, long, value) in enumerate(notes):
            key = int(round(value))
            fret = key - OPEN[s]
            if not 0 <= fret <= 24 or t < 0:
                continue
            after = notes[i + 1][0] if i + 1 < len(notes) else len(x) / sr
            at = int(t * 1000)
            a, z = max(0, at - 42), min(n - 1, at + 12)
            if z - a < 20:
                continue
            k = a + int(np.argmax(rise[a:z] - .002 * (np.arange(a, z) - at + 13) ** 2))
            blow = rise[k]
            # the moment when it starts, and not that when it grows most
            while k > a and rise[k - 1] > blow * .35 and burst[k - 1] > burst[a:k + 1].min() + 3:
                k -= 1
            plucked = blow > 9
            start = k / 1000 if plucked else t - LAG
            on = int(start * 1000)
            force = slow[on + 8:on + 80].max() if on + 80 < n else np.nan
            tied = not plucked and t - end_before < .04 and 0 < abs(key - key_before) <= 5
            # the stop: the first moment when it falls much faster than a string does
            e = slow[on:max(on + 1, min(n, int((after - LAG) * 1000) - 8))]
            stop, falls = np.nan, np.nan
            if len(e) > 90:
                fall = (e[:-30] - e[30:]) / .030
                late = np.nonzero((fall[50:] > 150) & (e[80:] < force - 6))[0]
                if len(late):
                    q = 50 + int(late[0])
                    peak = q + int(np.argmax(fall[q:q + 60]))
                    stop, falls = (peak + 5) / 1000, float(min(fall[peak], 700))
                elif after - t - long < .03:
                    stop, falls = after - LAG - start, 0.0  # nobody stopped it: the next one did
            end = start + (stop if stop == stop else max(.03, t - LAG + long - start))
            mine = (ct > start + .012) & (ct < min(end, t + long))
            tt, cc = ct[mine] - start, (ck[mine] - key) * 100
            fine = np.abs(cc) < 90
            tt, cc = tt[fine], cc[fine]
            settle = float(np.median(cc[tt > .12])) if (tt > .12).sum() > 8 else (float(np.median(cc)) if len(cc) > 5 else np.nan)
            press = float(np.median(cc[tt < .05])) if (tt < .05).sum() > 3 else np.nan
            depth, rate, begins = vibrato(tt, cc)
            rows.append(dict(string=s, fret=fret, key=key, start=start, end=start + max(.03, end - start), force=force, press=press, settle=settle, depth=depth, rate=rate, begins=begins, real=stop, falls=falls, tied=float(tied), plucked=plucked))
            end_before, key_before = t + long, key
    rows.sort(key=lambda r: r['start'])
    if len(rows) < 12:
        return None
    place = lambda t: np.interp(t, beats, np.arange(len(beats))) + np.where(t > beats[-1], (t - beats[-1]) * tempo / 60, 0)
    # those that are played at once: a stroke crosses six strings in less than 90 ms
    groups = []
    for r in rows:
        g = groups[-1] if groups else None
        if g and r['start'] - g[-1]['start'] < .035 and r['start'] - g[0]['start'] < .09 and r['string'] not in [q['string'] for q in g]:
            g.append(r)
        else:
            groups.append([r])
    # a stroke is where its first clear blow is; where there is none, its time is not known
    clear = np.array([any(q['plucked'] for q in g) for g in groups])
    firsts = [min([q['start'] for q in g if q['plucked']] or [g[0]['start']]) for g in groups]
    starts = np.array([place(t) for t in firsts])
    left, n, shift = grid_of(starts[clear])
    out = []
    second = 60 / tempo
    for q, (g, b, known, zero) in enumerate(zip(groups, starts, clear, firsts)):
        on = np.round((b - shift) * n) / n
        order = sorted(range(len(g)), key=lambda i: g[i]['string'])
        for i, r in enumerate(g):
            length = max(1, np.round((r['end'] - zero) / second * n)) / n
            w = dict(piece=number, player=int(name[:2]), solo=float(name.endswith('solo')), string=r['string'], fret=r['fret'], key=r['key'], beat=on + first, length=length, tempo=tempo, chord=q, place=order.index(i), many=len(g), tied=r['tied'], grid=n)
            p = dict(late=(b - shift - on) * second * 1000 if known else np.nan, strum=(r['start'] - zero) * 1000 if r['plucked'] else np.nan, force=r['force'], press=r['press'], settle=r['settle'], depth=r['depth'], rate=r['rate'], begins=r['begins'], stop=(r['real'] - length * second) * 1000, falls=r['falls'])
            out.append([float(w[k]) for k in WRITTEN] + [float(p[k]) for k in PLAYED])
    return name, np.array(out), left, n, shift * second * 1000, np.mean([r['plucked'] for r in rows])


def main(notes, hexes, out):
    paths = sorted(glob.glob(notes + '/**/*.jams', recursive=True))
    sounds = {os.path.basename(f).split('_hex')[0]: f for f in glob.glob(hexes + '/**/*.wav', recursive=True)}
    jobs = [(p, sounds, i) for i, p in enumerate(paths) if os.path.basename(p)[:-5] in sounds]
    with ProcessPoolExecutor(16) as e:
        got = [r for r in e.map(one, jobs, chunksize=4) if r]
    T = np.concatenate([r[1] for r in got])
    names = WRITTEN + PLAYED
    col = {k: i for i, k in enumerate(names)}
    # how a string is tuned that day is not the finger; and how strong it is, against its usual
    for piece in np.unique(T[:, 0]):
        for s in range(6):
            who = (T[:, 0] == piece) & (T[:, col['string']] == s)
            if who.any():
                off = np.nanmedian(T[who, col['settle']]) if np.isfinite(T[who, col['settle']]).any() else 0
                T[who, col['settle']] -= off
                T[who, col['press']] -= off
    for player in range(6):
        for s in range(6):
            who = (T[:, col['player']] == player) & (T[:, col['string']] == s)
            T[who, col['force']] -= np.nanmedian(T[who, col['force']])
    np.savez_compressed(out, table=T, names=names, pieces=[r[0] for r in got], numbers=[r[1][0, 0] for r in got])
    print(f'{len(got)} pieces of {len(paths)}, {len(T)} notes, {len(np.unique(T[:, 0] * 1e5 + T[:, col["chord"]]))} strokes; with a clear blow {np.mean([r[5] for r in got]):.0%}; in triplets {np.mean([r[3] == 3 for r in got]):.0%}; left over the grid {np.median([r[2] for r in got]):.3f} of a step')
    for k in PLAYED:
        v = T[:, col[k]]
        if k == 'strum':
            v = v[T[:, col['many']] > 1]
        print(f'{k:7} measured {np.isfinite(v).mean():.0%}  5, 25, 50, 75, 95 %: {np.nanpercentile(v, [5, 25, 50, 75, 95]).round(1)}')


if __name__ == '__main__':
    main(*sys.argv[1:])
