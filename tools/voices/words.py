"""The words of English for the Singer: words.py english_us_arpa.dict out
From the dictionary of the Montreal Forced Aligner, that comes from CMUdict."""
import re, sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from build import EN, TWO, VOWELS
best = {}
for line in open(sys.argv[1], encoding="utf8"):
    word, *rest = line.rstrip("\n").split("\t")
    phones = rest[-1].split()
    chance = float(rest[0]) if len(rest) > 1 else 1.0
    if re.fullmatch(r"[a-z][a-z']*", word) and len(word) < 22 and all(p.rstrip("012") in EN or p.rstrip("012") in TWO or p.rstrip("012") == "AH" for p in phones) and chance > best.get(word, (0,))[0]:
        best[word] = (chance, phones)
with open(sys.argv[2], "w") as f:
    for word, (_, phones) in sorted(best.items()):
        out, v = "", VOWELS["en"] + ";:"
        for i, p in enumerate(phones):
            q, after = p.rstrip("012"), phones[i + 1] if i + 1 < len(phones) else ""
            if q in TWO: out += TWO[q]
            elif q == "AH": out += "^" if p[-1] in "12" else "x"
            elif q == "AO": out += "O" if after == "R" else "a"
            # water, ladder: only a touch
            elif q in "TD" and out and out[-1] in v + "r" and after[-1:] == "0": out += "*"
            else: out += EN[q]
        f.write(f"{word}\t{out}\n")
print(len(best))
