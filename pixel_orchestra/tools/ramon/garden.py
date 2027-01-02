"""Кусты и цветники из art/shrubs.rs, лесные и водные растения из art/flora.rs."""
from math import cos, sin, sqrt, tau
from random import Random

from mathutils import Vector as V

from trees import Mesh, UP, radial

# Название, seed, полуширина и высота в проекции Ramon.
VARIANTS = [
    ("Куст круглый", 31, 14, 23), ("Куст широкий", 32, 17, 24),
    ("Шиповник", 33, 15, 25), ("Калина", 34, 15, 26),
    ("Белые цветы", 41, 10, 15), ("Розовые цветы", 42, 10, 15),
    ("Золотые цветы", 43, 10, 15), ("Ромашки", 44, 9, 9),
    ("Ландыши", 51, 10, 13), ("Ветреница и хохлатка", 52, 11, 10),
    ("Кувшинка", 53, 9, 11), ("Листья кувшинки", 54, 9, 11),
]
ACROSS = V((1, 1, 0)).normalized()
BACK = V((-1, 1, 0)).normalized()


class Garden:
    def __init__(self, index):
        self.index = index
        _, seed, self.width, self.height = VARIANTS[index]
        self.rng = Random(seed)
        self.rand = self.rng.uniform
        self.parts = {}

    def part(self, name):
        if name not in self.parts:
            self.parts[name] = Mesh()
        return self.parts[name]

    def stem(self, points, size, color="Стебель"):
        path = [(p, size*(1-.65*i/(len(points)-1))) for i,p in enumerate(points)]
        self.part("Ветви" if color=="Кора" else "Стебли").tube(path, color, self.rng, 6)

    def leaf(self, base, direction, length, width, shade, tooth=.12):
        # Две половины листовой пластинки с продольным сгибом и зубчатым краем.
        mesh = self.part("Листья")
        d = direction.normalized()
        side = d.cross(UP).normalized()
        normal = side.cross(d)
        start = len(mesh.vertices)
        for i in range(9):
            t = i / 8
            center = base + d*length*t + UP*length*.14*sin(t*tau/2)
            span = width*max(.025, sin(t*tau/2)**.76) * (1-tooth*(i%2))
            mesh.vertices.extend([center-side*span, center-normal*span*.18, center+side*span])
            if i:
                a = start+3*i
                mesh.face([a-3,a-2,a+1,a], "Лист"+str(shade))
                mesh.face([a-2,a-1,a+2,a+1], "Лист"+str(max(0,shade-1)))
        mesh.tube([(mesh.vertices[start+3*i+1], length*.013*(1-i/10))
                   for i in range(8)], "Жилка", self.rng, 3)

    def petal(self, p, normal, angle, length, width, color, lift):
        mesh = self.part("Цветки")
        axis = normal.orthogonal().normalized()
        direction = axis*cos(angle) + normal.cross(axis)*sin(angle)
        side = normal.cross(direction)
        start = len(mesh.vertices)
        for i, (t,span) in enumerate([(0,.08),(.35,.65),(.7,1),(.94,.73),(1,.22)]):
            center = p + length*(direction*t + normal*(lift*t*t + .12*sin(t*3.14)))
            mesh.vertices.extend([center-side*width*span, center-normal*width*.14,
                                  center+side*width*span])
            if i:
                a = start+3*i
                shade = color if i>1 else color+" • основание"
                mesh.face([a-3,a-2,a+1,a],shade)
                mesh.face([a-2,a-1,a+2,a+1],shade)

    def flower(self, p, color, radius, count=5, lift=.28, normal=None):
        normal = normal if normal is not None else (UP+radial(self.rand(0,tau))*.38).normalized()
        phase = self.rand(0,tau)
        for j in range(count):
            self.petal(p,normal,phase+j*tau/count,radius*self.rand(.88,1.12),
                       radius*min(.57,2.5/count),color,lift)
        core = self.part("Цветки")
        core.tube([(p,radius*.28),(p+normal*radius*.21,radius*.34),
                   (p+normal*radius*.32,radius*.19)],"Серединка",self.rng,9)
        if radius>.62:
            for j in range(9):
                d = radial(j*tau/9)
                tip = p + d*radius*.25 + normal*radius*self.rand(.35,.53)
                core.tube([(p,.04*radius),(tip,.024*radius)],"Пыльник",self.rng,4)

    def berry(self, p, size):
        mesh = self.part("Ягоды")
        mesh.tube([(p-UP*size,.14*size),(p-UP*size*.6,.68*size),(p,size),
                   (p+UP*size*.72,.66*size),(p+UP*size,.26*size)],"Ягода",self.rng,9)
        mesh.tube([(p-UP*size*1.22,.08),(p-UP*size*.88,.21)],"Чашелистик",self.rng,5)

    def shrub(self):
        # Семь прутьев, 44 пучка, 26 точек цветения по спирали.
        radius = self.width*.66
        height = self.height*.76
        branches = []
        for i in range(7):
            d = radial(i*tau/7 + self.rand(-.24,.24))
            end = d*radius*self.rand(.48,.83) + UP*height*self.rand(.65,.96)
            base = d*1.35
            path = [base,base+UP*height*.24, end*.55 + d*radius*.19,end]
            self.stem(path,.52,"Кора")
            branches.extend(path[1:])
        for i in range(44):
            a = i*2.4
            t = (i+.5)/44
            d = radial(a)
            center = d*radius*sqrt(1-(2*t-1)**2) + UP*height*(.12+.79*t)
            start = min(branches,key=lambda p:(p-center).length_squared)
            bend = start.lerp(center,.54) + UP*.9
            self.stem([start,bend,center],.18,"Кора")
            for j in range(6):
                way = radial(a+j*2.4)
                tip = center + way*self.rand(1.3,2.6) + UP*self.rand(-.5,1.6)
                self.stem([center,tip],.09,"Кора")
                for k in range(5):
                    p = center.lerp(tip,(k+1)/5)
                    side = radial(a+j*2.4+(-1)**k*1.1)
                    shade = min(3,int(t*2+self.rand(.2,1.9)))
                    self.leaf(p,side+UP*self.rand(-.65,.7),self.rand(1.3,2.6),.61,shade)
        if self.index<2:
            return
        for i in range(26):
            a = i*2.4
            t = (i+.5)/26
            d = radial(a)
            p = d*(radius+1.6)*sqrt(1-(2*t-1)**2) + UP*height*(.18+.79*t)
            start = min(branches,key=lambda q:(q-p).length_squared)
            self.stem([start,start.lerp(p,.6)+UP*.4,p],.15,"Кора")
            normal = (UP*.75+d*.6).normalized()
            if self.index==2:
                self.flower(p,"Шиповник",1.45,5,.32,normal)
                self.berry(p-UP*.65,.72)
            else:
                for j in range(9):
                    q = p+radial(j*2.4)*sqrt(j/9)*1.35+UP*(1-j/12)
                    self.stem([p,q],.052)
                    self.flower(q,"Белый",.53,5,.25,normal)
                for j in range(5):
                    q = p+radial(j*2.4)*.72-UP*self.rand(.5,1.6)
                    self.stem([p,q],.05)
                    self.berry(q,.43)

    def bed(self):
        daisies = self.index==7
        color = ["Белый","Розовый","Золотой","Белый"][self.index-4]
        heads = [(-6,4),(0,7),(5,3),(-2,2),(7,7)] if daisies else [
            (-4,10),(4,10),(0,13),(-7,6),(7,6),(0,8),(-3,5),(3,5)]
        for i,(x,h) in enumerate(heads):
            base = ACROSS*x*.72 + BACK*((i%3)-1)*2.2
            p = base + UP*h*.76 + radial(i*2.4)*.8
            mid = base.lerp(p,.55) + radial(i*2.4+1)*.42
            self.stem([base,mid,p],.16)
            for j in range(12):
                d = radial(j*2.4)
                self.leaf(base.lerp(mid,j/15),d+UP*self.rand(.45,1.25),
                          self.rand(1.9,3.6),.34 if daisies else .78,j%3+1)
            normal = (UP - BACK*.8 + radial(i*2.4)*.45).normalized()
            self.flower(p,color,1.3 if daisies else 1.94,12 if daisies else 7,
                        .98 if daisies and i>2 else .22,normal)
        for i in range(38):
            base = ACROSS*self.rand(-5,5) + BACK*self.rand(-3,3)
            self.leaf(base,radial(i*2.4)*.5+UP,self.rand(1.8,4.4),.19,i%3+1,0)

    def woodland(self):
        for i in range(3):
            base = ACROSS*(i-1)*4.4 + BACK*self.rand(-1,1)
            for j in range(7):
                d = radial(j*2.4)
                self.leaf(base,d*.55+UP,self.rand(5,9) if self.index==8 else 4,
                          1.15 if self.index==8 else .72,1+j%3,0 if self.index==8 else .32)
            top = base+UP*self.rand(7,9)
            if self.index==8:
                tip = top+ACROSS*2.6-UP*.7
                self.stem([base,top-UP*1.5,top,tip],.13)
                for j in range(5):
                    p = top.lerp(tip,j/5)
                    q = p+BACK*(-1)**j*.64-UP*.76
                    self.stem([p,q],.055)
                    for k in range(6):
                        self.petal(q,-UP,k*tau/6,.61,.34,"Белый",1.55)
            else:
                self.stem([base,top],.12)
                self.flower(top,"Белый",1.55,7,normal=(UP-BACK*.7).normalized())
        if self.index==9:
            base = ACROSS*2+BACK*2
            self.stem([base,base+UP*9],.14)
            for i in range(12):
                p = base+UP*(5+i*.33)
                self.petal(p,radial(i*2.4),0,1.1,.39,"Сиреневый",1.2)

    def water(self):
        pads = self.part("Листья")
        for i,(x,y,r) in enumerate([(-3.5,4,4),(3.5,1,4.5),(-1.5,-4,5)]):
            p = ACROSS*x*.71 + BACK*y + UP*.12
            start = len(pads.vertices)
            pads.vertices.append(p)
            for j in range(31):
                a = .31+(tau-.62)*j/30
                d = radial(a+i*2)
                pads.vertices.append(p + d*r*.72 + UP*(.12+.12*cos(3*a)))
                if j:
                    pads.face([start,start+j,start+j+1],"Лист"+str(1+j//16))
            for j in range(0,31,3):
                pads.tube([(p+UP*.035,.035),(pads.vertices[start+j+1]+UP*.035,.014)],
                          "Жилка",self.rng,3)
            if i==0 and self.index==10:
                for ring in range(3):
                    for j in range(9):
                        self.petal(p+UP*.19,UP,(j+ring*.45)*tau/9,2.8-ring*.53,
                                   .65,"Белый",.37+ring*.28)
                self.part("Цветки").tube([(p,.68),(p+UP*.78,.53)],"Серединка",self.rng,12)

    def build(self):
        if self.index<4:
            self.shrub()
        elif self.index<8:
            self.bed()
        elif self.index<10:
            self.woodland()
        else:
            self.water()
        return self.parts
