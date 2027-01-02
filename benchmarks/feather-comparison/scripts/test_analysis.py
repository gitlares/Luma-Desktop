import unittest
from analyse import describe, totals, pacing


class TestAnalysis(unittest.TestCase):
    def test_shared_drm(self):
        v = {
            "start": 1,
            "mem": {"Pss": 1024, "Rss": 4096},
            "drm": {"12": {"drm-resident-vram": 500, "drm-shared-vram": 200}},
            "fd": 1,
            "tasks": {},
            "ticks": [0] * 4,
        }
        a = {"1": v, "2": v}
        b = {"1": dict(v, ticks=[2, 3, 0, 0]), "2": dict(v, start=2, ticks=[100, 0, 0, 0])}
        r = totals(a, b, 2, 100)
        self.assertEqual(r["pss"], 2)
        self.assertEqual(r["vram_lower"], 300 / 1024)
        self.assertEqual(r["vram_resident"], 500 / 1024)
        self.assertEqual(r["cpu"], 2.5)
        self.assertEqual(r["survivors"], 1)

    def test_quiet(self):
        self.assertEqual(pacing([])["flips"], 0)
        self.assertIsNone(pacing([[1, 123]])["p99"])
        self.assertIsNone(describe([1])["sd"])

    def test_tail(self):
        r = pacing([[1, 10], [1.01334, 11], [1.060, 15]])
        self.assertEqual(r["gt_13.33"], 2)
        self.assertEqual(r["gt_40"], 1)
        self.assertEqual(r["gt_50"], 0)


if __name__ == "__main__":
    unittest.main()
