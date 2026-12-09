#!/usr/bin/env python3
"""Render a terminal capture with ANSI colours to a PNG.

Usage: tmux capture-pane -e -p -t <pane> | tools/ansi2png.py out.png [cols rows]

Sextant (U+1FB00-1FB3B) and block glyphs are drawn as exact pixels, and smooth
mosaics (U+1FB3C-1FB67) as their filled polygons, so the image shows what a
terminal with working sextants and mosaics shows, whatever fonts are
installed. Other text uses a monospace font, and for a character it lacks
(the border motifs' florettes and moons) the first font in FONT_PATHS that
has it, centred in its cell. Without cols and rows the image fits the input.
"""

import os
import re
import sys

from PIL import Image, ImageDraw, ImageFont

try:
    from fontTools.ttLib import TTFont
except ImportError:  # without fontTools, every character uses the first font
    TTFont = None

CW, CH = 10, 20  # pixels per terminal cell
FONT_PATHS = [
    "/usr/share/fonts/TTF/JetBrainsMono-Regular.ttf",
    "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
    "/usr/share/fonts/noto/NotoSansSymbols2-Regular.ttf",
    "/usr/share/fonts/noto/NotoSansSymbols-Regular.ttf",
]
ANSI16 = [
    (0, 0, 0), (205, 49, 49), (13, 188, 121), (229, 229, 16),
    (36, 114, 200), (188, 63, 188), (17, 168, 205), (229, 229, 229),
    (102, 102, 102), (241, 76, 76), (35, 209, 139), (245, 245, 67),
    (59, 142, 234), (214, 112, 214), (41, 184, 219), (255, 255, 255),
]
DEFAULT_FG, DEFAULT_BG = (220, 220, 220), (24, 24, 28)


def xterm256(n):
    if n < 16:
        return ANSI16[n]
    if n < 232:
        n -= 16
        steps = [0, 95, 135, 175, 215, 255]
        return (steps[n // 36], steps[(n // 6) % 6], steps[n % 6])
    v = 8 + (n - 232) * 10
    return (v, v, v)


def sextant_bits(ch):
    """2x3 pixel pattern (bit 0 top-left ... bit 5 bottom-right) or None."""
    cp = ord(ch)
    if 0x1FB00 <= cp <= 0x1FB3B:
        patterns = [p for p in range(1, 63) if p not in (21, 42)]
        return patterns[cp - 0x1FB00]
    return {" ": None, "█": 63, "▌": 21, "▐": 42}.get(ch)


# Smooth mosaics U+1FB3C-1FB67: each splits the cell along a line between
# points of its 2x3 lattice (x 0-2 in half widths, y 0-3 in thirds) and
# fills one side. (line end, line end, a corner on the filled side), in
# code point order; the second 22 are the first 22's complements.
UL, UC, UR, UML, LML, UMR, LMR, LL, LC, LR = (
    (0, 0), (1, 0), (2, 0), (0, 1), (0, 2), (2, 1), (2, 2), (0, 3), (1, 3), (2, 3))
LINES = [
    (LML, LC), (LML, LR), (UML, LC), (UML, LR), (UL, LC),
    (UML, UC), (UML, UR), (LML, UC), (LML, UR), (LL, UC), (LML, UMR),
    (LC, LMR), (LL, LMR), (LC, UMR), (LL, UMR), (LC, UR),
    (UC, UMR), (UL, UMR), (UC, LMR), (UL, LMR), (UC, LR), (UML, LMR),
]
FILLS = [LL] * 5 + [LR] * 11 + [LL] * 6 + [UR] * 5 + [UL] * 11 + [UR] * 6
BORDER = [UL, UC, UR, UMR, LMR, LR, LC, LL, LML, UML]  # clockwise


def mosaic_polygon(ch):
    """Filled polygon of a smooth mosaic in lattice units, or None."""
    i = ord(ch) - 0x1FB3C
    if not 0 <= i < 44:
        return None
    (ax, ay), (bx, by) = LINES[i % 22]
    fx, fy = FILLS[i]

    def side(p):
        return (bx - ax) * (p[1] - ay) - (by - ay) * (p[0] - ax)

    want = side((fx, fy)) > 0
    return [p for p in BORDER
            if side(p) == 0 and p in ((ax, ay), (bx, by))
            or side(p) != 0 and (side(p) > 0) == want
            and p in (UL, UR, LR, LL)]


HALF = {"▀": "top", "▄": "bottom"}


class Fonts:
    """The fonts of FONT_PATHS that exist, and which characters each has."""

    def __init__(self, size):
        self.fonts = []
        for path in FONT_PATHS:
            if not os.path.exists(path):
                continue
            cmap = None
            if TTFont is not None:
                cmap = set(TTFont(path, lazy=True).getBestCmap())
            self.fonts.append((ImageFont.truetype(path, size), cmap))
        if not self.fonts:
            sys.exit("no font found; edit FONT_PATHS")

    def pick(self, ch):
        """(font, whether it is the first) for ch."""
        for i, (font, cmap) in enumerate(self.fonts):
            if cmap is None or ord(ch) in cmap:
                return font, i == 0
        return self.fonts[0][0], True


def parse_sgr(params, fg, bg, bold, rev):
    nums = [int(p) if p else 0 for p in params.split(";")] if params else [0]
    i = 0
    while i < len(nums):
        n = nums[i]
        if n == 0:
            fg, bg, bold, rev = None, None, False, False
        elif n == 1:
            bold = True
        elif n == 22:
            bold = False
        elif n == 7:
            rev = True
        elif n == 27:
            rev = False
        elif 30 <= n <= 37:
            fg = ANSI16[n - 30]
        elif 90 <= n <= 97:
            fg = ANSI16[n - 90 + 8]
        elif 40 <= n <= 47:
            bg = ANSI16[n - 40]
        elif 100 <= n <= 107:
            bg = ANSI16[n - 100 + 8]
        elif n == 39:
            fg = None
        elif n == 49:
            bg = None
        elif n in (38, 48) and i + 1 < len(nums):
            if nums[i + 1] == 2 and i + 4 < len(nums):
                c = tuple(nums[i + 2:i + 5])
                i += 4
            elif nums[i + 1] == 5 and i + 2 < len(nums):
                c = xterm256(nums[i + 2])
                i += 2
            else:
                c = None
            if n == 38:
                fg = c
            else:
                bg = c
        i += 1
    return fg, bg, bold, rev


TOKEN = re.compile(r"\x1b\[([0-9;]*)m|\x1b\[[0-9;?]*[A-Za-z]|(.)", re.S)
_FONTS = None


def render(text, cols=None, rows=None):
    """Render capture text to a PIL image, fitted to the text unless sized."""
    global _FONTS
    token = TOKEN
    lines = text.split("\n")
    if lines and lines[-1] == "":
        lines.pop()
    widths = [sum(1 for m in token.finditer(ln) if m.group(2) is not None) for ln in lines]
    cols = cols or max(widths, default=80)
    rows = rows or len(lines)
    lines = lines[:rows]
    if _FONTS is None:
        _FONTS = Fonts(16)
    fonts = _FONTS
    img = Image.new("RGB", (cols * CW, rows * CH), DEFAULT_BG)
    draw = ImageDraw.Draw(img)
    # tmux capture-pane -e prints an SGR only where the colours change, does
    # not reset the background at a line break, and trims trailing blanks,
    # so a row starts in the colours the row above ended in and its trimmed
    # tail is blank in the colours it ended in.
    fg = bg = None
    bold = rev = False
    for y, line in enumerate(lines):
        x = 0
        for m in token.finditer(line):
            if m.group(1) is not None:
                fg, bg, bold, rev = parse_sgr(m.group(1), fg, bg, bold, rev)
                continue
            ch = m.group(2)
            if ch is None or x >= cols:
                continue
            f, b = fg or DEFAULT_FG, bg or DEFAULT_BG
            if rev:
                f, b = b, f
            x0, y0 = x * CW, y * CH
            draw.rectangle([x0, y0, x0 + CW - 1, y0 + CH - 1], fill=b)
            bits = sextant_bits(ch)
            poly = mosaic_polygon(ch)
            if poly is not None:
                draw.polygon([(x0 + px * CW / 2, y0 + py * CH / 3) for px, py in poly],
                             fill=f)
            elif bits is not None or ch == " ":
                for i in range(6):
                    if bits and bits >> i & 1:
                        px, py = i % 2, i // 2
                        draw.rectangle(
                            [x0 + px * CW // 2, y0 + py * CH // 3,
                             x0 + (px + 1) * CW // 2 - 1, y0 + (py + 1) * CH // 3 - 1],
                            fill=f,
                        )
            elif ch in HALF:
                top = HALF[ch] == "top"
                draw.rectangle([x0, y0 + (0 if top else CH // 2), x0 + CW - 1,
                                y0 + (CH // 2 if top else CH) - 1], fill=f)
            else:
                font, first = fonts.pick(ch)
                dx = 0
                if not first:
                    # A fallback font's glyph, centred in the cell.
                    left, _, right, _ = font.getbbox(ch)
                    dx = (CW - (right - left)) // 2 - left
                draw.text((x0 + dx, y0 + 1), ch, font=font, fill=f,
                          stroke_width=1 if bold else 0, stroke_fill=f)
            x += 1
        if x < cols and not rev:
            draw.rectangle([x * CW, y * CH, cols * CW - 1, (y + 1) * CH - 1],
                           fill=bg or DEFAULT_BG)
    return img


def main():
    cols = int(sys.argv[2]) if len(sys.argv) > 2 else None
    rows = int(sys.argv[3]) if len(sys.argv) > 3 else None
    render(sys.stdin.read(), cols, rows).save(sys.argv[1])


if __name__ == "__main__":
    main()
