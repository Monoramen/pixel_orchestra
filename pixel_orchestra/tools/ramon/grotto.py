"""Каменные лестницы, грот и вода. Все позиции в локальных точках RON."""
from math import cos, sin, radians, pi, tau, sqrt, ceil
from mathutils import Vector as V

from park import Model, X, Y, UP

STONE = "Камень"
CAP = "Известняк"
ROCK = "Бут"
WATER = "Вода"


class Mason(Model):
    def stone(self):
        return self.rng.choice([STONE, STONE, "Песчаник", "Плита"])

    def block(self, at, size, mat, bevel=.24):
        self.box(V(at)+V(size)*.5,size,mat,bevel)

    def slabs(self, at, size, step=(12,10)):
        x,y,z = at
        w,d,h = size
        for i in range(0,w,step[0]):
            for j in range(0,round(d),step[1]):
                a,b = min(w-i,step[0]),min(d-j,step[1])
                self.block((x+i+.09,y+j+.09,z),(a-.18,b-.18,h),self.stone(),.22)

    def post(self, at, side, fields):
        x,y,z = at
        h = fields["h"]
        self.block(at,(side,side,h),STONE,.48)
        cap,out = fields["cap"],fields["cap_out"]
        self.block((x-out,y-out,z+h),(side+2*out,side+2*out,cap),CAP,.42)
        r = side/2-fields["ball_inset"]
        self.ball((x+side/2,y+side/2,z+h+cap+r-.4),r,CAP)

    def balusters(self, at, length, direction):
        for i in range(4,length,8):
            p = V(at)+direction*i
            prof = [(0,2.3),(1,2),(3,1.15),(5,1.45),(6,2.08),(8,2.12),
                    (9,1.7),(11,1.13),(12,1.27),(13,2),(14,2.23)]
            self.drum(p.x,p.y,[(p.z+z,r) for z,r in prof],CAP,12)

    def wall(self, at, size):
        x,y,z = at
        w,d,h = size
        self.block(at,(w,d,h),ROCK)
        # На северном фасаде три ниши. Лицевой слой оставляет проёмы открытыми.
        arches = [(w/2-55,11,28),(w/2,24,39),(w/2+55,11,28)]
        def inside(u,v):
            return any(abs(u-c)<r and v<spring+sqrt(max(0,r*r-(u-c)**2))
                       for c,r,spring in arches)
        self.block((x,y+d,z),(w,.35,h),ROCK)
        for c,r,spring in arches:
            self.block((x+c-r,y+d+.35,34),(2*r,.45,spring),"Тень")
            for j in range(12):
                a,b = j*pi/12,(j+1)*pi/12
                points = [(x+c,34+spring),(x+c+r*cos(a),34+spring+r*sin(a)),
                          (x+c+r*cos(b),34+spring+r*sin(b))]
                self.loft([[V((u,t,v)) for u,v in points] for t in (y+d+.4,y+d+.8)],"Тень")
        for row in range(ceil(h/4)):
            u = 0
            while u<w:
                width = min(w-u,self.rng.uniform(5,11))
                height = min(4,h-4*row)
                if not any(inside(u+t*width,4*row+height/2+z-34) for t in (0,.5,1)):
                    self.block((x+u+.1,y+d, z+row*4+.1),(width-.2,self.rng.uniform(2,3),height-.2),
                               self.stone(),.59)
                u += width
        for c,r,spring in arches:
            for sign in (-1,1):
                for j in range(0,spring,5):
                    self.block((x+c+sign*(r+2)-2,y+d+2,34+j),(4,3,min(5,spring-j)-.15),CAP,.4)
            for j in range(15):
                pts = [(x+c+rr*cos(a),34+spring+rr*sin(a)) for a,rr in
                       [(j*pi/15,r),((j+1)*pi/15,r),((j+1)*pi/15,r+4),(j*pi/15,r+4)]]
                self.loft([[V((u,t,v)) for u,v in pts] for t in (y+d+1,y+d+5)],CAP)
            self.block((x+c-2,y+d+1,34+spring+r-1),(4,5,6),CAP)

    def arc(self,f):
        x,y,z = f["at"]
        r0,r1 = f["radii"]
        start,end = map(radians,f["turn"])
        low,high = f["up"]
        depth = f["deep"]
        steps = f.get("steps")
        lawn = f["skin"]=="Lawn"
        rail = f["skin"]=="Wild" or r1-r0<=8
        count = steps or ceil((end-start)*r1/(2 if lawn else 9))
        def vertex(a,r,h):
            return V((x+r*cos(a),y+r*sin(a),z+h))
        for i in range(count):
            a,b = [start+(end-start)*t/count for t in (i,i+1)]
            h1,h2 = [low+(high-low)*t/count for t in (i,i+1)]
            if steps:
                h1 = h2 = round(max(h1,h2))
            n = 1 if rail else ceil((r1-r0)/(2 if lawn else 12))
            for j in range(n):
                p,q = [r0+(r1-r0)*t/n for t in (j,j+1)]
                def level(r,h):
                    return h+(f.get("inner",h)-h)*(r1-r)/(r1-r0)
                top = [vertex(t,r,level(r,h)) for t,r,h in [(a,p,h1),(a,q,h1),(b,q,h2),(b,p,h2)]]
                if p==0:
                    top.pop()
                bottom = [v-UP*depth for v in top]
                if lawn:
                    if abs(sum(v.x for v in top)/len(top)-154)<18 and 82<sum(v.y for v in top)/len(top)<124:
                        continue
                    self.mesh.face(range(len(self.mesh.vertices),len(self.mesh.vertices)+len(top)),"Газон")
                    self.mesh.vertices.extend(top)
                else:
                    color = ROCK if f["skin"]=="Wild" else CAP if rail else self.stone()
                    self.loft([bottom,top],color)
            if steps:
                angle = b if low>high else a
                self.rod([vertex(angle,r,h1+.1) for r in (r0,r1)],.24,CAP,6)
            if lawn and i%4==0:
                for k in range(7):
                    r = self.rng.uniform(r0+1,r1-1)
                    t = self.rng.uniform(a,b)
                    p = vertex(t,r,level(r,h1+(h2-h1)*(t-a)/(b-a)))
                    if abs(p.x-154)<18 and p.y>81:
                        continue
                    d = V((cos(k*2.4),sin(k*2.4),0))
                    self.mesh.leaf(p,(UP+d*.7).normalized(),d.cross(UP),2,"Трава",True)

    def flight(self,f):
        x,y,z = f["at"]
        w,d,h = f["size"]
        falls = f.get("falls")=="true"
        steps = f.get("steps")
        depth = f["deep"]
        n = steps or ceil(d/10)
        for i in range(n):
            a,b = [d*t/n for t in (i,i+1)]
            u,v = [h*(1-t/n if falls else t/n) for t in (i,i+1)]
            if steps:
                self.slabs((x,y+a,z+max(u,v)-depth),(w,b-a,depth))
                self.rod([(x,y+(b if falls else a),z+max(u,v)),(x+w,y+(b if falls else a),z+max(u,v))],.25,CAP)
            else:
                top = [V((x+t,y+p,z+r)) for t,p,r in [(0,a,u),(w,a,u),(w,b,v),(0,b,v)]]
                self.loft([[v-UP*depth for v in top],top],STONE if f["skin"]=="Stones" else CAP)

    def falls(self,at,size):
        x,y,z = at
        w,d,h = size
        self.block((x,y,z),(w,d,h-1),ROCK)
        self.block((x,y,z+h-1),(w,d,1),WATER)
        for i in range(22):
            u = x+i+.5
            t = y+d
            self.rod([(u,t-2,h),(u,t+.3,h-.3),(u,t+1,h-1.7),(u,t+1.6,h-7.9)],
                     self.rng.uniform(.36,.66),"Пена" if i%4==0 else "Струя",7)
            for j in range(3):
                self.ball((u,t+self.rng.uniform(1,3),h-8+self.rng.uniform(0,1)),.48,"Пена")

    def build(self,node):
        f = node.fields
        at = f["at"]
        size = f.get("size")
        skin = f.get("skin")
        self.part(node.name)
        if node.name=="Arc":
            self.arc(f)
        elif node.name=="Flight":
            self.flight(f)
        elif node.name=="Post":
            self.post(at,f["side"],f["post"].fields)
        elif node.name=="Drum":
            x,y,z = at
            w,d,h = size
            if skin=="Water":
                self.drum(x+w/2,y+d/2,[(z,w/2),(z+h,w/2)],WATER,48)
                for r in (4,8,11):
                    self.rod([V((x+w/2+r*cos(i*tau/48),y+d/2+r*sin(i*tau/48),z+h+.08))
                              for i in range(49)],.12,"Пена",5)
            else:
                self.drum(x+w/2,y+d/2,[(z,w/2-1),(z+2,w/2),(z+h,w/2)],CAP,48)
        elif skin=="Balusters":
            self.balusters(V(at)+Y*2.5,size[0],X)
        elif skin=="Falls":
            self.falls(at,size)
        elif skin=="Wild" and size[0]==308:
            self.wall(at,size)
        elif getattr(skin,"name",None)=="Slabs":
            if size==(72,18,10):
                self.slabs((at[0],at[1],at[2]+.12),size,skin.fields["step"])
            else:
                if size==(308,24,1):
                    at = (at[0],at[1],at[2]-.17)
                self.slabs(at,size,skin.fields["step"])
        elif skin in ("Stones","Trim","Wild"):
            self.block(at,size,{"Stones":STONE,"Trim":CAP,"Wild":ROCK}[skin])
        else:
            raise ValueError(node)
        return self.mesh

    def terrace(self):
        self.part("Верхняя терраса")
        self.slabs((-18,860,-2),(378,156,2),(24,12))
        self.part("Спуск")
        for i in range(8):
            self.slabs((-18,1016+i*8,-4-(i+1)*2.25),(308,8,4),(24,8))
        self.part("Балюстрады")
        for x,y,z,length,way in [(-12,904,0,112,Y),(354,860,0,156,Y),(290,1010,0,70,X),
                                  (-12,1080,-18,110,Y),(284,1080,-18,110,Y)]:
            p = V((x,y,z))
            for h,thick in [(0,4),(18,3)]:
                self.box(p+way*(length/2)+UP*(h+thick/2),(length,6,thick),CAP,.25,
                         (way,UP.cross(way),UP))
            self.balusters(p+UP*4,length,way)
            for t in (0,length):
                self.post(p+way*t-V((5,5,0)),10,{"h":20,"cap":3,"cap_out":1,"ball_inset":1})
        return self.parts
