"""Манекен по образцу Mixamo: скелет, тело из пластин и движения. Модель своя, имена костей те же.

Пропорции и движения сняты с кадров пака и лежат в moves.json, там же указан его автор.

Размеры в метрах для роста 1,8 м; `K` переводит их в точки плана Ramon. Покой — T-поза.
Лицо смотрит на -Y, левая рука на +X. Сцены здесь нет, она в mannequin_scene.py.
"""
import json
from math import cos, radians, sin, tau
from pathlib import Path

from mathutils import Quaternion, Vector as V

from heroine import Mesh, mix, smooth, spline

K = 27.2 / 1.8
COLORS = {"Пластина": 0x2f55f0, "Сустав": 0xd0183c, "Шов": 0x0d0b26}
SIDES = {"Left": 1, "Right": -1}
# Палец: начало и три сустава до кончика.
FINGERS = {
    "Thumb": [(.755, -.03, 1.43), (.785, -.058, 1.42), (.812, -.075, 1.415), (.838, -.088, 1.412)],
    "Index": [(.815, -.03, 1.44), (.853, -.032, 1.44), (.878, -.033, 1.438), (.9, -.034, 1.436)],
    "Middle": [(.818, -.008, 1.442), (.86, -.008, 1.442), (.888, -.008, 1.44), (.912, -.008, 1.438)],
    "Ring": [(.815, .013, 1.44), (.853, .014, 1.44), (.878, .015, 1.438), (.9, .016, 1.436)],
    "Pinky": [(.808, .033, 1.436), (.836, .036, 1.436), (.856, .038, 1.434), (.874, .04, 1.432)],
}


def skeleton():
    """Имя: (родитель, начало, конец). Родители идут раньше детей."""
    spine = [("Hips", .98), ("Spine", 1.07), ("Spine1", 1.17), ("Spine2", 1.28), ("Neck", 1.5), ("Head", 1.575)]
    bones, parent = {}, None
    for (name, low), high in zip(spine, [z for _, z in spine[1:]] + [1.8]):
        bones[name] = (parent, V((0, .01, low)) * K, V((0, .01, high)) * K)
        parent = name
    for name, s in SIDES.items():
        chains = [("Spine2", ["Shoulder", "Arm", "ForeArm", "Hand"],
                   [(.045, .01, 1.45), (.175, .015, 1.45), (.455, .015, 1.45), (.715, 0, 1.445), (.815, -.005, 1.44)]),
                  ("Hips", ["UpLeg", "Leg", "Foot", "ToeBase"],
                   [(.092, .005, .935), (.096, -.005, .51), (.1, .025, .09), (.1, -.115, .028), (.1, -.19, .024)])]
        chains += [(name + "Hand", [f"Hand{finger}{i}" for i in (1, 2, 3)], points) for finger, points in FINGERS.items()]
        for parent, names, points in chains:
            for bone, head, tail in zip(names, points, points[1:]):
                bones[name + bone] = (parent, *(V((p[0] * s, p[1], p[2])) * K for p in (head, tail)))
                parent = name + bone
    return bones


BASE = skeleton()
MOVES = json.loads(Path(__file__).with_name("moves.json").read_text(encoding="utf8"))


def stretch(bone):
    """Во сколько раз часть тела из пака больше заготовки: по ширине, глубине и высоте в T-позе."""
    name = bone.removeprefix("Left").removeprefix("Right")
    return V(MOVES["shape"]["Hand" if "Hand" in name else name])


def scaled(p, by):
    return V((p.x * by.x, p.y * by.y, p.z * by.z))


def fitted():
    """Скелет с пропорциями пака, ступни на земле."""
    heads = {}
    for name, (parent, head, _) in BASE.items():
        heads[name] = heads[parent] + scaled(head - BASE[parent][1], stretch(parent)) if parent else head.copy()
    foot = heads["LeftFoot"] + scaled(V((0, 0, -BASE["LeftFoot"][1].z)), stretch("LeftFoot"))
    lift = V((0, 0, -foot.z))
    return {name: (parent, heads[name] + lift, heads[name] + lift + scaled(tail - head, stretch(name)))
            for name, (parent, head, tail) in BASE.items()}


BONES = fitted()


def fit(p, weights, own=None):
    """Переносит точку с заготовки на пропорции пака. `own` — свои растяжения частей для этой вещи."""
    return sum((share * (BONES[bone][1] + scaled(p - BASE[bone][1], (own or {}).get(bone) or stretch(bone)))
                for bone, share in weights.items()), V((0, 0, 0)))


class Mannequin:
    """Части тела: сетка и вес её точек — кость или функция от точки."""

    def __init__(self):
        self.parts = []

    def part(self, weight):
        mesh = Mesh()
        self.parts.append((mesh, weight if callable(weight) else lambda p, bone=weight: {bone: 1}))
        return mesh

    def build(self):
        self.head()
        self.torso()
        for name, s in SIDES.items():
            self.arm(name, s)
            self.leg(name, s)
        for mesh, _ in self.parts:
            mesh.vertices = [p * K for p in mesh.vertices]
        return self.parts

    def head(self):
        def helmet(p, d):
            low = max(0, -d.z)
            return V((p.x * (1 - .3 * low ** 1.6), p.y * (1 - .22 * low ** 2) - .016 * low, p.z))
        center, size = V((0, -.004, 1.688)), (.079, .097, .11)
        self.part("Head").ball(center, size, "Пластина", helmet, 30, 48)
        # Гребень от лба до затылка и щиток лица.
        ridge = []
        for i in range(9):
            a = mix(radians(-28), radians(205), i / 8)
            ridge.append(center + V((0, -cos(a) * (size[1] - .004), sin(a) * (size[2] - .004))))
        self.part("Head").tube(ridge, [.02, .027, .029, .029, .029, .029, .027, .024, .018], "Пластина", 12, 40, .3,
                               lambda p: p - center)
        for s in (-1, 1):
            self.part("Head").ball(V((.077 * s, .008, 1.685)), (.014, .032, .036), "Пластина", rows=10, sides=20)
            # Скула: от уха к подбородку.
            self.part("Head").tube([V((.064 * s, -.012, 1.662)), V((.052 * s, -.055, 1.628)), V((.018 * s, -.088, 1.602))],
                                   [.014, .018, .012], "Пластина", 12, 14, .6, lambda p: p - center)
        self.part("Neck").tube([V((0, .016, 1.49)), V((0, .01, 1.55)), V((0, .004, 1.61))], [.05, .041, .044], "Сустав", 20)

    def oval(self, profile, count, color, weight, sides=48):
        """Овальные сечения: (высота, полуширина, полуглубина, сдвиг вперёд)."""
        columns = [spline([p[k] for p in profile], count) for k in range(4)]
        self.part(weight).rings([[V((w * cos(tau * (i + .5) / sides), .012 - f + d * sin(tau * (i + .5) / sides), z))
                                  for i in range(sides)] for z, w, d, f in zip(*columns)], color)

    def torso(self):
        seam = lambda row, i: "Шов" if i in (11, 35) else "Пластина"
        self.oval([(1.2, .115, .082, .004), (1.27, .142, .1, .008), (1.36, .168, .108, .01), (1.43, .168, .098, .004),
                   (1.48, .11, .075, -.004), (1.505, .055, .05, -.006)], 24, seam, "Spine2")
        for s in (-1, 1):
            # Грудная пластина и лопатка.
            tip = lambda p, d, s=s: V((p.x, p.y, p.z + .1 * p.x * s))
            self.part("Spine2").ball(V((.08 * s, -.078, 1.4)), (.09, .031, .056), "Пластина", tip, 14, 28)
            self.part("Spine2").ball(V((.08 * s, .088, 1.39)), (.07, .032, .085), "Пластина", tip, 14, 28)
        # Пояс гнётся: красная, синяя и красная полосы, вес переходит от таза к груди.
        chain = [("Hips", 1.03), ("Spine", 1.1), ("Spine1", 1.17), ("Spine2", 1.24)]

        def bend(p):
            z = p.z / K
            for (low, a), (high, b) in zip(chain, chain[1:]):
                if z <= b:
                    t = smooth((z - a) / (b - a))
                    return {low: 1 - t, high: t}
            return {"Spine2": 1}
        for low, high, wide, deep, color in [(1.015, 1.085, .116, .088, "Сустав"), (1.07, 1.14, .11, .084, "Пластина"),
                                             (1.125, 1.225, .112, .084, "Сустав")]:
            self.oval([(low, wide * .9, deep * .9, 0), (low + .008, wide, deep, .002), (mix(low, high, .5), wide * 1.02, deep * 1.03, .003),
                       (high - .008, wide, deep, .002), (high, wide * .9, deep * .9, 0)], 14, color, bend)
        self.oval([(.845, .035, .06, 0), (.875, .085, .085, 0), (.93, .12, .1, -.004), (.99, .124, .096, 0),
                   (1.035, .114, .085, 0), (1.04, .09, .06, 0)], 22, seam, "Hips")

    def limb(self, bone, points, sizes, flat=1, outward=None, sides=24, seams=()):
        ends = [points[0], points[0].lerp(points[1], .12), *points[1:-1], points[-1].lerp(points[-2], .1), points[-1]]
        radii = [sizes[0] * .62, sizes[0], *sizes[1:-1], sizes[-1], sizes[-1] * .62]
        mesh, count = self.part(bone), 30
        path, widths = spline(ends, count), spline(radii, count)
        mesh.tube(path, widths, "Пластина", sides, count, flat, outward)
        for face, _ in enumerate(mesh.colors):
            if face < (count - 1) * sides and face % sides in seams and 4 <= face // sides <= count - 6:
                mesh.colors[face] = "Шов"

    def joint(self, bone, at, r, color="Сустав"):
        self.part(bone).ball(at, (r, r, r), color, rows=10, sides=18)

    def arm(self, name, s):
        at = lambda x, y, z: V((x * s, y, z))
        up = lambda p: V((0, 0, 1))
        self.part(name + "Shoulder").tube([at(.04, -.03, 1.478), at(.1, -.02, 1.492), at(.155, 0, 1.487)], [.018, .03, .022],
                                          "Пластина", 14, 16)
        self.joint(name + "Arm", at(.178, .015, 1.447), .058)
        self.part(name + "Arm").ball(at(.205, .012, 1.462), (.06, .058, .05), "Пластина", rows=14, sides=24)
        self.limb(name + "Arm", [at(.235, .014, 1.447), at(.32, .008, 1.45), at(.43, .015, 1.45)], [.044, .05, .034],
                  outward=up, seams=(6,))
        self.joint(name + "ForeArm", at(.455, .015, 1.45), .035)
        self.limb(name + "ForeArm", [at(.48, .014, 1.45), at(.55, .01, 1.45), at(.695, .001, 1.446)], [.035, .044, .024],
                  outward=up, seams=(6,))
        self.joint(name + "Hand", at(.715, 0, 1.445), .024)
        self.part(name + "Hand").tube([at(.725, 0, 1.445), at(.75, -.002, 1.444), at(.785, 0, 1.442), at(.816, .002, 1.44)],
                                      [.02, .034, .041, .036], "Пластина", 16, 14, .45, up)
        for finger in FINGERS:
            for i in (1, 2, 3):
                bone = f"{name}Hand{finger}{i}"
                head, tail = (p / K for p in BASE[bone][1:])
                r = (.0135 if finger == "Thumb" else .0115) * (1.06 - .1 * i)
                self.joint(bone, head, r * .98, "Сустав" if i == 1 else "Пластина")
                self.part(bone).tube([head, head.lerp(tail, .5), tail], [r, r, r * .8], "Пластина", 8, 7)

    def leg(self, name, s):
        at = lambda x, y, z: V((x * s, y, z))
        front = lambda p: V((0, -1, 0))
        self.joint(name + "UpLeg", at(.094, .005, .925), .07)
        self.limb(name + "UpLeg", [at(.104, .004, .9), at(.108, -.006, .76), at(.098, -.004, .555)], [.066, .072, .046],
                  outward=front, seams=(5, 12))
        self.joint(name + "Leg", at(.096, -.002, .508), .045)
        self.part(name + "Leg").ball(at(.096, -.036, .51), (.032, .022, .042), "Пластина", rows=12, sides=20)
        self.limb(name + "Leg", [at(.097, .002, .478), at(.1, .016, .37), at(.1, .024, .125)], [.043, .054, .03],
                  outward=front, seams=(5, 12))
        self.joint(name + "Foot", at(.1, .026, .094), .034)

        def sole(profile, weight, count):
            y, wide, high = [spline([p[k] for p in profile], count) for k in range(3)]
            self.part(weight).rings([[V(((.1 - .08 * min(0, a)) * s + cos(tau * i / 24) * w, a,
                                         max(.001, h * (.5 + .56 * sin(tau * i / 24))))) for i in range(24)]
                                     for a, w, h in zip(y, wide, high)], "Пластина")
        sole([(.088, .014, .045), (.074, .03, .07), (.03, .036, .088), (-.04, .042, .066), (-.1, .047, .048)], name + "Foot", 16)
        self.part(name + "ToeBase").tube([at(.066, -.112, .024), at(.109, -.112, .026), at(.152, -.112, .022)],
                                         [.018, .023, .016], "Сустав", 12, 12)
        sole([(-.122, .046, .046), (-.15, .046, .04), (-.18, .036, .032), (-.194, .014, .02)], name + "ToeBase", 12)


# Движения. Поворот вокруг X на плюс ведёт опущенную ногу назад, а корпус наклоняет вперёд.

def turn(x=0, y=0, z=0):
    return Quaternion((0, 0, 1), radians(z)) @ Quaternion((1, 0, 0), radians(x)) @ Quaternion((0, 1, 0), radians(y))


def move(clip):
    """Поза от доли движения: повороты костей относительно T-позы и сдвиг таза. Между кадрами пака — плавно."""
    frames, grip = MOVES["clips"][clip]["frames"], MOVES["clips"][clip]["grip"]
    hand = {}
    for name, s in SIDES.items():
        for finger in FINGERS:
            for i in (1, 2, 3):
                hand[f"{name}Hand{finger}{i}"] = turn(0, 0, -grip * .4 * s) if finger == "Thumb" else turn(0, grip * s)

    def pose(t):
        at = t * (len(frames) - 1)
        k = min(int(at), len(frames) - 2)
        a, b = frames[k], frames[k + 1]
        bones = {bone: Quaternion(q).slerp(Quaternion(b["bones"][bone]), at - k) for bone, q in a["bones"].items()}
        return bones | hand, V(a["hips"]).lerp(V(b["hips"]), at - k)
    return pose


# Движения, которых в паке нет. Они начинаются и кончаются позой покоя, ступни всё время на местах.

class Posed:
    """Поза, которую можно править по точкам: куда опустился таз, куда тянется рука."""

    def __init__(self, bones, offset):
        self.total, self.head, self.offset = {}, {}, offset
        for bone, (parent, head, _) in BONES.items():
            own = bones.get(bone, Quaternion())
            self.total[bone] = self.total[parent] @ own if parent else own
            self.head[bone] = (self.head[parent] + self.total[parent] @ (head - BONES[parent][1])) if parent else head + offset

    def bones(self):
        return {bone: self.total[parent].inverted() @ self.total[bone] if parent else self.total[bone]
                for bone, (parent, _, _) in BONES.items()}

    def reach(self, first, second, end, goal, pole):
        """Сгибает две кости так, чтобы конец второй пришёл в `goal`, а сустав смотрел в сторону `pole`."""
        start, near, far = self.head[first], BONES[second][1] - BONES[first][1], BONES[end][1] - BONES[second][1]
        way = goal - start
        span = min(way.length, (near.length + far.length) * .995)
        way.normalize()
        along = (near.length ** 2 - far.length ** 2 + span ** 2) / (2 * span)
        side = (pole - way * pole.dot(way)).normalized()
        joint = start + way * along + side * max(0, near.length ** 2 - along ** 2) ** .5
        for bone, rest, to in ((first, near, joint - start), (second, far, start + way * span - joint)):
            self.total[bone] = (self.total[bone] @ rest).rotation_difference(to) @ self.total[bone]


def lowered(base, drop, back, tilt, lean):
    """Поза покоя с опущенным тазом: колени сгибаются, корпус наклоняется, взгляд остаётся впереди."""
    bones, offset = base
    bones = dict(bones)
    stand = Posed(bones, offset)
    bones["Hips"] = turn(tilt) @ bones["Hips"]
    for bone in ("Spine", "Spine1", "Spine2"):
        bones[bone] = turn(lean / 3) @ bones[bone]
    bones["Head"] = turn(-.6 * (tilt + lean)) @ bones["Head"]
    posed = Posed(bones, offset + V((0, back, -drop)))
    for name, s in SIDES.items():
        for bone in ("UpLeg", "Leg", "Foot", "ToeBase"):
            posed.total[name + bone] = stand.total[name + bone]
        posed.reach(name + "UpLeg", name + "Leg", name + "Foot", stand.head[name + "Foot"], V((.35 * s, -1, .1)))
    return posed


def along(keys, t):
    """Значение по опорным точкам `(время, число)`, между ними — плавно."""
    for (a, p), (b, q) in zip(keys, keys[1:]):
        if t <= b:
            return p + (q - p) * smooth((t - a) / (b - a))
    return keys[-1][1]


def grab(posed, name, goal, share):
    """Ведёт кисть от её места к точке `goal`; локоть смотрит вниз и наружу."""
    if share <= 0:
        return
    hand = name + "Hand"
    upper = posed.total[name + "ForeArm"]
    # Где кисть сейчас: плечо могло сдвинуться вместе с корпусом.
    elbow = posed.head[name + "Arm"] + posed.total[name + "Arm"] @ (BONES[name + "ForeArm"][1] - BONES[name + "Arm"][1])
    now = elbow + upper @ (BONES[hand][1] - BONES[name + "ForeArm"][1])
    posed.reach(name + "Arm", name + "ForeArm", hand, now.lerp(goal, share), V((.6 * SIDES[name], .7, -.5)))
    turned = upper.rotation_difference(posed.total[name + "ForeArm"])
    for bone in BONES:
        if bone.startswith(hand):
            posed.total[bone] = posed.total[name + "ForeArm"] @ upper.inverted() @ posed.total[bone]


def crouch(t):
    """Садится на корточки, локти на коленях, дышит и встаёт."""
    low = along(((0, 0), (.3, 1), (.7, 1), (1, 0)), t)
    breath = .12 * sin(tau * (t - .3) / .4) * (.3 < t < .7)
    posed = lowered(move("Покой")(0), 6.2 * low + breath, 1.7 * low, 14 * low, 26 * low)
    for name, s in SIDES.items():
        knee = posed.head[name + "UpLeg"] + posed.total[name + "UpLeg"] @ (BONES[name + "Leg"][1] - BONES[name + "UpLeg"][1])
        grab(posed, name, knee + V((-.9 * s, -2.6, .6)), low)
    return posed.bones(), posed.offset


def interact(t):
    """Наклоняется к предмету перед собой, берёт его правой рукой, подносит к груди и выпрямляется."""
    low = along(((0, 0), (.35, 1), (.48, 1), (.75, 0), (1, 0)), t)
    share = along(((0, 0), (.3, 1), (.85, 1), (1, 0)), t)
    lift = along(((0, 0), (.48, 0), (.75, 1), (1, 1)), t)
    posed = lowered(move("Покой")(0), 3.4 * low, 1.9 * low, 22 * low, 42 * low)
    grab(posed, "Right", V((-1.6, -7.6, 3.4)).lerp(V((-1.4, -5.4, 17.6)), lift), share)
    return posed.bones(), posed.offset


# Имя: (поза от доли движения, сколько шагов между кадрами, повторяется ли по кругу).
FPS = MOVES["fps"]
CLIPS = {name: (move(name), len(clip["frames"]) - 1, clip["loops"]) for name, clip in MOVES["clips"].items()}
CLIPS |= {"Приседание": (crouch, 30, False), "Взаимодействие": (interact, 22, False)}
