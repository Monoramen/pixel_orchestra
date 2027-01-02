"""Деревья Ramon. Номера и размеры крон соответствуют art/grand.rs."""
from math import cos, sin, tau, sqrt
from random import Random

from mathutils import Vector as V

VARIANTS = [
    ("Дуб", 1), ("Клён", .95), ("Дуб", .90), ("Клён осенний", .95),
    ("Дуб молодой", .66), ("Клён молодой", .62), ("Клён осенний молодой", .66),
    ("Берёза", 1), ("Берёза", 1), ("Сосна", 1), ("Сосна", 1),
    ("Ель", 1), ("Ель", 1), ("Ель молодая", 1),
    ("Липа", 1), ("Липа", .94), ("Липа молодая", .66),
]
CROWNS = {
    "Дуб": [(-31,45,14),(31,47,14),(-13,47,13),(14,44,12),(-34,62,14),
            (34,64,13),(0,59,15),(-19,72,16),(20,74,16),(-9,88,14),(10,90,13),(0,76,14)],
    "Липа": [(-19,33,13),(19,35,13),(0,36,14),(-24,48,13),(24,50,13),
             (-9,54,15),(11,57,14),(-17,67,13),(17,69,13),(0,74,15),(-6,87,12),(7,88,11),(0,95,9)],
    "Берёза": [(-15,62,11),(16,64,11),(0,70,13),(-10,80,12),(11,82,11),(0,92,10)],
    "Сосна": [(-20,56,15),(21,66,15),(-14,76,16),(10,86,17),(-2,95,13)],
}
UP = V((0, 0, 1))


def radial(a):
    return V((cos(a), sin(a), 0))


class Mesh:
    def __init__(self):
        self.vertices = []
        self.faces = []
        self.colors = []

    def face(self, points, color):
        self.faces.append(tuple(points))
        self.colors.append(color)

    def leaf(self, base, direction, side, size, color, pointed=False):
        # Складка по центральной жилке и приподнятые края.
        i = len(self.vertices)
        end = base + direction * size
        middle = base.lerp(end, .48)
        wing = side * size * (.29 if pointed else .36)
        self.vertices.extend([base, middle - wing, middle + UP * (.09 * size),
                              middle + wing, end, base.lerp(end, .77) - wing*.65,
                              base.lerp(end, .77) + wing*.65])
        self.face([i, i+1, i+5, i+4, i+2], color)
        self.face([i, i+2, i+4, i+6, i+3], color)

    def tube(self, path, color, rng, sides=7, bark=False):
        n = len(self.vertices)
        ridges = [rng.uniform(.84, 1.13) for _ in range(sides)]
        axis = None
        for j, (point, r) in enumerate(path):
            tangent = (path[min(len(path)-1, j+1)][0] - path[max(0, j-1)][0]).normalized()
            if axis is None:
                axis = tangent.orthogonal().normalized()
            axis = (axis - tangent * axis.dot(tangent)).normalized()
            across = tangent.cross(axis)
            start = len(self.vertices)
            for k in range(sides):
                a = tau*k/sides + j*.045
                width = r*ridges[k]*rng.uniform(.93, 1.07)
                self.vertices.append(point + (axis*cos(a) + across*sin(a))*width)
            if j:
                for k in range(sides):
                    a, b = start+k, start+(k+1)%sides
                    shade = color
                    if bark:
                        if color == "Береста":
                            if point.z < 7 or rng.random() < .12:
                                shade = "Чечевички"
                        elif k % 5 == 0 or rng.random() < .09:
                            shade += " • тень"
                        elif k % 4 == 1:
                            shade += " • свет"
                    self.face([a-sides,b-sides,b,a], shade)
        self.face(reversed(range(n,n+sides)), color)
        self.face(range(start,start+sides), color)


class Tree:
    def __init__(self, index):
        self.name, self.scale = VARIANTS[index]
        self.rng = Random(index+1)
        self.rand = self.rng.uniform
        self.index = index
        self.kind = self.name.split()[0]
        self.bark = {"Берёза":"Береста", "Сосна":"Рыжая кора", "Липа":"Серая кора"}.get(self.kind,"Кора")
        self.green = {"Клён":"Осень" if "осенний" in self.name else "Клён",
                      "Сосна":"Хвоя", "Ель":"Ель"}.get(self.kind,self.kind)
        self.parts = {part: Mesh() for part in ["Ствол и корни", "Ветви", "Крона", "Детали"]}
        self.trunk, self.wood, self.leaves, self.details = self.parts.values()
        self.lean = (-1 if index%2 else 1) * {"Берёза":4,"Сосна":6,"Дуб":3,"Клён":3}.get(self.kind,1)
        self.height = {"Берёза":76,"Сосна":77,"Липа":78,"Дуб":71,"Клён":71}.get(self.kind)
        if self.kind == "Ель":
            self.height = (100,96,66)[index-11]
        self.radius = {"Берёза":3.2,"Сосна":4,"Липа":4.5,"Ель":3}.get(self.kind,6.5)

    def stem(self, z):
        return V((self.lean*z/84 + sin(z*.14)*.65, sin(z*.08)*1.15, z))

    def base(self):
        path = []
        for i in range(36):
            t = i/35
            r = self.radius*(1-t)**1.15 + .12
            if i < 3:
                r *= (1.38,1.17,1.05)[i]
            path.append((self.stem(self.height*t), r))
        self.trunk.tube(path, self.bark, self.rng, 24, True)
        for i in range(9):
            way = radial(i*tau/9 + self.rand(-.16,.16))
            d = self.radius*self.rand(1.55,2.65)
            curve = radial(i*tau/9 + 1.57)*self.rand(-1.7,1.7)
            root = [(UP*self.radius*1.3,self.radius*.37),
                    (way*self.radius*.9+UP*self.radius*.74,self.radius*.45),
                    (way*d*.65+curve+UP*.86,self.radius*.25),
                    (way*d*.85+curve+UP*.41,self.radius*.17),
                    (way*d+curve*.5+UP*.05,.22)]
            self.trunk.tube(root, "Кора", self.rng, 9, True)
            for j in range(3):
                p = root[2][0] + way*self.rand(-1,1)
                self.details.leaf(p, (UP+radial(self.rand(0,tau))*.55).normalized(),
                                  radial(self.rand(0,tau)), self.rand(.9,2.6), "Трава")
        for i in range(14):
            angle = self.rand(0,tau)
            p = radial(angle)*self.radius*self.rand(.75,1.7) + UP*self.rand(.7,3.8)
            self.details.tube([(p,.54),(p+UP*.35,.36)],"Мох",self.rng,6)
        if self.kind in ("Дуб","Клён","Липа"):
            for i in range(3):
                p = V((self.radius*1.5+i*1.2,-self.radius*.7,0))
                h = self.rand(1.2,2.7)
                self.details.tube([(p,.29),(p+UP*h,.21)],"Ножка",self.rng)
                self.details.tube([(p+UP*h,.8),(p+UP*(h+.35),.86),(p+UP*(h+.7),.31)],
                                  "Шляпка",self.rng,9)

    def branch(self, start, end, width, arch=0):
        bend = radial(self.rand(0,tau))*self.rand(.5,2.1)
        path = []
        for j in range(7):
            t = j/6
            p = start.lerp(end,t) + (bend+UP*arch)*sin(t*3.14159)
            path.append((p,width*(1-t)**.76+.09))
        self.wood.tube(path, "Серая кора" if self.kind=="Берёза" else self.bark,
                       self.rng, 9 if width>1 else 5, width>1)
        return path

    def spray(self, p, direction, size, light):
        tip = p + direction*size
        self.wood.tube([(p,.14),(tip,.035)], "Кора", self.rng, 4)
        for k in range(9):
            start = p.lerp(tip, (k+1)/10)
            angle = k*2.4 + self.rand(-.3,.3)
            d = (radial(angle) + UP*self.rand(-.45,.7) + direction*.65).normalized()
            side = d.cross(UP).normalized()
            shade = max(0,min(3,light+self.rng.choice([-1,0,0,1])))
            color = self.green + str(shade)
            if self.kind in ("Ель","Сосна"):
                for n in range(4):
                    needle = (d+direction*.5+UP*(n*.19-.3)).normalized()
                    self.leaves.face(range(len(self.leaves.vertices),len(self.leaves.vertices)+3),color)
                    self.leaves.vertices.extend([start-side*.13,start+side*.13,
                                                 start+needle*self.rand(1.5,2.9)])
            else:
                self.leaves.leaf(start,d,side,self.rand(1.45,2.95),color,self.kind=="Клён")
        if self.kind == "Липа" and self.rng.random()<.19:
            for j in range(3):
                self.details.leaf(tip,radial(j*tau/3), UP,.92,"Цветки липы")

    def crown(self):
        for x, z, radius in CROWNS.get(self.kind,CROWNS["Дуб"]):
            x += self.rand(-2,2)
            if self.kind=="Сосна" and self.lean<0:
                x = -x
            depth = self.rand(-8,8)
            p = V((x,depth,z)) / sqrt(2)
            p.z = (z+.707*depth)/sqrt(1.5)
            low = max(10,p.z-(14 if self.kind in ("Сосна","Берёза") else 22))
            if self.kind in ("Дуб","Клён"):
                low = min(low,32)
            limb = self.branch(self.stem(low),p,min(2.7,self.radius*.43),-2.1)
            r = radius/sqrt(2)
            for j in range(14):
                a = tau*j/14 + self.rand(-.3,.3)
                d = radial(a)
                h = self.rand(-.42,.74)
                if self.kind=="Сосна":
                    h *= .56
                end = p + (d+UP*h)*r*self.rand(.55,1.04)
                fork = self.branch(limb[5][0],end,.65,1.5)
                for k in range(3):
                    start = fork[k+4][0]
                    way = (radial(a+k*2.3)+UP*self.rand(-.65,.8)).normalized()
                    center = start + way*r*.48
                    self.branch(start,center,.28)
                    for n in range(6):
                        out = (radial(n*2.4+a)+UP*self.rand(-.76,.86)).normalized()
                        self.spray(center,out,r*self.rand(.24,.48),int(1.6+h*1.6-x/55))
            if self.kind=="Берёза":
                for i in range(6):
                    d = radial(i*tau/6)
                    start = p + d*r*.65
                    self.branch(p,start,.46)
                    end = start + d*5 - UP*self.rand(15,29)
                    hanging = self.branch(start,end,.26,3)
                    for point,_ in hanging:
                        for j in range(3):
                            self.spray(point,(radial(j*2.4)-UP*.7).normalized(),2.8,1)

    def spruce(self):
        wide, tiers = [(31,9),(28,8),(20,6)][self.index-11]
        step = (self.height-12)/tiers
        for j in range(tiers):
            radius = (wide*(1-j/tiers)+2.5)/sqrt(2)
            z = 12+step*j
            for i in range(13):
                a = tau*i/13+j*.83 + self.rand(-.1,.1)
                d = radial(a)
                start = self.stem(min(z+step*.86,self.height-2))
                end = self.stem(z)+d*radius*self.rand(.88,1.06)
                limb = self.branch(start,end,.78,2)
                for k in range(1,7):
                    for sign in (-1,1):
                        way = (radial(a+sign*.87)-UP*.35).normalized()
                        p = limb[k][0]
                        tip = p + way*radius*(1-k/8)*.54
                        fork = self.branch(p,tip,.3,1.3)
                        for point,_ in fork[1::2]:
                            self.spray(point,(way-UP*.6).normalized(),2.5,1+k//4)
                for n in range(5):
                    self.spray(end,(radial(a+n*.72)-UP*.58).normalized(),3.2,3)
        for j in range(16):
            self.spray(self.stem(self.height-5), (radial(j*2.4)*.36+UP).normalized(),6,2)

    def build(self):
        self.base()
        if self.kind=="Ель":
            self.spruce()
        else:
            self.crown()
        return self.parts
