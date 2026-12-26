# prodigee

A rack of synthesizers, drums and effects in the spirit of Reason, with Claude sitting at it: you ask for a sound, a pattern or a better mix, and it moves the same knobs and plugs the same cables as you. Native, in Rust, without samples.

    cargo run --release                          # opens the demo: press space
    cargo run --release -- song.prodigee
    cargo run --release -- --render song.prodigee out.wav 16   # without a window or a sound card

On Linux it needs the ALSA headers (`alsa-lib` in Arch, `libasound2-dev` in Debian). Without them, or on a machine with no sound, `--no-default-features` compiles it silent.

For Claude: `ant auth login   # or set ANTHROPIC_API_KEY, ant CLI: https://platform.claude.com/docs/en/cli-sdks-libraries/cli/quickstart`. Without credentials everything else works. `PRODIGEE_MODEL` changes the model.

## Using it

| | |
|---|---|
| Space | play, stop |
| Tab | turn the rack around, to the cables |
| Knob | drag; with Shift, fine; double click, back to its default |
| Notes | click to add or remove, drag to the right to make them longer, right click to change how hard they are played |
| Cables | drag from one connector to another; pull from an input to unplug |
| Ctrl/Cmd Z, Shift Z | undo, redo, also what Claude does |
| Ctrl/Cmd S, O | save, open |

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

1. Write `crates/prodigee-core/src/modules/name.rs`: its `params!`, its `SPEC` and its `Processor`. `drive.rs` is a short example.
2. Add it to `modules/mod.rs` and to `CATALOG`.

It has its panel, its cables, its place in the files and Claude knows how to use it. The test `no_knob_breaks_the_sound` will try all its knobs.

## Tests

    cargo test --workspace --no-default-features

They play the engine, use the panel as a person would and hold a whole conversation with a pretend API: they need neither sound, nor screen, nor credentials. `PRODIGEE_SHOTS=dir` leaves pictures of the panel in `dir`.
