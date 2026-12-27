#!/usr/bin/env python3
"""Make the start, stop and problem sounds. They are plain fading tones, two notes each."""

import math
import struct
import wave
from pathlib import Path

RATE = 44100
LENGTH = 0.26
# Each note: when it starts (seconds), its pitch (hertz) and how loud it is.
SOUNDS = {
    "start": [(0.0, 523.25, 0.15), (0.07, 783.99, 0.17)],
    "stop": [(0.0, 783.99, 0.13), (0.07, 523.25, 0.14)],
    "problem": [(0.0, 220.0, 0.2), (0.11, 196.0, 0.2)],
}


def loudness(notes, at):
    total = 0.0
    for start, pitch, volume in notes:
        since = at - start
        if since >= 0:
            # A 4 ms rise and a fade to silence at the end, so nothing clicks.
            shape = min(since / 0.004, 1) * math.exp(-since * 22) * min((LENGTH - at) / 0.02, 1)
            total += volume * shape * math.sin(math.tau * pitch * since)
    return total


folder = Path(__file__).parent.parent / "src-tauri" / "sounds"
for name, notes in SOUNDS.items():
    samples = [round(32767 * loudness(notes, i / RATE)) for i in range(round(RATE * LENGTH))]
    with wave.open(str(folder / f"{name}.wav"), "wb") as file:
        file.setnchannels(1)
        file.setsampwidth(2)
        file.setframerate(RATE)
        file.writeframes(struct.pack(f"<{len(samples)}h", *samples))
