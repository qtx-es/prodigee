"""The guitars of a song played by three hands: the dice of today, dice as wide as people's but
each one by itself, and the network. All of them through the module as it is.

    python -I tools/guitar/hand/play.py folder run_of_train player_left_out

`folder` has the `notes.json` of the test `hand`; here `parts.json` is written for it. The module
takes with each note how somebody played it (`Hand` in `project.rs`): when its stroke starts, how
the strings are crossed, how strong and how out of tune. The stops go on being those of the module:
those of an acoustic guitar are of no use here."""
import importlib.util, json, os, sys
import numpy as np
import torch

HERE = os.path.dirname(os.path.abspath(__file__))
# an acoustic guitar alone moves more than one that has a band behind
LATE, FORCE = .6, .5
OPEN = [40, 45, 50, 55, 59, 64]
# of `Ten feet of wire`: from which step, how many, who plays and what is heard with them
PARTS = {
    'riff': dict(at=64, long=128, guitars=['left', 'right'], solo=0, others=['drums_ch']),
    'quiet': dict(at=768, long=128, guitars=['clean'], solo=0, others=['bass_ch']),
    'lead': dict(at=896, long=128, guitars=['lead'], solo=1, others=['drums_ch', 'bass_ch']),
}


def strings(keys, hand):
    """Which string each note of a chord goes to: close to the hand, and close together."""
    best = (1e9, None)
    def look(i, put, cost):
        nonlocal best
        if cost >= best[0]:
            return
        if i == len(keys):
            best = cost, list(put)
            return
        for s in range(put[-1] + 1 if put else 0, 6):
            fret = keys[i] - OPEN[s]
            if 0 <= fret <= 22:
                far = 0 if fret == 0 else max(0, hand - fret, fret - hand - 3)
                look(i + 1, put + [s], cost + far + (.8 * (s - put[-1] - 1) if put else 0) + .03 * fret)
    look(0, [], 0)
    return best[1] or [min(5, i) for i in range(len(keys))]


def table(notes, tempo, solo, names):
    """The same columns as those of `prepare.py`."""
    rows, order, ends = [], [], []
    steps = sorted({round(n[0]) for n in notes})
    for q, at in enumerate(steps):
        chord = sorted((i for i, n in enumerate(notes) if round(n[0]) == at), key=lambda i: notes[i][1])
        put = strings([notes[i][1] for i in chord], 7 if solo else 2)
        for place, (i, s) in enumerate(zip(chord, put)):
            n = notes[i]
            tied = len(chord) == 1 and any(e > at + .05 and k != n[1] for e, k in ends[-1:])
            rows.append([dict(piece=0, player=0, solo=solo, string=s, fret=max(0, n[1] - OPEN[s]), key=n[1], beat=at / 4, length=max(.25, round(n[2]) / 4), tempo=tempo, chord=q, place=place, many=len(chord), tied=float(tied), grid=4).get(k, np.nan) for k in names])
            order.append(i)
        ends.append((max(notes[i][0] + notes[i][2] for i in chord), notes[chord[0]][1]))
    return np.array(rows, float), order


def main(folder, run, left):
    spec = importlib.util.spec_from_file_location('train', os.path.join(HERE, 'train.py'))
    t = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(t)
    song = json.load(open(folder + '/notes.json'))
    tempo, parts = song['tempo'], []
    names = ['piece', 'player', 'solo', 'string', 'fret', 'key', 'beat', 'length', 'tempo', 'chord', 'place', 'many', 'tied', 'grid']
    c = {k: i for i, k in enumerate(names)}
    torch.manual_seed(3)
    for name, p in PARTS.items():
        a, long = p['at'], p['long']
        base = dict(keep=[f'{g}_ch' for g in p['guitars']] + p['others'], steps=long)
        base['from'] = a
        for hand in ('today', 'alone', 'net'):
            notes, sets = {}, {}
            for g in p['guitars']:
                mine = sorted(n for n in song['guitars'][g] if a - 32 <= n[0] < a + long)
                if hand == 'today':
                    notes[g], sets[g] = mine, {}
                    continue
                T, order = table(mine, tempo, p['solo'], names)
                x = torch.tensor(t.written(T, c), device=t.GPU)[None]
                keep = torch.load(f'{run}/{hand}_{left}.pt', weights_only=False)
                net = t.Net(keep['size'], hand).to(t.GPU)
                net.load_state_dict(keep['net'])
                holes = np.ones((len(T), len(t.PLAYED)), bool)
                holes[T[:, c['place']] > 0, 0] = False
                holes[T[:, c['many']] < 2, 1] = False
                there = torch.ones(1, len(T), dtype=torch.bool, device=t.GPU)
                y = net.play(x, there, torch.tensor(holes, device=t.GPU)[None])[0].clamp(-3, 3).cpu().numpy() * keep['wide'] + keep['mid']
                first = T[:, c['place']] == 0
                late = dict(zip(T[first, c['chord']], y[first, 0]))
                middle = np.median(list(late.values()))
                step = 60000 / tempo / 4
                force = y[:, t.PLAYED.index('force')]
                force = force - np.median(force)
                strum = np.where(np.isfinite(y[:, 1]) & holes[:, 1], np.maximum(y[:, 1], 0), 0)
                cents = y[:, t.PLAYED.index('settle')]
                moves = {}
                for k, i in enumerate(order):
                    moves[round(mine[i][0])] = (late[T[k, c['chord']]] - middle) * LATE / step
                out = []
                for k, i in enumerate(order):
                    s, key, l, v = mine[i]
                    at, end = round(s), round(s) + l
                    near = min(moves, key=lambda m: abs(m - end))
                    # what was tied goes on being tied, and what had a hole keeps it
                    end += moves[near] if abs(near - end) < .7 else moves[at]
                    # the first string of a stroke is the one that starts it
                    first = min(strum[T[:, c['chord']] == T[k, c['chord']]])
                    out.append([max(0, at + moves[at]), int(key), max(.1, end - at - moves[at]), v, dict(strum=float(strum[k] - first) / 1000, force=float(force[k] * FORCE), cents=float(cents[k]))])
                notes[g], sets[g] = out, dict(loose=0)
                print(name, hand, g, len(out), 'notes; moved ms sd', np.std([m * step for m in moves.values()]).round(1), {q: np.std([o[4][q] for o in out]).round(4) for q in ('strum', 'force', 'cents')})
            parts.append(dict(base, name=f'{name}_{hand}', notes=notes, set=sets))
    json.dump(parts, open(folder + '/parts.json', 'w'))


if __name__ == '__main__':
    main(*sys.argv[1:])
