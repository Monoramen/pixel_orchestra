"""Волшебница: геометрия по облику `Look::WIZARD` и правилам docs/STYLE.md.

Единица — точка плана Ramon, ступни стоят на z = 0, лицо смотрит на -Y.
Сцены здесь нет: её собирает heroine_scene.py.
"""
from math import cos, exp, pi, radians, sin, sqrt, tau
from random import Random

from mathutils import Matrix, Vector as V
from mathutils.bvhtree import BVHTree

UP = V((0, 0, 1))
HEAD = V((0, 0, 22.2))

# Краски из `Dyes::WIZARD`: тень, основа, свет.
COLORS = {
    "Волосы • тень": 0xd45c98, "Волосы": 0xf58cb8, "Волосы • свет": 0xffbcd4,
    "Кожа": 0xf6c39c, "Румянец": 0xf0a08c, "Губы": 0xb96f62,
    "Колпак": 0x3b3249, "Колпак • изнанка": 0x282134, "Колпак • кромка": 0x64587a,
    "Платье": 0xfcd2dc, "Платье • тень": 0xe8a0bc, "Платье • свет": 0xfff2f0,
    "Кушак": 0xd45c98, "Кушак • тень": 0xa83a72,
    "Золото": 0xecbc3e, "Золото • тень": 0xa8741f,
    "Посох": 0xac7c30, "Посох • тень": 0x86561f,
    "Лист": 0x86bb3e, "Лист • тень": 0x4f7f2c,
    "Камень": 0xffd673,
    "Белок": 0xfff4e6, "Радужка": 0x2f7f86, "Радужка • свет": 0x6cb9b4, "Контур": 0x2a1a30,
}


def mix(a, b, t):
    return a + (b - a) * t


def smooth(t):
    t = min(1, max(0, t))
    return t * t * (3 - 2 * t)


def spline(points, count):
    """Кривая Катмулла — Рома через точки; годится и для чисел, и для векторов."""
    ends = [points[0] * 2 - points[1], *points, points[-1] * 2 - points[-2]]
    out = []
    for i in range(count):
        at = i / (count - 1) * (len(points) - 1)
        k = min(int(at), len(points) - 2)
        t = at - k
        a, b, c, d = ends[k:k + 4]
        out.append((b * 2 + (c - a) * t + (a * 2 - b * 5 + c * 4 - d) * (t * t)
                    + (b * 3 - a - c * 3 + d) * (t * t * t)) * .5)
    return out


class Mesh:
    def __init__(self):
        self.vertices, self.faces, self.colors = [], [], []

    def face(self, face, color):
        self.faces.append(face)
        self.colors.append(color)

    def rings(self, rings, color, closed=True, caps=(True, True)):
        """Поверхность по сечениям. `color` — имя или функция от ряда и столбца."""
        start, size = len(self.vertices), len(rings[0])
        paint = color if callable(color) else lambda row, column: color
        for ring in rings:
            self.vertices.extend(ring)
        for row in range(len(rings) - 1):
            for i in range(size if closed else size - 1):
                a, b = start + row * size + i, start + row * size + (i + 1) % size
                self.face([a, b, b + size, a + size], paint(row, i))
        for cap, row in zip(caps, (0, len(rings) - 1)):
            if cap and closed:
                self.vertices.append(sum(rings[row], V((0, 0, 0))) / size)
                center, first = len(self.vertices) - 1, start + row * size
                for i in range(size):
                    edge = [first + (i + 1) % size, first + i]
                    self.face([*(edge if row == 0 else edge[::-1]), center], paint(min(row, len(rings) - 2), i))

    def tube(self, points, sizes, color, sides=12, count=None, flat=1, outward=None, ridge=0):
        """Трубка по кривой. `flat` сплющивает её вдоль направления `outward(точка)`."""
        count = count or len(points) * 5
        path, radii = spline(points, count), spline(sizes, count)
        normal, rings = None, []
        for i, p in enumerate(path):
            along = (path[min(i + 1, count - 1)] - path[max(i - 1, 0)]).normalized()
            want = outward(p) if outward else normal or along.orthogonal()
            normal = (want - along * want.dot(along)).normalized()
            side = along.cross(normal)
            r = max(radii[i], .012)
            ring = []
            for k in range(sides):
                turn = tau * k / sides
                lift = 1 + ridge * max(0, cos(turn)) ** 6
                ring.append(p + side * (r * sin(turn)) + normal * (r * flat * cos(turn) * lift))
            rings.append(ring)
        self.rings(rings, color)

    def ball(self, center, size, color, warp=None, rows=14, sides=20):
        rings = []
        for row in range(1, rows):
            a = pi * row / rows - pi / 2
            ring = []
            for i in range(sides):
                b = tau * i / sides
                d = V((cos(a) * cos(b), cos(a) * sin(b), sin(a)))
                p = V((d.x * size[0], d.y * size[1], d.z * size[2]))
                ring.append(center + (warp(p, d) if warp else p))
            rings.append(ring)
        self.rings(rings, color)


def skull(d, grow=0.0):
    """Точка головы в направлении `d`: круглые щёки, маленький подбородок."""
    low = max(0, -d.z)
    x = d.x * 5.1 * (1 - .34 * low ** 2.1)
    y = d.y * (4.75 if d.y > 0 else 4.45) * (1 - .2 * low ** 2) - .45 * low
    z = d.z * 5.0
    cheek = exp(-((abs(d.x) - .62) ** 2 + (d.z + .3) ** 2) * 9) * max(0, -d.y)
    nose = exp(-(d.x ** 2 * 190 + (d.z + .36) ** 2 * 190)) * max(0, -d.y)
    p = V((x, y - .32 * cheek - .5 * nose, z))
    return HEAD + p + d * grow


class Heroine:
    def __init__(self, seed=7):
        self.rng = Random(seed)
        self.parts = {}

    def part(self, name):
        return self.parts.setdefault(name, Mesh())

    def build(self):
        self.head()
        self.face()
        self.hair()
        self.hat()
        self.dress()
        self.legs()
        for side in (-1, 1):
            self.arm(side)
        self.staff()
        return self.parts

    # Голова

    def head(self):
        mesh = self.part("Голова")
        rows, sides = 64, 96
        rings = []
        for row in range(1, rows):
            a = pi * row / rows - pi / 2
            rings.append([skull(V((cos(a) * cos(tau * i / sides), cos(a) * sin(tau * i / sides), sin(a))))
                          for i in range(sides)])
        mesh.rings(rings, "Кожа")
        self.tree = BVHTree.FromPolygons(mesh.vertices, mesh.faces)
        mesh.tube([V((0, .5, 15.8)), V((0, .35, 17)), V((0, .2, 18.6))], [1.45, 1.2, 1.35], "Кожа", 20)

    def on_face(self, x, z, lift):
        point, normal, _, _ = self.tree.ray_cast(V((x, -30, z)), V((0, 1, 0)))
        return point + normal * lift

    def patch(self, x, z, wide, high, lift, color, shape=None, name="Лицо"):
        """Пятно, лежащее на лице."""
        mesh, sides = self.part(name), 36
        rings = []
        for part in (1, .75, .5, .25, .03):
            ring = []
            for i in range(sides):
                a = tau * i / sides
                dx, dz = cos(a) * wide * part, sin(a) * high * part
                if shape:
                    dx, dz = shape(dx, dz)
                ring.append(self.on_face(x + dx, z + dz, lift - (0 if part < 1 else .035)))
            rings.append(ring)
        mesh.rings(rings, color, caps=(False, True))

    def stroke(self, points, sizes, color, lift=.05):
        path = spline([V(p) for p in points], 16)
        self.part("Лицо").tube([self.on_face(p.x, p.y, lift) for p in path], sizes, color, 8, 24, .5,
                               lambda p: p - HEAD)

    def face(self):
        for s in (-1, 1):
            x, z = 2.02 * s, 21.25
            # Глаз выше своей ширины, сверху его срезает веко.
            lid = lambda dx, dz: (dx, min(dz, 1.22 - .12 * dx * dx))
            self.patch(x, z, 1.1, 1.5, .05, "Белок", lid)
            self.patch(x - .06 * s, z - .05, .86, 1.36, .09, "Радужка", lid)
            self.patch(x - .06 * s, z - .62, .62, .62, .13, "Радужка • свет")
            self.patch(x - .06 * s, z + .12, .46, .72, .17, "Контур")
            self.patch(x - .36, z + .52, .3, .36, .23, "Белок")
            self.patch(x + .3, z - .6, .15, .17, .23, "Белок")
            self.stroke([(x - 1.14 * s, z + .72, 0), (x - .55 * s, z + 1.24, 0), (x + .3 * s, z + 1.32, 0),
                         (x + 1.0 * s, z + .86, 0), (x + 1.5 * s, z + .74, 0)],
                        [.05, .16, .21, .2, .03], "Контур", .12)
            self.stroke([(x - .5 * s, z - 1.5, 0), (x + .2 * s, z - 1.55, 0), (x + .8 * s, z - 1.2, 0)],
                        [.02, .07, .03], "Губы")
            self.stroke([(x - .85 * s, z + 2.12, 0), (x + .1 * s, z + 2.42, 0), (x + 1.1 * s, z + 2.08, 0)],
                        [.05, .15, .04], "Кушак • тень", .08)
            self.patch(2.75 * s, 19.5, .74, .4, .04, "Румянец")
        self.stroke([(-.62, 18.62, 0), (-.3, 18.44, 0), (0, 18.4, 0), (.3, 18.44, 0), (.62, 18.62, 0)],
                    [.05, .1, .11, .1, .05], "Губы")

    # Волосы

    def lock(self, points, width, tone, flat=.42, thin=.55):
        """Прядь: шире посередине, к концу острая, по гребню складка."""
        sizes = [width * k for k in (thin, .9, 1, .82, .45, .03)]
        self.part("Волосы").tube(points, sizes, tone, 12, 30, flat,
                                 lambda p: V((p.x, p.y - .2, .12 * (p.z - HEAD.z) if p.z > HEAD.z else 0)), .25)

    def tone(self):
        return self.rng.choices(["Волосы • тень", "Волосы", "Волосы • свет"], (2, 7, 3))[0]

    def hair(self):
        rand = self.rng.uniform
        # Шапка волос под колпаком; окно для лица остаётся открытым.
        rows, sides, rings = 40, 72, []
        for row in range(rows + 1):
            ring = []
            for i in range(sides):
                b = tau * i / sides
                front = smooth((-sin(b) - .05) / .5)
                bottom = mix(-.72, .42, front)
                h = mix(mix(.6, .86, front), bottom, row / rows)
                flat = sqrt(1 - h * h)
                d = V((flat * cos(b), flat * sin(b), h))
                ring.append(skull(d, mix(.1, .5, front) + .05 * sin(b * 15)))
            rings.append(ring)
        self.part("Волосы").rings(rings, "Волосы • тень", caps=(False, False))
        # Чёлка: прямая, пряди разной длины, посередине просвет.
        for i in range(9):
            a = mix(-1.02, 1.02, i / 8)
            drop = (.19, .03, .08, .0, .13, .02, .06, .03, .2)[i]
            sway = (-.05, .03, -.04, .04, .07, -.03, .05, -.04, .05)[i]
            points = []
            for k in range(6):
                t = k / 5
                h = mix(.84, .25 - drop, t)
                flat = sqrt(1 - h * h)
                b = a * mix(.93, 1, t) + sway * t * t
                points.append(skull(V((sin(b) * flat, -cos(b) * flat, h)), .5 + .22 * sin(t * pi)))
            self.lock(points, 1.08, ("Волосы", "Волосы • свет", "Волосы")[i % 3], .4, .9)
        # Пряди перед плечами обрамляют лицо.
        for s in (-1, 1):
            for x, y, end, width, tone in [(4.95, -1.5, 10.9, .95, "Волосы"), (5.45, -.5, 9.5, 1.2, "Волосы • свет"),
                                           (5.6, .8, 11.6, 1.2, "Волосы")]:
                self.lock([V((x * .86 * s, y * .9, 24.5)), V((x * 1.02 * s, y, 22)), V((x * .98 * s, y - .1, 18.4)),
                           V((x * .84 * s, y - .5, 15)), V((x * .98 * s, y - .2, 12.6)),
                           V(((x * .9 - .7) * s, y - .95, end))], width, tone, .55)
        # Спина: внутренний слой тёмный, верхний набран широкими прядями до пояса.
        for layer, count, far in ((0, 11, 0), (1, 12, .75)):
            for i in range(count):
                a = mix(-1.3, 1.3, i / (count - 1)) + rand(-.03, .03)
                side, back = sin(a), cos(a)
                end = 8.6 + 1.7 * abs(side) ** 2 + rand(-.9, .9) + (1 - layer) * .8
                curl, wave = rand(-1.1, 1.1), rand(-.35, .35)
                self.lock([V((4.5 * side, .8 + 3.3 * back, 23.9)),
                           V(((5.35 + far * .5) * side, .6 + (4.6 + far * .7) * back, 22.2)),
                           V(((5.4 + far * .5) * side + wave, .6 + (4.7 + far) * back, 18.4)),
                           V(((5.2 + far * .5) * side - wave * 1.4, .9 + (4.45 + far + wave * .6) * back, 14.8)),
                           V(((5.5 + far * .6) * side - curl * .45, 1.1 + (4.8 + far) * back, 11.6)),
                           V(((5.2 + far * .5) * side + curl, 1.2 + (5.3 + far) * back, end))],
                          rand(1.0, 1.6), self.tone() if layer else "Волосы • тень", .48)

    # Колпак

    def hat(self):
        mesh, sides = self.part("Колпак"), 72

        def brim(r, lift, b):
            wave = .34 * sin(2 * b + .7) + .16 * sin(3 * b + 2)
            far = (r - 4.9) / 3
            return V((r * cos(b), .25 + r * sin(b) * .96, 25.35 + lift + wave * far - .55 * far + .5 * far ** 3))

        # Поля: сверху ткань, по краю светлый кант, снизу изнанка.
        profile = [(4.5, -.12), (5.6, -.12), (6.5, -.1), (7.3, -.08), (7.7, -.02), (7.82, .1), (7.7, .22),
                   (7.3, .22), (6.5, .2), (5.6, .2), (4.7, .3)]
        rings = [[brim(r, lift, tau * i / sides) for i in range(sides)] for r, lift in profile]
        names = ["Колпак • изнанка"] * 4 + ["Колпак • кромка"] * 2 + ["Колпак"] * 4
        mesh.rings(rings, lambda row, _: names[row], caps=(False, False))
        # Тулья: мягкая, со складками, кончик загнут вниз.
        path = spline([V((0, .25, 25.3)), V((0, .3, 27.4)), V((-.25, .6, 29.6)), V((-.95, 1.1, 31.7)),
                       V((-2.4, 1.6, 33.2)), V((-4.2, 1.9, 33.5)), V((-5.5, 2.0, 32.5)), V((-5.9, 2.0, 31.3))], 56)
        radii = spline([5.05, 4.55, 3.45, 2.5, 1.75, 1.2, .78, .16], 56)
        rings, normal = [], V((0, 1, 0))
        for i, p in enumerate(path):
            along = (path[min(i + 1, 55)] - path[max(i - 1, 0)]).normalized()
            normal = (normal - along * normal.dot(along)).normalized()
            side = normal.cross(along)
            t = i / 55
            fold = smooth((t - .2) / .2) * smooth((1 - t) / .15)
            ring = []
            for k in range(sides):
                b = tau * k / sides
                r = radii[i] * (1 + fold * (.055 * sin(t * 46 + 1.6 * sin(b)) + .03 * sin(3 * b + t * 9)))
                ring.append(p + side * (r * cos(b)) + normal * (r * sin(b)))
            rings.append(ring)
        mesh.rings(rings, "Колпак", caps=(False, True))
        # Лента с двумя кантами и пряжка.
        ribbon = self.part("Лента")
        rings = []
        for z, grow in [(25.72, -.05), (25.72, .2), (25.92, .26), (26.02, .15), (26.95, .15), (27.05, .26),
                        (27.25, .2), (27.25, -.1)]:
            r = mix(5.05, 4.5, (z - 25.3) / 2.1) + grow
            rings.append([V((r * cos(tau * i / sides), .28 + r * sin(tau * i / sides), z)) for i in range(sides)])
        ribbon.rings(rings, lambda row, _: "Золото" if row in (3, 4) else "Золото • тень", caps=(False, False))
        frame = []
        for turn in range(4):
            a = tau * turn / 4 + tau / 8
            frame.append(V((cos(a) * 1.5, 0, sin(a) * 1.5)))
        for i in range(4):
            a, b = frame[i], frame[(i + 1) % 4]
            place = lambda p: V((p.x, -4.9 + .06 * p.x * p.x, 26.5 + p.z))
            lean = lambda p: place(p) + V((0, .26 * p.z, 0))
            ribbon.tube([lean(a), lean((a + b) / 2), lean(b)], [.27, .27, .27], "Золото", 10, 9)
        ribbon.tube([V((-1.05, -4.95, 26.5)), V((0, -5.05, 26.5)), V((1.05, -4.95, 26.5))], [.17, .17, .17],
                    "Золото", 8, 9)
        # Колпак сдвинут на затылок: иначе поля закрыли бы лицо в изометрии.
        pivot, tilt = V((0, .2, 25)), Matrix.Rotation(radians(-15), 3, "X")
        for part in (mesh, ribbon):
            part.vertices = [pivot + tilt @ (p - pivot) + V((0, .25, .25)) for p in part.vertices]

    # Платье

    def skirt_ring(self, z, r, folds, deep, grow=0, sides=120, span=(0, tau), closed=True):
        count = sides if closed else sides + 1
        ring = []
        for i in range(count):
            b = mix(*span, i / sides)
            wave = r + grow + deep * (sin(folds * b) + .35 * sin(folds * 2 * b + 1))
            ring.append(V((wave * cos(b), .15 + wave * sin(b) * .94, z)))
        return ring

    def dress(self):
        body = self.part("Платье")
        # Лиф.
        rings = []
        for z, rx, ry in zip(*[spline(list(k), 22) for k in zip((11.9, 2.35, 2.0), (13.2, 2.25, 1.85), (14.9, 2.7, 2.15),
                                                                (16.1, 2.75, 1.95), (16.9, 2.1, 1.65), (17.3, 1.45, 1.4))]):
            rings.append([V((rx * cos(tau * i / 40), .2 + ry * sin(tau * i / 40), z)) for i in range(40)])
        body.rings(rings, "Платье")
        # Юбка колоколом: складки растут к подолу, по краю розовая полоса и белая оборка.
        profile = [(12.1, 2.3), (11.2, 3.0), (9.8, 3.95), (8.0, 4.85), (6.2, 5.55), (4.6, 6.1), (3.7, 6.4)]
        heights, sizes = spline([p[0] for p in profile], 30), spline([p[1] for p in profile], 30)
        rings = [self.skirt_ring(z, r, 11, .34 * (i / 29) ** 1.3) for i, (z, r) in enumerate(zip(heights, sizes))]
        rings.append(self.skirt_ring(3.62, 6.25, 11, .33))
        rings.append(self.skirt_ring(4.4, 5.5, 11, .25))
        rings.append(self.skirt_ring(7.0, 3.6, 11, .1))

        def paint(row, _):
            if row >= 29:
                return "Платье • тень"
            return "Кушак" if 23 <= row <= 24 else "Платье"
        body.rings(rings, paint, caps=(False, True))
        frill = [(4.3, 6.05, .3), (3.5, 6.35, .42), (2.75, 6.6, .55), (2.7, 6.45, .5), (3.6, 5.9, .3)]
        body.rings([self.skirt_ring(z, r, 22, deep * .6, sides=176) for z, r, deep in frill], "Платье • свет",
                   caps=(False, False))
        # Шлейф поверх юбки: открыт спереди, подол фестонами.
        train = self.part("Шлейф")
        span, outer, inner = (-.62, pi + .62), [], []
        for i in range(30):
            t = i / 29
            row = []
            for k in range(121):
                u = k / 120
                b = mix(*span, u)
                edge = smooth(min(u, 1 - u) / .2)
                z = mix(12.2, mix(5.4, 1.15, edge) + .38 * abs(sin(u * pi * 9)), t)
                r = 2.5 + 4.55 * sin(t * pi / 2) ** .92 + .9 * t * t * edge
                r += .36 * t ** 1.3 * sin(u * pi * 18)
                row.append(V((r * cos(b), .15 + r * sin(b) * (.94 + .1 * t * edge), z)))
            outer.append(row)
            inner.append([V((p.x * .965, p.y * .965, p.z + .05)) for p in row])
        train.rings(outer, lambda row, _: "Кушак • тень" if row == 27 else "Кушак", closed=False)
        train.rings(inner[::-1], "Кушак • тень", closed=False)
        train.rings([outer[-1], inner[-1]], "Кушак • тень", closed=False)
        for k in (0, 120):
            train.rings([[r[k] for r in outer], [r[k] for r in inner]], "Кушак • тень", closed=False)
        # Кушак и бант сзади.
        sash = self.part("Кушак")
        belt = [(11.55, 2.62), (11.6, 2.9), (12.1, 2.8), (12.5, 2.72), (12.95, 2.66), (13.0, 2.3)]
        sash.rings([[V((r * cos(tau * i / 48), .2 + r * .88 * sin(tau * i / 48), z + .1 * sin(3 * tau * i / 48)))
                     for i in range(48)] for z, r in belt],
                   lambda row, _: "Кушак • тень" if row in (0, 2, 4) else "Кушак", caps=(False, False))
        sash.ball(V((0, 3.0, 12.3)), (.62, .5, .62), "Кушак • тень")
        for s in (-1, 1):
            sash.tube([V((.2 * s, 3.0, 12.3)), V((1.7 * s, 3.5, 13.3)), V((2.9 * s, 3.6, 12.7)), V((1.9 * s, 3.5, 11.7)),
                       V((.2 * s, 3.0, 12.2))], [.3, .75, .85, .7, .3], "Кушак", 12, 28, .4, lambda p: V((0, 1, 0)))
        # Ворот: две складки сходятся на груди, под ними подвеска.
        collar = self.part("Ворот")
        for s in (-1, 1):
            collar.tube([V((.3 * s, 1.75, 17.0)), V((1.6 * s, 1.0, 17.1)), V((1.85 * s, -.45, 16.85)),
                         V((1.1 * s, -1.75, 16.1)), V((.05 * s, -2.12, 15.1))], [.5, .6, .68, .62, .3],
                        "Кушак", 12, 28, .45, lambda p: V((p.x, p.y - .2, 1.2)))
        collar.ball(V((0, -2.3, 14.95)), (.36, .26, .36), "Золото • тень")
        collar.ball(V((0, -2.42, 14.2)), (.52, .28, .62), "Камень")
        collar.tube([V((0, -2.3, 14.9)), V((0, -2.38, 14.5)), V((0, -2.4, 14.2))], [.12, .12, .12], "Золото", 8, 8)

    def legs(self):
        mesh, shoes = self.part("Ноги"), self.part("Туфли")
        for s in (-1, 1):
            mesh.tube([V((1.5 * s, .2, 7.5)), V((1.5 * s, .15, 4.5)), V((1.5 * s, .3, 2.4)), V((1.5 * s, .35, 1.0))],
                      [1.05, 1.0, .72, .72], "Платье • свет", 20)
            # Туфелька: сечения от пятки к носку, подошва плоская.
            rings = []
            outline = [(1.45, .25, .9), (1.25, .75, 1.5), (.5, .9, 1.55), (-.5, .98, 1.2), (-1.5, 1.05, 1.05),
                       (-2.3, .88, .85), (-2.75, .35, .5)]
            ys, wide, high = [spline([p[k] for p in outline], 22) for k in range(3)]
            for y, w, h in zip(ys, wide, high):
                ring = []
                for i in range(20):
                    a = tau * i / 20
                    z = h * .5 + sin(a) * h * .5
                    ring.append(V(((1.5 + .1 * (-y) * .5) * s + cos(a) * w, y, max(.02, z * 1.08 - .06))))
                rings.append(ring)
            shoes.rings(rings, lambda _, i: "Кушак • тень" if 11 <= i <= 18 else "Кушак")
            shoes.ball(V((1.6 * s, -1.25, 1.18)), (.42, .34, .26), "Золото")

    def arm(self, s):
        sleeve, hand = self.part("Рукава"), self.part("Кисти")
        # Фонарик у плеча, дальше рукав расширяется к запястью.
        sleeve.ball(V((3.05 * s, .1, 15.95)), (1.45, 1.35, 1.35), "Платье",
                    lambda p, d: p * (1 + .05 * sin(9 * (d.x + d.y * 2))))
        path = [V((3.3 * s, .1, 15.6)), V((4.5 * s, .15, 13.9)), V((5.35 * s, -.35, 12.3)), V((6.0 * s, -1.05, 11.0))]
        sleeve.tube(path, [1.0, .88, 1.08, 1.62], "Платье", 28, 26)
        end = (path[3] - path[2]).normalized()
        sleeve.tube([path[3] - end * .28, path[3] - end * .1, path[3] + end * .12], [1.66, 1.78, 1.72], "Кушак", 28, 7)
        # Кисть: ладонь, четыре пальца вместе и отставленный большой.
        wrist = path[3]
        palm = wrist + end * .95
        across = end.cross(V((s, -.35, .3))).normalized()
        hand.tube([wrist - end * .5, wrist + end * .3, palm, palm + end * .45], [.5, .5, .74, .6], "Кожа", 16, 16, .7,
                  lambda p: V((s, -.3, .2)))
        for i in range(4):
            base = palm + end * .35 + across * (.48 - .32 * i)
            reach = (.75, .95, .9, .7)[i]
            hand.tube([base, base + end * reach * .55 + V((-.02 * s, 0, 0)), base + end * reach + V((-.22 * s, 0, -.03))],
                      [.22, .21, .13], "Кожа", 10, 10)
        hand.tube([palm + across * .5 - end * .25, palm + across * .95 + end * .1, palm + across * 1.1 + end * .5],
                  [.27, .23, .13], "Кожа", 10, 10)

    # Посох

    def staff(self):
        wood, leaves = self.part("Посох"), self.part("Листья посоха")
        low, top = V((-8.0, 4.9, 3.2)), V((9.4, 4.7, 27.2))
        along = (top - low).normalized()
        bend = [low, *(low.lerp(top, t) + V((.22 * sin(t * 17), .15 * sin(t * 11), 0)) for t in (.2, .4, .6, .8)), top]
        wood.tube(bend, [.34, .46, .42, .5, .46, .58], "Посох", 14, 60, outward=lambda p: V((0, 1, 0)), ridge=.12)
        for t in (.12, .8, .9):
            p = low.lerp(top, t)
            wood.tube([p - along * .25, p, p + along * .25], [.62, .7, .62], "Золото" if t > .5 else "Посох • тень", 14, 8)
        # Рогатый крюк обнимает парящий камень.
        gem = V((11.0, 4.5, 31.0))
        crook = [top]
        for k in range(8):
            a = -2.25 - k * .68
            r = 2.6 - .1 * k
            crook.append(gem + V((cos(a) * r, 0, sin(a) * r)))
        wood.tube(crook, [.58, .6, .56, .5, .46, .4, .34, .24, .05], "Посох", 14, 70, outward=lambda p: V((0, 1, 0)))
        horn = crook[2]
        wood.tube([horn, horn + V((-1.1, 0, .7)), horn + V((-1.6, 0, 2.0))], [.42, .3, .05], "Посох", 12, 16)
        # Огранённый камень.
        rings = [[gem + V((cos(tau * i / 6) * r, sin(tau * i / 6) * r, z)) for i in range(6)]
                 for z, r in ((-1.35, .05), (-.25, .95), (.4, .85), (1.25, .05))]
        self.part("Камень").rings(rings, "Камень")
        for p, aim, size in [(top - along * .9, V((-.9, -.4, .5)), 1.9), (top - along * .6, V((1, -.35, -.25)), 2.0),
                             (top - along * 1.4, V((.7, -.5, -.9)), 1.6), (crook[3], V((-.8, -.3, .9)), 1.5)]:
            self.leaf(leaves, p, aim.normalized(), size)

    def leaf(self, mesh, base, aim, size):
        side = aim.cross(V((0, -1, .2))).normalized()
        face = side.cross(aim).normalized()
        rings = []
        for i in range(13):
            t = i / 12
            p = base + aim * size * t - UP * size * .25 * t * t
            w = size * .36 * max(.03, sin(pi * t ** .8))
            rings.append([p - side * w + face * w * .35, p - face * .05, p + side * w + face * w * .35, p + face * .05])
        mesh.rings(rings, lambda _, i: "Лист" if i in (0, 3) else "Лист • тень")
