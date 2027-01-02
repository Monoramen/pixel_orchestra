"""Собирает `assets/ramon/plan.txt`: дороги, участки, здания и высоты усадьбы в Рамони.

    python tools/ramon_plan.py папка [папка_со_снимками]

В папку складываются ответы серверов, со второго раза они берутся оттуда. Нужны numpy и Pillow.
Контуры © участники OpenStreetMap (ODbL). Высоты — Terrain Tiles.
То, чего в OSM нет, отмечено по спутниковому снимку Яндекс Карт на глаз: `BY_EYE`, `ROWS`, `DRAWN`.
Густота деревьев считается по снимкам `east.jpg`, `west.jpg`, `whole.jpg` (см. `PHOTOS`).
Самих снимков в игре нет. Без них берётся прежняя густота из `plan.txt`.
"""
import json, math, pathlib, sys, urllib.parse, urllib.request
import numpy as np
from PIL import Image

LAT, LON = 51.90811, 39.34049          # дворец
DOTS = 10.5                            # точек плана на метр
GATE = (-57.0, 29.0)                   # ворота, метры от дворца на восток и на север
NORTH = (0.891, -0.453)                # север плана: от ворот к дворцу
CORNER = (136.0, 97.0)                 # ворота на плане
GRID, HALF = 64, 60                    # шаг сетки высот и половина её стороны в клетках
# Обведённая область: середина в метрах от ворот вдоль осей плана и полуоси.
OVAL = (-10.7, -1.0, 168.0, 312.0)

# Ширина дорог в точках: улица 5 м, проезд 3 м, дорожка 2,5 м, тропа 1,5 м.
ROADS = {"residential": 54, "unclassified": 48, "service": 34, "footway": 26, "path": 16}

# Снимки: метров в точке и где на снимке дворец.
PHOTOS = {"east.jpg": (0.4664, (741, 387)), "west.jpg": (0.4664, (1270, 577)), "whole.jpg": (0.9328, (814, 415))}
PANEL = 332                            # левее на снимках меню сайта

# Точки снимка `east.jpg`.
BY_EYE = {
    "lot": [
        [(700, 40), (760, 60), (905, 85), (1060, 185), (1045, 215), (1000, 195), (890, 130), (790, 95), (705, 100)],
        [(780, 200), (900, 228), (890, 250), (800, 235)],
        [(1055, 440), (1090, 445), (1075, 500), (1030, 540), (1000, 530), (1040, 480)],
    ],
    "road": [
        [(700, 130), (800, 150), (930, 205), (920, 215), (780, 180), (700, 165)],
        [(376, 370), (431, 375), (521, 500), (526, 550), (481, 510), (411, 450)],
        [(111, 195), (211, 230), (241, 270), (171, 265), (101, 230)],
    ],
}
ROWS = [  # ряды деревьев и кустов: шаг в точках плана и что растёт
    ("bush", 42, [(705, 125), (925, 210)]), ("bush", 42, [(735, 100), (985, 200)]),
]
# То же сразу в точках плана.
DRAWN = [
    # Лужайка с партерами, двор служб и двор перед дворцом.
    "area lawn -440 -930 -530 -110 690 -110 640 -765",
    "area brick -470 300 -130 300 -130 352 -300 352 -300 624 -470 624",
    "area lawn -438 352 -338 352 -338 588 -438 588",
    "area gravel -188 590 -112 590 -112 668 -144 668 -144 780 -188 780",
    # Аллеи и стриженые кусты вокруг лужайки, липы вдоль улиц.
    "row tree 100 -470 -860 -505 -130", "row bush 48 -400 -900 -455 -140",
    "row tree 100 650 -720 670 -130", "row bush 48 600 -730 620 -140",
    "row bush 48 -390 -905 70 -835", "row bush 48 190 -815 590 -755",
    "row bush 48 -440 -140 70 -140", "row bush 48 200 -140 610 -140",
    "row tree 105 -560 -1960 -545 -1100", "row tree 105 640 -2200 650 -1450",
    "row tree 105 -520 -2050 70 -2190",
    # Терраса спускается к дороге длинной лестницей.
    "way path 26 136 1638 190 1668 330 1668 420 1650 600 1240",
    # Главная аллея парка на снимке шириной 4,5 м, дорожки через лужайку по бокам от неё — 1,7 м.
    "way path 46 119 -1256 119 -1105 120 -1045 125 -941 129 -830 130 -797 137 -160 138 -110 137 -62 136 -15",
    "way path 18 -43 -112 -46 -892", "way path 18 296 -112 292 -840",
    # Выходы парка: южная и восточная дорожки за стеной шире и доходят до улиц.
    "way path 26 110 -2248 110 -2400", "area gravel 62 -2286 161 -2286 161 -2390 62 -2390",
    "area gravel 706 -1335 880 -1335 880 -1398 706 -1398",
    # Улицы шире, чем в `ROADS`, и их середина сдвинута; вдоль них тротуары.
    "way road 140 -760 -2160 -748 -2050 -731 -1850 -699 -1400 -670 -1130 -645 -700 -650 -250 -670 -60",
    "way path 18 -655 -1850 -620 -1400 -591 -1130 -567 -700 -580 -250 -600 -70",
    "way road 108 -850 -2140 -760 -2180 -530 -2240 110 -2410 510 -2535 692 -2600",
    "way path 20 -650 -2106 -562 -2146 46 -2314 174 -2338 638 -2455",
    "way road 64 -600 -20 136 -22 530 -36 700 -32",
    "way path 20 746 -60 742 -590", "way path 20 742 -820 736 -1800",
    # Круг перед дворцом раскрывается к воротам, от него дорожки к корпусам, двору служб и проходу.
    "area gravel 10 290 75 190 105 110 165 110 200 180 290 300",
    "area gravel 40 570 230 570 230 610 40 610",
    "way path 40 290 310 430 255 590 250", "way path 22 0 270 -60 252 -454 252 -454 310",
    "way path 30 -100 612 10 520", "area brick -140 300 -20 300 -20 352 -140 352",
]
HOUSES = {  # номер: (вид, этажей)
    640968643: ("grey", 1), 640968642: ("grey", 1), 640968641: ("red", 1),
    343755527: ("grey", 1), 1003860974: ("grey", 1), 243614629: ("grey", 1), 243614683: ("grey", 2),
    243614680: ("red", 2), 243614661: ("red", 2), 243614616: ("red", 2),
    346597759: ("grey", 1), 346597757: ("grey", 1), 449339007: ("grey", 2), 1319466668: ("red", 1),
    785090443: ("grey", 1), 785090444: ("red", 1), 785090441: ("red", 1), 785090431: ("grey", 1),
    640968639: ("grey", 1), 640968640: ("grey", 1), 785090433: ("red", 1), 346597758: ("grey", 1),
}


FENCES = (288180927, 272236768, 272236770)
YARD = (131, 412)                      # середина круглого двора
RING = (119, -1381)                    # клумба парка, дорожка вокруг неё шире остальных


def disc(radius, middle=YARD):
    turns = (math.tau * i / 40 for i in range(40))
    return [(middle[0] + radius * math.cos(a), middle[1] + radius * math.sin(a)) for a in turns]


def fetch(folder, name, url, data=None):
    file = folder / name
    if not file.exists():
        request = urllib.request.Request(url, data, {"User-Agent": "map-reader/1.0"})
        file.write_bytes(urllib.request.urlopen(request, timeout=90).read())
    return file


def metres(point):
    return ((point["lon"] - LON) * 111320 * math.cos(math.radians(LAT)), (point["lat"] - LAT) * 111320)


def metres_of(point):
    scale, (x, y) = PHOTOS["east.jpg"]
    return ((point[0] - x) * scale - 1, (y - point[1]) * scale - 7)


def crowns(folder):
    """Доля тёмной зелени вокруг точки: у крон она темнее и пестрее, чем у газона."""
    masks = []
    for name, (scale, middle) in PHOTOS.items():
        photo = np.array(Image.open(folder / name).convert("RGB"), float)
        red, green, blue = photo[..., 0], photo[..., 1], photo[..., 2]
        dark = (green >= red - 4) & (green >= blue - 6) & (photo.mean(-1) < 78)
        masks.append((dark, scale, middle))

    def at(east, north):
        for dark, scale, (x, y) in masks:
            u, v = round(x + (east + 1) / scale), round(y - (north + 7) / scale)
            reach = max(2, round(3.5 / scale))
            if u - reach > PANEL and v - reach >= 45 and u + reach < dark.shape[1] and v + reach < dark.shape[0] - 14:
                return dark[v - reach:v + reach + 1, u - reach:u + reach + 1].mean()
        return 0.7
    return at


def plan(point):
    x, y = point[0] - GATE[0], point[1] - GATE[1]
    return (CORNER[0] + DOTS * (NORTH[1] * x - NORTH[0] * y), CORNER[1] + DOTS * (NORTH[0] * x + NORTH[1] * y))


def in_oval(p, reach=1.0):
    e, n = (p[0] - CORNER[0]) / DOTS - OVAL[0], (p[1] - CORNER[1]) / DOTS - OVAL[1]
    return math.hypot(e / OVAL[2], n / OVAL[3]) < reach


def nudged(p):
    """Дорожка к юго-восточному углу парка: на снимке она у самого угла стены, а в OSM на 1,6 м западнее."""
    near = max(0, 1 - abs(p[1] + 2320) / 130) if 540 < p[0] < 700 else 0
    return (p[0] + 17 * min(1, near * 1.5), p[1])


def rounded(points):
    """Срезает углы дороги, но не дальше чем на 24 точки: перекрёстки остаются на месте."""
    for _ in range(3):
        smooth = [points[0]]
        for i, (a, b) in enumerate(zip(points, points[1:])):
            part = min(0.25, 24 / max(1, math.dist(a, b)))
            near = lambda t: (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)
            smooth += ([near(part)] if i else []) + ([near(1 - part)] if i < len(points) - 2 else [])
        points = smooth + [points[-1]]
    return points


def box(points):
    """Самый тесный прямоугольник, повёрнутый к ближайшей оси плана."""
    points, best = np.array(points), None
    for angle in np.radians(np.arange(-45, 45, 1.0)):
        turn = np.array([[math.cos(angle), math.sin(angle)], [-math.sin(angle), math.cos(angle)]])
        turned = points @ turn.T
        low, high = turned.min(0), turned.max(0)
        area = np.prod(high - low)
        if best is None or area < best[0]:
            best = (area, turn.T @ ((low + high) / 2), high - low, math.degrees(angle))
    _, middle, size, angle = best
    return middle, size, angle


def heights(folder, reach=1):
    """Высота над морем по метрам от дворца. `reach` — сколько тайлов брать в каждую сторону."""
    zoom, side, count = 14, 256, 2 * reach + 1
    n = 2 ** zoom
    x = (LON + 180) / 360 * n
    y = (1 - math.asinh(math.tan(math.radians(LAT))) / math.pi) / 2 * n
    x0, y0 = int(x) - reach, int(y) - reach
    sea = np.zeros((count * side, count * side))
    for i in range(count):
        for j in range(count):
            url = f"https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{zoom}/{x0 + i}/{y0 + j}.png"
            tile = np.array(Image.open(fetch(folder, f"t_{x0 + i}_{y0 + j}.png", url)).convert("RGB"), float)
            sea[j * side:(j + 1) * side, i * side:(i + 1) * side] = tile @ [256, 1, 1 / 256] - 32768
    dot = 40075016.7 * math.cos(math.radians(LAT)) / n / side

    def at(east, north):
        u, v = (x - x0) * side + east / dot, (y - y0) * side - north / dot
        i, j = int(u), int(v)
        f, g = u - i, v - j
        return (sea[j, i] * (1 - f) + sea[j, i + 1] * f) * (1 - g) + (sea[j + 1, i] * (1 - f) + sea[j + 1, i + 1] * f) * g
    return at


def main():
    folder = pathlib.Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    query = "[out:json][timeout:60];way(243614657)->.p;(way(around.p:450);relation(around.p:350)[building];);out geom;"
    data = urllib.parse.urlencode({"data": query}).encode()
    osm = json.loads(fetch(folder, "osm.json", "https://overpass-api.de/api/interpreter", data).read_text("utf8"))
    lines, notes = [], []
    write = lambda points: " ".join(f"{round(x)} {round(y)}" for x, y in points)
    for way in osm["elements"]:
        tags, points = way.get("tags", {}), way.get("geometry")
        if way["type"] != "way" or not points:
            continue
        points = [plan(metres(p)) for p in points]
        if not any(in_oval(p, 1.25) for p in points):
            continue
        kind = tags.get("highway")
        if kind in ROADS:
            # Круг перед дворцом посыпан тем же камнем, что и весь двор.
            is_yard = all(math.dist(p, YARD) < 240 for p in points)
            surface = "path" if kind in ("footway", "path") or is_yard else "road"
            road = rounded(points)
            if kind == "footway":
                road = [nudged(p) for p in road]
            lines.append(f"way {surface} {ROADS[kind]} {write(road)}")
        elif way["id"] in FENCES:
            lines.append(f"fence {write(points)}")
        elif tags.get("amenity") == "parking":
            lines.append(f"area road {write(points)}")
        elif "building" in tags:
            middle, size, angle = box(points)
            notes.append((way["id"], [round(v) for v in middle], [round(v) for v in size], round(angle), tags.get("name", "")))
            if way["id"] in HOUSES:
                roof, floors = HOUSES[way["id"]]
                low = middle - size / 2
                lines.append(f"house {roof} {floors} {round(low[0])} {round(low[1])} {round(size[0])} {round(size[1])}")
    for kind, areas in BY_EYE.items():
        lines += [f"area {kind} {write(plan(metres_of(p)) for p in area)}" for area in areas]
    for kind, step, row in ROWS:
        lines.append(f"row {kind} {step} {write(plan(metres_of(p)) for p in row)}")
    lines += [f"area gravel {write(disc(186))}", "area gravel -112 600 330 600 330 700 -112 700"]
    lines += [f"area lawn {write(disc(136))}"] + DRAWN
    ring = disc(119, RING)
    lines.append(f"way path 36 {write(ring + ring[:1])}")
    ground = heights(folder)
    zero = ground(*GATE)
    lines.append(f"heights {GRID} {HALF}")
    for j in range(-HALF, HALF + 1):
        row = []
        for i in range(-HALF, HALF + 1):
            east, north = (i * GRID - CORNER[0]) / DOTS, (j * GRID - CORNER[1]) / DOTS
            x = GATE[0] + NORTH[1] * east + NORTH[0] * north
            y = GATE[1] - NORTH[0] * east + NORTH[1] * north
            row.append(str(round((ground(x, y) - zero) * DOTS)))
        lines.append(" ".join(row))
    out = pathlib.Path(__file__).parent.parent / "assets/ramon/plan.txt"
    if len(sys.argv) > 2:
        crown = crowns(pathlib.Path(sys.argv[2]))
        lines.append("trees")
        for j in range(-HALF, HALF):
            row = ""
            for i in range(-HALF, HALF):
                east, north = ((i + 0.5) * GRID - CORNER[0]) / DOTS, ((j + 0.5) * GRID - CORNER[1]) / DOTS
                x = GATE[0] + NORTH[1] * east + NORTH[0] * north
                y = GATE[1] - NORTH[0] * east + NORTH[1] * north
                row += str(min(9, int(crown(x, y) * 10)))
            lines.append(row)
    else:
        lines += ["trees"] + out.read_text("utf8").split("\ntrees\n")[1].split()
    head = "# Собрано tools/ramon_plan.py. Контуры © участники OpenStreetMap (ODbL), высоты — Terrain Tiles.\n"
    out.write_text(head + "\n".join(lines) + "\n", "utf8", newline="\n")
    # Дома из OSM внутри области, которых нет в `HOUSES`: дворец, ворота, корпуса и башня нарисованы отдельно.
    for note in notes:
        if note[0] not in HOUSES and in_oval(note[1]):
            print(*note)
    print(len(lines), "строк")


if __name__ == "__main__":
    main()
