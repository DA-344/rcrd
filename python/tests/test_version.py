import unittest
from importlib.metadata import version

import rcrd
from rcrd._version import parse


class VersionTests(unittest.TestCase):
    def test_matches_the_package(self) -> None:
        self.assertEqual(rcrd.__version__, version("rcrd"))
        self.assertEqual(rcrd.version_info, parse(rcrd.__version__))
        self.assertGreaterEqual(rcrd.version_info, (0, 1))

    def test_parse(self) -> None:
        self.assertEqual(parse("1.2.3"), (1, 2, 3, "final", 0))
        self.assertEqual(parse("1.2.3a4"), (1, 2, 3, "alpha", 4))
        self.assertEqual(parse("1.2.3b4"), (1, 2, 3, "beta", 4))
        self.assertEqual(parse("1.2.3rc4"), (1, 2, 3, "candidate", 4))
        self.assertEqual(parse("1.2.3.dev4"), (1, 2, 3, "alpha", 4))
        self.assertLess(parse("1.2.3rc1"), parse("1.2.3"))


if __name__ == "__main__":
    unittest.main()
