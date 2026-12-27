"""Открытки для выбора локации: `assets/places/*.png` из кадров игры.

Сначала нарисовать кадры, потом собрать открытки, из `pixel_orchestra/`:

    cargo test save_ramon_pictures -- --ignored
    python tools/place_previews.py
"""

from pathlib import Path

from PIL import Image

ROOT = Path(__file__).parent.parent
# Как `PICTURE` в `src/places/layout.rs`.
SIZE = (144, 72)
COLORS = 48
# Открытка, кадр и какая его часть на ней.
PLACES = {"ramon": ("target/ramon/palace.ppm", (300, 0, 1620, 660))}

for name, (frame, area) in PLACES.items():
    picture = Image.open(ROOT / frame).crop(area).resize(SIZE, Image.LANCZOS)
    picture = picture.quantize(COLORS, dither=Image.Dither.NONE).convert("RGBA")
    picture.save(ROOT / f"assets/places/{name}.png")
