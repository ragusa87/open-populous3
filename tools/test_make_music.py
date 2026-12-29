"""python3 tools/test_make_music.py: what can be told of our music without listening to it."""

import unittest

try:
    import numpy as np
except ImportError:
    raise unittest.SkipTest("needs numpy") from None

import make_music as mm
import make_sounds as m


class Music(unittest.TestCase):
    def test_a_score_reads_as_notes_and_rests(self):
        p = mm.Piece("test", 60, 1, 100.0, (0, 5, 7))
        self.assertEqual(list(p.score(2, "0:1 _:0.5 -1:2")), [(2, 0, 1.0), (3.5, -1, 2.0)])
        self.assertAlmostEqual(p.pitch(3), 200)
        self.assertAlmostEqual(p.pitch(-3, 1), 100)

    def test_what_rings_past_the_end_is_heard_over_the_start(self):
        p = mm.Piece("test", 60, 1, 100.0, (0,))
        p.add(3.5, np.ones(m.RATE), 0.5, wet=0)
        side = p.dry[0]
        self.assertAlmostEqual(side[0], 0.5)
        self.assertAlmostEqual(side[-1], 0.5)
        self.assertEqual(side[p.size // 2], 0)

    def test_a_piece_goes_round_without_a_seam_as_loud_as_the_rest(self):
        sides = mm.made("music-menu")[0]
        for x in sides:
            self.assertLess(np.abs(x[0] - x[-1]), np.abs(np.diff(x[:4000])).max() * 1.05)
            self.assertLess(np.abs(x).max(), 0.95)
            self.assertLess(abs(m.loudness(x) - m.LOUD), 3)
            # Never silent: a calm piece, not a tune now and then.
            each = m.heard(x)[: len(x) // m.RATE * m.RATE].reshape(-1, m.RATE)
            self.assertGreater(10 * np.log10((each**2).mean(1).min()), -40)


if __name__ == "__main__":
    unittest.main()
