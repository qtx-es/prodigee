"""Leaves the network as the program reads it, and some notes to see that both say the same.

    WIDE=96 python -I tools/guitar/hand/export.py run/net_0.pt table.npz library/guitars/hand.net crates/prodigee-core/tests/hand.json

`PRODHND1`, and then numbers of 32 bits, one after another: the middle and the width of what is
played, and the weights in the order of `state_dict`. `crates/prodigee-core/src/modules/hand.rs`
reads them. In the other file: notes of a piece of GuitarSet as they are written, what was played,
and what the network finds likely for each number."""
import importlib.util, json, os, sys
import numpy as np
import torch


def main(weights, table, out, case):
    spec = importlib.util.spec_from_file_location('train', os.path.join(os.path.dirname(os.path.abspath(__file__)), 'train.py'))
    t = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(t)
    # it was made here: the only thing in it that is not weights are two lists of numpy
    keep = torch.load(weights, weights_only=False, map_location='cpu')
    net = t.Net(keep['size'], 'net')
    net.load_state_dict(keep['net'])
    net.eval()
    with open(out, 'wb') as f:
        f.write(b'PRODHND1')
        for v in (keep['mid'], keep['wide'], *(v.numpy() for v in net.state_dict().values())):
            f.write(np.asarray(v, '<f4').tobytes())
    print({k: tuple(v.shape) for k, v in net.state_dict().items() if 'dice' not in k or 'all.1.' in k}, os.path.getsize(out))
    z = np.load(table)
    T, c = z['table'], {k: i for i, k in enumerate(z['names'])}
    T = T[T[:, 0] == T[T[:, c['player']] == 0, 0][0]][:60]
    Y = np.clip((t.played(T, c) - keep['mid']) / keep['wide'], -6, 6).astype(np.float32)
    x = torch.tensor(t.written(T, c))[None]
    y, ok = torch.tensor(Y)[None], torch.tensor(np.isfinite(Y))[None]
    with torch.no_grad():
        l = net(x, y, ok, torch.ones(1, len(T), dtype=torch.bool))[0].numpy()
    say = lambda v: [[None if not np.isfinite(q) else round(float(q), 6) for q in r] for r in v]
    names = ['string', 'fret', 'key', 'beat', 'length', 'tempo', 'chord', 'place', 'many', 'tied', 'grid', 'solo']
    json.dump(dict(names=names, notes=say(T[:, [c[k] for k in names]]), seen=say(x[0].numpy()), played=say(Y), nats=say(np.where(np.isfinite(Y), l, np.nan))), open(case, 'w'), separators=(',', ':'))


if __name__ == '__main__':
    main(*sys.argv[1:])
