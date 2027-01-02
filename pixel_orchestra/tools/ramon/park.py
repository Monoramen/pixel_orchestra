"""Малые формы парка Ramon. Начало координат — центр основания из RON."""
from math import atan2, cos, sin, pi, tau, sqrt, radians
from random import Random

from mathutils import Vector as V

from trees import Mesh

UP = V((0,0,1))
X = V((1,0,0))
Y = V((0,1,0))
IRON = "Чугун"
EDGE = "Кромка"
BRASS = "Латунь"
WOOD = "Дерево"
GLASS = "Матовое стекло"
LIT = "Свет"


class Model:
    def __init__(self):
        self.parts = {}
        self.rng = Random(43)

    def part(self, name):
        self.mesh = self.parts.setdefault(name, Mesh())

    def loft(self, rings, color):
        m = self.mesh
        n = len(rings[0])
        start = len(m.vertices)
        m.face(reversed(range(start,start+n)),color)
        for j, ring in enumerate(rings):
            pos = len(m.vertices)
            m.vertices.extend(ring)
            if j:
                for k in range(n):
                    a, b = pos+k,pos+(k+1)%n
                    m.face((a-n,b-n,b,a),color)
        m.face(range(pos,pos+n),color)

    def drum(self, x, y, profile, color=IRON, n=24):
        phase = pi/n
        self.loft([[V((x+r*cos(phase+k*tau/n),y+r*sin(phase+k*tau/n),z))
                    for k in range(n)] for z,r in profile],color)

    def ball(self, p, r, color=IRON):
        x,y,z = p
        self.drum(x,y,[(z+r*sin(a),r*cos(a)) for a in [pi*j/20 for j in range(-9,10)]],color)

    def box(self, p, size, color=IRON, bevel=.13, axes=(X,Y,UP)):
        x,y,z = [s/2 for s in size]
        b = min(bevel,x*.45,y*.45,z*.45)
        u,v,w = axes
        rings = []
        for h, cut in [(-z,b),(-z+b,0),(z-b,0),(z,b)]:
            a,c = x-cut,y-cut
            ring = [(a-b,c),(-a+b,c),(-a,c-b),(-a,-c+b),
                    (-a+b,-c),(a-b,-c),(a,-c+b),(a,c-b)]
            rings.append([V(p)+u*i+v*j+w*h for i,j in ring])
        self.loft(rings,color)

    def rod(self, points, r, color=IRON, sides=10):
        path = [V(p) for p in points]
        rings = []
        axis = None
        for i,p in enumerate(path):
            d = (path[min(i+1,len(path)-1)]-path[max(0,i-1)]).normalized()
            if axis is None:
                axis = d.orthogonal().normalized()
            axis = (axis-d*axis.dot(d)).normalized()
            side = d.cross(axis)
            rings.append([p+r*(axis*cos(a)+side*sin(a)) for a in [k*tau/sides for k in range(sides)]])
        self.loft(rings,color)

    def scroll(self, origin, u, v, r, thickness, turns=1.3):
        points = []
        for i in range(45):
            t = i/44
            a = t*tau*turns
            points.append(V(origin)+(u*cos(a)+v*sin(a))*r*(1-.82*t))
        self.rod(points,thickness)
        self.ball(points[-1],thickness*1.45,EDGE)

    def bench(self):
        self.part("Чугунные боковины")
        for x in (-23,23):
            for y in (-7,7):
                self.box((x,y,.55),(2,3.5,1.1),IRON,.24)
                self.ball((x,y,1.4),.8,EDGE)
            self.rod([(x,-7,1),(x,-6,5),(x,-5.5,9),(x,-6.5,12),
                      (x,4.5,12),(x,6,10),(x,6,6),(x,7,1)],.84)
            self.rod([(x,4.5,11),(x,5,15),(x,7.5,26),(x,7.8,28)],.79)
            self.ball((x,7.8,28),.95,EDGE)
            self.rod([(x,-6.7,12),(x,-7.6,15),(x,-7.4,18),(x,-5,20),
                      (x,0,21),(x,6,21)],.69)
            self.rod([(x,-7.2,18),(x,-5,20.8),(x,0,21.8),(x,6,21.8)],.38,EDGE)
            self.scroll((x,-2.1,16.4),UP,-Y,3.5,.45)
            self.scroll((x,2,16.1),-UP,Y,3.35,.42)
            self.rod([(x,-5.5,6),(x,-2,8.5),(x,0,9),(x,3,8.5),(x,6,6)],.64)
            self.rod([(x,0,9),(x,0,11.8)],.68)
        self.part("Поперечины")
        for y in (-6,2):
            self.box((0,y,11.35),(46,1.25,1.35))
        self.part("Рейки")
        for i in range(7):
            seat = i<3
            y,z = (-6.5+4*i,13) if seat else (4.5+i-3,15.5+4*(i-3))
            a = 0 if seat else -radians(14)
            v,w = Y*cos(a)+UP*sin(a), UP*cos(a)-Y*sin(a)
            center = V((0,y,z))
            self.box(center,(44,3 if seat else 1,2 if seat else 3),WOOD if i%2 else "Лак",.18,(X,v,w))
            for j in range(3):
                offset = self.rng.uniform(-1,1)
                face = w if seat else -v
                side = v if seat else w
                start = self.rng.uniform(-21,6)
                end = self.rng.uniform(start+6,21)
                self.rod([center+X*(start+(end-start)*t/6)+face*(1.01 if seat else .51)
                          +side*(offset+.06*sin(t)) for t in range(7)],.036,"Волокна",5)
            for x in (-20.7,20.7):
                p = center+X*x+(w*1.04 if seat else -v*.55)
                self.ball(p,.36,BRASS)

    def gable(self, z, width, depth, rise, color):
        for sign in (-1,1):
            a = -sign*atan2(rise,width/2)
            u,w = X*cos(a)+UP*sin(a),UP*cos(a)-X*sin(a)
            length = sqrt((width/2)**2+rise**2)
            self.box((sign*width/4,0,z+rise/2),(length,depth,1),color,.16,(u,Y,w))
            for j in range(5):
                p = V((sign*width/4,(j-2)*depth/5,z+rise/2))+w*.55
                self.box(p,(length,.2,.24),EDGE,.045,(u,Y,w))
        self.rod([(0,-depth/2,z+rise+.3),(0,depth/2,z+rise+.3)],.55,EDGE)

    def bin(self):
        self.part("Основание")
        self.drum(0,0,[(0,3),(1.4,3),(2,2.3),(4,2.3),(4.6,5.9)])
        self.part("Корпус")
        self.drum(0,0,[(4,5.9),(18,5.9)],"Тёмное железо")
        for i in range(16):
            a = i*tau/16
            u,v = V((cos(a),sin(a),0)),V((-sin(a),cos(a),0))
            self.box(u*6+UP*11,(.95,1.45,13.5),IRON,.17,(u,v,UP))
        for z,h in [(4,2),(15,3)]:
            self.drum(0,0,[(z,6.7),(z+.3,7),(z+h-.3,7),(z+h,6.7)])
            self.drum(0,0,[(z+h-.4,7.03),(z+h-.15,7.03)],EDGE)
        self.drum(0,0,[(17.6,5.9),(18.1,5.9)],"Тёмное железо")
        self.part("Козырёк")
        for x in (-5,5):
            self.box((x,0,24.5),(1.6,1.6,13))
            self.ball((x,-.8,20),.44,BRASS)
            self.rod([(x,0,27),(x,2,30),(x,3.5,31)],.42)
            self.rod([(x,0,27),(x,-2,30),(x,-3.5,31)],.42)
        self.gable(31,16,8,4,IRON)

    def lantern(self, p, lit):
        x,y,z = p
        self.part("Рама")
        self.ball((x,y,z-1.4),1.8)
        self.box((x,y,z+.5),(6,6,1))
        for i in (-1,1):
            for j in (-1,1):
                self.rod([(x+i*2.7,y+j*2.7,z+.8),(x+i*3.7,y+j*3.7,z+4),
                          (x+i*3.7,y+j*3.7,z+10)],.43)
        self.box((x,y,z+10.5),(10,10,1),EDGE,.24)
        self.loft([[V((x+i*w,y+j*w,z+h)) for i,j in [(1,1),(-1,1),(-1,-1),(1,-1)]]
                   for h,w in [(11,5),(11.5,4.95),(15.7,.68)]],IRON)
        self.ball((x,y,z+16.4),1.35,EDGE)
        self.part("Стекло")
        self.loft([[V((x+i*w,y+j*w,z+h)) for i,j in [(1,1),(-1,1),(-1,-1),(1,-1)]]
                   for h,w in [(1,2.58),(4,3.54),(10,3.54)]],LIT if lit else GLASS)

    def lamp(self, double, lit):
        self.part("Тумба")
        self.drum(0,0,[(0,6.7),(.35,7),(2.6,7),(3,6),(5.8,6),(6,5.6)],IRON,8)
        self.box((0,0,11),(8,8,10),IRON,.48)
        for sign in (-1,1):
            for p,size in [((sign*4,0,11),(.3,6,7)),((0,sign*4,11),(6,.3,7))]:
                self.box(p,size,"Тёмное железо",.09)
            for p,size in [((sign*4.2,0,11),(.15,4.8,5.8)),((0,sign*4.2,11),(4.8,.15,5.8))]:
                self.box(p,size,IRON,.05)
        self.box((0,0,16.5),(8.5,8.5,1),EDGE)
        self.ball((0,0,19.7),3.6)
        self.part("Столб")
        top = 62 if double else 58
        self.drum(0,0,[(20,2.1),(25,2.1),(25.3,3),(26.7,3),(27,2),(top,1.86)])
        for z in [25.5,26.4,top-4]:
            self.drum(0,0,[(z,2.5),(z+.45,2.5)],EDGE)
        self.ball((0,0,top-1.5),2.8)
        if not double:
            self.lantern((0,0,61),lit)
            return
        self.part("Кронштейн")
        u = (X+Y).normalized()
        self.drum(0,0,[(62,1.72),(64.5,1.72),(65.2,1.15)],IRON)
        self.ball((0,0,66.8),2.1,EDGE)
        self.rod([-u*15+UP*59,u*15+UP*59],.63)
        for sign in (-1,1):
            d = u*sign
            self.rod([UP*51,d*3+UP*51,d*9+UP*53,d*14+UP*59],.63)
            self.scroll(d*7.5+UP*55.3,UP,-d,3.6,.42)
            self.rod([d*13.5+UP*59,d*13.5+UP*62],.68)
            self.lantern(d*13.5+UP*63,lit)
            self.part("Кронштейн")

    def post(self, back):
        self.part("Кладка")
        self.box((0,0,27),(13.6,13.6,34),"Раствор")
        for row in range(10):
            z = 11.6+row*3.2
            cuts = [-7,-3.5,3.5,7] if row%2 else [-7,0,7]
            for a,b in zip(cuts,cuts[1:]):
                for sign in (-1,1):
                    c = self.rng.choice(["Кирпич","Кирпич","Обожжённый кирпич"])
                    self.box(((a+b)/2,sign*6.62,z),(b-a-.15,.76,3.03),c,.15)
                    self.box((sign*6.62,(a+b)/2,z),(.76,b-a-.15,3.03),c,.15)
        self.part("Цоколь и карниз")
        for z,w,h in [(4,18,8),(9,16,2),(44,16,4)]:
            self.box((0,0,z),(w,w,h),"Камень",.38)
        self.part("Крыша")
        self.loft([[V((i*w,j*7.4,46+h)) for i,j in [(1,1),(-1,1),(-1,-1),(1,-1)]]
                   for h,w in [(0,7.9),(11.5,.14)]],"Кирпич")
        self.gable(46,18,16,12,IRON)
        self.part("Кронштейн")
        side = 1 if back else -1
        y = 18 if back else -11
        self.box((0,side*7.4,33.5),(6,1,7))
        self.rod([(0,side*7,30),(0,y,30)],.88)
        self.rod([(0,side*7,36),(0,y,30)],.46)
        self.part("Плафон")
        self.ball((0,y,34),4,GLASS)
        self.drum(0,y,[(29,2.1),(30,2.6),(31,2.4)],EDGE)
