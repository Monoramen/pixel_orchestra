"""Странник по развёртке sheets/street.png: чёрный балахон с капюшоном, широкие серые штаны, кеды.

Как устроена такая модель, сказано в lowpoly.py. Сцену собирает lowpoly_scene.py.
"""
from math import cos, pi, sin, tau

from lowpoly import BACK, FRONT, LEFT, RIGHT, SCALE, Model, Sheet, along_spine, blend, ramp

SIDES = {"Left": 1, "Right": -1}
# Отражение вида справа в вид слева.
flip = lambda shape: tuple((2213 - x, y) for x, y in shape) if isinstance(shape[0], tuple) else (2213 - shape[2], shape[1], 2213 - shape[0], shape[3])
both = lambda *shapes: [*shapes, *map(flip, shapes)]
OPENING = ((224, 41), (236, 47), (243, 58), (244, 70), (238, 80), (228, 88), (219, 88), (210, 80), (204, 70), (205, 58), (212, 47))
PROFILE = ((683, 40), (700, 40), (700, 82), (665, 82), (663, 74), (670, 56))
SHEET = Sheet("street", 418, (224, 643, 1107, 1570), {
    "Балахон": ([(150, 84, 298, 262), (1030, 80, 1185, 262), *both((595, 84, 695, 262))], both((612, 92, 672, 120))),
    "Рукав": ([(81, 90, 367, 184), (964, 90, 1250, 184)], []),
    "Кисть": ([(38, 98, 80, 118), (368, 98, 411, 118), (918, 98, 961, 118), (1252, 98, 1296, 118)], []),
    "Капюшон": ([(186, 17, 262, 94), (1066, 17, 1146, 92), *both((600, 17, 686, 88))], [OPENING, *both(PROFILE)]),
    "Лицо": ([OPENING, *both(PROFILE)], []),
    "Штаны": ([(150, 266, 298, 402), (1030, 266, 1185, 402), *both((595, 266, 690, 403))],
              [(162, 387, 206, 420), (242, 387, 287, 420), *both((652, 386, 710, 420))]),
    "Кеды": ([(162, 389, 207, 417), (241, 389, 287, 417), (1044, 404, 1090, 417), (1122, 404, 1170, 417), *both((612, 389, 704, 417))],
             both(((600, 380), (655, 380), (648, 396), (632, 404), (600, 404)))),
})


def oval(x, half, back, front, y, sides, square=.85):
    """Кольцо вокруг тела; `square` меньше единицы делает его угловатее."""
    bend = lambda v: abs(v) ** square * (1 if v > 0 else -1)
    middle, deep = (front + back) / 2, (front - back) / 2
    return [(x + half * bend(sin(tau * i / sides)), middle + deep * bend(cos(tau * i / sides)), y) for i in range(sides)]


def trunk_weight(p):
    """Балахон: плечо тянет за собой верх, бедро приподнимает подол."""
    name = "Left" if p.x > 0 else "Right"
    arm = .5 * ramp(abs(p.x), 2, 3.8) * ramp(p.z, 19.5, 21.6)
    thigh = .5 * (1 - ramp(p.z, 11, 15)) * ramp(abs(p.x), 0, 1.6)
    return blend((name + "Shoulder", arm), (name + "UpLeg", thigh),
                 *((bone, share * (1 - arm - thigh)) for bone, share in along_spine(p.z)))


def reach(p):
    """На развёртке предплечье короче, чем у скелета: от локтя до запястья оно растянуто."""
    p = p.copy()
    over = abs(p.x) - 7.26
    if over > 0:
        p.x += (1 if p.x > 0 else -1) * 1.1 * min(1, over / 2.67)
    return p


def slim(p):
    """В T-позе рукав висит крылом; в движении такое крыло топорщилось бы, поэтому снизу оно подобрано."""
    p = reach(p)
    if p.z < 21:
        p.z = 21 + (p.z - 21) * (1 - .45 * ramp(abs(p.x), 3, 5))
    return p


def arm_weight(name):
    def weight(p):
        x = abs(p.x)
        to_arm, to_fore, to_hand = ramp(x, 2.2, 4.4), ramp(x, 6.3, 8.2), ramp(x, 10.9, 11.5)
        return blend(("Spine2", .4 * (1 - to_arm)), (name + "Shoulder", .6 * (1 - to_arm)), (name + "Arm", to_arm * (1 - to_fore)),
                     (name + "ForeArm", to_fore * (1 - to_hand)), (name + "Hand", to_fore * to_hand))
    return weight


def leg_weight(name):
    def weight(p):
        up, low, foot = 1 - ramp(p.z, 12.2, 15), 1 - ramp(p.z, 6.5, 8.6), 1 - ramp(p.z, 1.0, 2.2)
        return blend(("Hips", 1 - up), (name + "UpLeg", up * (1 - low)), (name + "Leg", up * low * (1 - .4 * foot)),
                     (name + "Foot", up * low * .4 * foot))
    return weight


def foot_weight(name):
    def weight(p):
        toe = ramp(-p.y, 1.5, 2.2)
        return blend((name + "Foot", 1 - toe), (name + "ToeBase", toe))
    return weight


def head_weight(p):
    head, chest = ramp(p.z, 22.9, 24), 1 - ramp(p.z, 22.2, 23.2)
    return blend(("Head", head), ("Spine2", (1 - head) * chest), ("Neck", (1 - head) * (1 - chest)))


def hand(model, name, s, layer="Кисть", thing="Кисти"):
    """Ладонь с сомкнутыми пальцами и отдельный большой палец."""
    rows = [(139, 7, 102, 115), (148, 10, 102, 115), (162, 11, 103, 113), (175, 9, 104, 111), (182, 5, 105, 110)]
    rings = [[(x * s, 2 + wide * a, (top + low) / 2 + (low - top) / 2 * b) for a, b in ((-1, -.4), (-.5, -1), (.5, -1), (1, -.4), (1, .5), (.4, 1), (-.4, 1), (-1, .5))]
             for x, wide, top, low in rows]
    model.skin(thing, rings, layer, arm_weight(name), (FRONT,), warp=reach)
    thumb = [[(x * s, d + a * r, y + b * r) for a, b in ((-1, 0), (0, -1), (1, 0), (0, 1))]
             for x, d, y, r in ((147, 9, 109, 4), (156, 15, 111, 3.5), (163, 17, 112, 2))]
    model.skin(thing, thumb, layer, name + "Hand", (FRONT,), warp=reach)


def build():
    model = Model(SHEET)
    # Балахон: строка, полуширина, зад и перед.
    rows = [(262, 54, -36, 39), (250, 55, -36, 40), (245, 60, -42, 45), (217, 63, -45, 49), (185, 62, -42, 44), (150, 57, -38, 37),
            (118, 53, -34, 30), (100, 49, -31, 25), (91, 36, -28, 22), (84, 18, -18, 16)]
    model.skin("Балахон", [oval(0, half, back, front, y, 14) for y, half, back, front in rows], "Балахон", trunk_weight, caps=(False, True))
    model.skin("Балахон", [oval(0, 53, -35, 38, 261, 14), oval(0, 46, -29, 31, 246, 14)], "Балахон", trunk_weight, caps=(False, True), spot=(646, 250))
    # Рукав: место вдоль руки, верх, низ и полуглубина.
    rows = [(46, 93, 176, 20), (66, 92, 177, 23), (80, 93, 171, 23), (100, 94, 158, 21), (114, 94, 145, 18), (124, 95, 131, 14), (127, 99, 121, 10), (142, 99, 120, 10)]
    for name, s in SIDES.items():
        rings = [[(x * s, deep * cos(tau * i / 8), (top + low) / 2 - (low - top) / 2 * sin(tau * i / 8)) for i in range(8)] for x, top, low, deep in rows]
        model.skin("Балахон", rings, "Рукав", arm_weight(name), (FRONT, BACK), warp=slim)
        hand(model, name, s)
        # Штанина: строка, внутренний и внешний край, зад и перед.
        legs = [(250, 0, 53, -30, 34), (270, 0, 52, -28, 34), (290, 1, 54, -29, 35), (312, 1, 57, -34, 38), (328, 1, 62, -40, 38),
                (344, 1, 66, -42, 35), (357, 2, 63, -38, 32), (371, 3, 64, -41, 36), (385, 3, 68, -43, 34), (398, 8, 62, -38, 27)]
        rings = [oval((a + b) / 2 * s, (b - a) / 2, back, front, y, 10, .9) for y, a, b, back, front in legs]
        x, half = 35 * s, 20
        rings += [oval(x, half, -30, 20, 392, 10, .9)]
        model.skin("Штаны", rings, "Штаны", leg_weight(name), caps=(False, True))
        # Кед: строка, внутренний и внешний край, пятка и носок.
        shoe = [(418, 18, 61, -30, 59), (407, 17, 62, -31, 60), (401, 20, 59, -30, 55), (395, 22, 57, -29, 42), (386, 25, 54, -27, 26)]
        model.skin("Кеды", [oval((a + b) / 2 * s, (b - a) / 2, heel, toe, y, 10, .75) for y, a, b, heel, toe in shoe], "Кеды", foot_weight(name))
    # Капюшон: строка, полуширина, зад, край у лица и половина выреза.
    rows = [(95, 33, -27, 25, 2), (88, 37, -32, 24, 8), (76, 37, -37, 21, 17), (62, 34, -40, 23, 20), (48, 28, -40, 27, 19),
            (39, 24, -37, 29, 13), (32, 20, -33, 29, .6), (24, 13, -24, 23, .4), (18, 4, -8, 12, .2)]
    rings = []
    for y, wide, back, front, gap in rows:
        middle = (front + back) / 2
        half = [(gap, front), (gap + (wide - gap) * .6, front - (front - middle) * .25), (wide, middle + 2), (wide * .8, back * .7 + middle * .3), (wide * .4, back)]
        rings.append([(x, d, y) for x, d in half] + [(-x, d, y) for x, d in half[::-1]])
    model.skin("Капюшон", rings, "Капюшон", head_weight, closed=False, caps=(False, False))
    model.skin("Капюшон", [[rings[-1][i] for i in range(10)], [(x * .2, 2 + d * .2, 17) for x, d, _ in rings[-1]]], "Капюшон", head_weight, caps=(False, True))
    # Подвёрнутая кромка: без неё у капюшона не было бы толщины.
    for s in (0, -1):
        edge = [ring[s] for ring in rings[:7]]
        inner = [(x * .8, d - 12, y + (2 if y < 45 else 0)) for x, d, y in edge]
        model.skin("Капюшон", [edge, inner], "Капюшон", head_weight, closed=False, caps=(False, False), spot=(640, 60))
    # Голова с волосами: строка, полуширина, зад и перед. Нос — одна выдвинутая точка.
    rows = [(83, 6, -5, 20), (79, 11, -12, 30), (73, 15, -18, 33), (66, 18, -23, 34), (56, 18, -25, 36), (46, 15, -25, 33), (38, 8, -18, 24)]
    rings = [oval(0, half, back, front, y, 10, .9) for y, half, back, front in rows]
    x, d, y = rings[3][0]
    rings[3][0] = (x, d + 5, y)
    model.skin("Голова", rings, "Лицо", "Head", (FRONT, RIGHT, LEFT))
    return model
