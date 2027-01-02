"""Детали городских зданий. Все входные координаты — в точках плана."""
from math import cos, sin, pi, sqrt, tau, radians
from mathutils import Vector as V

from palace import Palace, BRICK, TRIM, STONE, METAL, SEAM, GLASS, BAR, WOOD, X, Y, UP
from town_plan import assets, read

LIGHT = "Светлый камень"
DARK = "Кирпич тёмный"
RED = "Черепица"
IRON = "Чугун"
GOLD = "Латунь"
WHITE = "Белила"
PLASTER = "Штукатурка"
LOG = "Бревно"
GREEN = "Зелёная жесть"
palette = {
    BRICK:(.53,.117,.045), DARK:(.32,.061,.025), "Кирпич светлый":(.69,.17,.075),
    "Раствор":(.235,.085,.05), TRIM:(.83,.68,.5), STONE:(.36,.29,.23),
    LIGHT:(.97,.85,.69), METAL:(.16,.21,.26), SEAM:(.33,.415,.49),
    GLASS:(.04,.12,.22), BAR:(.092,.114,.14), WOOD:(.19,.065,.026),
    IRON:(.04,.05,.065), "Кромка":(.23,.26,.32), GOLD:(.96,.56,.092), WHITE:(.89,.87,.77),
    PLASTER:(.72,.56,.39), LOG:(.32,.128,.049), GREEN:(.055,.25,.14),
    RED:(.49,.085,.038), "Рубин":(.66,.043,.026), "Шифер":(.29,.315,.37),
    "Земля":(.13,.19,.057), "Мох":(.14,.29,.055), "Плющ":(.034,.15,.045),
    "Синяя краска":(.057,.21,.52), "Оранжевый":(.97,.31,.046), "Устье":(.022,.013,.01),
}
tones = {"a":PLASTER,"x":STONE,"i":"Шифер","m":STONE,"n":GREEN,"e":GREEN,"K":IRON,
         "z":IRON,"k":IRON,"B":WOOD,"b":LOG,"5":WOOD,"R":DARK,"r":"Рубин","w":WHITE,
         "l":LIGHT,"y":GOLD,"Y":GOLD,"<":BAR,"Г":"Кирпич светлый","И":DARK,"Ц":DARK,
         "Ь":STONE,"Ы":TRIM,"ё":LIGHT,"Ё":WHITE,"Щ":STONE,"#":BAR,"$":GREEN,"=":GREEN}
house = read(assets / "buildings/house.ron")["body"].fields


class Town(Palace):
    def __init__(self, site):
        super().__init__()
        self.site = site
        self.rng.seed(f"{site.x},{site.y}")
        self.key = site.key

    def facade(self, face, size, marks, origin=None, depth=0):
        w,d,h = size
        length = w if face in ("south","north") else d
        start,along,out = {
            "south":(V((0,0,0)), X,-Y), "east":(X*w,Y,X),
            "north":(X*w+Y*d,-X,Y), "west":(Y*d,-Y,-X),
        }[face]
        if origin is not None:
            start = origin
        def point(x,z,t):
            return start + along*x + UP*z + out*t

        def panel(x,z,width,height,mat,t=1.4,thick=1):
            self.box(point(x,z+height/2,t),(width,thick,height),mat,.14,(along,out,UP))

        def window(x,z,width,height,frame=WHITE,shutters=False):
            panel(x,z,width+4,height+5,frame,1.7,2.2)
            panel(x,z+1,width-2,height-2,GLASS,2.85,.35)
            panel(x,z-2,width+7,2.4,TRIM,2,4.4)
            for p in (-width/4,0,width/4):
                panel(x+p,z+1,1.05,height-2,frame,3.15,.6)
            for k in (1,2):
                panel(x,z+height*k/3,width-1,1.1,frame,3.15,.65)
            if shutters:
                for sign in (-1,1):
                    pos = x+sign*(.75*width+2)
                    panel(pos,z,width/2,height,GREEN,2.7,1.5)
                    for y in range(2,height,4):
                        panel(pos,z+y,width/2,1,WOOD,3.6,.45)
                for i in range(-4,5):
                    panel(x+i*width/9,z+height+4,1.4,5-abs(i)*.7,frame,2.2,1.9)
                self.rod([point(x-width/2-4,z+height+3,3),point(x,z+height+10,3),
                          point(x+width/2+4,z+height+3,3)],1.35,frame)
            elif self.key=="house":
                panel(x,z+height+2,width+6,2,TRIM,1.9,3)

        def door(x,z,width,height):
            panel(x,z,width+5,height+3,TRIM,1.5,2)
            panel(x,z,width,height,WOOD,2.7,1)
            for sign in (-1,1):
                p = x+sign*width/4
                panel(p,z+height*.51,width*.38,height*.38,GLASS,3.3,.4)
                panel(p,z+3,width*.34,height*.32,LOG,3.35,.55)
                panel(p,z+height*.69,width*.4,1,TRIM,3.75,.7)
                self.ball(point(x+sign*2,z+height*.43,4.1),.83,GOLD)
            panel(x,z,1.4,height,IRON,3.8,1)

        def arch(x,z,width,height,kind,fill):
            r = width/2
            top = z+height
            spring = top-r
            arc = [(x+r*cos(i*pi/16),spring+r*sin(i*pi/16)) for i in range(17)]
            frame = WHITE if kind=="Arched" else DARK
            if kind=="Pointed":
                arc = [(x+r*i/8,top-r*1.8*abs(i/8)**1.45) for i in range(8,-9,-1)]
                spring = arc[0][1]
            if fill!="Empty":
                color = {"Glass":GLASS,"Planks":WOOD,"Bricks":BRICK,"HalfBricks":GLASS,
                         "Wall":BRICK,"Niche":IRON,"S":DARK}[fill]
                t = -depth/2 if depth else 1.1
                if fill=="Niche" and z>=155:
                    t = 2.3
                self.loft([[point(x-r,z,k),point(x+r,z,k)]+[point(a,b,k) for a,b in arc]
                           for k in (t-.3,t+.3)],color)
                if fill=="HalfBricks":
                    panel(x,z,width,height*.55,BRICK,t+.65,1)
                if fill in ("Planks","Glass","HalfBricks"):
                    for i in range(-1,2):
                        panel(x+i*width/4,z,.8,spring-z,WOOD,t+.5,.7)
                    panel(x,spring-1,width,1.2,WOOD,t+.55,.75)
            self.rod([point(a,b,1.6) for a,b in arc],1.5,frame)
            if kind!="Pointed":
                for i in range(11):
                    a = (i+.5)*pi/11
                    u = along*cos(a)+UP*sin(a)
                    self.box(point(x,spring,1.5)+u*(r+1.5),(3.3,2.6,(r+1.5)*.27),
                             BRICK if i%2 else "Кирпич светлый",.15,(u,out,u.cross(out)))
            for sign in (-1,1):
                panel(x+sign*(r+1),z,2.25,spring-z,frame,1.5,2.8)
            if fill!="Planks":
                panel(x,z-1.5,width+5,1.7,TRIM,1.4,3.5)

        for mark in marks:
            if isinstance(mark,str):
                continue
            f,k = mark.fields, mark.name
            if k=="LogEnds":
                for x in mark.args[0]:
                    for z in range(20,h,8):
                        self.rod([point(x+3,z,0),point(x+3,z,6)],3.65,LOG,12)
                        self.rod([point(x+3,z,6),point(x+3,z,6.2)],2.75,PLASTER,12)
            elif k=="Corbels":
                for x in range(3,length,7):
                    panel(x,mark.args[0],4,8,DARK,1.4,3)
                    panel(x,mark.args[0]+5,5,3,BRICK,2.6,4)
            elif k=="Peel":
                for i in range(length//10):
                    z = self.rng.uniform(3,19) if f["from"]=="i" else self.rng.uniform(25,h-10)
                    x = self.rng.uniform(5,length-5)
                    self.box(point(x,z,.91),(self.rng.uniform(3,11),.25,3),tones[f["color"]],
                             .11,(along,out,UP))
            elif k in ("Plinth","Fieldstone","Plaster"):
                continue
            elif k=="PanelDoor":
                door(f["x"],f["y"],*f["size"])
            elif k=="Oculus":
                for x in f["x"]:
                    for r,t,color in [(f["r"]+2,1.3,TRIM),(f["r"],2,GLASS)]:
                        self.rod([point(x,f["y"],t),point(x,f["y"],t+1)],r,color,24)
            else:
                width,height = f["size"]
                z = f["y"]
                for x in f["x"]:
                    if k=="Rect":
                        color = tones[f["color"]]
                        if width==length and height==h:
                            continue
                        lift = .65 if width==length else 1.55
                        lift += .004*mark.line
                        if width<4 and height<6:
                            lift = 3.6
                        if width==1 and height>10:
                            lift = 3.8
                        panel(x+width/2,z,width,height,color,lift,1.2)
                    elif k in ("Casement","Carved"):
                        window(x,z,width,height,WHITE if f.get("frame")!="e" else GREEN,k=="Carved")
                        if f.get("is_shut"):
                            panel(x,z,width,height,GREEN,4,1.2)
                            for i in range(1,height,4):
                                panel(x,z+i,width,1,LOG,4.7,.45)
                    elif k in ("RoundArch","Arched","Pointed","Blind"):
                        arch(x,z,width,height,k,f.get("fill","Glass"))
                    else:
                        raise ValueError(k)

    def walls(self, f):
        w,d,h = f["size"]
        self.part("Стены")
        stone = next((m.args[0] for m in f.get("south",[])
                      if getattr(m,"name","") in ("Plinth","Fieldstone")),8)
        if self.key in ("house","sugar_mill","cafe"):
            self.masonry((w,d,h),stone)
            self.back_masonry(w,d,h,stone)
            if self.key=="sugar_mill":
                self.block((.8,.8,stone),(w-1.6,d-1.6,h-stone),PLASTER)
        else:
            color = {"first_school":LOG,"red_house":"Рубин","january_13":TRIM,
                     "education_center":PLASTER}[self.key]
            self.block((0,0,0),(w,d,h),color)
            if self.key=="first_school":
                self.block((-.5,-.5,0),(w+1,d+1,stone),STONE)
                for z in range(stone+4,h,8):
                    for x in (0,w):
                        self.rod([(x,0,z),(x,d,z)],3.85,LOG,12)
                    for y in (0,d):
                        self.rod([(0,y,z),(w,y,z)],3.85,LOG,12)
        for face,other in (("south","north"),("east","west")):
            marks = f.get(face,[])
            self.part("Фасад • "+face)
            self.facade(face,f["size"],marks)
            if self.key=="first_school":
                self.raise_trim(face)
            self.part("Фасад • "+other)
            rear = [m for m in marks if getattr(m,"name","") in ("Carved","LogEnds","Casement","RoundArch")
                    or getattr(m,"name","")=="Rect" and (m.fields["size"][1]<=3 or m.fields["size"][1]>=h-8)]
            self.facade(other,f["size"],rear)
            if self.key=="first_school":
                self.raise_trim(other)

    def raise_trim(self,face):
        out = {"north":Y,"south":-Y,"east":X,"west":-X}[face]
        for v in self.mesh.vertices:
            v += out*3.6

    def back_masonry(self,w,d,h,base):
        # Кладка ложится в ту же часть, что и лицевая: поворачиваем только новое.
        self.part("Стена")
        start = len(self.mesh.vertices)
        self.masonry((w,d,h),base,core=False)
        for v in self.mesh.vertices[start:]:
            v.x,v.y = w-v.x,d-v.y

    def roof_cover(self, size, shape, color):
        w,d,h = size
        if shape=="Ridged" and w<d:
            self.roof(size,"Gabled",color)
        else:
            self.roof(size,shape,color)
        if color==RED:
            for i in range(1,round(h/3)):
                t = i/round(h/3)
                for j in (t/2,1-t/2):
                    if w>d:
                        self.rod([(0,d*j,h*t),(w,d*j,h*t)],.45,DARK)
                    else:
                        self.rod([(w*j,0,h*t),(w*j,d,h*t)],.45,DARK)
        if shape in ("Gabled","Ridged"):
            if shape=="Gabled" or w<d:
                for y in (0,d):
                    self.loft([[V((0,t,0)),V((w,t,0)),V((w/2,t,h))] for t in (y-.5,y+.5)],PLASTER)
            else:
                for x in (0,w):
                    self.loft([[V((t,0,0)),V((t,d,0)),V((t,d/2,h))] for t in (x-.5,x+.5)],BRICK)

    def cottage(self):
        s,p = self.site,house
        a = p["inset"]
        w,d = s.w-2*a,s.d-2*a
        h = p["base"]+p["floor"]*s.floors
        wide = w>d
        self.part("Кладка")
        self.masonry((w,d,h),p["base"])
        self.back_masonry(w,d,h,p["base"])
        for face,span in (("south",w),("east",d),("north",w),("west",d)):
            self.part("Окна • "+face)
            entrance = face=="south" if wide else face=="east"
            count = max(1,span//p["window_every"]) | int(entrance)
            for floor in range(s.floors):
                z = p["window_up"]+p["floor"]*floor
                if floor:
                    self.facade(face,(w,d,h),[self.mark("Rect", [0],z-p["band"],(span,3),"ё")])
                for i in range(count):
                    x = span*(2*i+1)//(2*count)
                    if entrance and not floor and i==count//2:
                        mark = self.mark("PanelDoor",x,p["door_up"],p["door"])
                    else:
                        mark = self.mark("Casement",[x],z,p["window"])
                    self.facade(face,(w,d,h),[mark])
        for mesh in self.parts.values():
            for v in mesh.vertices:
                v += V((a,a,0))
        self.part("Карниз и крыльцо")
        self.block((a-2,a-2,h),(w+4,d+4,p["cornice"]),TRIM)
        u,v,t = p["step"]
        self.block((w//2-12,-2,0) if wide else (s.w-5,d//2-12,0),
                   (u,v,t) if wide else (v,u,t),STONE)
        self.part("Кровля")
        rise = min(s.w,s.d)*p["rise"]//100
        self.roof_cover((s.w,s.d,rise),"Ridged" if wide else "Gabled",RED if s.roof=="red" else METAL)
        for v in self.mesh.vertices:
            v.z += h+p["cornice"]
        self.part("Печные трубы")
        for pct in p["chimneys"]:
            along = max(s.w,s.d)*pct//100-6
            x,y = (along,s.d//2+8) if wide else (s.w//2-20,along)
            z = h+rise//2
            self.block((x,y,z),(14,14,rise//2+p["chimney_up"]),BRICK)
            top = h+rise+p["chimney_up"]
            self.block((x-2,y-2,top),(18,18,3),TRIM)
            self.block((x+2,y+2,top+3),(10,10,.5),IRON)
        return self.parts

    @staticmethod
    def mark(kind,x,y,size,color=None):
        from palace_ron import Node
        return Node(kind,dict(x=x,y=y,size=size,color=color),[],0)

    def tower(self, f):
        w,d,h = f["size"]
        c = f["cut"]
        self.part("Кладка")
        self.octagon(w,c,0,h,"Раствор")
        corners = [(c,0),(w-c,0),(w,c),(w,w-c),(w-c,w),(c,w),(0,w-c),(0,c)]
        for i,(a,b) in enumerate(zip(corners,corners[1:]+corners[:1])):
            p = V((*a,0))
            edge = V((*b,0))-p
            u = edge.normalized()
            out = u.cross(UP)
            n = round(edge.length)
            for row,z in enumerate(range(0,h,4)):
                for x in range(-4*(row%2),n,8):
                    lo,hi = max(x,0),min(x+8,n)
                    self.box(p+u*((hi+lo)/2)+out*.17+UP*(z+2),(hi-lo-.2,.58,3.8),
                             self.rng.choice([BRICK,BRICK,DARK,"Кирпич светлый"]),.11,(u,out,UP))
            self.part("Грань "+str(i+1))
            self.facade("south",(n,n,h),f["front" if i==1 else "south"])
            # На диагональной грани RON задаёт 64 точки вдоль двух осей.
            scale = edge.length/64 if i==1 else 1
            for v in self.mesh.vertices:
                v[:] = p+u*(v.x*scale)-out*v.y+UP*v.z
            self.part("Кладка")

    def octagon(self,w,c,z,h,mat):
        xy = [(c,0),(w-c,0),(w,c),(w,w-c),(w-c,w),(c,w),(0,w-c),(0,c)]
        self.loft([[V((x,y,t)) for x,y in xy] for t in (z,z+h)],mat)
        return xy

    def bridge(self, f):
        w,d = f["size"]
        def top(x):
            return f["up"]*4*x*(w-x)/w**2
        def bottom(x):
            return -24+4*(f["up"]+15)*x*(w-x)/w**2
        self.part("Доски настила")
        for x in range(0,w,4):
            b = min(w,x+4)
            self.loft([[V((a,y,top(a)+z)) for a,z in [(x,-4),(b,-4),(b,0),(x,0)]]
                       for y in (0,d)],self.rng.choice([WOOD,LOG,LOG]))
        for y in (2,d-2):
            self.part("Фермы")
            for level,r in [(bottom,1.55),(top,1.25)]:
                self.rod([(x,y,level(x)) for x in range(0,w+1,2)],r,IRON)
            for x in range(0,w,14):
                self.rod([(x,y,top(x)),(x,y,bottom(x)),(min(w,x+14),y,top(min(w,x+14)))],.9,BAR)
            self.part("Кованые перила")
            for z in (1,8,15):
                self.rod([(x,y,top(x)+z) for x in range(0,w+1,2)],1 if z==15 else .54,IRON)
            for x in range(0,w,3):
                self.rod([(x,y,top(x)),(x,y,top(x)+(15 if x%18==0 else 8))],
                         .85 if x%18==0 else .36,IRON)
            for x in range(3,w-2,6):
                self.scroll((x,y,top(x)+11.5),X,UP,2.55,.32)

    def ruin(self, f):
        w,d,h = f["size"]
        end = w<d
        span,thick = (d,w) if end else (w,d)
        marks = f["east" if end else "south"]
        tops = f["tops"]
        openings = [(x,m.fields["y"],*m.fields["size"]) for m in marks if getattr(m,"name","")=="RoundArch"
                    for x in m.fields["x"]]
        self.part("Остатки стен")
        # Сечения стены оставляют сквозные отверстия и повторяют обломанный верх.
        def ceiling(x):
            for (a,z),(b,t) in zip(tops,tops[1:]):
                if a<=x<=b:
                    return z+(t-z)*(x-a)/(b-a)
            return tops[-1][1]
        for x in range(span):
            cuts = []
            for cx,z,width,height in openings:
                r = width/2
                dx = abs(x+.5-cx)
                if dx<r:
                    cuts.append((z,z+height-r+sqrt(r*r-dx*dx)))
            low = 0
            for a,b in sorted(cuts)+[(ceiling(x+.5),h)]:
                if a>low:
                    self.block((0,x,low) if end else (x,0,low),
                               (thick,1,a-low) if end else (1,thick,a-low),BRICK,.03)
                low = b
        self.part("Арки и карнизы")
        self.facade("east" if end else "south",f["size"],marks,depth=thick)
        self.part("Обратная сторона")
        for mark in marks:
            if getattr(mark,"name","")=="RoundArch":
                fields = dict(mark.fields, x=[span-x for x in mark.fields["x"]])
                self.facade("west" if end else "north",f["size"],
                            [mark._replace(fields=fields)],depth=thick)

    def truss(self, size):
        w,d,h = size
        def top(y):
            return (h-4)*(.2+.8*4*y*(d-y)/d**2)
        self.block((0,0,0),(w,d,3),IRON)
        self.rod([(w/2,y,top(y)) for y in range(0,d+1,2)],2,IRON)
        for i,y in enumerate(range(0,d,13)):
            p = y if i%2 else y+13
            self.rod([(w/2,y,0),(w/2,y,top(y))],1.1,BAR)
            self.rod([(w/2,2*y+13-p,0),(w/2,p,top(p))],1.1,BAR)

    def canopy(self,f):
        w,d,h = f["size"]
        east = f.get("east")
        u,v = (Y,X) if east else (X,Y)
        span,deep = (d,w) if east else (w,d)
        for i in range(12):
            a,b = i*span/12,(i+1)*span/12
            z,t = (h*.75*sin(j*pi/12)+h*.25 for j in (i,i+1))
            color = ["Рубин","Оранжевый",GOLD,GREEN,"Синяя краска",BAR][i//2] if f.get("rainbow") else GREEN
            self.loft([[u*a+v*k+UP*z,u*b+v*k+UP*t,u*b+v*k+UP*(t-1),u*a+v*k+UP*(z-1)]
                       for k in (0,deep)],color)
        for i in (0,span):
            self.rod([u*i+v*deep*(not east),u*i+v*deep*bool(east)+UP*h*.25],.9,IRON)

    def torn_roof(self, size, holes):
        w,d,h = size
        def point(x,y):
            return V((x,y,h*2*min(y,d-y)/d))
        xs = sorted({0,w,*(x for a,b,c,t in holes for x in (a,a+c))})
        ys = sorted({0,d//2,d,*(y for a,b,c,t in holes for y in (b,b+t))})
        for x,u in zip(xs,xs[1:]):
            for y,v in zip(ys,ys[1:]):
                if any(a<=x<a+c and b<=y<b+t for a,b,c,t in holes):
                    continue
                self.loft([[point(i,j)+UP*z for i,j in ((x,y),(u,y),(u,v),(x,v))]
                           for z in (-1,0)],METAL)
        for x in range(0,w,12):
            self.rod([point(x,y) for y in (0,d/2,d)],.48,SEAM)
        self.rod([point(0,d/2),point(w,d/2)],1.2,SEAM)

    def block_part(self,f):
        size,skin = f["size"],f["skin"]
        w,d,h = size
        kind = getattr(skin,"name",skin)
        if kind=="Picture":
            for j,row in enumerate(reversed(skin.fields["south"])):
                for i,c in enumerate(row):
                    if c!=".":
                        self.block((i,0,j),(1,2,1),"Рубин" if self.key=="cafe" else IRON,.06)
            return
        if kind=="Grille":
            self.block((0,0,h-1),size[:2]+(1,),IRON)
            for i in range(0,max(w,d),skin.fields["step"]):
                self.block((i,0,0) if w>d else (0,i,0),(1,1,h),IRON)
            return
        if kind=="Ivy":
            end = w<d
            n = d if end else w
            for i in range(n//3):
                x = self.rng.uniform(1,n-1)
                length = self.rng.uniform(.35,1)*h
                for z in range(2,int(length),3):
                    p = V((1,x,z) if end else (x,1,z))
                    self.mesh.leaf(p,-UP,Y if end else X,self.rng.uniform(3,6),
                                   self.rng.choice(["Плющ","Мох"]),True)
            return
        color = {"Stones":STONE,"Trim":TRIM,"Brick":BRICK,"Lawn":"Земля","Slabs":STONE}.get(kind)
        if kind=="Plain":
            color = tones.get(skin.args[0],METAL)
            if self.key=="sugar_mill" and skin.args[0]=="t":
                color = IRON
        if color is None:
            raise ValueError(skin)
        self.block((0,0,0),size,color)

    def build(self,node):
        f,k = node.fields,node.name
        self.part(k)
        if k=="Walls":
            self.walls(f)
        elif k=="Block":
            self.block_part(f)
        elif k=="Shaft":
            self.tower(f)
        elif k=="Prism":
            w,d,h = f["size"]
            color = {"Brick":BRICK,"Trim":TRIM,"Stones":STONE}.get(getattr(f["skin"],"name",f["skin"]),DARK)
            if h==1:
                color = "Устье"
            self.octagon(w,f["cut"],0,h,color)
        elif k=="Tent":
            w,h,c = f["side"],f["h"],f["cut"]
            xy = self.octagon(w,c,-1,1,METAL)
            center = V((w/2,w/2,h))
            self.loft([[V((x,y,0))*(1-t)+center*t for x,y in xy] for t in (0,.996)],METAL)
            for a,b in zip(xy,xy[1:]+xy[:1]):
                for j in range(5):
                    p = V((*a,0)).lerp(V((*b,0)),j/5)
                    self.rod([p,center],.82 if j==0 else .38,SEAM)
        elif k=="Roof":
            if getattr(f["skin"],"name","")=="TornMetal":
                self.torn_roof(f["size"],f["skin"].args[0])
                return self.parts
            color = "Шифер" if f["skin"]=="Slate" else RED if self.key=="red_house" else METAL
            self.roof_cover(f["size"],f["shape"],color)
            if getattr(f["skin"],"fields",{}).get("clock"):
                w,d,h = f["size"]
                for y in (-1,d+1):
                    for r,t,mat in [(19,0,TRIM),(16,1,WHITE)]:
                        self.rod([(w/2,y,h*.43),(w/2,y+(-1 if y<0 else 1),h*.43)],r,mat,48)
                    for i in range(12):
                        a = i*tau/12
                        self.rod([(w/2+r*sin(a),y+(-1.8 if y<0 else 1.8),h*.43+r*cos(a))
                                  for r in (12,15)],.66,IRON)
                    for x,z in [(-7,8),(9,4)]:
                        p = V((w/2,y+(-2 if y<0 else 2),h*.43))
                        self.rod([p,p+V((x,0,z))],.95,IRON)
        elif k=="Mansard":
            w,d,h = f["size"]
            a = d//6
            profile = [(0,0),(d,0),(d-a,h*.6),(d/2,h),(a,h*.6)]
            self.loft([[V((x,y,z)) for y,z in profile] for x in (0,w)],METAL)
            for x in range(0,w+1,14):
                self.rod([(x,y,z) for y,z in [(0,0),(a,h*.6),(d/2,h),(d-a,h*.6),(d,0)]],.6,SEAM)
            for y in (d//5,d*4//5-18):
                self.facade("east",f["size"],[self.mark("Casement",[y+9],12,(18,24))])
            letters = [[17,18,20,24,20,18,17],[14,17,17,31,17,17,17],
                       [4,14,21,21,14,4,4],[31,16,16,30,16,16,31]]
            for i,letter in enumerate(letters):
                for j,row in enumerate(reversed(letter)):
                    for k in range(5):
                        if row & (1<<(4-k)):
                            self.block((w,d//2-23+i*12+k*2,17+j*2),(1.2,2,2),"Рубин",.06)
            for x in (w//5,w*3//5):
                self.block((x,3,7),(22,33,19),STONE)
                self.block((x-1,2,26),(24,35,2),WHITE)
                self.facade("south",f["size"],[self.mark("Casement",[x+11],9,(16,15))],Y*3)
        elif k=="Canopy":
            self.canopy(f)
        elif k=="BridgeSpan":
            self.bridge(f)
        elif k=="Ruin":
            self.ruin(f)
        elif k=="Truss":
            self.truss(f["size"])
        elif k=="Merlons":
            for x in range(0,f["size"][0]-3,10):
                self.block((x,0,0),(5,6,7),BRICK)
        elif k=="Smokestack":
            a,b = f["sides"]
            h = f["h"]
            self.drum(a/2,a/2,[(0,a/2),(h,b/2)],BRICK,48)
            for z,r,t in [(0,a/2+3,10),(h-16,b/2+2,3),(h,b/2+3,6)]:
                self.drum(a/2,a/2,[(z,r),(z+t,r)],TRIM,48)
            self.drum(a/2,a/2,[(h+6,b/2-2),(h+7,b/2-2)],IRON,48)
        else:
            return super().build(node)
        return self.parts
