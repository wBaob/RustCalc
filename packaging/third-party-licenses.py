#!/usr/bin/env python3
"""Writes licenses/THIRD-PARTY.txt: the licences of the libraries built into
the Windows executables. The app shows it, the CLI prints it with --licenses
and the release ZIP carries it.

Usage: packaging/third-party-licenses.py [--check]
With --check, nothing is written and a file out of date is an error.
"""

import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUTPUT = ROOT / "licenses" / "THIRD-PARTY.txt"
TARGET = "x86_64-pc-windows-msvc"
# A line of its own between sections; the app splits the file on it.
RULE = "=" * 72
LICENSE_FILE = re.compile(r"^(licen[cs]e|copying|copyright|notice|unlicense)", re.I)
MIT = """MIT License

Copyright (c) {holders}

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE."""


def linked_packages():
    """The packages whose code ends up in the executables."""
    cargo = ["cargo", "--color=never"]
    metadata = json.loads(
        subprocess.check_output(
            cargo + ["metadata", "--format-version=1", "--locked", "--features=gui",
                     f"--filter-platform={TARGET}"],
            cwd=ROOT,
        )
    )
    packages = {(p["name"], p["version"]): p for p in metadata["packages"]}
    # Build scripts, tests and macros run while building only.
    tree = subprocess.check_output(
        cargo + ["tree", "--locked", "--features=gui", f"--target={TARGET}",
                 "--edges=normal,no-proc-macro", "--prefix=none", "--format={p}"],
        cwd=ROOT,
        text=True,
    )
    linked = set()
    for line in tree.splitlines():
        words = line.split()
        if words and words[0] != "rustcalc":
            linked.add((words[0], words[1].removeprefix("v")))
    return [packages[key] for key in sorted(linked)]


def mit_text(package):
    """The MIT license, for a library that ships no copy."""
    authors = ", ".join(a.split(" <")[0] for a in package["authors"]) or "its authors"
    return MIT.format(holders=f"the {package['name']} authors ({authors})")


def license_texts(package):
    """The texts to reproduce. Where MIT is one of the choices, that is the one
    taken, along with any notices."""
    folder = pathlib.Path(package["manifest_path"]).parent
    files = {path for path in folder.iterdir() if path.is_file() and LICENSE_FILE.match(path.name)}
    if package.get("license_file"):
        files.add(folder / package["license_file"])
    expression = package["license"] or ""
    # "A OR B" and the older "A/B" offer a choice.
    choices = re.split(r"\s+OR\s+|/", expression)
    if "MIT" in choices:
        notices = {f for f in files if f.name.lower().startswith(("notice", "copyright"))}
        mit = {f for f in files if "mit" in f.name.lower()}
        if not mit:
            mit = {f for f in files - notices if "Permission is hereby granted" in read(f)}
        if not mit:
            return [read(f) for f in sorted(notices)] + [mit_text(package)]
        files = mit | notices
    return [read(f) for f in sorted(files, key=lambda p: p.name.lower())]


def read(path):
    text = path.read_text(encoding="utf-8", errors="replace").lstrip("\ufeff")
    return "\n".join(line.rstrip() for line in text.splitlines()).strip("\n")


def document():
    packages = linked_packages()
    listed = []
    sections = {}
    lacking = []
    for package in packages:
        name = package["name"]
        listed.append(f"{name}: {package['license'] or 'see its license file'}")
        texts = license_texts(package)
        if not texts:
            lacking.append(package)
        for text in texts:
            # Copies that differ only in line breaks are one text.
            key = " ".join(text.split())
            sections.setdefault(key, (text, set()))[1].add(name)

    # Without a copy of its own, a library shares the text of another that has
    # the same license.
    openings = {"Apache-2.0": "Apache License", "BSL-1.0": "Boost Software License"}
    for package in lacking:
        opening = next((o for l, o in openings.items() if l in package["license"]), None)
        match = [s for s in sections.values() if opening and s[0].lstrip().startswith(opening)]
        if not match:
            sys.exit(f"no license text for {package['name']} ({package['license']})")
        max(match, key=lambda s: len(s[1]))[1].add(package["name"])

    head = [
        "Third-party libraries built into RustCalc",
        "",
        "Each library is listed with the licenses its authors offer it under. The",
        "license texts follow; where MIT is one of the choices, it is the one",
        "reproduced. The Rust standard library, MIT OR Apache-2.0, is built in as",
        "well: https://github.com/rust-lang/rust",
        "",
    ] + sorted(set(listed))
    parts = ["\n".join(head)]
    for text, names in sorted(sections.values(), key=lambda s: (sorted(s[1]), s[0])):
        parts.append(", ".join(sorted(names)) + "\n\n" + text)
    return f"\n{RULE}\n".join(parts) + "\n"


def main():
    text = document()
    if "--check" in sys.argv[1:]:
        current = OUTPUT.read_text(encoding="utf-8") if OUTPUT.exists() else ""
        if current.replace("\r\n", "\n") != text:
            sys.exit("licenses/THIRD-PARTY.txt is out of date: run packaging/third-party-licenses.py")
        return
    OUTPUT.write_text(text, encoding="utf-8", newline="\n")
    print(f"wrote {OUTPUT} ({len(text.encode())} bytes)")


main()
