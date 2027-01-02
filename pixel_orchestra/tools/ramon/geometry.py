"""Сечения ствола, кроны, камня и столярных деталей в одной сетке."""
from math import cos, sin, tau, sqrt
from mathutils import Vector


def generate(kind, rng):
    vertices, faces, colors = [], [], []
    rand = rng.uniform

    def face(indices, material):
        faces.append(indices)
        colors.append(material)

    def loft(rings, material):
        start = len(vertices)
        n = len(rings[0])
        face(list(reversed(range(start, start + n))), material)
        for row, ring in enumerate(rings):
            offset = len(vertices)
            vertices.extend(ring)
            if row:
                for i in range(n):
                    a, b = offset + i, offset + (i + 1) % n
                    shade = 1 if material == 0 and n == 9 and i % 3 == 0 else material
                    face([a - n, b - n, b, a], shade)
        face(list(range(offset, offset + n)), material)

    def branch(path):
        rings = []
        for j, (point, radius) in enumerate(path):
            direction = (path[min(j + 1, len(path)-1)][0] - path[max(j-1, 0)][0]).normalized()
            u = direction.cross(Vector((0, 1, 0))).normalized()
            v = direction.cross(u)
            rings.append([point + (u*cos(a) + v*sin(a))*radius*rand(.84, 1.16)
                          for a in [i*tau/9 for i in range(9)]])
        loft(rings, 0)

    def mass(center, radius, height, material, stone=False):
        n = 7 if stone else 11
        phase = rand(0, tau)
        rings = []
        for z, width in ([(-.6, .84), (.1, 1), (.84, .73), (1, .38)] if stone else
                         [(-.95, .32), (-.6, .87), (.12, 1), (.73, .76), (1, .26)]):
            ring = []
            for i in range(n):
                a = phase + i*tau/n + rand(-.13, .13)
                r = radius*width*rand(.8, 1.18)
                ring.append(center + Vector((cos(a)*r, sin(a)*r*.82, height*(z+rand(-.14, .14)))))
            rings.append(ring)
        loft(rings, material)

    def tuft(center, r):
        mass(center, r*.83, r*.68, 2)
        for _ in range(rng.randint(85, 105)):
            a, z = rand(0, tau), rand(-.85, 1)
            w = sqrt(1-z*z)
            p = center + Vector((cos(a)*w, sin(a)*w*.83, z*.8))*r*rand(.78, 1.07)
            size = r*rand(.12, .26)
            mass(p, size, size*.82, rng.choice([2, 2, 3, 3, 4]))

    if kind == "oak":
        base = Vector((0, 0, 0))
        bend = Vector((rng.choice([-2, 2]), 0, 19))
        branch([(base, 6), (bend*.26, 4.6), (bend, 3.8), (Vector((0, 0, 47)), 2)])
        for i in range(7):
            a = i*tau/7
            tip = Vector((cos(a), sin(a), 0))*rand(7, 11)
            branch([(bend*.48, 2.4), (tip*.49 + Vector((0, 0, 2)), 2), (tip, .45)])
        for x, z in [(-22, 36), (22, 37), (-9, 38), (9, 36), (-24, 50), (24, 51),
                     (0, 48), (-14, 59), (14, 60), (-6, 71), (7, 72), (0, 62)]:
            p = Vector((x+rand(-2, 2), rand(-7, 7), z+rand(-2, 2)))
            elbow = bend.lerp(p, .56) + Vector((x*.08, 0, -2))
            branch([(bend, 2.6), (elbow, 1.9), (p, .6)])
            tuft(p, rand(9, 11.5))
    elif kind == "bush":
        for x, y, z in [(-6, 0, 5), (5, -1, 5), (0, 3, 10), (-1, -4, 6)]:
            tuft(Vector((x, y, z)), rand(4.5, 6.2))
    elif kind == "rock":
        for x, y, r in [(-1, 1, 5), (4, -2, 3.3), (-5, -2, 2.5)]:
            mass(Vector((x, y, r*.5)), r, r*rand(.75, 1.1), rng.choice([5, 6]), True)
    elif kind == "fence":
        def plank(x, y, z, w, d, h, cap, color):
            rings = []
            for up, inset in [(0, 0), (h-cap, 0), (h, cap*.45)]:
                rings.append([(x+i*(w-inset), y+j*(d-inset), z+up)
                              for i, j in [(-1,-1), (1,-1), (1,1), (-1,1)]])
            loft(rings, color)

        for x in (-16, 0, 16):
            plank(x, 0, 0, 1.6, 1.6, 17, 2, 0)
        for x in (-11, -5, 5, 11):
            plank(x, 0, 1, 1.42, .48, rand(12, 14), 1.6, rng.choice([0, 1]))
        for z in (3, 10):
            plank(0, -1, z, 16, .6, 1.9, .35, 1)
        return vertices, faces, colors
    else:
        raise ValueError(kind)
    # Поворот локальных осей к камере. Забор выше уже задан по оси плана.
    return [((x-y)/sqrt(2), (x+y)/sqrt(2), z) for x, y, z in vertices], faces, colors
