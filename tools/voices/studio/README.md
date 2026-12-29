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

| `metal.py` | (`x 8`, with `EMVD` the folder of the Extreme Metal Vocals Dataset) adds to `people` those who rap and shout |

What had to be found out:

- What made it a computer was the pitch: left alone, the network moves a held note 14 cents, and real singers from 24 to 68. Now the curve is drawn before and given to it, with holes in the consonants that have no pitch: without the holes, words are lost.
- The long network, with 32 steps, was not better in any measure, and it takes twenty times more.
- Who sings soft has to have a soft example: with one for everything, all of it came out with the same force.
- In English each syllable is a word of its own; if they are given as parts of one, they are mumbled.
- A vowel that is held in another note is said again with the kind 3, and its last consonants only in the last note.
- In Spanish each sound has its exact moment. When they shared the syllable in equal parts, long notes came out as *le-le-le*.
- With only the part that reads, Spanish stopped getting better at 0.278 of loss and long notes were repeated. With the addition inside of the layers it goes on.
- Nobody of the first eight raps or shouts, because their pushed example is scales of a school of singing on five vowels, without a word. A clear and high voice of somebody who comes from metal, that says words, is a better one.
- **It does not scream.** With a pitch drawn for it, the network sings clean also from a screamed example. Without a pitch it tears as the example does, but to a person it is somebody who breathes in. That laid over the clean take, with noise and a throat torn by calculation, was the worst of all: *ghosts*. What is left to try is to teach it with real screams.
- People who shout never hold a note: in 70 shouts of [BERSt](https://huggingface.co/datasets/chocobearz/BERSt) the pitch moves 37 semitones in a second, and in the first rap that was made here 7. `talk` draws that: up to the accent, and down.
- Who shouts is some ten semitones over who talks: the notes of a rap have to be written higher.
- Several of that collection say the words of songs that are known. Look for them before taking anybody: the four who are here had no match.
- Write the sounds of the aligner in one form of Unicode (NFC) before looking for them: the nasal vowels come in two pieces.
