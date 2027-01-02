"""Листы источников из больших картинок `assets/instruments/`.

Запуск из `pixel_orchestra/`: python tools/instruments.py
В игру вшиваются `assets/sources/classic.png` (кадр 32) и `painted.png` (кадр 64).
`icons.png` остаётся для сравнения. Значки интерфейса рисуются в src/art/icons/instruments.rs.
Ряд на источник: покой, звучит, тень. Порядок рядов — `ICONS` в `src/art/sources.rs` и начало `Icon` в `icons.rs`.
"""

import re
from collections import Counter
from pathlib import Path

from PIL import Image, ImageDraw, ImageEnhance, ImageFilter

SIDE = 32  # кадр в точках мира
POINT = 14  # пикселей картинки на точку мира: гитара выходит ростом чуть ниже героя

# Картинка и поправка к общему масштабу. Порядок — как `ICONS` в `sources.rs`.
ROWS = [
    ("kick", 1.0),
    ("crash", 0.9),  # крэш
    ("snare", 1.0),
    ("cowbell", 0.7),  # ковбелл маленький
    ("hi_hat", 1.0),
    ("ride", 0.9),
    ("bass", 1.0),
    ("analog_synth", 1.0),  # басовый синтезатор
    ("digital_synth", 1.0),  # синтезатор
    ("electric_guitar", 1.0),
]

ICON = 16  # сторона значка в интерфейсе

SHADOW = (26, 20, 40, 255)
MOST_COLORS = 16  # красок на предмет, вместе с покоем и звучанием


def read_palette():
    """Краски игры из `src/art/palette.rs`."""
    text = Path("src/art/palette.rs").read_text(encoding="utf8")
    found = re.findall(r"^    \('.+', 0x([0-9a-f]{6})\),", text, re.M)
    return [tuple(bytes.fromhex(color)) for color in found]


PALETTE = read_palette()


def lab(color):
    """Oklab: в нём расстояние похоже на то, что видит глаз."""
    line = [(part / 255) ** 2.2 for part in color]
    red, green, blue = line
    long = (0.4122 * red + 0.5363 * green + 0.0515 * blue) ** (1 / 3)
    middle = (0.2119 * red + 0.6807 * green + 0.1074 * blue) ** (1 / 3)
    short = (0.0883 * red + 0.2817 * green + 0.63 * blue) ** (1 / 3)
    return (
        0.2105 * long + 0.7936 * middle - 0.0041 * short,
        1.978 * long - 2.4286 * middle + 0.4506 * short,
        0.0259 * long + 0.7828 * middle - 0.8087 * short,
    )


def away(one, other):
    """Насколько цвета непохожи. Оттенок важнее светлоты: красная гитара остаётся красной."""
    light, green, blue = ((a - b) ** 2 for a, b in zip(lab(one), lab(other)))
    return light + 4 * (green + blue)


def repaint(frames):
    """Переводит кадры одного предмета в несколько красок палитры, общих для них."""
    dots = Counter(dot[:3] for frame in frames for dot in frame.getdata() if dot[3])
    far = {dot: [away(dot, color) for color in PALETTE] for dot in dots}
    # Берём краску, которая сильнее прочих приближает рисунок к исходному.
    chosen, best = [], {dot: float("inf") for dot in dots}
    for _ in range(MOST_COLORS):
        gain = [
            sum(count * max(0, min(best[dot], 1e6) - far[dot][index]) for dot, count in dots.items())
            for index in range(len(PALETTE))
        ]
        index = max(range(len(PALETTE)), key=gain.__getitem__)
        if gain[index] <= 0:
            break
        chosen.append(index)
        best = {dot: min(best[dot], far[dot][index]) for dot in dots}
    near = {dot: PALETTE[min(chosen, key=far[dot].__getitem__)] for dot in dots}
    for frame in frames:
        frame.putdata([(*near[dot[:3]], 255) if dot[3] else (0, 0, 0, 0) for dot in frame.getdata()])


def small(picture, scale, detail):
    """Уменьшает картинку с учётом прозрачности и возвращает чёткий край."""
    width = max(1, round(picture.width * scale / POINT * detail))
    height = max(1, round(picture.height * scale / POINT * detail))
    result = picture.convert("RGBa").resize((width, height), Image.BOX).convert("RGBA")
    alpha = result.getchannel("A").point(lambda value: 255 if value >= 110 else 0)
    color = result.convert("RGB").filter(ImageFilter.UnsharpMask(radius=1, percent=70))
    color = ImageEnhance.Color(color).enhance(1.1)
    color.putalpha(alpha)
    return color


def framed(picture, side, lift=0):
    """Ставит рисунок на нижний край кадра посередине."""
    frame = Image.new("RGBA", (side, side))
    frame.paste(picture, ((side - picture.width) // 2, side - picture.height - lift))
    return frame


def singing(picture, detail):
    """Звучит: тянется вверх на точку и светлеет."""
    stretched = picture.resize((picture.width, picture.height + detail), Image.NEAREST)
    color = ImageEnhance.Brightness(stretched.convert("RGB")).enhance(1.18)
    color.putalpha(stretched.getchannel("A"))
    return color


def shadow(width, detail):
    """Овал у подошвы, сдвинут от света вправо."""
    side = SIDE * detail
    frame = Image.new("RGBA", (side, side))
    center = side / 2 + 2 * detail
    half = width * 0.55
    box = (center - half, side - 6 * detail, center + half, side - 1)
    ImageDraw.Draw(frame).ellipse(box, fill=SHADOW)
    return frame


def cut_out(name):
    """Картинка инструмента без пустых полей."""
    source = Image.open(f"assets/instruments/{name}.png").convert("RGBA")
    solid = source.getchannel("A").point(lambda value: 255 if value >= 128 else 0)
    return source.crop(solid.getbbox())


def icon(name):
    """Значок занимает весь квадрат: в интерфейсе важен рисунок, а не настоящий размер."""
    picture = cut_out(name)
    scale = ICON / max(picture.size)
    size = [max(1, round(side * scale)) for side in picture.size]
    result = picture.convert("RGBa").resize(size, Image.LANCZOS).convert("RGBA")
    alpha = result.getchannel("A").point(lambda value: 255 if value >= 90 else 0)
    color = result.convert("RGB").filter(ImageFilter.UnsharpMask(radius=1, percent=90))
    color = ImageEnhance.Color(color).enhance(1.2)
    color = ImageEnhance.Brightness(color).enhance(1.12)
    color.putalpha(alpha)
    frame = Image.new("RGBA", (ICON, ICON))
    frame.paste(color, ((ICON - color.width) // 2, (ICON - color.height) // 2))
    return frame


def icons():
    result = Image.new("RGBA", (ICON * len(ROWS), ICON))
    for column, (name, _) in enumerate(ROWS):
        result.paste(icon(name), (column * ICON, 0))
    return result


def sheet(detail):
    side = SIDE * detail
    result = Image.new("RGBA", (side * 3, side * len(ROWS)))
    for row, (name, scale) in enumerate(ROWS):
        picture = small(cut_out(name), scale, detail)
        assert picture.width <= side and picture.height + detail <= side, name
        frames = [
            framed(picture, side),
            framed(singing(picture, detail), side),
            shadow(picture.width, detail),
        ]
        repaint(frames[:2])
        for column, frame in enumerate(frames):
            result.paste(frame, (column * side, row * side))
    return result


if __name__ == "__main__":
    import os

    os.makedirs("assets/sources", exist_ok=True)
    sheet(1).save("assets/sources/classic.png", optimize=True)
    sheet(2).save("assets/sources/painted.png", optimize=True)
    icons().save("assets/sources/icons.png", optimize=True)
