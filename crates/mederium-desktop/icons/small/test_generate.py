import itertools
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parent
FOREGROUND = bytes((249, 241, 219, 255))


class SmallIconsTest(unittest.TestCase):
    def test_generated_assets_have_exact_sizes_and_transparent_edges(self):
        for name, size in (
            *((f"window-{size}", size) for size in (16, 20, 24, 32)),
            *((f"tray-{state}-32", 32) for state in ("play", "pause", "moon", "warning")),
        ):
            with self.subTest(icon=name):
                rgba = (ROOT / "rgba" / f"{name}.rgba").read_bytes()
                self.assertEqual(len(rgba), size * size * 4)
                pixels = [rgba[i:i + 4] for i in range(0, len(rgba), 4)]
                for corner in (0, size - 1, size * (size - 1), size * size - 1):
                    self.assertEqual(pixels[corner], bytes(4))
                for i in range(size):
                    edge = (i, size * (size - 1) + i, i * size, (i + 1) * size - 1)
                    self.assertTrue(all(pixels[index][3] < 255 for index in edge))
                self.assertIn(FOREGROUND, pixels)

    def test_tray_symbols_differ_in_shape_at_each_size(self):
        from generate import STATES, SIZES, render

        for size in SIZES:
            masks = {}
            for state in STATES:
                rgba = render(state, size)
                # Count the solid ivory interior glyph only. The dome and
                # its floor are shared and excluded from this comparison.
                masks[state] = {
                    (x, y)
                    for y in range(size * 5 // 16, size * 12 // 16)
                    for x in range(size * 5 // 16, size * 11 // 16)
                    if rgba[(y * size + x) * 4:(y * size + x + 1) * 4] == FOREGROUND
                }
                self.assertGreaterEqual(len(masks[state]), 3, (size, state))
            for left, right in itertools.combinations(STATES, 2):
                delta = masks[left] ^ masks[right]
                self.assertGreaterEqual(len(delta), 4, (size, left, right))


if __name__ == "__main__":
    unittest.main()
