# /// script
# requires-python = ">=3.12"
# dependencies = ["resvg-py", "pillow"]
# ///
"""Generate the ccpm brand mark as a pixel-art SVG plus PNG fallbacks.

Output:
  ./favicon.svg                                  (project root)
  ./typescript/apps/ccpkg-web/static/favicon.svg (web app)
  ./icons/favicon-<size>.png                     (raster fallbacks)

The SVG is a literal 64x64 pixel matrix. PNG sizes are rendered once at the
native 64x64 grid, then nearest-neighbor scaled to every requested size so
no output is interpolated.

Run from anywhere: `uv run script/py/generate_icon.py`
"""

from __future__ import annotations

import io
from pathlib import Path

import resvg_py
from PIL import Image

REPO_ROOT = Path(__file__).resolve().parents[2]

VIEWBOX = 64
PIXEL = 1
# Native render grid; design pixels map 1:1 to native pixels.
NATIVE = 64
# Optional supersampled antialiasing for PNG output. When enabled, resvg
# renders at NATIVE * SUPERSAMPLE and PIL Lanczos downsamples to NATIVE so
# color transitions pick up a soft 1-pixel band. Off by default to keep
# pixels raw; flip to True to re-enable.
ANTIALIAS = False
SUPERSAMPLE = 4

# Quarter-circle rounding at each tile corner. Cells outside the arc are
# dropped; cells within one pixel of the arc render at 50% opacity so the
# transition reads as a soft rounded edge instead of a stair-step.
TILE_CORNER_RADIUS = 8


def _make_corner_regions(
    viewbox: int, radius: int
) -> tuple[set[tuple[int, int]], set[tuple[int, int]]]:
    cuts: set[tuple[int, int]] = set()
    transitions: set[tuple[int, int]] = set()
    corners = (
        (0, 0, 1, 1),
        (viewbox - 1, 0, -1, 1),
        (0, viewbox - 1, 1, -1),
        (viewbox - 1, viewbox - 1, -1, -1),
    )
    for cx, cy, sx, sy in corners:
        for dx in range(radius):
            for dy in range(radius):
                arc_dx = radius - (dx + 0.5)
                arc_dy = radius - (dy + 0.5)
                dist_sq = arc_dx * arc_dx + arc_dy * arc_dy
                x = cx + sx * dx
                y = cy + sy * dy
                if dist_sq > radius * radius:
                    cuts.add((x, y))
                elif dist_sq > (radius - 1) * (radius - 1):
                    transitions.add((x, y))
    return cuts, transitions


CORNER_CUTS, CORNER_TRANSITIONS = _make_corner_regions(VIEWBOX, TILE_CORNER_RADIUS)


def _make_border(viewbox: int, cuts: set[tuple[int, int]]) -> set[tuple[int, int]]:
    border: set[tuple[int, int]] = set()
    for y in range(viewbox):
        for x in range(viewbox):
            if (x, y) in cuts:
                continue
            for nx, ny in ((x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)):
                if (
                    nx < 0
                    or nx >= viewbox
                    or ny < 0
                    or ny >= viewbox
                    or (nx, ny) in cuts
                ):
                    border.add((x, y))
                    break
    return border


# 1-pixel outline along the outermost ring of kept cells; emerald-900 sits
# against the gradient interior to frame the tile.
BORDER_COLOR = "#064e3b"
BORDER_CELLS = _make_border(VIEWBOX, CORNER_CUTS)

# Diagonal pixel gradient: each pixel gets a smoothly interpolated shade,
# so the gradient reads smooth while every pixel stays a discrete block.
GRADIENT_FROM = (0x34, 0xd3, 0x99)  # emerald-400, top-left
GRADIENT_TO = (0x04, 0x78, 0x57)    # emerald-700, bottom-right


def shade_for(x: int, y: int) -> str:
    """Per-pixel interpolated shade along the tile's diagonal."""
    span = 2 * (VIEWBOX - 1)
    t = (x + y) / span
    r = round(GRADIENT_FROM[0] + (GRADIENT_TO[0] - GRADIENT_FROM[0]) * t)
    g = round(GRADIENT_FROM[1] + (GRADIENT_TO[1] - GRADIENT_FROM[1]) * t)
    b = round(GRADIENT_FROM[2] + (GRADIENT_TO[2] - GRADIENT_FROM[2]) * t)
    return f"#{r:02x}{g:02x}{b:02x}"


# 22x22 pixel glyphs with 6-pixel-thick strokes.
# Cell legend: `#` = full, `*` = 75%, `+` = 50%, `-` = 25%, `.` = empty.
#
# Outer corners use a 2-pixel diagonal chamfer with 1-pixel `+` AA on the
# diagonal so the cut reads as a true 45° edge at native resolution; P's
# bowl-to-descender taper drops one column per row. M keeps its V notch
# and V descender intact.
GLYPHS: dict[str, list[str]] = {
    "C": [
        "....***************+..",
        "..+**###############+.",
        ".+*##################+",
        ".+###################+",
        "++###################+",
        "+#######++++++++++++-.",
        "+#####+-..............",
        "+####*-...............",
        "+####*................",
        "+####*................",
        "+####*................",
        "+####*................",
        "+####*................",
        "+####*................",
        "+####*-...............",
        "+#####+-..............",
        "+#######************+.",
        "++###################+",
        ".+###################+",
        ".+*##################+",
        "..+++###############+.",
        "....++++++++++++++++..",
    ],
    "P": [
        "..+****************+..",
        ".+##################+.",
        "+####################+",
        "+####################*",
        "+####################*",
        "+#######++++++#######*",
        "+#####+-......-+#####*",
        "+#####-........-#####*",
        "+#####-........-#####*",
        "+#####+-......-+#####*",
        "+#######******#######*",
        "+####################*",
        "+####################+",
        "+###################+.",
        "+##################+..",
        "+#####*++++++++++++...",
        "+#####-...............",
        "+#####-...............",
        "+#####-...............",
        "+#####-...............",
        ".+####-...............",
        "..+##*................",
    ],
    "M": [
        ".+***-..........-***+.",
        "+#####*........+#####+",
        "+######*......+######*",
        "+#######*....+#######*",
        "+########*..+########*",
        "+#########*+#########*",
        "+####*##########+####*",
        "+####*+########*+####*",
        "+####*.+######*.+####*",
        "+####*..+####*..+####*",
        "+####*...+##*...+####*",
        "+####*....+*....+####*",
        "+####*..........+####*",
        "+####*..........+####*",
        "+####*..........+####*",
        "+####*..........+####*",
        "+####*..........+####*",
        "+####*..........+####*",
        "+####*..........+####*",
        "+####*..........+####+",
        ".+###*..........+###+.",
        "..+++-..........-+++..",
    ],
}

LAYOUT: list[tuple[str, int, int]] = [
    ("C", 0, 0),
    ("C", 0, 1),
    ("P", 1, 0),
    ("M", 1, 1),
]
GLYPH_SIZE = 22
MARGIN = 6
GRID_GAP = VIEWBOX - 2 * GLYPH_SIZE - 2 * MARGIN  # 8

LETTER_FILL = "#ffffff"
# Native render (64) plus clean integer upscales only.
# A downscaled or fractionally-scaled size cannot preserve the pixel matrix.
PNG_SIZES = [64, 128, 192, 256, 512]


def tile_rects() -> list[str]:
    rects: list[str] = []
    for y in range(VIEWBOX):
        for x in range(VIEWBOX):
            if (x, y) in CORNER_CUTS:
                continue
            if (x, y) in BORDER_CELLS:
                color = BORDER_COLOR
                opacity = ""
            elif (x, y) in CORNER_TRANSITIONS:
                color = shade_for(x, y)
                opacity = ' fill-opacity="0.5"'
            else:
                color = shade_for(x, y)
                opacity = ""
            rects.append(
                f'<rect x="{x}" y="{y}" width="{PIXEL}" height="{PIXEL}" fill="{color}"{opacity} />'
            )
    return rects


def letter_rects(glyphs: dict[str, list[str]]) -> list[str]:
    rects: list[str] = []
    for letter, row, col in LAYOUT:
        ox = MARGIN + col * (GLYPH_SIZE + GRID_GAP)
        oy = MARGIN + row * (GLYPH_SIZE + GRID_GAP)
        for r, pattern in enumerate(glyphs[letter]):
            for c, ch in enumerate(pattern):
                if ch == "#":
                    opacity = ""
                elif ch == "*":
                    opacity = ' fill-opacity="0.75"'
                elif ch == "+":
                    opacity = ' fill-opacity="0.5"'
                elif ch == "-":
                    opacity = ' fill-opacity="0.25"'
                else:
                    continue
                rects.append(
                    f'<rect x="{ox + c}" y="{oy + r}" width="{PIXEL}" height="{PIXEL}"{opacity} />'
                )
    return rects


def build_svg(glyphs: dict[str, list[str]]) -> str:
    tile = "\n\t".join(tile_rects())
    letters = "\n\t\t".join(letter_rects(glyphs))
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {VIEWBOX} {VIEWBOX}" '
        f'role="img" aria-label="ccpm" shape-rendering="crispEdges">\n'
        f'\t{tile}\n'
        f'\t<g fill="{LETTER_FILL}">\n'
        f'\t\t{letters}\n'
        f'\t</g>\n'
        f'</svg>\n'
    )


def render_at(svg: str, size: int) -> Image.Image:
    """Render the SVG to a target PNG size.

    With ANTIALIAS on, resvg rasterizes at NATIVE * SUPERSAMPLE and PIL
    Lanczos downsamples to NATIVE so color transitions pick up a soft band.
    With ANTIALIAS off, resvg rasterizes directly at NATIVE for raw pixels.
    The NATIVE-sized image then nearest-neighbor scales to `size`.
    """
    if ANTIALIAS:
        super_size = NATIVE * SUPERSAMPLE
        raw = resvg_py.svg_to_bytes(svg_string=svg, width=super_size, height=super_size)
        img = Image.open(io.BytesIO(bytes(raw))).convert("RGBA")
        img = img.resize((NATIVE, NATIVE), Image.Resampling.LANCZOS)
    else:
        raw = resvg_py.svg_to_bytes(svg_string=svg, width=NATIVE, height=NATIVE)
        img = Image.open(io.BytesIO(bytes(raw))).convert("RGBA")
    if size != NATIVE:
        img = img.resize((size, size), Image.Resampling.NEAREST)
    return img


def main() -> None:
    svg = build_svg(GLYPHS)
    for target in (
        REPO_ROOT / "favicon.svg",
        REPO_ROOT / "typescript" / "apps" / "ccpkg-web" / "static" / "favicon.svg",
    ):
        target.write_text(svg, encoding="utf-8")
        print(f"svg  {target.relative_to(REPO_ROOT)}")

    icons_dirs = [
        REPO_ROOT / "icons",
        REPO_ROOT / "typescript" / "apps" / "ccpkg-web" / "static" / "icons",
    ]
    keep = {f"favicon-{s}.png" for s in PNG_SIZES}
    for d in icons_dirs:
        d.mkdir(parents=True, exist_ok=True)
        for stale in d.glob("favicon-*.png"):
            if stale.name not in keep:
                stale.unlink()
    for size in PNG_SIZES:
        img = render_at(svg, size)
        for d in icons_dirs:
            out = d / f"favicon-{size}.png"
            img.save(out)
            print(f"png  {out.relative_to(REPO_ROOT)} ({size}x{size})")


if __name__ == "__main__":
    main()
