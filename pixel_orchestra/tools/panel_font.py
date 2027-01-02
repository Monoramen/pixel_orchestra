"""Маски букв грувбокса: сначала слова, потом числа.
Запуск: python tools/panel_font.py RobotoCondensed.ttf IBMPlexMono-Medium.ttf
"""

import sys
from pathlib import Path

from letters import masks

TARGET = Path(__file__).parent.parent / "assets" / "fonts" / "panel.bin"
# Кегль в пикселях, когда в точке интерфейса от одного до четырёх пикселей экрана.
SIZES = (6, 12, 17, 23)

if __name__ == "__main__":
    TARGET.write_bytes(b"".join(masks(path, size) for path in sys.argv[1:3] for size in SIZES))
