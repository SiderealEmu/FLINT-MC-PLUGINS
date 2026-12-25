#!/usr/bin/env python3
"""Mixes what tools/earshot_bedrock.js was told to play into one clip, about as a player who looks
south hears it: first as the game plays it, then with the walls, at each of the places it stood.

    python3 tools/earshot_listen.py <file of the bot> <out.mp4>

Both games let a sound fade evenly until it is 16 blocks away. Needs numpy and ffmpeg.
"""

import json
import os
import subprocess
import sys

import numpy as np

from earshot_sounds import RATE, decode

HERE = os.path.dirname(os.path.abspath(__file__))
cache = {}


def recording(name):
    if name not in cache:
        with open(f"{HERE}/../earshot/recordings/{name.split('.', 1)[1]}.ogg", "rb") as f:
            cache[name] = decode(f.read())
    return cache[name]


def mix(plays, ear):
    start = min(p["at"] for p in plays)
    out = np.zeros((int(RATE * ((max(p["at"] for p in plays) - start) / 1000 + 4)), 2))
    for p in plays:
        to = np.array([p["x"] - ear["x"], p["y"] - ear["y"], p["z"] - ear["z"]])
        far = np.linalg.norm(to)
        loud = min(p["volume"], 1) * max(0, 1 - far / 16)
        # South is ahead, so east is on the left.
        side = to[0] / far if far > 0.1 else 0
        s, at = recording(p["name"]) * loud, int(RATE * (p["at"] - start) / 1000)
        for ch, part in enumerate([np.sqrt((1 + side * 0.8) / 2), np.sqrt((1 - side * 0.8) / 2)]):
            out[at : at + len(s), ch] += s * part
    return out


def one_turn(plays):
    """A round of the bot can begin in the middle of a turn, and they come every 20 seconds: put in order
    from the anvil on, each once."""
    start = next(p["at"] for p in plays if "anvil" in p["name"])
    turn = {}
    for p in plays:
        after = (p["at"] - start + 500) % 20000 - 500
        turn[p["name"], round(after / 200)] = {**p, "at": after}
    return list(turn.values())


LABELS = ["Behind the wall", "At the opening", "Beside the sound", "In a big stone hall"]
FONT = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"
parts, text, now = [], [], 0.0
for label, r in zip(LABELS, json.load(open(sys.argv[1]))):
    for mode, name, color in (("normal", "Normal", "0xffd45e"), ("real", "Realistic", "0x6ee787")):
        part = mix(one_turn([p for p in r["heard"] if p["mode"] == mode]), r["ear"])
        parts.append(part)
        end = now + len(part) / RATE
        for words, size, y, c in ((label, 44, 240, "white"), (name, 72, 330, color)):
            text.append(f"drawtext=fontfile={FONT}:text='{words}':fontsize={size}:fontcolor={c}:x=(w-tw)/2:y={y}:enable='between(t,{now:.3f},{end - 0.02:.3f})'")
        now = end
sound = np.concatenate(parts)
print("seconds", round(now, 1), "level in dB of each part", [round(float(20 * np.log10(np.sqrt((p**2).mean()))), 1) for p in parts])
sound = (sound / np.abs(sound).max() * 0.95).astype(np.float32)
subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ac", "2", "-ar", str(RATE), "-i", "-", "-f", "lavfi", "-i", f"color=0x1b1f27:s=1280x720:r=5:d={now}",
                "-vf", ",".join(text), "-map", "1:v", "-map", "0:a", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart", "-shortest", sys.argv[2]], input=sound.tobytes(), check=True)
