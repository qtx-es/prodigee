"""Our recordings moved by the hand of a person: the experiment of step 0.

    python -I tools/guitar/hand/moved.py midi_folder beside out 03 07 08

`midi_folder` has the MIDI of Guitar-TECHS (CC BY 4.0), a channel for each string; `beside`
is what `beside.py` and the test `beside` left. For each piece it measures in the real one,
note by note, the start, the strength, the pitch in time and the stop, and plays the pieces of
`mahogany.guitar` with them, going from one to another as `real_guitar.rs` does.
Of each piece it leaves in `out`: `NN.hand.wav`, `NN.same.wav` (the same player here with the
notes of the MIDI, to see that it is like the module) and `NN.hand.json` (what was measured)."""
import importlib.util, io, json, os, sys
os.environ.setdefault('OPENBLAS_NUM_THREADS', '1')
from concurrent.futures import ProcessPoolExecutor
import numpy as np
import soundfile as sf
import soxr
from numba import njit
from scipy.signal import lfilter

HERE = os.path.dirname(os.path.abspath(__file__))
SR = 48000
STEP = 16
OPEN = [40, 45, 50, 55, 59, 64]
FFT, HOP = 2048, 240  # 43 ms, and 5 ms between two looks
TOP = 190  # up to 4.4 kHz, to know how strong a note is
UP = 6  # how finely a recording is read
db = lambda v: 20 * np.log10(np.abs(v) + 1e-9)
lin = lambda v: 10 ** (np.asarray(v, float) / 20)
hertz = lambda k: 440 * 2 ** ((k - 69) / 12)


class Recorded:
    """The same as `recorded.rs`: what there is, and how strong each one was."""

    def __init__(self, path):
        d = open(path, 'rb').read()
        n = int.from_bytes(d[8:12], 'little')
        head = json.loads(d[12:12 + n])
        sound, self.rate = d[12 + n:], head['rate']
        pieces = [sf.read(io.BytesIO(sound[a:a + b]))[0][:c] for a, b, c in head['pieces']]
        self.clips, self.by, self.fine = [], {}, {}
        for kind, string, fret, to, piece, at, long, mark, cents in head['clips']:
            c = dict(kind=kind, string=6 - string, fret=fret, x=pieces[piece][at:at + long], mark=mark, cents=float(np.clip(cents, -30, 30)), force=0.0, even=1.0)
            c['peak'] = np.abs(c['x']).max()
            self.by.setdefault((kind, 6 - string), []).append(len(self.clips))
            self.clips.append(c)
        for kind in ('body', 'stroke', 'down', 'up'):
            for s in range(6):
                middle = np.median([self.clips[i]['peak'] for i in self.by['body', s]])
                for i in self.by.get((kind, s), []):
                    c = self.clips[i]
                    c['force'] = 20 * np.log10(max(c['peak'], 1e-4) / middle)
                    c['even'] = float(np.clip((middle / max(c['peak'], 1e-4)) ** .7, .3, 3))
                    of = [b for b in self.by['body', s] if self.clips[b]['fret'] == c['fret']]
                    if kind != 'body' and of:
                        mid = self.clips[of[0]]['cents']
                        c['cents'] = float(np.clip(c['cents'], mid - 4, mid + 4))

    def read(self, i, at):
        if i not in self.fine:
            self.fine[i] = soxr.resample(self.clips[i]['x'], 1, UP, 'HQ')
        x = self.fine[i]
        return np.interp(at * UP, np.arange(len(x)), x, 0, 0)

    def strong(self, i, at):
        x = self.clips[i]['x']
        a = int(np.clip(at, 0, len(x) - 1)) // 320 * 320
        return float(np.sqrt(np.mean(x[a:a + 320] ** 2)))


class Player:
    """One string after another, with the pieces, the joints and the filters of the module."""

    def __init__(self, all_, seed=1):
        self.all, self.dice = all_, np.random.default_rng(seed)
        self.last = {}

    def pick(self, kind, string, fret, force=None):
        best = None
        for reach in (1, 3, 7, 23):
            for i in self.all.by.get((kind, string), []):
                c = self.all.clips[i]
                off = c['fret'] - fret
                if abs(off) > reach:
                    continue
                slot = 'stroke' if kind in ('up', 'down') else kind
                cost = self.dice.random() + abs(off) * .45 + 5 * (self.last.get((slot, string)) == i) + .6 * (i % 2)
                if force is not None:
                    cost += abs(c['force'] - force) * .13
                if best is None or cost < best[0]:
                    best = cost, i, off, slot
            if best:
                break
        self.last[best[3], string] = best[1]
        return best[1], best[2]

    def tie(self, now, at, ratio, to, start, key):
        """Where the waves agree: the place in the new one, and how strong it has to be."""
        a, b = self.all.clips[now]['x'], self.all.clips[to]['x']
        turn = int(np.clip(self.all.rate / hertz(key), 8, 900))
        n = int(np.clip(turn * 2, 120, 700)) // 2
        look = np.clip(at + np.arange(n) * 2 * ratio, 0, None).astype(int)
        x = np.where(look < len(a), a[np.minimum(look, len(a) - 1)], 0)
        first = int(max(0, start - turn / 2))
        y = np.pad(b[first:first + turn + n * 2], (0, max(0, turn + n * 2 - len(b[first:first + turn + n * 2]))))
        y = y[np.arange(turn)[:, None] + np.arange(n) * 2]
        yy = (y ** 2).sum(1) + 1e-9
        lag = int(np.argmax(y @ x / np.sqrt(yy)))
        return first + lag, float(np.clip(np.sqrt((x ** 2).sum() / yy[lag]), .02, 4))

    def string(self, i, notes, long):
        """`notes`: start and stop in samples, key, asked (dB), falls (dB/s) and bend (a semitone
        for each step of 16 samples from the start, or a number)."""
        n = long // STEP * STEP
        heads, x, tick = [], np.zeros(n), np.zeros(n)
        lost = np.zeros(n // STEP + 1)
        curves = np.zeros((4, n // STEP + 1))
        joints, rounds = [], []
        for k, note in enumerate(notes):
            on = note['on']
            end = min(notes[k + 1]['on'] if k + 1 < len(notes) else n, n)
            if on >= end:
                continue
            before = notes[k - 1] if k else None
            fret = note['key'] - OPEN[i]
            again = before is not None and before['key'] == note['key'] and on - before['on'] < .24 * SR
            asked = note['asked']
            clip, off = self.pick('stroke' if not again else ('up' if k % 2 else 'down'), i, fret, asked)
            c = self.all.clips[clip]
            steps = np.arange(on // STEP, end // STEP + 1)
            bend = note['bend']
            bend = np.full(len(steps), bend) if np.ndim(bend) == 0 else np.interp(np.arange(len(steps)), np.arange(len(bend)), bend)
            bend = np.interp(np.arange(on, end), steps * STEP, bend)
            speed = 2 ** (bend / 12)
            rate = lambda clip, off: self.all.rate / SR * 2 ** ((-off - self.all.clips[clip]['cents'] / 100) / 12)
            # the stroke, until it is about to end
            parts = []
            r = rate(clip, off)
            way = np.cumsum(speed) - speed[0]
            stroke = way * r
            left = (len(c['x']) - stroke) / r
            join = int(np.argmax(left < SR * .032)) if (left < SR * .032).any() else len(way)
            stop = int(np.clip(note['stop'] - on, 0, len(way)))
            now, at0, gain, r0, base = clip, 0.0, 1.0, r, 0
            parts.append([clip, 0, len(way), 0.0, r, 1.0, 0.0008])
            more = note.get('more', 0.0)  # what this guitar needs to be as strong as the other
            shade = lambda clip: float(np.clip(asked - clip['force'], -15, 9))
            swap = None
            if join < min(stop, len(way)):
                body, boff = self.pick('body', i, fret)
                b = self.all.clips[body]
                here = way[join] * r
                strong = self.all.strong(clip, here - 200)
                at = min(max(here, .09 * self.all.rate), len(b['x']) * .3)
                while at < len(b['x']) * .45 and self.all.strong(body, at) > strong * 1.15:
                    at += 3200
                rb = rate(body, boff)
                at, g = self.tie(clip, here, r / rb, body, at, note['key'])
                parts.append([body, join, len(way), at, rb, g, .018])
                swap = join, shade(b)
                now, at0, gain, r0, base = body, at, g, rb, join
            falls = note['falls']
            if stop < len(way) and falls > 100:
                here = at0 + (way[stop] - way[base]) * r0
                if len(self.all.clips[now]['x']) - here > self.all.rate * .05:
                    s, soff = self.pick('stop', i, fret)
                    rs = rate(s, soff)
                    at, g = self.tie(now, here, r0 / rs, s, max(0, self.all.clips[s]['mark'] - 200), note['key'])
                    parts.append([s, stop, len(way), at, rs, g * gain, .006])
            # each one leaves while the next arrives
            for q, (who, a, z, at, r, g, fade) in enumerate(parts):
                later = parts[q + 1] if q + 1 < len(parts) else None
                tail = int(.0025 * SR) if later is None else int(later[6] * SR)
                z = (z + tail) if later is None else min(later[1] + tail, len(way))
                t = np.arange(a, min(z, n - on))
                w = np.interp(t, np.arange(len(way)), way) + np.maximum(t - len(way) + 1, 0) * speed[-1]
                y = self.all.read(who, at + (w - way[a]) * r) * g
                y *= np.sin(np.clip((t - a) / (fade * SR), 0, 1) * np.pi / 2)
                y *= np.sin(np.clip((z - t) / tail, 0, 1) * np.pi / 2)
                # what goes away while another stroke comes goes on as weak as it was
                heads.append((on + a, y, k))
                joints.append(on + a)
            # the levels, every 16 samples
            age = (steps * STEP - on) / SR
            fallen = np.maximum(age - stop / SR, 0) * falls
            tilt = np.full(len(steps), shade(c), float)
            if swap:
                past = np.maximum(age - swap[0] / SR, 0)
                tilt += (swap[1] - tilt[0]) * (1 - np.exp(-30 * past))
            force = asked - c['force'] + more
            palm = np.clip(1 - fallen / 30, .15, 1)
            edge = .4 * np.exp(-np.maximum(age, 0) / .010)
            lost[steps[0]:steps[-1] + 1] = fallen
            curves[0, steps[0]:steps[-1] + 1] = lin(force - tilt * .45)
            curves[1, steps[0]:steps[-1] + 1] = lin(force) * np.sqrt(palm) * lin(edge * 4)
            curves[2, steps[0]:steps[-1] + 1] = lin(force + np.minimum(tilt * .6, 5)) * palm * lin(edge * 11)
            curves[3, steps[0]:steps[-1] + 1] = lin(-10 * (1 - np.exp(-np.maximum(age, 0) / .45)))
            rounds.append((on, end, np.clip(hertz(note['key']) * 4, 420, 3200)))
            # the pick
            picks = self.all.by['pick', 5]
            p = picks[int(self.dice.random() * (len(picks) - .01))]
            t = self.all.clips[p]
            vel = np.clip(.8 + asked / 25, .02, 1.1)
            much = .003 * np.sqrt(t['mark'] / 30) * c['peak'] * np.sqrt(c['even']) * (.35 + .8 * vel) * .4 * 2.6 * (1.25 if i < 3 else .9)
            r = self.all.rate / SR * self.dice.uniform(.92, 1.09)
            y = self.all.read(p, np.arange(int(len(t['x']) / r)) * r) * much * lin(more) / t['peak']
            y = y[:n - on]
            tick[on:on + len(y)] += y
        grid = np.arange(len(lost)) * STEP
        fine = np.arange(n)
        g = lin(-np.interp(fine, grid, lost))
        g[np.interp(fine, grid, lost) > 80] = 0
        for at, y, k in heads:
            m = min(len(y), n - at)
            own = g[at:at + m].copy()
            end = notes[k + 1]['on'] if k + 1 < len(notes) else n
            if end < at + m:
                own[max(0, end - at):] = own[max(0, end - at - 1)] if end > at else 0
            x[at:at + m] += y[:m] * own
        poles = [np.exp(-2 * np.pi * f / SR) for f in (300, 2200)]
        dark = [lfilter([1 - p], [1, -p], x) for p in poles]
        low, mid, high, rings = (np.interp(fine, grid, c) for c in curves)
        y = dark[0] * low + (dark[1] - dark[0]) * mid + (x - dark[1]) * high
        z = 0.0
        for on, end, f in rounds:
            p = np.exp(-2 * np.pi * f / SR)
            soft, state = lfilter([1 - p], [1, -p], y[on:end], zi=[z])
            z = state[0]
            y[on:end] = soft + (y[on:end] - soft) * rings[on:end]
        # where one goes to another there is no step
        for a in sorted(set(joints)):
            if 2 <= a < n:
                step = 2 * y[a - 1] - y[a - 2] - y[a]
                m = min(n - a, 1200)
                y[a:a + m] += step * np.exp(-np.arange(m) / (.0012 * SR))
        return y + tick

    def guitar(self, notes, long):
        """`notes` of all of the strings, each with its `string`. Out comes the jack."""
        by = [[n for n in notes if n['string'] == i] for i in range(6)]
        out = sum(self.string(i, s, long) for i, s in enumerate(by) if s)
        held = np.zeros((6, len(out)), bool)
        for i, s in enumerate(by):
            for n in s:
                held[i, n['on']:n['stop']] = True
        return wood(out + ring(out, held, np.array([SR / hertz(k) - 1 for k in OPEN]))) * .62


@njit(cache=False)
def ring(x, held, long):
    """What moves the bridge moves the strings that nobody touches."""
    out = np.zeros(len(x))
    for i in range(6):
        line, dark, keeps, pen = np.zeros(4096), 0.0, .986, 0
        a, t = int(long[i]), long[i] % 1
        for n in range(len(x)):
            y = line[(pen - a) % 4096] * (1 - t) + line[(pen - a - 1) % 4096] * t
            dark += .62 * (y - dark)
            keeps += .004 * ((.6 if held[i, n] else .986) - keeps)
            pen = (pen + 1) % 4096
            line[pen] = x[n] * .0014 * .3 + dark * keeps
            out[n] += y
    return out


def wood(x):
    """The two filters of the module, 1300 Hz and 3 kHz."""
    w, a = 2 * np.pi * 1300 / SR, 10 ** (-4 / 40)
    s = np.sin(w) / (2 * .7)
    x = lfilter([1 + s * a, -2 * np.cos(w), 1 - s * a], [1 + s / a, -2 * np.cos(w), 1 - s / a], x)
    w, a = 2 * np.pi * 3000 / SR, 10 ** (3 / 40)
    c, s = np.cos(w), 2 * np.sqrt(a) * np.sin(w) / np.sqrt(2)
    b = [a * (a + 1 + (a - 1) * c + s), -2 * a * (a - 1 + (a + 1) * c), a * (a + 1 + (a - 1) * c - s)]
    return lfilter(b, [a + 1 - (a - 1) * c + s, 2 * (a - 1 - (a + 1) * c), a + 1 - (a - 1) * c - s], x)


# what is measured ----------------------------------------------------------------------

def looks(x):
    """Every 5 ms: how strong each part of the spectrum is, and its exact frequency."""
    x = np.pad(x, (FFT // 2, FFT))
    at = np.arange(0, len(x) - FFT, HOP)
    X = np.empty((len(at), FFT // 2 + 1), np.complex64)
    w = np.hanning(FFT) * 2 / FFT * 2
    for s in range(0, len(at), 2000):
        X[s:s + 2000] = np.fft.rfft(x[at[s:s + 2000, None] + np.arange(FFT)] * w, axis=1)
    return X


def partial(X, first, last, f):
    """dB and Hz of what is close to a frequency, from one look to another."""
    b = int(round(f * FFT / SR))
    p = X[max(first, 1) - 1:last + 1, b]
    turn = np.angle(p[1:] * np.conj(p[:-1])) - 2 * np.pi * f * HOP / SR
    return db(p[1:]), f + np.angle(np.exp(1j * turn)) * SR / (2 * np.pi * HOP)


def blows(x):
    """Each millisecond, how much appears that was not there."""
    n, hop = 384, 48
    x = np.pad(x, (n // 2, n))
    at = np.arange(0, len(x) - n, hop)
    S = np.log1p(3000 * np.abs(np.fft.rfft(x[at[:, None] + np.arange(n)] * np.hanning(n), axis=1)) / n)
    return np.maximum(S[3:] - S[:-3], 0).sum(1)


def free(notes, i, count, parts=10):
    """The partials of a note, and in which looks no other note has one near."""
    me = notes[i]
    first = me['on'] // HOP + 1
    ks, clear = [], []
    for k in range(1, parts + 1):
        f = hertz(me['key']) * k
        if f > 6000:
            break
        ok = np.ones(count, bool)
        for j, o in enumerate(notes):
            if j == i or o['string'] == me['string']:
                continue
            q = max(1, round(f / hertz(o['key'])))
            if q <= 10 and abs(hertz(o['key']) * q - f) < 45:
                # a look sees 21 ms to each side, and what is stopped takes some time to be gone
                ok[max(0, o['on'] // HOP - 4 - first):max(0, (o['stop'] + int(.1 * SR)) // HOP - first)] = False
        if ok.sum() >= 6:
            ks.append(k)
            clear.append(ok)
    return ks, np.array(clear)


def measure(real, notes, all_, flux, lag):
    """Puts in each note what the person did with it."""
    X = looks(real)
    told = dict(start=0, strength=0, pitch=0, stop=0)
    player = Player(all_, 5)
    alones = []
    for i, n in enumerate(notes):
        # the start: the strongest blow close to what the MIDI says, once its delay is out
        at = int(round((n['midi'] + lag) * 1000))
        a = max(0, at - 14)
        part = flux[a:at + 15]
        if len(part) > 5:
            good = part * np.exp(-.5 * ((np.arange(a, a + len(part)) - at) / 9) ** 2)
            j = int(np.argmax(good))
            around = np.median(flux[max(0, at - 150):at + 150])
            if part[j] > 2 * around:
                at = a + j
                told['start'] += 1
        n['on'] = max(0, int((at / 1000 - .0015) * SR) - 144)
        n['stop'] = int((n['midi_end'] + lag) * SR)
    for s in range(6):
        mine = [n for n in notes if n['string'] == s]
        for a, b in zip(mine, mine[1:]):
            b['on'] = max(b['on'], a['on'] + 960)
            a['last'] = b['on']
            a['stop'] = min(a['stop'], b['on'])
    for i, n in enumerate(notes):
        n['stop'] = max(n['stop'], n['on'] + 1440)
    for i, n in enumerate(notes):
        until = min(n.get('last', len(real)), n['stop'] + int(.35 * SR), len(real))
        # the same note alone, played by us as it is and without stop
        alone = dict(n, on=4800, stop=4800 + 20 * SR, asked=0.0, bend=0.0, falls=0.0)
        long = until - n['on'] + 9600
        ours = player.string(n['string'], [alone], long)
        Y = looks(wood(ours) * .62)
        first, last = n['on'] // HOP, min(until // HOP, len(X) - 2)
        count = last - first
        ks, clear = free(notes, i, max(count, 0))
        shift = 4800 // HOP
        n.update(asked=None, bend=0.0, falls=260.0)
        alones.append((first, np.abs(Y[shift:shift + max(count, 8), :TOP]).astype(np.float32) ** 2))
        if count < 8 or not ks:
            continue
        R = [partial(X, first + 1, last, hertz(n['key']) * k) for k in ks]
        O = [partial(Y, shift + 1, shift + count, hertz(n['key']) * k) for k in ks]
        m = min(min(len(r[0]) for r in R), min(len(o[0]) for o in O))
        ra, rf = np.array([r[0][:m] for r in R]), np.array([r[1][:m] for r in R])
        oa, of = np.array([o[0][:m] for o in O]), np.array([o[1][:m] for o in O])
        clear = clear[:, :m]
        # pitch: what is there minus what our recording already does
        top = ra.max()
        cents = 1200 * np.log2(np.maximum(rf, 1) / np.maximum(of, 1))
        good = clear & (ra > top - 30) & (oa > oa.max() - 40) & (np.abs(cents) < 90)
        weight = np.where(good, lin(ra) * np.arange(1, len(ks) + 6)[:len(ks), None], 0)
        total = weight.sum(0)
        curve = np.where(total > 0, (weight * cents).sum(0) / np.maximum(total, 1e-12), np.nan)
        curve[:4] = np.nan  # the blow has no pitch
        curve[max(5, (n['stop'] - n['on']) // HOP - 3):] = np.nan
        ok = np.nonzero(~np.isnan(curve))[0]
        if len(ok) >= 6:
            v = np.interp(np.arange(m), ok, curve[ok])
            v = np.array([np.median(v[max(0, q - 4):q + 5]) for q in range(m)])
            v = np.convolve(np.pad(v, 4, mode='edge'), np.hanning(11)[1:-1] / np.hanning(11).sum(), 'valid')
            n['bend'] = np.interp(np.arange(0, m * HOP, STEP), np.arange(m) * HOP, v) / 100
            n['cents'] = float(np.median(v))
            told['pitch'] += 1
        # stop: where what is heard leaves what our string would go on doing
        lo = max(6, (n['stop'] - n['on']) // HOP - 40)
        whole = clear[:, max(4, lo - 30):].all(1)
        best = None
        if whole.any():
            e = 10 * np.log10((lin(ra[whole]) ** 2).sum(0)) - 10 * np.log10((lin(oa[whole]) ** 2).sum(0))
        if whole.any() and m - lo > 8:
            t = np.arange(m)
            base = np.median(e[max(4, lo - 30):max(lo, 10)])
            for q in range(lo, m - 4):
                for r in (60, 100, 150, 220, 320, 450):
                    fit = base - np.minimum(np.maximum(t - q, 0) * r * HOP / SR, 30)
                    err = np.abs(e[lo:] - fit[lo:]).mean()
                    if best is None or err < best[0]:
                        best = err, q, r
            still = np.abs(e[lo:] - base).mean()
            if best[0] < still * .7 and best[0] < 6:
                n['stop'] = n['on'] + best[1] * HOP + 288  # it finds them 6 ms early: `check.py`
                n['falls'] = float(best[2])
                told['stop'] += 1
            elif still < 4 and 'last' in n:
                n['stop'] = n['last']  # nobody stopped it: the next stroke did
                told['stop'] += 1
    wrote = lambda n: (.35 + .6 * n['vel'] / 127 - .8) * 25
    # what is stopped still takes a moment to be gone; and a real string does not fall as ours,
    # so what comes after the first 0.3 s has its own strength, that nobody asks for
    parts, whose = [], []
    for i, (n, (a, P)) in enumerate(zip(notes, alones)):
        end = max(8, (n['stop'] - n['on']) // HOP)
        P = P * np.minimum(1, 10 ** (-np.maximum(np.arange(len(P)) - end, 0) * n['falls'] * HOP / SR / 10))[:, None]
        P = P[:end + 40]
        for lo, hi in ((0, 60), (60, 160), (160, 400), (400, 4000)):
            if len(P) > lo:
                parts.append((a + lo, P[lo:hi]))
                whose.append(i if lo == 0 else -1)
    whose = np.array(whose)
    g, own = strengths(np.abs(X[:, :TOP]) ** 2, parts, np.zeros(len(parts)))
    g, own = g[whose >= 0], own[whose >= 0]
    told['strength'] = int((own > .4).sum())
    # the other guitar and its jack are louder or softer: that is not the hand
    wants = np.array([wrote(n) for n in notes])
    strings = np.array([n['string'] for n in notes])
    middle = lambda who: float(np.median((g - wants)[who]))
    more = np.array([middle((strings == s) & (own > .4)) if ((strings == s) & (own > .4)).sum() >= 6 else middle(own > .4) for s in strings])
    g -= more
    # what can hardly be heard apart is as strong as the MIDI says for the others
    v = np.array([n['vel'] for n in notes])
    line = np.polyfit(v, np.clip(g, -30, 12), 1, w=own)
    told['agrees'] = round(float(np.corrcoef(v[own > .4], g[own > .4])[0, 1]), 2)
    g = own * np.clip(g, -30, 12) + (1 - own) * np.polyval(line, v)
    for i, n in enumerate(notes):
        n['asked'], n['more'], n['own'] = float(np.clip(g[i], -30, 9)), float(more[i]), float(own[i])
    return told


def strengths(V, alones, start):
    """How strong each note is, in dB over ours: all of them together have to give what is
    heard, through a colour that is the same for all. And how much of each is only its own."""
    V = V * (np.arange(TOP) * SR / FFT > 60)
    V = V + 1e-9 * V.max()
    g, colour = 10 ** (start / 10), np.ones(V.shape[1])
    f = np.arange(TOP) * SR / FFT
    near = np.exp(-.5 * (np.log2(np.maximum(f, 20)[:, None] / np.maximum(f, 20)) / .17) ** 2)
    keep = [(a, P[:max(0, len(V) - a)] * (f > 60)) for a, P in alones]

    def whole():
        out = np.full(V.shape, 1e-9 * V.max())
        for (a, P), k in zip(keep, g):
            out[a:a + len(P)] += k * P
        return out

    for turn in range(60):
        # without the root the strongest ones would be the only ones that count
        H = whole() * colour
        W = H ** -.5
        for i, (a, P) in enumerate(keep):
            C = P * colour * W[a:a + len(P)]
            g[i] *= ((C * V[a:a + len(P)] / H[a:a + len(P)]).sum() / (C.sum() + 1e-12) + 1e-9) ** .7
        if turn % 5 == 4:
            busy = H.sum(1) > np.percentile(H.sum(1), 20)
            up, down = (near @ v[busy].sum(0) for v in (np.sqrt(V), np.sqrt(H)))
            colour *= np.clip(up / down, .3, 3) ** 1.4
            # how loud goes in the notes, and the colour has none of it
            k = np.exp(np.log(colour[4:]).mean())
            colour /= k
            g *= k
    H = whole()
    own = np.array([(P * k * P / H[a:a + len(P)]).sum() / (P.sum() + 1e-12) for (a, P), k in zip(keep, g)])
    # the colour is of that guitar and we do not put it: what counts is how loud it was heard
    g = np.array([k * (P * colour).sum() / (P.sum() + 1e-12) for (a, P), k in zip(keep, g)])
    return 10 * np.log10(g + 1e-9), np.clip(own, 0, 1)


def piece(job):
    midi, beside, out, name = job
    spec = importlib.util.spec_from_file_location('beside', os.path.join(HERE, '..', 'beside.py'))
    tool = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(tool)
    file = next(f for f in os.listdir(midi) if f.endswith(f'_{name}.mid'))
    raw = [n for n in tool.notes_of(os.path.join(midi, file)) if n[1] - n[0] > .05 or n[3] > 20]
    x, sr = sf.read(os.path.join(beside, name + '.di.wav'))
    assert sr == SR
    x, long = x[:, 0], len(x) // STEP * STEP
    all_ = Recorded(os.path.join(HERE, '..', '..', '..', 'library', 'guitars', 'mahogany.guitar'))
    notes = [dict(midi=a, midi_end=b, key=k, vel=v, string=5 - ch) for a, b, k, v, ch in raw if k >= OPEN[5 - ch] and a < long / SR - .1]
    lost = len(raw) - len(notes)
    # the same notes as the module had, with this player
    same = [dict(n, on=int(n['midi'] * SR), stop=int(max(n['midi_end'], n['midi'] + .05) * SR), asked=(.8 * (.35 + .6 * n['vel'] / 127 - .8) / .8) * 25, falls=150.0, bend=0.0) for n in notes]
    for s in range(6):
        mine = [n for n in same if n['string'] == s]
        for a, b in zip(mine, mine[1:]):
            a['stop'] = min(a['stop'], b['on'])
    sf.write(f'{out}/{name}.same.wav', Player(all_).guitar(same, long), SR, subtype='FLOAT')
    flux = blows(x)
    lags = np.arange(-60, 61)
    base = np.array([int(n['midi'] * 1000) for n in notes])
    score = [flux[np.clip(base + l, 0, len(flux) - 1)].mean() for l in lags]
    lag = lags[int(np.argmax(score))] / 1000
    told = measure(x, notes, all_, flux, lag)
    y = Player(all_, 9).guitar(notes, long)
    sf.write(f'{out}/{name}.hand.wav', y, SR, subtype='FLOAT')
    json.dump([{k: (np.round(v[::15], 3).tolist() if isinstance(v, np.ndarray) else v) for k, v in n.items()} for n in notes], open(f'{out}/{name}.hand.json', 'w'))
    moved = np.array([n['on'] / SR + .0045 - n['midi'] - lag for n in notes]) * 1000
    c = np.array([n['cents'] for n in notes if 'cents' in n])
    return f'{name}: {len(notes)} notes ({lost} left out), MIDI late {-lag * 1000:.0f} ms, measured {told}; start moved {np.percentile(moved, [5, 50, 95]).round()} ms; strength {np.percentile([n["asked"] for n in notes], [5, 50, 95]).round(1)} dB; cents {np.percentile(c, [5, 50, 95]).round()}'


def main(midi, beside, out, *names):
    os.makedirs(out, exist_ok=True)
    with ProcessPoolExecutor(min(len(names), 12)) as e:
        for r in e.map(piece, [(midi, beside, out, n) for n in names]):
            print(r, flush=True)


if __name__ == '__main__':
    main(*sys.argv[1:])
