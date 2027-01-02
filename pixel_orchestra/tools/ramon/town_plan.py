"""Постройки вне усадьбы. Фильтр houses() и высоты цоколей из relief.rs."""
from dataclasses import dataclass
from pathlib import Path
import re

from estate_ground import Ground
from palace_ron import read

project = Path(__file__).resolve().parents[2]
assets = project / "assets"
plan = assets / "ramon/plan.txt"
source = (project / "src/world/ramon.rs").read_text(encoding="utf8")
ground = Ground(plan)
titles = {
    "water_tower": ("Водонапорная башня", "TOWER"),
    "sugar_mill": ("Сахарный завод", "MILL"),
    "january_13": ("9 Января, 13", "JANUARY_13"),
    "first_school": ("Первая школа", "FIRST_SCHOOL"),
    "cafe": ("У Графини", "CAFE"),
    "red_house": ("Красный дом", "RED_HOUSE"),
    "education_center": ("Образовательный центр", "EDUCATION_CENTER"),
}
docs = {name: read(assets / "buildings" / (name + ".ron"))
        for name in (*titles, "lovers_bridge", "palace", "wing", "suite", "workshop",
                     "utility", "services", "clock_tower", "gate_tower", "gate_arch", "fountain")}


@dataclass
class Site:
    key: str
    name: str
    x: int
    y: int
    w: int
    d: int
    turn: int = 0
    floors: int = 0
    roof: str = ""
    level: int = 0

    def bounds(self):
        a = .2 if self.turn else 0
        return (self.x + self.w*a, self.y + self.d*a,
                self.x + self.w*(1-a), self.y + self.d*(1-a))


def layout():
    sites = []
    turn = int(re.search(r"const STREET_TURN: i32 = (-?\d+)", source)[1])
    for key, (name, ident) in titles.items():
        x, y = map(int, re.search(r"const "+ident+r": IVec2 = IVec2::new\((-?\d+), (-?\d+)\)", source).groups())
        w, d = docs[key]["size"]
        if docs[key].get("faces_east"):
            w, d = d, w
        if key == "water_tower":
            x -= w//2
            y -= d//2
        sites.append(Site(key, name, x, y, w, d, turn if key in ("cafe", "red_house") else 0))

    estate = {"palace": (136-docs["palace"]["axis"], 680), "wing": (-450, 96),
              "suite": (360, 24), "workshop": (-606, 192), "utility": (-625, 633),
              "services": (-300, 633-docs["services"]["size"][1]), "clock_tower": (48, 80),
              "gate_tower": (178, 80), "gate_arch": (94, 86), "fountain": (79, 360)}
    occupied = []
    for key,(x,y) in estate.items():
        w,d = docs[key]["size"]
        if docs[key].get("faces_east"):
            w,d = d,w
        occupied.append((x,y,w,d))
    occupied.extend((s.x,s.y,s.w,s.d) for s in sites)
    for line in plan.read_text(encoding="utf8").splitlines():
        if not line.startswith("house "):
            continue
        _, roof, *values = line.split()
        floors, x, y, w, d = map(int, values)
        u, v = x+w//2, y+d//2
        if -1450 <= u < -1060 and -940 <= v < -660:
            continue
        if any(a <= u < a+b and c <= v < c+e for a,c,b,e in occupied):
            continue
        sites.append(Site("house", f"Дом • {x}, {y}", x,y,w,d, floors=floors, roof=roof))

    levels = []
    for site in sites:
        a,b,c,d = site.bounds()
        levels.append(max(ground.height(a+(c-a)*i/4,b+(d-b)*j/4)
                          for i in range(5) for j in range(5)))
    for i, site in enumerate(sites):
        a,b,c,d = site.bounds()
        for j, other in enumerate(sites):
            u,v,w,h = other.bounds()
            if a <= w and b <= h and c >= u and d >= v:
                levels[i] = max(levels[i], levels[j])
        site.level = round(levels[i])
    bridge = (project / "src/world/ramon/bridge.rs").read_text(encoding="utf8")
    x,y = map(int, re.search(r"const AT: IVec2 = IVec2::new\((\d+), (\d+)\)", bridge).groups())
    w,d = docs["lovers_bridge"]["size"]
    sites.append(Site("lovers_bridge", "Мост Влюблённых", x,y,w,d,
                      level=round(ground.height(x+w/2,y+d/2))))
    return sites
