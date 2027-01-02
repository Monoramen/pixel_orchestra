"""Герой из немногих многоугольников: простая сетка по силуэту, а складки и лицо рисует картинка.

Картинка — развёртка героя в T-позе с четырёх сторон (sheets/*.png). Точки сетки заданы в её же точках:
`x` от середины тела влево от героя, `d` вперёд, `y` сверху вниз по картинке. Сцены здесь нет.
"""
from pathlib import Path

import numpy as np
from mathutils import Vector as V

from heroine import smooth
from mannequin import BONES

# Точек развёртки в одной точке плана.
SCALE = 14.3
FRONT, RIGHT, BACK, LEFT = range(4)
SHEETS = Path(__file__).with_name("sheets")


def ramp(value, low, high):
    return smooth((value - low) / (high - low))


def blend(*pairs):
    """Складывает веса: `(кость, доля)`, нулевые отбрасывает."""
    out = {}
    for bone, share in pairs:
        if share > 1e-4:
            out[bone] = out.get(bone, 0) + share
    return out


def along_spine(z):
    chain = ["Hips", "Spine", "Spine1", "Spine2"]
    for low, high in zip(chain, chain[1:]):
        middle = BONES[high][1].z
        if z <= middle + .8:
            t = ramp(z, middle - .8, middle + .8)
            return [(low, 1 - t), (high, t)]
    return [("Spine2", 1)]


def mirrored(x, *rest):
    return (-x, *rest)


class Sheet:
    """Развёртка: строка под подошвами и середины тела на видах спереди, справа, сзади и слева."""

    def __init__(self, name, ground, middles, layers):
        self.name, self.ground, self.middles, self.layers = name, ground, middles, layers

    def place(self, x, d, y):
        return V((x / SCALE, .1 - d / SCALE, (self.ground - y) / SCALE))

    def spot(self, view, x, d, y):
        """Где эта точка видна на развёртке."""
        across = (x, d, -x, -d)[view]
        return self.middles[view] + across, y

    def atlas(self, read):
        """Слои один под другим. В слое остаётся только своя вещь, вокруг неё — её же крайний цвет."""
        picture = read(SHEETS / f"{self.name}.png")
        height, width = picture.shape[:2]
        back = np.median(picture[:5].reshape(-1, 3), 0)
        pale = np.abs(picture.astype(int) - back).sum(2) <= 70
        # Фон — светлое, до чего можно дойти от края: шнурки и подошвы тоже светлые, но они внутри.
        empty, count = np.zeros_like(pale), -1
        empty[0], empty[:, 0], empty[:, -1] = pale[0], pale[:, 0], pale[:, -1]
        while count != (count := empty.sum()):
            for _ in range(20):
                empty[1:] |= empty[:-1]
                empty[:-1] |= empty[1:]
                empty[:, 1:] |= empty[:, :-1]
                empty[:, :-1] |= empty[:, 1:]
                empty &= pale
        figure = ~empty
        # Чёрный контур рисунка на сетке лёг бы полосой вдоль шва.
        for _ in range(2):
            inner = figure.copy()
            inner[1:] &= figure[:-1]
            inner[:-1] &= figure[1:]
            inner[:, 1:] &= figure[:, :-1]
            inner[:, :-1] &= figure[:, 1:]
            figure = inner
        return np.concatenate([spread(picture, figure & self.mask(keep, drop, height, width)) for keep, drop in self.layers.values()])

    @staticmethod
    def mask(keep, drop, height, width):
        ys, xs = np.mgrid[:height, :width]
        whole = lambda shapes: np.any([inside(shape, xs, ys) for shape in shapes], axis=0) if shapes else np.zeros((height, width), bool)
        return whole(keep) & ~whole(drop)


def inside(shape, xs, ys):
    """Прямоугольник `(x0, y0, x1, y1)` или многоугольник из точек."""
    if not isinstance(shape[0], tuple):
        x0, y0, x1, y1 = shape
        return (xs >= x0) & (xs <= x1) & (ys >= y0) & (ys <= y1)
    out = np.zeros(xs.shape, bool)
    for (ax, ay), (bx, by) in zip(shape, (*shape[1:], shape[0])):
        if ay != by:
            out ^= ((ay > ys) != (by > ys)) & (xs < (bx - ax) * (ys - ay) / (by - ay) + ax)
    return out


def spread(picture, mask):
    """Заливает всё вне маски цветом ближайшей её точки. Виды между собой не смешиваются."""
    height, width = mask.shape
    ys, xs = np.mgrid[:height, :width]
    near = np.where(mask[..., None], np.stack([ys, xs], 2), -10 ** 4)
    step = 512
    while step:
        for dy, dx in ((-step, 0), (step, 0), (0, -step), (0, step), (-step, -step), (step, step), (-step, step), (step, -step)):
            moved = np.full_like(near, -10 ** 4)
            a, b = slice(max(0, dy), height + min(0, dy)), slice(max(0, -dy), height + min(0, -dy))
            c, d = slice(max(0, dx), width + min(0, dx)), slice(max(0, -dx), width + min(0, -dx))
            if a.start >= a.stop or c.start >= c.stop:
                continue
            moved[a, c] = near[b, d]
            far = lambda at: (at[..., 0] - ys) ** 2 + (at[..., 1] - xs) ** 2
            near = np.where((far(moved) < far(near))[..., None], moved, near)
        step //= 2
    near = near.clip(0, [height - 1, width - 1])
    return picture[near[..., 0], near[..., 1]]


class Model:
    """Вещи героя. У каждой свои точки, грани, места граней на развёртке и веса костей."""

    def __init__(self, sheet):
        self.sheet, self.things = sheet, {}

    def skin(self, thing, rings, layer, weight, views=(FRONT, RIGHT, BACK, LEFT), closed=True, caps=(True, True),
             spot=None, warp=None):
        """Поверхность по кольцам точек `(x, d, y)`. Вид развёртки каждая грань выбирает по своей нормали,
        `spot` — вместо этого один цвет из точки развёртки, `warp` двигает точки после раскройки."""
        points = [p for ring in rings for p in ring]
        size, faces, inner = len(rings[0]), [], []
        places = [self.sheet.place(*p) for p in points]
        center = [sum((places[r * size + i] for i in range(size)), V((0, 0, 0))) / size for r in range(len(rings))]
        for r in range(len(rings) - 1):
            for i in range(size if closed else size - 1):
                a, b = r * size + i, r * size + (i + 1) % size
                faces.append([a, b, b + size, a + size])
                inner.append((center[r] + center[r + 1]) / 2)
        for cap, r in zip(caps, (0, len(rings) - 1)):
            if cap:
                ring = [r * size + i for i in range(size)]
                faces.append(ring[::-1] if r == 0 else ring)
                inner.append(center[1] if r == 0 else center[r - 1])
        normals = []
        for face in faces:
            n = V((0, 0, 0))
            for a, b in zip(face, (*face[1:], face[0])):
                n += places[a].cross(places[b])
            normals.append(n.normalized() if n.length > 1e-9 else n)
        middles = [sum((places[i] for i in face), V((0, 0, 0))) / len(face) for face in faces]
        if sum(n.dot(m - c) for n, m, c in zip(normals, middles, inner)) < 0:
            faces, normals = [face[::-1] for face in faces], [-n for n in normals]
        rows = list(self.sheet.layers)
        uvs = []
        for face, n in zip(faces, normals):
            view = max(views, key=lambda v: (-n.y, -n.x, n.y, n.x)[v])
            for i in face:
                x, y = spot or self.sheet.spot(view, *points[i])
                uvs.append((x, y, rows.index(layer)))
        if warp:
            places = [warp(p) for p in places]
        self.things.setdefault(thing, []).append((places, faces, uvs, weight if callable(weight) else lambda p: {weight: 1}))

    def count(self):
        """Сколько в модели треугольников."""
        return sum(len(face) - 2 for parts in self.things.values() for _, faces, *_ in parts for face in faces)
