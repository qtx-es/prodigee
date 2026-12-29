# A guitar that plays as people do: the plan for the computer that trains

For whoever goes on with this in a computer with a graphics card: a person or an assistant. It says what there is, what is wanted, with what, and when to stop. Nothing of the network is made yet. State of 29 December 2026.

Read before: this file whole, `docs/resume.md` (above all *What was decided, and why* and *The recorded guitar*) and the head of `tools/guitar/build.py`.

## Rules

- The person speaks Spanish: answer in Spanish, short.
- Never `git push` without being told so in that same request. Local commits are fine, in English, as those that there are.
- Never `Co-Authored-By` nor any other line that says who helped, in commits or anywhere.
- Only data and weights with a license that lets us use them in a program that is given away and may be sold: public domain, CC BY, or free software. Not "research only", not "non commercial", not "unknown". **Read the license at its source before downloading**, and write the credit down when it is used.
- No brands of guitars, amplifiers or programs in the interface or in the documents. No known riffs or songs in what is made to listen to.
- Downloaded files are not trusted: each one in its own folder, Python with `-I`, and weights only as `safetensors` or with `torch.load(..., weights_only=True)`.
- Data, checkpoints and sounds stay out of the repository. Only the tools, the final small weights and the credits go in.
- The judge is the person, by ear. Numbers choose what is worth being heard, and no more.

## What is wrong now

The person said of the guitars: the amplifiers and the dynamics are very good, but the sound itself still seems "a MIDI of the nineties, a little better". Real Guitar already plays real recordings, string by string (`crates/prodigee-core/src/modules/real_guitar.rs`), so there are two suspects:

1. **How it is played.** When each note starts, how strong, how out of tune, how it moves, how it stops: today they are dice with ranges written by hand (`Player::chord`, `finger`, `play`, `stop`). Each die is thrown by itself, and in a person they go together: a hand that hurries also hits harder, and a phrase breathes.
2. **What is joined.** A note is a stroke, then a body, then a stop, from different recordings.

Which of the two weighs more **is not known**. Step 0 finds it out before training anything.

## What others have done

| Work | What helps | What does not |
|---|---|---|
| [Expressive Guitar Synthesis via Controllable Latent Flow Matching](https://arxiv.org/abs/2610.36786) (2026) | Two stages: first the pitch and strength of each string in time, then the sound. The same two that are planned here | Acoustic guitar. 3.0 of 5 in overall liking with its best version. No published weights were seen |
| [GuitarFlow](https://arxiv.org/abs/2510.21872) (2025) | Electric. Goes from a sampled guitar to a real direct signal, in pieces of 4 s. It says that it trained in 12 minutes in one card | Without an amplifier it was hardly heard as more real than what it started from. Its code has no license: read the paper and do not copy the code. No weights |
| [DDSP-Guitar](https://github.com/erl-j/ddsp-guitar) (2023) | Code with the Apache 2.0 license, by strings | Acoustic. Its weights say "license unknown": only to compare, never to give away |
| [GOAT](https://arxiv.org/abs/2509.22655) (2025) | Almost 6 hours of electric guitar with its tablature | For research only, and asking for it: **do not use** |

## The data

| Collection | What there is | License | Used for |
|---|---|---|---|
| [Guitar-TECHS](https://zenodo.org/records/14963133) | Electric, direct signal with MIDI. `P3_music`: 12 pieces, 8 minutes, the only real music. `P1_chords`: 75 min. `P1_techniques`: 29 min. `P1_singlenotes` and `P2_singlenotes`: 9 min each. `P2_techniques`: not opened yet | CC BY 4.0 | both |
| [EG-IPT](https://zenodo.org/records/15205644) | Electric, direct signal, single techniques: 71 min of the bridge pickup and some 22 of each of the others, at 96 kHz | CC BY 4.0 | stops, slurs, bends |
| [GuitarSet](https://zenodo.org/records/3371780) | Acoustic, 360 pieces of about 30 s by 6 players, **each string recorded apart**, with notes, pitch in time, beats and tempo | It is remembered as CC BY 4.0 and **was not confirmed**: look at it first | how it is played |

To keep in mind:

- **Eight minutes of real electric music is very little.** That is why step 1 leans on GuitarSet: how a hand moves in time, in strength and in pitch passes well from acoustic to electric; how long a note lasts and its colour do not, and those come only from the electric ones.
- **Our recorded guitar is made of EG-IPT.** Pairs of "ours and real" with the notes of EG-IPT teach nothing: it is the same recording. For step 2 only Guitar-TECHS counts.
- **Split by player, and not by piece**: in GuitarSet one whole player is left for the test. In Guitar-TECHS, pieces 10, 11 and 12 of `P3_music` are for the test and are never trained with.
- The MIDI of `P3_music` comes later than its sound: from 7 to 37 ms, by the piece, and some 21 in most. Measure it in each piece and put it right before learning anything about time.
- The two sides of `P3_music` are the same jack. Take one.
- The folder of the direct signal inside of each zip is `audio/directinput`, and that of the notes, `midi`. The videos are not needed.

## Step 0: look at what there is, and find who is guilty

1. Say which system, card, memory and disk there are (`nvidia-smi`, `df -h`). Tell the person before taking more than 20 GB.
2. A virtual environment out of the repository with PyTorch for that card, `numpy scipy soundfile soxr librosa safetensors`. Rust from rustup. In Windows the whole program does not compile (the plugins are only for Linux), but `prodigee-core` passed `cargo check` for it, and that is all that is needed here. It was never run there.
3. Leave real and ours side by side. Put the wav and mid files of `P3_music` in one folder and:

        python3 -I tools/guitar/beside.py that_folder beside
        BESIDE=beside cargo test --release -p prodigee-core --test beside -- --ignored --nocapture

   Of each piece it leaves `NN.di.wav` (the person), `NN.ours.wav` (the module with the same notes) and both through the same amplifier, `*.amp.wav`. (`BESIDE` has to be the absolute path: the test starts in the folder of its crate. In PowerShell: `$env:BESIDE="C:\...\beside"`.)
4. **The experiment that decides.** For three pieces make a third version: our recordings moved by the hand of the person. That is, measure in the real one, note by note, the start, the strength, the pitch in time and the stop, and make our recordings follow them. It can be done in Python with the pieces of `mahogany.guitar` (its format is in `build.py` and `recorded.rs`), without touching the engine.
5. Let the person hear the three through the amplifier, without saying which is which:
   - if the third is much closer to the real one, the hand is guilty: **step 1**;
   - if it is as bad as ours, the joints and the sound are guilty: **go straight to step 2**;
   - if it is in the middle, both, in order.

**Stop here and ask.** This is the cheap test that keeps from training the wrong thing.

## Step 1: a network that plays

It changes notes that are written into notes that are played. It makes no sound: it moves the recordings that there are, so the timbre goes on being real.

**In**, for each note, with 16 notes before and 16 after: string and fret, length, time since the last one (in all and in its string), interval, how many sound at once and its place among them, where in the beat it falls, tempo, written velocity, and whether it is muted, tied, slid or bent.

**Out**, for each note:

| What | Unit | Where it goes today |
|---|---|---|
| How early or late it starts | ms | `Player::chord`: `late`, `wait` |
| Strength, against the usual of its string | dB | `Player::play`: `asked` |
| Pitch at the stroke, and where it settles | cents | `Str::press`, from `Player::finger` |
| Vibrato: depth, rate, when it begins | cents, Hz, s | `Str::vib` |
| When it really stops, and how fast | ms, dB/s | `Player::stop`, `Str::loses` |
| Time between the strings of a chord | ms | `h.strum`, `step` |

- In GuitarSet, "early or late" is against the grid of its beats. Guitar-TECHS has no grid: from there come only strength, pitch and stops.
- **It has to throw dice, not give the mean.** The mean of all players is a machine again. A mixture of distributions, or a small flow, for all of the outputs of a note together, each note knowing what came out for the ones before.
- Start small: a transformer or a recurrent network of 1 to 3 million numbers. With three hours of music a larger one learns it by heart. Stop when the player that was left out gets worse.
- Augment with what does not change the hand: tempo a little up and down, frets moved together.

**Compare always with two simple things**: the dice of today, and dice with the same spread that was measured in people but each by itself. If the network does not win over the second, what helped were better numbers: put them in `real_guitar.rs`, and there is no need for a network. That would be a good result too.

**Numbers**: how likely what the left-out player did is; the spread of each output and how each goes with the one before and with the others, against people. **Ear**: the three test pieces and `SONG` parts of our own songs, blind.

### In the program

- A module gets its notes when they sound (`Processor::process`) and declares no delay: it can be late and never early, and it does not see what comes. So the network goes where the plan is made, as the words of the singer (`lyrics::read` when the plan is made; search for `word` in `engine.rs`), and each note arrives with how it is played already written. What is played live goes on with the dice of today.
- The same `take` gives always the same hand, and two guitars with different `take` are two people.
- One knob, `Hand`, from 0 (as written) to 1 (as a person), and 0 has to sound exactly as today: old songs do not change by themselves.
- **The audio thread does not allocate or wait.** Everything inside is 64 bits.
- Weights in one file of less than 5 MB, read with plain Rust: `tools/neural/train.py` with `modules/prism/neural.bin` is a small example, and `crates/prodigee-voice/src/net.rs` a large one. No Python nor card where the program runs.
- A test that compares what Rust gives with what PyTorch gave for the same notes, under 1e-4.
- Credits in `library/guitars/CREDITS.md` and in `library::credits`.

## Step 2: a network that makes the sound

Only if step 0 or the ear after step 1 ask for it. It is less sure than the first one.

- It takes the direct signal of our module and gives another one as if somebody had played it, **before the amplifier**, which hides part of its defects. Flow matching from ours to the real one, in pieces of 4 s that overlap.
- The pairs are made with `beside.py` and `beside.rs` from `P3_music` (without 10, 11 and 12), `P1_chords`, the techniques and the single notes. `beside.py` looks for names that end in the same number: for the others it has to be taught to pair them.
- If it works inside of a codec, the license of its weights has to allow it: many are not commercial. The codec alone, without a network, goes first through the amplifier and to the ear: if it already spoils a real guitar, it is no use.
- Train with the error of the signal and also after a simple distortion, different each time: what is not heard clean is heard very much there.
- It has to keep pitch, time and stops within what the ear lets pass (5 cents, 5 ms), and invent no notes. In low riffs with a lot of gain, a false partial is a wrong note.
- In the program it would be as the sung phrases: calculated aside and kept as sound (`Sound::Sung`, `crates/prodigee-voice`), with the recorded guitar sounding until it is ready. Measure how long it takes in a common processor without a card before going far: more than ten times what the phrase lasts is too much.

**It stays only if the person prefers it blind to what there is.** If not, it is told and left out.

## What has to come back

In a branch, `guitar-hand`:

- `tools/guitar/hand/`: prepare, train, judge and export, each with how it is run in its head.
- The final weights, the Rust that reads them, its tests, and the credits.
- In this file, a part *What happened*: the data that was used, times, numbers, what did not work and why.
- A folder out of the repository with what is to be heard: `piece_1_a.wav`, `piece_1_b.wav`…, all at the same loudness, and which is which in a file apart.

Before giving it as finished: `cargo test --release -p prodigee-core --test real_guitar --test guitar --test cost`, with `cost` alone, because it measures time.

## What happened

### Step 0 (29 December 2026): made, and heard

A card with 16 GB (RTX 5080), 62 GB of memory, 32 threads, and 18 GB of disk left after the environment, which takes 6 GB: little for GuitarSet with each string apart. Look at the disk before step 1.

- `tools/guitar/hand/moved.py` makes the third version, `check.py` says if its measures are to be trusted, and `blind.py` leaves what is to be heard, equally loud, with the key apart. Each one takes less than half a minute for nine pieces.
- The three pieces are 02, 03 and 06: those that are measured best. The three versions go through `round valves` with the same strength at its input.
- **The MIDI of `P3_music` has a channel for each string**, from 0, the high one. So it is known where each note was played, and the third version uses the same strings.
- The player in Python is like the module: with notes that only one string has, within 1 dB in nearly all of the bands up to 7 kHz.
- When a hand that is known plays those pieces, what is measured is wrong by (median) 0.4 to 1.4 ms in the start, 1.5 to 2.1 dB in the strength, 2 to 3 cents in the pitch and 10 to 15 ms in the stop. **The stop is the weakest one**: it was found in 265 of 576 notes, and in the others it is that of the MIDI. The start was found in 456, and the pitch in 440.
- Strength cannot be measured note by note in chords: the partials are shared. All of the notes together have to give the spectrum that is heard (`strengths`).

What has to be kept in mind when judging:

- **Ours already has part of the hand**: `beside.py` gives it the times and velocities of the MIDI of the person. The experiment only says what is missing over that, and not how far the dice of the module are from a person in a song that is written.
- Slides, hammers and bends that the MIDI wrote as separate notes are plucked in both of ours.
- The other guitar has another colour, and it was not equalled: the direct signal of the person has some 10 dB more over 4 kHz, and sharper edges. That is of the sound and not of the hand.
- The person plays around frets 9 and 10 in pieces 03 and 06, where the module, with `Position` in 2, stays low.

What the person said, blind, from the most real to the least:

| Piece | First | Second | Third |
|---|---|---|---|
| 1 (02) | moved, though the person was better in some things | person | ours |
| 2 (03) | person, by far | moved | ours |
| 3 (06) | person | ours | moved |

The moved one won over ours in two of three, and the real one over both in two of three: it is **in the middle**. The hand helps and is not enough. They are three pieces and one listener: it says where to begin, and proves nothing.

### Step 1 (29 December 2026): it wins in numbers, and waits for the ear

- GuitarSet is CC BY 4.0: seen in its record of Zenodo. Annotations and the original sound of each string, 9 GB open, out of the repository. 360 pieces, six players, 62276 notes. Two pieces were written late and one note twice, as its issues 4 and 5 say: `prepare.py` puts it right.
- **The times of its notes are not good enough**: against 20681 starts that nobody could doubt, the sound comes 13 ms before what is written, and from 5 to 35. So starts are measured in the sound (83 % of the notes have a clear blow), half of them within 1 ms of the median and nine of ten from 4 ms early to 17 late. In the rest, how late they are is not learnt.
- The strokes of people are 14 ms (median) away from the grid. The module has 4 ms, and always late.
- An acoustic guitar has hardly any vibrato: 1 % of the notes. It is not learnt from here.
- `train.py`, with each player left out in turn and another one to say when to stop. Nats for each note, less is better: dice by themselves 7.09, a network that only sees its note 5.63, **the network 5.33**, better than both with all six players. 0.4 million numbers were better than 1.4. It takes less than 7 minutes for each player.
- Against dice it wins by a lot, and against the one that sees only its note by little (0.10 to 0.51): most of what is won is knowing string, fret, length and place in the chord. In the pitch the small one is even better.
- How strong a note is goes with the one before: 0.42 in people, 0.54 in the network, 0.14 in the small one and 0 in dice.
- Heard blind, in three parts of `Ten feet of wire`: in the riff the network won over the dice of the module, in the arpeggio too, and the lead was too low to say.

### In the program (29 December 2026)

- `modules/hand.rs` reads the weights (`library/guitars/hand.net`, 1.6 MB) and plays all of the notes of a track when the plan is made, never in the audio thread: 726 notes take 27 ms, and they are kept while nothing changes. It gives the same as PyTorch, within 0.00002 (`tests/hand.json`).
- **`Hand`** says how much. New guitars and all of the presets have it in 1; songs of before do not have it, and sound the same, bit by bit (five parts of four songs, compared with `main`).
- `Two guitars` are two people. What repeats is not played twice in the same way, and `Take` is another time that it is played.
- **`Playing`** is the way of playing, 29 of them, and both knobs can have a line of automation: the same guitar plays the verse in one way and the chorus in another.
- **The ways are written by hand, not learnt** (`HOW`). It was tried to learn them: with the style of the music and the player told to the network, the error was the same (5.33) and what came out hardly changed (from 24.8 to 28.8 ms of looseness, against 20.6 to 31.7 in people). So the network puts what goes together in a person, and the table says how much of it, how far behind, and where it leans. They were not judged by ear yet.
- Not in the program: when notes stop, and vibrato, which GuitarSet hardly has.

### Step 2 (29 December 2026): tried, heard, and left out

- **A network that makes the whole sound changes notes.** It went from ours to a person in a spectrum of 128 bands, and back to a wave with a decoder with the MIT license. The decoder alone kept a real guitar within some 3 dB after the amplifier, but in two pieces that were never seen the notes agreed with those of the person 0.67 and 0.27, where ours has 0.88 and 0.76. Those bands do not tell a semitone from the next in the lows.
- **A small one that only moves the strength of each band** of our own recording cannot invent notes, and in numbers it went nearly half of the way to the person. Blind and with the same colour, the guitar that there is won over it, by a lot. So it is not in the program.
- `beside.py` turns off ties, vibrato and the noise of the fingers, and the colour of the other guitar gives the person away: put the same colour in all of them before asking.
- Piece 12 of `P3_music` has notes that are not those of its sound, and the person of piece 11 was heard as bad: they are no use as judges.
- What it did find is a mistake of ours: a low note that is let ring was cut by the next one, taken for a slur (`Hand::rings`).
- Not used: GOAT, that is for research only, and a set whose authors ask not to teach generators with it.
