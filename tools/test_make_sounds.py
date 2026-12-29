"""python3 tools/test_make_sounds.py: what can be told of our made sounds without listening to them."""

import unittest

try:
    import numpy as np
except ImportError:
    raise unittest.SkipTest("needs numpy") from None

import make_sounds as m

ROLES = {f[0]: f for f in (r.split("\t") for r in (m.OUT / "roles.tsv").read_text().splitlines()[1:])}
MADE = {role: m.made(role) for role in m.SOUNDS}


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
                            step = np.abs(np.diff(np.concatenate([x[-2000:], y[:2000]])))
                            self.assertLess(step[1999], 1.05 * np.delete(step, 1999).max(), role)


if __name__ == "__main__":
    unittest.main()
