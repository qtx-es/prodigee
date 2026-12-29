"""Does a network play more like a person than dice do?

    python -I tools/guitar/hand/train.py table.npz out [player left out] [seconds]

One player is for the test and never seen; the one before says when to stop. Compared, by how
likely they find what that player did (nats, of each number and of a whole note: less is better):
  today   the dice of `real_guitar.rs`, where they have one
  alone   dice as wide as people's, each one by itself
  note    a small network that only sees the note that it plays
  net     the notes around, and what came out for those before

It is told which kind of music it is and who plays, and in a part of what it learns from it is not:
so it can play as any of them, or as nobody in particular. With `all` as the player left out it
learns from the six of them, for the program, and one piece of each ten says when to stop."""
import json, os, sys, time
import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F

# rate and beginning of the vibrato are in one note of a hundred: nothing is learnt from them here
PLAYED = ['late', 'strum', 'force', 'press', 'settle', 'depth', 'stop', 'falls']
# how finely each one was measured: without this, a number that repeats would be worth anything
STEP = dict(late=1, strum=1, force=.3, press=1, settle=1, depth=1, rate=.25, begins=.02, stop=5, falls=20)
SEEN, D, MIX = 16, int(os.environ.get('WIDE', 192)), 6
DROP = float(os.environ.get('DROP', .15))
GPU = 'cuda'
KINDS = ['BN', 'Funk', 'Jazz', 'Rock', 'SS']  # bossa, funk, jazz, rock, and who sings with a guitar
HOW = len(KINDS) + 6


def written(T, c, tempo=1.0, up=0):
    """What a score says of each note, as numbers of a similar size."""
    v = lambda k: T[:, c[k]]
    second = 60 / (v('tempo') * tempo)
    beat, chord = v('beat'), v('chord')
    n = len(T)
    since, after = np.full(n, 4.0), np.full(n, 4.0)
    same, jump, leap = np.full(n, 4.0), np.zeros(n), np.zeros(n)
    firsts = np.unique(chord, return_index=True)[1]
    b, which = beat[firsts], np.searchsorted(chord[firsts], chord)
    gaps = np.diff(b)
    since[which > 0] = gaps[which[which > 0] - 1]
    after[which < len(b) - 1] = gaps[which[which < len(b) - 1]]
    last = {}
    for i in range(n):
        s = int(v('string')[i])
        if s in last:
            same[i], jump[i] = beat[i] - beat[last[s]], v('key')[i] - v('key')[last[s]]
        last[s] = i
    leap[1:] = np.diff(v('key'))
    log = lambda x: np.log(np.maximum(x, .02))
    fret = np.where(v('fret') > 0, np.maximum(v('fret') + up, 1), 0)
    turn = lambda x: [np.sin(2 * np.pi * x), np.cos(2 * np.pi * x)]
    out = [v('string') == s for s in range(6)] + [fret / 10, fret == 0, log(v('length')), log(v('length') * second), log(since * second), log(after * second), log(same * second), jump / 5, leap / 12, v('many') / 3, v('place') / 3, v('many') == 1, v('place') == 0, v('grid') == 3, np.log(second), v('tied'), v('solo')] + turn(beat) + turn(beat * 2) + turn(beat / 4)
    return np.stack([np.asarray(o, np.float32) for o in out], 1)


def how(name, player=True):
    """Which music and who, as numbers: all of them 0 is anybody."""
    v = np.zeros(HOW, np.float32)
    v[next(i for i, k in enumerate(KINDS) if name.split('_')[1].startswith(k))] = 1
    if player:
        v[len(KINDS) + int(name[:2])] = 1
    return v


def with_how(x, v):
    return np.concatenate([x, np.repeat(v[None], len(x), 0)], 1)


def played(T, c):
    Y = np.stack([T[:, c[k]] for k in PLAYED], 1)
    # a chord is late as a whole, and only what is one has strings to cross
    Y[T[:, c['place']] > 0, 0] = np.nan
    Y[T[:, c['many']] < 2, 1] = np.nan
    return Y


class Dice(nn.Module):
    """All of the numbers of a note together: each one knows those before it."""

    def __init__(self, wide, together=True):
        super().__init__()
        self.together = together
        n = len(PLAYED)
        self.all = nn.ModuleList(nn.Sequential(nn.Linear(wide + (2 * i if together else 0), 96), nn.GELU(), nn.Linear(96, 3 * MIX)) for i in range(n))
        for m in self.all:
            nn.init.normal_(m[2].weight, std=.01)
            m[2].bias.data = torch.cat([torch.zeros(MIX), torch.linspace(-1.5, 1.5, MIX), torch.full((MIX,), -.3)])

    def one(self, i, h, y, ok):
        if self.together and i:
            h = torch.cat([h, y[..., :i], ok[..., :i].float()], -1)
        a, m, s = self.all[i](h).chunk(3, -1)
        return F.log_softmax(a, -1), m, s.clamp(-4, 2)

    def forward(self, h, y, ok):
        out = []
        for i in range(len(PLAYED)):
            a, m, s = self.one(i, h, y, ok)
            z = (y[..., i:i + 1] - m) * torch.exp(-s)
            out.append(-torch.logsumexp(a - s - .5 * z * z - .918939, -1))
        return torch.stack(out, -1)

    def throw(self, h, ok):
        # what a note does not have is not thrown, as when it was learnt
        y = h.new_zeros(*h.shape[:-1], len(PLAYED))
        for i in range(len(PLAYED)):
            a, m, s = self.one(i, h, y, ok)
            k = torch.distributions.Categorical(logits=a).sample()[..., None]
            y[..., i] = (m.gather(-1, k) + torch.exp(s.gather(-1, k)) * torch.randn_like(k, dtype=h.dtype))[..., 0] * ok[..., i]
        return y


class Layer(nn.Module):
    def __init__(self, d, heads=6):
        super().__init__()
        heads = min(heads, d // 32)
        self.heads = heads
        self.a, self.b = nn.LayerNorm(d), nn.LayerNorm(d)
        self.q, self.o = nn.Linear(d, 3 * d), nn.Linear(d, d)
        self.f = nn.Sequential(nn.Linear(d, 2 * d), nn.GELU(), nn.Linear(2 * d, d))
        self.near = nn.Parameter(torch.zeros(heads, 2 * SEEN + 1))
        self.drop = nn.Dropout(DROP)

    def forward(self, x, mask, far):
        B, N, D_ = x.shape
        q, k, v = self.q(self.a(x)).view(B, N, 3, self.heads, -1).permute(2, 0, 3, 1, 4)
        bias = self.near[:, far][None].masked_fill(~mask[:, None], -1e9)
        x = x + self.drop(self.o(F.scaled_dot_product_attention(q, k, v, attn_mask=bias).transpose(1, 2).reshape(B, N, D_)))
        return x + self.drop(self.f(self.b(x)))


class Net(nn.Module):
    def __init__(self, inputs, kind):
        super().__init__()
        self.kind = kind
        n = len(PLAYED)
        if kind == 'alone':
            self.h = nn.Parameter(torch.zeros(8))
            self.dice = Dice(8, False)
        elif kind == 'note':
            self.see = nn.Sequential(nn.Linear(inputs, 128), nn.GELU(), nn.Dropout(.1), nn.Linear(128, 128), nn.GELU())
            self.dice = Dice(128)
        else:
            self.see = nn.Linear(inputs, D)
            self.score = nn.ModuleList(Layer(D) for _ in range(2))
            self.was = nn.Linear(2 * n, D)
            self.hand = nn.ModuleList(Layer(D) for _ in range(2))
            self.end = nn.LayerNorm(D)
            self.dice = Dice(D)

    def heard(self, x, there):
        N = x.shape[1]
        i = torch.arange(N, device=x.device)
        far = i[None] - i[:, None]
        self.far = far.clamp(-SEEN, SEEN) + SEEN
        self.band = (far.abs() <= SEEN)[None] & (there[:, None] | (far == 0)[None])
        self.past = self.band & (far <= 0)[None]
        h = self.see(x)
        for l in self.score:
            h = l(h, self.band, self.far)
        return h

    def follow(self, h, y, ok):
        # what came out for the note before
        was = torch.cat([y * ok, ok.float()], -1)
        h = h + self.was(F.pad(was, (0, 0, 1, 0))[:, :-1])
        for l in self.hand:
            h = l(h, self.past, self.far)
        return self.end(h)

    def forward(self, x, y, ok, there):
        y = torch.where(ok, y, 0)
        if self.kind == 'alone':
            h = self.h.expand(*x.shape[:2], -1)
        elif self.kind == 'note':
            h = self.see(x)
        else:
            h = self.follow(self.heard(x, there), y, ok)
        return self.dice(h, y, ok)

    @torch.no_grad()
    def play(self, x, there, holes):
        """Plays pieces that nobody played. `holes` are the numbers that a note does not have."""
        self.eval()
        B, N = x.shape[:2]
        if self.kind != 'net':
            h = self.h.expand(B, N, -1) if self.kind == 'alone' else self.see(x)
            return self.dice.throw(h, holes)
        y = x.new_zeros(B, N, len(PLAYED))
        h = self.heard(x, there)
        band, past, far = self.band, self.past, self.far
        for i in range(N):
            # two layers of 16 notes: nothing older arrives here
            a = max(0, i - 2 * SEEN - 1)
            self.past, self.far = past[:, a:i + 1, a:i + 1], far[a:i + 1, a:i + 1]
            was = torch.cat([y * holes, holes.float()], -1)
            g = h[:, a:i + 1] + self.was(F.pad(was, (0, 0, 1, 0))[:, a:i + 1])
            for l in self.hand:
                g = l(g, self.past, self.far)
            y[:, i] = self.dice.throw(self.end(g[:, -1]), holes[:, i])
        return y


def batch(items):
    N = max(len(x) for x, _ in items)
    x = np.zeros((len(items), N, items[0][0].shape[1]), np.float32)
    y = np.full((len(items), N, len(PLAYED)), np.nan, np.float32)
    there = np.zeros((len(items), N), bool)
    for i, (a, b) in enumerate(items):
        x[i, :len(a)], y[i, :len(a)], there[i, :len(a)] = a, b, True
    y = torch.tensor(y, device=GPU)
    return torch.tensor(x, device=GPU), y, torch.isfinite(y), torch.tensor(there, device=GPU)


def today(Y, T, c, mid, wide, dice):
    """The dice of the module with its usual knobs, thrown many times; their likelihood by a
    window as wide as what was measured. For what it has no dice there is nothing."""
    n, g = 40000, lambda k: dice.normal(0, 1, k)
    bi = lambda k: dice.uniform(-1, 1, (k, 3)).sum(1)  # `gauss` of the module: three added
    thrown = dict(late=4 * np.clip(1 + bi(n) * .45, 0, 2), strum=None, force=bi(n) * .5, settle=np.clip(bi(n) * 5 + bi(n) * 3, -16, 16))
    out = {}
    for k in ('late', 'force', 'settle'):
        i = PLAYED.index(k)
        v = Y[:, i]
        v = v[np.isfinite(v)]
        x = np.sort(thrown[k] - np.median(thrown[k])) / wide[i]
        w = max(STEP[k] / wide[i], .05)
        z = v[:4000, None] - x[None, ::20]
        p = (np.exp(-.5 * (z / w) ** 2) / (w * 2.5066)).mean(1)
        # one chance in a hundred of anything: otherwise what it never does would be infinite
        out[k] = float(-np.log(.99 * p + .01 * np.exp(-.5 * (v[:4000] / 2) ** 2) / 5.013).mean())
    return out


def ways(y, ok):
    """How what is played goes together: with the note before, and with the others of its note."""
    y, ok = y.cpu().numpy(), ok.cpu().numpy()
    def r(a, b, m):
        return float(np.corrcoef(a[m], b[m])[0, 1]) if m.sum() > 50 else float('nan')
    k = PLAYED.index
    out = {}
    for n in ('late', 'force', 'settle', 'stop'):
        i = k(n)
        a, b = [], []
        for p in range(len(y)):
            v = y[p, ok[p, :, i], i]
            a.append(v[:-1]); b.append(v[1:])
        a, b = np.concatenate(a), np.concatenate(b)
        out[n + ' after ' + n] = r(a, b, np.ones(len(a), bool))
    for n, m in (('late', 'force'), ('force', 'press'), ('force', 'stop'), ('settle', 'depth')):
        both = ok[..., k(n)] & ok[..., k(m)]
        out[n + ' with ' + m] = r(y[..., k(n)], y[..., k(m)], both)
    return out


def main(table, out, left=5, seconds=60):
    whole = left == 'all'
    left, seconds = 9 if whole else int(left), float(seconds)
    os.makedirs(out, exist_ok=True)
    torch.manual_seed(left)
    dice = np.random.default_rng(left)
    z = np.load(table)
    T, c = z['table'], {k: i for i, k in enumerate(z['names'])}
    Y = played(T, c)
    judge = 8 if whole else (left - 1) % 6
    who = T[:, c['player']].copy()
    names = dict(zip(z['numbers'], z['pieces']))
    if whole:
        for i, p in enumerate(np.unique(T[:, 0])):
            if i % 10 == 7:
                who[T[:, 0] == p] = 9 if i % 20 == 7 else 8
    Y += dice.uniform(-.5, .5, Y.shape) * np.array([STEP[k] for k in PLAYED])
    learn = (who != left) & (who != judge)
    mid = np.nanmedian(Y[learn], 0)
    wide = (np.nanpercentile(Y[learn], 84, 0) - np.nanpercentile(Y[learn], 16, 0)) / 2
    wide = np.maximum(wide, np.array([STEP[k] for k in PLAYED]))
    Y = np.clip((Y - mid) / wide, -6, 6).astype(np.float32)
    pieces = {k: [np.nonzero(T[:, 0] == p)[0] for p in np.unique(T[m, 0])] for k, m in (('learn', learn), ('judge', who == judge), ('test', who == left))}
    # who is not known is nobody in particular
    X = {i[0]: with_how(written(T[i], c), how(names[T[i[0], 0]], whole)) for g in pieces.values() for i in g}
    sets = {k: batch([(X[i[0]], Y[i]) for i in g]) for k, g in pieces.items() if k != 'learn'}
    size = X[pieces['learn'][0][0]].shape[1]
    # the same music a little faster or slower, and the frets moved
    hows = [how(names[T[i[0], 0]]) for i in pieces['learn']]
    more = [[(written(T[i], c, t, u), Y[i]) for t, u in ((1, 0), (.9, 1), (1.1, -1), (1.05, 2))] for i in pieces['learn']]
    said = dict(left=left, judge=judge, today=today(Y[who == left], T, c, mid, wide, dice))
    loss_of = lambda net, s: [float(v) for v in (lambda l, ok: (l * ok).sum((0, 1)) / ok.sum((0, 1)))(net(*s), s[2])]
    for kind, share in (('alone', .12), ('note', .18), ('net', .7)):
        net = Net(size, kind).to(GPU)
        opt = torch.optim.AdamW(net.parameters(), 3e-3 if kind == 'alone' else 4e-4, weight_decay=.05 if kind != 'alone' else 0)
        best, keep, start, turn, bad = 1e9, None, time.time(), 0, 0
        while time.time() - start < seconds * share and bad < 25:
            net.train()
            some = []
            for i in dice.integers(0, len(more), 32):
                x, y = more[i][dice.integers(0, 4)]
                a = dice.integers(0, max(1, len(x) - 128))
                v = hows[i].copy()
                v[:len(KINDS)] *= dice.random() > .2
                v[len(KINDS):] *= dice.random() > .35
                some.append((with_how(x[a:a + 128], v), y[a:a + 128]))
            x, y, ok, there = batch(some)
            l = net(x, y, ok, there)
            loss = (l * ok).sum() / there.sum()
            opt.zero_grad()
            loss.backward()
            nn.utils.clip_grad_norm_(net.parameters(), 1)
            opt.step()
            turn += 1
            if turn % 40 == 0:
                net.eval()
                with torch.no_grad():
                    x, y, ok, there = sets['judge']
                    now = float((net(x, y, ok, there) * ok).sum() / there.sum())
                if now < best - 1e-4:
                    best, bad, keep = now, 0, {k: v.clone() for k, v in net.state_dict().items()}
                else:
                    bad += 1
        net.load_state_dict(keep)
        net.eval()
        with torch.no_grad():
            x, y, ok, there = sets['test']
            note = float((net(x, y, ok, there) * ok).sum() / there.sum())
            said[kind] = dict(zip(PLAYED, loss_of(net, sets['test'])), note=note, judge=best, turns=turn, size=sum(p.numel() for p in net.parameters()), ended=bad >= 25)
        x, y, ok, there = sets['test']
        made = net.play(x, there, ok).clamp(-6, 6)
        said[kind]['ways'] = ways(made, ok)
        said[kind]['wide'] = {k: float(made[..., i][ok[..., i]].std()) for i, k in enumerate(PLAYED)}
        said['people'] = dict(ways=ways(y, ok), wide={k: float(y[..., i][ok[..., i]].std()) for i, k in enumerate(PLAYED)})
        torch.save(dict(net=keep, mid=mid, wide=wide, size=size), f'{out}/{kind}_{left}.pt')
    json.dump(said, open(f'{out}/{left}.json', 'w'), indent=1)
    print(left, {k: (round(said[k]['judge'], 3), round(said[k]['note'], 3)) for k in ('alone', 'note', 'net')}, 'turns', said['net']['turns'], 'done', said['net']['ended'], flush=True)


if __name__ == '__main__':
    main(*sys.argv[1:])
