"""Маски букв интерфейса.
Запуск: python tools/ui_fonts.py RobotoCondensed.ttf IBMPlexMono-Medium.ttf IBMPlexMono-SemiBold.ttf

Порядок размеров тот же, что у `Face` в `src/ui/mono.rs`: сначала слова, потом те же размеры
для чисел, последними заголовки.
"""

import sys
from pathlib import Path

from letters import masks

TARGET = Path(__file__).parent.parent / "assets" / "fonts" / "ui.bin"
# Кегль в пикселях, когда в точке интерфейса от одного до пяти пикселей экрана.
SMALL = (6, 12, 17, 23, 28)
TEXT = (8, 15, 22, 30, 37)
BIG = (11, 20, 30, 40, 50)
TITLE = (12, 23, 35, 46, 58)

if __name__ == "__main__":
    words, numbers, bold = sys.argv[1:]
    data = b"".join(masks(path, size) for path in (words, numbers) for size in SMALL + TEXT + BIG)
    TARGET.write_bytes(data + b"".join(masks(bold, size) for size in TITLE))
