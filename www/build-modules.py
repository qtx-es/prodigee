#!/usr/bin/env python3
"""Makes modules.html: a picture of each of these modules in two themes. deploy.sh runs it.
The header and the footer are those of index.html. The pictures come from the test `gallery`:

    PRODIGEE_SHOTS=dir cargo test --release -p prodigee --no-default-features --test gallery -- --ignored
    magick dir/NAME.png -resize 1440x -quality 80 www/img/modules/NAME.webp
"""
import html, pathlib, re, struct

HERE = pathlib.Path(__file__).resolve().parent
SITE = "https://prodigee.qtx.es/"

GROUPS = [
    ("precision", "Precision", "Over the sound itself.", "Equalizer, dynamics, filter and space that are changed by hand, on a screen that shows what comes in and what goes out.", [
        ("equalizer", "Equalizer", "24 bands, dynamic as a whole or frequency by frequency, without delay or of linear phase."),
        ("compressor", "Compressor", "Clean, glue, opto, fet and light. The threshold is dragged over the last seconds."),
        ("multiband", "Multiband", "Three bands that turn down and lift, over the spectrum."),
        ("heat", "Multiband Drive", "Lows, mids and highs, each with its own dirt, of eighteen curves."),
        ("limiter", "Limiter", "It sees what comes, and measures the peaks between samples and the loudness in LUFS."),
        ("gate", "Gate", "Gate and expander, with hysteresis. It sees the hits before they come."),
        ("deesser", "De-esser", "It compares the esses with the voice: the same in a whisper and in a shout."),
        ("reverb", "Reverb", "Sixteen lines, five spaces, and how long each frequency lasts, drawn by hand."),
        ("filter", "Moving Filter", "Two filters that an LFO in time and the level of the sound move."),
        ("delay", "Echo", "In time, clean or as an old tape."),
        ("twin", "Twin Filter Synth", "Two oscillators, two filters that can be linked, and curves for everything."),
        ("finisher", "Last Mile", "The end of a song in one module, that listens to all of it and sets itself."),
        ("daylight", "Daylight", "It touches nothing: spectrum, phase, loudness, key and chords of what goes through it."),
    ]),
    ("character", "Character", "Dirt, iron and weather.", "Those that leave their mark: valves, tape, springs, a horn that turns, and storms.", [
        ("weather", "Bad Weather", "Three distortions in any order, with a feedback that is tuned to a note."),
        ("skies", "Nine Skies", "Spaces that are not rooms: a horizon without walls, plates of gold, a cloud."),
        ("amp", "Amps and Cabinets", "Valve by valve from their circuits, and two microphones dragged before the cone."),
        ("merry", "Merry-go-round", "A horn and a drum that turn, each one with its weight."),
        ("ladders", "Two Ladders", "Two voices at another pitch, with a feedback that makes them climb."),
        ("echo", "Echo Machine", "An echo to play with: diffusion, a filter inside the loop, and rolls."),
        ("sweeper", "Sweeper", "A phaser of up to 40 stages, a flanger or a filter."),
        ("tape", "Tape Machine", "The hysteresis of the tape, the losses of the head, wow and flutter."),
        ("heater", "Room Heater", "Two valves with a supply that sinks."),
        ("preamp", "Iron Ship", "The preamplifier of a desk of the seventies: transformers, class A and coils."),
        ("drum_bus", "Fruit Punch", "All that a group of drums needs, in one strip."),
        ("mic", "Voice Booth", "The microphone that a voice is sung to, and how near it is."),
        ("vocoder", "Vocoder", "The shape of a voice in another sound."),
        ("harmony", "Harmonizer", "Up to four voices more, that sing the same words in the key of the song."),
    ]),
    ("instruments", "Instruments", "Some that exist, and some that do not.", "Strings, drums and voices that behave as real ones, and synthesizers that had to be invented.", [
        ("neighbours", "Loud Neighbours", "A recorded kit with its three pairs of microphones: hit the drums, move the faders."),
        ("singer", "Singer", "Twelve voices that sing the words of the notes, in English and in Spanish."),
        ("lightyear", "Lightyear", "256 sines, moved together by a lens."),
        ("crossroads", "Crossroads", "Four layers and a point that goes among them."),
        ("real_guitar", "Real Guitar", "Recorded string by string, and somebody who plays it."),
        ("rosin", "Rosin", "A bow that catches the string: where it goes, and how much it weighs."),
        ("low_four", "Low Four", "A bass whose strings hit the frets."),
        ("organ", "Drawbar Organ", "Wheels, keys that click, and a speaker that turns."),
        ("operators", "Operator Synth", "Six operators, and a matrix that says who moves whom."),
        ("basil", "Basil", "Sines that are bent, and cables that make them eat themselves."),
        ("plush", "Eight Cushions", "Eight synths in one, that answer each other."),
        ("donna", "Prima Donna", "Three oscillators with circuits to choose."),
        ("steeple", "Steeple", "Four oscillators of dense unisons."),
        ("prism", "Prism", "A hybrid synth of six engines."),
        ("graintable", "Graintable Synth", "Tables of waves that are read by grains."),
        ("modular", "Modular Synth", "Oscillators, filters and eight cables with a scale."),
        ("drums_808", "808 Drums", "The circuits of the machine, by calculation."),
        ("beat_drum", "Beat Drum", "A digital drum machine, that also plays the recordings dropped on it."),
    ]),
    ("players", "Players", "They write the notes.", "They go before an instrument, and what they play can be written in the track.", [
        ("progress", "What Comes Next", "Chords that say which ones go well after them."),
        ("four_minds", "Four Minds", "Four generators, each one at its pace."),
        ("steps", "Step Sequencer", "Notes, velocities, ties and a curve, in sixteen steps."),
        ("lanes", "Lanes", "Each thing with its own length, so that it takes long to repeat."),
        ("stacked", "Stacked Steps", "Chords in steps, with chance and repeats."),
        ("arp", "Arpeggiator", "Where each step can be changed."),
    ]),
]


def size(file):
    """The width and the height that are written in a WebP with losses."""
    head = file.read_bytes()[:30]
    if head[12:16] != b"VP8 ":
        raise SystemExit(f"{file}: it is not a WebP with losses")
    return tuple(n & 0x3FFF for n in struct.unpack("<HH", head[26:30]))


def figure(name, title, about):
    wide, tall = size(HERE / f"img/modules/{name}_walnut.webp")
    src = f"img/modules/{name}_walnut.webp"
    return f"""      <figure><a href="{src}"><img loading="lazy" src="{src}" width="{wide}" height="{tall}" alt="{html.escape(title)}: its panel in the rack"></a>
        <figcaption><b>{html.escape(title)}</b> {html.escape(about)}</figcaption></figure>"""


def main():
    index = (HERE / "index.html").read_text(encoding="utf-8")
    style = re.search(r'<link rel="stylesheet"[^>]*>', index).group()
    script = re.search(r'<script src="gallery.js[^>]*></script>', index).group()
    icons = "\n".join(re.findall(r'<link rel="(?:icon|apple-touch-icon|preload)"[^>]*>', index))
    header = re.search(r'<header class="nav">.*?</header>', index, re.S).group().replace('href="#', 'href="./#')
    header = header.replace('href="./#modules"', 'href="modules.html" aria-current="page"')
    footer = re.search(r'<footer class="foot">.*?</footer>', index, re.S).group()
    switch = re.search(r'<div class="switch".*?</div>', index, re.S).group()
    count = sum(len(g[4]) for g in GROUPS)
    links = " · ".join(f'<a href="#{key}">{name}</a>' for key, name, *_ in GROUPS)
    sections = "\n".join(f"""<section id="{key}" class="section">
  <div class="wrap">
    <p class="kicker">{name}</p>
    <h2>{title}</h2>
    <p class="sub">{about}</p>
    <div class="modules">
{chr(10).join(figure(*m) for m in modules)}
    </div>
  </div>
</section>""" for key, name, title, about, modules in GROUPS)
    (HERE / "modules.html").write_text(f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Modules · prodigee</title>
<meta name="description" content="{count} of the modules of prodigee, a free music studio: equalizers, dynamics, reverbs, amplifiers, synthesizers, drums, a guitar and singers, in pictures.">
<link rel="canonical" href="{SITE}modules.html">
<meta name="theme-color" content="#0b0e14">
<meta name="color-scheme" content="dark">
<meta property="og:site_name" content="prodigee">
<meta property="og:title" content="prodigee · modules">
<meta property="og:description" content="{count} instruments and effects, in wood and in dark glass.">
<meta property="og:type" content="website">
<meta property="og:url" content="{SITE}modules.html">
<meta property="og:image" content="{SITE}img/og.png?v=2">
<meta name="twitter:card" content="summary_large_image">
{icons}
{style}
{script}
</head>
<body>

{header}

<main id="top">
<section class="cl-hero">
  <div class="glow" aria-hidden="true"></div>
  <div class="wrap">
    <p class="kicker">Modules</p>
    <h1>{count} of them, one by one.</h1>
    <p class="sub">There are more than 90. Each one was playing in a demo song when its picture was taken. {links}</p>
    {switch}
  </div>
</section>

{sections}
</main>

{footer}

</body>
</html>
""", encoding="utf-8")


if __name__ == "__main__":
    main()
