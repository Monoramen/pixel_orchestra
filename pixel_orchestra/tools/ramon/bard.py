"""Музыкант по развёртке sheets/bard.png: шляпа с пером, шарф, накидка, плащ с подкладкой, лютня за спиной.

Как устроена такая модель, сказано в lowpoly.py. Сцену собирает lowpoly_scene.py.
"""
from math import cos, pi, sin, tau

from heroine import mix, smooth
from lowpoly import BACK, FRONT, LEFT, RIGHT, SCALE, V, Model, Sheet, along_spine, blend, ramp
from streetwear import SIDES, arm_weight, foot_weight, hand, leg_weight, oval, reach

flip = lambda shape: tuple((2174 - x, y) for x, y in shape) if isinstance(shape[0], tuple) else (2174 - shape[2], shape[1], 2174 - shape[0], shape[3])
both = lambda *shapes: [*shapes, *map(flip, shapes)]
pair = lambda shape: [shape, tuple((447 - x, y) for x, y in shape)]
LUTE = ((1066, 215), (1072, 185), (1098, 162), (1120, 145), (1158, 86), (1168, 70), (1194, 70), (1194, 96), (1172, 110),
        (1144, 165), (1147, 205), (1136, 240), (1105, 251), (1080, 246))
CAPE = ((590, 108), (640, 108), (647, 130), (633, 165), (631, 200), (637, 284), (620, 298), (600, 310), (577, 337), (552, 337),
        (578, 262), (595, 200), (597, 150))
SHEET = Sheet("bard", 417, (223.5, 623, 1105.5, 1551), {
    "Камзол": ([((184, 112), (262, 112), (262, 195), (275, 200), (275, 245), (272, 267), (172, 267), (172, 245), (180, 200)), *both(((649, 140), (662, 140), (667, 262), (641, 262), (641, 200)))],
               [(236, 112, 260, 187), (246, 196, 277, 249), (186, 174, 203, 248), *pair(((150, 100), (213, 110), (206, 126), (190, 152), (176, 168), (150, 160))),
                *both((648, 189, 668, 248)), (1516, 196, 1538, 244)]),
    "Сумка": ([(246, 198, 275, 246), (1519, 200, 1534, 240)], []),
    "Флейта": ([(188, 176, 201, 246), (649, 191, 664, 246)], []),
    "Ноги": ([(177, 270, 270, 338), (172, 340, 275, 411), *both((641, 302, 650, 334), (594, 341, 676, 415)), (1066, 330, 1146, 338), (1048, 340, 1164, 415)], []),
    "Рукав": ([(82, 96, 147, 144), (300, 96, 365, 144), (961, 96, 1030, 144), (1181, 96, 1250, 144)], []),
    "Кисть": ([(38, 100, 80, 119), (367, 100, 409, 119)], []),
    "Плащ": ([(990, 97, 1222, 337), *both(CAPE)],
             [(930, 90, 1034, 145), (1178, 90, 1260, 145), (1054, 90, 1153, 131), ((1060, 215), (1066, 182), (1094, 158), (1114, 143), (1152, 82), (1168, 66), (1200, 66), (1200, 100), (1178, 112), (1150, 165), (1153, 207), (1142, 244), (1105, 257), (1074, 250)), *both((598, 106, 643, 146))]),
    "Подкладка": (pair(((140, 150), (178, 168), (172, 262), (175, 300), (178, 334), (142, 316), (136, 298))), []),
    "Накидка": (pair(((149, 102), (185, 98), (212, 111), (204, 126), (190, 150), (176, 165), (160, 156), (150, 126))), []),
    "Шарф": ([((188, 92), (257, 92), (268, 100), (258, 108), (236, 113), (224, 116), (208, 112), (184, 104)), *both((586, 92, 654, 116)), (1062, 94, 1145, 124)],
             [LUTE]),
    "Конец шарфа": ([(239, 116, 256, 183)], []),
    "Голова": ([((196, 66), (205, 57), (245, 57), (252, 66), (257, 88), (240, 94), (207, 94), (190, 88)),
                *both(((592, 80), (640, 66), (655, 62), (657, 88), (645, 92), (592, 90))), (1075, 90, 1130, 95)], []),
    "Шляпа": ([(150, 5, 292, 88), (540, 5, 704, 82), (1025, 5, 1170, 92), flip((540, 5, 704, 82))],
              [((237, 48), (238, 32), (250, 20), (268, 16), (268, 30), (252, 46)), ((196, 64), (205, 56), (245, 56), (252, 64), (262, 92), (184, 92)),
               *both(((588, 78), (640, 64), (658, 60), (660, 95), (588, 95))), LUTE, ((1046, 16), (1064, 16), (1086, 44), (1078, 54), (1052, 34))]),
    "Поля": ([((158, 68), (172, 56), (192, 50), (196, 60), (190, 70), (176, 84)), ((256, 51), (280, 60), (288, 72), (270, 84), (258, 70), (251, 60)),
              *both(((556, 74), (600, 62), (650, 50), (700, 47), (694, 60), (640, 68), (590, 79))), ((1032, 68), (1062, 56), (1074, 72), (1105, 77), (1132, 70), (1160, 58), (1164, 66), (1130, 88), (1060, 88))], [LUTE]),
    "Перо": ([((240, 46), (241, 34), (251, 23), (264, 19), (264, 28), (251, 42))], []),
    "Лютня": ([LUTE, ((574, 148), (584, 84), (592, 100), (581, 150), (578, 185), (571, 232), (560, 242), (547, 225), (549, 185), (562, 157))], []),
})


def torso(p):
    return blend(*along_spine(p.z))


def shoulder_weight(p):
    name = "Left" if p.x > 0 else "Right"
    t = ramp(abs(p.x), 1.8, 5)
    return blend(("Spine2", 1 - t), (name + "Shoulder", .5 * t), (name + "Arm", .5 * t))


def cape_weight(p):
    """Плащ висит на плечах; подол немного тянут за собой ноги."""
    name = "Left" if p.x > 0 else "Right"
    top, low = ramp(p.z, 19, 21.5) * ramp(abs(p.x), 1.5, 4), .45 * (1 - ramp(p.z, 7, 14))
    side = .5 + .5 * smooth(min(1, abs(p.x) / 3))
    other = "Right" if name == "Left" else "Left"
    return blend((name + "Shoulder", .5 * top), (name + "UpLeg", low * side), (other + "UpLeg", low * (1 - side)),
                 *((bone, share * (1 - .5 * top - low)) for bone, share in along_spine(p.z)))


def gather(p):
    """В T-позе плащ растянут руками. У опущенных рук он у́же и висит за ними."""
    p, low = p.copy(), 1 - ramp(p.z, 19, 21.6)
    p.x *= mix(1, .56, low)
    p.y += low * mix(.5, 1.5, ramp(-p.y, -1, .5))
    return p


def line(rows, y):
    """Значение из таблицы `(строка, число)`, между строками — по прямой."""
    for (a, p), (b, q) in zip(rows, rows[1:]):
        if y <= b:
            return mix(p, q, max(0, (y - a) / (b - a)))
    return rows[-1][1]


def tube(points, radii, sides=8):
    """Кольца поперёк кривой из точек развёртки."""
    path = [V(p) for p in points]
    rings, normal = [], V((1, 0, 0))
    for i, p in enumerate(path):
        along = (path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)]).normalized()
        normal = (normal - along * normal.dot(along)).normalized()
        other = along.cross(normal)
        rings.append([tuple(p + (normal * cos(tau * k / sides) + other * sin(tau * k / sides)) * radii[i]) for k in range(sides)])
    return rings


def hat(model):
    brim = lambda wide, back, front, y, rise, drop: [
        (wide * sin(tau * i / 16), (front + back) / 2 + (front - back) / 2 * cos(tau * i / 16), y - rise * cos(tau * i / 16) + drop * abs(sin(tau * i / 16))) for i in range(16)]
    inner, middle, outer = brim(26, -28, 27, 47, 6, 0), brim(46, -48, 53, 54, 9, 2), brim(65, -68, 77, 61, 11, 5)
    model.skin("Шляпа", [inner, middle, outer], "Поля", "Head", caps=(False, False))
    under = [[(x, d, y + 1.5) for x, d, y in ring] for ring in (outer, middle, inner)]
    model.skin("Шляпа", under, "Шляпа", "Head", caps=(False, False), spot=(176, 72))
    crown = tube([(-2, 0, 48), (-6, -4, 34), (-13, -12, 20), (-24, -27, 11), (-38, -44, 11), (-49, -58, 20), (-53, -64, 32), (-48, -66, 38)],
                 [27, 21, 15.5, 10.5, 7, 5, 3.5, 1])
    crown[0] = [(x, d, y - d * .22) for x, d, y in crown[0]]
    model.skin("Шляпа", crown, "Шляпа", "Head")
    feather = [[(15, 25, 47), (20, 23, 47)], [(16, 20, 36), (28, 15, 41)], [(26, 11, 24), (36, 7, 33)], [(39, 1, 18), (41, 0, 21)]]
    model.skin("Шляпа", feather, "Перо", "Head", (FRONT,), closed=False, caps=(False, False))


def cloak(model):
    wide = [(93, 32), (104, 52), (120, 66), (145, 100), (200, 110), (250, 120), (337, 126)]
    back = [(93, -24), (110, -38), (130, -46), (240, -55), (337, -74)]
    front = [(93, 12), (130, 5), (200, 5), (285, 12)]
    # Доля ширины, доля пути спереди назад и нижний край: сзади подол длиннее.
    columns = [(.78, 0, 282), (1, .1, 286), (1, .4, 300), (.85, .68, 322), (.58, .88, 327), (.3, .97, 334), (0, 1, 337)]
    columns += [(-a, b, hem) for a, b, hem in columns[-2::-1]]

    def rows(inset):
        out = []
        for v in (0, .05, .11, .21, .42, .65, .85, 1):
            ring = []
            for across, deep, hem in columns:
                y = mix(93, hem, v)
                ring.append((across * (line(wide, y) - inset), mix(line(front, y) - inset * .3, line(back, y) + inset, deep), y))
            out.append(ring)
        return out
    model.skin("Плащ", rows(0), "Плащ", cape_weight, (RIGHT, BACK, LEFT), closed=False, caps=(False, False), warp=gather)
    model.skin("Плащ", rows(2.5), "Подкладка", cape_weight, (FRONT,), closed=False, caps=(False, False), warp=gather)
    for s in (1, -1):
        flap = [[(10, 17, 96), (30, 13, 94), (50, 8, 96), (70, 3, 100)],
                [(11, 33, 110), (30, 35, 124), (52, 29, 128), (74, 20, 125)], [(13, 36, 120), (33, 39, 150), (50, 36, 164), (73, 24, 145)]]
        model.skin("Накидка", [[(x * s, d, y) for x, d, y in row] for row in flap], "Накидка", shoulder_weight, (FRONT,), closed=False, caps=(False, False))
        over = [[(10, -14, 95), (30, -22, 94), (50, -24, 97), (70, -18, 104)], flap[0]]
        model.skin("Накидка", [[(x * s, d, y) for x, d, y in row] for row in over], "Накидка", shoulder_weight, closed=False, caps=(False, False), spot=(166, 126))


def lute(model):
    # Вдоль оси снизу вверх: полуширина, дальняя от спины сторона и толщина.
    rows = [(0, 7, -62, 10), (9, 24, -68, 18), (27, 36, -74, 23), (46, 36, -75, 23), (66, 27, -70, 20), (88, 13, -60, 13), (100, 6, -54, 8), (158, 5, -46, 7), (162, 9, -46, 8), (186, 7, -45, 6)]
    start, way = V((9, 248)), V((-84, -170)).normalized()
    side, rings = V((-way.y, way.x)), []
    for along, half, outer, deep in rows:
        ring = []
        for a, b in ((-1, 0), (0, -.02), (1, 0), (1, .45), (.55, 1), (-.55, 1), (-1, .45)):
            at = start + way * along + side * (a * half)
            ring.append((at.x, outer + deep * b, at.y))
        rings.append(ring)
    model.skin("Лютня", rings, "Лютня", lambda p: {"Spine2": .6, "Spine1": .4}, (RIGHT, BACK))


def build():
    model = Model(SHEET)
    rows = [(267, 50, -28, 43), (240, 46, -27, 40), (213, 39, -25, 37), (198, 38, -25, 37), (165, 38, -25, 35), (130, 38, -25, 32), (105, 34, -22, 27), (93, 20, -15, 18)]
    model.skin("Камзол", [oval(0, half, back, front, y, 12) for y, half, back, front in rows], "Камзол",
               lambda p: blend(*((bone, share * (1 - .3 * (1 - ramp(p.z, 10.5, 14)))) for bone, share in along_spine(p.z)),
                               (("Left" if p.x > 0 else "Right") + "UpLeg", .3 * (1 - ramp(p.z, 10.5, 14)))), (FRONT, RIGHT, LEFT), caps=(False, True))
    model.skin("Сумка", [[(x, d, y) for x, d in ((24, 36), (40, 34), (53, 18), (50, 4), (30, 6))] for y in (198, 222, 247)], "Сумка", "Hips", (FRONT, LEFT))
    model.skin("Флейта", tube([(-25, 39, 175), (-28, 40, 210), (-32, 41, 247)], [5, 5, 4], 5), "Флейта", "Hips", (FRONT, RIGHT))
    rows = [(42, 100, 134, 13), (62, 98, 140, 17), (80, 97, 143, 20), (98, 98, 142, 19), (108, 102, 132, 15), (112, 102, 124, 11), (126, 100, 124, 12), (141, 102, 119, 9)]
    for name, s in SIDES.items():
        rings = [[(x * s, deep * cos(tau * i / 8), (top + low) / 2 - (low - top) / 2 * sin(tau * i / 8)) for i in range(8)] for x, top, low, deep in rows]
        model.skin("Рукава", rings, "Рукав", arm_weight(name), (FRONT, BACK), warp=reach)
        hand(model, name, s)
        legs = [(252, 0, 44, -22, 24), (285, 2, 46, -24, 28), (314, 2, 49, -25, 28), (329, 3, 50, -25, 27), (341, 8, 45, -22, 20)]
        model.skin("Штаны", [oval((a + b) / 2 * s, (b - a) / 2, back, front, y, 9) for y, a, b, back, front in legs], "Ноги", leg_weight(name), caps=(False, True))
        boot = [(340, 5, 47, -27, 22), (361, 4, 48, -28, 22), (363, 11, 42, -20, 18), (387, 11, 42, -20, 18)]
        model.skin("Сапоги", [oval((a + b) / 2 * s, (b - a) / 2, back, front, y, 8) for y, a, b, back, front in boot], "Ноги", leg_weight(name))
        foot = [(417, 11, 53, -22, 50), (409, 11, 53, -22, 51), (402, 12, 51, -22, 46), (394, 12, 46, -21, 30), (383, 12, 42, -20, 18)]
        model.skin("Сапоги", [oval((a + b) / 2 * s, (b - a) / 2, heel, toe, y, 9, .8) for y, a, b, heel, toe in foot], "Ноги", foot_weight(name))
    cloak(model)
    rows = [(87, 25, -22, 18), (92, 35, -33, 27), (101, 41, -38, 33), (112, 33, -32, 35), (116, 22, -22, 28)]
    model.skin("Шарф", [[(x, d, y + 2 * d / 30) for x, d, y in oval(0, half, back, front, y, 12, 1)] for y, half, back, front in rows], "Шарф", "Spine2", caps=(False, False))
    tail = [[(14, 37, 108), (33, 34, 108)], [(14, 41, 145), (33, 38, 145)], [(13, 43, 184), (34, 40, 184)]]
    model.skin("Шарф", tail, "Конец шарфа", torso, (FRONT,), closed=False, caps=(False, False))
    rows = [(96, 7, -8, 20), (91, 16, -22, 27), (84, 30, -34, 30), (74, 32, -38, 32), (62, 28, -35, 32), (48, 23, -27, 25)]
    rings = [oval(0, half, back, front, y, 10, .9) for y, half, back, front in rows]
    model.skin("Голова", rings, "Голова", "Head")
    hat(model)
    lute(model)
    return model
