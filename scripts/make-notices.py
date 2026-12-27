#!/usr/bin/env python3
"""Collect the license of everything inside the app into src-tauri/THIRD-PARTY-LICENSES.txt.

Run it after changing a dependency:  python3 scripts/make-notices.py
"""

import json
import subprocess
from collections import defaultdict
from pathlib import Path

root = Path(__file__).resolve().parent.parent
command = ["cargo", "metadata", "--format-version", "1", "--locked"]
command += ["--filter-platform", "aarch64-apple-darwin"]
packages = json.loads(subprocess.run(command, cwd=root, check=True, stdout=subprocess.PIPE).stdout)["packages"]

used_by = defaultdict(list)  # license text -> what uses it
missing = []


def add(name, files):
    texts = {file.read_text(errors="replace").strip() for file in files if file.is_file()}
    for text in texts:
        used_by[text].append(name)
    return bool(texts)


for package in packages:
    if package["source"] is None:
        continue  # our own code
    folder = Path(package["manifest_path"]).parent
    names = ("license", "licence", "copying", "notice", "unlicense", "copyright")
    files = [file for file in folder.iterdir() if file.name.lower().startswith(names)]
    label = f"{package['name']} {package['version']} ({package['license']})"
    if not add(label, files):
        missing.append(f"{label} {package['repository'] or ''}".strip())
    if package["name"] == "llama-cpp-sys-2":
        engine = folder / "llama.cpp"
        add("llama.cpp", [engine / "LICENSE"])
        for file in sorted((engine / "vendor").rglob("LICENSE*")):
            add(f"llama.cpp: {file.parent.relative_to(engine / 'vendor')}", [file])
for file in sorted((root / "licenses").glob("*.txt")):
    add(file.stem, [file])

line = "=" * 80
parts = ["BooWrite contains the work of many people. These are their licenses."]
parts.append(
    "The parts under the MPL-2.0 are used unchanged. Their source code is on https://crates.io\n"
    "under the names and versions given here."
)
if missing:
    parts.append("These name their license but do not include its text:\n\n" + "\n".join(sorted(missing)))
for text, names in sorted(used_by.items(), key=lambda item: (min(item[1]).lower(), item[0])):
    parts.append(f"{line}\n" + "\n".join(sorted(set(names), key=str.lower)) + f"\n{line}\n\n{text}")
out = root / "src-tauri" / "THIRD-PARTY-LICENSES.txt"
out.write_text("\n\n".join(parts) + "\n")
print(f"{len(packages)} packages, {len(used_by)} licenses, {len(missing)} without a text")
