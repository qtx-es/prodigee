"""Is the measure of `moved.py` to be trusted?

    python -I tools/guitar/hand/check.py midi_folder beside moved 03 07 08

1. `same` against `ours`: the player in Python against the module, with the same notes.
2. A hand that is known plays the piece, and `measure` has to find it again.
3. How close to the person is ours, and how close the moved one."""
import importlib.util, os, sys
os.environ.setdefault('OPENBLAS_NUM_THREADS', '1')
from concurrent.futures import ProcessPoolExecutor
import numpy as np
import soundfile as sf

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, path))
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


def bands(x, sr=48000):
    """Third octaves, every 20 ms, in dB."""
    n, hop = 2048, 960
    at = np.arange(0, len(x) - n, hop)
    P = np.abs(np.fft.rfft(x[at[:, None] + np.arange(n)] * np.hanning(n), axis=1)) ** 2
    f = np.fft.rfftfreq(n, 1 / sr)
    c = 100 * 2 ** (np.arange(0, 19) / 3)
    return np.stack([P[:, (f >= a * .89) & (f < a * 1.123)].sum(1) for a in c], 1)


def near(a, b, shift=0):
    """dB between two spectra once they are as loud, and how alike they move."""
    a, b = a[:, 0] if a.ndim > 1 else a, b[:, 0] if b.ndim > 1 else b
    b = np.roll(b, shift)
    n = min(len(a), len(b))
    A, B = bands(a[:n]), bands(b[:n])
    s, t = 10 * np.log10(A.mean(0) + 1e-12), 10 * np.log10(B.mean(0) + 1e-12)
    d = t - s
    e, g = 10 * np.log10(A.sum(1) + 1e-7), 10 * np.log10(B.sum(1) + 1e-7)
    return f'level {d.mean():+.1f} dB, spectrum {np.std(d):.1f} dB, envelope r={np.corrcoef(e, g)[0, 1]:.3f} and {np.std(g - e):.1f} dB'


def one(job):
    midi, beside, moved, name = job
    m = load('moved', 'moved.py')
    read = lambda f: sf.read(f)[0]
    real, ours = read(f'{beside}/{name}.di.wav'), read(f'{beside}/{name}.ours.wav')
    same, hand = read(f'{moved}/{name}.same.wav'), read(f'{moved}/{name}.hand.wav')
    out = [f'{name}  same/module: {near(ours, same)}', f'    ours/person:  {near(real, ours, -1000)}', f'    moved/person: {near(real, hand)}']
    # a hand that is known
    tool = load('beside', '../beside.py')
    file = next(f for f in os.listdir(midi) if f.endswith(f'_{name}.mid'))
    dice, long = np.random.default_rng(4), len(real) // 16 * 16
    raw = [n for n in tool.notes_of(os.path.join(midi, file)) if n[1] - n[0] > .05 or n[3] > 20]
    notes = [dict(midi=a, midi_end=b, key=k, vel=v, string=5 - ch) for a, b, k, v, ch in raw if a < long / 48000 - .1]
    truth = []
    for n in notes:
        t = np.arange(0, 6, 16 / 48000)
        wave = dice.uniform(-20, 20) + dice.uniform(0, 25) * np.sin(2 * np.pi * dice.uniform(4.5, 6) * t) * np.clip((t - .15) / .2, 0, 1)
        truth.append(dict(n, on=int((n['midi'] - .021 + dice.uniform(-.006, .006)) * 48000), stop=int((max(n['midi_end'], n['midi'] + .06) - .021 + dice.uniform(-.04, .04)) * 48000), asked=dice.uniform(-15, 5), falls=float(dice.choice([110, 200, 350])), bend=wave / 100))
        truth[-1]['on'] = max(0, truth[-1]['on'])
    for s in range(6):
        mine = [n for n in truth if n['string'] == s]
        for a, b in zip(mine, mine[1:]):
            b['on'] = max(b['on'], a['on'] + 960)
            a['stop'] = min(a['stop'], b['on'])
    all_ = m.Recorded(os.path.join(HERE, '..', '..', '..', 'library', 'guitars', 'mahogany.guitar'))
    y = m.Player(all_, 77).guitar(truth, long)
    found = [dict(n) for n in notes]
    m.measure(y, found, all_, m.blows(y), -.021)
    good = [(a, b) for a, b in zip(truth, found) if 'cents' in b]
    p = lambda v: f'{np.median(np.abs(v)):.1f} (90 %: {np.percentile(np.abs(v), 90):.1f})'
    start = np.array([(b['on'] - a['on']) / 48 for a, b in zip(truth, found)])
    start -= np.median(start)
    force = np.array([b['asked'] - a['asked'] for a, b in good])
    stop = np.array([(b['stop'] - a['stop']) / 48 for a, b in good])
    pitch = []
    for a, b in good:
        z = min(len(b['bend']), (a['stop'] - a['on']) // 16, len(a['bend']))
        if z > 450:
            pitch.append(np.median(np.abs(a['bend'][300:z - 100] - b['bend'][300:z - 100])) * 100)
    r = np.corrcoef([a['asked'] for a, _ in good], [b['asked'] for _, b in good])[0, 1]
    out.append(f'    known hand, {len(good)} of {len(notes)} notes: start {p(start)} ms, strength {p(force - np.median(force))} dB r={r:.2f}, pitch {p(pitch)} cents, stop {p(stop)} ms, late {np.median(stop):+.0f}')
    return '\n'.join(out)


if __name__ == '__main__':
    midi, beside, moved, *names = sys.argv[1:]
    with ProcessPoolExecutor(min(len(names), 12)) as e:
        for r in e.map(one, [(midi, beside, moved, n) for n in names]):
            print(r, flush=True)
