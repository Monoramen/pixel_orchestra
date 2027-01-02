"""Листы растений из сцены Blender. Запускает его тест `export_ramon_plants`: он читает `plants.ron`.

python plants.py сцена папка масштаб x y z лист:сторона:низ:номер:коллекция …
Пишет `папка/лист.png`: колонка на растение, ряды — ствол, тонкие ветки, листва, цветы, плоды. Контур, желтизну и
листопад добавляет игра (`art/models.rs`). Рендер лежит в `target/ramon-plants` и повторяется, только если
сменились сцена, скрипт или камера.
"""
import hashlib
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

HERE = Path(__file__).resolve().parent
RAW = HERE.parents[1] / "target/ramon-plants"
# Поле вокруг кадра в рендере, то же, что в layers.py.
MARGIN = 1.5
# Слой: какую долю точки он должен закрыть, чтобы занять её, и сколько в нём цветов.
# Прутья и лепестки тоньше точки, поэтому им хватает меньшей доли. Дальше контраст и важность оттенка.
LAYERS = {
    "wood": (.4, 7, 1.1, 1.6), "twig": (.5, 4, 1, 1.6), "leaf": (.3, 8, 1.3, 1.6),
    "bloom": (.36, 7, 1.3, 2.6), "fruit": (.36, 3, 1, 1.6),
}
# Яркие цвета — для предметов и интерфейса, камень и вода растениям тоже не нужны.
NATURE = "zKBbtSs0TVWXбвгджзийлпфцчfшщъыьэZ%&юяЭ[]{}|qxiaw"
BRIGHT = "zBbSsZ%&юяЭ{}|laiwrRyYpPv"
# Три процесса по четыре потока: Blender читает сцену несколько секунд, больше процессов не быстрее.
WORKERS, THREADS = 3, 4


def palette(symbols):
    text = (HERE.parents[1] / "src/art/palette.rs").read_text(encoding="utf8")
    colors = dict(re.findall(r"\('(.)', 0x([0-9a-f]{6})\)", text))
    return np.array([list(bytes.fromhex(colors[symbol])) for symbol in symbols], np.uint8)


def oklab(rgb):
    """Цвета, расстояние между которыми похоже на то, что видит глаз."""
    part = np.asarray(rgb, float) / 255
    light = np.where(part <= .04045, part / 12.92, ((part + .055) / 1.055) ** 2.4)
    cones = light @ np.array([[.4122, .2119, .0883], [.5363, .6807, .2817], [.0515, .1074, .6300]])
    return np.cbrt(cones) @ np.array([[.2105, 1.9780, .0259], [.7936, -2.4286, .7828],
                                      [-.0041, .4506, -.8087]])


def nearest(rgb, colors, count, contrast, hue):
    """Ближайшие цвета палитры, но не больше `count`: редкие оттенки рябили бы."""
    dots = oklab(rgb)
    # В точке игры смешаны и освещённый лист, и тень под ним: возвращаем им разницу.
    dots[:, 0] += (dots[:, 0] - np.median(dots[:, 0])) * (contrast - 1)
    known = oklab(colors)
    # Оттенок в `hue` раз важнее светлоты: иначе тень листвы уходит в серое, а розовый в белое.
    weight = np.array([1, hue, hue])
    away = (((dots[:, None] - known[None]) * weight) ** 2).sum(2)
    used = np.bincount(away.argmin(1), minlength=len(colors))
    keep = np.argsort(-used, kind="stable")[:count]
    return colors[keep[away[:, keep].argmin(1)]]


def small(raw, scale, side, layer):
    """Слой в точках игры: какие точки он занимает и какого они цвета."""
    size = (raw.width // scale, raw.height // scale)
    picture = raw.convert("RGBa").resize(size, Image.Resampling.BOX).convert("RGBA")
    # Кусты вдвое мельче деревьев: прутья у них тоньше, а цветки без резкости слились бы.
    is_shrub = side < 100
    cover = {(True, "twig"): .27, (False, "bloom"): .14}.get((is_shrub, layer), LAYERS[layer][0])
    if side == 16:
        cover = .14
    mask = np.asarray(picture.getchannel("A")) >= cover * 255
    # Края размывались бы в чёрное: под прозрачным кладём средний цвет слоя.
    rgb = np.asarray(picture.convert("RGB")).copy()
    if mask.any():
        rgb[~mask] = rgb[mask].mean(0)
    sharp = ImageFilter.UnsharpMask(radius=1, percent=300 if is_shrub and layer == "bloom" else 60, threshold=0)
    return mask, np.asarray(Image.fromarray(rgb).filter(sharp))


def framed(name, layers, side, floor):
    """Вырезает кадр игры. Самая нижняя точка растения стоит на ряду `floor`."""
    rows, columns = np.nonzero(np.any([mask for mask, _ in layers.values()], 0))
    if not len(rows):
        raise ValueError(f"{name}: пустая модель")
    wide = len(next(iter(layers.values()))[0])
    left, top = (wide - side) // 2, rows.max() - floor
    # По точке с каждой стороны остаётся контуру и ещё одна пустая.
    if (rows.min() - top < 2 or columns.min() - left < 2 or columns.max() - left > side - 3
            or rows.max() == wide - 1):
        raise ValueError(f"{name} не помещается: ряды {rows.min()-top}..{floor}, "
                         f"колонки {columns.min()-left}..{columns.max()-left} из {side}")
    pad = max(0, -top)
    top += pad
    return {
        layer: tuple(np.pad(dots, ((pad, 0), (0, 0)) + ((0, 0),) * (dots.ndim - 2))
                     [top:top+side, left:left+side] for dots in pair)
        for layer, pair in layers.items()
    }


def kind(model):
    """Порода: молодое дерево красится теми же цветами, что и взрослое."""
    return " ".join(word for word in model.split(" • ")[-1].split() if not word.startswith("молод"))


def sheet(name, jobs, scale):
    """Лист: колонка на растение, ряд на слой."""
    side = int(jobs[0][1])
    cells, kinds = {}, {}
    for _, _, floor, index, model in jobs:
        layers = {}
        for layer in LAYERS:
            file = RAW / f"{name}-{index}-{layer}.png"
            if file.exists():
                with Image.open(file) as raw:
                    layers[layer] = small(raw.convert("RGBA"), scale, side, layer)
        cells[int(index)] = framed(f"{name}-{index}", layers, side, int(floor))
        kinds.setdefault(kind(model), []).append(int(index))
    picture = np.zeros((side * len(LAYERS), side * len(jobs), 4), np.uint8)
    for indices in kinds.values():
        for row, (layer, (_, *look)) in enumerate(LAYERS.items()):
            own = [(index, *cells[index][layer]) for index in indices if layer in cells[index]]
            if not any(mask.any() for _, mask, _ in own):
                continue
            colors = palette("01234" if name == "grass" else BRIGHT if layer in ("bloom", "fruit") else NATURE)
            dots = nearest(np.concatenate([rgb[mask] for _, mask, rgb in own]),
                           colors, *look)
            for index, mask, _ in own:
                place = picture[row*side:(row+1)*side, index*side:(index+1)*side]
                place[mask, :3], dots = dots[:mask.sum()], dots[mask.sum():]
                place[mask, 3] = 255
    return Image.fromarray(picture)


def render(scene, scale, camera, jobs):
    blender = os.environ.get("BLENDER") or shutil.which("blender") or (
        r"C:\Program Files\Blender Foundation\Blender 5.0\blender.exe"
    )
    RAW.mkdir(parents=True, exist_ok=True)
    digest = hashlib.sha256()
    for file in (scene, HERE / "layers.py"):
        digest.update(Path(file).read_bytes())
    digest.update(str((Path(blender).stat().st_mtime_ns, scale, camera)).encode())
    pending = []
    for name, side, model in jobs:
        key = hashlib.sha256(digest.digest() + f"{side}:{model}".encode()).hexdigest()
        stamp = RAW / f"{name}.sha256"
        if not stamp.exists() or stamp.read_text() != key:
            stamp.unlink(missing_ok=True)
            for old in RAW.glob(f"{name}-*.png"):
                old.unlink()
            pending.append((f"{name}:{side}:{model}", stamp, key))
    start = time.monotonic()
    running = []
    for index in range(min(WORKERS, len(pending))):
        part = [job for job, _, _ in pending[index::WORKERS]]
        with open(RAW / f"blender-{index}.log", "w", encoding="utf8") as log:
            running.append(subprocess.Popen(
                [blender, "-b", "--factory-startup", scene, "--python-exit-code", "1",
                 "-P", HERE / "layers.py", "--", RAW, str(scale), str(THREADS), *camera, *part],
                stdout=log, stderr=log))
    if any([process.wait() for process in running]):
        raise SystemExit(f"Blender не справился, подробности в {RAW}/blender-*.log")
    for _, stamp, key in pending:
        stamp.write_text(key)
    print(f"Blender: {len(pending)} из {len(jobs)} растений за {time.monotonic()-start:.0f} с")


def main(scene, folder, scale, x, y, z, *jobs):
    scale = int(scale)
    jobs = [job.split(":", 4) for job in jobs]
    render(scene, scale, (x, y, z),
           [(f"{sheet}-{index}", side, model) for sheet, side, _, index, model in jobs])
    Path(folder).mkdir(parents=True, exist_ok=True)
    for name in dict.fromkeys(job[0] for job in jobs):
        own = [job for job in jobs if job[0] == name]
        sheet(name, own, scale).save(Path(folder) / f"{name}.png", optimize=True)


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf8")
    sys.stderr.reconfigure(encoding="utf8")
    main(*sys.argv[1:])
