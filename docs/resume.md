# To go on with the work

Where the project is and how to work on it, for whoever takes it up again: a person or an assistant. State of 28 December 2026.

- `README.md`: how the program is used, how it is made and how a module is added.
- `docs/plan.md`: the list of what a complete studio has, with what is done and what was never tried.
- `docs/guitar-network.md`: the plan to teach a network how a guitar is played, in a computer with a graphics card.
- This file: what is not in either of them.

## Where it is

All that was asked for is done, tested and in `main`. There is nothing half made. The last things, from the newest:

| What | Where |
|---|---|
| Somebody who plays the recorded guitar: a network that learnt it from six people, 29 ways of playing that can change in the middle of a song, a pedal for the pitch, and a demo song of rap and riffs that uses them | `modules/hand.rs`, `tools/guitar/hand/`, `songs/cure.rs` |
| An electric guitar by its strings, seven amplifiers of valves with real loudspeakers, a metal kit, and a singer that moves as real ones do | `modules/guitar.rs`, `modules/amp.rs`, `modules/heads/`, `speakers/`, `tools/library/` |
| A singer with words, in Spanish of Spain and in English of the United States: four voices, the line of words over the notes, and the operation `sing` | `modules/singer.rs`, `voice.rs`, `lyrics.rs`, `library/voices/`, `tools/voices/` |
| What opens with the program is the first of `SONGS`: a chiptune of two pulses, a triangle and noise, that a whole band joins. `demo.rs` stays for the tests | `songs/chip.rs`, `songs/mod.rs` |
| A demo song of Texas blues, without a singer. Making it showed that the bends of three semitones, and the high ones of two, were lost on their way: the stroke ended before the finger arrived | `songs/dillo.rs`, `real_guitar.rs` (`lasts`), `tests/bends.rs` |
| A demo song of low guitars and night synthesizers. Making it showed that Saturator, Drive and Heat gave a blow when they were born: now they start at rest, and a test sends silence through every effect and preset | `songs/velvet.rs`, `silence_goes_through_as_silence` |
| A library of 77 recorded instruments, the operation that puts them in a module, a better reader of samples, and a demo song with all of them | `library/`, `library.rs`, `tools/library/`, `songs/table.rs` |
| Two drum machines modelled on real ones, an analog one made of circuits and a digital one made of 8-bit chips. The digital one also plays the recordings that are dropped on it | `modules/drums_*.rs`, `modules/beat_drum.rs` |
| **Reset** (Ctrl+Shift+R): the sound engine stops and starts again where the song was | `App::restart`, `App::reset` in `app.rs` |
| Other programs work with a song by the Model Context Protocol, in the open window or without one | `mcp.rs`, `outside.rs` |
| The notes of a recording: heard, moved in pitch and time, put in tune, given to an instrument | `melody.rs`, `several.rs` (some at once), `tune.rs` |
| Key, chords and tempo of a recording or of the song | `hearing.rs`, `App::hear` |
| Several files at once, each to its track, also from the command line | `app.rs`, `main.rs` |

## What was decided, and why

- **Only `Op`s change a project**, in lists that are applied whole or not at all. Nothing else may write in it: undo, checks and files depend on that.
- **The program does not talk with any model by itself.** There was a chat, and it was taken out: whoever wants an assistant uses their own, by the Model Context Protocol (`prodigee-tools`, `outside.rs`, `mcp.rs`).
- **In `Biquad::shelf` 1 is the shelf of the lows and -1 that of the highs.** Seven modules had them crossed. The masters of the demo songs had been set by ear with that, so their `air` and `low` are now the opposite, and their `gain` has the difference: it is the same sound.
- **The audio thread does not allocate or wait.** What is slow to make is made when the module is built.
- **Everything inside is 64 bits.**
- **Only recordings with a free license in the repository**, which are those of `library/`: public domain, or those that only ask to be named. Songs keep their names (`library/…`) and not their sound; `Document`, `file::load` and the demo songs fill them in with `library::fill`.
- **The library is made, not edited.** What is in it comes from `tools/library/sources.py` (which files, how they are played) and `build.py` (trim, exact pitch, levels, loops). To change or add a sound, change those and run it again with the names of the sounds: the rest stays. It needs a folder for the downloads, some 3 GB.
- **Samples that are hardly played higher than they are have no copies** at half of the rate (`copies` in `engine.rs`), and mono ones are kept once: otherwise a large song with the library takes twice the memory.
- **No recordings of commercial machines.** The drums of the digital machine are calculated and kept in chips of 8 bits. Whoever has recordings loads them: `pieces()` in `beat_drum.rs` finds the piece by the name of the file, and what says nothing takes the first free one. They are kept with the song and not with the program.
- **No brands or their artwork in the interface**: things are named by what they do.
- **Names that change keep opening old songs**: `Project::from_json` changes the first name of the digital drum machine. Any other `kind` that is renamed needs the same.
- **A kit says its pieces once**, in the `PADS` of its module. `modules::kit(kind)` gives them to the note editor, to the MIDI files (channel of drums) and to the tests: a new kit goes there.
- **Code and interface are in short, plain English**, with comments that say why.

### The two drum machines

- In the analog one, the kick and the metal use published measurements. The frequencies of snare, toms, congas, rim, claves and clap are from memory: **they were not confirmed**. The metal is six square waves that never stop. Each tom shares its circuit with a conga.
- In the digital one, the converter holds each byte until the next, and only the corners are rounded so that nothing folds back (`Voice::tick`). Tuning changes the clock, and so the length. Toms share a voice; so do congas and hats. A recording plays at its own rate, through the same 8 bits, and ignores `start`, `end`, `reverse` and `root` of its zone.

### The guitar and its amplifiers

- They came from another program of the same person, where they were compared with recordings, and were compared here note by note with it. The numbers of `Phys`, of `heads/valves.rs` and of `heads/seen.rs` were fitted there: they are not to be changed by eye.
- **No memory in the audio thread**: each string keeps room for all of its modes, and a chord presses one string in each block at most, because that is the slow part.
- `LOUD` in `amp.rs` says how loud each amplifier comes out for each gain and master, so that the knobs only change the colour. After changing one: `cargo test --release -p prodigee-core --lib how_loud -- --ignored --nocapture` writes it again. It writes `SWAPPED` too, the same for each valve that can be put in; and `End` in `heads/mod.rs` is how the ones that were measured, and not drawn, change of valves.
- What is at rest gives zero (`Stage::warm`): otherwise turning a knob in silence was a blow.

### The recorded guitar

- `recorded.rs` reads `library/guitars/mahogany.guitar` (14 MB, 134 MB in memory, once, when the first module is made) and `modules/real_guitar.rs` plays it. It is made with `tools/guitar/build.py` from the direct signal of a collection with a free license: the credit goes in `library/guitars/CREDITS.md` and in `library::credits`.
- Six strings, and each one goes from a recording to another (`Str::go`): it looks in one turn of the string for where the waves agree, and crosses there. Stroke, then body; hammer, pull or slide, then body; stop. All that needs variety is `Player::pick`, which also uses the frets beside, retuned.
- **The pick is a sound apart**: 218 real blows of another collection (`PICK`), with their notes taken out, and no two the same. Each note is a little out of tune (`Player::finger`), the highs of a string fall before the rest, the open strings ring (`Player::ring`), and where one recording goes to another there is no step (`Str::step`): those steps were clicks, almost one each second, and they were what made it digital.
- To know if it is better, the same notes that somebody really played, from a free collection with its direct signal, are played by the module, and both go through the same amplifier.
- `Clip::even` brings the strokes of a string closer: as they were recorded there were 4 dB between one and the next, and a riff limped.
- The neck pickup is calculated: the comb of one place is undone and that of the other is put. The places (38 and 130 mm) were fitted with recordings of both pickups.
- Force: in each fret the strokes differ by some 9 dB, so velocity looks first for one that was played like that (`Clip::force`), and only what is left is calculated. For each dB more of a stroke the lows grow 0.5 and what is over 4 kHz 1.6: it was measured in 784 of them.
- Bends (`Str::bent`): one semitone in all of the strings and two in some were recorded; `straight` in the tool puts them in tune at both ends without changing their way. The others are calculated. The body that follows is that of the fret where the finger is, retuned.
- Feedback (`Str::howl`): the highest string, if it lasts, gives its strength to the partial that is nearest to 720 Hz.
- `LOUD` matters: it has to come out as strong as `guitar`, for which the amplifiers were adjusted. With 10 dB more nothing cleaned up when it was played softly.
- A chug is what falls: through a lot of gain a muted note stays flat, so the palm closes it by itself (`tight`), the guitar goes softer into the amplifier (`input`, -12 dB in the presets `Tight riff`) and the amplifiers are `lead circuit` and `hot valves`. With `tight valves` and `modern circuit` nothing falls, whatever their gain is.
- Dead strokes (`scratch`): the blow of a real stroke, closed in some milliseconds. In a song the hand is down in the eighths and up in the sixteenths between them.
- **Somebody plays it** (`modules/hand.rs`): a network says of each note when it comes, how the chord is crossed, how strong and how in tune, and `HOW` has the ways of playing. New ways go at the end, because songs keep the number. What happened is in `docs/guitar-network.md`.
- What is missing: a judge that is not a measurement.

### How much it costs, and how late it is

- `CREW=1 cargo test --release -p prodigee-core --test cost -- --ignored --nocapture` says what each module and each song take of a core, and how late a song comes out. Without `CREW`, in one thread.
- **What repeats goes in blocks**: a line of echo longer than 64 samples is read whole before it is written (`Delay::read_later`, `Delay::add`), which the compiler turns into four at once. The 220 reflections of `rise`, in `skies`, cost four times less like that.
- **`Quiet`** makes 0 of the numbers that are almost 0 in each module: without it, a tail that ends takes much longer than one that sounds.
- **The buffer of the card** is chosen in the menu Audio, which says how much of the delay is of the card and how much of the song. The threads of the sound ask to go first (`hurry`); the system has to allow it, in Linux with the limit `rtprio`.

### Keys that seem guitars

- The electric piano has `Under a fuzz`, the distortions have `Keys with weight` and `Keys with teeth`, and the amplifiers `Keys, middle` and `Keys, sides`. A demo song had them in place of its guitars, and it did not work: they are not for that. What makes it bite is to take the bass away **before** the fuzz (180 to 300 Hz) and push near 1.3 kHz: with the bass inside, all that comes out is below 250 Hz.

### The window

- **In Walnut each module has its own dress** (`dress.rs`): `hue::put_on` changes the lights while a module is drawn. What is written on its plate asks `dress::printed` for its ink, because there are light plates; the screens are always dark, behind a glass.
- **Every color comes from `hue.rs`**, by what it is for (`hue::lit()`, `hue::pit()`), or through `hue::rgb`, `hue::gray` and `hue::own` for those that belong to one drawing: a theme changes all of them. `hue::light()` says if things are drawn as light (Aphelion) or solid (Default). `PRODIGEE_THEME=Aphelion` makes the tests of the panel use another theme; the pictures of Default must not change. See `docs/themes.md`.
- **`look.rs` has the letters and the icons**, and `widgets.rs` the knobs, faders and meters. What is on has the light of the theme and the rest is quiet: the colors left are those of the modules. No icon is a file: they are lines in a square of 16.
- **`app/bar.rs`** has the bar, the browser of what can be added (`SHELVES`), the line of news and what is seen in an empty song. The bar drops things by their importance as the window gets narrower; the test `the_bar_fits` looks at it.
- **The rack is as wide as there is room**, from 860 to 1200 points, and each row of knobs fills it: never write places in points from the left without asking for the width. The back has only its connectors.
- **The rack, the desk and the tracks show the same track**, `sequencer.chosen`. One click chooses it (`Action::Choose`) and moves only the other two; two clicks, or the button of the chosen one, go to the other place (`Action::Show` the rack, `Action::Strip` the desk, `Action::Track` the tracks). `Project::track_of` says of which track a module is. What senses the click of an empty place is asked before the controls that go over it, so that a knob chooses nothing.
- **Windows** are made with `look::window`, with one `look::primary` button and `look::segments` for what has few options.
- **In the desk the fader is what gives** (`Desk::foot_of`): first the sections, and what is left is for it.
- **`picture.rs`** draws a group of knobs that is an envelope (Attack, Decay, Sustain, Release) or a filter (Cutoff or Freq in Hz, with Reso): a new module has it by itself if its knobs have those names. `rack::balanced` shares the groups among the rows.
- After touching it, look at the pictures of the test `look`, at 1000, 1440 and 1920 points of width.

### The singer of the studio

- **`sung.rs` cuts the clips in phrases** and gives each one a key, made of all that changes how it is sung: voice, words, notes and take, but not the level nor where it is. What was sung is kept by that key, in memory, in `~/.cache/prodigee/sung`, in the file of the song and, for the demo songs, in `library/sung`. If how a phrase is made changes, `EDITION` has to go up.
- **`prodigee-voice` has the network**, written here (`net.rs`, `model.rs`), without other programs: it gives the same as the published one, with an error under 1 % (`tests/same.rs`). `choir.rs` sings what is missing, with half of the cores, and forgets the network after two minutes of nothing to do.
- **The pitch is drawn here** (`curve.rs`) and the network only follows it: it arrives late and goes over, moves, and its vibrato waits. It has a hole at each consonant without voice; without them words are lost. Each person has three examples, soft, usual and pushed, and `sung::Way` chooses by `force` and the velocity of the notes.
- **To rap** there is `talk` in `sung::Way`, that is read along the automation where each phrase starts, as `force` and the others.
- **One phrase is one take.** Takes laid one over another, with pitch and without it, and noise added, sounded as ghosts to a person, while the recognizer was happy.
- **The plan has the phrases as clips** (`Sound::Sung`): no delay in the engine, and nothing to calculate.
- **`Cum Dederit` is a project saved in the window** (`songs/cum.json`), and not code: to change it, open it, save it and put its `project.json` there, with the phrases that it sings now in `library/sung`.
- **After changing the words or the melody of a demo song** its phrases have to be sung again: `PRODIGEE_VOICES=folder SONG=light cargo test --release -p prodigee-voice --test demos -- --ignored --nocapture`, and the old files erased. A test says if one is missing.
- **The language is that of the words** (`lyrics::guess`) and not that of who sings. While a phrase is not sung there is a sketch of it (`sung::draw`), made aside by the live engine in some hundredths of a second; if the person is from another country, somebody from the country of the words does it.
- Spanish was taught here. How, and what went wrong on the way, is in `tools/voices/studio/README.md`.
- **A shout is not a guttural scream.** The second was taught first, and it was not what a rap wants. Measured in 90 actors (BERSt, CC BY 4.0), who shouts goes up some 10 semitones, takes strength to 1 to 2.5 kHz and gets cleaner, not rougher. Taught with pairs of the same person who talks and shouts, the singer of the studio learnt it, with the slow model in 40 steps and the pitch written. **It is not in the program, only what it sang** for `How I Could just Cure a Man`: if the words, the notes or the knobs of those singers change, the network of the program sings them, and it does not shout like that.
- A voice that is exactly in tune sounds digital. It needs the small movements of a real throat, and less guidance (2 and not 3).
- **What sounded as a machine was how the line was written, not the network**: with the time and the pitch of somebody real it was heard as perfect. The shouts of `How I Could just Cure a Man` copy stretches of real performances of other words, with about the same rhythm, and are only half corrected to the notes: the version that was more in tune was liked less. Their peaks go over 1, so the files are 8 dB lower and the `level` of the singers gives it back. Its other lines, near and quiet, are those of the program.
- Its judge was a speech recognizer, not an ear.

### The singer, live

- **What makes it alive was measured.** Against long notes of 20 real singers, the first voice had the pitch five times too still, harmonics that changed three times less, and pulses that were too sharp, which is what buzzes. Now each pulse is spread in time (`spread`), the pitch and seven parts of the spectrum have their own small movements, and the air comes in puffs with the cords. If any of it is touched, measure it again the same way: drift, vibrato, how much each harmonic moves, and how pointed each band is inside of a period.

- **The syllable is in its note** (`Note::word`), as a small text that is copied without memory. `lyrics::read` turns those of a clip into sounds when the plan is made: in Spanish with rules, in English with the list `en.words`, for which a word has to be whole. Both are always made, because the voice can change while it sounds.
- **A voice is a table of pairs of sounds**, each one with its spectral envelope, its air and whether the cords move, every 5 ms. There is no audio in it, so the joints are made by moving one envelope to the other (`Singer::frame`). A pair that nobody said takes the nearest one.
- **It declares 0.45 s of delay** and with that it knows what comes: the consonants are placed before the note, and shortened if they do not fit (`Singer::say`).
- **To make a voice**: sentences read by one person at 48 kHz, and the moment of each sound in them, by the Montreal Forced Aligner (`align/<name>/s/*.wav` with its `.lab`, and `out/<name>/s/*.TextGrid`); then `tools/voices/build.py work out`. Some 400 sentences are enough. `words.py` makes the list of English. When the library of instruments is made again, `library/voices` has to stay.
- **One's own voice** (`own.rs`, and its window in `studio.rs`) does the same without other programs: pitch, envelope and air of each sentence, and when each sound happens by moving the time of one of our voices that says the same text (`align`), three times, the last ones with the voice that is being made. Against the aligner of `tools/voices`, vowels start within 5 ms half of the times and 20 to 25 ms nine of ten. The pairs that were not read come from the nearest voice with the difference between both throats. The lines that are read are in `lines/`, ordered by how much each one adds.
- **The syllables have to be as many as the notes**: the last ones are lost otherwise. `Project::spare_syllables` counts them, the panel and the tools tell it, and the demo songs do not open with one of more. In a mix, what makes words clear is the level of the voice, little reverb and room for it near 2.3 kHz in guitars and choirs, in this order; turning all of the band down with a compressor did not help.
- It was checked with a speech recognizer: alone, it writes nearly all of what the four of them sing. Very high or very breathy it understands less.

## How to check it

Build first, and then run the two halves at once; each one takes about a minute:

    cargo build --workspace --tests
    python3 tools/suites.py core memory rack arrange surround newer blocks sounds
    python3 tools/suites.py library guitar singer dsp notes samplers instruments made effects more_effects melody hearing

Then, also at once:

    cargo test -p prodigee -p prodigee-tools -p prodigee-plugins
    cargo test --release -p prodigee-core --lib --test songs
    cargo check -p prodigee --no-default-features --all-targets
    cargo build --release -p prodigee

And after large changes, at random:

    PRODIGEE_CHANCE=5 cargo test --release -p prodigee-core --test chance
    tools/monkey.sh 1 12 3        # the panel, seeds 1 to 12, three times longer

Good to know:

- `PRODIGEE_SHOTS=folder cargo test -p prodigee --test panel` leaves pictures of the panel. Look at them after touching the interface: `faces*.png` has all the modules.
- Presets are written in `crates/prodigee-core/presets/*.txt` (`# kind`, `= Group`, `Name: key=value`), and `Spec::presets()` puts them after those of the module. `notes.txt` is written by `tools/presets/patterns.py`, with the rhythms drawn. After writing some, `tests/presets.rs` (ignored part) says how loud each one is and `tools/presets/level.py` puts them at the same level.
- `instruments.rs` tries every instrument and preset by itself: level, that it ends, that it costs little. A new one needs nothing there, but its tuning is worth a test.
- `PRODIGEE_ONLY="rosin plush"` makes `instruments.rs` and the faces of the panel look only at those, while they are being made.
- An instrument that chooses recorded sounds with a knob has its `picks` in `library.rs`; a knob that changes them makes a new plan.
- A new command has to be counted by hand in `ALL`, in `keys.rs`.
- The guide for other programs has only the first sentence of each `about`: it has to say what the module is.
- An instrument whose kind can be silent for a while and go on has to be in `Rest::new`, in `engine.rs`.
- With separate `CARGO_TARGET_DIR`s, two builds do not wait for each other.

## What is left

Nothing of this is urgent.

1. **Listen.** The sounds were checked by measuring them, not by ear. The drum machines are the ones that most need an opinion, and the digital one was only tried with test tones as recordings. In the library, the joints of the loops of strings and the balance of the demo song are what an ear should judge.
2. **Try with real machines**: sound cards with more than two outputs, MIDI keyboards and clocks, and the immersive file in a renderer made by others.
3. **Other programs in the open window** work only where there are Unix sockets; elsewhere, only the way without a window.
4. **Plugins** in other operating systems, and in Wayland by itself for the formats that draw with X11.
5. **Style warnings** of `cargo clippy`: some thirty, none of them an error.
