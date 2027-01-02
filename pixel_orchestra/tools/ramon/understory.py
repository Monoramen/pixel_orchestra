"""Лесная и прибрежная растительность. Размеры в точках плана Ramon."""
from math import cos, sin, pi, tau, sqrt
from random import Random

from mathutils import Vector as V

from trees import Mesh, UP, radial
from garden import ACROSS, BACK

# Название, игровой вариант, seed, сторона кадра, ширина и высота силуэта.
VARIANTS = [
    ("Мухоморы", "Toadstools", 31, 48, 21, 12),
    ("Коричневые грибы", "BrownMushrooms", 32, 48, 21, 12),
    ("Лисички", "Chanterelles", 33, 48, 17, 10),
    ("Низкая трава", "Grass", 40, 16, 12, 8),
    ("Высокая трава", "TallGrass", 41, 16, 14, 12),
    ("Папоротник", "Fern", 1, 48, 29, 18),
    ("Папоротник", "FernSecond", 2, 48, 29, 18),
    ("Рогоз", "Cattail", 1, 48, 23, 27),
    ("Рогоз", "CattailSecond", 2, 48, 23, 27),
    ("Колосняк", "LymeGrass", 1, 48, 26, 26),
    ("Колосняк", "LymeGrassSecond", 2, 48, 26, 26),
    ("Водоросли", "Seaweed", 1, 48, 22, 9),
    ("Водоросли", "SeaweedSecond", 2, 48, 22, 9),
]


class Understory:
    def __init__(self, index):
        self.kind = VARIANTS[index][1]
        self.rng = Random(VARIANTS[index][2])
        self.rand = self.rng.uniform
        self.parts = {}

    def part(self, name):
        if name not in self.parts:
            self.parts[name] = Mesh()
        return self.parts[name]

    def blade(self, base, way, height, bend, width, color, water=False):
        mesh = self.part("Травинки")
        side = way.cross(UP)
        start = len(mesh.vertices)
        for i in range(9):
            t = i/8
            center = base + UP*height*t + way*bend*t*t
            if water:
                center += side*height*.15*sin(t*tau+base.x)*t
            half = width*(1-.95*t*t)
            mesh.vertices.extend([center-side*half, center+way*half*.32, center+side*half])
            if i:
                a = start+3*i
                tone = "Кончики" if i>6 and not water else color
                mesh.face([a-3,a-2,a+1,a],tone)
                mesh.face([a-2,a-1,a+2,a+1],color)

    def tuft(self, base, height, count):
        for i in range(count):
            way = radial(i*2.4+self.rand(-.3,.3))
            size = height*self.rand(.48,1.06)
            self.blade(base+way*self.rand(0,.56),way,size,self.rand(.2,.95)*size,
                       self.rand(.26,.48),self.rng.choice(["Трава","Тень","Светлая трава"]))

    def mushrooms(self):
        funnel = self.kind=="Chanterelles"
        spotted = self.kind=="Toadstools"
        family = [(-4.6,4.8,2.5),(0,7,3.6),(5,4.6,2.7)] if funnel else [
            (3,7,5),(-5,5,4),(8,2,3)]
        for i,(x,h,r) in enumerate(family):
            base = ACROSS*x/sqrt(2) + BACK*(1-i)*.82
            top = base + UP*h*.82 + ACROSS*self.rand(-.6,.6)
            axis = (top-base).normalized()
            side = axis.cross(BACK).normalized()
            front = axis.cross(side)
            stem = self.part("Ножки")
            stem.tube([(base,r*.26),(base.lerp(top,.18),r*.24),
                       (base.lerp(top,.63),r*.17),(top,r*(.29 if funnel else .18))],
                      "Лисичка" if funnel else "Ножка",self.rng,14)
            if spotted:
                p = base.lerp(top,.68)
                stem.tube([(p-UP*.23,r*.34),(p,r*.23),(p+UP*.24,r*.17)],"Кольцо",self.rng,17)
            cap = self.part("Шляпки")
            color = "Лисичка" if funnel else ("Красная шляпка" if spotted else "Бурая шляпка")
            phase = self.rand(0,tau)
            radius = r*.71
            def surface(a, t):
                d = side*cos(a)+front*sin(a)
                wave = sin(5*a+phase)+.45*cos(9*a-phase)
                edge = (.12 if funnel else .035)*wave
                z = (.6*t*t+.15*wave*t if funnel else .73*sqrt(max(0,1-t*t)))
                return top+d*radius*t*(1+edge)+axis*radius*z
            n = 48
            start = len(cap.vertices)
            cap.vertices.append(surface(0,0))
            for j in range(1,13):
                head = len(cap.vertices)
                cap.vertices.extend(surface(k*tau/n,j/12) for k in range(n))
                for k in range(n):
                    a,b = head+k,head+(k+1)%n
                    cap.face([start,a,b] if j==1 else [a-n,a,b,b-n],color)
            gills = self.part("Пластинки")
            for k in range(n):
                a,b = k*tau/n,(k+1)*tau/n
                p,q = surface(a,1),surface(b,1)
                j = len(gills.vertices)
                foot = top+(p-top)*.24-axis*radius*.08
                next_foot = top+(q-top)*.24-axis*radius*.08
                gills.vertices.extend([p,q,foot,next_foot,foot-axis*.13,(p+q)*.5-axis*.15])
                gills.face([j,j+2,j+3,j+1],"Лисичка" if funnel else "Кольцо")
                gills.face([j,j+4,j+5],"Складки")
            if spotted:
                spots = self.part("Крапинки")
                for k in range(18):
                    a = k*2.4+phase
                    t = sqrt((k+.5)/20)*.91
                    p = surface(a,t)
                    normal = (p-top).normalized()
                    spots.tube([(p-normal*.07,r*.078),(p+normal*.065,r*.071),
                                (p+normal*.11,r*.033)],"Кольцо",self.rng,8)
            self.tuft(base+BACK*.75,1.5,8)
        for x in [-9,-2,6,10]:
            self.tuft(ACROSS*x*.65-BACK*.9,1.2,5)

    def fern(self):
        for i,(side,h,droop) in enumerate([(0.1,15,.9),(-.62,14,1.15),(.68,13,1.2),
                                           (-1,8,1.5),(1,7,1.5)]):
            h += self.rand(-1,1)
            if self.kind=="FernSecond":
                side += .21
                droop += (.25,-.08,.3,.1,.23)[i]
                h *= (.8,1.1,.87,1.2,.85)[i]
            depth = [5,2,1,-2,-3][i]
            def point(t):
                return ACROSS*side*10*t+BACK*depth*t+UP*(h*(2*t-droop*t*t)-depth*t*.7)/sqrt(1.5)
            stalk = self.part("Черешки")
            stalk.tube([(point(j/24),.16-.13*j/24) for j in range(25)],"Стебель",self.rng,6)
            leaves = self.part("Перья")
            for j in range(3,23):
                t = j/24
                d = (point(t+.025)-point(t)).normalized()
                across = d.cross(BACK).normalized()
                width = 2.25*(1-t)**.65*min(1,6*t)*(1-.18*(j%2))
                for sign in (-1,1):
                    p = point(t)
                    way = (across*sign+d*.55-BACK*.34).normalized()
                    leaves.leaf(p,way,way.cross(BACK).normalized(),width,
                                "Светлая трава" if sign==1 and i else "Трава",True)
            leaves.leaf(point(.91),(point(1)-point(.91)).normalized(),ACROSS,1.5,"Кончики",True)

    def shore(self):
        reed = self.kind.startswith("Cattail")
        count = 11 if reed else 15
        for i in range(count):
            x = i-(count-1)/2
            base = ACROSS*x*(.57 if reed else .36)+BACK*self.rand(-1.5,1.5)
            height = self.rand(8,15)
            way = (ACROSS*(x+.01)+BACK*self.rand(-3,3)).normalized()
            self.blade(base,way,height,self.rand(.2,.8)*height,.48 if reed else .29,
                       self.rng.choice(["Трава","Тень","Светлая трава"]))
        for i,x in enumerate([-4,0,4]):
            base = ACROSS*x*.72 + BACK*(i-1)
            p = base+UP*self.rand(13,17)+ACROSS*x*.3
            self.part("Стебли").tube([(base,.15),(base.lerp(p,.58),.13),(p,.09),
                                      (p+UP*5,.055)],"Стебель",self.rng,7)
            if reed:
                self.part("Початки").tube([(p,.34),(p+UP*.5,.58),(p+UP*3.9,.58),
                                            (p+UP*4.5,.28)],"Рогоз",self.rng,14)
            else:
                ears = self.part("Колосья")
                for j in range(14):
                    q = p+UP*j*.31
                    tip = q+ACROSS*((-1)**j*.45)+UP*.84
                    ears.tube([(q,.1),(q.lerp(tip,.55),.2),(tip,.06),(tip+UP*.65,.018)],
                              "Колос",self.rng,6)

    def build(self):
        if self.kind in ("Toadstools","BrownMushrooms","Chanterelles"):
            self.mushrooms()
        elif self.kind in ("Grass","TallGrass"):
            tall = self.kind=="TallGrass"
            for x,y in [(-3,2),(3,0),(-1,-3)]:
                self.tuft(ACROSS*x+BACK*y,4.1 if tall else 2.2,14 if tall else 8)
        elif self.kind.startswith("Fern"):
            self.fern()
        elif self.kind.startswith("Seaweed"):
            for i in range(38):
                x = self.rand(-7,7)
                base = ACROSS*x+BACK*self.rand(-1.8,1.8)
                self.blade(base,radial(i*2.4),self.rand(1.7,5.3)*(1-.6*(x/7)**4),
                           self.rand(.5,2.4),.49,self.rng.choice(["Водоросли","Тень"]),True)
        else:
            self.shore()
        return self.parts
