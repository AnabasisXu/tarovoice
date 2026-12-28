#!/usr/bin/env python3
"""Builds common-words.txt, the list of ordinary words that sound-alike correction must leave alone.

Sources (download them yourself, see NOTICE for the licences):
  SCOWL 2020.12.07   http://wordlist.aspell.net            English words up to size 50
  jieba small dict   https://github.com/fxsjy/jieba        Chinese words of 2 to 4 characters
  shared/known-names.txt                                   product and tech names, kept by hand
  shared/new-words.txt                                     Chinese words the old jieba list lacks, and in a second
                                                           block those looked at and left out, see find-new-words.py
  Sources/QingYuApp/Resources/word-pack.txt                the word pack; its Latin names are names here too

The file has three blocks separated by a blank line: English, names, Chinese.
Every word is written the way it usually is (rust, London, GitHub). A name in known-names.txt decides for itself.
Every block is sorted by the UTF-8 bytes of its lowercase words, so the app can search it without loading it into a set.
"""
import argparse
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parent.parent
PACK = ROOT / "Sources/QingYuApp/Resources/word-pack.txt"
OUTPUT = ROOT / "Sources/QingYuApp/Resources/common-words.txt"


def scowl(folder, kinds):
    words = {}
    for path in pathlib.Path(folder, "final").iterdir():
        match = re.fullmatch(r"(english|american|british|british_z)-([a-z-]+)\.(\d+)", path.name)
        if match and match[2] in kinds and int(match[3]) <= 50:
            for word in path.read_text(encoding="latin-1").split():
                if re.fullmatch("[a-z]{2,24}", word.lower()):
                    # Of two spellings, the one with fewer capitals.
                    words[word.lower()] = min(word, words.get(word.lower(), word), key=lambda w: (sum(map(str.isupper, w)), w))
    return words


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--scowl", required=True, help="unpacked SCOWL folder")
    parser.add_argument("--jieba", required=True, help="dict.txt.small")
    args = parser.parse_args()
    english = scowl(args.scowl, {"words"})
    names = scowl(args.scowl, {"upper", "proper-names"})
    known = {w.lower(): w for w in (ROOT / "shared/known-names.txt").read_text(encoding="utf-8").split()}
    names |= known
    pack = [re.split("[=!]", line)[0].strip() for line in PACK.read_text(encoding="utf-8").splitlines() if line and line[0] != "#"]
    for name in pack:
        for word in re.findall(r"[A-Za-z]{2,24}", name) if re.fullmatch(r"[A-Za-z ]+", name) else []:
            if word.lower() not in names.keys() | english.keys():
                names[word.lower()] = word
    english |= {w: known[w] for w in english.keys() & known.keys()}
    chinese = set()
    for line in pathlib.Path(args.jieba).read_text(encoding="utf-8").splitlines():
        word, count, *_ = line.split()
        if int(count) >= 30 and re.fullmatch("[\u4e00-\u9fff]{2,4}", word):
            chinese.add(word)
    # A name of the pack is a name. As an ordinary word it would no longer be suggested to the polish model.
    chinese |= set((ROOT / "shared/new-words.txt").read_text(encoding="utf-8").split("\n\n")[0].split()) - set(pack)
    blocks = [list(english.values()), [names[w] for w in names.keys() - english.keys()], chinese]
    OUTPUT.write_text("\n\n".join("\n".join(sorted(b, key=lambda w: w.lower().encode())) for b in blocks) + "\n", encoding="utf-8")
    print(OUTPUT.relative_to(ROOT), [len(b) for b in blocks], OUTPUT.stat().st_size)


if __name__ == "__main__":
    main()
