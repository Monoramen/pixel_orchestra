"""Общее для скриптов шрифтов: маски букв с их ширинами.

Исходники: https://github.com/google/fonts/tree/main/ofl, папки ibmplexmono и robotocondensed.
Названия и фразы пишутся Roboto Condensed, числа и заголовки — IBM Plex Mono.
"""

from PIL import Image, ImageDraw, ImageFont

LETTERS = "".join(map(chr, range(32, 127))) + "".join(map(chr, range(1040, 1104))) + "Ёё—«»"
WEIGHT = 500


def masks(path, size):
    font = ImageFont.truetype(path, size)
    if font.getname()[0] == "Roboto Condensed":
        font.set_variation_by_axes([WEIGHT])
    elif font.getname()[0] != "IBM Plex Mono":
        raise ValueError(font.getname())
    advances = bytes(round(font.getlength(letter)) for letter in LETTERS)
    boxes = [font.getbbox(letter, anchor="ls") for letter in LETTERS]
    # Буква может выйти за свою ширину на точку: маска шире самой широкой.
    width = max(max(advances), max(box[2] for box in boxes))
    top = min(box[1] for box in boxes)
    height = max(box[3] for box in boxes) - top
    cap = -font.getbbox("Н", anchor="ls")[1]
    result = bytearray([width, height, -top, cap])
    result.extend(advances)
    for letter in LETTERS:
        image = Image.new("L", (width, height))
        ImageDraw.Draw(image).text((0, -top), letter, font=font, fill=255, anchor="ls")
        if letter != " " and not image.getbbox():
            raise ValueError(letter)
        result.extend(image.tobytes())
    return bytes(result)
