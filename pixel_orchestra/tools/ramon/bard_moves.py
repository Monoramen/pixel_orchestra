"""Движения, которые есть только у музыканта: игра на лютне, слух и радость.

Устроены как в mannequin.py: поза от доли движения. Лютня в покое висит за спиной, а в руки её переносит `in_hands`.
"""
from math import pi, radians, sin, tau

from mathutils import Matrix

from heroine import mix
from mannequin import BONES, SIDES, V, along, grab, lowered, move, turn

# Сколько кадров музыкант достаёт лютню и сколько их в круге боя: вниз и вверх. Те же числа — в `folk::pose` игры.
DRAW, STRUM = 4, 8
# Лютня за спиной: нижний край, направление грифа и точка над струнами (см. bard.lute), всё в позе T.
START, NECK = V((.6, 4.4, 11.8)), V((-84, 0, 170)).normalized()
# Куда встаёт середина корпуса лютни и насколько гриф отклонён от вертикали влево от героя.
BELLY, TILT = V((-1.5, -4.1, 13.4)), radians(64)


def front():
    """Переносит лютню из-за спины на живот, струнами от героя. Всё относительно груди в позе T."""
    middle = START + NECK * 3
    lean = NECK.angle(V((0, 0, 1)))
    return Matrix.Translation(BELLY) @ Matrix.Rotation(TILT - lean, 4, "Y") @ Matrix.Rotation(pi, 4, "Z") @ Matrix.Scale(1.15, 4) @ Matrix.Translation(-middle)


def on_lute(up, aside, out):
    """Точка у струн: `up` — вдоль грифа от середины корпуса, `aside` — поперёк струн вверх, `out` — от героя."""
    neck = V((sin(TILT), 0, sin(pi / 2 - TILT)))
    across = V((-neck.z, 0, neck.x))
    return BELLY + neck * up + across * aside + V((0, -out, 0))


def with_chest(posed, place):
    return posed.head["Spine2"] + posed.total["Spine2"] @ (place - BONES["Spine2"][1])


def play(t):
    """Сначала кадры `DRAW`: руки тянутся к лютне. Потом круг боя: в начале удар вниз, в середине вверх."""
    frame = t * (DRAW + STRUM)
    share = min(1, (frame + 1) / DRAW)
    beat = max(0, frame - DRAW) / STRUM
    sway = sin(tau * beat)
    bones, offset = move("Покой")(0)
    bones = dict(bones)
    bones["Spine1"] = turn(3, 2 * sway, 0) @ bones["Spine1"]
    bones["Head"] = turn(7 + 4 * abs(sin(tau * beat)), 0, 12) @ bones["Head"]
    posed = lowered((bones, offset), .5 + .25 * abs(sway), .2, 0, 0)
    grab(posed, "Right", with_chest(posed, on_lute(-.9, 1.9 - 1.5 * sway, 1.9)), share)
    grab(posed, "Left", with_chest(posed, on_lute(6.6, -1.2, 1.2)), share)
    return posed.bones(), posed.offset


def listen(t):
    """Подносит ладонь к уху и чуть покачивает головой."""
    sway = sin(tau * t)
    bones, offset = move("Покой")(0)
    bones = dict(bones)
    bones["Spine1"] = turn(8, 5, 0) @ bones["Spine1"]
    bones["Head"] = turn(2, 10 + 3 * sway, 0) @ bones["Head"]
    posed = lowered((bones, offset), .5, .3, 0, 0)
    grab(posed, "Right", with_chest(posed, V((-4.2, -2.4, 21.2 + .2 * sway))), 1)
    return posed.bones(), posed.offset


def rejoice(t):
    """Дважды пружинит на ногах, руки взлетают вверх."""
    up = .5 - .5 * sin(tau * (2 * t + .25))
    posed = lowered(move("Покой")(0), 2.4 * (1 - up), .8 * (1 - up), 4 * (1 - up), 6 * (1 - up))
    for name, s in SIDES.items():
        grab(posed, name, posed.head["Spine2"] + V((mix(6.2, 5.4, up) * s, -1.8, mix(3.5, 9.5, up))), 1)
    return posed.bones(), posed.offset


MOVES = {"Игра": (play, DRAW + STRUM, False), "Слух": (listen, 24, True), "Радость": (rejoice, 24, True)}
