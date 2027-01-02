"""Объёмные детали дворца в локальных координатах Part из buildings/format.rs."""
from math import cos, sin, pi, tau, sqrt

from mathutils import Vector as V
from park import Model, X, Y, UP
from trees import radial

BRICK = "Кирпич"
TRIM = "Белый камень"
STONE = "Цоколь"
METAL = "Кровля"
SEAM = "Фальц"
GLASS = "Стекло"
BAR = "Переплёт"
WOOD = "Дерево"


class Palace(Model):
    def block(self, at, size, material, bevel=.12):
        self.box(V(at)+V(size)*.5,size,material,bevel)

    def masonry(self, size, base=9, faces=("south","east"), core=True):
        w,d,h = size
        self.part("Стена")
        if core:
            self.block((.04,.04,0),(w-.08,d-.08,h),"Раствор")
        for face in faces:
            length = w if face=="south" else d
            origin = V((0,0,0)) if face=="south" else X*w
            along, outside = (X,-Y) if face=="south" else (Y,X)
            def tile(x,z,width,height,mat,depth):
                p = origin+along*(x+width/2)+UP*(z+height/2)+outside*depth*.38
                self.box(p,(width,depth,height),mat,.11,(along,outside,UP))
            for row,z in enumerate(range(0,base-2,7)):
                for x in range(-9*(row%2),length,18):
                    a,b = max(0,x),min(length,x+18)
                    tile(a,z,b-a-.35,min(7,base-2-z)-.3,STONE,.9)
            tile(0,base-2,length,2,TRIM,1.3)
            for z in range(base,h,4):
                for x in range(-4*(z//4%2),length,8):
                    a,b = max(0,x),min(length,x+8)
                    color = self.rng.choice([BRICK,BRICK,BRICK,"Кирпич светлый","Кирпич тёмный"])
                    tile(a,z,b-a-.28,min(4,h-z)-.25,color,.6)

    def facade(self, face, size, marks):
        w,d,h = size
        length = w if face=="south" else d
        origin = V((0,0,0)) if face=="south" else X*w
        along, outside = (X,-Y) if face=="south" else (Y,X)
        def at(x,z,depth):
            return origin+along*x+UP*z+outside*depth
        def panel(x,z,width,height,depth,mat=TRIM,offset=.5):
            self.box(at(x,z+height/2,offset+depth/2),(width,depth,height),mat,.13,(along,outside,UP))
        def hood(x,z,width):
            panel(x,z-3,width,3,2.4)
            panel(x,z-1,width+1,1.08,3.1,offset=.56)
            for side in (-1,1):
                panel(x+side*(width/2-1.5),z-10,3,8,2.1)
        def window(x,z,width,height,arched=False):
            inner = width if arched else width-4
            bottom = z if arched else z+2
            top = z+height-(inner/2 if arched else 2)
            if arched:
                arc = [at(x+inner*.5*cos(a),top+inner*.5*sin(a),1.1)
                       for a in [pi*k/20 for k in range(21)]]
                self.loft([[at(x-inner/2,bottom,t),at(x+inner/2,bottom,t)]+
                           [p+outside*(t-1.1) for p in arc] for t in (.6,1.1)],GLASS)
                self.rod(arc,1.22,TRIM)
            else:
                panel(x,bottom,inner,top-bottom,.55,GLASS)
                panel(x,z+height-2,width,2,1.65)
            for sign in (-1,1):
                panel(x+sign*(inner/2+1),z-2 if arched else z,2,top-z+(2 if arched else 0),1.7)
            panel(x,z-3 if arched else z-1,width+5,2,2.9)
            panel(x,bottom,.94,z+height-bottom-1,.84,BAR,1.02)
            for y in range(int(bottom)+9,int(top),10):
                panel(x,y,inner,1,.8,BAR,1.02)
        for mark in marks:
            f = mark.fields
            kind = mark.name
            if kind=="Plinth":
                continue
            if kind=="Dentils":
                z = mark.args[0]
                panel(length/2,z+5,length,4,2.2)
                for x in range(3,length,6):
                    panel(x,z,4,5,2)
            elif kind=="Band":
                panel(length/2,mark.args[0],length,3,1.6)
            elif kind=="Cellar":
                for x in mark.args[0]:
                    panel(x,5,12,9,1.1,STONE)
                    panel(x,6,10,7,.65,GLASS,1.6)
                    panel(x,6,1,7,.8,BAR,2.1)
            elif kind=="GreatDoor":
                self.portal(f["x"],f["half"],f["h"])
            elif kind=="Rect":
                width,height = f["size"]
                for x in f["x"]:
                    panel(x+width/2,f["y"],width,height,1.1,
                          {"Ы":TRIM,"И":"Кирпич тёмный","Д":BRICK}[f["color"]],
                          {"Ы":.5,"И":1.6,"Д":2.7}[f["color"]])
            elif kind=="Hood":
                for x in f["x"]:
                    hood(x,f["y"],f["w"])
            elif kind in ("Window","Hooded","Arched"):
                for x in f["x"]:
                    window(x,f["y"],*f["size"],kind=="Arched")
                    if kind=="Hooded":
                        hood(x,f["y"]+f["size"][1]+5,f["size"][0]+10)
            else:
                raise ValueError(kind)

    def portal(self,x,half,h):
        def vault(i,r):
            return h-22+18*sqrt(1-(i/(r+1))**2)+max(4-abs(i)/2,0)
        def arch(r,depth,material):
            points = [V((x+i,-depth,vault(i,r)+(r-half))) for i in range(-r,r+1)]
            self.loft([[V((x-r,y,0)),V((x+r,y,0))]+[V((p.x,y,p.z)) for p in reversed(points)]
                       for y in (-depth,-depth+.45)],material)
        arch(half+5,2,TRIM)
        arch(half,2.4,GLASS)
        for sign in (-1,1):
            self.block((x+sign*(half+4)-4.5,-3.5,h-26),(9,4,5),TRIM)
            for a,b in [(0,15),(15,29)]:
                self.block((x+sign*(a+b)/2-(b-a)/2,-3,0),(b-a,1,44),WOOD)
            for y in (4,17,29,41):
                self.block((x+sign*7.5-7,-3.6,y),(14,1,1.4),BAR)
            for i in (2,7,13,16,22,28):
                self.block((x+sign*i-.6,-3.8,0),(1.2,1,44),BAR)
            for y in (19,30):
                self.block((x+sign*7.5-3.5,-3.5,y),(7,1,9),GLASS)
            for y in (16,26,36):
                self.block((x+sign*22-5,-3.5,y),(10,1,8),GLASS)
            self.rod([(x+sign*2,-4,18),(x+sign*2,-4,24)],.62,"Латунь")
        self.block((x-half,-3.7,44),(2*half,1.4,5),WOOD)
        for i in range(-24,25,6):
            self.block((x+i-.67,-3.1,49),(1.34,1,max(1,vault(i,half)-49)),WOOD)
        for z in (55,62,69):
            length = 2*half*sqrt(1-((z-54)/22)**2)
            self.block((x-length/2,-3.1,z),(length,1,1.15),WOOD)
        self.block((x-2.5,-3.2,h+1),(5,2,8),TRIM)

    def roof(self,size,shape="Ridged",color=METAL):
        w,d,h = size
        hip = min(w,d)/2 if shape=="Hipped" else 0
        if shape=="Gabled":
            self.loft([[V((0,y,0)),V((w,y,0)),V((w/2,y,h))] for y in (0,d)],color)
            for y in range(0,d+1,12):
                self.rod([(0,y,0),(w/2,y,h),(w,y,0)],.43,SEAM)
            self.rod([(w/2,0,h),(w/2,d,h)],.72,SEAM)
            return
        if shape not in ("Hipped","Ridged"):
            raise ValueError(shape)
        sx,sy = (hip,hip) if hip else (0,d/2)
        if hip and w==d:
            sx-=.05
        self.loft([[V((x,y,z)) for x,y in [(a,b),(w-a,b),(w-a,d-b),(a,d-b)]]
                   for a,b,z in [(0,0,0),(sx,min(sy,d/2-.04),h)]],color)
        for x in range(1,w,12):
            t = min(x,w-x,sx)/sx if sx else 1
            for y,sign in [(0,1),(d,-1)]:
                self.rod([(x,y,0),(x,y+sign*sy*t,h*t)],.41,SEAM)
        if hip:
            for y in range(1,d,12):
                t = min(y,d-y,sy)/sy
                for x,sign in [(0,1),(w,-1)]:
                    self.rod([(x,y,0),(x+sign*sx*t,y,h*t)],.41,SEAM)
            for x,a in [(0,sx),(w,w-sx)]:
                for y,b in [(0,sy),(d,d-sy)]:
                    self.rod([(x,y,0),(a,b,h)],.75,SEAM)
        if w-2*sx>.2:
            self.rod([(sx,d/2,h),(w-sx,d/2,h)],.86,SEAM)

    def battlement(self,w,d):
        self.block((-2,-2,0),(w+4,d+4,5),TRIM)
        self.block((0,0,5),(w,d,1),METAL)
        for x,y,a,b in [(0,0,w,5),(0,d-5,w,5),(0,5,5,d-10),(w-5,5,5,d-10)]:
            self.block((x,y,5),(a,b,7),BRICK)
            self.block((x-.04,y-.04,12),(a+.08,b+.08,1),TRIM)
        for direction,length in enumerate((w,d)):
            gaps = max(1,(length-8)//14)
            for i in range(gaps+1):
                p = (length-8)*i//gaps
                for side in (0,1):
                    if direction==0:
                        x,y,a,b = p,side*(d-5),8,5
                    elif 0<i<gaps:
                        x,y,a,b = side*(w-5),p,5,8
                    else:
                        continue
                    self.block((x,y,13),(a,b,5),BRICK)
                    self.block((x-1,y-1,18),(a+2,b+2,4),TRIM,.36)

    def round_wall(self,f):
        r,h = f["side"]/2,f["h"]
        self.drum(r,r,[(0,r),(h,r)],"Раствор",96)
        for row,z in enumerate(range(0,h,4)):
            for i in range(26):
                a = (i+.5*(row%2))*tau/26
                u = radial(a)
                v = radial(a+pi/2)
                self.box(V((r,r,z+2))+u*(r-.03),(.85,7.7,3.7),
                         self.rng.choice([BRICK,BRICK,"Кирпич светлый"] if z>=9 else [STONE]),
                         .1,(u,v,UP))
        for mark in f["marks"]:
            if mark.name!="Slit":
                raise ValueError(mark.name)
            for x in mark.fields["x"]:
                a = -pi/2+(x+f["shift"]-f["width"]/2)/r
                u,v = radial(a),radial(a+pi/2)
                z,h = mark.fields["y"],mark.fields["h"]
                p = V((r,r,z+h/2))
                self.box(p+u*(r+1),(2,7,h+3),TRIM,.2,(u,v,UP))
                self.box(p+u*(r+2.1),(.4,3,h),GLASS,.1,(u,v,UP))

    def build(self, node):
        f, kind = node.fields,node.name
        size = f.get("size")
        if kind=="Walls":
            marks = f.get("south",[])
            base = next((m.args[0] for m in marks if m.name=="Plinth"),9)
            self.masonry(size,base)
            for face in ("south","east"):
                self.part("Фасад • "+face)
                self.facade(face,size,f.get(face,[]))
        elif kind=="Roof":
            self.part("Скаты")
            self.roof(size,f["shape"])
        elif kind=="Battlement":
            self.part("Парапет")
            self.battlement(*size)
        elif kind=="Block":
            self.part("Блок")
            skin = f["skin"]
            if isinstance(skin,str):
                # Нахлёст ступеней парапета. Внутренние блоки чуть глубже наружных.
                w,d,h = size
                inset = (28-h)*.012 if skin=="Brick" and d==6 else 0
                lift = .06 if skin=="Trim" and size==(20,8,4) else 0
                self.block((0,inset-lift,0),(w,d-2*inset+2*lift,h),
                           {"Trim":TRIM,"Brick":BRICK,"Stones":STONE}[skin])
            elif skin.name=="Plain":
                self.block((0,0,0),size,STONE if skin.args[0]=="ё" else METAL)
            elif skin.name=="Grille":
                w,d,h = size
                self.block((0,0,h-1),(w,d,1),BAR)
                for i in range(0,max(w,d),skin.fields["step"]):
                    self.block((i if w>d else 0,i if d>w else 0,0),(1,1,h-1),BAR)
            else:
                raise ValueError(skin)
        elif kind=="Ball":
            self.part("Шар")
            w,d,h = size
            self.drum(w/2,d/2,[(h*(1+sin(a))/2,w*cos(a)/2)
                               for a in [pi*j/20 for j in range(-9,10)]],TRIM)
        elif kind=="Finial":
            self.part("Шпиль")
            self.block((-1,-1,-3),(2,2,f["h"]+3),METAL)
            self.ball((0,0,0),3,SEAM)
            self.ball((0,0,f["h"]),2,SEAM)
        elif kind=="Chimney":
            self.part("Труба")
            h = f["h"]
            self.masonry((14,14,h),0)
            self.block((-1,-1,h-12),(16,16,2),TRIM)
            self.block((-2,-2,h),(18,18,4),TRIM)
            self.block((3,3,h+4),(8,8,1),"Устье")
        elif kind=="Pipe":
            self.part("Водосток")
            h = f["h"]
            self.drum(1.5,1.5,[(0,1.5),(h,1.5),(h+4,3.5),(h+5,3.5)],METAL)
            for z in (h*.4,h*.8):
                self.drum(1.5,1.5,[(z,2.5),(z+2,2.5)],SEAM)
        elif kind in ("Gable","Dormer"):
            self.part("Щипец")
            w = size[0] if size else f["w"]
            if kind=="Gable":
                _,d,h = size
                self.roof((w,d,h),"Gabled")
                self.loft([[V((0,y,0)),V((w,y,0)),V((w/2,y,h))] for y in (-1,0)],BRICK)
                self.rod([(-2,-1,0),(w/2,-1,h+2),(w+2,-1,0)],2.3,TRIM)
            else:
                h = f["h"]
                self.block((0,0,0),(w,40,h),STONE)
                self.block((4,-1,4),(w-8,1.2,h-7),GLASS)
                self.block((w/2,-2,4),(1,1,h-7),WOOD)
                self.part("Кровля слухового окна")
                self.roof((w,40,w/2+2),"Gabled")
                for v in self.mesh.vertices:
                    v.z += h
        elif kind=="RoundWalls":
            self.part("Круглая стена")
            self.round_wall(f)
        elif kind=="Drum":
            self.part("Венец")
            w,d,h = size
            skin = f["skin"]
            mat = METAL if skin=="Sheets" else BRICK if skin=="BrickRim" else TRIM
            self.drum(w/2,d/2,[(0,w/2),(h,w/2)],mat,96)
            if not isinstance(skin,str) and "step" in skin.fields:
                for i in range(32):
                    a = i*tau/32
                    self.box(V((w/2,d/2,h/2))+radial(a)*w/2,(2,4,h),TRIM,.15,
                             (radial(a),radial(a+pi/2),UP))
            if skin=="Sheets":
                for i in range(12):
                    center = V((w/2,d/2,h))
                    self.rod([center,center+radial(i*tau/12)*w/2],.35,SEAM)
        elif kind=="RoundMerlons":
            self.part("Зубцы")
            for i in range(16):
                p = radial(i*tau/16)*f["radius"]
                self.block(p-V((4,4,0)),(8,8,5),BRICK)
                self.block(p-V((5,5,-5)),(10,10,4),TRIM)
        elif kind=="Bush":
            from garden import Garden
            garden = Garden(0)
            garden.rng.seed(node.line)
            self.parts = garden.build()
            for mesh in self.parts.values():
                for v in mesh.vertices:
                    v *= f["side"]/25
                    v += V((f["side"]/2,f["side"]/2,-f["side"]*.16))
        else:
            raise ValueError(f"palace.ron:{node.line}: {kind}")
        return self.parts
