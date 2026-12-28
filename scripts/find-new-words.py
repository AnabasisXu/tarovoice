#!/usr/bin/env python3
"""Lists what the word lists may lack. Run it before every release, then see “词库更新” in docs/DEVELOPMENT.md.

  find-new-words.py words jichu.dict.yaml   ordinary Chinese words missing from common-words.txt
  find-new-words.py names                   product names from public charts missing from word-pack.txt

The words come from the Rime Wanxiang dictionary, https://github.com/amzxyz/rime_wanxiang (CC-BY-4.0). The charts are
the App Store, Homebrew, OpenRouter and GitHub. Both print candidates only: somebody has to read them, and what is
taken over goes into the first block of shared/new-words.txt, the rest into the second. Names go into word-pack.txt, and
those that were tried and are written right without it, or do harm, into shared/names-left-out.txt.
"""
import json
import pathlib
import re
import sys
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
RESOURCES = ROOT / "Sources/QingYuApp/Resources"
EDGES = set("的了是我你他她它们在和就都也不这那有没很太最更又还把被让给对从向与及或而但若如果吗呢吧啊呀哦嘛么着过得地之其所以为于到会能要想可将已曾再只才便即且则因由")
COUNTS = set("一二三四五六七八九十百千万两几每某各多少半第")
ENDS = set("个次年月日天位种条件张只句些点来去上下里中后前")


def words(path, least=1500):
    """Frequent words that do not begin or end like a phrase and are not two known words side by side."""
    known = set((RESOURCES / "common-words.txt").read_text(encoding="utf-8").split("\n\n")[2].split())
    known |= set((ROOT / "shared/new-words.txt").read_text(encoding="utf-8").split())
    weights = {}
    for line in open(path, encoding="utf-8"):
        parts = line.rstrip("\n").split("\t")
        if len(parts) >= 3 and re.fullmatch("[\u4e00-\u9fff]{2,4}", parts[0]):
            weights[parts[0]] = max(weights.get(parts[0], 0), float(parts[2]))
    for word, weight in sorted(weights.items(), key=lambda x: (len(x[0]), -x[1])):
        if weight < least or word in known or word[0] in EDGES | COUNTS or word[-1] in EDGES or (len(word) > 2 and word[-1] in ENDS):
            continue
        if len(word) == 4 and word[:2] in known and word[2:] in known:
            continue
        if len(word) == 3 and (word[:2] in known or word[1:] in known) and weight < least * 2:
            continue
        yield word


def names():
    def get(url):
        return json.load(urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "word-lists"}), timeout=60))

    known = {re.split("[=!]", line)[0].strip().lower() for line in (RESOURCES / "word-pack.txt").read_text(encoding="utf-8").splitlines()}
    known |= {word.lower() for word in (RESOURCES / "common-words.txt").read_text(encoding="utf-8").split()}
    known |= {name.lower() for name in (ROOT / "shared/names-left-out.txt").read_text(encoding="utf-8").splitlines()}
    charts = {
        "App Store 中国": lambda: [a["name"] for a in get("https://rss.applemarketingtools.com/api/v2/cn/apps/top-free/100/apps.json")["feed"]["results"]],
        "App Store US": lambda: [a["name"] for a in get("https://rss.applemarketingtools.com/api/v2/us/apps/top-free/100/apps.json")["feed"]["results"]],
        "OpenRouter": lambda: [m["name"].split(": ")[-1] for m in sorted(get("https://openrouter.ai/api/v1/models")["data"], key=lambda m: -m["created"])[:150]],
        "Homebrew": lambda: [i["cask"].split("/")[-1].split("@")[0] for i in get("https://formulae.brew.sh/api/analytics/cask-install/90d.json")["items"][:250]],
        "GitHub": lambda: [r["name"] for r in get("https://api.github.com/search/repositories?q=stars:%3E5000&sort=updated&per_page=100")["items"]],
    }
    for chart, load in charts.items():
        try:
            found = [re.split(r"\s*[-–—:：(（·|｜]", name)[0].strip() for name in load()]
        except (OSError, KeyError, ValueError) as error:
            found = [f"({error})"]
        fresh = [n for n in dict.fromkeys(found) if n and n.lower() not in known]
        print(f"# {chart}\n" + "\n".join(fresh) + "\n")


if __name__ == "__main__":
    if sys.argv[1:2] == ["words"] and len(sys.argv) == 3:
        print("\n".join(words(sys.argv[2])))
    elif sys.argv[1:] == ["names"]:
        names()
    else:
        sys.exit(__doc__)
