# prodigee

A rack of synthesizers, drums and effects in the spirit of Reason, with one sequencer for the whole song, a classic mixing desk and audio recording. Claude sits at it: you ask for a sound, an arrangement or a better mix, and it moves the same knobs and plugs the same cables as you. Native, in Rust: its sounds are computed, and Prism can also play your samples.

    cargo run --release                          # opens the demo: press space
    cargo run --release -- song.prodigee
    cargo run --release -- --render song.prodigee out.wav   # the whole song, without a window or a sound card

On Linux it needs the ALSA headers (`alsa-lib` in Arch, `libasound2-dev` in Debian). Without them, or on a machine with no sound, `--no-default-features` compiles it silent.

For Claude: `ant auth login   # or set ANTHROPIC_API_KEY, ant CLI: https://platform.claude.com/docs/en/cli-sdks-libraries/cli/quickstart`. Without credentials everything else works. `PRODIGEE_MODEL` changes the model.

## Using it

| | |
|---|---|
| Space | play, stop |
| F4 | a keyboard for the chosen track: with the mouse, or with the rows of Z and Q. The arrows change the octave. While it is open, the letters are notes and not shortcuts |
| F5, F6, F7 | the desk, the rack, show or hide the sequencer |
| Tab | turn the rack around, to the cables |
| Knobs and faders | drag; with Shift, fine; double click, back to its default |
| Clips | drag to move, from their ends to change their length; double click opens the notes, or creates a clip where there is none; right click for the rest. Ctrl/Cmd C, X and V copy, cut and paste where the song is, in the chosen track; with a clip open, V adds the notes to it. Ctrl/Cmd D duplicates, Delete removes |
| Ruler | click to go there; drag its two handles for the loop (L) |
| Wheel | moves; with Shift, along the song; with Ctrl/Cmd, zoom |
| Notes | click to add or remove, drag to the right to make them longer, right click to change how hard they are played |
| Cables | drag from one connector to another; pull from an input to unplug |
| Ctrl/Cmd Z, Shift Z | undo, redo, also what Claude does |
| Ctrl/Cmd S, O | save, open |

### Recording

Add an Audio Track, turn on its **R** and press Record (Ctrl/Cmd Enter). There is a bar of click before it starts, if Count-in is on, and C keeps the click while it plays. **in** lets you hear the input through the desk: with headphones, or it will howl. Several tracks can record at once, each with the side of the input that it chooses.

What is recorded is moved back by the delay that the sound card declares, so that it falls where it was played. It takes the place of what was there in the track, and undo brings that back. The input is the default one of the system, and it is only open while a track asks for it. The takes are saved inside the `.prodigee` file, which is a zip with the project and its WAVs. They do not stretch if the tempo changes.

In macOS the permission for the microphone is asked in the name of the terminal from which the program was started. If it is denied, silence is recorded.

### Prism

The big synthesizer. Its two oscillators choose between nine engines: wavetables, 48 separate partials, a cloud of grains, a struck or rubbed body, a string, noise, a sample, grains of that sample, and a neural network. Then come warps, two filters in series, in parallel or split, three envelopes, two LFOs per voice and a matrix of eight slots. The group Body (stretch, bright, decay, bow, spot) belongs to the engines that vibrate: for those, put the sustain of the first envelope at 1.

**Preset**, in its head, has sounds to start from. **Sample** loads a WAV, which can also be dropped on the module; its pitch is found by itself, and Root corrects it. Presets do not touch the sample. It is saved inside the song.

The **neural** engine is a small network (85 KB) that learned from recordings how the harmonics and the noise of an instrument change with the pitch, the velocity and the time. Shape and Spot move over a map of 12 instruments, and what is between them does not exist outside. It learned from sounds that end at 8 kHz: over that, it is a guess. `tools/neural/train.py` trains it again. The recordings are from [NSynth](https://magenta.tensorflow.org/datasets/nsynth) (Engel et al., 2017), by Google, under CC BY 4.0.

### The desk

Each channel, from top to bottom: input, compressor with side chain, gate, filters, four bands of EQ, eight sends, width, pan, mute, solo and fader. At the right, the master with its bus compressor and the levels of the returns. An instrument brings its channel; effects can go between both, in the rack, or in the sends and returns at the back of the master.

## How it is made

| Crate | What it has |
|---|---|
| `prodigee-core` | the project, its operations, the engine and the modules. It knows nothing of screens, sound cards or networks |
| `prodigee-ai` | Claude, in its own thread, with three tools: `edit_rack`, `listen` and `get_rack` |
| `prodigee` | the window and the sound card |

Three ideas hold it up:

- **There is only one way to change a project**: a list of `Op` (`ops.rs`), applied whole or not at all. The panel and Claude use the same ones, so undo, validation and saving work the same for both.
- **Modules describe themselves** (`catalog.rs`): parameters, ports and what they are for. The front, the back and what Claude knows come from there.
- **The audio thread never waits nor allocates.** The panel builds a `Plan` and sends it without locks; the modules that were sounding move into the new one with their voices and echoes.

### Adding a module

1. Write `crates/prodigee-core/src/modules/name.rs`: its `params!`, its `SPEC` and its `Processor`. `drive.rs` is a short example, and `prism/` a long one.
2. Add it to `modules/mod.rs` and to `CATALOG`.

It has its panel, its cables, its place in the files and Claude knows how to use it. The test `no_knob_breaks_the_sound` will try all its knobs.

## Tests

    cargo test --workspace --no-default-features

They play the engine, use the panel as a person would and hold a whole conversation with a pretend API: they need neither sound, nor screen, nor credentials. `PRODIGEE_SHOTS=dir` leaves pictures of the panel in `dir`.
