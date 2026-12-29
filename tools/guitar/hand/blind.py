"""Leaves what is to be heard without saying which is which.

    python -I tools/guitar/hand/blind.py before beside moved amp 02 03 06
    BESIDE=/whole/path/amp cargo test --release -p prodigee-core --test beside -- --ignored
    python -I tools/guitar/hand/blind.py after amp listen key.json 02 03 06
    python -I tools/guitar/hand/blind.py hands song listen key.json riff quiet lead

The last one is for what `play.py` and the test `hand` leave: today, alone and net.

Before the amplifier, person, ours and moved are put equally loud and in time; after it, again.
In `listen` are `piece_1_a.wav`...; which is which is only in the key."""
import json, os, random, sys
import numpy as np
import soundfile as sf
from scipy.signal import lfilter

WHO = ('person', 'ours', 'moved')


def loud(x, sr=48000):
    """LUFS, as BS.1770 says, of one side."""
    assert sr == 48000
    y = lfilter([1.53512485958697, -2.69169618940638, 1.19839281085285], [1, -1.69065929318241, .73248077421585], x)
    y = lfilter([1, -2, 1], [1, -1.99004745483398, .99007225036621], y)
    p = np.array([np.mean(y[i:i + 19200] ** 2) for i in range(0, len(y) - 19200, 4800)])
    p = p[p > 10 ** ((-70 + .691) / 10)]
    p = p[p > p.mean() * .1]
    return -.691 + 10 * np.log10(p.mean())


def one_side(f):
    x, sr = sf.read(f, always_2d=True)
    assert sr == 48000
    return x[:, 0]


def before(beside, moved, out, *names):
    os.makedirs(out, exist_ok=True)
    for n in names:
        late = np.median([m['on'] / 48000 + .0045 - m['midi'] for m in json.load(open(f'{moved}/{n}.hand.json'))])
        person, ours, hand = (one_side(f) for f in (f'{beside}/{n}.di.wav', f'{beside}/{n}.ours.wav', f'{moved}/{n}.hand.wav'))
        ours = ours[int(-late * 48000):]
        size = min(map(len, (person, ours, hand)))
        for who, x in zip(WHO, (person, ours, hand)):
            x = x[:size] * 10 ** ((loud(person[:size]) - loud(x[:size])) / 20)
            sf.write(f'{out}/{n}_{who}.di.wav', np.stack([x, x], 1), 48000, subtype='FLOAT')
            # the test also wants some notes to play: one is enough
            json.dump(dict(len=size / 48000, guitar={}, notes=[[0, 45, .1, .5]]), open(f'{out}/{n}_{who}.json', 'w'))


def after(amp, out, key, *names):
    os.makedirs(out, exist_ok=True)
    dice, said = random.SystemRandom(), {}
    for i, n in enumerate(names, 1):
        who = list(WHO)
        dice.shuffle(who)
        x = {w: one_side(f'{amp}/{n}_{w}.di.amp.wav') for w in who}
        x = {w: v * 10 ** ((-20 - loud(v)) / 20) for w, v in x.items()}
        top = max(np.abs(v).max() for v in x.values())
        for letter, w in zip('abc', who):
            y = x[w] * min(1, .97 / top)
            y[:480] *= np.linspace(0, 1, 480)
            y[-4800:] *= np.linspace(1, 0, 4800)
            sf.write(f'{out}/piece_{i}_{letter}.wav', np.stack([y, y], 1), 48000, subtype='PCM_24')
            said[f'piece_{i}_{letter}'] = w
        said[f'piece_{i}'] = n
        # for whoever prepares it, without saying who: that nothing gives them away
        print(f'piece_{i}: {len(y) / 48000:.0f} s, loudness', sorted(round(loud(v * min(1, .97 / top)), 1) for v in x.values()), 'quietest 5 %, dB', sorted(round(20 * np.log10(np.percentile([v[j:j + 2400].std() for j in range(0, len(v), 2400)], 5) + 1e-9)) for v in x.values()), 'peaks', sorted(round(float(np.abs(v).max() * min(1, .97 / top)), 2) for v in x.values()))
    json.dump(said, open(key, 'w'), indent=1)


def hands(song, out, key, *names):
    os.makedirs(out, exist_ok=True)
    said = {}
    for i, n in enumerate(names, 1):
        who = ['today', 'alone', 'net']
        random.SystemRandom().shuffle(who)
        x = {w: sf.read(f'{song}/{n}_{w}.wav')[0] for w in who}
        x = {w: v * 10 ** ((-20 - loud(v.mean(1))) / 20) for w, v in x.items()}
        top = max(np.abs(v).max() for v in x.values())
        for letter, w in zip('abc', who):
            y = x[w] * min(1, .97 / top)
            y[-9600:] *= np.linspace(1, 0, 9600)[:, None]
            sf.write(f'{out}/song_{i}_{letter}.wav', y, 48000, subtype='PCM_24')
            said[f'song_{i}_{letter}'] = w
        said[f'song_{i}'] = n
        print(f'song_{i}: {len(y) / 48000:.0f} s', 'gain', round(min(1, .97 / top), 2))
    json.dump(said, open(key, 'w'), indent=1)


if __name__ == '__main__':
    dict(before=before, after=after, hands=hands)[sys.argv[1]](*sys.argv[2:])
