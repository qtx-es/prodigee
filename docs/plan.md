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

## Not tried
- Atmos: the file follows the profile and is recognized as such, but it has not been opened in Dolby's own renderer
- MIDI with real machines, also the clock that comes from them, and sound cards with more than two outputs
