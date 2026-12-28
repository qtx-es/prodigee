"""Makes the library of recorded instruments from collections that are free.

    pip install numpy scipy soundfile soxr py7zr
    python3 tools/library/build.py cache library [sound...]

It downloads into `cache` only the files that it needs, and writes in `library`
the sounds and `library.json`, which says how they are played. For each recording
it cuts the silence, finds its exact pitch, evens the layers of touch, and makes a
loop that is not heard if the note can be held."""
import json, os, re, sys, urllib.parse, urllib.request
os.environ.setdefault('OPENBLAS_NUM_THREADS', '1')
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor
import numpy as np
import soundfile as sf
import soxr
from scipy.signal import butter, fftconvolve, sosfilt
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sources as src

RANK = {n: i for i, n in enumerate('pppp ppp pp soft p mp medium med mf m f loud ff fff ffff'.split())}
NOTES = dict(c=0, d=2, e=4, f=5, g=7, a=9, b=11)
QUALITY = 0.5  # how much Vorbis squeezes: 0 is the best


def fetch(url, path):
    if not os.path.exists(path):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        for turn in range(4):
            try:
                with urllib.request.urlopen(url, timeout=60) as r:
                    data = r.read()
                break
            except OSError:
                if turn == 3:
                    raise
        with open(path + '.part', 'wb') as f:
            f.write(data)
        os.replace(path + '.part', path)
    return path


def listing(cache, repo):
    """The folders of a collection, with their files."""
    if repo in src.ARCHIVES:
        base = os.path.join(cache, repo)
        if not os.path.isdir(base):
            import py7zr
            with py7zr.SevenZipFile(fetch(src.ARCHIVES[repo], base + '.7z')) as z:
                assert not any(n.startswith('/') or '..' in n for n in z.getnames())
                z.extractall(base)
        return {'': {f: os.path.join(d, f) for d, _, fs in os.walk(base) for f in fs}}
    path = fetch(f'https://api.github.com/repos/{repo}/git/trees/HEAD?recursive=1', os.path.join(cache, repo, 'tree.json'))
    folders = {}
    for e in json.load(open(path))['tree']:
        folder, name = os.path.split(e['path'])
        folders.setdefault(folder, {})[name] = os.path.join(cache, repo, e['path'])
    return folders


def number(name):
    m = re.fullmatch(r'([A-Ga-g])(#|b)?(-?\d)', name)
    return NOTES[m[1].lower()] + {'#': 1, 'b': -1, None: 0}[m[2]] + 12 * (int(m[3]) + 1)


def rank(layer):
    return RANK[layer] if layer in RANK else int(layer)


def spread(values, n, skip=0):
    """`n` of them, from the first to the last."""
    values = sorted(values, key=rank)[skip:]
    if len(values) <= n:
        return values
    return [values[round(i * (len(values) - 1) / max(n - 1, 1))] if n > 1 else values[len(values) // 2] for i in range(n)]


def read(path):
    x, sr = sf.read(path, always_2d=True, dtype='float64')
    x = x[:, :2] if x.shape[1] > 1 else np.repeat(x, 2, 1)
    return (soxr.resample(x, sr, 48000, 'VHQ'), 48000) if sr > 48000 else (x, sr)


def level(x, sr, ms):
    n = max(1, int(sr * ms / 1000))
    p = np.cumsum(np.concatenate([[0], (x ** 2).mean(1)]))
    return np.sqrt(np.maximum(p[n:] - p[:-n], 0) / n)


def trim(x, sr, held):
    """From just before it sounds, without the rumble under the notes."""
    x = sosfilt(butter(2, 22, 'high', fs=sr, output='sos'), x, axis=0)
    e = level(x, sr, 3)
    # what is bowed or blown grows slowly: its start is higher over the noise
    start = np.argmax(e > e.max() * (0.06 if held else 0.03))
    before = int(sr * (0.012 if held else 0.0015))
    start = max(0, start - before)
    x = x[start:].copy()
    n = min(before, len(x)) or 1
    x[:n] *= np.linspace(0, 1, n)[:, None] ** 2
    return x


def pitch(x, sr, near, held):
    """How far, in semitones, it is from `near`, which can be an octave or two away."""
    a, b = (int(sr * t) for t in ((0.35, 1.6) if held else (0.06, 0.7)))
    y = x[a:min(b, len(x))].mean(1)
    if len(y) < sr // 8:
        y = x.mean(1)
    y = y - y.mean()
    n = len(y)
    F = np.fft.rfft(y, 2 * n)
    r = np.fft.irfft(np.abs(F) ** 2)[:n]
    p = np.concatenate([[0], np.cumsum(y ** 2)])
    lags = np.arange(n)
    # of 1 when it is the same as itself some samples later
    nsdf = 2 * r / np.maximum(p[n - lags] + (p[n] - p[lags]), 1e-12)
    def at(lag):
        w = max(2, int(lag * 0.045))
        i = int(lag)
        if i - w < 2 or i + w + 2 >= n * 0.8:
            return -1, lag
        k = i - w + np.argmax(nsdf[i - w:i + w + 1])
        c0, c1, c2 = nsdf[k - 1:k + 2]
        if k in (i - w, i + w) or c1 < max(c0, c2):
            return -1, lag
        return c1, k + 0.5 * (c0 - c2) / min(c0 - 2 * c1 + c2, -1e-12)
    best = None
    for octave in (-2, -1, 0, 1, 2):
        f = 440 * 2 ** ((near + 12 * octave - 69) / 12)
        good, lag = at(sr / f)
        # an octave under it is as good: the highest that is nearly the best wins
        if best is None or good > best[0] + 0.06 or (good > best[0] - 0.06 and good > 0.5):
            best = (good, lag, octave)
    good, lag, octave = best
    # many periods together say it better
    for m in (2, 4, 8, 16):
        g, l = at(lag * m)
        if g > good - 0.12:
            lag = l / m
        else:
            break
    return 69 + 12 * np.log2(sr / lag / 440) - near, good


def tail(x, sr, seconds):
    e = level(x, sr, 30)
    alive = np.nonzero(e > e.max() * 10 ** (-60 / 20))[0]
    n = min(len(x), int(seconds * sr), (alive[-1] if len(alive) else 0) + int(0.05 * sr))
    x = x[:n].copy()
    fade = min(n, max(int(0.02 * sr), int(n * 0.3)) if n >= int(seconds * sr) - 1 else int(0.05 * sr))
    x[-fade:] *= (np.cos(np.linspace(0, np.pi, fade)) * 0.5 + 0.5)[:, None]
    return x


def loop(x, sr, seconds):
    """Cuts it where it can go back without being heard, and melts both ends."""
    e = level(x, sr, 120)
    body = np.median(e[int(0.3 * sr):max(int(0.31 * sr), int(len(e) * 0.7))])
    steady = np.nonzero(e > body * 0.6)[0]
    first = int(0.45 * sr)
    last = min(steady[-1], len(x) - int(0.05 * sr), int(seconds * sr))
    w = int(0.045 * sr)
    if last - first < 1.0 * sr:
        first = int(0.2 * sr)
    if last - first < 0.5 * sr:
        return None
    mono = sosfilt(butter(2, 3500, 'low', fs=sr, output='sos'), x.mean(1))
    melt0 = int(min(0.35, (last - first) / sr / 4) * sr)
    first += melt0
    best = (-2, 0, 0)
    room = min(1.1 * sr, (last - first) * 0.45)
    for b in np.linspace(last - w - (last - first) * 0.18, last - w, 40).astype(int):
        a0, a1 = first, int(b - room)
        if a1 - a0 < 100:
            continue
        ref = mono[b - w:b + w]
        seg = mono[a0 - w:a1 + w]
        c = fftconvolve(seg, ref[::-1], 'valid')
        p = np.concatenate([[0], np.cumsum(seg ** 2)])
        norm = np.sqrt(np.maximum((p[2 * w:] - p[:-2 * w])[:len(c)] * (ref ** 2).sum(), 1e-18))
        c = c / norm
        k = int(np.argmax(c))
        if c[k] > best[0]:
            best = (float(c[k]), a0 + k, int(b))
    alike, a, b = best
    if b == 0:
        return None
    x = x.copy()
    # as loud when it comes back
    k = np.clip(np.median(e[max(0, a - w):a + w]) / max(np.median(e[max(0, b - 2 * w):b]), 1e-9), 0.6, 1.6)
    x[a:b] *= (k ** np.linspace(0, 1, b - a))[:, None]
    n = min(melt0, a)
    t = np.linspace(0, np.pi / 2, n)
    out, into = np.cos(t) ** 2, np.sin(t) ** 2
    r = max(alike, 0)
    norm = 1 / np.sqrt(out ** 2 + into ** 2 + 2 * r * out * into)
    x[b - n:b] = (x[b - n:b] * out[:, None] + x[a - n:a] * into[:, None]) * norm[:, None]
    more = int(0.03 * sr)
    x = np.concatenate([x[:b], x[a:a + more]])
    return x, a / len(x), b / len(x), alike


def write(path, x, sr, mono):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    side = np.sqrt(((x[:, 0] - x[:, 1]) ** 2).mean()) / max(np.sqrt((x ** 2).mean()), 1e-12)
    if mono or side < 0.02:
        x = x.mean(1, keepdims=True)
    with sf.SoundFile(path, 'w', sr, x.shape[1], format='OGG', subtype='VORBIS', compression_level=QUALITY) as f:
        for i in range(0, len(x), 4096):
            f.write(x[i:i + 4096])
    return os.path.getsize(path), len(x) / sr


def loudness(x, sr, held):
    y = sosfilt(butter(2, 90, 'high', fs=sr, output='sos'), x, axis=0)
    e = level(y, sr, 400 if held else 60)
    return 20 * np.log10(max(max(np.median(e), e.max() * 0.63) if held else e.max(), 1e-7))


def work(job):
    """One recording: from its files to its place in the library."""
    paths, out, j = job
    xs = [(read(p), g) for p, g in paths]
    sr = xs[0][0][1]
    n = max(len(x) for (x, _), _ in xs)
    # a gain, or one for each side
    x = sum(np.pad(x, ((0, n - len(x)), (0, 0))) * np.array(g) for (x, _), g in xs)
    x = trim(x, sr, j['loop'])
    r = dict(j, file=os.path.basename(out)[:-4])
    if j.get('note') is not None:
        r['off'], r['sure'] = pitch(x, sr, j['note'], j['loop'])
    made = loop(x, sr, j['seconds']) if j['loop'] else None
    if made:
        x, r['a'], r['b'], r['alike'] = made
    else:
        x = tail(x, sr, j['seconds'])
    r['loud'] = loudness(x, sr, bool(made))
    top = np.abs(x).max()
    x *= 0.89 / top
    r['gain'] = 20 * np.log10(top / 0.89)
    r['size'], r['long'] = write(out, x, sr, j['mono'])
    return r


def edges(n):
    """Where each layer of touch starts."""
    return [0.0] + [round((i / n) ** 0.75, 2) + 0.0037 for i in range(1, n)] + [1.0]


def pick(files, name, layers, turns, skip):
    """What matches, by note, layer and take."""
    found = {}
    for f in sorted(files):
        m = re.fullmatch(name, f)
        if m:
            g = m.groupdict()
            found.setdefault((g.get('n') or g.get('drum') or '', g.get('l') or '1', int(g.get('r') and (g['r'] if g['r'].isdigit() else ord(g['r'])) or 1)), files[f])
    return found


def plan(cache, s, trees):
    """The recordings that a sound needs."""
    jobs, wanted = [], []
    def add(paths, name, **j):
        jobs.append((paths, name, j))
    if s['kind'] == 'tuned':
        files = trees[s['repo']][s['folder']]
        found = pick(files, s['name'], 0, 0, 0)
        assert found, (s['key'], sorted(files)[:4])
        names = sorted({n for n, _, _ in found}, key=lambda n: number(n) if not n.isdigit() else int(n))
        chosen = []
        for n in names:
            k = int(n) * 3 if n.isdigit() else number(n)
            if not chosen or k >= chosen[-1][1] + s['step']:
                chosen.append((n, k))
        for n, k in chosen:
            for i, l in enumerate(spread({l for m, l, _ in found if m == n}, s['layers'], s['soft'])):
                for t, r in enumerate(sorted(r for m, o, r in found if (m, o) == (n, l))[:s['turns']]):
                    drum = n.isdigit()
                    add([(found[n, l, r], 1.0)], f"{n.lower().replace('#', 's')}_{i + 1}{'abcdefgh'[t]}", note=None if drum else k, drum=drum, place=k, layer=rank(l), turn=t, loop=s['loop'], seconds=s['seconds'], mono=s['mono'], piece=0)
    else:
        for q, p in enumerate(s['pieces']):
            found = [(pick(trees[p['repo']][folder], name[0] if name else p['name'], 0, 0, 0), g) for folder, g, *name in p['mics']]
            if p.get('sort'):
                found = by_force(found, p, cache)
            assert found[0][0], (s['key'], p['name'], sorted(trees[p['repo']][p['mics'][0][0]])[:4])
            for i, l in enumerate(spread({l for _, l, _ in found[0][0]}, p['layers'], p['soft'])):
                for t, r in enumerate(sorted(r for _, o, r in found[0][0] if o == l)[:p['turns']]):
                    add([(f['', l, r], g) for f, g in found if ('', l, r) in f], f"k{p['keys'][0]}_{i + 1}{'abcdefgh'[t]}", note=None, place=0, layer=rank(l), turn=t, loop=False, seconds=p['seconds'], mono=False, piece=q)
    return jobs


def by_force(found, p, cache):
    """Hits that only have a number: from the softest to the hardest, in layers."""
    def bring(path):
        owner, name, rest = os.path.relpath(path, cache).split(os.sep, 2)
        return fetch(f'https://raw.githubusercontent.com/{owner}/{name}/HEAD/' + urllib.parse.quote(rest), path)
    def force(hit):
        # some takes are empty
        e = level(read(bring(found[0][0][hit]))[0], 48000, 5)
        return e.max() if len(e) else 0.0
    with ThreadPoolExecutor(8) as pool:
        hits = sorted(found[0][0], key=dict(zip(found[0][0], pool.map(force, found[0][0]))).get)
        hits = [h for h in hits if force(h) > 1e-4]
    groups = [list(g) for g in np.array_split(np.arange(len(hits)), min(p['layers'], len(hits)))]
    # the ones in the middle of each group are the most alike
    name = {}
    for i, group in enumerate(groups):
        cut = max(0, len(group) - p['turns'])
        for t, h in enumerate(group[cut // 2:cut // 2 + p['turns']]):
            name[hits[h]] = ('', str(i + 1), t + 1)
    return [({name[h]: path for h, path in f.items() if h in name}, g) for f, g in found]


def zones(s, rows):
    """Puts each recording under its keys and its touch."""
    out = []
    if s['kind'] == 'tuned':
        # the names of some collections are an octave or two away from the pitch
        offs = [round(r['off'] / 12) for r in rows if r.get('sure', 0) > 0.6]
        octave = s['octave'] if s['octave'] is not None else (int(np.median(offs)) if offs else 0)
        for r in rows:
            # a strong harmonic can take the place of the note, and it is as good for the cents
            r['cents'] = None if r['drum'] or r['sure'] < 0.7 else r['off'] - 12 * round(r['off'] / 12)
        sure = [r['cents'] for r in rows if r['cents'] is not None and abs(r['cents']) < 0.8]
        usual = float(np.median(sure)) if sure else 0.0
        for r in rows:
            if r['drum']:
                r['root'] = src.DRUMS[r['place'] // 3]
                continue
            fine = r['cents'] is not None and abs(r['cents']) < 0.8
            if not fine and s['tune']:
                # as the other takes of the same note, or as the whole instrument
                same = [o['cents'] for o in rows if o['note'] == r['note'] and o['cents'] is not None and abs(o['cents']) < 0.8]
                print(f"   {s['key']} {r['file']}: its pitch is not clear ({r['off']:+.2f}, {r['sure']:.2f})")
                r['cents'] = float(np.median(same)) if same else usual
            r['root'] = r['note'] + 12 * octave + (r['cents'] if s['tune'] else 0.0)
        roots = sorted({round(r['root']) for r in rows})
        # how loud each layer is along the keyboard, without what each take has of its own
        kinds = sorted({r['layer'] for r in rows})
        for layer in kinds:
            mine = [r for r in rows if r['layer'] == layer]
            k = np.array([r['root'] for r in mine])
            y = np.array([r['loud'] for r in mine])
            fit = np.polyval(np.polyfit(k, y, 2 if len(set(k)) > 5 else 0), k) if len(k) > 1 else y
            for r, f in zip(mine, fit):
                # some of the slope of the real one stays, and some of the character of each note
                middle = float(np.median(fit))
                r['even'] = float(np.clip((f - middle) * 0.35, -3, 3)) - float(np.clip(r['loud'] - f, -8, 8)) * 0.85 - float(f)
        for r in rows:
            i = roots.index(round(r['root']))
            low = max(0, roots[0] - s['reach']) if i == 0 else (roots[i - 1] + roots[i]) // 2 + 1
            high = min(127, roots[-1] + s['reach']) if i == len(roots) - 1 else (roots[i] + roots[i + 1]) // 2
            r['keys'] = [(low, high)]
    else:
        for q, p in enumerate(s['pieces']):
            mine = [r for r in rows if r['piece'] == q]
            for r in mine:
                same = [o['loud'] for o in mine if o['layer'] == r['layer']]
                r['even'] = p['gain'] - float(np.median(same)) * 0.7 - r['loud'] * 0.3
                r['keys'] = [(k, k) for k in p['keys']]
                r['pan'], r['choke'] = p['pan'], p['choke']
    turns = {}
    for r in rows:
        for low, high in r['keys']:
            same = [o for o in rows if o['keys'] == r['keys'] and o['piece'] == r['piece']]
            layers = sorted({o['layer'] for o in same})
            i = layers.index(r['layer'])
            at = edges(len(layers))
            z = dict(take=f"library/{s['key']}/{r['file']}", root=round(r['root'], 3) if s['kind'] == 'tuned' else low, low=low, high=high, soft=round(at[i], 4), hard=round(at[i + 1], 4), gain=round(r['gain'] + r['even'] - 18, 2))
            if sum(o['layer'] == r['layer'] for o in same) > 1:
                z['turn'] = turns.setdefault((low, r['layer']), len(turns) % 250 + 1)
            if r.get('a'):
                z.update(looping='forward', loop_start=round(r['a'], 7), loop_end=round(r['b'], 7))
            for k in ('pan', 'choke'):
                if r.get(k):
                    z[k] = r[k]
            out.append(z)
    return out


def main():
    dry = '--plan' in sys.argv
    cache, library, *only = [a for a in sys.argv[1:] if a != '--plan']
    only = set(only)
    index = os.path.join(library, 'library.json')
    old = {s['key']: s for s in json.load(open(index))['sounds']} if os.path.exists(index) else {}
    todo = [s for s in src.SOUNDS if not only or s['key'] in only]
    repos = {s['repo'] for s in todo if 'repo' in s} | {p['repo'] for s in todo for p in s.get('pieces', [])}
    with ThreadPoolExecutor(8) as pool:
        trees = dict(zip(sorted(repos), pool.map(lambda r: listing(cache, r), sorted(repos))))
    jobs, wrong = [], 0
    for s in todo:
        try:
            jobs += [(s, p, n, j) for p, n, j in plan(cache, s, trees)]
        except (AssertionError, KeyError) as e:
            wrong += 1
            print('not found:', e)
    if wrong:
        sys.exit(1)
    need = {p for _, paths, _, _ in jobs for p, _ in paths if not os.path.exists(p)}
    print(len(jobs), 'recordings,', len(need), 'files to download')
    if dry:
        return
    def bring(path):
        owner, name, rest = os.path.relpath(path, cache).split(os.sep, 2)
        fetch(f'https://raw.githubusercontent.com/{owner}/{name}/HEAD/' + urllib.parse.quote(rest), path)
    with ThreadPoolExecutor(24) as pool:
        list(pool.map(bring, sorted(need)))
    for s in todo:
        folder = os.path.join(library, s['key'])
        for f in os.listdir(folder) if os.path.isdir(folder) else []:
            os.remove(os.path.join(folder, f))
    with ProcessPoolExecutor(min(20, os.cpu_count())) as pool:
        rows = list(pool.map(work, [(p, os.path.join(library, s['key'], n + '.ogg'), j) for s, p, n, j in jobs], chunksize=4))
    for s in todo:
        mine = [r for (o, *_), r in zip(jobs, rows) if o is s]
        z = zones(s, mine)
        repos = sorted({s['repo']} if 'repo' in s else {p['repo'] for p in s['pieces']})
        old[s['key']] = dict(key=s['key'], title=s['title'], group=s['group'], about=s['about'], kit=s['kind'] == 'kit', level=old.get(s['key'], {}).get('level', -3.0), params=s['params'], credits=repos, zones=z)
        if s['kind'] == 'kit':
            old[s['key']]['pieces'] = [[s['names'][k], k] for k in sorted({o['low'] for o in z})]
        loops = [r['alike'] for r in mine if 'alike' in r]
        print(f"{s['key']:16} {len(mine):4} recordings {sum(r['long'] for r in mine):6.0f} s {sum(r['size'] for r in mine) / 1e6:6.1f} MB  keys {min(x['low'] for x in z)}-{max(x['high'] for x in z)}" + (f"  loops {min(loops):.2f} {np.median(loops):.2f}, {len(mine) - len(loops)} without" if any(r['loop'] for r in mine) else ''))
    for m in src.MIXES:
        if all(k in old for k, _, _ in m['parts']):
            z = [dict(o, low=max(o['low'], a), high=min(o['high'], b)) for k, a, b in m['parts'] for o in old[k]['zones']]
            z = [o for o in z if o['low'] <= o['high']]
            for i, o in enumerate(z):
                if 'turn' in o:
                    o['turn'] = 1 + (o['low'] * 7 + int(o['soft'] * 100) * 31) % 250
            old[m['key']] = dict(key=m['key'], title=m['title'], group=m['group'], about=m['about'], kit=False, level=old.get(m['key'], {}).get('level', -3.0), params=m['params'], credits=sorted({c for k, _, _ in m['parts'] for c in old[k]['credits']}), zones=z)
    order = [s['key'] for s in src.SOUNDS] + [m['key'] for m in src.MIXES]
    groups = list(dict.fromkeys(s['group'] for s in src.SOUNDS))
    sounds = sorted((old[k] for k in order if k in old), key=lambda s: groups.index(s['group']))
    used = {c for s in sounds for c in s['credits']}
    credits = {k: dict(name=n, author=a, license=l, url=src.ARCHIVES.get(k, f'https://github.com/{k}')) for k, (n, a, l) in src.CREDITS.items() if k in used}
    with open(index, 'w') as f:
        f.write('{"credits": ' + json.dumps(credits, indent=1, ensure_ascii=False) + ',\n"sounds": [\n' + ',\n'.join(json.dumps(s, ensure_ascii=False) for s in sounds) + '\n]}\n')
    with open(os.path.join(library, 'CREDITS.md'), 'w') as f:
        f.write('# Where these recordings come from\n\nThey were cut, tuned, evened, looped and compressed by `tools/library/build.py`. Thanks to all who recorded them and gave them away. Those of CC BY ask that this list goes with them.\n\n| Collection | By | License |\n|---|---|---|\n')
        for c in credits.values():
            f.write(f"| [{c['name']}]({c['url']}) | {c['author']} | {c['license']} |\n")


if __name__ == '__main__':
    main()
