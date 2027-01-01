"""Tests for our tree models: python3 -m unittest discover -s tools"""

import unittest

from generate_buildings import cross, dot, sub
from generate_trees import HEIGHT, NAMES, make


class Trees(unittest.TestCase):
    def test_every_tree_stands_on_the_ground_at_full_height(self):
        for name in NAMES:
            ys = [p[1] for points, _, _ in make(name) for p in points]
            self.assertAlmostEqual(max(ys), HEIGHT, 5, name)
            self.assertTrue(-.5 < min(ys) <= 0, name)

    def test_triangles_face_their_normal(self):
        for points, normal, _ in make("Jungle_2"):
            wound = cross(sub(points[1], points[0]), sub(points[2], points[0]))
            self.assertGreater(dot(wound, normal), 0)

    def test_the_same_every_time_and_no_two_alike(self):
        self.assertEqual(make("Snow_2"), make("Snow_2"))
        self.assertNotEqual(make("Meadow_1"), make("Meadow_2"))


if __name__ == "__main__":
    unittest.main()
