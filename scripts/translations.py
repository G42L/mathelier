#!/usr/bin/env python3
"""Checks the translations against the texts in the code.

    scripts/translations.py            what is missing, for every language
    scripts/translations.py --check    fails if anything is wrong
    scripts/translations.py --list     all texts, in the order of the code

A language is a file such as android/app/src/main/assets/i18n/fr.json: the
English text, and what it is in that language. `{0}` stands for something that
is filled in, such as a name.
"""

import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
FOLDER = ROOT / "android/app/src/main/assets/i18n"
CODE = [
    (ROOT / "android/app/src/main/java", "*.kt", r'(?<![\w.])(?:tr|word)\(\s*"((?:[^"\\]|\\.)*)"'),
    (ROOT / "crates/mathelier-core/src", "*.rs", r'(?:tr!|(?<![\w.])word)\(\s*"((?:[^"\\]|\\.)*)"'),
]


def texts():
    found = {}
    for folder, pattern, call in CODE:
        for file in sorted(folder.rglob(pattern)):
            code = file.read_text(encoding="utf-8")
            if file.name == "words.rs":
                continue
            code = code.split("#[cfg(test)]\nmod tests")[0]
            code = re.sub(r"^\s*(//|\*).*$", "", code, flags=re.M)
            for m in re.finditer(call, code):
                found.setdefault(json.loads(f'"{m[1]}"'), file.name)
    return found


def places(text):
    return sorted(set(re.findall(r"\{\d\}", text)))


def problems(language, known):
    def once(pairs):
        names = [name for name, _ in pairs]
        twice = {name for name in names if names.count(name) > 1}
        if twice:
            raise ValueError(f"twice: {twice}")
        return dict(pairs)

    words = json.loads(language.read_text(encoding="utf-8"), object_pairs_hook=once)
    for text, file in known.items():
        if text not in words:
            yield f"missing: {text!r} ({file})"
    for text, there in words.items():
        if text not in known:
            yield f"not used any more: {text!r}"
        elif places(text) != places(there):
            yield f"other places to fill in: {text!r} -> {there!r}"
        elif not there.strip() or there != there.strip():
            yield f"empty, or spaces around it: {text!r}"
        elif " " in text and text != "Std. dev." and (text[-1] in ".:?…") != (there[-1] in ".:?…"):
            yield f"other end: {text!r} -> {there!r}"


def main():
    known = texts()
    if "--list" in sys.argv:
        print("\n".join(json.dumps(t, ensure_ascii=False) for t in known))
        return
    wrong = 0
    kotlin = (CODE[0][0] / "io/github/g42l/mathelier/core/Words.kt").read_text(encoding="utf-8")
    offered = set(re.findall(r'^    \w+\("(\w\w)", "', kotlin, re.M)) - {"en"}
    files = {f.stem for f in FOLDER.glob("*.json")}
    if offered != files:
        print(f"Words.kt offers {sorted(offered)}, but there are files for {sorted(files)}")
        wrong += 1
    for language in sorted(FOLDER.glob("*.json")):
        found = list(problems(language, known))
        wrong += len(found)
        print(f"{language.stem}: {len(known)} texts, {len(found)} problems")
        for p in found[: 1000 if "--check" in sys.argv else 20]:
            print("  " + p)
    if wrong and "--check" in sys.argv:
        sys.exit(1)


main()
