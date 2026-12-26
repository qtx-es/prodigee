"""Trains the neural engine of Prism.

A small network that says, for an instrument, a pitch, a velocity and a moment
of the note, how strong each harmonic is and how much noise there is in each
band: the decoder of a DDSP. Prism turns that into sound with its own partials.
Each instrument is a point of 8 numbers that is learned with the network, so
what is between two of them is also an instrument.

    pip install numpy torch
    python train.py features NSYNTH_DIR... features.npz
    python train.py fit features.npz model.pt
    python train.py list model.pt
    python train.py export model.pt ../../crates/prodigee-core/src/modules/prism/neural.bin \
        flute_synthetic_000 reed_acoustic_023 reed_acoustic_018 brass_acoustic_006 \
        string_acoustic_056 string_acoustic_014 vocal_synthetic_003 organ_electronic_007 \
        guitar_acoustic_014 keyboard_acoustic_004 mallet_acoustic_062 bass_electronic_018

The order is that of the map: a row of `shape` for each step of `spot`.

The sounds are from NSynth (Engel et al., 2017), by Google, CC BY 4.0:
https://magenta.tensorflow.org/datasets/nsynth
"""

import json
import sys
import wave
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np

SR, WINDOW, PAD = 16000, 1024, 4096
HARMONICS = 48
# edges of the bands of noise, in Hz
BANDS = np.array([60, 250, 500, 900, 1500, 2400, 3600, 5200, 7600])
# moments of the note, closer at the start; at 3 s the key goes up
TIMES = np.concatenate([[0.004], np.geomspace(0.012, 2.9, 39)])
TOP = 7400
FLOOR = -80.0
LATENT = 8


def analyse(job):
    path, pitch = job
    with wave.open(str(path)) as f:
        x = np.frombuffer(f.readframes(f.getnframes()), np.int16).astype(np.float32) / 32768
    # from where it starts to sound
    loud = np.abs(x) > 0.02 * np.abs(x).max()
    x = np.concatenate([np.zeros(WINDOW), x[np.argmax(loud):], np.zeros(WINDOW * 2)])
    window = np.hanning(WINDOW)
    at = (TIMES * SR).astype(int) + WINDOW // 2
    frames = np.stack([x[a:a + WINDOW] for a in at]) * window
    s = np.abs(np.fft.rfft(frames, PAD)) * 2 / window.sum()
    hz = SR / PAD
    f0 = 440 * 2 ** ((pitch - 69) / 12)
    harmonics = np.zeros((len(at), HARMONICS), np.float32)
    free = np.ones(s.shape[1], bool)
    for n in range(1, HARMONICS + 1):
        f = f0 * n
        if f > TOP:
            break
        wide = max(2, min(0.02 * f, f0 * 0.4) / hz)
        a, b = int(f / hz - wide), int(np.ceil(f / hz + wide)) + 1
        harmonics[:, n - 1] = s[:, a:b].max(1)
        free[max(0, int(f / hz) - 10):int(f / hz) + 11] = False
    noise = np.zeros((len(at), len(BANDS) - 1), np.float32)
    known = np.zeros(len(BANDS) - 1, bool)
    for i in range(len(BANDS) - 1):
        a, b = int(BANDS[i] / hz), int(BANDS[i + 1] / hz)
        gaps = free[a:b]
        if gaps.sum() > 8:
            # the median does not see what leaks from the harmonics
            density = np.median(s[:, a:b][:, gaps] ** 2, axis=1) / 0.693
            # power of white noise that would look like that
            noise[:, i] = np.sqrt(density * (b - a) * WINDOW / PAD / 3)
            known[i] = True
    # each note with the same loudness: what matters here is its color
    level = np.sqrt((harmonics ** 2).sum(1) / 2).max() + 1e-6
    db = lambda v: np.maximum(20 * np.log10(v / level + 1e-9), FLOOR)
    return db(harmonics).astype(np.float16), db(noise).astype(np.float16), known


def features(folders, out):
    jobs, names, velocities = [], [], []
    for folder in folders:
        for key, note in json.loads((Path(folder) / "examples.json").read_text()).items():
            if 33 <= note["pitch"] <= 96:
                jobs.append((Path(folder) / "audio" / f"{key}.wav", note["pitch"]))
                names.append(note["instrument_str"])
                velocities.append(note["velocity"] / 127)
    with ProcessPoolExecutor() as pool:
        done = list(pool.map(analyse, jobs, chunksize=32))
    harmonics, noise, known = map(np.stack, zip(*done))
    np.savez(out, harmonics=harmonics, noise=noise, known=known, pitch=[j[1] for j in jobs], velocity=velocities, instrument=names)
    print(len(jobs), "notes of", len(set(names)), "instruments")


def network():
    from torch import nn

    size = 128
    return nn.Sequential(nn.Linear(LATENT + 9, size), nn.SiLU(), nn.Linear(size, size), nn.SiLU(), nn.Linear(size, size), nn.SiLU(), nn.Linear(size, HARMONICS + len(BANDS) - 1))


def inputs(z, pitch, velocity, t):
    """The same as `Model::frame` in neural.rs."""
    import torch

    p = (pitch - 60) / 24
    moments = [torch.exp(-t / k) for k in (0.01, 0.04, 0.15, 0.6, 2.0)]
    return torch.cat([z, torch.stack([p, p * p, velocity, t / 3, *moments], -1)], -1)


def fit(source, out, minutes=6):
    import time

    import torch

    torch.manual_seed(1)
    torch.set_num_threads(16)
    d = np.load(source)
    names, who = np.unique(d["instrument"], return_inverse=True)
    y = torch.tensor(np.concatenate([d["harmonics"], d["noise"]], -1).astype(np.float32)) / 20
    pitch, velocity = torch.tensor(d["pitch"], dtype=torch.float32), torch.tensor(d["velocity"], dtype=torch.float32)
    who, times = torch.tensor(who), torch.tensor(TIMES, dtype=torch.float32)
    f = 440 * 2 ** ((pitch[:, None] - 69) / 12) * torch.arange(1, HARMONICS + 1)
    valid = torch.cat([f < TOP, torch.tensor(d["known"])], 1).float()
    # some notes are kept apart, to know how it does with what it has not seen
    test = torch.rand(len(pitch)) < 0.05
    train = torch.nonzero(~test)[:, 0]
    test = torch.nonzero(test)[:, 0]

    net = network()
    z = torch.nn.Parameter(torch.randn(len(names), LATENT) * 0.3)
    steps_per_check, best = 500, None
    adam = torch.optim.Adam([{"params": net.parameters(), "lr": 2e-3}, {"params": [z], "lr": 4e-3}])

    def error(notes, moments, shake):
        n, k = len(notes), moments.shape[1]
        latent = z[who[notes]]
        latent = latent + torch.randn_like(latent) * shake
        x = inputs(latent[:, None].expand(n, k, LATENT), pitch[notes, None].expand(n, k), velocity[notes, None].expand(n, k), times[moments])
        target = y[notes[:, None], moments]
        # what is loud matters more, and how loud it is with respect to the rest
        weight = valid[notes, None] * (0.08 + torch.exp(target * 1.15).clamp(max=1.5))
        return ((torch.nn.functional.softplus(net(x) + 4) - 4 - target).abs() * weight).sum() / weight.sum()

    start = time.time()
    step = 0
    while (gone := (time.time() - start) / 60 / minutes) < 1:
        for group, lr in zip(adam.param_groups, (2e-3, 4e-3)):
            group["lr"] = lr * (0.5 + 0.5 * np.cos(np.pi * gone)) + 1e-5
        notes = train[torch.randint(len(train), (512,))]
        loss = error(notes, torch.randint(len(TIMES), (512, 8)), 0.08) + 1e-3 * (z ** 2).mean()
        adam.zero_grad()
        loss.backward()
        adam.step()
        step += 1
        if step % (steps_per_check * 4) == 0:
            with torch.no_grad():
                every = torch.arange(len(TIMES)).expand(len(test), -1)
                print(f"{step}: train {loss.item() * 20:.2f} dB, unseen notes {error(test, every, 0).item() * 20:.2f} dB", flush=True)
    with torch.no_grad():
        each = [error(torch.nonzero(who == i)[:, 0], torch.arange(len(TIMES)).expand(int((who == i).sum()), -1), 0).item() * 20 for i in range(len(names))]
    torch.save({"net": net.state_dict(), "z": z.detach(), "names": list(map(str, names)), "error": each, "range": [(int(pitch[who == i].min()), int(pitch[who == i].max())) for i in range(len(names))]}, out)


def show(model):
    import torch

    m = torch.load(model)
    for name, error, span in sorted(zip(m["names"], m["error"], m["range"])):
        print(f"{name:32} {error:5.2f} dB  {span}")


def export(model, out, chosen):
    """Little endian floats: the points of the map, and the weights and biases of each layer."""
    import torch

    m = torch.load(model)
    z = torch.stack([m["z"][m["names"].index(n)] for n in chosen])
    parts = [z] + list(m["net"].values())
    # half precision is enough, and it is half the size
    data = np.concatenate([p.numpy().ravel() for p in parts]).astype("<f2")
    Path(out).write_bytes(data.tobytes())
    print([tuple(p.shape) for p in parts], len(data) * 2, "bytes")


if __name__ == "__main__":
    what, *rest = sys.argv[1:]
    match what:
        case "features":
            features(rest[:-1], rest[-1])
        case "fit":
            fit(rest[0], rest[1], *map(float, rest[2:]))
        case "list":
            show(rest[0])
        case "export":
            export(rest[0], rest[1], rest[2:])
