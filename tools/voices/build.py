"""Makes the voices of the Singer: build.py work out [voice…]

`work` has, for each voice, `align/<source>/s/*.wav|flac` (sentences that somebody
read) and `out/<source>/s/*.TextGrid` (when each sound happens, by the Montreal
Forced Aligner). See docs/resume.md for how to make them.

A voice is no recording: of each pair of sounds it keeps how the throat goes from
one to the other, as a spectral envelope and how much air there is, every 5 ms
(analysis of WORLD, by M. Morise). The program makes the sound from that.
"""
import glob, os, re, struct, sys
from collections import defaultdict
from concurrent.futures import ProcessPoolExecutor
import numpy as np, pyworld as pw, soundfile as sf

HOP = 0.005
POINTS = 100          # of the envelope, denser where the ear is
SR = 48000
FFT = 2048
AXIS = 700 * (np.expm1(np.linspace(0, np.log1p(20000 / 700), POINTS)))

VOICES = {
    # file: name, language, source, words for the panel, lowest and highest pitch of the reader
    "alba": ("Alba", "es", "es_F", "woman, from Spain", 120, 420),
    "bruno": ("Bruno", "es", "es_M", "man, from Spain", 65, 260),
    "skye": ("Skye", "en", "en_p318", "woman, from California", 110, 420),
    "cole": ("Cole", "en", "en_p360", "man, from the United States", 60, 240),
}

ES = {"a": "a", "ã": "a", "e": "e", "ẽ": "e", "i": "i", "ĩ": "i", "o": "o", "õ": "o", "u": "u", "ũ": "u", "j": "j", "w": "w", "p": "p", "t̪": "t", "t": "t", "k": "k", "c": "k", "b": "b", "d̪": "d", "d": "d", "ɡ": "g", "ɟ": "g",
      "β": "B", "v": "B", "ð": "D", "ɣ": "G", "tʃ": "C", "f": "f", "s": "s", "z": "s", "ʃ": "s", "θ": "T", "x": "x", "h": "x", "ç": "x", "m": "m", "ɱ": "m", "n": "n", "ŋ": "n", "ɲ": "J", "l": "l", "ʎ": "Y", "ʝ": "Y", "ɟʝ": "Y", "ɾ": "r", "r": "R"}
EN = {"AA": "a", "AE": "@", "AO": "O", "EH": "E", "ER": "3", "IH": "I", "IY": "i", "UH": "U", "UW": "u", "Y": "j", "W": "w", "HH": "h", "P": "p", "T": "t", "K": "k", "B": "b", "D": "d", "G": "g", "CH": "C", "JH": "J",
      "F": "f", "V": "v", "TH": "T", "DH": "D", "S": "s", "Z": "z", "SH": "S", "ZH": "Z", "M": "m", "N": "n", "NG": "N", "L": "l", "R": "r"}
TWO = {"AY": "A;", "AW": "Q:", "EY": "e;", "OW": "o:", "OY": "O;"}
VOWELS = {"es": "aeiou", "en": "a@^xEeIiOoUuAQ3"}
SOUNDS = {"es": "_aeioujwptkbdgBDGCfsTxmnJlYrR", "en": "_a@^xEeIiOoUuAQ3;:jwhptkbdgCJfvTDszSZmnNlr*"}
# what can take the place of what was never said
KIN = {"es": ["bB", "dD", "gG", "ij", "uw", "Yj", "rRl", "sT", "nmJ", "ptk", "xG"], "en": ["^x", "aO", "iI;j", "uU:w", "Eeo", "AaQ", "3r", "bv", "d*tD", "gk", "sz", "SZCJ", "fT", "mnN", "ptk", "h_"]}
STOPS = "ptkbdgCJ*"


def analyse(job):
    path, cache, low, high = job
    if not os.path.exists(cache):
        x, sr = sf.read(path)
        x = x if x.ndim == 1 else x[:, 0]
        assert sr == SR
        x = np.ascontiguousarray(x, dtype=np.float64)
        f0, t = pw.harvest(x, SR, f0_floor=low, f0_ceil=high, frame_period=HOP * 1000)
        f0 = pw.stonemask(x, f0, t, SR)
        sp = pw.cheaptrick(x, f0, t, SR, fft_size=FFT)
        ap = pw.code_aperiodicity(pw.d4c(x, f0, t, SR, fft_size=FFT), SR)
        bins = np.arange(FFT // 2 + 1) * SR / FFT
        env = np.array([np.interp(AXIS, bins, 10 * np.log10(s + 1e-14)) for s in sp])
        np.savez(cache, env=env.astype(np.float32), ap=ap.astype(np.float32), f0=f0.astype(np.float32))
    z = np.load(cache)
    return z["env"], z["ap"], z["f0"]


def phones(path, lang):
    """(sound, from, to, stressed) of a sentence."""
    text = open(path, encoding="utf8").read()
    tier = text[text.index('name = "phones"'):]
    out = []
    for a, b, p in re.findall(r"xmin = ([\d.]+) *\n\s*xmax = ([\d.]+) *\n\s*text = \"(.*?)\"", tier):
        a, b = float(a), float(b)
        if p in ("", "sil", "sp"):
            out.append(("_", a, b, 0))
        elif lang == "es":
            out.append((ES.get(p, "?"), a, b, 1))
        else:
            stress = p[-1] in "12"
            q = p.rstrip("012")
            if q in TWO:
                cut = a + (b - a) * 0.6
                out += [(TWO[q][0], a, cut, stress), (TWO[q][1], cut, b, 0)]
            elif q == "AH":
                out.append(("^" if stress else "x", a, b, stress))
            else:
                out.append((EN.get(q, "?"), a, b, stress))
    if lang == "en":
        v = VOWELS["en"] + ";:"
        for i in range(1, len(out) - 1):
            s, a, b, _ = out[i]
            if s in "td" and b - a < 0.05 and out[i - 1][0] in v and out[i + 1][0] in v:
                out[i] = ("*", a, b, 0)
            # in California caught is cot, but more keeps its own
            if s == "O" and out[i + 1][0] not in "r;":
                out[i] = ("a", a, b, out[i][3])
    return out


def loud(env):
    """How loud a frame is, in dB, without what is too low or too high."""
    band = (AXIS > 150) & (AXIS < 6000)
    return 10 * np.log10(np.mean(10 ** (env[..., band] / 10) * AXIS[band] ** 0.5, axis=-1))


def build(key, work, out):
    name, lang, source, about, low, high = VOICES[key]
    files = sorted(glob.glob(f"{work}/align/{source}/s/*.wav") + glob.glob(f"{work}/align/{source}/s/*.flac"))
    os.makedirs(f"{work}/world/{source}", exist_ok=True)
    jobs = [(f, f"{work}/world/{source}/{os.path.basename(f).rsplit('.', 1)[0]}.npz", low, high) for f in files]
    with ProcessPoolExecutor(24) as pool:
        seen = list(pool.map(analyse, jobs, chunksize=4))
    vowels = VOWELS[lang]
    said = []
    for (path, *_), (env, ap, f0) in zip(jobs, seen):
        grid = f"{work}/out/{source}/s/{os.path.basename(path).rsplit('.', 1)[0]}.TextGrid"
        if os.path.exists(grid):
            ph = [p for p in phones(grid, lang)]
            if ph and max(p[2] for p in ph) / HOP <= len(env) + 3:
                said.append((ph, env, ap, f0, loud(env)))
    frame = lambda t: int(round(t / HOP))

    # each vowel as it is when it lasts, and each of the others in its middle
    middles = defaultdict(list)
    for n, (ph, env, ap, f0, l) in enumerate(said):
        for i, (s, a, b, stress) in enumerate(ph):
            if s == "?" or b - a < 0.03:
                continue
            m0, m1 = frame(a + (b - a) * 0.3), max(frame(a + (b - a) * 0.7), frame(a + (b - a) * 0.3) + 1)
            if m1 >= len(env):
                continue
            middles[s].append((n, i, m0, m1, b - a, stress, env[m0:m1].mean(0), (f0[m0:m1] > 0).mean(), l[m0:m1].mean()))
    canon, level = {}, {}
    for s, all_ in middles.items():
        if s in vowels:
            good = [m for m in all_ if m[7] > 0.99 and m[4] >= 0.07 and (m[5] or lang == "es")] or [m for m in all_ if m[7] > 0.9] or all_
        else:
            good = all_
        shape = np.array([m[6] - m[8] for m in good])
        mid = np.median(shape, 0)
        far = np.sqrt(((shape - mid) ** 2).mean(1))
        # long, usual, and that moves little by itself
        cost = [far[k] - (30 * min(m[4], 0.16) if s in vowels else 0) + 0.6 * said[m[0]][1][m[2]:m[3]].std(0).mean() for k, m in enumerate(good)]
        canon[s] = good[int(np.argmin(cost))]
        level[s] = mid
    vowel_level = np.median([m[8] for s in vowels for m in middles[s]])
    # how much softer than its neighbours each sound is
    rest = {}
    for s, all_ in middles.items():
        if s in vowels:
            rest[s] = vowel_level + 0.35 * (np.median([m[8] for m in all_]) - vowel_level)
        else:
            near = []
            for n, i, _, _, _, _, _, _, lv in all_:
                ph = said[n][0]
                own = [frame((ph[k][1] + ph[k][2]) / 2) for k in (i - 1, i + 1) if 0 <= k < len(ph) and ph[k][0] in vowels]
                if own:
                    near.append(lv - np.mean([said[n][4][min(o, len(said[n][4]) - 1)] for o in own]))
            rest[s] = vowel_level + (np.median(near) if len(near) > 2 else np.median([m[8] for m in all_]) - vowel_level)
    rest["_"] = vowel_level - 70

    # the pairs: from the middle of one to the middle of the next
    usual = {s: np.median([m[4] for m in v]) for s, v in middles.items()}
    pairs = defaultdict(list)
    for n, (ph, env, ap, f0, l) in enumerate(said):
        for i in range(len(ph) - 1):
            (a, a0, a1, sa), (b, b0, b1, sb) = ph[i], ph[i + 1]
            if "?" in (a, b) or a == b:
                continue
            start = max(a0, a1 - 0.05) if a == "_" else a0 + (a1 - a0) * (0.35 if a in STOPS else 0.5)
            end = min(b1, b0 + 0.05) if b == "_" else b0 + (b1 - b0) * (0.35 if b in STOPS else 0.5)
            f, c, t = frame(start), frame(a1), frame(end) + 1
            if c - f < 2 or t - c < 2 or t >= len(env):
                continue
            cost = 0.0
            for s, x, at in ((a, a1 - a0, f), (b, b1 - b0, t - 1)):
                if s == "_":
                    continue
                cost += np.sqrt(((env[at] - l[at] - level[s]) ** 2).mean()) * (1.0 if s in vowels else 0.5)
                cost += 3 * abs(np.log(x / usual[s])) if x < usual[s] * 1.1 else 1.2 * abs(np.log(x / usual[s] / 1.1))
                if s in vowels:
                    cost += 6 * (f0[max(at - 1, 0):at + 2] <= 0).any() + (0 if (sa if s == a else sb) or s == "x" else 2.0)
            pairs[a, b].append((cost, n, f, c, t))
    sounds = SOUNDS[lang]
    frames, units, table = [], [], {}

    def put(env, ap, voiced, cut):
        at = len(frames)
        for e, p, v in zip(env, ap, voiced):
            frames.append((e, p, v))
        units.append((at, len(env), cut))
        return len(units) - 1

    def smooth(v):
        return np.convolve(np.pad(v.astype(float), 1, mode="edge"), [0.25, 0.5, 0.25], "valid")

    made = 0
    for a in sounds:
        for b in sounds:
            if a == b or (a, b) not in pairs:
                continue
            _, n, f, c, t = min(pairs[a, b])
            ph, env, ap, f0, l = said[n]
            e = env[f:t].copy()
            # both ends as loud as their sound usually is
            off = [np.clip(rest[s] - l[k], -14, 14) if s != "_" else None for s, k in ((a, f), (b, t - 1))]
            if a in STOPS and off[1] is not None: off[0] = off[1]
            if b in STOPS and off[0] is not None: off[1] = off[0]
            off = [o if o is not None else (off[1 - k] or 0) for k, o in enumerate(off)]
            e += np.linspace(off[0], off[1], len(e))[:, None]
            if a == "_": e[: c - f] += np.linspace(-40, 0, c - f)[:, None]
            if b == "_": e[c - f:] += np.linspace(0, -40, t - c)[:, None]
            table[a, b] = put(e, ap[f:t], smooth(f0[f:t] > 0), c - f)
            made += 1
    holds = {}
    for s in sounds:
        if s == "_" or s not in canon:
            continue
        n, i, m0, m1, *_ = canon[s]
        ph, env, ap, f0, l = said[n]
        if s in vowels:
            m0, m1 = frame(ph[i][1] + (ph[i][2] - ph[i][1]) * 0.25), frame(ph[i][1] + (ph[i][2] - ph[i][1]) * 0.75)
        e = env[m0:m1] + (rest[s] - l[m0:m1])[:, None]
        holds[s] = put(e, ap[m0:m1], np.ones(m1 - m0) if s in vowels else smooth(f0[m0:m1] > 0), 0)
    # the pairs that nobody said: the nearest that somebody did
    kin = lambda s: [s] + [k for g in KIN[lang] if s in g for k in g if k != s]
    borrowed = lost = 0
    for a in sounds:
        for b in sounds:
            if a == b or (a, b) in table:
                continue
            found = next((table[x, y] for x in kin(a) for y in kin(b) if (x, y) in table), None)
            if found is not None:
                table[a, b] = found
                borrowed += 1
            else:
                lost += 1

    top = max(float(e.max()) for e, _, _ in frames)
    n = len(sounds)
    with open(f"{out}/{key}.voice", "wb") as f:
        head = f"{name}\t{lang}\t{about}\t{sounds}\t{vowels}".encode()
        f.write(b"PRODVOX1" + struct.pack("<HHHHI", len(head), POINTS, frames[0][1].shape[0], len(units), len(frames)) + head)
        f.write(struct.pack("<f", vowel_level - top))
        for a in sounds:
            f.write(struct.pack(f"<{n}H", *[table.get((a, b), 0xFFFF) if a != b else holds.get(a, 0xFFFF) for b in sounds]))
        for at, long, cut in units:
            f.write(struct.pack("<IHH", at, long, cut))
        # half a decibel each step, from the loudest of all
        env = np.array([e for e, _, _ in frames]) - top
        f.write(np.clip(np.round(-env * 2), 0, 255).astype(np.uint8).tobytes())
        f.write(np.clip(np.round(-np.array([p for _, p, _ in frames]) * 4), 0, 255).astype(np.uint8).tobytes())
        f.write(np.clip(np.round(np.array([v for _, _, v in frames]) * 255), 0, 255).astype(np.uint8).tobytes())
    print(f"{key}: {len(said)} sentences, {made} pairs, {borrowed} borrowed, {lost} never, {len(frames)} frames, {os.path.getsize(f'{out}/{key}.voice') / 1e6:.1f} MB; vowels " + " ".join(f"{s}:{canon[s][4] * 1000:.0f}ms" for s in vowels if s in canon))


if __name__ == "__main__":
    work, out, *who = sys.argv[1:]
    os.makedirs(out, exist_ok=True)
    for key in who or VOICES:
        build(key, work, out)
