"""Draw the small Windows icons from editable 16-unit geometry."""

import argparse
from itertools import product
from pathlib import Path
import struct
import zlib

ROOT = Path(__file__).resolve().parent
SIZES = (16, 20, 24, 32)
STATES = ("play", "pause", "moon", "warning")
LIGHT = (249, 241, 219)
GREEN = (18, 61, 49)
TRANSPARENT = bytes(4)
# Insets and curves in 16-unit space. Align the 16/20 px cap and floor
# separately so they keep a solid center pixel at common Windows scales.
DOMES = {
    16: (3.0, 8.4, 12.8, 5.35, 1.42),
    20: (2.9, 8.4, 12.8, 5.45, 1.40),
    24: (2.8, 8.2, 12.9, 5.48, 1.34),
    32: (2.8, 8.2, 12.9, 5.48, 1.32),
}
SAMPLES = tuple(product(((i + 0.5) / 8 for i in range(8)), repeat=2))


def rounded_tile(x, y):
    inset, radius = 0.65, 3.55
    return (
        min(x, y, 16 - x, 16 - y) >= inset
        and max(abs(x - 8) - (8 - inset - radius), 0) ** 2
        + max(abs(y - 8) - (8 - inset - radius), 0) ** 2 <= radius ** 2
    )


def dome(x, y, size):
    top, shoulder, floor, half_width, stroke = DOMES[size]
    above = max(0, shoulder - y)
    outside = ((x - 8) / half_width) ** 2 + (above / (shoulder - top)) ** 2
    inside = ((x - 8) / (half_width - stroke)) ** 2 + (
        above / (shoulder - top - stroke)
    ) ** 2
    # A single heavier floor joins the two sides of the glass dome.
    return (y < floor and outside <= 1 < inside) or (
        abs(x - 8) <= half_width + 0.55 and floor - stroke / 2 <= y <= floor + stroke / 2
    )


def leaf(x, y, cx, cy, tilt, length, width):
    x, y = x - cx, y - cy
    # Rotate 45 degrees in either direction, then draw a rounded lens.
    u, v = (x + tilt * y) / 2 ** 0.5, (y - tilt * x) / 2 ** 0.5
    return (u / length) ** 2 + (v / width) ** 2 <= 1


def sprout(x, y):
    return (
        (abs(x - 8) <= 0.65 and 8.6 <= y <= 11.2)
        or leaf(x, y, 6.7, 8.45, 1, 1.75, 0.95)
        or leaf(x, y, 9.35, 7.8, -1, 2.02, 1.03)
    )


def play(x, y):
    return 5.9 <= x <= 11.0 and abs(y - 8.95) <= (11.0 - x) * 0.58


def pause(x, y):
    return 6.35 <= y <= 11.45 and (5.5 <= x <= 7.15 or 8.85 <= x <= 10.5)


def moon(x, y):
    return (x - 7.95) ** 2 + (y - 8.8) ** 2 <= 2.85 ** 2 and (
        (x - 9.45) ** 2 + (y - 7.35) ** 2 > 2.42 ** 2
    )


def warning(x, y):
    # Keep the triangular silhouette if downsampling obscures the cutout.
    return 5.8 <= y <= 11.45 and abs(x - 8) <= (y - 5.8) * 0.62 and not (
        abs(x - 8) <= 0.68 and (7.65 <= y <= 9.65 or 10.15 <= y <= 10.85)
    )


GLYPHS = dict(window=sprout, play=play, pause=pause, moon=moon, warning=warning)


def render(name, size):
    glyph = GLYPHS[name]
    pixels = bytearray()
    units_per_pixel = 16 / size
    for row, col in product(range(size), repeat=2):
        tile = ink = 0
        for dx, dy in SAMPLES:
            x, y = (col + dx) * units_per_pixel, (row + dy) * units_per_pixel
            if rounded_tile(x, y):
                tile += 1
                ink += dome(x, y, size) or glyph(x, y)
        if tile:
            rgb = tuple(round((fg * ink + bg * (tile - ink)) / tile)
                        for fg, bg in zip(LIGHT, GREEN))
            pixels.extend((*rgb, round(255 * tile / len(SAMPLES))))
        else:
            pixels.extend(TRANSPARENT)
    return bytes(pixels)


def rgb_png(width, height, pixels):
    def chunk(name, data):
        return (struct.pack(">I", len(data)) + name + data
                + struct.pack(">I", zlib.crc32(name + data)))

    stride = width * 3
    rows = b"".join(b"\0" + pixels[i:i + stride] for i in range(0, len(pixels), stride))
    return (b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows, level=9))
            + chunk(b"IEND", b""))


def comparison(icons):
    # Each size occupies one band. Native-color light/dark and grayscale
    # strips sit beside a nearest-neighbor 3x enlargement on dark.
    band, width = 124, 690
    height = band * len(SIZES)
    sheet = bytearray(bytes((16, 21, 20)) * (width * height))

    def panel(x, y, w, h, color):
        for row in range(y, y + h):
            offset = (row * width + x) * 3
            sheet[offset:offset + w * 3] = bytes(color) * w

    def paste(x, y, rgba, size, scale, background, grayscale=False):
        for row, col in product(range(size), repeat=2):
            offset = (row * size + col) * 4
            red, green, blue, alpha = rgba[offset:offset + 4]
            if grayscale:
                red = green = blue = round(0.2126 * red + 0.7152 * green + 0.0722 * blue)
            color = tuple(round((fg * alpha + bg * (255 - alpha)) / 255)
                          for fg, bg in zip((red, green, blue), background))
            panel(x + col * scale, y + row * scale, scale, scale, color)

    light, dark, gray = (240, 243, 245), (38, 41, 45), (230, 230, 230)
    for row, size in enumerate(SIZES):
        top = row * band + 4
        for strip, bg in enumerate((light, dark, gray)):
            y = top + 39 * strip
            panel(4, y, 182, 37, bg)
            for col, name in enumerate(GLYPHS):
                paste(4 + 36 * col + (36 - size) // 2, y + (37 - size) // 2,
                      icons[name, size], size, 1, bg, strip == 2)
        panel(190, top, 496, 115, dark)
        for col, name in enumerate(GLYPHS):
            paste(190 + 99 * col + (99 - 3 * size) // 2, top + (115 - 3 * size) // 2,
                  icons[name, size], size, 3, dark)
    return rgb_png(width, height, sheet)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="Compare with checked-in output")
    args = parser.parse_args()
    icons = {(name, size): render(name, size) for name, size in product(GLYPHS, SIZES)}
    outputs = {ROOT / "comparison.png": comparison(icons)}
    for size in SIZES:
        outputs[ROOT / "rgba" / f"window-{size}.rgba"] = icons["window", size]
    for name in STATES:
        outputs[ROOT / "rgba" / f"tray-{name}-32.rgba"] = icons[name, 32]

    for path, data in outputs.items():
        if args.check:
            if not path.is_file() or path.read_bytes() != data:
                parser.exit(1, f"Regenerate {path.relative_to(ROOT)}\n")
        else:
            path.parent.mkdir(exist_ok=True)
            path.write_bytes(data)
    print(f"{'Verified' if args.check else 'Generated'} {len(outputs)} small icon outputs")


if __name__ == "__main__":
    main()
