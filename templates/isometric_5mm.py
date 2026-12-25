#!/usr/bin/env python3
"""Draws the isometric templates, for landscape pages of the Nomad: any other size is scaled.

Lines cross on whole pixels, and so do the middles between them: at x = 52 k, y = 702 + 60 n, and 30
further down if k is odd. That makes 29.98 degrees and sides of 60 pixels, 5 mm. Needs Pillow.
"""

from math import atan2, cos
from pathlib import Path

from PIL import Image

WIDTH, HEIGHT = 1872, 1404
MIDDLE = HEIGHT // 2
ACROSS, HALF_SIDE = 52, 30
DOTS = 5


def distance(x, y):
    """How far the closest slanted line is, down or up."""
    period = 2 * HALF_SIDE * ACROSS
    offsets = (((y - MIDDLE) * ACROSS - slope * x * HALF_SIDE) % period for slope in (1, -1))
    return min(min(offset, period - offset) for offset in offsets) / ACROSS


def draw(name, slanted, column, is_dotted=False, is_smooth=False):
    """Takes the shades of the lines, 0 for black."""

    def shade(x, y):
        is_column = x % ACROSS == 0 and (not is_dotted or (y - MIDDLE) % DOTS == 0)
        background = column if is_column else 255

        if is_smooth:
            across_line = distance(x, y) * cos(atan2(HALF_SIDE, ACROSS))
            cover = max(0, min(1, 1.1 - across_line))
            return min(background, round(255 - (255 - slanted) * cover))

        return min(background, slanted) if distance(x, y) <= 0.5 else background

    image = Image.new("L", (WIDTH, HEIGHT))
    image.putdata([shade(x, y) for y in range(HEIGHT) for x in range(WIDTH)])
    path = Path(__file__).with_name(f"isometric_5mm_{name}.png")
    image.convert("RGB").save(path, optimize=True)


# The best one on the display. Gray ones refresh worse, and the smooth one looks like ink.
draw("black", slanted=0, column=0, is_dotted=True)
draw("gray", slanted=0x9D, column=0xC9)
draw("smooth", slanted=0, column=0xC9, is_smooth=True)
