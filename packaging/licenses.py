#!/usr/bin/env python3
"""Prints the licences of every crate that is linked into sdich, each text once."""

import json
import pathlib
import subprocess
import sys

TARGET = {"win32": "x86_64-pc-windows-msvc", "darwin": "aarch64-apple-darwin"}.get(
    sys.platform, "x86_64-unknown-linux-gnu"
)
NAMES = ("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE", "COPYRIGHT")


def cargo(*args):
    return subprocess.run(["cargo", *args, "--locked"], check=True, capture_output=True, text=True).stdout


tree = cargo("tree", "--workspace", "-e", "normal", "--target", TARGET, "--prefix", "none", "-f", "{p}")
linked = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
packages = json.loads(cargo("metadata", "--format-version", "1", "--filter-platform", TARGET))["packages"]

texts, count = {}, 0
print("sdich contains the crates below. The licence texts follow the list.\n")
for package in sorted(packages, key=lambda p: (p["name"], p["version"])):
    if package["source"] is None or (package["name"], "v" + package["version"]) not in linked:
        continue
    count += 1
    name = f"{package['name']} {package['version']}"
    print(f"{name}: {package['license'] or 'see its licence file'}, {package['repository'] or 'crates.io'}")
    for file in sorted(pathlib.Path(package["manifest_path"]).parent.iterdir()):
        if file.is_file() and file.name.upper().startswith(NAMES):
            texts.setdefault(file.read_text(errors="replace").strip(), []).append(name)
assert count > 100, f"only {count} crates found"
for text, users in texts.items():
    print(f"\n{'=' * 80}\n{', '.join(users)}\n{'=' * 80}\n\n{text}")
