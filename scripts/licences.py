#!/usr/bin/env python3
"""Writes android/app/src/main/assets/licences.txt: what the app is made of,
and the licence texts. Run it after changing dependencies; `--check` only
compares."""

import collections
import json
import os
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TARGET = os.path.join(ROOT, "android/app/src/main/assets/licences.txt")
LINE = "=" * 40

INTRO = """This app is free software under the GNU General Public License, version 3 or later. Its source code is at https://github.com/G42L/mathelier. The full text of the GPL is at the end.

It contains:

Giac, the computer algebra system, by Bernard Parisse, Renée De Graeve and contributors. GPL-3.0-or-later. Built from GeoGebra's copy, https://github.com/geogebra/giac.

GMP and MPFR, by the Free Software Foundation and contributors. LGPL-3.0-or-later. https://gmplib.org, https://www.mpfr.org.

RustPython, by the RustPython team, MIT, with parts of Python's standard library, by the Python Software Foundation.

Jetpack Compose, AndroidX, Kotlin and kotlinx.coroutines, by Google, JetBrains and contributors. Apache-2.0.

The Rust libraries listed below."""


def main():
    out = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", "aarch64-linux-android"],
        cwd=ROOT, check=True, capture_output=True,
    ).stdout
    data = json.loads(out)
    packages = {p["id"]: p for p in data["packages"]}
    nodes = {n["id"]: n for n in data["resolve"]["nodes"]}
    # Only what ends up in the app: no build tools, no tests.
    wanted, todo = set(), [i for i, p in packages.items() if p["name"] in ("cas-jni", "core-jni", "python-jni")]
    while todo:
        i = todo.pop()
        if i in wanted:
            continue
        wanted.add(i)
        todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    texts = collections.defaultdict(list)
    without = []
    standard = None
    for p in sorted((packages[i] for i in wanted), key=lambda p: (p["name"], p["version"])):
        folder = os.path.dirname(p["manifest_path"])
        if not p["source"]:
            continue
        title = f'{p["name"]} {p["version"]} ({p["license"]})'
        found = [f for f in sorted(os.listdir(folder)) if f.upper().startswith(("LICEN", "COPYING", "NOTICE", "UNLICENSE"))]
        found = [f for f in found if os.path.isfile(os.path.join(folder, f))]
        # With a choice of licences, MIT is the short one.
        mit = [f for f in found if "MIT" in f.upper()]
        if not found:
            people = ", ".join(a.split(" <")[0] for a in p["authors"]) or "its contributors"
            without.append(f"{title}, by {people}. {p['repository'] or ''}".strip())
        for f in mit or found:
            with open(os.path.join(folder, f), encoding="utf-8", errors="replace") as file:
                text = "\n".join(line.rstrip() for line in file.read().strip().splitlines())
            texts[text].append(title)
            if p["name"] == "serde":
                standard = text
    lib = next(p for p in packages.values() if p["name"] == "rustpython-pylib")
    with open(os.path.join(os.path.dirname(lib["manifest_path"]), "Lib/PSF-LICENSE"), encoding="utf-8") as file:
        texts["\n".join(x.rstrip() for x in file.read().strip().splitlines())].append("Python's standard library")
    parts = [INTRO]
    parts.append("Without a licence text of their own; the MIT and Apache licences are among the following ones:\n\n" + "\n".join(without))
    assert standard
    for text, names in sorted(texts.items(), key=lambda t: t[1][0]):
        parts.append(", ".join(names) + ":\n\n" + text)
    with open(os.path.join(ROOT, "LICENSE"), encoding="utf-8") as file:
        parts.append(file.read().strip())
    result = f"\n\n{LINE}\n\n".join(parts) + "\n"
    if "--check" in sys.argv:
        with open(TARGET, encoding="utf-8", newline="") as file:
            if file.read() != result:
                sys.exit("licences.txt is out of date: run scripts/licences.py")
        return
    with open(TARGET, "w", encoding="utf-8", newline="\n") as file:
        file.write(result)
    print(f"{len(wanted)} packages, {len(texts)} texts, {len(result) // 1000} kB, {len(without)} without a text")


main()
