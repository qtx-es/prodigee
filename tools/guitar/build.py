"""Makes the recorded guitar from the EG-IPT collection (CC BY 4.0).

    pip install numpy scipy soundfile soxr
    python3 tools/guitar/build.py folder library/guitars/mahogany.guitar strokes.wav...

`folder` has the direct signal of the collection, `DI/<technique>/*.wav`, of one pickup.
Of each file it finds the string, the frets and the moment when something happens (a
finger that falls, leaves, slides or stops the string), and keeps only what is needed.
`strokes.wav` are single notes of the Guitar-TECHS collection (CC BY 4.0), direct signal too:
only the noise of the pick is taken from them, that the other one hardly has.
Out comes a file: `PRODGTR1`, the length of the index, the index (JSON) and pieces of Vorbis."""
import collections, glob, io, json, multiprocessing as mp, os, re, sys
os.environ.setdefault('OPENBLAS_NUM_THREADS', '1')
from concurrent.futures import ProcessPoolExecutor
import numpy as np
import soundfile as sf
import soxr

SR = 32000
OPEN = {6: 40, 5: 45, 4: 50, 3: 55, 2: 59, 1: 64}
LONG = 10.0
QUALITY = 0.35  # how much Vorbis squeezes: 0 is the best
db = lambda v: 20 * np.log10(v + 1e-9)
hertz = lambda k: 440 * 2 ** ((k - 69) / 12)


def comb(x, keys, sr=SR, parts=8):
    """How much of a piece is made of the partials of each key."""
    n = 1 << 16
    X = np.abs(np.fft.rfft(x * np.hanning(len(x)), n))
    k = np.arange(1, parts + 1)
    at = np.minimum(np.round(hertz(np.asarray(keys, float))[:, None] * k * n / sr).astype(int), n // 2)
    return np.where(at < n // 2, np.log(X[at] + X.max() * 1e-3 + 1e-12), np.log(X.max() * 1e-3 + 1e-12)).sum(1)


def key_of(x, string, near=None):
    """The fret (from the pitch, that the string limits) and how many cents it is off."""
    frets = np.arange(0, 25) if near is None else np.arange(max(0, near - 4), near + 5)
    fine = np.arange(-35, 36, 5) / 100
    s = comb(x, (OPEN[string] + frets[:, None] + fine).ravel()).reshape(len(frets), -1)
    i, j = np.unravel_index(int(np.argmax(s)), s.shape)
    return int(frets[i])


def cents(x, key):
    """With the phase of the first partials between two windows."""
    n, hop = 4096, 512
    if len(x) < n + hop:
        return None
    w = np.hanning(n)
    a, b = np.fft.rfft(x[:n] * w), np.fft.rfft(x[hop:n + hop] * w)
    out, much = 0.0, 0.0
    for k in (1, 2, 3):
        i = int(round(hertz(key) * k * n / SR))
        i = i - 2 + int(np.argmax(np.abs(a[i - 2:i + 3])))
        turn = np.angle(b[i]) - np.angle(a[i]) - 2 * np.pi * i * hop / n
        f = (i + np.angle(np.exp(1j * turn)) / (2 * np.pi) * n / hop) * SR / n
        c, m = 1200 * np.log2(max(f, 1) / (hertz(key) * k)), np.abs(a[i])
        if abs(c) < 60:
            out, much = out + c * m, much + m
    return out / much if much else None


def straight(x, key):
    """A bend, that starts and arrives exactly in tune: only that is changed, not its way."""
    grid = np.arange(key - 3, key + 3.5, 0.04)
    t = np.arange(0, len(x) - 1600, 320)
    p = np.array([grid[int(np.argmax(comb(x[i:i + 1600], grid, parts=5)))] for i in t])
    if len(p) < 30:
        return x, 0, 0, 0
    p = np.array([np.median(p[max(0, i - 2):i + 3]) for i in range(len(p))])
    a = np.median(p[2:8])
    b = np.median(p[-14:-4])
    far = int(round(b - a))
    if abs(a - key) > 0.45 or abs(far) not in (1, 2) or abs(b - a - far) > 0.55:
        return x, 0, 0, 0
    way = np.clip((p - a) / (b - a), 0, 1)
    first = int(np.argmax(way > 0.12))
    if first < 4 or first > len(p) - 20:
        return x, 0, 0, 0
    way[:first - 3] = 0
    way = np.convolve(np.pad(np.maximum.accumulate(way), 2, mode='edge'), np.ones(5) / 5, 'valid')
    off = (key - a) * (1 - way) + (key + far - b) * way
    # where each new sample was
    speed = 2 ** (np.interp(np.arange(len(x)), t + 800, off) / 12)
    y = soxr.resample(x, SR, SR * 4)
    at = np.cumsum(speed)
    at = at[at < len(x) - 4]
    return np.interp(at * 4, np.arange(len(y)), y), int(np.argmax(at >= first * 320 + 480)), len(at) - 960, far


def one(f):
    how, name = f.split('/')[-2], os.path.basename(f)
    m = re.search(r'-(\d+)_(\d)s_DI', name)
    if not m:
        return []
    string = int(m[2])
    x, sr = sf.read(f)
    x = soxr.resample(x if x.ndim == 1 else x.mean(1), sr, SR)
    x -= x.mean()
    on = int(np.argmax(np.abs(x) > np.abs(x).max() * 0.1))
    x = x[max(0, on - 96):]
    top = float(db(np.abs(x[:3200]).max()))
    head = dict(string=string, name=name[:-7])
    # frets go two by two, and the last one, the 22, comes alone
    asked = 22 if int(m[1]) % 2 else int(m[1]) // 2 - 1
    out = []

    def keep(kind, fret, a, b, mark=0, to=None, fade=0.006, tune=None):
        y = x[int(a):int(b)].copy()
        if len(y) < 800:
            return
        n = min(int(fade * SR), len(y))
        y[-n:] *= 0.5 + 0.5 * np.cos(np.linspace(0, np.pi, n))
        out.append(dict(head, kind=kind, fret=fret, to=fret if to is None else to, mark=int(mark - a), top=top, cents=round(float(tune or 0), 1), data=y.astype(np.float32)))

    sec = lambda t: int(t * SR)
    if how in ('ordinario', 'harmonics'):
        if how == 'harmonics' and not name.split('_')[1].startswith('art'):
            return []
        fret = asked
        if how == 'harmonics':
            # it sounds an octave over the fret, and they start at the first one
            fret = int(m[1]) // 2
            tune = cents(x[sec(.2):], OPEN[string] + fret + 12)
        else:
            tune = cents(x[sec(.25):], OPEN[string] + fret)
        e = np.sqrt(np.mean(x[:len(x) // 640 * 640].reshape(-1, 640) ** 2, 1))
        last = np.nonzero(db(e) > max(db(e).max() - 52, db(np.percentile(e, 2)) + 5))[0]
        keep('body' if how == 'ordinario' else 'pinch', fret, 0, min((int(last[-1]) + 1) * 640, sec(LONG if how == 'ordinario' else 3.0)), fade=0.25, tune=tune)
        return out
    if how in ('muted', 'staccato'):
        fret = asked
        near = key_of(x[sec(.02):sec(.14)], string, fret)
        if near != fret:
            head['odd'] = near
        if how == 'muted':
            keep('mute', fret, 0, min(len(x), sec(.7)), fade=0.05, tune=cents(x[sec(.02):], OPEN[string] + fret))
            return out
        # where the finger stops it: the steepest fall
        e = db(np.sqrt(np.convolve(x * x, np.ones(480) / 480, 'same'))[::160])
        fall = e[:-6] - e[6:]
        a = 12 + int(np.argmax(fall[12:120])) if len(fall) > 20 else 0
        t = a * 160
        keep('stroke', fret, 0, t - 160, tune=cents(x[sec(.02):t], OPEN[string] + fret))
        keep('stop', fret, max(0, t - 480), min(len(x), t + sec(.35)), mark=t, fade=0.08)
        return out
    if how == 'tremolo':
        # each stroke comes on a string that still moves: down, up, down...
        fret = asked
        hp = np.diff(x, prepend=0)
        e = np.sqrt(np.convolve(hp * hp, np.ones(96) / 96, 'same'))[::32]
        r = db(e[4:]) - db(e[:-4])
        at, last = [], -99
        for i in range(len(r)):
            if r[i] > 6 and r[i] == r[max(0, i - 25):i + 26].max() and i - last > 55:
                at.append((i + 1) * 32)
                last = i
        for j, (a, b) in enumerate(zip(at[1:-1], at[2:])):
            if sec(.07) < b - a < sec(.2) and j < 8:
                keep('up' if j % 2 == 0 else 'down', fret, a - 64, b - 160, tune=cents(x[a:], OPEN[string] + fret))
        return out
    if how in ('hammer-on', 'pull-off', 'slide', 'vibrato', 'bend'):
        tail = len(x) - 1
        while tail > sec(.3) and np.abs(x[tail - 320:tail]).max() < 10 ** ((top - 26) / 20):
            tail -= 320
        a = key_of(x[sec(.04):sec(.2)], string)
        if how in ('vibrato', 'bend'):
            keep('stroke', a, 0, sec(.18), tune=cents(x[sec(.01):], OPEN[string] + a))
            if how == 'bend':
                y, mark, end, far = straight(x[:tail], OPEN[string] + a)
                if far:
                    x = y
                    keep('bend' if far > 0 else 'unbend', a, max(0, mark - 480), end, mark=mark, to=a + far, tune=0)
            return out
        b = key_of(x[max(sec(.2), tail - sec(.2)):tail - sec(.02)], string)
        if a == b or abs(a - b) > 4 or (how == 'hammer-on' and b < a) or (how == 'pull-off' and b > a):
            return []
        ka, kb = OPEN[string] + a, OPEN[string] + b
        w = 800
        t = np.arange(sec(.1), tail - w, 80)
        c = np.array([comb(x[i:i + w], [ka, kb], parts=5) for i in t])
        d = np.convolve(np.pad(c[:, 1] - c[:, 0], 2, mode='edge'), np.ones(5) / 5, 'valid')
        # the cut that leaves one key before and the other after
        s = np.cumsum(d - 0)
        cut = int(np.argmin(s[2:-2])) + 2 if len(s) > 8 else 0
        if not cut or d[:cut].mean() > -0.3 or d[cut:].mean() < 0.3:
            return []
        mark = int(t[cut]) + w // 2
        if how != 'slide':
            # the blow, close to it
            hp = np.diff(x, 2, prepend=[0, 0])
            e = np.convolve(hp * hp, np.ones(64) / 64, 'same')
            lo = max(0, mark - 640)
            mark = lo + int(np.argmax(e[lo:mark + 640]))
        kind = {'hammer-on': 'hammer', 'pull-off': 'pull', 'slide': 'slide'}[how]
        early = 480 if how != 'slide' else 1600
        keep('stroke', a, 0, mark - 480 - early // 3, tune=cents(x[sec(.02):], ka))
        keep(kind, a, max(0, mark - early), min(tail, mark + sec(.4)), mark=mark, to=b, tune=cents(x[max(mark + 640, min(tail, mark + sec(.4)) - 4800):], kb))
        return out
    if how == 'scratch' and 'fingers' in name:
        keep('squeak', 0, 0, min(len(x), sec(.5)), fade=0.05)
    if how == 'scratch' and 'card' in name:
        keep('scrape', 0, 0, min(len(x), sec(3)), fade=0.1)
    return out


def noise(y, dice):
    """The same blow without the note that it started: how strong it is in each moment and
    in each part of the spectrum stays, and what sings is lost."""
    n, hop = 128, 32
    w = np.sin(np.pi * (np.arange(n) + .5) / n)
    x = np.pad(y, n)
    out = np.zeros(len(x))
    for i in range(0, len(x) - n, hop):
        much = np.abs(np.fft.rfft(x[i:i + n] * w))
        much = np.sqrt(np.convolve(np.pad(much ** 2, 3, mode='edge'), np.ones(7) / 7, 'valid'))
        out[i:i + n] += np.fft.irfft(much * np.exp(2j * np.pi * dice.random(len(much)))) * w / 2
    return out[n:-n]


def picks(f):
    """The noise of the pick in each stroke: what is over 2.5 kHz in its first moments."""
    x, sr = sf.read(f)
    x = x if x.ndim == 1 else x[:, 0]
    x = soxr.resample(x, sr, SR)
    X = np.fft.rfft(x, 1 << int(np.ceil(np.log2(len(x)))))
    hz = np.fft.rfftfreq(2 * (len(X) - 1), 1 / SR)
    high = np.fft.irfft(X * np.clip((hz - 1900) / 900, 0, 1) ** 2)[:len(x)]
    e = np.convolve(high ** 2, np.ones(64) / 64, 'same')
    out, at, dice = [], 0, np.random.default_rng(3)
    while at + SR < len(x):
        # there is one every four seconds, and the hand moves before
        part = e[at:at + 3 * SR]
        i = at + int(np.argmax(part))
        a = i - sec_(.006) + int(np.argmax(e[max(0, i - sec_(.006)):i + 1] > e[i] * .02))
        y = high[max(0, a - 32):a + sec_(.045)].copy()
        body = np.abs(x[i:i + sec_(.2)]).max()
        if len(y) == sec_(.045) + 32 and body > .02 and e[i] > 30 * np.median(part):
            y[:24] *= np.linspace(0, 1, 24)
            y[-sec_(.03):] *= np.linspace(1, 0, sec_(.03)) ** 2
            y = noise(y, dice)
            out.append(dict(string=1, name=os.path.basename(f), kind='pick', fret=0, to=0, mark=32, top=0, cents=0, data=(y / body).astype(np.float32)))
        at = i + sec_(2.6)
    return out


def sec_(t):
    return int(t * SR)


def main(folder, to, *strokes):
    files = sorted(glob.glob(os.path.join(folder, 'DI', '*', '*.wav')))
    with ProcessPoolExecutor(24, mp_context=mp.get_context('fork')) as e:
        clips = [c for r in e.map(one, files, chunksize=8) for c in r]
    by = collections.defaultdict(list)
    for c in clips:
        by[c['kind'], c['string'], c['fret']].append(c)
    keep = []
    for (kind, *_), all_ in sorted(by.items()):
        # of the strokes, those that are most like each other: a mistake is not variety
        if kind in ('stroke', 'up', 'down'):
            all_ = [c for c in all_ if len(c['data']) > SR * (.12 if kind == 'stroke' else .06)]
            mid = np.median([c['top'] for c in all_]) if all_ else 0
            all_ = sorted(all_, key=lambda c: abs(c['top'] - mid))[:7 if kind == 'stroke' else 3]
            for c in all_:
                c['data'] = c['data'][:int(SR * .3)].copy()
                # one that is stopped here ends here
                c['data'][-256:] *= 0.5 + 0.5 * np.cos(np.linspace(0, np.pi, 256))
        keep += all_
    more = [c for f in strokes for c in picks(f)]
    if more:
        # they are weak: as strong as the rest can be, and it is told how much they were
        for c in more:
            c['mark'] = min(1400, int(np.abs(c['data']).max() * 1e4))
        loud = max(np.abs(c['data']).max() for c in keep)
        for c in more:
            c['data'] = c['data'] / np.abs(c['data']).max() * loud * .5
            c['data'] = np.pad(c['data'], (0, max(0, 64 - len(c['data']))))
        keep += more
    # pieces that are read at once
    pieces, index = [], []
    group = collections.defaultdict(list)
    for c in keep:
        group['body' + str(c['string']) + str(c['fret'] // 6) if c['kind'] == 'body' else c['kind'] + str(c['string'])].append(c)
    top = max(np.abs(c['data']).max() for c in keep)
    data = b''
    for name, all_ in sorted(group.items()):
        at, parts = 0, []
        for c in all_:
            index.append([c['kind'], c['string'], c['fret'], c['to'], len(pieces), at, len(c['data']), max(0, c['mark']), c['cents']])
            parts += [c['data'] / top * 0.98, np.zeros(160)]
            at += len(c['data']) + 160
        f = io.BytesIO()
        sf.write(f, np.concatenate(parts), SR, format='OGG', subtype='VORBIS', compression_level=QUALITY)
        pieces.append([len(data), len(f.getvalue()), at])
        data += f.getvalue()
    head = json.dumps(dict(rate=SR, credit='EG-IPT by M. Fiorini, N. Brochec, J. Borg and R. Pasini (CC BY 4.0); picks from Guitar-TECHS by H. Pedroza, T. Taheri, W. Abreu, R. Corey and I. Roman (CC BY 4.0)', pieces=pieces, clips=index), separators=(',', ':')).encode()
    with open(to, 'wb') as f:
        f.write(b'PRODGTR1' + len(head).to_bytes(4, 'little') + head + data)
    count = collections.Counter(c['kind'] for c in keep)
    print(f'{len(files)} files, {len(clips)} pieces, {len(keep)} kept, {sum(len(c["data"]) for c in keep) / SR:.0f} s, {(len(head) + len(data)) / 1e6:.1f} MB')
    for k, n in sorted(count.items()):
        a = [c for c in keep if c['kind'] == k]
        places = {(c['string'], c['fret']) for c in a}
        print(f'{k:8} {n:5}  places {len(places):4}  median {np.median([len(c["data"]) for c in a]) / SR:.2f} s  cents {np.percentile([c["cents"] for c in a], [5, 50, 95]).round()}  mark {np.median([c["mark"] for c in a]) / SR:.3f}', collections.Counter(c['to'] - c['fret'] for c in a) if k in ('hammer', 'pull', 'slide', 'bend', 'unbend') else '')
    print('odd', [(c['name'], c['odd']) for c in keep if 'odd' in c][:12], sum('odd' in c for c in keep))


if __name__ == '__main__':
    main(*sys.argv[1:])
