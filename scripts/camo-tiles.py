#!/usr/bin/env python3
"""Generate the digital camouflage tiles used by the camouflage themes.

Prints CSS custom properties (PNG data URIs) to paste into app/src/styles/tokens.css. Each theme
gets a faint tile for the sidebar (pattern colours mixed into the theme's background) and a
full-strength tile for its swatch in the settings page. Tiles repeat seamlessly: the noise is
periodic on the tile. Output is deterministic, so rerunning after a colour change only changes
the tiles of themes that changed.

Usage: python3 scripts/camo-tiles.py
"""

import base64
import random
import struct
import zlib

# Theme id -> (base colour, three pattern colours stacked on top, sidebar strength).
THEMES = {
    "desert-sand": ("#e3d8c1", ["#cbb68c", "#a9a27c", "#81613c"], 0.13),
    "desert-coyote": ("#191510", ["#6b5536", "#4d4a36", "#8a7350"], 0.11),
    "woodland-khaki": ("#dbd6c0", ["#8f9a63", "#6b5340", "#2a2a24"], 0.13),
    "woodland-night": ("#15180f", ["#6f6a4c", "#46512f", "#4a3a28"], 0.13),
}

# One noise field per pattern layer; a cell takes the topmost layer whose noise passes its cut.
LAYERS = [(11, 0.53), (29, 0.58), (47, 0.64)]
SIDEBAR_CELLS = 64  # shown at 256 px: 4 px cells
SWATCH_CELLS = 32  # shown at 96 px: 3 px cells


def noise_field(seed, base):
    """Three octaves of value noise whose lattice periods divide the tile, so it wraps."""
    rng = random.Random(seed)
    octaves = []
    for o in range(3):
        period = base << o
        octaves.append((period, [rng.random() for _ in range(period * period)], 1 / (1 << o)))

    def smooth(t):
        return t * t * (3 - 2 * t)

    def at(u, v):
        total = weight = 0.0
        for period, grid, w in octaves:
            x, y = u * period, v * period
            x0, y0 = int(x), int(y)
            fx, fy = smooth(x - x0), smooth(y - y0)
            x0, y0 = x0 % period, y0 % period
            x1, y1 = (x0 + 1) % period, (y0 + 1) % period
            a, b = grid[y0 * period + x0], grid[y0 * period + x1]
            c, d = grid[y1 * period + x0], grid[y1 * period + x1]
            total += w * ((a * (1 - fx) + b * fx) * (1 - fy) + (c * (1 - fx) + d * fx) * fy)
            weight += w
        return total / weight

    return at


FIELDS = [noise_field(seed, 5) for seed, _ in LAYERS]


def rgb(hex_colour):
    return tuple(int(hex_colour[i : i + 2], 16) for i in (1, 3, 5))


def mix(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def indices(n):
    rows = []
    for y in range(n):
        row = []
        for x in range(n):
            u, v = (x + 0.5) / n, (y + 0.5) / n
            k = 0
            for layer, (field, (_, cut)) in enumerate(zip(FIELDS, LAYERS)):
                if field(u, v) > cut:
                    k = layer + 1
            row.append(k)
        rows.append(row)
    return rows


def png(rows, palette):
    """An 8-bit indexed PNG."""

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    n = len(rows)
    raw = b"".join(b"\x00" + bytes(row) for row in rows)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", n, n, 8, 3, 0, 0, 0))
        + chunk(b"PLTE", b"".join(bytes(c) for c in palette))
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def data_uri(data):
    return 'url("data:image/png;base64,' + base64.b64encode(data).decode() + '")'


def main():
    sidebar, swatch = indices(SIDEBAR_CELLS), indices(SWATCH_CELLS)
    for theme, (base, layers, strength) in THEMES.items():
        colours = [rgb(base)] + [rgb(c) for c in layers]
        faint = [mix(colours[0], c, strength) for c in colours]
        print(f"  --camo-{theme}: {data_uri(png(sidebar, faint))};")
        print(f"  --camo-{theme}-swatch: {data_uri(png(swatch, colours))};")


if __name__ == "__main__":
    main()
