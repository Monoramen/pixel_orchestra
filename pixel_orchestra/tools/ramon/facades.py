"""Обратные фасады зданий Ramon. Размеры в точках плана, локально к исходной стене."""
from math import cos, sin, pi
from mathutils import Vector as V

from palace import BRICK, TRIM, STONE, SEAM, GLASS, BAR, X, Y, UP
from estate import Estate
from palace_ron import Node
from trees import radial


def mark(name, **fields):
    return Node(name, fields, [], 0)


def windows(xs, z, w, h, kind="Window"):
    return mark(kind,x=xs,y=z,size=(w,h))


class Facades(Estate):
    def masonry_face(self, length, height, base):
        self.part("Кладка")
        for row,z in enumerate(range(0,base-2,7)):
            for x in range(-9*(row%2),length,18):
                a,b = max(0,x), min(length,x+18)
                self.block((a+.1,-.79,z),(b-a-.25,1,min(7,base-2-z)-.27),STONE)
        if base:
            self.block((0,-1.2,base-2),(length,1.35,2),TRIM)
        for z in range(base,height,4):
            for x in range(-4*(z//4%2),length,8):
                a,b = max(0,x),min(length,x+8)
                tone = self.rng.choice([BRICK]*5+["Кирпич светлый","Кирпич тёмный"])
                self.block((a+.1,-.53,z),(b-a-.23,.68,min(4,height-z)-.24),tone,.11)

    def wall(self, length, height, base, marks, cornice):
        self.masonry_face(length,height,base)
        self.part("Окна и отделка")
        if cornice:
            marks = [*marks,Node("Dentils",{},[height-9],0)]
        else:
            self.block((0,-1.3,height-4),(length,1.6,4),TRIM)
            self.block((0,-1.9,height-1),(length,2,1),TRIM)
        self.facade("south",(length,1,height),marks)

    def gallery(self):
        # Задняя галерея, ширина ограничена главным корпусом.
        self.part("Галерея • цоколь")
        self.block((3,-25,0),(171,25,25),STONE)
        for j in range(4):
            for x in range(3,174,12):
                self.block((x,-25.8,j*6),(min(174-x,12)-.18,1,5.82),TRIM if j==3 else STONE)
        for x in (20,52,67,106,123,158):
            self.block((x-5,-26.3,6),(10,1,8),BAR)
            self.block((x-4,-26.6,7),(8,.5,6),GLASS)
        for i in range(8):
            self.block((4,-48+3*i,0),(34,3.08,3.125*(i+1)),TRIM if i%2 else STONE)
        for x in (2,38):
            for i in range(8):
                self.block((x,-48+i*3,0),(4,3,7+3*i),STONE)
                self.block((x-.4,-48+i*3,7+3*i),(4.8,3,1.5),TRIM)
        self.part("Галерея • кованые перила")
        for x in (4,56,112,172):
            self.drum(x,-23,[(25,2.8),(29,2.8),(30,2),(33,1.6),(74,1.45),(76,2.4)],BAR,16)
            for s in (-1,1):
                self.rod([(x,-23,62),(x+s*3,-23,69),(x+s*8,-23,73)],.74,BAR)
                self.scroll((x+s*4,-23,69),UP,s*X,3.25,.38)
        for x in (40,83,141):
            self.drum(x,-23,[(25,1.8),(40,1.4)],BAR,12)
            self.ball((x,-23,40),1.6,BAR)
        for z in (26,38):
            self.rod([(40,-23,z),(172,-23,z),(172,0,z)],.84,BAR)
        for x in range(41,172,4):
            self.rod([(x,-23,26),(x,-23,38)],.38,BAR)
        for x in range(44,170,8):
            self.rod([(x-4,-23,32),(x,-23,37),(x+4,-23,32),(x,-23,27),(x-4,-23,32)],.34,SEAM)
        for x in (4,172):
            for z in (26,38):
                self.rod([(x,-23,z),(x,0,z)],.74,BAR)
            for y in range(-21,0,4):
                self.rod([(x,y,26),(x,y,38)],.46,BAR)
        self.part("Галерея • козырёк")
        def curve(x):
            return [V((x,-26+t*26,73+7*sin(t*pi*.85))) for t in [j/12 for j in range(13)]]
        for x in range(0,177,8):
            self.rod(curve(x),.54,BAR)
            if x:
                for a,b,c,d in zip(curve(x-8),curve(x-8)[1:],curve(x),curve(x)[1:]):
                    self.loft([[a,c,d,b],[a+UP*.27,c+UP*.27,d+UP*.27,b+UP*.27]],"Навес")
        for j in (0,3,6,9,12):
            self.rod([curve(x)[j] for x in (0,176)],.63,BAR)

    def palace_back(self):
        self.wall(180,166,20,[
            *[mark("PanelDoor",x=x,y=25,size=(22,45)) for x in (30,87,145)],
            windows([37,140],85,31,39,"Hooded"),windows([31,44,133,146],133,9,15,"Arched"),
            mark("Rect",x=[76],y=86,size=(27,42),color="ё"),
            mark("Hood",x=[89],y=132,w=37)],True)
        self.part("Обрамление")
        for x in (76,103):
            self.block((x,-2.7,86),(1.5,2,42),TRIM)
        self.block((74,-3,84),(32,3,2),TRIM)
        for x in (37,140):
            for k in (-7,7):
                self.block((x+k,-2.3,86),(1,1,36),BAR)
        self.gallery()

    def tower(self):
        self.part("Окна башни")
        for i in range(7):
            a = pi*i/6
            u,v = radial(a),radial(a+pi/2)
            for z in ([176] if i not in (2,3,4) else [110,143,176]):
                p = V((33,33,z))+u*34
                self.box(p+UP*12,(2,8,24),TRIM,.2,(u,v,UP))
                self.box(p+UP*12+u*1.1,(.4,4,21),GLASS,.1,(u,v,UP))
                self.box(p+u*1.2,(3.2,10,2),TRIM,.19,(u,v,UP))
                self.rod([p+v*4*cos(t)+UP*(24+4*sin(t)) for t in [j*pi/16 for j in range(17)]],1,TRIM)
                self.rod([p+u*1.42+UP*10-v*2,p+u*1.42+UP*10+v*2],.4,BAR)

    def roof_end(self, w,d,h,axis):
        self.part("Фронтон")
        length = d if axis=="x" else w
        for edge in (0,w if axis=="x" else d):
            def pt(t,z):
                return V((edge,t,z) if axis=="x" else (t,edge,z))
            normal = (X if axis=="x" else Y)*(1 if edge else -1)
            profile = [pt(0,0),pt(length,0),pt(length/2,h)]
            self.loft([[p+normal*k for p in profile] for k in (.2,.8)],BRICK)
            self.rod([p+normal for p in (profile[0],profile[2],profile[1])],1.12,TRIM)
            self.rod([profile[0]+normal,profile[1]+normal],.85,TRIM)
            if h>30:
                center = pt(length/2,h*.38)+normal*1.2
                self.rod([center,center+normal*1.2],6,TRIM,24)
                self.rod([center+normal,center+normal*1.7],4,GLASS,24)
                self.rod([center+normal*1.8-UP*4,center+normal*1.8+UP*4],.42,BAR)
