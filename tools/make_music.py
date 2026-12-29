"""Our own music, played by the instruments of `make_sounds.py` from scores of ours (docs/specs/sound.md "Music made by code").

Written by `make_sounds.py`, as every sound (`just make-sounds music-menu music-game` for these alone). A piece is a circle: what rings past its end is heard over its start, so it
goes round without a seam. Scores are text: `degree:beats` for each note, `_` for a rest, degrees counted from 0 up the
piece's scale and on into the next octave (below the root: negative).
"""

import functools
import zlib

import numpy as np

import make_sounds as m

ROOM = 3.2


def band(x, *args):
    """`m.band`, on a length quick to filter."""
    return m.band(np.pad(x, (0, -len(x) % 4096)), *args)[: len(x)]


class Piece:
    """A stereo circle of `bars` bars of 4 beats, its scale starting at `root` Hz."""

    def __init__(self, name, speed, bars, root, scale):
        m.rng = np.random.default_rng(zlib.crc32(name.encode()))
        # Each piece the same whichever were made before it.
        for one in (thumb_piano, bell, skin):
            one.cache_clear()
        self.beat, self.root, self.scale = 60 / speed, root, scale
        self.beats = bars * 4
        # A whole number of blocks: a length without large factors, quick to filter.
        self.size = m.n(self.beats * self.beat) // 4096 * 4096
        self.dry = [np.zeros(self.size) for _ in range(2)]
        self.sent = [np.zeros(self.size) for _ in range(2)]

    def pitch(self, degree, octave=0):
        k, step = divmod(degree, len(self.scale))
        return self.root * 2 ** (octave + k + self.scale[step] / 12)

    def add(self, beat, x, loud, at=0.5, wet=0.4):
        """`x` (or its two sides) from `beat` on, `at` 0 left to 1 right, `wet` of it sent to the room."""
        sides = x if isinstance(x, tuple) else (x * np.cos(at * np.pi / 2) * 2**0.5, x * np.sin(at * np.pi / 2) * 2**0.5)
        start = m.n(beat * self.beat) % self.size
        for k, side in enumerate(sides):
            for i in range(0, len(side), self.size):
                self.lay(k, start, loud * side[i : i + self.size], wet)

    def lay(self, k, start, x, wet):
        first = min(len(x), self.size - start)
        for out, gain in ((self.dry[k], 1), (self.sent[k], wet)):
            out[start : start + first] += gain * x[:first]
            out[: len(x) - first] += gain * x[first:]

    def score(self, start, text):
        """(beat, degree, beats) of each note of `text`, the first at beat `start`."""
        beat = start
        for word in text.split():
            degree, beats = word.split(":")
            if degree != "_":
                yield beat, int(degree), float(beats)
            beat += float(beats)

    def chords(self, bars, chords, voice, loud, octave=0, wet=0.5):
        """Held chords, `bars` bars each, each fading into the next."""
        long, over = bars * 4 * self.beat, 2 * self.beat
        for i, chord in enumerate(chords):
            notes = [self.pitch(d, octave) for d in chord]
            sides = tuple(voice(long + over, notes) * m.swell(long + over, over, over) for _ in range(2))
            self.add(i * bars * 4, sides, loud, wet=wet)

    def done(self):
        """Its two sides, with the room round them."""
        out = []
        for dry, sent in zip(self.dry, self.sent):
            ir = band(m.noise(ROOM) * m.decay(ROOM, ROOM / 5, 0.03), 180, 3200)
            ir /= np.sqrt((ir**2).sum())
            out.append(dry + np.fft.irfft(np.fft.rfft(sent) * np.fft.rfft(ir, self.size), self.size))
        return out


# --- The players


def flute(f, s):
    """A wooden flute: it slides into the note, the breath is heard, the vibrato comes late."""
    s = s + 0.25
    x = m.t(s)
    late = np.clip((x - 0.45) / 0.8, 0, 1)
    bend = 1 - 0.035 * np.exp(-x / 0.045) + 0.0065 * late * np.sin(2 * np.pi * 4.8 * x + m.rng.uniform(0, 6))
    blow = m.wander(s, 2, 0.8, 1) * (1 + 0.12 * late * np.sin(2 * np.pi * 4.8 * x))
    body = sum(g * m.tone(f * k * bend) for k, g in ((1, 1), (2, 0.22), (3, 0.1), (4, 0.03)))
    air = m.norm(band(m.noise(s), f * 0.9, f * 3)) * (0.07 + 0.3 * np.exp(-x / 0.05))
    return (body * blow + air) * m.swell(s, 0.09, 0.3)


@functools.lru_cache
def thumb_piano(f, _=None):
    tongue = [(1, 1, 0.75), (1.003, 0.4, 0.6), (5.42, 0.16, 0.08), (11.2, 0.05, 0.03)]
    return m.modes(2.4, f, tongue) + 0.04 * np.pad(m.hit(0.05, 0.006, 500, 4000), (0, m.n(2.4) - m.n(0.05)))


@functools.lru_cache
def bell(f, _):
    return m.modes(5.0, f, [(r, g, 2.2 * d) for r, g, d in m.BELL], 0.001)


def warm(s, notes):
    """Strings far away: a chord whose brightness comes and goes."""
    x = m.pad(s, notes, 0.002, 6)
    dark = band(x, 60, 420)
    return dark + (x - dark) * m.wander(s, 0.25, 0.05, 0.4)


def hum(s, notes):
    """A few people humming far off, mouths closed."""
    out = 0
    for f in notes:
        for detune in (0.996, 1.005):
            pitch = f * detune * (1 + 0.005 * np.sin(2 * np.pi * m.rng.uniform(4, 5) * m.t(s) + m.rng.uniform(0, 6)))
            buzz = band(2 * (np.cumsum(pitch) / m.RATE % 1) - 1, 70, 420, 1)
            out = out + buzz * m.wander(s, 0.5, 0.5, 1)
    return m.norm(out)


@functools.lru_cache
def skin(low):
    """A frame drum played softly with the hand."""
    s = 0.7
    fall = 1 + 0.25 * np.exp(-m.t(s) / 0.03)
    x = sum(g * m.tone(low * r * fall) * m.decay(s, d * 1.6, 0.003) for r, g, d in m.SKIN)
    return m.norm(x) + 0.12 * np.pad(m.hit(0.08, 0.015, 200, 1800), (0, m.n(s) - m.n(0.08)))


def seeds():
    """One shake of a rattle."""
    return m.norm(band(m.noise(0.16), 2500, 9000)) * m.swell(0.16, 0.05, 0.1)


# --- The pieces


def play(piece, phrases, voice, loud, octave, at, wet):
    for start, text in phrases:
        for beat, degree, beats in piece.score(start, text):
            late = m.rng.uniform(0, 0.03)
            x = voice(piece.pitch(degree, octave), beats * piece.beat)
            piece.add(beat + late, x, loud * m.rng.uniform(0.85, 1), at, wet)


def ripple(piece, bars, chords, order, loud, octave, step=0.5, first=0, wet=0.35):
    """A thumb piano going over the chords' notes in `order`, a note every `step` beats, from bar `first`."""
    for i, chord in enumerate(chords):
        for k in range(int(bars * 4 / step)):
            beat, pick = i * bars * 4 + k * step, order[k % len(order)]
            if beat < first * 4 or pick is None:
                continue
            up, one = divmod(pick, len(chord))
            f = piece.pitch(chord[one], octave + up)
            accent = 1 if k % len(order) == 0 else m.rng.uniform(0.55, 0.8)
            piece.add(beat + m.rng.uniform(0, 0.03), thumb_piano(f), loud * accent, 0.3 + 0.4 * (k % 2), wet)


def island():
    """Behind the menus: a flute tune over a slow hand drum."""
    p = Piece("island", 66, 28, 146.83, (0, 2, 3, 5, 7, 9, 10))
    chords = [(0, 2, 4), (0, 2, 4), (3, 5, 7), (0, 2, 4), (2, 4, 6), (-1, 1, 3), (0, 2, 4)]
    p.chords(4, chords, warm, 0.75)
    p.chords(4, [(c[0],) for c in chords], warm, 0.6, -1)
    ripple(p, 4, chords, (0, 2, 1, 2, 3, 2, 1, 2), 0.13, 1, first=2)
    play(p, [
        (16, "4:3 5:1 4:2 2:2 1:3 2:1 0:4"),
        (48, "7:3 6:1 5:2 4:2 5:3 4:1 2:4"),
        (64, "4:2 5:2 7:4 6:2 5:2 4:4"),
        (80, "3:3 2:1 1:4 2:2 1:2 -1:4"),
        (96, "0:1 1:1 2:2 1:1 0:7"),
    ], flute, 0.2, 1, 0.58, 0.55)
    for bar in range(4, 28):
        for beat, loud in ((0, 1), (1.5, 0.45), (2, 0.7), (3.5, 0.4)):
            p.add(bar * 4 + beat, skin(82 if beat in (0, 2) else 110), 0.34 * loud * m.rng.uniform(0.85, 1), 0.45, 0.25)
        for beat in (1, 3):
            p.add(bar * 4 + beat, seeds(), 0.05, 0.7, 0.3)
    return p.done()


def plains():
    """In a game: a lone flute, far apart phrases over a drone, the thumb piano answering."""
    p = Piece("plains", 54, 26, 110.0, (0, 3, 5, 7, 10))
    p.chords(13, [(0, 3, 5), (0, 3, 5)], warm, 0.8)
    p.chords(6.5, [(0,), (0,), (0,), (0,)], hum, 0.42)
    p.chords(3.25, [(7,), (6,), (8,), (7,), (6,), (7,), (5,), (6,)], warm, 0.25)
    play(p, [
        (8, "3:1.5 4:0.5 5:4 4:1 3:3"),
        (28, "5:1 6:1 7:3 6:1 5:1 4:1 3:4"),
        (52, "2:1.5 3:0.5 2:1 1:1 0:5"),
        (72, "7:2 6:1 5:1 6:3 5:1 3:5"),
        (90, "3:1 4:1 3:1 1:1 0:6"),
    ], flute, 0.19, 1, 0.42, 0.7)
    play(p, [
        (18, "5:1 4:1 3:4"), (41, "7:0.5 6:0.5 5:1 3:4"), (62, "2:1 1:1 0:4"), (84, "6:0.5 5:0.5 3:4"), (101, "3:1 0:4"),
    ], thumb_piano, 0.17, 2, 0.7, 0.7)
    return p.done()


def night():
    """In a game: humming in the dark, bells now and then."""
    p = Piece("night", 50, 24, 82.41, (0, 1, 5, 7, 8))
    chords = [(0, 3, 5), (0, 2, 5), (1, 4, 6), (0, 3, 5), (0, 4, 5), (0, 3, 5)]
    p.chords(4, chords, hum, 0.6, wet=0.7)
    p.chords(12, [(0, 5), (0, 5)], warm, 0.6, 0, 0.4)
    play(p, [
        (6, "8:3 7:3 5:4"), (26, "10:3 9:1 8:6"), (44, "6:3 5:7"), (60, "8:2 9:2 8:6"), (78, "7:3 6:3 5:4"),
    ], bell, 0.12, 1, 0.65, 0.8)
    play(p, [(14, "3:3 4:1 3:6"), (52, "5:2 4:2 3:1 2:1 0:6"), (70, "3:2 2:1 1:1 0:6")], flute, 0.17, 1, 0.35, 0.8)
    for bar in range(0, 24, 2):
        p.add(bar * 4, skin(66), 0.22, 0.5, 0.6)
        p.add(bar * 4 + 0.75, skin(66), 0.12, 0.5, 0.6)
    return p.done()


def water():
    """In a game: the thumb piano like water, the chords turning slowly under it."""
    p = Piece("water", 60, 28, 98.0, (0, 2, 4, 7, 9))
    chords = [(0, 2, 3), (-1, 1, 2), (-2, 0, 3), (0, 2, 3), (1, 3, 4), (-1, 1, 2), (0, 2, 3)]
    p.chords(4, chords, warm, 0.75)
    p.chords(4, [(c[0],) for c in chords], warm, 0.3, 1)
    ripple(p, 4, chords, (0, 2, 4, 3, None, 5, 4, None, 1, 3, None, 4, 2, None, 3, None), 0.16, 2, first=0, wet=0.5)
    play(p, [
        (24, "5:2 4:1 3:1 2:4"), (56, "3:1 4:1 5:3 7:1 5:4"), (76, "4:2 3:2 2:1 1:1 0:6"),
    ], flute, 0.15, 1, 0.6, 0.7)
    return p.done()


MUSIC = {"music-menu": (island,), "music-game": (plains, night, water)}


def made(role):
    """The role's pieces, each its two sides, at the common loudness."""
    out = []
    for piece in MUSIC[role]:
        sides = piece()
        gain = 10 ** ((m.LOUD - max(map(m.loudness, sides))) / 20)
        out.append([m.level(x, gain) for x in sides])
    return out


# Smaller files than the effects': long held notes lose nothing by it.
QUALITY = 1
