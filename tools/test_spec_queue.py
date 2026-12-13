import unittest

from spec_queue import items, spec_items

TEXT = """# Topic

- [ ] [spec] First question, running
  over two lines.
- [ ] A code task.
  - [ ] A nested one, [spec] half of it.
- [ ] Last [spec] one
  continued

Prose after.
"""


class SpecQueueTest(unittest.TestCase):
    def test_items_keep_their_continuation_lines(self):
        self.assertEqual(
            items(TEXT),
            [
                (3, "- [ ] [spec] First question, running\n  over two lines."),
                (5, "- [ ] A code task."),
                (6, "  - [ ] A nested one, [spec] half of it."),
                (7, "- [ ] Last [spec] one\n  continued"),
            ],
        )

    def test_only_items_naming_spec(self):
        self.assertEqual([number for number, _ in spec_items(TEXT)], [3, 6, 7])


if __name__ == "__main__":
    unittest.main()
