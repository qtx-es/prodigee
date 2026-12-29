# Themes

View, Theme, changes how all of the window looks. It is kept for other days, and the song does not know of it. Two come with the program:

- **Default**: dark metal and amber.
- **Aphelion**: dark glass, thin lines, and light only where something is. The knobs are rings lit up to where they are, the cables are fibres, and each module keeps its color in a small lamp.

## One of your own

View, Your own themes, Make one from this, writes the theme of now with all of its colors in `~/.config/prodigee/themes` (or in `$XDG_CONFIG_HOME/prodigee/themes`). Change the file and choose Read them again: it is seen at once. What is wrong in a file is said below, and the rest of the themes go on.

```json
{
  "name": "Rose",
  "about": "What is told with the mouse over it",
  "like": "Aphelion",
  "form": "light",
  "colors": { "lit": "#FFC9D6", "halo": "#FF5C86", "glow": "#3A1626", "full": "#E07A98" }
}
```

What is not written is as in the theme of `like`, one of those that come with the program, or as in Default. `form` is how things are made: `solid`, with cases and caps, or `light`, with panes and lines.

| Color | What it is for |
| --- | --- |
| `deep`, `pit`, `panel`, `case`, `window` | the back of everything, of the screens, of the panels, of a module, of menus and windows |
| `raised`, `hot`, `edge` | a button, the one under the pointer, the lines between things |
| `ink`, `dim`, `faint`, `bright` | what is read, from the most to the least, and what is under the pointer |
| `lit`, `halo`, `full`, `glow` | what is on, the light around it, the same when it is big, and what is behind what is chosen |
| `cap` | the knobs |
| `red`, `green` | to record and to play |
| `fine`, `warm`, `loud` | the three parts of a meter |
| `grid`, `sound` | the lines of a screen, and what sounds behind them |

In the code all of them are in `crates/prodigee/src/hue.rs`: what draws asks there for a color by what it is for, and never writes one of its own.
