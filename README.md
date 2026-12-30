<p align="center"><a href="https://prodigee.qtx.es/"><img src="www/favicon.svg" alt="" width="96"></a></p>

<h1 align="center">prodigee</h1>

<h3 align="center">A whole studio, in one rack.</h3>

<p align="center">Synthesizers, drums, a guitar with hands, voices that sing your words, cables at the back, one sequencer for the
whole song and a classic mixing desk. Native, in Rust.</p>

<p align="center"><a href="https://prodigee.qtx.es/#listen"><b>▶ Listen to the demo songs</b></a> · <a href="https://prodigee.qtx.es/"><b>prodigee.qtx.es</b></a> · <a href="https://github.com/qtx-es/prodigee/releases/download/v0.1.0/prodigee-0.1.0-linux-x86_64.tar.gz"><b>⬇ Download 0.1.0 for Linux</b></a></p>

<p align="center"><sub>Version 0.1.0 · more than 90 modules · 77 recorded instruments · 64 bits · up to 7.1.4 · CLAP, VST3, VST2, LV2 and LADSPA · MIT or Apache-2.0</sub><br>
<a href="https://github.com/qtx-es/prodigee/releases/latest">Releases</a> · <a href="CHANGELOG.md">Changelog</a> · <a href="#%EF%B8%8F-some-of-its-modules">Modules</a> · <a href="#%EF%B8%8F-build-it">Build it</a> · <a href="#using-it">Using it</a> · <a href="#singer">Singer</a> · <a href="#real-guitar">Real Guitar</a> · <a href="#how-it-is-made">How it is made</a> · <a href="#%EF%B8%8F-licence">Licence</a></p>

<p align="center"><a href="https://prodigee.qtx.es/"><img src="www/img/hero.webp" alt="prodigee while a song plays: rotors that turn, four rings of notes and the sequencer, half in wood and half in dark glass" width="860"></a></p>

<div align="center">

| The cables | The desk | Another theme |
|:-:|:-:|:-:|
| <img src="www/img/default_cables.webp" alt="The back of the rack, with its cables" width="280"> | <img src="www/img/default_desk.webp" alt="The mixing desk" width="280"> | <img src="www/img/aphelion_rack.webp" alt="The rack in the theme Aphelion" width="280"> |

</div>

## 🎚️ Some of its modules

Each one has its own face, here in two of the themes: Walnut, of wood and metal, and Aphelion, of dark glass. There are 51 in [prodigee.qtx.es/modules.html](https://prodigee.qtx.es/modules.html).

<table>
<tr>
<td width="50%" valign="top"><a href="www/img/modules/equalizer_walnut.webp"><img src="www/img/modules/equalizer_walnut.webp" alt="Equalizer"></a><br><b>Equalizer.</b> 24 bands, dynamic as a whole or frequency by frequency, without delay or of linear phase.</td>
<td width="50%" valign="top"><a href="www/img/modules/compressor_aphelion.webp"><img src="www/img/modules/compressor_aphelion.webp" alt="Compressor"></a><br><b>Compressor.</b> Clean, glue, opto, fet and light. The threshold is dragged over the last seconds.</td>
</tr>
<tr>
<td width="50%" valign="top"><a href="www/img/modules/multiband_aphelion.webp"><img src="www/img/modules/multiband_aphelion.webp" alt="Multiband"></a><br><b>Multiband.</b> Three bands that turn down and lift, over the spectrum.</td>
<td width="50%" valign="top"><a href="www/img/modules/reverb_walnut.webp"><img src="www/img/modules/reverb_walnut.webp" alt="Reverb"></a><br><b>Reverb.</b> Sixteen lines, five spaces, and how long each frequency lasts, drawn by hand.</td>
</tr>
<tr>
<td width="50%" valign="top"><a href="www/img/modules/heat_walnut.webp"><img src="www/img/modules/heat_walnut.webp" alt="Multiband Drive"></a><br><b>Multiband Drive.</b> Lows, mids and highs, each with its own dirt, of eighteen curves.</td>
<td width="50%" valign="top"><a href="www/img/modules/limiter_aphelion.webp"><img src="www/img/modules/limiter_aphelion.webp" alt="Limiter"></a><br><b>Limiter.</b> It sees what comes, and measures the peaks between samples and the loudness in LUFS.</td>
</tr>
<tr>
<td width="50%" valign="top"><a href="www/img/modules/filter_aphelion.webp"><img src="www/img/modules/filter_aphelion.webp" alt="Moving Filter"></a><br><b>Moving Filter.</b> Two filters that an LFO in time and the level of the sound move.</td>
<td width="50%" valign="top"><a href="www/img/modules/deesser_walnut.webp"><img src="www/img/modules/deesser_walnut.webp" alt="De-esser"></a><br><b>De-esser.</b> It compares the esses with the voice: the same in a whisper and in a shout.</td>
</tr>
<tr>
<td width="50%" valign="top"><a href="www/img/modules/neighbours_walnut.webp"><img src="www/img/modules/neighbours_walnut.webp" alt="Loud Neighbours"></a><br><b>Loud Neighbours.</b> A recorded kit with its three pairs of microphones: hit the drums, move the faders.</td>
<td width="50%" valign="top"><a href="www/img/modules/amp_aphelion.webp"><img src="www/img/modules/amp_aphelion.webp" alt="Amps and Cabinets"></a><br><b>Amps and Cabinets.</b> Valve by valve from their circuits, and two microphones dragged before the cone.</td>
</tr>
<tr>
<td width="50%" valign="top"><a href="www/img/modules/weather_aphelion.webp"><img src="www/img/modules/weather_aphelion.webp" alt="Bad Weather"></a><br><b>Bad Weather.</b> Three distortions in any order, with a feedback that is tuned to a note.</td>
<td width="50%" valign="top"><a href="www/img/modules/skies_walnut.webp"><img src="www/img/modules/skies_walnut.webp" alt="Nine Skies"></a><br><b>Nine Skies.</b> Spaces that are not rooms: a horizon without walls, plates of gold, a cloud.</td>
</tr>
<tr>
<td width="50%" valign="top"><a href="www/img/modules/merry_walnut.webp"><img src="www/img/modules/merry_walnut.webp" alt="Merry-go-round"></a><br><b>Merry-go-round.</b> A horn and a drum that turn, each one with its weight.</td>
<td width="50%" valign="top"><a href="www/img/modules/ladders_aphelion.webp"><img src="www/img/modules/ladders_aphelion.webp" alt="Two Ladders"></a><br><b>Two Ladders.</b> Two voices at another pitch, with a feedback that makes them climb.</td>
</tr>
<tr>
<td width="50%" valign="top"><a href="www/img/modules/crossroads_aphelion.webp"><img src="www/img/modules/crossroads_aphelion.webp" alt="Crossroads"></a><br><b>Crossroads.</b> Four layers and a point that goes among them.</td>
<td width="50%" valign="top"><a href="www/img/modules/lightyear_walnut.webp"><img src="www/img/modules/lightyear_walnut.webp" alt="Lightyear"></a><br><b>Lightyear.</b> 256 sines, moved together by a lens.</td>
</tr>
<tr>
<td width="50%" valign="top"><a href="www/img/modules/progress_walnut.webp"><img src="www/img/modules/progress_walnut.webp" alt="What Comes Next"></a><br><b>What Comes Next.</b> Chords that say which ones go well after them.</td>
<td width="50%" valign="top"><a href="www/img/modules/four_minds_aphelion.webp"><img src="www/img/modules/four_minds_aphelion.webp" alt="Four Minds"></a><br><b>Four Minds.</b> Four generators, each one at its pace.</td>
</tr>
<tr>
<td width="50%" valign="top"><a href="www/img/modules/singer_aphelion.webp"><img src="www/img/modules/singer_aphelion.webp" alt="Singer"></a><br><b>Singer.</b> Twelve voices that sing the words of the notes, in English and in Spanish.</td>
<td width="50%" valign="top"><a href="www/img/modules/rosin_walnut.webp"><img src="www/img/modules/rosin_walnut.webp" alt="Rosin"></a><br><b>Rosin.</b> A bow that catches the string: where it goes, and how much it weighs.</td>
</tr>
</table>

## 🎛️ Build it

A rack of synthesizers, drums and effects, with one sequencer for the whole song, a classic mixing desk, audio recording, surround up to 7.1.4 and the plugins of Linux. Other programs can work in it too, by the Model Context Protocol. Its sounds are computed, and Prism can also play your samples.

With [Rust](https://rustup.rs/) installed:

    cargo run --release                          # opens Last Continue, a chiptune that grows: press space
    cargo run --release -- --demo neon           # or lightning, snow, cure, cum or armadillo: whole songs, also in File > Demo songs
    cargo run --release -- song.prodigee
    cargo run --release -- --render song.prodigee out.flac  # or .wav: the whole song, without a window or a sound card

On Linux it needs the ALSA headers (`alsa-lib` in Arch, `libasound2-dev` in Debian). Without them, or on a machine with no sound, `--no-default-features` compiles it silent.

## Using it

| | |
|---|---|
| Space | play, stop |
| F4 | a keyboard for the chosen track: with the mouse, or with the rows of Z and Q. The arrows change the octave. While it is open, the letters are notes and not shortcuts |
| A | what can be added: write a part of its name, or of what it does, and Enter takes the first one |
| F5, F6, F7, F8 | the desk, the rack, show or hide the sequencer, all the equalizers |
| Tab | turn the rack around, to the cables |
| Knobs and faders | drag; with Shift, fine; double click, back to its default |
| Clips | drag to move, also to another track, or with Ctrl/Cmd to leave a copy; from their ends to change their length; double click opens the notes, or creates a clip where there is none; right click for the rest. Ctrl/Cmd C, X and V copy, cut and paste where the song is, in the chosen track; with a clip open, V adds the notes to it. Ctrl/Cmd D duplicates, Delete removes |
| Ruler | click to go there; drag its two handles for the loop (L) |
| Wheel | moves; with Shift, along the song; with Ctrl/Cmd, zoom |
| Notes | click to add or remove, drag to the right to make them longer, right click to change how hard they are played |
| Cables | drag from one connector to another; pull from an input to unplug |
| Ctrl/Cmd Z, Shift Z | undo, redo, also what other programs do |
| Ctrl/Cmd S, O | save, open |

The rack, the mixer and the tracks always show the same track. **One click chooses it**, in any of the three: on its name, on its strip or on any module that it goes through, also an effect; the other two bring it to view, and what is under the hand does not move. **A double click goes to the other place**: from a track to the mixer, or to the rack if the mixer is what is seen; from a strip to its instrument in the rack; from the head of a module to its strip. The small button in the chosen one does the same, and a right click has all the ways. To move a knob or a fader chooses nothing. In the rack, a thread of light joins all that the chosen track goes through.

The menu **View** has everything that can be seen and the size of all of it, from 80 to 200 %, also with Ctrl and + or −. Modules are dragged by their heads to another place in the rack; Esc leaves them where they were. The tracks too, by their names, and there each one takes its effects and its channel with it. What is added is chosen and brought to view. In the desk, the wheel goes along the channels, and over the sections of a strip it goes through them. **Strips** leaves only a part of the channels above the faders, for the screens where all of it does not fit. Each channel draws its tone over its fader: a click on it opens the whole equalizer in small knobs, and another one closes it.

All of these can be changed in **File > Keys of the commands**, and are kept in `~/.config/prodigee/keys.json`.

What is not saved is kept aside every few seconds, and what is recorded, while it sounds. If the program or the computer stops without warning, the next time it offers to bring the song back. It is in `~/.local/state/prodigee/unsaved`, and it is removed when the song is saved.

Next to the meter of the master, **load** says how much of its time the sound takes; over it with the mouse, which modules take the most. Those that are silent rest and take nothing, and a large song is shared among up to four cores.

**Buffer**, in the menu **Audio**, is what the sound card asks for each time. The smaller, the sooner a key or a microphone is heard; if the sound breaks up, choose a larger one. Over it the menu says how long it takes in all: what is of the card, and what is of the song, which is what its effects need to look ahead (some 4 to 13 ms in the demo songs, most of it of the limiters and amplifiers). In Linux the threads of the sound go before all others if the user is allowed to (`rtprio` in `/etc/security/limits.d`, as in the group `audio` or `realtime` of many systems). For the last 15 % of speed, compile it for your processor: `RUSTFLAGS="-C target-cpu=native" cargo run --release`.

### Themes

View, Theme: **Default**, dark metal and amber; **Aphelion**, dark glass and thin lines with light only where something is; or **Walnut**, machines of wood, metal and bakelite, where each module has its own plate, knobs, lamp and sign. Others can be written in text files: [docs/themes.md](docs/themes.md).

### Blocks

A block is a part of the song that is written once and placed many times. **Blocks**, over the tracks, makes one, empty or from what is between the marks of the loop. While a block is open the tracks show what it has, and everything works as in the song: clips, automation, recording. Drag its end to change its length. **Song** goes back.

In the song, a double click in that row places the chosen block. Dragged by its end it repeats, and by its start it begins later. Where two of them are, the last to start sounds, and the other one goes on after it. What the tracks have of their own goes over the blocks, and the tool **Mute** silences a track in one place only. With a right click a block is written in the tracks, to change it there.

### Files, in and out

**File > Import**, or files dropped on the tracks, brings WAV, FLAC, MP3, Ogg Vorbis, M4A (AAC and ALAC), AIFF and MIDI. Several sounds at once start together, each in its track, and `prodigee drums.wav voice.flac` starts a song with them. The samplers open the same ones. **Export** writes the song, what is between the marks of the loop or each channel, in WAV or FLAC of 44.1 to 96 kHz, as loud as it is, with its peak at -1 dB or at the LUFS of streaming, podcasts or television. It is only turned up as far as its peaks allow. The whole song for loudspeakers, for Atmos and as MIDI have their own entries.

### Recording notes

Press Record (Ctrl/Cmd Enter) with no audio track armed and play: with the mouse, with the letters or with a MIDI keyboard. All the MIDI keyboards that are plugged in play in the chosen track, with their velocity and their pedal. Each note is written when its key goes up, over what the clip had or in a new one. With the loop on, it goes around and you can play over what you played before. It is a single step of undo.

The time of each note is that of the engine, moved back by the delay of the sound card and of the effects. **Record**, in the keyboard, leaves the notes as they were played or moves them to a grid; a clip can also be quantized later, with a right click.

### If the sound gets stuck

**Reset** (Ctrl/Cmd Shift R), next to the load, stops the sound engine and starts it again, with the sound card. Nothing is left sounding, the song stays where it was, stopped and unchanged, and what was being recorded is kept.

### Recording audio

Add an Audio Track, turn on its **R** and press Record (Ctrl/Cmd Enter). There is a bar of click before it starts, if Count-in is on, and C keeps the click while it plays. **in** lets you hear the input through the desk: with headphones, or it will howl. Several tracks can record at once, each with the side of the input that it chooses.

With the loop on, each turn is recorded and becomes a **version** of the same clip; so does what was there before, if it is recorded over. The number in the corner of the clip goes from one to the next. Cut the clip (the tool **Cut**) and choose for each part the best one: the joins do not click. The level of the click is in **Audio**.

What is recorded is moved back by the delay that the sound card declares, so that it falls where it was played. It takes the place of what was there in the track, and undo brings that back. The menu **Audio** chooses the output, the input and which pair of its channels is heard; the input is only open while a track asks for it. While a track is armed, its meter shows what comes in. The takes are saved inside the `.prodigee` file, which is a zip with the project and its WAVs. They are of 32 bits with decimals, so nothing is lost, and at the rate at which they were recorded they are played sample by sample. If the rate is another one, they are converted with 90 dB of rejection. They do not stretch if the tempo changes.

**Records**, in the header of an Audio Track, chooses what it takes: the sound card, any channel after its fader, or the whole mix. It records while the song plays, with what you move in that moment, and lands in its place to the sample. The quick way is a right click on the name of a channel in the desk, **Record it in a new track**.

### The notes of a recording

A double click on a clip of audio opens it as notes: each one that is sung or played is where it sounds, with its vibrato drawn. Dragged up or down it changes its pitch, to a side its moment, and by its ends how long it lasts; what is at its sides stretches with it. **In tune** takes them to the nearest note of a scale, **To the grid** to their time, both as far as **Strength** says, and **Straight** takes away the vibrato and the slides. With a right click a note is cut in two or joined with the next. The voice keeps its timbre, what is not touched stays sample by sample as it was, and the recording is kept, so that everything can be changed again another day. **To an instrument** writes its notes in a new track.

There are three ways to hear it, and it chooses one. **Voice** is for one voice or one instrument: each note also has its drift, its vibrato, its level and its throat, that makes who sings smaller or bigger without moving the pitch. **Several** is for a piano, a guitar or anything with some notes at once: each one is taken apart from the others and moves alone, so a major chord becomes minor, or a wrong note is silenced, while the rest stays. **Hits** is for drums: it cuts where they start and moves only their time. **Which?** finds the scale. With several notes, very high ones and octaves can be missed: a short recording of one instrument works better than a whole song.

**Key, chords and tempo...**, with a right click on a clip of audio, hears a recording and says its key, how far from 440 Hz it is, its chords and its tempo, and writes them in the song if you want.

### Following another machine

In the menu **Audio**, choose whose MIDI clock the song follows. It starts, stops and goes where that machine says, and takes its tempo; a recording waits until it starts. The module MIDI out does the opposite: it sends the clock.

In macOS the permission for the microphone is asked in the name of the terminal from which the program was started. If it is denied, silence is recorded.

### Export

With a right click on the name of an instrument, **Turn it into audio** writes what it plays in a new audio track.

**Export for Atmos…** writes an ADM BWF of 48 kHz with a 7.1.2 bed and objects: each channel **goes as** an object or in the bed, and it comes as an object. **Export all the loudspeakers…** writes a WAV with those of the chosen format. The file follows the [ADM profile](https://adm.ebu.io/) of the Atmos masters; it has not been tried in Dolby's own renderer.

**File, Keep as a template…** keeps the song to start others from it, in **New from**.

### From other programs

prodigee speaks the [Model Context Protocol](https://modelcontextprotocol.io/), so that any program that knows it can work with a song. prodigee talks with nobody by itself and needs no account or key.

With the song that is open in the window: turn on **File, Let other programs work here**, which stays so for other days, and add it to the other program once. In one with a command for that, as Claude Code:

```
claude mcp add prodigee -- /path/to/prodigee --mcp
```

It plays, stops, changes the rack, listens to it, imports, exports and saves. Each change is seen and heard as it is made, is told in the line below and is a step of undo.

With a song that has no window, for scripts or for a computer without a screen; if the file is not there, it is a new song:

```
claude mcp add song -- /path/to/prodigee --mcp /path/to/song.prodigee
```

Nothing is written in its file until `save`; what was not saved when it ends is offered the next time that the window opens. Do not have the same song open in both.

It works only inside of this computer and for this user, by a socket in a private folder (Linux and macOS), without the network. Whoever is let in can read and write songs and sounds wherever the user can. They cannot open the microphone, nor open another song over changes that are not saved, and they write over a file only if they say so.

### Plugins

**Add, Plugins** has those of the computer: CLAP, VST3, VST2, LV2 and LADSPA, instruments and effects. They are looked for when the program starts, in the usual folders (`~/.clap`, `~/.vst3`, `~/.vst`, `~/.lv2`, `~/.ladspa`, the same in `/usr/lib` and `/usr/local/lib`, and in `CLAP_PATH`, `VST3_PATH`, `VST_PATH`, `LV2_PATH` and `LADSPA_PATH`). Each file is opened in a process of its own, so one that breaks does not take the program with it.

Those that give notes (arpeggiators, chords, sequencers) go before the chosen instrument. They are like any other module: with cables, automation, MIDI control and undo, and what they have inside is saved in the song. **Open window** shows their own window (it needs X11 or XWayland; without them, only CLAP plugins that can open a window in Wayland by themselves). Each plugin runs in a process of its own: if one breaks, its sound goes through as it came, the song goes on, and **Start again** in its module brings it back with what the song has of it. A song with a plugin that is not in the computer opens: the sound goes through it, and what it had is kept.

### Surround

The master has a **format**: stereo, 5.1, 7.1, 5.1.4, 7.1.2 or 7.1.4. The room (F9) places each channel by dragging it. With headphones, **Monitor** lets the loudspeakers be heard around the head, from the measurements of [KEMAR](https://sound.media.mit.edu/resources/KEMAR.html) (Gardner and Martin, MIT).

### Effects

With a track chosen, an effect of **Add** goes into it already plugged in, and taking it away closes the gap. In the same menu they can be sent to the master instead: they go after its compressor and before its fader. All have presets in their head.

| | |
|---|---|
| Equalizer | 24 bands that follow the analog curves up to 20 kHz (matched filters, after [Vicanek](https://www.vicanek.de/articles/BiquadFits.pdf)), with slopes from 6 to 96 dB per octave and a wall, in stereo, mid/side or left/right. Dynamic as a whole or frequency by frequency (spectral), with its own threshold or an automatic one, and from a sidechain. Without delay, with the natural phase of the analog filters, or of linear phase in three lengths. Automatic gain, two characters, and it can find by itself the bands that make a sound like another |
| Compressor | clean, glue, opto, fet and light (a lamp and a cell that remembers how long it has worked), with side chain, look-ahead and parallel mix |
| Multiband | three bands that turn down and lift, with one knob for each of the two and one for the time of all |
| Last Mile | the end of a song in one module: equalizer, glue, balance of three bands, tape, width, density and limiter. **Quiet**, **Song** and **Loud** listen to the whole song and set it |
| Fruit Punch | all that a group of drums needs: hit, tail, the crushed copy below, body, box, snap, dirt and clip |
| Bicycle Pump | louder without a compressor: a curve that fills the middle and leaves the peaks |
| De-esser | compares the esses with the voice, not with a fixed level: it does the same in a whisper and in a shout |
| Gate | gate and expander, with hysteresis and side chain; it sees the hits before they come |
| Limiter | sees what comes and measures the peaks between samples and the loudness of the song in LUFS; the master has one too |
| Transients | the hit and the tail, apart, also in two bands |
| Iron Ship | the preamplifier of a desk of the seventies: two transformers, transistors in class A and an equalizer of coils |
| Voice Booth | the microphone that a voice is sung to, of nine families, and who sings before it: how near, with the lows that come with it, how much to a side, how much the body moves and what the walls give back. It can take away the color of the microphone that a recording had |
| Room Heater | two valves with a supply that sinks, and two knobs of tone |
| Goosebumps | highs where there are none, made from those that there are, and lows that last a little more |
| Saturator | a 12AX7 stage from Koren's equations, a transformer with the memory of its iron, or a desk |
| Tape Machine | the hysteresis of Jiles and Atherton as in [Chowdhury, 2019](https://dafx.de/paper-archive/details/Z5Ow_E5YHVxvndTAyeEuzA), the losses of the head, its bump, wow and flutter |
| Distortion | seven shapes |
| Multiband Drive | lows, mids and highs, each with its own dirt, of eighteen curves |
| Bad Weather | three distortions in any order, side by side, by bands or middle and sides, with a filter each, movement, and a feedback tuned to a note |
| Daylight | touches nothing: the spectrum of what goes through it with slope, average and peaks, middle and sides, other tracks behind and where they hide each other, the phase and the loudness |
| Moving Filter | two filters that an LFO in time and the level of the sound move |
| Modulation | chorus, ensemble, flanger, phaser, vibrato, tremolo |
| Echo | in time, clean or as an old tape |
| Reverb | sixteen lines that feed each other through an orthogonal matrix with [diffusion inside](https://arxiv.org/abs/1912.08888), five spaces, a decay for the lows and another for the highs, freeze, shimmer and ducking |
| Nine Skies | nine spaces that are not rooms, or almost: a horizon without walls, plates of steel, gold and glass, a source that goes away, springs, a wall that is cut, backwards, and a cloud |
| Two Ladders | two voices at another pitch, with delay, filter, and a feedback that makes them climb |
| Merry-go-round | a horn and a drum that turn, each one with its weight |
| Stereo | width, and the lows in the center |
| Sweeper | a phaser of up to 40 stages, a flanger or a filter, moved by an LFO, by the level or by hits |
| Quartet | four ways to make many out of one: chorus, old chips, partial by partial and grains |
| Echo Machine | an echo to play with: diffusion, a filter inside the loop, and rolls |
| Convolution Space | a place from its response: twelve that come with it, or any sample |
| Amps and Cabinets | for guitar and bass. Seven of valves: four built from their circuit, valve by valve, and three measured in real ones, all at eight times the sample rate, with sixteen real loudspeakers; and six simpler ones with calculated cabinets. The valves are changed, with their bias, there is an output transformer, and two microphones of four kinds are dragged before the cone while you see what both hear |
| Harmonizer | up to four voices more with the same words, each one sung by up to three people: by steps of a key and its scale, around a chord written in its track, or the notes as they are written. The players that make chords go before it. Added with a voice chosen, it is already plugged to it, with its own channel |
| Vocoder, Pitch Corrector, Unison | the shape of a voice in another sound, a voice in tune, and up to sixteen copies |

Those that work over a curve or a level have a screen where it is changed by hand, over the sound itself:

- **Equalizer.** Double click makes a band, and near the ends it is already a shelf or a cut. Drag it; the wheel changes its Q, Alt and drag make it dynamic, and a right click has the rest. In grey what comes in, in blue what goes out. **Listen** plays only what that band touches while it is held. **Compare with…** draws another channel over it, and in red where they cover each other. **Match…** finds the bands that give it the balance of another channel or of a recording. With Shift the curve is drawn by hand; with Ctrl the peaks of the sound light up, and each can be taken and pulled down. A box, or Ctrl and click, chooses several bands, which then move together. **View** has the range, what is seen of the sound, the highest that sounded and a piano; **A B** are two versions of the whole equalizer. F8 shows all the equalizers of the song, big.
- **Compressor, gate, limiter and de-esser.** The last seconds, what was taken away from them and the threshold, which is dragged.
- **Multiband and Multiband Drive.** The crossovers and what each band does, over the spectrum; each band can be heard alone.
- **Reverb.** How long each frequency lasts, with three points to change it.
- **Moving Filter.** Its curve as it moves.

Those that distort work at four times the sample rate. What each one delays is compensated in the whole rack, sends included. `cargo test -p prodigee-core --test effects -- --nocapture` measures them: curves, harmonics, aliasing, true peak, decay and what they cost.

### Recorded instruments

**Add > Recorded instruments** has 77 sounds recorded from the real ones: pianos, organs and an accordion; nylon, archtop and electric guitars; an electric bass and a double bass; a rock kit, a large one for metal, one with brushes and one of jazz; hand percussion and that of an orchestra; violins, violas, cellos and basses, held, short, plucked and trembling; brass, woodwinds, harp, timpani, mallets, and some instruments of the world. They play in a Multi Sampler, with up to nine layers of touch and several takes of each note that go around. **Sample > Recorded instruments**, in the head of a module, changes the sound; it also gives kits to the Drum Designer and to the Beat Drum, and single notes to Prism, the Elastic Sampler and the others that play a sample. Other programs have them with the operation `library`.

They are in the folder `library` (125 MB), which has to go beside the program, in `~/.local/share/prodigee`, in `/usr/share/prodigee`, or where `PRODIGEE_LIBRARY` says. Songs only keep their names, so they stay small. The recordings are of free collections, most of them in the public domain; `library/CREDITS.md` says whose they are. Three ask to be named when a song with them is published, the grand, the tine piano and the metal kit, and the export window reminds it. `tools/library/build.py` makes the folder again from the originals: it cuts, tunes, evens and loops them.

### Real Guitar

An electric guitar of mahogany with two humbuckers, recorded string by string and fret by fret, and somebody who plays it. Put **Amps and Cabinets** after it.

- **Soft notes are muted with the palm** and hard ones ring: **Palm under** says where one ends and the other begins. **Tightness** makes the muted ones shorter.
- **Overlap two notes** and the second one comes without the pick: with a hammer, a slide or a bend, as **Ties** says; with **by strength**, soft ones are hammers, stronger ones slides, and the strongest bends.
- No stroke comes twice in a row, fast ones go down and up, and long notes get a vibrato that takes its time.
- **Scratch under** is for funk: under that strength there is no note, only the blow of the pick on strings that the fingers touch. Put them in the sixteenths between the chords. **Pick edge** is how much the pick is heard.
- For riffs, the amplifiers **Tight riff, left** and **right**. The **Input** of an amplifier is how strong the guitar comes in: with a lot, the palm loses its blow.
- **Out of tune** is how far the fingers are from the exact pitch, as anyone's, and **Open strings** how much the ones that nobody touches ring with the others.
- **Feedback** makes a long note end up singing, as in front of a loud amplifier.
- **Lowest note** tunes it down: the low string to that note, and all of them if it is far.
- **Hand** is how much it is played by a person: a small network, that learnt it from six guitarists, says when each note comes, how the strings of a chord are crossed, how strong and how in tune. With 0, all of that is thrown as dice.
- **Playing** is the way: *tight funk*, *heavy and dragging*, *only downstrokes*, *behind the off beat*, *first day*… 29 of them. Put a line of automation on it and the same guitar changes its way in the middle of the song, as *How I Could just Cure a Man* does in each part.
- **Pedal** moves the pitch of all of the strings, up to two octaves: with a line of automation it is a foot on a pedal.
- For a wall, two tracks with the same notes, each with another **Take** and another amplifier, one at each side.
- Notes 12 to 20 scrape the strings with the edge of the pick, and what is over **Harmonics over** squeals.

### Electric Guitar

This one is calculated, not recorded.

Six strings that keep moving from one note to the next, a pick that bends them until they escape, fingers, palm, frets and coils: all calculated. Write the notes, and a hand chooses the strings and the frets. It is what comes out of the jack: put **Amps and Cabinets** after it.

- **Lowest note** tunes it down, to where the riff needs it.
- **Palm under** is the touch below which a note is muted with the palm, so that a single track has both the muted and the open ones.
- A note that starts before the last one ends is tied to it: a hammer or a pull, without the pick.
- **Two guitars** plays it twice, one at each side, never the same. For a larger wall, use two tracks with different guitars and amplifiers.

The loudspeakers are the Brutal IR Pack of [Jester Dyne](https://jester-dyne-productions.com), given to everybody (CC0).

### Singer

It sings words. Draw the melody, one note at a time, and write its text in the line **Words**, over the notes: it is cut in syllables, one for each note. `-` alone holds the one before in another note, `~` joins two words in one (`que~es`), and `co-ra-zón` cuts a word where you want. Notes that touch are sung in one breath; leave a beat between phrases, as anyone needs.

Alba, Vera, Bruno and Hugo sing in Spanish of Spain, and Skye, June, Cole and Reed in English of the United States. Knox, Dax, Ivor and Raven come from metal: they rap and shout. Women are at ease from A3 to E5 and men an octave lower. Any of them sings in the language that the words are written in, and when a man takes the place of a woman, or the other way round, the octave changes with them.

There are two engines. **Studio** is a neural network that sings each phrase whole, as somebody who has read it: it takes some seconds for each one, in the background, and until it is ready a sketch is heard. What it sings stays with the song, and goes with it to other computers. The network is not in the repository: the panel offers to bring it the first time (2.8 GB, of which 1 GB stays, in `~/.local/share/prodigee/voices`), and it works in this computer, without sending anything anywhere. How strong the notes are is how it is sung: soft ones near the microphone, strong ones pushed, as if from a stage. **Force** moves all of it, **Velocity** is how much the notes count, and **Glide**, **From below**, **Human** and the three of the **Vibrato** draw the line of the pitch. **Said** makes the pitch go up to each accent and fall, as who raps, instead of holding the notes. Put lines of automation on these knobs and one person is near in a verse and shouts the last chorus: each phrase is sung as they are when it starts. **Another take** is the same phrase sung in another way, and **Singers** makes doubles that are really sung again.

**Live** is made of measurements of voices, and sounds at once: for playing it with the keys, for robots and for whispers. In it **Breath** goes to a whisper and **Throat** makes the singer larger or smaller, and its pitch and colour are never still, as was measured in [VocalSet](https://zenodo.org/records/1442513) (CC BY 4.0). The vowel comes on the beat and its consonants before, so the rest of the song waits 0.45 s for it, unless **Timing** is live.

The songs *Neon weather*, *Slow lightning*, *How I Could just Cure a Man* and *Cum Dederit* have singers.

**Your own voice**, in the menu Audio, makes a voice from what you read: 40 sentences in Spanish or in English, one by one. With 12 there is a voice, with 30 it is much better; each one is checked as it is read, and in some seconds the Singer has the voice *Mine* or *My English*. What you did not say comes from the voice that is most like yours, with your timbre. The recordings and the voice stay in `~/.local/share/prodigee/voices` of this computer, are not in the songs, and are erased from the same window. Read only with your own voice, or with that of somebody who agrees.

The voices are in `library/voices`: `CREDITS.md` there says whose they are, and asks to name them when a song is published. `tools/voices` makes them.

### Prism

The big synthesizer. Its two oscillators choose between ten engines: wavetables, 48 separate partials, a cloud of grains, a struck or rubbed body, a string, noise, a sample, grains of that sample, a wavetable of your own, and a neural network. Each has a second warp after the first, and there are an arpeggio and effects. Then come warps, two filters in series, in parallel or split, three envelopes, two LFOs per voice and a matrix of eight slots. The group Body (stretch, bright, decay, bow, spot) belongs to the engines that vibrate: for those, put the sustain of the first envelope at 1.

**Preset**, in its head, has sounds to start from. **Sample** loads a WAV, which can also be dropped on the module; its pitch is found by itself, and Root corrects it. Presets do not touch the sample. It is saved inside the song. There are more than two thousand, by groups; those of a channel and of the master leave the fader, the pan and the sends as they are, and those that play notes only change the key of the song if they say one.

The **neural** engine is a small network (85 KB) that learned from recordings how the harmonics and the noise of an instrument change with the pitch, the velocity and the time. Shape and Spot move over a map of 12 instruments, and what is between them does not exist outside. It learned from sounds that end at 8 kHz: over that, it is a guess. `tools/neural/train.py` trains it again. The recordings are from [NSynth](https://magenta.tensorflow.org/datasets/nsynth) (Engel et al., 2017), by Google, under CC BY 4.0.

### The other instruments

The envelopes and the filters are drawn beside their knobs: drag the points or the curve, with Shift for slower.

| | |
|---|---|
| Analog Synth, Twin Filter Synth, Mono Bass | subtractive, from the simplest to one with 32 waves and two filters, and one voice made for basses |
| Dual Layer Synth, Modular Synth | two synthesizers in one, that melt into each other, and one made of slots with its own matrix |
| Graintable Synth, Operator Synth | tables of grains, and six operators that move each other as a matrix says |
| Prima Donna | an analog one whose circuits are chosen: four ways of being tuned, filters calculated as they were soldered, voices that are never equal |
| Steeple | dense unisons: four oscillators of up to nine copies each, two filters and cables |
| Basil | a digital one with cables as fast as the sound: sines that are bent and split, and everything into everything |
| Lightyear | adds up to 256 sines for each note, with two sources that open, hide or attract each other |
| Eight Cushions | eight small synthesizers in one, each with its part of the keyboard and its arpeggio, that answer each other |
| Crossroads | four layers, recorded or calculated, and a point that moves between them; with an arpeggio and a gate |
| Object Synth | things that are hit, plucked, rubbed or blown |
| Rosin | bowed strings by calculation: the hair catches the string and lets it go, alone or up to six players |
| Low Four | an electric bass by its strings, with fingers, pick, thumb and pop, that hits its own frets |
| Loud Neighbours | an acoustic kit in a room, with its close, over and room microphones, and drums taken from several kits |
| Modeled Piano, Electric Piano, Drawbar Organ | calculated, without samples |
| Mallets, world and choir | the same, for what is hit, for instruments of many places and for voices |
| Multi Sampler, Elastic Sampler, Loop Slicer | up to 512 samples over the keyboard, samples whose time and pitch are apart, and loops cut where their hits are |
| Drum Computer, Drum Designer | a drum machine, and sixteen pads with sounds that are calculated or samples |
| 808 Drums | the analog drum machine of 1980: its circuits are calculated, with the frequencies that were measured in them, and its toms change into congas |
| Beat Drum | a digital drum machine as those of 1982: chips of 8 bits that play faster or slower to tune them, and voices that cut each other. What is in the chips is a kit made here by calculation; drop your own WAVs on it (kick.wav, snare.wav, tom.wav…) and each one takes the place of the piece that its name says |

Before an instrument go those that play it: Scales & Chords, Arpeggiator, Lanes, Note Echo, Chance, Note Tool, Step Sequencer, Stacked Steps (several notes in each step), What Comes Next (a row of chords that says which ones go well after each other, for a key and a mood), Down Below (makes the bass line of the chords that are held), Four Minds (four generators at once, each at its own pace), Second Thoughts (what repeats changes a bit more in each turn, and goes back), and for drums Drummer and Step Beat. **Write in the track**, in their panel, leaves in the clips the notes that they play. **Knobs** is a box of eight knobs and four buttons, each of which moves as many of other modules as needed.

### The desk

In a new song the bus compressor of the master is on, softly. It has its low cut, so that the kick does not move the rest, and its mix.

Each channel, from top to bottom: input, compressor with side chain, gate, filters, four bands of EQ, eight sends, width, pan, mute, solo and fader. Under each send, and under its return, is the name of the effect that is plugged in it; with the mouse over it, all of its way. A click there adds an effect or a plugin to that send, already plugged in and wet, or takes it away; the channel begins to send to it at -12 dB if it did not send anything. The name of the strip has a menu with **Start from**, its presets. At the right, the master with its bus compressor and the levels of the returns. An instrument brings its channel; effects can go between both, in the rack, or in the sends and returns at the back of the master.

## How it is made

| Crate | What it has |
|---|---|
| `prodigee-core` | the project, its operations, the engine and the modules. It knows nothing of screens, sound cards or networks |
| `prodigee-tools` | what other programs can do in a song, in eight tools: `edit_rack`, `listen`, `find_key`, `match_tone`, `finish_mix`, `tune_audio`, `plugins` and `get_rack` |
| `prodigee-plugins` | the plugins of others: it finds them, runs them and opens their windows |
| `prodigee-voice` | the network that sings the Singer of the studio |
| `prodigee` | the window and the sound card |

Four ideas hold it up:

- **There is only one way to change a project**: a list of `Op` (`ops.rs`), applied whole or not at all. The panel and other programs use the same ones, so undo, validation and saving work the same for both.
- **Modules describe themselves** (`catalog.rs`): parameters, ports and what they are for. The front, the back and what other programs are told come from there.
- **The audio thread never waits nor allocates.** The panel builds a `Plan` and sends it without locks; the modules that were sounding move into the new one with their voices and echoes.
- **Everything sounds at its time.** Each kind says how many samples it takes with its parameters (`latency`), and the `Plan` delays the others to match.

### Adding a module

1. Write `crates/prodigee-core/src/modules/name.rs`: its `params!`, its `SPEC` and its `Processor`. `drive.rs` is a short example, and `prism/` a long one.
2. Add it to `modules/mod.rs` and to `CATALOG`.

It has its panel, its cables, its place in the files and other programs are told how to use it. The test `no_knob_breaks_the_sound` will try all its knobs.

## Tests

To take up the work again: `docs/resume.md`.

    cargo test --workspace --no-default-features
    PRODIGEE_PLUGINS=folder cargo test -p prodigee-plugins --test real   # with real ones: folder/clap, vst3, vst, lv2, ladspa

`PRODIGEE_CHANCE=20 cargo test --release -p prodigee-core --test chance` does things at random to songs, to files and to the engine for twenty times longer than usual, and says which seed fails.

They play the engine, use the panel as a person would and hold a whole conversation with a pretend API: they need neither sound, nor screen, nor credentials. `PRODIGEE_SHOTS=dir cargo test -p prodigee --test look -- --ignored` leaves pictures of each view in the sizes of real screens. `PRODIGEE_SHOTS=dir` leaves pictures of the panel in `dir`.

The letters are [Inter](https://github.com/rsms/inter) and [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono), with the SIL Open Font License; their licenses are in `crates/prodigee/fonts`.

## 🤖 Use of AI

prodigee has been developed with the help of AI.

## ⚖️ Licence

The program is [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), whichever suits you. The recordings, the voices and what was learnt from them keep the licenses of those who made them, all of them free, and some ask to be named: [instruments](library/CREDITS.md), [guitar](library/guitars/CREDITS.md) and [voices](library/voices/CREDITS.md). The web site is in `www/`.
