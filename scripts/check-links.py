#!/usr/bin/env python3
"""Check that every link between the documents, including to a heading, goes somewhere."""

import re
import subprocess
import sys
from pathlib import Path

root = Path(__file__).resolve().parent.parent
listed = subprocess.run(["git", "ls-files", "-co", "--exclude-standard", "*.md"], cwd=root, check=True, capture_output=True, text=True)
documents = [root / name for name in listed.stdout.split()]


def headings(path):
    text = re.sub(r"```.*?```", "", path.read_text(), flags=re.S)
    plain = (re.sub(r"[`*]|\]\([^)]*\)|\[", "", title) for title in re.findall(r"^#+ (.+)$", text, flags=re.M))
    # The way GitHub turns a heading into an address.
    return {re.sub(r"[^\w\- ]", "", title.strip().lower()).replace(" ", "-") for title in plain}


broken = []
for document in documents:
    text = re.sub(r"```.*?```", "", document.read_text(), flags=re.S)
    links = re.findall(r"\]\(([^)\s]+)\)", text) + re.findall(r"(?:href|src)=\"([^\"]+)\"", text)
    for link in links:
        if re.match(r"[a-z]+:", link):
            continue
        name, _, heading = link.partition("#")
        target = (document.parent / name).resolve() if name else document
        if not target.exists() or (heading and heading not in headings(target)):
            broken.append(f"{document.relative_to(root)}: {link}")
print("\n".join(broken) or f"All links in {len(documents)} documents work.")
sys.exit(bool(broken))
