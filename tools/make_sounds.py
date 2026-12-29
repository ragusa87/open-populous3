"""Our own sound effects, made from nothing but tones and noise (docs/specs/sound.md "Our own sounds").

`just make-sounds [role...]` writes `assets/sounds/<role>-<n>.ogg`; needs numpy and ffmpeg. `--preview out.wav` puts all of
those made one after the other in one file instead, to listen to them, and prints when each starts. A sound's random numbers
come from its own name: changing one leaves the others as they are. No human voices close by: those want a recording.
"""

import argparse
import subprocess
import wave
import zlib
from pathlib import Path

import numpy as np

RATE = 44100
OUT = Path(__file__).parent.parent / "assets" / "sounds"
# The loudest fifth of a second of every file, in dB under full scale once weighted for the ear, and its highest peak.
LOUD, PEAK = -17.0, 0.89
# How much of a loop's two ends is shared with the other variants, in seconds.
JOIN = 0.4

rng = np.random.default_rng(0)
SOUNDS = {}


def sound(variants=1, loop=False, stereo=False):
    """Registers a function as the role of its name, `_` for `-`; it is given the variant's number, from 0."""

    def add(make):
        SOUNDS[make.__name__.replace("_", "-").strip("-")] = (make, variants, loop, stereo)
        return make

    return add


# --- What sounds are made of. Lengths and times in seconds, pitches in Hz.


def n(s):
    return int(s * RATE)


def t(s):
    return np.arange(n(s)) / RATE


def noise(s):
    return rng.standard_normal(n(s))


def decay(s, tau, attack=0.001):
    x = t(s)
    return np.minimum(1, x / attack) * np.exp(-x / tau)


def swell(s, up, down):
    """Up in `up`, down again over the last `down`, smooth."""
    x = t(s)
    e = np.clip(np.minimum(x / max(up, 1e-4), (s - x) / max(down, 1e-4)), 0, 1)
    return np.sin(e * np.pi / 2) ** 2


def glide(s, *points):
    """A value that goes through evenly spaced `points`."""
    return np.exp(np.interp(np.linspace(0, 1, n(s)), np.linspace(0, 1, len(points)), np.log(points)))


def wander(s, speed, low, high):
    """A random value drifting between two others, `speed` times a second."""
    k = max(4, int(s * speed) + 3)
    points = rng.random(k)
    x = np.linspace(0, k - 1.001, n(s))
    i, f = x.astype(int), x % 1
    f = f * f * (3 - 2 * f)
    return low + (high - low) * (points[i] * (1 - f) + points[np.minimum(i + 1, k - 1)] * f)


def band(x, lo=0.0, hi=RATE / 2, slope=2):
    """Only what is between two pitches."""
    size = 2 * len(x)
    f = np.fft.rfftfreq(size, 1 / RATE)
    g = np.ones_like(f)
    if lo:
        g /= np.sqrt(1 + (lo / np.maximum(f, 1e-3)) ** (2 * slope))
    if hi < RATE / 2:
        g /= np.sqrt(1 + (f / hi) ** (2 * slope))
    return np.fft.irfft(np.fft.rfft(x, size) * g, size)[: len(x)]


def sweep(x, cut, q=0.8, high=False):
    """A filter whose pitch moves: what is under `cut` (one value a sample), or a band round it with `high`."""
    f = (2 * np.sin(np.pi * np.clip(np.broadcast_to(cut, len(x)), 10, RATE / 7) / RATE)).tolist()
    low = mid = 0.0
    out = []
    for value, k in zip(x.tolist(), f):
        low += k * mid
        mid += k * (value - low - mid / q)
        out.append(mid if high else low)
    return np.array(out)


def tone(freq, s=None):
    if s is not None:
        freq = np.full(n(s), float(freq))
    return np.sin(2 * np.pi * np.cumsum(freq) / RATE)


def norm(x):
    return x / max(np.abs(x).max(), 1e-9)


def mix(s, *parts):
    """Parts (when, how loud, what) over `s` seconds."""
    out = np.zeros(n(s))
    for at, gain, x in parts:
        i = n(at)
        k = min(len(x), len(out) - i)
        if k > 0:
            out[i : i + k] += gain * x[:k]
    return out


def room(x, tail=0.5, wet=0.2, hi=3500):
    """An echo that dies in `tail` seconds."""
    ir = band(noise(tail) * decay(tail, tail / 5, 0.004), 150, hi)
    ir /= np.sqrt((ir**2).sum())
    size = len(x) + len(ir)
    return x + wet * np.fft.irfft(np.fft.rfft(x, size) * np.fft.rfft(ir, size), size)[: len(x)]


def crackle(s, rate, lo, hi, tau=None, grain=0.0025):
    """Small random snaps, `rate` a second, rarer with `tau`."""
    p = np.full(n(s), rate / RATE)
    if tau:
        p *= np.exp(-t(s) / tau)
    hit = rng.random(n(s)) < p
    x = np.zeros(n(s))
    x[hit] = rng.normal(size=hit.sum()) * rng.random(hit.sum()) ** 2
    kernel = decay(grain * 5, grain, 0.0002) * noise(grain * 5)
    size = len(x) + len(kernel)
    x = np.fft.irfft(np.fft.rfft(x, size) * np.fft.rfft(kernel, size), size)[: len(x)]
    return norm(band(x, lo, hi))


def modes(s, base, table, jitter=0.0):
    """Something struck: `table` has (pitch over the lowest, how loud, how long)."""
    out = sum(
        g * tone(base * r * (1 + rng.normal() * jitter), s) * decay(s, d, 0.0006) for r, g, d in table
    )
    return norm(out * np.clip((s - t(s)) / (s / 4), 0, 1))


WOOD = [(1, 1, 0.055), (2.31, 0.8, 0.038), (3.9, 0.55, 0.022), (6.1, 0.4, 0.013), (9.4, 0.25, 0.008)]
BAR = [(1, 1, 0.33), (1.004, 0.5, 0.3), (3.93, 0.35, 0.09), (9.6, 0.14, 0.03)]
BELL = [(0.5, 0.5, 0.9), (1, 1, 0.7), (1.19, 0.5, 0.5), (1.5, 0.35, 0.4), (2, 0.6, 0.35), (2.74, 0.3, 0.2), (4.1, 0.15, 0.1)]
STEEL = [(1, 0.8, 0.2), (1.62, 1, 0.26), (2.41, 0.7, 0.16), (3.37, 0.6, 0.12), (4.6, 0.5, 0.08), (6.2, 0.3, 0.05)]


def hit(s, tau, lo, hi):
    """The noise of a blow."""
    return norm(band(noise(s), lo, hi)) * decay(s, tau, 0.0004)


def thud(s, low, high, tau, drive=2.5):
    """A low blow whose pitch drops; driven, so that small speakers play some of it."""
    x = np.tanh(drive * tone(low + (high - low) * np.exp(-t(s) / 0.03)) * decay(s, tau, 0.002))
    return norm(band(x, 45))


def rush(s, *pitches, q=1.6, peak=0.5):
    """Air pushed aside, loudest at `peak` of its length."""
    x = norm(sweep(noise(s), glide(s, *pitches), q, high=True))
    return x * swell(s, s * peak, s * (1 - peak))


def rumble(s, hi, lo=55, rough=9):
    x = norm(band(noise(s), lo, hi))
    return norm(x * (0.45 + np.abs(norm(band(noise(s), 0, rough)))))


def bubbles(s, rate, low, high, size=0.05):
    parts = []
    for at in np.sort(rng.random(rng.poisson(rate * s)) * (s - size)):
        f, long = rng.uniform(low, high), size * rng.uniform(0.6, 1.4)
        up = tone(glide(long, f, f * rng.uniform(1.3, 2)))
        parts.append((at, rng.uniform(0.3, 1), up * swell(long, long * 0.2, long * 0.7)))
    return norm(mix(s, *parts))


def splashing(s, tau, bright=1.0):
    drops = bubbles(s, 45, 500, 2200, 0.03) * decay(s, tau * 1.5, 0.06)
    body = norm(sweep(noise(s), glide(s, 5200 * bright, 900 * bright))) * decay(s, tau, 0.008)
    return norm(body + 0.45 * drops)


def flames(s, rate=22, body=0.5):
    roar = norm(band(noise(s), 90, 900)) * wander(s, 5, 0.4, 1)
    return body * roar + 0.9 * crackle(s, rate, 700, 8000) + 0.4 * crackle(s, rate * 5, 1500, 9000)


def shimmer(s, notes, step, tau=0.35):
    """Small bells one after the other."""
    long = min(s, tau * 4)
    one = lambda f: modes(long, f, [(1, 1, tau), (2.76, 0.3, tau / 3), (1.003, 0.5, tau)])
    return norm(mix(s, *[(i * step, 0.9, one(f)) for i, f in enumerate(notes) if i * step < s]))


def pad(s, notes, wobble=0.004, bright=3):
    """A warm held chord."""
    out = 0
    for f in notes:
        bend = 1 + wobble * np.sin(2 * np.pi * rng.uniform(3, 5) * t(s) + rng.uniform(0, 6))
        out = out + sum(tone(f * k * bend * (1 + rng.normal() * 0.001)) / k**1.6 for k in range(1, bright + 1))
    return norm(out)


def note(semitones, base=440.0):
    return base * 2 ** (semitones / 12)


# --- Work and wood


@sound(4)
def chop(i):
    p, s = (1, 1.07, 0.94, 1.02)[i], 0.42
    parts = (0, 0.75, modes(s, 235 * p, WOOD, 0.015)), (0, 0.8, hit(s, 0.007, 1400, 9000))
    return room(np.tanh(1.4 * mix(s, *parts, (0, 0.5, thud(s, 75, 155, 0.04)), (0.012, 0.22, crackle(s, 260, 1800, 9000, 0.06)))), 0.35, 0.2, 5000)


@sound(3)
def hammer(i):
    p, s = (1, 1.09, 0.93)[i], 0.32
    return room(np.tanh(1.5 * mix(s, (0, 0.9, modes(s, 410 * p, WOOD, 0.02)), (0, 0.6, hit(s, 0.004, 2200, 11000)), (0, 0.3, thud(s, 110, 190, 0.025)))), 0.3, 0.18, 5000)


@sound(2)
def drop_wood(i):
    s, p = 0.55, (1, 1.12)[i]
    knock = lambda f: modes(0.3, f * p, WOOD, 0.03)
    return room(mix(s, (0, 1, knock(300)), (0, 0.35, hit(0.1, 0.01, 300, 3000)), (0.11, 0.5, knock(350)), (0.19, 0.25, knock(325))), 0.3, 0.15)


@sound(2)
def wood_crack(i):
    s = 0.9
    snaps = [(0, 1), (0.03, 0.5), (0.075, 0.8), (0.16, 0.4)][: 4 - i]
    parts = [(at, g, hit(0.2, 0.012, 500, 9000)) for at, g in snaps]
    parts += [(at, g * 0.7, modes(0.35, 190 + 700 * at, WOOD, 0.05)) for at, g in snaps]
    return room(np.tanh(1.5 * mix(s, *parts, (0.02, 0.4, crackle(s, 220, 1200, 8000, 0.2)))), 0.6, 0.25)


@sound(1)
def branch_snaps(_):
    s = 0.6
    return room(mix(s, (0, 1, hit(0.15, 0.007, 900, 10000)), (0, 0.5, modes(0.3, 520, WOOD, 0.05)), (0.02, 0.4, crackle(0.5, 160, 2000, 9000, 0.12)), (0.12, 0.35, rush(0.45, 3000, 5200, 2600))), 0.4, 0.15, 5000)


@sound(2)
def creak(i):
    s = 1.1
    # A wood creaks by slipping: a train of small knocks, uneven, through the beam's own pitches.
    rate = glide(s, *((26, 60, 38, 75) if i == 0 else (55, 30, 48, 22))) * wander(s, 9, 0.8, 1.2)
    slips = np.diff(np.floor(np.cumsum(rate) / RATE), prepend=0) * rng.uniform(0.6, 1, n(s))
    beam = sum(g * sweep(slips, f, 14, high=True) for f, g in [(340, 1), (610, 0.7), (980, 0.6), (1730, 0.3)])
    return room(norm(beam) * swell(s, 0.12, 0.35), 0.4, 0.2)


@sound(2)
def stomp(i):
    s = 0.35
    return mix(s, (0, 0.7, thud(s, 72 + 8 * i, 210, 0.05)), (0, 0.9, hit(s, 0.035, 150, 1500)), (0.01, 0.2, crackle(s, 300, 800, 5000, 0.06)))


@sound(2)
def debris_lands(i):
    s = 0.8
    parts = [(at, g, modes(0.3, f, WOOD, 0.05)) for at, g, f in ((0, 0.8, 170), (0.09 + 0.03 * i, 0.4, 260), (0.21, 0.25, 220))]
    return room(mix(s, (0, 0.6, thud(s, 65, 190, 0.07)), (0, 0.9, hit(s, 0.05, 150, 2600)), *parts, (0.03, 0.3, crackle(s, 170, 600, 5000, 0.2))), 0.5, 0.2)


# --- Bodies and fights


@sound(2)
def land(i):
    s = 0.4
    return mix(s, (0, 0.7, thud(s, 78 - 6 * i, 190, 0.05)), (0, 0.9, hit(s, 0.035, 130, 1300)), (0.07, 0.35, thud(0.3, 80, 120, 0.04)))


@sound(3)
def punch(i):
    s, p = 0.28, (1, 1.12, 0.9)[i]
    return room(np.tanh(1.7 * mix(s, (0, 0.8, thud(s, 85 * p, 230 * p, 0.045)), (0, 0.8, hit(s, 0.011, 500, 3800)), (0.004, 0.3, hit(s, 0.035, 200, 900)))), 0.2, 0.1)


@sound(3)
def sword_clash(i):
    s, p = 0.8, (1, 1.13, 0.88)[i]
    return room(mix(s, (0, 0.8, modes(s, 1180 * p, STEEL, 0.03)), (0, 0.6, hit(s, 0.005, 2500, 14000)), (0.035, 0.35, modes(0.5, 1420 * p, STEEL, 0.03))), 0.5, 0.15, 7000)


@sound(2)
def sword_flash(i):
    s = 0.26
    return rush(s, 900, 4200 - 700 * i, 1500, q=2.5, peak=0.45)


@sound(2)
def eat(i):
    s = 0.55
    bites = (0, 0.17, 0.35) if i == 0 else (0, 0.21, 0.37)
    parts = [(at, g, crackle(0.16, 900, 900 + 200 * i, 5000, 0.05, 0.0012)) for at, g in zip(bites, (1, 0.7, 0.5))]
    return mix(s, *parts, *[(at, 0.3, hit(0.1, 0.02, 250, 900)) for at in bites])


@sound(2)
def drink(i):
    s = 0.6
    gulp = lambda f: tone(glide(0.11, f, f * 0.7, f * 1.9)) * swell(0.11, 0.02, 0.05)
    return mix(s, (0, 0.5, gulp(330 + 40 * i)), (0.17, 1, gulp(290 + 30 * i)), (0.36, 0.8, gulp(310)), (0, 0.12, norm(band(noise(s), 800, 3500)) * swell(s, 0.05, 0.4)))


# --- Water


@sound(2)
def splash(i):
    s = 0.9
    return mix(s, (0, 1, splashing(s, 0.13 + 0.03 * i)), (0, 0.35, thud(0.3, 90, 240, 0.05)))


@sound(1)
def fireball_splash(_):
    s = 1.9
    steam = norm(band(noise(s), 2500, 9000)) * swell(s, 0.18, 1.5)
    return room(mix(s, (0, 1, splashing(s, 0.3, 0.8)), (0, 0.6, thud(0.6, 60, 210, 0.13)), (0.08, 0.5, steam)), 0.8, 0.2)


@sound(1)
def land_bridge(_):
    s = 3.2
    water = norm(sweep(noise(s), glide(s, 500, 1900, 1200, 600))) * swell(s, 0.35, 1.8) * wander(s, 6, 0.5, 1)
    return room(mix(s, (0, 1, water), (0.1, 0.5, bubbles(s - 0.1, 28, 180, 900) * swell(s - 0.1, 0.3, 1.5))), 0.8, 0.2)


@sound(1)
def land_bridge_2(_):
    s = 3.2
    grind = norm(sweep(rumble(s, 1400, 60, 30), glide(s, 220, 700, 1100))) * swell(s, 0.3, 1.2)
    return room(mix(s, (0, 1, grind), (0.1, 0.4, crackle(s - 0.1, 60, 300, 3500) * swell(s - 0.1, 0.4, 1))), 1, 0.25, 2000)


@sound(1)
def boat_breaks(_):
    s = 1.6
    planks = [(at, g, modes(0.4, f, WOOD, 0.05)) for at, g, f in ((0, 1, 180), (0.05, 0.7, 260), (0.13, 0.6, 210), (0.27, 0.3, 330))]
    return room(np.tanh(1.3 * mix(s, (0, 0.8, hit(0.4, 0.05, 200, 7000)), *planks, (0.02, 0.4, crackle(1, 200, 900, 7000, 0.2)), (0.3, 0.6, splashing(1.2, 0.25)))), 0.6, 0.2)


@sound(2, loop=True)
def boat_rows(i):
    s = 4.0
    strokes = []
    for at in (0.5, 2.0):
        strokes += [(at, 0.8, norm(sweep(noise(0.8), glide(0.8, 500, 1700, 600))) * swell(0.8, 0.25, 0.5))]
        strokes += [(at + 0.55, 0.3, bubbles(0.6, 26, 400, 1500, 0.03)), (at - 0.05, 0.16, creak(i)[: n(0.7)] * swell(0.7, 0.1, 0.3))]
    return mix(s, *strokes, (0, 0.14, norm(band(noise(s), 250, 1400)) * wander(s, 2, 0.5, 1)))


# --- Fire, explosions, thunder


@sound(3, loop=True)
def ground_fire(_):
    return flames(3.5)


@sound(1)
def fire_catches(_):
    s = 1.3
    return room(mix(s, (0, 1, norm(sweep(noise(s), glide(s, 500, 2600, 700, 400))) * decay(s, 0.3, 0.06)), (0.05, 0.4, flames(s - 0.05, 40) * decay(s - 0.05, 0.6))), 0.4, 0.15)


@sound(1)
def throw_torch(_):
    s = 0.9
    flutter = 0.6 + 0.4 * np.sin(2 * np.pi * np.cumsum(glide(s, 9, 14)) / RATE)
    return mix(s, (0, 1, rush(s, 350, 900, 450, q=1, peak=0.3) * flutter), (0, 0.3, crackle(s, 45, 1200, 8000) * swell(s, 0.05, 0.5)))


@sound(2)
def whoosh(i):
    s = 0.6
    return mix(s, (0, 1, rush(s, 300, 1900 - 300 * i, 500, q=1, peak=0.25)), (0, 0.45, thud(0.3, 75, 190, 0.07)), (0.03, 0.2, crackle(0.5, 80, 1200, 8000, 0.2)))


def boom(s, low, tau, bright):
    fire = norm(band(sweep(noise(s), 380 + bright * np.exp(-t(s) / (tau * 0.4))), 90)) * decay(s, tau, 0.002)
    return mix(s, (0, 0.42, thud(s, low, low * 3.5, tau * 0.5, 5)), (0, 1.5, fire), (0.04, 0.4, crackle(s, 420, 700, 7000, tau) * decay(s, tau * 1.4)))


@sound(2)
def explosion(i):
    return room(np.tanh(1.3 * boom(2.0, 60 - 6 * i, 0.36 + 0.06 * i, 6500 - 1200 * i)), 1.3, 0.35)


@sound(1)
def volcano_throws(_):
    return room(np.tanh(1.3 * boom(1.1, 75, 0.17, 4500)), 0.8, 0.3)


@sound(1)
def balloon_pops(_):
    s = 1.2
    air = norm(sweep(noise(1), glide(1, 2600, 600))) * decay(1, 0.22, 0.01)
    return room(np.tanh(1.4 * mix(s, (0, 1, hit(0.3, 0.012, 200, 9000)), (0, 0.6, thud(0.4, 90, 260, 0.05)), (0.03, 0.45, air))), 0.5, 0.2)


@sound(2, loop=True)
def balloon_flies(_):
    s = 4.0
    burner = norm(band(noise(s), 160, 1500)) * wander(s, 1.2, 0.15, 1)
    return burner + 0.35 * norm(sweep(noise(s), wander(s, 0.8, 350, 800), 2, high=True))


@sound(2)
def thunder(i):
    s = 3.0
    strikes = [(0, 0.7), (0.018, 0.5), (0.047, 1), (0.066, 0.7), (0.11, 0.6), (0.17, 0.35), (0.26, 0.25)][: 7 - 2 * i]
    parts = [(at, g, hit(0.25, 0.012 + 0.03 * g, 500 if g < 1 else 90, 13000)) for at, g in strikes]
    roll = norm(band(sweep(noise(s), 260 + 1900 * np.exp(-t(s) / 0.4)), 80)) * decay(s, 0.75, 0.05)
    roll = roll * (0.25 + np.abs(norm(band(noise(s), 0, 7))) ** 1.2)
    return room(np.tanh(1.5 * mix(s, *parts, (0.045, 0.4, thud(1, 55, 145, 0.22, 4)), (0.06, 1.2, roll))), 2.2, 0.5, 2500)


@sound(1)
def fireball_falls(_):
    s = 1.6
    howl = tone(glide(s, 900, 330) * wander(s, 14, 0.97, 1.03))
    return mix(s, (0, 0.3, howl * swell(s, 0.5, 0.15)), (0, 1, norm(sweep(noise(s), glide(s, 2400, 700), 2, high=True)) * swell(s, 1.1, 0.15)), (0, 0.3, flames(s, 30) * swell(s, 0.8, 0.15)))


# --- Earth


@sound(1, loop=True)
def quake(_):
    s = 5.0
    return np.tanh(1.5 * (rumble(s, 320, 60, 12) + 0.3 * norm(rumble(s, 1100, 200, 25))))


@sound(1)
def quake_crack(_):
    s = 2.2
    parts = [(at, g, hit(0.4, 0.05, 150, 6000)) for at, g in ((0, 1), (0.05, 0.6), (0.14, 0.5))]
    return room(np.tanh(1.7 * mix(s, *parts, (0, 0.5, thud(1, 55, 190, 0.17, 5)), (0.05, 0.9, rumble(2.1, 700) * decay(2.1, 0.5)), (0.03, 0.35, crackle(1.5, 170, 400, 4000, 0.35)))), 1.6, 0.4, 2200)


@sound(1, loop=True)
def erosion(_):
    s = 4.0
    return np.tanh(1.4 * (rumble(s, 600, 70, 14) + 0.45 * crackle(s, 90, 250, 2600, grain=0.006)))


@sound(1)
def rock_rises(_):
    s = 2.0
    grind = norm(sweep(rumble(s, 1800, 80, 45), glide(s, 350, 800, 500), 1.5)) * swell(s, 0.15, 0.4)
    return room(mix(s, (0, 1, grind), (0, 0.3, crackle(s, 70, 400, 4000)), (1.7, 0.7, thud(0.3, 65, 130, 0.07))), 0.7, 0.2, 2500)


@sound(1)
def site_prepared(_):
    s = 2.4
    hum = pad(s, [98, 147, 196], 0.006, 5) * swell(s, 0.5, 1.2)
    return room(mix(s, (0, 0.5, hum), (0, 0.8, rumble(s, 420, 70) * swell(s, 0.35, 1.3))), 1, 0.3)


@sound(1)
def volcano_rises(_):
    s = 3.0
    parts = [(at, rng.uniform(0.4, 0.9), hit(0.4, 0.06, 150, 3500)) for at in (0, 0.33, 0.62, 1.1, 1.45, 2.05)]
    return room(np.tanh(1.5 * mix(s, (0, 0.9, rumble(s, 500, 60, 14) * swell(s, 0.1, 1.2)), *parts, (0, 0.35, crackle(s, 80, 300, 3500)))), 1.2, 0.3, 2200)


@sound(1, loop=True)
def lava(_):
    s = 5.0
    hiss = norm(band(noise(s), 2200, 8000)) * wander(s, 3, 0.05, 0.5)
    return rumble(s, 300, 60, 5) + 0.5 * bubbles(s, 7, 90, 260, 0.13) + 0.35 * hiss


@sound(2, loop=True)
def swamp(_):
    s = 4.0
    return bubbles(s, 5, 110, 330, 0.12) + 0.4 * bubbles(s, 7, 300, 700, 0.05) + 0.1 * norm(band(noise(s), 150, 900))


# --- Magic


@sound(1)
def convert(_):
    return room(shimmer(1.3, [note(k) for k in (3, 7, 10, 15)], 0.07), 0.8, 0.3, 6000)


@sound(1)
def convert_spell(_):
    s = 2.2
    chord = pad(s, [note(k, 220) for k in (0, 4, 7, 12)], 0.005, 4) * swell(s, 1.1, 0.9)
    return room(mix(s, (0, 1, chord), (0.7, 0.35, shimmer(1.5, [note(k) for k in (12, 16, 19, 24)], 0.11))), 1.2, 0.35, 5000)


@sound(1)
def hypnotism(_):
    s = 2.4
    wave_ = 1 + 0.045 * np.sin(2 * np.pi * np.cumsum(glide(s, 2.2, 5.5)) / RATE)
    voice = tone(311 * wave_) + 0.6 * tone(466 * (2 - wave_)) + 0.25 * tone(622 * wave_)
    return room(norm(voice) * swell(s, 0.4, 1), 1.2, 0.4)


def fading_shimmer():
    s = 1.5
    notes = [note(k, 880) for k in (12, 9, 7, 4, 2, 0, -3, -5, -8)]
    air = norm(band(noise(s), 3500, 11000)) * swell(s, 0.05, 1.3)
    return room(mix(s, (0, 1, shimmer(s, notes, 0.075, 0.25)), (0, 0.25, air)), 0.9, 0.35, 8000)


@sound(1)
def invisible(_):
    return fading_shimmer()


@sound(1)
def visible_again(_):
    return fading_shimmer()[::-1]


@sound(1, loop=True)
def shield(_):
    s = 4.0
    return pad(s, [174.5, 261.5, 349], 0.003, 4) * wander(s, 2.5, 0.7, 1) + 0.12 * norm(band(noise(s), 1800, 5000))


@sound(1)
def spell_flies(_):
    return room(shimmer(1.1, [note(k, 660) for k in (0, 3, 5, 7, 10, 12, 15, 17, 19, 22, 24)], 0.05, 0.16), 0.6, 0.3, 8000)


@sound(1)
def discovery(_):
    s = 3.0
    chord = pad(s, [note(k, 220) for k in (0, 7, 12, 16)], 0.004, 4) * swell(s, 0.25, 2.2)
    return room(mix(s, (0, 0.8, chord), (0.05, 0.7, shimmer(s, [note(k) for k in (0, 4, 7, 12, 16, 19, 24)], 0.12, 0.5))), 1.8, 0.4, 6000)


@sound(1)
def ghost_dies(_):
    s = 0.8
    return room(mix(s, (0, 1, rush(s, 700, 1300, 500, q=1.5, peak=0.12)), (0, 0.18, tone(glide(s, 520, 250)) * swell(s, 0.03, 0.7))), 0.7, 0.35)


def breath(s, f):
    """Air through a throat: noise in the pitches of an open mouth, no voice."""
    x = noise(s)
    return norm(sum(g * sweep(x, glide(s, a * f, b * f), 6, high=True) for a, b, g in ((500, 700, 1), (1100, 1250, 0.7), (2500, 2300, 0.4)))) * swell(s, s * 0.4, s * 0.55)


@sound(1)
def ghost_army(_):
    s = 2.8
    parts = [(i * 0.17, rng.uniform(0.4, 1), breath(rng.uniform(0.8, 1.3), rng.uniform(0.75, 1.25))) for i in range(9)]
    low = pad(s, [110, 131, 165], 0.012, 4) * swell(s, 0.9, 1.5)
    return room(mix(s, *parts, (0, 0.3, low)), 1.8, 0.6)


# --- The angel of death


@sound(1)
def angel_cast(_):
    s = 3.0
    low = pad(s, [73.4, 110, 116.5, 155.6], 0.008, 8) * swell(s, 0.7, 1.6)
    return room(mix(s, (0, 1, low), (0, 0.5, thud(1.2, 58, 120, 0.3, 4)), (0.2, 0.25, breath(2.4, 0.7))), 2, 0.5, 2500)


@sound(1)
def angel_falls(_):
    s = 2.6
    f = glide(s, 1150, 240) * wander(s, 11, 0.98, 1.02)
    howl = tone(f) + 0.5 * tone(f * 1.52) + 0.3 * tone(f * 2.03)
    return room(mix(s, (0, 0.5, norm(howl) * swell(s, 0.5, 0.1)), (0, 0.8, norm(sweep(noise(s), glide(s, 2600, 500), 2.5, high=True)) * swell(s, 1.6, 0.1))), 1, 0.3)


@sound(1)
def angel_lands(_):
    s = 2.6
    return room(np.tanh(1.5 * mix(s, (0, 0.6, thud(1.5, 55, 220, 0.25, 6)), (0, 1.1, hit(1, 0.12, 120, 2500)), (0.08, 0.9, rumble(2.5, 500) * decay(2.5, 0.6)))), 2, 0.5, 1800)


@sound(1)
def angel_flaps(_):
    s = 0.7
    return mix(s, (0, 1, rush(s, 180, 620, 220, q=1.1, peak=0.3)), (0.12, 0.5, thud(0.4, 65, 110, 0.07)), (0.1, 0.25, crackle(0.3, 220, 500, 3000, 0.08)))


@sound(1)
def angel_roars(_):
    s = 2.0
    # A throat: a rough low buzz through the pitches of an opening then closing mouth.
    f = glide(s, 62, 105, 92, 55) * wander(s, 28, 0.88, 1.12)
    buzz = 2 * (np.cumsum(f) / RATE % 1) - 1 + 0.5 * norm(band(noise(s), 100, 3000))
    mouth = [(glide(s, 300, 650, 380), 1), (glide(s, 800, 1250, 850), 0.8), (glide(s, 2100, 2600, 2200), 0.4)]
    voice = norm(sum(g * sweep(buzz, c, 5, high=True) for c, g in mouth)) * swell(s, 0.18, 0.9)
    return room(np.tanh(2.2 * voice * wander(s, 24, 0.55, 1)), 1.5, 0.4, 2500)


def throat(s, f, mouth, rough=0.15):
    """A made-up voice: a buzz at `f` through the pitches of a mouth, (from, to, how loud) each. No words."""
    buzz = 2 * (np.cumsum(f) / RATE % 1) - 1 + rough * noise(s)
    return norm(sum(g * sweep(buzz, glide(s, a, b), 7, high=True) for a, b, g in mouth))


@sound(1)
def angel_voice(_):
    s = 3.0
    f = glide(s, 98, 117, 104) * (1 + 0.012 * np.sin(2 * np.pi * 4.5 * t(s)))
    mouth = [(420, 700, 1), (850, 1150, 0.8), (2500, 2700, 0.3)]
    voices = sum(throat(s, f * k, mouth) for k in (1, 1.007, 1.5, 2.01))
    return room(norm(voices) * swell(s, 0.7, 1.5), 2.5, 0.8, 3000)


@sound(2)
def stone_head(i):
    s = 2.4
    f = glide(s, *((58, 74, 62, 50) if i == 0 else (66, 55, 70, 52))) * wander(s, 9, 0.95, 1.05)
    # Slow syllables, the stone grinding under them.
    voice = throat(s, f, [(300, 620, 1), (1000, 780, 0.7), (2200, 2300, 0.2)], 0.4) * (0.15 + 0.85 * np.sin(np.pi * t(s) * 3.5 / s) ** 2)
    grind = norm(sweep(rumble(s, 1500, 80, 40), glide(s, 300, 650, 350), 1.5))
    return room(np.tanh(1.8 * mix(s, (0, 1, voice), (0, 0.4, grind)) * swell(s, 0.1, 0.5)), 1.2, 0.35, 2500)


@sound(3)
def prayer(i):
    """A few people humming together, mouths closed."""
    s = 2.6
    out = 0
    for k in (1, 0.994, 1.008, 1.5):
        f = glide(s, *(110 * k * 2 ** (np.array([(0, 0, 3, 0), (0, 3, 5, 3), (3, 0, -2, 0)][i]) / 12))) * (1 + 0.006 * np.sin(2 * np.pi * rng.uniform(4, 5.5) * t(s)))
        out = out + throat(s, f, [(280, 300, 1), (950, 900, 0.25), (2200, 2200, 0.08)], 0.05)
    return room(norm(out) * swell(s, 0.35, 0.8), 0.9, 0.3, 2500)


@sound(1, loop=True)
def battle_crowd(_):
    """Far off: many throats run together, blades and blows here and there."""
    s = 6.0
    out = 0.25 * norm(band(noise(s), 250, 1500)) * wander(s, 3, 0.5, 1)
    for _ in range(26):
        long = rng.uniform(0.3, 0.7)
        p = rng.uniform(120, 230)
        cry = throat(long, glide(long, p, p * 1.25, p * 0.85), [(500, 750, 1), (1100, 1300, 0.7), (2500, 2500, 0.3)], 0.5)
        out = out + mix(s, (rng.uniform(0, s - long), rng.uniform(0.15, 0.4), cry * swell(long, 0.08, 0.2)))
    for _ in range(14):
        out = out + mix(s, (rng.uniform(0, s - 0.4), rng.uniform(0.1, 0.35), modes(0.4, rng.uniform(1000, 1500), STEEL, 0.05)))
        out = out + mix(s, (rng.uniform(0, s - 0.3), rng.uniform(0.2, 0.5), thud(0.25, 85, 210, 0.04)))
    return band(room(out, 1.2, 0.6, 2500), 0, 3200)


# --- Won buildings


@sound(1)
def building_circles(_):
    s = 2.0
    turn = 0.6 + 0.4 * np.sin(2 * np.pi * np.cumsum(glide(s, 2.5, 7)) / RATE)
    return room(mix(s, (0, 1, norm(sweep(noise(s), glide(s, 350, 1300), 2, high=True)) * turn * swell(s, 0.3, 0.5)), (0, 0.25, pad(s, [147, 220, 294], 0.006) * swell(s, 0.6, 0.6))), 0.8, 0.25)


@sound(1)
def building_bursts(_):
    s = 1.4
    return room(mix(s, (0, 0.8, boom(s, 80, 0.13, 3500)), (0.02, 0.5, modes(0.4, 240, WOOD, 0.05)), (0.05, 0.5, shimmer(1.3, [note(k, 660) for k in (12, 19, 7, 15)], 0.06))), 0.9, 0.3, 5000)


@sound(1)
def building_gathers(_):
    s = 1.1
    knocks = [(at, 0.3 + at * 0.6, modes(0.25, 260 + 260 * at, WOOD, 0.03)) for at in (0, 0.2, 0.36, 0.5, 0.61, 0.7, 0.77)]
    return room(mix(s, (0, 0.6, rush(0.9, 300, 700, 1900, peak=0.85)), *knocks), 0.5, 0.2)


@sound(1)
def building_arrives(_):
    s = 1.3
    return room(mix(s, (0, 0.7, rush(0.45, 500, 2200, 1200, peak=0.6)), (0.33, 0.8, modes(0.4, 200, WOOD, 0.02)), (0.33, 0.7, shimmer(0.9, [note(k) for k in (7, 12)], 0.08))), 0.7, 0.25, 6000)


# --- News


def melody(s, bars, table=BAR, step=0.15, ring=1.1):
    parts = []
    for i, k in enumerate(bars):
        if k is not None:
            parts += [(i * step, 0.9, modes(ring, note(k), table)), (i * step, 0.12, hit(0.05, 0.006, 600, 5000))]
    return room(mix(s, *parts), 0.9, 0.22, 5000)


@sound(1)
def fight_alarm(_):
    return melody(0.75, [7, 1, 7], step=0.13, ring=0.45)


@sound(1)
def birth(_):
    return melody(0.9, [7, 12, 16], step=0.09, ring=0.6)


@sound(1)
def building_done(_):
    return room(modes(2.4, 523.25, BELL), 1.2, 0.2, 5000)


@sound(1)
def shaman_back(_):
    s = 2.4
    chord = pad(s, [note(k, 220) for k in (3, 7, 10, 15)], 0.005, 4) * swell(s, 0.6, 1.5)
    return room(mix(s, (0, 0.7, chord), (0.1, 0.6, melody(2.2, [3, 7, 10, 15], step=0.16))), 1.3, 0.3, 5000)


@sound(1)
def enemy_shaman_killed(_):
    s = 2.4
    return room(mix(s, (0, 0.8, melody(s, [0, 4, 7, 12, None, 7, 12], step=0.13)), (0, 0.3, rush(s, 500, 1100, 2600, peak=0.4)), (0, 0.5, thud(0.8, 70, 150, 0.15))), 1.3, 0.3, 5000)


@sound(1)
def shaman_lost(_):
    s = 2.8
    low = pad(s, [note(k, 110) for k in (0, 3, 7)], 0.006, 6) * swell(s, 0.1, 2.3)
    return room(mix(s, (0, 0.7, melody(s, [3, 0, -4, -9], step=0.3, ring=1.3)), (0, 0.6, low), (0, 0.4, thud(1, 60, 110, 0.25, 4))), 1.8, 0.4, 3000)


@sound(1)
def message(_):
    s = 0.6
    return room(mix(s, (0, 1, modes(0.45, 620, WOOD, 0.01)), (0, 0.45, modes(s, 1240, [(1, 1, 0.12), (2.7, 0.3, 0.05)]))), 0.4, 0.2, 5000)


@sound(1, loop=True)
def low_health(_):
    s = 2.4
    parts = []
    for i in range(6):
        for k in range(rng.integers(2, 4)):
            f = rng.uniform(2300, 3300)
            parts.append((i * 0.38 + 0.12 + k * 0.075, rng.uniform(0.5, 1), tone(glide(0.055, f, f * 1.35, f * 0.95)) * swell(0.055, 0.01, 0.03)))
    return mix(s, *parts)


# --- The panel, menus and the camera


@sound(1)
def click(_):
    return mix(0.12, (0, 1, modes(0.12, 1350, [(1, 1, 0.014), (2.4, 0.5, 0.008)])), (0, 0.5, hit(0.05, 0.002, 1500, 9000)))


@sound(1)
def build_button(_):
    return mix(0.2, (0, 1, modes(0.2, 560, WOOD, 0.01)), (0, 0.4, hit(0.05, 0.003, 1200, 8000)))


@sound(1)
def plan_turned(_):
    knock = lambda f: modes(0.15, f, [(r, g, d * 0.6) for r, g, d in WOOD])
    return mix(0.22, (0, 0.8, knock(720)), (0.05, 1, knock(860)))


@sound(1)
def plan_placed(_):
    s = 0.45
    return room(mix(s, (0, 0.9, thud(s, 80, 180, 0.06)), (0, 0.7, modes(0.35, 240, WOOD, 0.01)), (0, 0.4, hit(0.1, 0.01, 400, 3500))), 0.3, 0.15)


@sound(1)
def plan_refused(_):
    beat = lambda f: modes(0.22, f, [(1, 1, 0.07), (2.02, 0.7, 0.05), (3.1, 0.4, 0.03)])
    return mix(0.42, (0, 0.9, beat(185)), (0.15, 1, beat(139)))


@sound(2)
def page_turn(i):
    s = 0.45
    rustle = crackle(s, 1500, 1800, 11000, grain=0.0012) * swell(s, 0.1, 0.25)
    return mix(s, (0, 1, rush(s, 1700, 4200 + 500 * i, 2600, q=1, peak=0.35)), (0, 0.6, rustle), (0.3, 0.3, hit(0.1, 0.012, 500, 4000)))


@sound(1)
def flyby(_):
    return room(rush(1.8, 250, 900, 1500, 400, q=1.8, peak=0.45), 0.8, 0.2)


@sound(1)
def flyby_cancelled(_):
    return rush(0.4, 1900, 700, 350, q=1.8, peak=0.25)


# --- The land around


@sound(4)
def wildlife(i):
    """Small birds: short whistles that glide."""
    calls = (
        [(0, 2600, 3400, 0.09), (0.13, 3300, 2500, 0.12), (0.32, 2600, 3500, 0.09)],
        [(k * 0.085, 3900 + 90 * (k % 2), 3500, 0.05) for k in range(8)],
        [(0, 1750, 1700, 0.2), (0.3, 1450, 1380, 0.32)],
        [(0, 3000, 4300, 0.07), (0.1, 4300, 3100, 0.07), (0.2, 3000, 4300, 0.07), (0.34, 2700, 2600, 0.2)],
    )[i]
    parts = [(at, 1, (tone(glide(d, a, b)) + 0.12 * tone(glide(d, 2 * a, 2 * b))) * swell(d, d * 0.25, d * 0.5)) for at, a, b, d in calls]
    return room(mix(1.1, *parts), 0.8, 0.3, 6000)


@sound(3)
def gulls(i):
    """A gull's cry: a hoarse falling whistle, again and again."""
    s, p = 1.7, (1, 1.1, 0.92)[i]
    parts = []
    for k in range(3 + i % 2):
        d = 0.34 - 0.03 * k
        f = glide(d, 1050 * p, 1650 * p, 1450 * p, 950 * p) * (1 + 0.02 * np.sin(2 * np.pi * 34 * t(d)))
        cry = sum(tone(f * h) * g for h, g in ((1, 1), (2, 0.8), (3, 0.5), (4, 0.25)))
        parts.append((k * 0.37, 1 - 0.18 * k, norm(cry + 0.25 * norm(band(noise(d), 1500, 5000))) * swell(d, 0.05, 0.16)))
    return room(mix(s, *parts), 0.9, 0.3, 5000)


@sound(2)
def wildlife_hell(i):
    s = 1.8
    f = glide(s, *((190, 260, 150) if i == 0 else (330, 210, 290, 170))) * wander(s, 18, 0.94, 1.06)
    buzz = 2 * (np.cumsum(f) / RATE % 1) - 1
    x = norm(sweep(buzz, glide(s, 500, 1100, 450), 6, high=True)) * swell(s, 0.3, 1)
    return room(x, 2, 0.8, 2500)


@sound(2, loop=True, stereo=True)
def bed_low_land(_):
    s = 7.0
    leaves = norm(band(noise(s), 900, 6000)) * wander(s, 0.7, 0.15, 0.6)
    # Crickets: a high note chopped fast, in short calls.
    cricket = 0
    for f in (4300, 4750):
        calls = np.clip(wander(s, 2.5, -1.4, 1), 0, 1)
        cricket = cricket + tone(f * rng.uniform(0.97, 1.03), s) * (0.5 + 0.5 * np.sin(2 * np.pi * rng.uniform(26, 34) * t(s))) * calls
    return leaves + 0.22 * cricket


@sound(2, loop=True, stereo=True)
def bed_shore(_):
    s = 9.0
    out = 0.12 * norm(band(noise(s), 200, 1200))
    for at in (0.6, 3.4, 6.0):
        long = min(3.0, s - at)
        wash = norm(sweep(noise(long), glide(long, 500, 2600, 1500, 900))) * swell(long, 0.9, 1.9)
        out = out + mix(s, (at + rng.uniform(-0.2, 0.2), rng.uniform(0.7, 1), wash))
    return out


@sound(2, loop=True, stereo=True)
def bed_high_land(_):
    s = 8.0
    low = norm(sweep(noise(s), wander(s, 0.6, 220, 650), 2.2, high=True))
    return low * wander(s, 0.6, 0.35, 1) + 0.25 * norm(sweep(noise(s), wander(s, 0.5, 700, 1500), 5, high=True)) * wander(s, 0.8, 0, 1)


@sound(2, loop=True, stereo=True)
def bed_sea(_):
    s = 9.0
    swells = norm(sweep(noise(s), wander(s, 0.45, 350, 1100))) * wander(s, 0.45, 0.3, 1)
    return swells + 0.15 * norm(band(noise(s), 1500, 6000)) * wander(s, 0.6, 0.1, 1)


@sound(2, loop=True, stereo=True)
def bed_space(i):
    s = 9.0
    hum = pad(s, [82.4, 123.5, 165 + 0.6 * i], 0.002, 5) * wander(s, 0.5, 0.6, 1)
    return hum + 0.2 * norm(sweep(noise(s), wander(s, 0.4, 300, 900), 4, high=True))


@sound(2)
def space_call(i):
    s = 3.2
    f = [note(k, 440) for k in ((0, 7), (3, -4))[i]]
    return room(norm(tone(glide(s, f[0], f[1])) + 0.4 * tone(glide(s, f[0] * 1.5, f[1] * 1.5))) * swell(s, 1, 1.8), 2.5, 0.8)


@sound(2, loop=True, stereo=True)
def bed_hell_low_land(_):
    s = 8.0
    return rumble(s, 260, 60, 4) * wander(s, 0.6, 0.5, 1) + 0.3 * norm(sweep(noise(s), wander(s, 0.5, 250, 600), 5, high=True)) + 0.2 * bubbles(s, 3, 90, 220, 0.14)


@sound(2, loop=True)
def wind(_):
    s = 4.0
    turn = 1 + 0.35 * np.sin(2 * np.pi * 1.5 * t(s))
    return norm(sweep(noise(s), wander(s, 1.5, 500, 900) * turn, 3.5, high=True)) * (0.6 + 0.4 * turn) + 0.5 * norm(band(noise(s), 120, 900))


@sound(2, loop=True)
def swarm(_):
    s = 3.0
    out = 0
    for _ in range(9):
        f = rng.uniform(150, 260) * wander(s, 5, 0.88, 1.14)
        out = out + (2 * (np.cumsum(f) / RATE % 1) - 1) * wander(s, 4, 0.2, 1)
    return norm(band(out, 250, 5000)) + 0.12 * norm(band(noise(s), 2500, 8000))


# --- The drums of a fight. Variant `i` of each of the three roles is bank `i`: their loops follow each other in any order.
#
# A letter a drum on each sixteenth, two bars: B the big drum, T a tom, t a higher one, s a slap on the rim, k sticks, `.`
# nothing; a small letter is another drum, not a softer hit: the accents come from ACCENT. What a hit still rings after the loop's end is
# laid over its start: the last two beats are the same in the three loops of a bank, so any of them can come next.

ACCENT = (1, 0.55, 0.75, 0.6)
BANKS = [
    # beats a minute, the big drum's pitch, then the big drum, the toms and the sticks of: attack, melee, melee extra
    (112, 62, (
        ("B.....B.B.......B.....B.B...B.B.", "....T.......T.T.....T.......T..t", "k...k...k...k...k...k...k...k..."),
        ("B..B..B.B..B..B.B..B..B.B...B.B.", "..T.T.tt..T.T.tt..T.T.tt....T..t", "k.kkk.kkk.kkk.kkk.kkk.kkk...k..."),
        ("B.B.B.B.B.......BB..BB..B...B.B.", "tTtTtTtTtttttTTTt.tTt.tT....T..t", "k...k...s.s.s.s.k...k...k...k..."),
    )),
    (124, 70, (
        ("B..B..B...B..B..B..B..B...B.B...", "......T.t.......T.....T.t...T.T.", "s.....s...s.....s.....s.s......."),
        ("B..B..B.B.B..B..B..B..B...B.B...", ".tT.tTt.T.tT.tT..tT.tTt.t...T.T.", "s..s..s.s.s..s..s..s..s.s......."),
        ("B...B...B...B...B.B.B.B...B.B...", "t.tTt.tTt.tTt.tTtTtTtTtTt...T.T.", "..s...s...s...s.s.s.s.s.s......."),
    )),
    (100, 56, (
        ("B.......B..B....B.......B..B..B.", "..t.T.....t.T.....t.T.....t.T...", "k.k.k.k.k.k.k.k.k.k.k.k.k.k.k.k."),
        ("B..B....B..BB...B..B....B..B..B.", "..tTT.tT..tTT.tT..tTT.tT..t.T...", "kkk.kkk.kkk.kkk.kkk.kkk.k.k.k.k."),
        ("B.....B.B.....B.B..B..B.B..B..B.", "TtTtTt..TtTtTt..TT.TT.t...t.T...", "k.....s.k.....s.k..k..s.k.k.k.k."),
    )),
    (132, 66, (
        ("B...B.B...B.B...B...B.B...B.B.B.", "..T....T..T..T....T....T..t...t.", "s.kks.kks.kks.kks.kks.kks...s..."),
        ("B.B.B.B.B.B.B.B.B.B.B.B...B.B.B.", ".tT..tT..tT..tT..tT..tT...t...t.", "s.kks.kks.kks.kks.kks.kks...s..."),
        ("B.......B.......B...B.....B.B.B.", "TTttTTttTTttTTttTtTtTtTt..t...t.", "s...s...s...s...s.s.s.s.s...s..."),
    )),
]
# A stretched skin, struck off its middle: (pitch over the lowest, how loud, how long).
SKIN = [(1, 1, 0.2), (1.59, 0.6, 0.12), (2.14, 0.4, 0.08), (2.3, 0.3, 0.07), (2.65, 0.25, 0.05), (3.16, 0.15, 0.04)]


def drum_hits(low):
    """The drums of a bank by letter: (where they stand, 0 left to 1 right, the takes of a hit)."""
    ring = 0.55

    def skin(f, bend, slap):
        fall = 1 + bend * np.exp(-t(ring) / 0.025)
        x = sum(g * tone(f * r * (1 + rng.normal() * 0.01) * fall) * decay(ring, d * 1.2, 0.001) for r, g, d in SKIN)
        x = norm(np.tanh(1.8 * x)) + slap * np.pad(hit(0.1, 0.012, 300, 5000), (0, n(ring) - n(0.1)))
        return norm(x * np.clip((ring - t(ring)) / 0.15, 0, 1))

    def rim(f, tau):
        x = modes(0.2, f, WOOD, 0.02) + 0.5 * hit(0.2, tau, 1500, 9000)
        return norm(np.pad(x, (0, n(ring) - len(x))))

    return {
        "B": (0.5, 1.0, [skin(low * p, 0.9, 0.45) for p in (1, 1.01)]),
        "T": (0.28, 0.62, [skin(low * 1.9 * p, 0.45, 0.5) for p in (1, 1.015)]),
        "t": (0.72, 0.55, [skin(low * 2.55 * p, 0.35, 0.55) for p in (1, 0.985)]),
        "s": (0.62, 0.42, [rim(520, 0.012), rim(505, 0.012)]),
        "k": (0.38, 0.22, [rim(930, 0.004), rim(960, 0.004)]),
    }


def drum_loops(bank):
    """The three loops of a bank, each its two channels."""
    global rng
    speed, low, loops = BANKS[bank]
    rng = np.random.default_rng(zlib.crc32(f"drums {bank}".encode()))
    hits = drum_hits(low)
    step = round(RATE * 60 / speed / 4)
    size, tail = 32 * step, n(1.2)
    echo = [band(noise(0.5) * decay(0.5, 0.1, 0.004), 200, 3000) for _ in range(2)]
    out = []
    for lines in loops:
        sides = [np.zeros(size + tail) for _ in range(2)]
        for line in lines:
            assert len(line) == 32
            for i, letter in enumerate(line):
                if letter == ".":
                    continue
                at, loud, takes = hits[letter]
                x = takes[i // 2 % 2] * loud * ACCENT[i % 4]
                for side, share in zip(sides, (np.cos(at * np.pi / 2), np.sin(at * np.pi / 2))):
                    side[i * step : i * step + len(x)] += share * x
        for k, side in enumerate(sides):
            wet = np.fft.irfft(np.fft.rfft(side) * np.fft.rfft(echo[k] / np.sqrt((echo[k] ** 2).sum()), len(side)), len(side))
            side += 0.25 * wet
            side[:tail] += side[size:]
            sides[k] = np.tanh(0.9 * side[:size])
        out.append(sides)
    # One gain for the bank: the melee is fuller, not turned up.
    gain = 10 ** ((LOUD - max(loudness(x) for sides in out for x in sides)) / 20)
    return [[level(x, gain) for x in sides] for sides in out]


DRUMS = ("drums-attack", "drums-melee", "drums-melee-extra")


# --- Into files


def heard(x):
    """`x` as loud to the ear: less of the lows, a little more of the highs."""
    f = np.fft.rfftfreq(len(x), 1 / RATE)
    g = f**2 / (f**2 + 130.0**2) * (1 + 0.5 * f**2 / (f**2 + 1800.0**2))
    return np.fft.irfft(np.fft.rfft(x) * g, len(x))


def loudness(x):
    """Its loudest fifth of a second, in dB; a shorter sound counts as if followed by silence."""
    power = np.concatenate([np.zeros(n(0.2)), heard(x) ** 2, np.zeros(n(0.2))])
    total = np.cumsum(power)
    return 10 * np.log10(max((total[n(0.2) :] - total[: -n(0.2)]).max() / n(0.2), 1e-12))


def from_first_heard(x):
    """Without the near silence a slow sound starts with, and no click at either end."""
    first = np.argmax(np.abs(x) > 0.05 * np.abs(x).max())
    x = x[first:].copy()
    if first > n(0.001):
        x[: n(0.005)] *= np.linspace(0, 1, n(0.005))
    fade = min(n(0.04), len(x) // 4)
    x[-fade:] *= np.linspace(1, 0, fade)
    return x


def joined(x, shared):
    """`x` starting with the second half of `shared` and ending with its first: whatever variant follows, no seam."""
    k = n(JOIN)
    up = np.sin(np.linspace(0, np.pi / 2, k))
    x = x.copy()
    x[:k] = x[:k] * up + shared[k:] * up[::-1]
    x[-k:] = x[-k:] * up[::-1] + shared[:k] * up
    return x


def level(x, gain=None):
    """At the common loudness, its peaks rounded off rather than cut."""
    gain = 10 ** ((LOUD - loudness(x)) / 20) if gain is None else gain
    x = x * gain
    over = np.abs(x) > 0.6
    x[over] = np.sign(x[over]) * (0.6 + (PEAK - 0.6) * np.tanh((np.abs(x[over]) - 0.6) / (PEAK - 0.6)))
    return x


def made(role):
    """The role's variants, each a list of its channels."""
    global rng
    if role in DRUMS:
        return [drum_loops(bank)[DRUMS.index(role)] for bank in range(len(BANKS))]
    make, variants, loop, stereo = SOUNDS[role]
    channels = []
    for side in range(2 if stereo else 1):
        rng = np.random.default_rng(zlib.crc32(f"{role} {side}".encode()))
        takes = [np.asarray(make(i)) for i in range(variants)]
        if loop:
            shared = make(0)[n(1) : n(1) + 2 * n(JOIN)]
            takes = [joined(x, shared) for x in takes]
        else:
            takes = [from_first_heard(x) for x in takes]
        channels.append(takes)
    # One gain for a loop's variants: another each would be heard where they meet.
    gains = [10 ** ((LOUD - max(map(loudness, side))) / 20) if loop else None for side in channels]
    return [[level(side[i], gain) for side, gain in zip(channels, gains)] for i in range(variants)]


def write_wav(path, channels):
    with wave.open(str(path), "wb") as w:
        w.setnchannels(len(channels))
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes((np.stack(channels, 1) * 32767).astype("<i2").tobytes())


def write_ogg(path, channels, quality=4):
    raw = (np.stack(channels, 1) * 32767).astype("<i2").tobytes()
    source = ["-f", "s16le", "-ar", str(RATE), "-ac", str(len(channels)), "-i", "-"]
    exact = ["-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact"]
    subprocess.run(["ffmpeg", "-v", "error", "-y", *source, *exact, "-c:a", "libvorbis", "-q:a", str(quality), str(path)], input=raw, check=True)


def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("roles", nargs="*", help="all of them without")
    args.add_argument("--preview", type=Path)
    args = args.parse_args()
    one_after_the_other, at = [], 0.0
    # Here, as it plays on this module's instruments.
    import make_music

    for role in args.roles or [*SOUNDS, *DRUMS, *make_music.MUSIC]:
        music = role in make_music.MUSIC
        for i, channels in enumerate(make_music.made(role) if music else made(role), 1):
            if args.preview:
                print(f"{int(at // 60)}:{at % 60:04.1f}  {role}-{i}")
                one_after_the_other += [np.mean(channels, 0), np.zeros(n(0.6))]
                at += len(channels[0]) / RATE + 0.6
            else:
                write_ogg(OUT / f"{role}-{i}.ogg", channels, make_music.QUALITY if music else 4)
    if args.preview:
        write_wav(args.preview, [np.concatenate(one_after_the_other)])


if __name__ == "__main__":
    main()
