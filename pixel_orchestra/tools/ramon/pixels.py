"""Привязка по нижней точке после удаления прозрачных полей."""
from PIL import Image, ImageFilter

# Сторона кадра, нижняя строка, максимальные ширина и высота без обводки.
FRAMES = {
    "oak": (112, 107, 100, 101),
    "bush": (48, 44, 32, 25),
    "rock": (48, 46, 22, 14),
    "fence": (48, 46, 40, 42),
}


def sprite(raw, kind, palette, method):
    side, floor, width, height = FRAMES[kind]
    bounds = raw.getbbox()
    if not bounds or min(bounds[:2]) < 1 or max(bounds[2:]) >= raw.width:
        raise ValueError(f"{kind}: пустой или обрезанный рендер {bounds}")
    crop = raw.crop(bounds)
    scale = min(width / crop.width, height / crop.height)
    if kind == "fence":
        scale = 52 / raw.width  # две секции по 16 точек плана
    small = crop.resize(tuple(round(n * scale) for n in crop.size), method)
    bounds = small.getchannel("A").point(lambda a: 255 if a >= 125 else 0).getbbox()
    if not bounds:
        raise ValueError(f"{kind}: пропал силуэт")
    small = small.crop(bounds)
    if kind == "oak":
        # grand::top проверяет три центральных столбца вместе с контуром.
        mid = side // 2 - (side - small.width) // 2
        mask = small.getchannel("A").point(lambda a: 255 if a >= 125 else 0)
        crown = mask.crop((mid - 2, 0, mid + 3, small.height)).getbbox()
        if not crown:
            raise ValueError("Дуб без центральной кроны")
        above = crown[1]
        small = small.resize((small.width, height + above), Image.Resampling.NEAREST)
    result = Image.new("RGBA", (side, side))
    left = (side - small.width) // 2
    top = floor - small.height
    if left < 2 or top < 2:
        raise ValueError(f"{kind}: нет поля для контура")
    for y in range(small.height):
        for x in range(small.width):
            r, g, b, alpha = small.getpixel((x, y))
            if alpha < 125:
                continue
            if kind == "rock":
                ramp, value = "zqxia", g / 176
            elif g > r and kind != "fence":
                ramp, value = "0TбVвWгX", (g - 29) / 113
            else:
                ramp, value = "zBbtS", (r - 8) / (111 if kind == "oak" else 150)
            key = ramp[round(max(0, min(1, value)) * (len(ramp) - 1))]
            result.putpixel((left + x, top + y), palette[key])
    mask = result.getchannel("A")
    border = Image.new("RGBA", result.size, palette["k"])
    border.putalpha(mask.filter(ImageFilter.MaxFilter(3)))
    border.alpha_composite(result)
    x0, y0, x1, y1 = border.getbbox()
    if not (0 < x0 < side//2 < x1 < side and 0 < y0 < y1 == floor+1 < side):
        raise ValueError(f"{kind}: неверная привязка {border.getbbox()}")
    return border
