#!/usr/bin/env python3
"""Fourtris built-in music (2026-12-23): three ORIGINAL chiptune tracks in a falling-blocks / East-European folk-minor
style, written for Fourtris (no melody from any existing game: the famous one is deliberately not used). Ours, so the
repo can ship them (CC0, like the rest of the game's art).

A tiny tracker: square-wave lead (vibrato), quieter square off-beat chords, triangle bass, noise drums, 44.1 kHz.
Renders WAV with numpy, then MP3 with lame. Usage:
    ~/venv/bin/python tools/chiptune.py assets/music
"""
import os, subprocess, sys
import numpy as np

SR = 44100
NOTE = {"C": 0, "C#": 1, "Db": 1, "D": 2, "D#": 3, "Eb": 3, "E": 4, "F": 5, "F#": 6, "Gb": 6, "G": 7, "G#": 8,
        "Ab": 8, "A": 9, "A#": 10, "Bb": 10, "B": 11}
CHORD = {"m": [0, 3, 7], "": [0, 4, 7], "7": [0, 4, 7, 10]}


def midi(n):
    name, octv = n[:-1], int(n[-1])
    return 12 * (octv + 1) + NOTE[name]


def freq(m):
    return 440.0 * 2 ** ((m - 69) / 12)


def parse(line, unit):
    """'E5 B4:2 R' -> [(midi or None, eighths)]"""
    out = []
    for tok in line.replace("|", " | ").split():
        if tok == "|":
            continue
        n, _, d = tok.partition(":")
        out.append((None if n == "R" else midi(n), int(d or 1)))
    return out


def chord(name):
    """'Am' -> (root midi in octave 2, intervals)"""
    root = name[:2] if len(name) > 1 and name[1] in "#b" else name[:1]
    q = name[len(root):]
    return midi(root + "2"), CHORD[q]


def square(f, n, duty):
    t = np.arange(n) / SR
    ph = (t * f) % 1.0
    return np.where(ph < duty, 1.0, -1.0)


def triangle(f, n):
    t = np.arange(n) / SR
    ph = (t * f) % 1.0
    tri = 4 * np.abs(ph - 0.5) - 1
    return np.round(tri * 7) / 7  # 4-bit-ish steps, like the old sound chips


def env(n, a=0.004, d=0.08, s=0.6, r=0.03):
    e = np.full(n, s)
    na, nd, nr = int(a * SR), int(d * SR), int(r * SR)
    na = min(na, n)
    e[:na] = np.linspace(0, 1, na, endpoint=False)
    k = min(nd, n - na)
    e[na:na + k] = np.linspace(1, s, k, endpoint=False)
    if nr and n > nr:
        e[-nr:] *= np.linspace(1, 0, nr)
    return e


def noise(n, period=1):
    lfsr, out, v = 1, np.empty(n), 1.0
    for i in range(n):
        if i % period == 0:
            bit = (lfsr ^ (lfsr >> 1)) & 1
            lfsr = (lfsr >> 1) | (bit << 14)
            v = 1.0 if lfsr & 1 else -1.0
        out[i] = v
    return out


NOISE = noise(SR // 2)


def render(song):
    bpm, beats_per_bar = song["bpm"], song["bar"]  # bar in eighths
    eighth = 60.0 / bpm / 2
    bars = []
    for part in song["form"]:
        sec = song["sections"][part]
        bars.append((sec["lead"], sec["chords"]))
    total_eighths = sum(sum(d for _, d in parse(l, 1)) for l, _ in bars) + 2 * beats_per_bar
    n_total = int(total_eighths * eighth * SR) + SR
    lead = np.zeros(n_total)
    harm = np.zeros(n_total)
    bass = np.zeros(n_total)
    drum = np.zeros(n_total)
    pos = 0
    at = lambda e: int(e * eighth * SR)

    def put(buf, start_e, wave):
        s = at(start_e)
        buf[s:s + len(wave)] += wave[: max(0, len(buf) - s)]

    def bass_bar(start, ch_name, kind):
        root, iv = chord(ch_name)
        if kind == "waltz":
            seq = [(root, 2)]
        else:
            seq = [(root, 1), (root + 12, 1), (root + 7, 1), (root + 12, 1)]
        e = start
        for m, d in seq:
            n = at(d) - 200
            put(bass, e, triangle(freq(m), n) * env(n, d=0.05, s=0.8, r=0.02) * 0.55)
            e += d
        # off-beat chord stabs
        stabs = [2, 4] if kind == "waltz" else [1, 3]
        for o in stabs:
            n = at(1) - 400
            w = sum(square(freq(root + 24 + i), n, 0.25) for i in iv) / len(iv)
            put(harm, start + o, w * env(n, d=0.04, s=0.3, r=0.02) * 0.16)

    def drum_bar(start, kind):
        hits = [(0, "k"), (2, "s")] if kind != "waltz" else [(0, "k"), (2, "h"), (4, "h")]
        if kind != "waltz":
            hits += [(1, "h"), (3, "h")]
        for o, t in hits:
            if t == "k":
                n = int(0.09 * SR)
                tt = np.arange(n) / SR
                w = np.sin(2 * np.pi * (120 * np.exp(-tt * 30) + 45) * tt) * np.exp(-tt * 28)
                put(drum, start + o, w * 0.5)
            elif t == "s":
                n = int(0.12 * SR)
                put(drum, start + o, NOISE[:n] * np.exp(-np.arange(n) / SR * 25) * 0.18)
            else:
                n = int(0.03 * SR)
                put(drum, start + o, noise(n, 1) * np.exp(-np.arange(n) / SR * 120) * 0.07)

    kind = song.get("kind", "polka")
    # two-bar intro: bass + drums on the first chord
    first = song["sections"][song["form"][0]]["chords"].split()[0]
    for b in range(2):
        bass_bar(pos, first, kind)
        drum_bar(pos, kind)
        pos += beats_per_bar
    for line, chords in bars:
        notes = parse(line, 1)
        cl = chords.split()
        e = pos
        for m, d in notes:
            if m is not None:
                n = at(d) - 150
                f = freq(m)
                t = np.arange(n) / SR
                vib = 1 + 0.004 * np.sin(2 * np.pi * 5.5 * t) * np.clip((t - 0.15) * 6, 0, 1)
                ph = np.cumsum(f * vib / SR) % 1.0
                w = np.where(ph < 0.5, 1.0, -1.0)
                put(lead, e, w * env(n, d=0.1, s=0.7, r=0.03) * 0.22)
            e += d
        for i, c in enumerate(cl):
            bass_bar(pos + i * beats_per_bar, c, kind)
            drum_bar(pos + i * beats_per_bar, kind)
        pos = e
    mix = lead + harm + bass + drum
    end = at(pos) + SR // 2
    mix = mix[:end]
    # soft low-pass (old speakers) and normalise
    k = np.ones(3) / 3
    mix = np.convolve(mix, k, mode="same")
    mix = mix / max(1e-9, np.abs(mix).max()) * 0.85
    fade = int(0.4 * SR)
    mix[-fade:] *= np.linspace(1, 0, fade)
    return (mix * 32767).astype(np.int16)


SONGS = {
    "Steppe Run": {
        "bpm": 150, "bar": 4, "kind": "polka",
        "sections": {
            "A": {
                "lead": "E5 E5 A5 G5 | F5:2 E5:2 | D5 D5 F5 E5 | D5:2 C5:2 | B4 C5 D5 E5 | C5:2 A4:2 | B4 G#4 A4 B4 | A4:4 |"
                        "E5 E5 A5 G5 | F5:2 E5:2 | D5 D5 F5 A5 | G5:2 F5:2 | E5 F5 E5 D5 | C5:2 B4:2 | C5 B4 A4 G#4 | A4:4",
                "chords": "Am Am Dm Am E Am E Am Am Am Dm Dm Am E E Am",
            },
            "B": {
                "lead": "C6:2 B5 A5 | G5:2 E5:2 | F5 G5 A5 F5 | E5:4 | D5:2 E5 F5 | G5 F5 E5 D5 | C5 D5 E5 C5 | B4:4 |"
                        "C6:2 B5 A5 | G5:2 E5:2 | F5 E5 D5 F5 | E5 C5 A4 C5 | B4 C5 D5 B4 | G#4:2 B4:2 | A4 B4 C5 E5 | A4:4",
                "chords": "C Em F C G C Am E C Em F Am E E Am Am",
            },
        },
        "form": ["A", "B", "A", "B", "A"],
    },
    "Birch Waltz": {
        "bpm": 132, "bar": 6, "kind": "waltz",
        "sections": {
            "A": {
                "lead": "D5:2 F5:2 A5:2 | G5:3 F5:1 E5:2 | F5:2 D5:2 A4:2 | Bb4:4 A4:2 | G4:2 Bb4:2 D5:2 | C5:3 Bb4:1 A4:2 | Bb4:2 G4:2 E4:2 | A4:6 |"
                        "D5:2 F5:2 A5:2 | Bb5:3 A5:1 G5:2 | A5:2 F5:2 D5:2 | G5:4 F5:2 | E5:2 G5:2 Bb5:2 | A5:3 G5:1 E5:2 | F5:2 E5:2 C#5:2 | D5:6",
                "chords": "Dm C Dm Bb Gm C Gm A Dm Gm Dm Gm C A A Dm",
            },
            "B": {
                "lead": "F5:2 A5:2 C6:2 | C6:3 Bb5:1 A5:2 | G5:2 Bb5:2 D6:2 | D6:4 C6:2 | Bb5:2 A5:2 G5:2 | A5:2 G5:2 F5:2 | E5:2 F5:2 G5:2 | A5:6 |"
                        "F5:2 A5:2 C6:2 | C6:3 Bb5:1 A5:2 | G5:2 Bb5:2 D6:2 | C#6:4 Bb5:2 | A5:2 G5:2 F5:2 | E5:2 D5:2 C#5:2 | D5:2 E5:2 C#5:2 | D5:6",
                "chords": "F F Gm Gm Bb F C F F F Gm A Dm Gm A Dm",
            },
        },
        "form": ["A", "B", "A", "B", "A"],
    },
    "Four Wells": {
        "bpm": 168, "bar": 4, "kind": "polka",
        "sections": {
            "A": {
                "lead": "E5 B4 E5 F#5 | G5:2 F#5 E5 | D5 A4 D5 E5 | F#5:2 E5 D5 | C5 G4 C5 D5 | E5 D5 C5 B4 | A4 B4 C5 D#5 | E5:2 B4:2 |"
                        "E5 B4 E5 F#5 | G5:2 A5 B5 | C6 B5 A5 G5 | F#5:2 D5:2 | C5 D5 E5 G5 | F#5 E5 D#5 F#5 | E5 B4 G4 B4 | E5:4",
                "chords": "Em Em D D C C B Em Em Em Am D C B Em Em",
            },
            "B": {
                "lead": "G5:2 G5 A5 | B5:2 G5:2 | A5:2 A5 B5 | C6:2 A5:2 | B5 A5 G5 F#5 | E5 F#5 G5 E5 | F#5:2 D#5:2 | B4:4 |"
                        "G5:2 G5 A5 | B5:2 E6:2 | D6 C6 B5 A5 | G5:2 E5:2 | C6 B5 A5 G5 | F#5 G5 A5 F#5 | E5:2 D#5:2 | E5:4",
                "chords": "G G Am Am G Em B B G Em D G Am B B Em",
            },
        },
        "form": ["A", "B", "A", "B", "A", "A"],
    },
}


def check(song, name):
    """Every section line fills its bars exactly (catches typos)."""
    for k, sec in song["sections"].items():
        bars = [b for b in sec["lead"].split("|") if b.strip()]
        for i, b in enumerate(bars):
            n = sum(d for _, d in parse(b, 1))
            assert n == song["bar"], f"{name} {k} bar {i + 1}: {n} eighths"
        assert len(bars) == len(sec["chords"].split()), f"{name} {k}: {len(bars)} bars, {len(sec['chords'].split())} chords"


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else "assets/music"
    os.makedirs(out, exist_ok=True)
    for name, song in SONGS.items():
        check(song, name)
        pcm = render(song)
        wav = os.path.join(out, name + ".wav")
        import wave
        with wave.open(wav, "wb") as w:
            w.setnchannels(1)
            w.setsampwidth(2)
            w.setframerate(SR)
            w.writeframes(pcm.tobytes())
        mp3 = os.path.join(out, "Fourtris - " + name + ".mp3")
        subprocess.run(["lame", "--quiet", "-V", "5", "--tt", name, "--ta", "Fourtris", wav, mp3], check=True)
        os.remove(wav)
        print(f"{mp3}: {len(pcm) / SR:.0f} s")


if __name__ == "__main__":
    main()
