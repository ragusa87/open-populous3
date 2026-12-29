"""python3 tools/test_make_sounds.py: what can be told of our made sounds without listening to them."""

import unittest

try:
    import numpy as np
except ImportError:
    raise unittest.SkipTest("needs numpy") from None

import make_sounds as m

ROLES = {f[0]: f for f in (r.split("\t") for r in (m.OUT / "roles.tsv").read_text().splitlines()[1:])}
MADE = {role: m.made(role) for role in m.SOUNDS}
BANKS = [m.drum_loops(bank) for bank in range(len(m.BANKS))]


def seam(a, b):
    """How `a`'s last sample steps to `b`'s first, over the largest step near it."""
    step = np.abs(np.diff(np.concatenate([a[-2000:], b[:2000]])))
    return step[1999] / np.delete(step, 1999).max()


def each():
    for role, takes in MADE.items():
        for i, channels in enumerate(takes, 1):
            for x in channels:
                yield f"{role}-{i}", role, x


class Sounds(unittest.TestCase):
    def test_each_is_a_role_of_its_kind(self):
        for role, (_, variants, loop, _) in m.SOUNDS.items():
            kind = ROLES[role][3]
            self.assertEqual(loop, kind != "once", role)
            self.assertTrue(kind != "variety" or variants > 1, role)

    def test_equally_loud_and_never_cut(self):
        for name, role, x in each():
            self.assertTrue(np.isfinite(x).all(), name)
            self.assertLess(np.abs(x).max(), 0.95, name)
            self.assertLess(abs(m.loudness(x) - m.LOUD), 3, f"{name}: {m.loudness(x):.1f} dB")

    def test_they_start_at_once(self):
        for name, role, x in each():
            if not m.SOUNDS[role][2]:
                first = np.argmax(np.abs(x) > 0.02 * np.abs(x).max()) / m.RATE
                self.assertLess(first, 0.05, name)

    def test_small_speakers_play_them(self):
        for name, _, x in each():
            power = np.abs(np.fft.rfft(x)) ** 2
            f = np.fft.rfftfreq(len(x), 1 / m.RATE)
            self.assertGreater(power[f > 100].sum() / power.sum(), 0.25, name)

    def test_loops_have_no_seam(self):
        for role, takes in MADE.items():
            if m.SOUNDS[role][2]:
                for a in takes:
                    for b in takes:
                        for x, y in zip(a, b):
                            self.assertLess(seam(x, y), 1.05, role)

    def test_a_bank_s_drum_loops_end_alike(self):
        for i, (_, _, loops) in enumerate(m.BANKS):
            self.assertEqual({len(line) for lines in loops for line in lines}, {32}, i)
            self.assertEqual(len({tuple(line[-8:] for line in lines) for lines in loops}), 1, f"bank {i}: the last two beats")

    def test_drum_loops_follow_each_other_without_a_seam(self):
        for i, loops in enumerate(BANKS):
            self.assertEqual(len({len(x) for sides in loops for x in sides}), 1, i)
            for a in loops:
                for b in loops:
                    for x, y in zip(a, b):
                        self.assertLess(seam(x, y), 1.05, i)

    def test_a_melee_drums_no_softer_than_an_attack(self):
        for i, (attack, melee, extra) in enumerate(BANKS):
            power = [np.mean([m.heard(x) ** 2 for x in sides]) for sides in (attack, melee, extra)]
            self.assertGreater(power[1], power[0], i)
            self.assertGreater(power[2], power[0], i)
            for x in (*attack, *melee, *extra):
                self.assertLess(np.abs(x).max(), 0.95, i)
                self.assertLess(abs(m.loudness(x) - m.LOUD), 5, i)


if __name__ == "__main__":
    unittest.main()
