# How the voices of the studio were made

The network that sings is [SoulX-Singer](https://github.com/Soul-AILab/SoulX-Singer) (Apache 2.0). The program brings it by itself and makes it small; nothing here is needed to use it. This is how what goes with it was made, in this order. `VOICE_WORK` is a folder with the published networks in `models/` (`model.pt`, `model-mf.pt`), and `VOCALSET` the one of that collection, and `VOICE_READ` the one of `../build.py`, with the sentences and what the aligner said of them.

| File | What it does |
|---|---|
| `dump.py` | the list of the parts of the network, for `crates/prodigee-voice/src/parts.txt` |
| `prompt.py` | some seconds of a singer of VocalSet with their words and notes, from `align/s/NAME/row.wav` and the aligner. Eight of them are the voices |
| `data_es.py` | sentences in Spanish cut in syllables, each with its sounds, their moments and its pitch |
| `train_es.py` | teaches Spanish: 28 sounds, the part that reads, and a narrow addition to six matrices of each layer (`FROM`, `NAME`, `STEPS`, `T` threads). One syllable in eight is of the English that it sang well, so that it does not forget |
| `sing_es.py` | sings two phrases with what was learnt, to hear them |
| `curve.py` | the pitch as somebody would sing it. The one of the program is `crates/prodigee-voice/src/curve.rs` |
| `styles.py` | the same people singing soft, pushed and with vibrato, from their scales and arpeggios |
| `full.py`, `alive.py` | the long network against the short one, and how much the pitch of a held note moves: ours against real ones |
| `people.py` | (`people 16`, or `spanish NAME`) writes `library/voices/people` and `library/voices/spanish` |

What had to be found out:

- What made it a computer was the pitch: left alone, the network moves a held note 14 cents, and real singers from 24 to 68. Now the curve is drawn before and given to it, with holes in the consonants that have no pitch: without the holes, words are lost.
- The long network, with 32 steps, was not better in any measure, and it takes twenty times more.
- Who sings soft has to have a soft example: with one for everything, all of it came out with the same force.
- In English each syllable is a word of its own; if they are given as parts of one, they are mumbled.
- A vowel that is held in another note is said again with the kind 3, and its last consonants only in the last note.
- In Spanish each sound has its exact moment. When they shared the syllable in equal parts, long notes came out as *le-le-le*.
- With only the part that reads, Spanish stopped getting better at 0.278 of loss and long notes were repeated. With the addition inside of the layers it goes on.
- Write the sounds of the aligner in one form of Unicode (NFC) before looking for them: the nasal vowels come in two pieces.
