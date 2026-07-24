#!/usr/bin/env python3
"""Generate the Warren app icon set from a single programmatic source.

No system dependencies beyond Pillow (`pip install pillow`) — the mark is drawn
geometrically rather than rasterized from SVG, so this runs the same on any OS
and in CI without librsvg/imagemagick/icnsutils.

Outputs (under crates/warren-ui/assets/icons/):
  - icon-<size>.png   raster set (used by Linux .desktop / cargo-packager)
  - icon.ico          Windows bundle icon
  - icon.icns         macOS bundle icon

Re-run after editing the design constants below: `python3 scripts/gen-icons.py`.
"""

from __future__ import annotations

import os

from PIL import Image, ImageDraw

# ── Design ──────────────────────────────────────────────────────────────────
# Master canvas; every export downsamples from this for crisp edges.
MASTER = 1024
BG = (30, 35, 48, 255)        # deep slate rounded-square
FG = (217, 119, 87, 255)      # warm orange — matches the in-app brand color
CORNER = 0.22                 # rounded-square radius as a fraction of the side
STROKE = 0.105                # W stroke width as a fraction of the side

# PNG raster sizes + the members baked into the .ico / .icns containers.
PNG_SIZES = [16, 32, 64, 128, 256, 512, 1024]
ICO_SIZES = [16, 24, 32, 48, 64, 128, 256]
ICNS_SIZES = [16, 32, 64, 128, 256, 512, 1024]

OUT_DIR = os.path.join(
    os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
    "crates", "warren-ui", "assets", "icons",
)


def _round_join(draw: ImageDraw.ImageDraw, pt, r, fill):
    draw.ellipse([pt[0] - r, pt[1] - r, pt[0] + r, pt[1] + r], fill=fill)


def render_master() -> Image.Image:
    """Draw the icon at MASTER resolution with a bold round-jointed 'W'."""
    img = Image.new("RGBA", (MASTER, MASTER), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)

    radius = int(MASTER * CORNER)
    d.rounded_rectangle([0, 0, MASTER - 1, MASTER - 1], radius=radius, fill=BG)

    w = int(MASTER * STROKE)
    half = w // 2
    # Classic W: five vertices across a centered box.
    pts = [
        (0.25 * MASTER, 0.32 * MASTER),
        (0.385 * MASTER, 0.70 * MASTER),
        (0.50 * MASTER, 0.46 * MASTER),
        (0.615 * MASTER, 0.70 * MASTER),
        (0.75 * MASTER, 0.32 * MASTER),
    ]
    pts = [(int(x), int(y)) for x, y in pts]
    d.line(pts, fill=FG, width=w, joint="curve")
    # Round the open end-caps (joint="curve" only rounds interior joins).
    for end in (pts[0], pts[-1]):
        _round_join(d, end, half, FG)
    return img


def main() -> None:
    os.makedirs(OUT_DIR, exist_ok=True)
    master = render_master()

    def scaled(size: int) -> Image.Image:
        return master.resize((size, size), Image.LANCZOS)

    for size in PNG_SIZES:
        path = os.path.join(OUT_DIR, f"icon-{size}.png")
        scaled(size).save(path)
        print(f"wrote {path}")

    ico_path = os.path.join(OUT_DIR, "icon.ico")
    scaled(256).save(ico_path, sizes=[(s, s) for s in ICO_SIZES])
    print(f"wrote {ico_path}")

    icns_path = os.path.join(OUT_DIR, "icon.icns")
    # Pillow derives the icns members from the supplied image; cap at 1024.
    scaled(1024).save(icns_path)
    print(f"wrote {icns_path}")


if __name__ == "__main__":
    main()
