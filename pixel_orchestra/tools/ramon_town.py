"""Собирает `assets/ramon/town.txt`: кварталы от усадьбы до улицы Ленина, 9.

    python tools/ramon_town.py папка

В папку складываются ответы серверов, со второго раза они берутся оттуда. Нужны numpy и Pillow.
Контуры © участники OpenStreetMap (ODbL). Высоты — Terrain Tiles. Оси и масштаб те же, что у
`plan.txt`, и собирать его нужно раньше: улицы, которые там уже есть, сюда не попадают.

Дома пока — коробки. Место, размер и поворот у них с карты, а высота, если в OSM нет этажей,
подобрана по площади (`storeys`). Деревьев на карте нет: густота задана по виду участка (`GREEN`).
Тротуары и заборы игра ставит сама (`world/ramon/walks.rs` и `yards.rs`), а Центральная площадь
описана вручную в `assets/ramon/square.txt`.
"""
import json, math, pathlib, sys, urllib.parse

import numpy as np

from ramon_plan import GRID, HOUSES, ROADS, box, fetch, heights, in_oval, metres, plan, rounded, GATE, DOTS, CORNER, NORTH

# Полоса вокруг ломаной в точках плана. Те же числа — в `world/ramon/plan.rs`.
ROUTE = [(-459, -1536), (-4110, -2921), (-6873, -3973), (-12526, -6376)]
REACH = 2100
# Узлы сетки высот: от и до, вместе с усадьбой.
LOW, HIGH = (-246, -149), (60, 60)

WIDE = ROADS | {"secondary": 84, "tertiary": 74, "track": 30, "pedestrian": 40}
STOREY = 31                            # точек в этаже, около трёх метров
LENIN_9 = 1521197704
GREEN = {"wood": 8, "cemetery": 6, "park": 5, "pitch": 0}
YARDS = 2                              # густота во дворах и вдоль улиц
SMALLEST = 26                          # тоньше 2,5 м коробку не ставим


def away(p):
    """Сколько от середины полосы: внутри меньше единицы."""
    def near(a, b):
        way = (b[0] - a[0], b[1] - a[1])
        part = ((p[0] - a[0]) * way[0] + (p[1] - a[1]) * way[1]) / (way[0] ** 2 + way[1] ** 2)
        part = min(1, max(0, part))
        return math.dist(p, (a[0] + way[0] * part, a[1] + way[1] * part))
    return min(near(a, b) for a, b in zip(ROUTE, ROUTE[1:])) / REACH


def is_inside(p, ring):
    found = False
    for (ax, ay), (bx, by) in zip(ring, ring[1:] + ring[:1]):
        if (ay > p[1]) != (by > p[1]) and p[0] < (bx - ax) * (p[1] - ay) / (by - ay) + ax:
            found = not found
    return found


def area(ring):
    return abs(sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(ring, ring[1:] + ring[:1]))) / 2


def merged(values):
    """Линии сетки. Соседние ближе полутора метров сливаются в одну."""
    lines = []
    for value in sorted(values):
        if not lines or value - lines[-1] > 16:
            lines.append(value)
    return lines


def blocks(ring):
    """Дом коробками: (середина, размер, поворот). Буква «Г» или «П» — несколько коробок."""
    middle, size, angle = box(ring)
    if area(ring) > 0.8 * size[0] * size[1]:
        return [(middle, size, angle)]
    c, s = math.cos(math.radians(angle)), math.sin(math.radians(angle))
    turned = [(x * c + y * s, y * c - x * s) for x, y in ring]
    xs, ys = (merged(p[axis] for p in turned) for axis in (0, 1))
    full = {(i, j) for i in range(len(xs) - 1) for j in range(len(ys) - 1)
            if is_inside(((xs[i] + xs[i + 1]) / 2, (ys[j] + ys[j + 1]) / 2), turned)}
    found = []
    while full:
        # Самый большой прямоугольник из оставшихся клеток.
        best = None
        for i, j in full:
            last = len(ys)
            k = i
            while (k, j) in full:
                m = j
                while m < last and (k, m) in full:
                    m += 1
                last = m
                k += 1
                part = (xs[k] - xs[i]) * (ys[last] - ys[j])
                if best is None or part > best[0]:
                    best = (part, i, j, k, last)
        _, i, j, k, m = best
        full -= {(a, b) for a in range(i, k) for b in range(j, m)}
        low, high = (xs[i], ys[j]), (xs[k], ys[m])
        x, y = (low[0] + high[0]) / 2, (low[1] + high[1]) / 2
        found.append(((x * c - y * s, x * s + y * c), (high[0] - low[0], high[1] - low[1]), angle))
    return found


def storeys(tags, size):
    """Этажи из OSM, а если их нет — на глаз: большой дом выше, сарай ниже."""
    levels = tags.get("building:levels", "0")
    if levels.isdigit() and int(levels) > 0:
        return int(levels)
    metres = size / DOTS ** 2
    if tags["building"] == "apartments":
        return 3
    return 2 if metres > 300 else 1 if metres > 40 else 0.7


def main():
    folder = pathlib.Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    assets = pathlib.Path(__file__).parent.parent / "assets/ramon"
    where = "(51.9020,39.3250,51.9245,39.3520)"
    kinds = ("highway", "building", "landuse", "leisure", "natural", "amenity", "place")
    query = "[out:json][timeout:120];(" + "".join(f"way{where}[{kind}];" for kind in kinds) + ");out geom;"
    data = urllib.parse.urlencode({"data": query}).encode()
    osm = json.loads(fetch(folder, "town.json", "https://overpass-api.de/api/interpreter", data).read_text("utf8"))
    write = lambda points: " ".join(f"{round(x)} {round(y)}" for x, y in points)
    known = set((assets / "plan.txt").read_text("utf8").splitlines())
    lines, houses, greens = [], [], []
    for way in osm["elements"]:
        tags, points = way.get("tags", {}), way.get("geometry")
        if way["type"] != "way" or not points:
            continue
        points = [plan(metres(p)) for p in points]
        if tags.get("place") == "square":
            continue
        kind = tags.get("highway")
        if kind in WIDE:
            surface = "path" if kind in ("footway", "path", "track", "pedestrian") else "road"
            line = lambda points: f"way {surface} {WIDE[kind]} {write(points)}"
            road = rounded(points)
            # Внутри овала дороги сверены со снимком вручную, поэтому остаются прежними.
            if line(road) in known or any(in_oval(p) for p in road):
                continue
            part = []
            for a, b in zip(road, road[1:]):
                if min(away(a), away(b), away(((a[0] + b[0]) / 2, (a[1] + b[1]) / 2))) < 1.35:
                    part = part or [a]
                    part.append(b)
                elif part:
                    lines.append(line(part))
                    part = []
            if part:
                lines.append(line(part))
        elif "building" in tags:
            ring = points[:-1]
            middle = tuple(np.mean(ring, 0))
            if way["id"] in HOUSES or in_oval(middle) or away(middle) > 0.97:
                continue
            tone = "mark" if way["id"] == LENIN_9 else "big" if area(ring) > 300 * DOTS ** 2 else "small"
            high = round(storeys(tags, area(ring)) * STOREY)
            for middle, size, angle in blocks(ring):
                w, d = (round(v) for v in size)
                if min(w, d) < SMALLEST:
                    continue
                # Квадрат модель не повернула бы.
                w += w == d
                houses.append(f"block {tone} {high} {round(middle[0]) - w // 2} {round(middle[1]) - d // 2} {w} {d} {round(angle)}")
        elif tags.get("amenity") == "parking" and away(points[0]) < 1.3 and not in_oval(points[0], 1.25):
            lines.append(f"area road {write(points)}")
        else:
            green = next((tags[key] for key in ("natural", "leisure", "landuse") if tags.get(key) in GREEN), None)
            if green and min(map(away, points)) < 1.3:
                greens.append((GREEN[green], points))
                if green == "pitch":
                    lines.append(f"area lawn {write(points)}")
    lines += sorted(houses)
    ground = heights(folder, 2)
    zero = ground(*GATE)

    def metres_at(x, y):
        east, north = (x - CORNER[0]) / DOTS, (y - CORNER[1]) / DOTS
        return GATE[0] + NORTH[1] * east + NORTH[0] * north, GATE[1] - NORTH[0] * east + NORTH[1] * north

    lines.append(f"heights {GRID} {LOW[0]} {LOW[1]} {HIGH[0] - LOW[0] + 1} {HIGH[1] - LOW[1] + 1}")
    for j in range(LOW[1], HIGH[1] + 1):
        row = (round((ground(*metres_at(i * GRID, j * GRID)) - zero) * DOTS) for i in range(LOW[0], HIGH[0] + 1))
        lines.append(" ".join(map(str, row)))
    lines.append("trees")
    for j in range(LOW[1], HIGH[1]):
        row = ""
        for i in range(LOW[0], HIGH[0]):
            middle = ((i + 0.5) * GRID, (j + 0.5) * GRID)
            thick = 9
            if away(middle) < 1:
                thick = next((thick for thick, ring in greens if is_inside(middle, ring)), YARDS)
            row += str(thick)
        lines.append(row)
    head = "# Собрано tools/ramon_town.py. Контуры © участники OpenStreetMap (ODbL), высоты — Terrain Tiles.\n"
    (assets / "town.txt").write_text(head + "\n".join(lines) + "\n", "utf8", newline="\n")
    print(len(houses), "коробок,", sum(line.startswith("way") for line in lines), "дорог")


if __name__ == "__main__":
    main()
