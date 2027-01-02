"""Детали усадьбы поверх общей геометрии Palace. Входные размеры — из RON."""
from math import cos, sin, pi, tau, sqrt, hypot

from mathutils import Vector as V

from palace import Palace, BRICK, TRIM, STONE, METAL, SEAM, GLASS, BAR, WOOD, X, Y, UP
from fences import leaf, IRON, EDGE
from garden import Garden
from trees import radial


class Estate(Palace):
    def facade(self, face, size, marks):
        w,d,_ = size
        length = w if face=="south" else d
        origin = V((0,0,0)) if face=="south" else X*w
        along,out = (X,-Y) if face=="south" else (Y,X)

        def point(x,z,depth):
            return origin+along*x+UP*z+out*depth

        def panel(x,z,width,height,mat,depth=.6,offset=.6):
            self.box(point(x,z+height/2,offset+depth/2),(width,depth,height),mat,.1,(along,out,UP))

        def door(x,z,width,height,kind):
            half = width/2
            if kind=="Gates":
                curve = [(x+i*half/12,z+height-4*(i/12)**2) for i in range(-12,13)]
            elif kind=="Door":
                curve = [(x+i*half/12,z+height-(abs(i)/12)*width*.84) for i in range(-12,13)]
            else:
                curve = [(x-half,z+height),(x+half,z+height)]
            for sign in (-1,1):
                panel(x+sign*(half+1.6),z,3.2,curve[0][1]-z,TRIM,2.2)
            self.rod([point(a,b+1.2,1.8) for a,b in curve],2.1,TRIM)
            self.rod([point(a,b+3.6,2.1) for a,b in curve],.78,STONE)
            self.loft([[point(x-half,z,t),point(x+half,z,t)]+
                       [point(a,b,t) for a,b in reversed(curve)] for t in (.72,1.4)],WOOD)
            for i in range(1,int(width),4):
                a = x-half+i
                top = height-5 if kind!="PanelDoor" else height
                panel(a,z,.56,top,"Тёмное дерево",.32,1.42)
            if kind=="PanelDoor":
                for sign in (-1,1):
                    p = x+sign*width*.25
                    panel(p,z+3,width*.38,15,"Тёмное дерево",.52,1.5)
                    panel(p,z+5,width*.3,11,WOOD,.5,2.05)
                    panel(p,z+21,width*.39,height-25,GLASS,.6,1.55)
                    panel(p,z+21,1,height-25,WOOD,.72,2.15)
                    panel(p,z+30,width*.4,1,WOOD,.72,2.15)
            else:
                for y in (6,height*.57):
                    panel(x,z+y,width,1.4,BAR,.58,1.68)
            panel(x,z,1.15,height-2,"Тёмное дерево",.72,1.64)
            for sign in (-1,1):
                self.ball(point(x+2*sign,z+height*.44,2.6),.81,"Латунь")

        for mark in marks:
            kind,f = mark.name,mark.fields
            if kind=="Quoins":
                for right,enabled in enumerate(mark.args):
                    if enabled:
                        for j,z in enumerate(range(13,size[2],7)):
                            width = 9 if j%2==0 else 6
                            panel(length-width/2 if right else width/2,z,width,6,TRIM,1.46)
            elif kind=="Rect":
                width,height = f["size"]
                color = {"Ы":TRIM,"Ь":STONE,"ё":"Светлый камень","(":STONE,"И":"Кирпич тёмный",
                         "Д":BRICK,"Г":"Кирпич светлый","Ц":"Раствор"}[f["color"]]
                for x in f["x"]:
                    depth = .32 if height>8 else 1.8
                    offset = .52 if height>8 else 1.05+mark.line*.002
                    if f["color"]=="Д":
                        offset = 2.9
                    panel(x+width/2,f["y"],width,height,color,depth,offset)
            elif kind=="Sash":
                width,height = f["size"]
                z = f["y"]
                for x in f["x"]:
                    panel(x,z,width,height,WOOD,1.6,1.1)
                    panel(x,z+2,width-4,height-4,GLASS,.62,2.72)
                    panel(x,z+2,1,height-4,WOOD,.65,3.36)
                    for y in range(10,height-4,10):
                        panel(x,z+y,width-4,1,WOOD,.68,3.34)
                    panel(x,z-2,width+3,2,METAL,3.1,1.1)
            elif kind in ("Door","PanelDoor","Gates"):
                for x in f["x"] if kind=="Gates" else [f["x"]]:
                    door(x,f["y"],*f["size"],kind)
            elif kind=="Arched":
                w,h = f["size"]
                z = f["y"]
                for x in f["x"]:
                    arc = [point(x+w*.5*cos(i*pi/20),z+h-w*.5+w*.5*sin(i*pi/20),1.6)
                           for i in range(21)]
                    self.loft([[point(x-w/2,z,t),point(x+w/2,z,t)]+
                               [p+out*(t-1.6) for p in arc] for t in (1.15,1.6)],GLASS)
                    self.rod(arc,1.13,TRIM)
                    for sign in (-1,1):
                        panel(x+sign*(w/2+1),z,2,h-w/2,TRIM,1.8)
                    panel(x,z-2,w+5,2,TRIM,2.9)
                    panel(x,z,.82,h-1,WOOD,.78,1.65)
                    for y in range(9,int(h-w/2),10):
                        panel(x,z+y,w,1,WOOD,.78,1.65)
            elif kind=="Lancet":
                width,height = f["size"]
                z = f["y"]
                for x in f["x"]:
                    top = z+height
                    arc = [(x+i*width/2, top-width*.866+width*(sqrt(1-(.5+.5*abs(i))**2)))
                           for i in [j/12 for j in range(-12,13)]]
                    self.loft([[point(x-width/2,z,t),point(x+width/2,z,t)]+
                               [point(a,b,t) for a,b in reversed(arc)] for t in (.65,1.2)],GLASS)
                    self.rod([point(a,b,1.5) for a,b in arc],1.4,TRIM)
                    for sign in (-1,1):
                        panel(x+sign*(width/2+1),z,2,arc[0][1]-z,TRIM,2)
                    panel(x,z-2,width+8,3,TRIM,2.8)
                    panel(x,z,1,height-1,BAR,.66,1.27)
                    for y in range(8,int(height-width*.9),9):
                        panel(x,z+y,width,1,BAR,.85,1.27)
                    self.rod([point(x-width/2-4,top-width/2+2,2),
                              point(x,top+6,2),point(x+width/2+4,top-width/2+2,2)],1.45,TRIM)
            elif kind=="Clock":
                c = point(f["x"],f["y"],1.7)
                r = f["r"]
                for radius,offset,material in [(r,0,TRIM),(r-1.8,.5,STONE),(r-2.6,1,"Светлый камень")]:
                    self.rod([c+out*offset,c+out*(offset+.6)],radius,material,48)
                for i in range(12):
                    d = along*sin(i*tau/12)+UP*cos(i*tau/12)
                    self.rod([c+out*1.75+d*(r-4.6),c+out*1.75+d*(r-3.2)],.4,BAR)
                for d in (along*5+UP*2.5,-along*5+UP*5):
                    self.rod([c+out*2,c+out*2+d],.52,BAR)
                self.ball(c+out*2.1,.84,"Латунь")
            else:
                super().facade(face,size,[mark])

    def octagon(self,side,cut,z,h,material,extra=0):
        a,b = -extra, side+extra
        c = cut+extra/2
        xy = [(a+c,a),(b-c,a),(b,a+c),(b,b-c),(b-c,b),(a+c,b),(a,b-c),(a,a+c)]
        self.loft([[V((x,y,t)) for x,y in xy] for t in (z,z+h)],material)
        return xy

    def shaft(self,f):
        w,_,h = f["size"]
        cut = f["cut"]
        self.part("Восьмигранная кладка")
        self.octagon(w,cut,0,h,"Раствор")
        for row,z in enumerate(range(0,h,4)):
            corners = [(cut,0),(w-cut,0),(w,cut),(w,w-cut),(w-cut,w),(cut,w),(0,w-cut),(0,cut)]
            for a,b in zip(corners,corners[1:]+corners[:1]):
                p = V((*a,z))
                way = V((b[0]-a[0],b[1]-a[1],0))
                d = way.normalized()
                out = d.cross(UP)
                for x in range(-4*(row%2),round(way.length),8):
                    start,end = max(0,x),min(way.length,x+8)
                    if end-start<.5:
                        continue
                    mat = self.rng.choice([BRICK,BRICK,"Кирпич светлый","Кирпич тёмный"])
                    self.box(p+d*((end+start)/2)+out*.21+UP*min(2,(h-z)/2),
                             (end-start-.22,.62,min(4,h-z)-.24),mat,.12,(d,out,UP))
        for face,offset in [("south",X*cut),("east",Y*cut)]:
            self.part("Фасад • "+face)
            self.facade(face,(w,w,h),f.get(face,[]))
            for p in self.mesh.vertices:
                p += offset

    def arch(self,f):
        w,d,h = f["size"]
        axis,r,top = f["axis"],f["half"],f["vault"]
        def vault(i,half,high):
            return high-22+18*sqrt(1-(i/(half+1))**2)+max(0,4-abs(i)/2)
        self.part("Свод")
        for i in range(w):
            x = i-axis
            z = vault(x,r,top) if abs(x)<=r else 0
            self.block((i,0,z),(1,d,h-z),"Раствор",.04)
        for z in range(0,h,4):
            for x in range(-4*(z//4%2),w,8):
                low,high = max(0,x),min(w,x+8)
                if abs((low+high)/2-axis)<r and z<top:
                    continue
                self.block((low,-.48,z),(high-low-.25,.62,3.74),
                           self.rng.choice([BRICK,BRICK,"Кирпич светлый"]))
        self.part("Каменная арка")
        for sign in (-1,1):
            self.block((axis+sign*(r+2.5)-2.5,-1.2,0),(5,2,top-20),TRIM)
            self.block((axis+sign*(r+4)-4,-2,top-26),(8,3,5),TRIM)
        for i in range(-r,r,3):
            j = min(i+3,r)
            points = [(axis+i,vault(i,r,top)),(axis+j,vault(j,r,top)),
                      (axis+j,vault(j,r+5,top+5)),(axis+i,vault(i,r+5,top+5))]
            self.loft([[V((x,y,z)) for x,z in points] for y in (-1.35,0)],TRIM)
        self.block((axis-2,-1.9,top-3),(4,2.6,9),TRIM)

    def picture(self,skin,size):
        w,d,h = size
        if d==28:
            leaf(h).build(self)
            for p in self.mesh.vertices:
                p.x,p.y = .5-p.y,p.x
        elif w==10 and d==10:
            self.block((.6,.6,0),(8.8,8.8,h),"Фонарь")
            for x in (.5,w-.5):
                for y in (.5,d-.5):
                    self.block((x-.5,y-.5,0),(1,1,h),BAR)
            for z in (0,h-1):
                self.block((0,0,z),(w,d,1),BAR)
        else:
            face = "east" if w==1 else "south"
            rows = skin.fields[face]
            for j,row in enumerate(reversed(rows)):
                for i,ch in enumerate(row):
                    if ch==".":
                        continue
                    mat = {"J":GLASS,"z":BAR,"B":WOOD,"Ц":"Раствор","Ы":TRIM,"Ъ":STONE}[ch]
                    at = (0,i,j) if face=="east" else (i,0,j)
                    self.block(at,(1,1,1),mat,.065)

    def flowers(self,f):
        self.part("Листва клумбы")
        garden = Garden(4)
        s = f["side"]
        for x in range(3,s,6):
            for y in range(3,s,6):
                distance = hypot(x-s/2,y-s/2)
                if distance>s/2-1:
                    continue
                p = V((x,y,0))
                height = 4+self.rng.uniform(0,3)+(s/2-distance)*.1
                for i in range(12):
                    direction = radial(i*2.4)
                    self.mesh.leaf(p+UP*(height*.45),direction+UP*.7,direction.cross(UP),4,
                                   self.rng.choice(["Лист0","Лист1","Лист2","Лист3"]))
                for i in range(3):
                    center = p+radial(i*2.4)*1.4+UP*(height+self.rng.random())
                    garden.stem([p,center],.17)
                    color = self.rng.choice(f["colors"])
                    garden.flower(center,color,1.7,7)
        self.parts.update(garden.parts)

    def build(self,node):
        f,kind = node.fields,node.name
        self.part(kind)
        if kind=="Foot":
            for z,extra in [(0,4),(7,3)]:
                self.octagon(f["side"],f["cut"],z,7,TRIM,extra)
        elif kind=="Shaft":
            self.shaft(f)
        elif kind=="Crown":
            side,cut = f["side"],f["cut"]
            for z,h,extra in [(-5,5,2),(0,5,4),(5,4,3)]:
                self.octagon(side,cut,z,h,TRIM,extra)
            for i in range(8):
                a = (i+.5)*tau/8
                p = V((side/2,side/2,5))+radial(a)*(side/2+1)
                self.block(p-V((4,4,0)),(9,9,13),TRIM)
        elif kind=="ConeRoof":
            r,h = f["side"]/2,f["h"]
            self.drum(r,r,[(0,r),(h,.31)],METAL,48)
            for i in range(12):
                self.rod([V((r,r,0))+radial(i*tau/12)*r,(r,r,h)],.39,SEAM)
            self.ball((r,r,h-1.5),3.8,SEAM)
            self.block((r-1,r-1,h),(2,2,f["pole"]),BAR)
            self.ball((r,r,h+f["pole"]),2,SEAM)
        elif kind=="Arch":
            self.arch(f)
        elif kind=="Block" and getattr(f["skin"],"name",None)=="Picture":
            self.picture(f["skin"],f["size"])
        elif kind=="Block" and getattr(f["skin"],"name",None)=="Plain" and f["skin"].args[0]=="Ь":
            self.block((0,0,0),f["size"],STONE)
        elif kind=="Block" and f["skin"]=="Trim" and f["size"]==(31,16,6):
            self.block((-.06,-.1,0),(31.12,16.2,6),TRIM)
        elif kind=="Block" and f["skin"]=="Brick":
            w,d,h = f["size"]
            inset = max(0,28-h)*.02 if d in (7,12) else 0
            self.block((0,inset,0),(w,d-2*inset,h),BRICK)
        elif kind=="Drum":
            w,d,h = f["size"]
            mat = {"%":BRICK,"I":TRIM,"B":"Земля"}[f["skin"].args[0]]
            self.drum(w/2,d/2,[(0,w/2),(h,w/2)],mat,96)
            if mat==TRIM:
                self.drum(w/2,d/2,[(h,w/2),(h+.7,w/2-.45)],"Светлый камень",96)
        elif kind=="Flowers":
            self.flowers(f)
        else:
            self.parts.clear()
            return super().build(node)
        return self.parts
