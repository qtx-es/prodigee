# What a complete studio has, and what of it is here

`[x]` done and tested · `[x]` to do. In the words of prodigee, not of other programs.

## Engine
- [x] 64 bits in every signal, coefficient and knob
- [x] Latency made up for in the whole rack
- [x] Surround and immersive sound: beds up to 7.1.4, objects, binaural monitor, ADM BWF
- [x] Modules that are silent rest, and each one says what it costs
- [x] A large song is shared among several cores, and sounds the same to the last bit

## Instruments
- [x] Classic two-oscillator synth with FM, ring and linked filters (`twin`)
- [x] Synth made of slots with cables (`modular`)
- [x] Graintable synth (`graintable`)
- [x] Mono bass (`bassline`)
- [x] Two layers that mix or morph (`layers`)
- [x] Hybrid synth with six engines (`prism`)
- [x] Piano by calculation (`piano`)
- [x] Tuned percussion, world instruments, voices (`mallets`, `world`, `choir`)
- [x] Sampler with zones of keys and velocities (`sampler`), and a library of recorded instruments for it
- [x] Loop slicer (`slicer`)
- [x] Singer with words in Spanish and English (`singer`)
- [x] Electric guitar by its strings (`guitar`), with amplifiers of valves and real loudspeakers in `amp`
- [x] Sampler whose time and pitch go apart: tape, grains, spectral and voice (`elastic`)
- [x] FM with six operators and a free matrix (`operators`)
- [x] Things that are hit, by calculation: strings, bars, skins, tubes (`object`)
- [x] Drawbar organ with its rotary speaker, electric pianos (`organ`, `electric`)
- [x] Drum designer with 16 pads (`pads`)
- [x] Combinator: several modules as one, with its own knobs

## Before an instrument
- [x] Arpeggiator, chords and scales, note echo, note tool, chance, drummer
- [x] Notes in steps, in lanes of different lengths (`lanes`)
- [x] Drum machine of buttons, with eight patterns (`beat`)
- [x] Notes in steps with patterns, ties and a curve for any knob (`steps`)
- [x] The drummer answers with soft notes, and each drum can stay in its place of the map

## Utilities
- [x] Dual LFO, step curves, CV mixer, gain tool, pump, mixers of 8 and 14 channels
- [x] MIDI out, with clock (`midi_out`)

## Effects
- [x] Equalizers, dynamics, saturation, tape, reverb, delay, modulation, filter, stereo
- [x] Vocoder, pitch corrector with voices, triple gate, grinder, timed curves, old machines
- [x] Amps and cabinets, convolution, echo machine, unison
- [x] Sweeper: phaser, flanger and filter with their own envelope (`sweeper`)
- [x] Chorus made in four ways (`quartet`)

## Sequencer
- [x] Clips of notes and audio, loop, recording, automation in lanes, MIDI control of any knob
- [x] Mute, solo, color and name of tracks; mute, name and color of clips
- [x] Join, reverse, scale and stretch clips; fades of audio clips
- [x] Quantize with strength, humanize, legato, scale the velocities
- [x] Insert and remove bars
- [x] Tempo that changes along the song, time signatures
- [x] Bounce a track in its place
- [x] Groove for each track
- [x] MIDI files, in and out
- [x] Versions: each turn of the loop is one, and each part of a clip chooses its own
- [x] Level of the click; templates
- [x] Follow the clock of another machine
- [x] Record what a channel, or the whole mix, gives while it plays
- [x] Choose the keys of the commands
- [x] Blocks: parts of the song that are written once and placed many times, with clips of the song over them

## Desk
- [x] Order of the sections, input gain, phase, expander, peak detection, automatic gain
- [x] Output buses and parallel channels
- [x] Copy and paste the settings of a channel
- [x] The big equalizer of a channel, over the desk

## Song
- [x] What is not saved is kept aside, and offered if the program ended without warning
- [x] The same for a recording that has not ended yet
- [x] Two demo songs: Neon weather and Seven lanterns (`src/songs`)

## Rack
- [x] Fold, name and copy modules; patches in files

## Plugins
- [x] CLAP, VST3, VST2, LV2, LADSPA
- [x] Their windows (X11), their state in the song, their delay compensated
- [x] Plugins that only give notes, before an instrument
- [x] Windows of CLAP plugins in Wayland without XWayland, if the plugin has them (tried only in part: no plugin at hand has them)
- [x] Each one in a process of its own, so that one that breaks does not take the song
- [ ] The other formats draw with X11, so they need XWayland; Windows and macOS

## The big round
In this order. What was here already gets the new part; the rest is a new module. A box is marked when it has its tests, its presets and its line in the README.

### 1. Dynamics, color and master
- [x] Bus compressor of the desk on by default in new songs, with its needle, side chain filter, mix and more ratios; the same circuit as a style of `comp`
- [x] Leveler of light: two-stage release that remembers, compress or limit (`comp`)
- [x] Preamplifier and equalizer of the seventies, with inductors and transformers
- [x] Valve preamplifier with two knobs of tone
- [x] Three bands up and down at once, with one knob for depth and one for time (`multiband`)
- [x] Loudness by a curve and not by time, whole or in three bands
- [x] Exciter: harmonics made only from the highs, and lows that are late
- [x] Transients with two bands, and its output limited (`transient`)
- [x] Drum bus: punch, body, dirt and clip in one
- [x] Master chain in one module: equalizer, bands, exciter, width, loudness, with a target; and an assistant that sets it by listening

### 1b. The face of the rack
- [x] Envelopes and filters drawn beside their knobs, and moved there; switches that slide; waves with their shape; rows that are full; the color in the head and not behind the knobs
- [x] The menu Audio as a panel: first if there is sound, then the card and the MIDI
- [x] The organ has its bars
- [x] A screen of its own for each new instrument of these rounds

### 2. Space, time and pitch
- [x] Reverb with nine more algorithms: huge and inverted spaces, plates of several metals, distance with early reflections apart, spring, gated, backwards
- [x] Delays with characters: tape, buckets, digital of the first years, diffused, backwards, with pitch
- [x] Two pitch shifters with delay, feedback and filter
- [x] Rotary speaker by itself
- [x] Distortion matrix: stages in any order with feedback and filters; many more curves in `heat`

### 3. Instruments
- [x] Analog polyphonic synth with circuits to choose: oscillators, five filters without delay in their loop, envelopes, and voices that are not equal
- [x] Eight layers of a mono synth, each with its arpeggio and its effects
- [x] Synth of dense unisons, four oscillators and two filters
- [x] Synth of six oscillators with FM, phase distortion and shaping
- [x] Patchable digital synth: phase distortion, fractal resonance, everything into everything
- [x] Additive synth: hundreds of partials, two sources that change each other
- [x] Bowed strings by calculation
- [x] Electric bass by its strings, with fingers, pick and slap
- [x] Four layers of recorded and made sound, moved by a point in a square; big ready sounds with an arpeggio
- [x] Acoustic kit with its microphones: close, over, room; and its own bus
- [x] In `prism`: what is missing of the newest wavetable synths

### 4. Before an instrument
- [ ] Chord sequencer; chords by key and mood that suggest the next one
- [ ] Bass line generator
- [ ] Pattern mutator
- [ ] Four note generators at once
- [ ] Steps with several notes each

### 5. To look and to correct
- [ ] Spectrum analyzer: slope, average, peaks, middle and sides, several tracks one over another, where they hide each other, phase and loudness
- [ ] Key, chords and tempo of a sound or of the song
- [ ] Notes of a recording: several voices at once, their drift, vibrato and formants apart
- [ ] Amplifier with its valves, bias, transformer and two microphones that are moved

## Not tried
- Atmos: the file follows the profile and is recognized as such, but it has not been opened in Dolby's own renderer
- MIDI with real machines, also the clock that comes from them, and sound cards with more than two outputs
