"""Листы источников из больших картинок `assets/instruments/`.

Запуск из `pixel_orchestra/`: python tools/instruments.py
Пишет `assets/sources/classic.png` (кадр 32), `painted.png` (кадр 64) и `icons.png` (значки 16 для
интерфейса, в один ряд), они вшиваются при сборке.
Ряд на источник: покой, звучит, тень. Порядок рядов — `ICONS` в `src/art/sources.rs` и начало `Icon` в `icons.rs`.
"""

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
        for column, frame in enumerate(frames):
            result.paste(frame, (column * side, row * side))
    return result


if __name__ == "__main__":
    import os

    os.makedirs("assets/sources", exist_ok=True)
    sheet(1).save("assets/sources/classic.png", optimize=True)
    sheet(2).save("assets/sources/painted.png", optimize=True)
    icons().save("assets/sources/icons.png", optimize=True)
