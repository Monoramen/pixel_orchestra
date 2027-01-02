"""Детали аллеи, стриженые липы и фонтаны. Единица — точка плана Ramon."""
from math import cos, sin, pi, tau, sqrt
from mathutils import Vector as V

from park import Model, UP, X, Y
from trees import radial


class Avenue(Model):
    def linden(self, doc, seed):
        self.rng.seed(seed)
        foot, trunk, crown = doc["body"].args[0]
        x,y,z = crown.fields["at"]
        w,h = crown.fields["size"]
        self.part("Ствол")
        self.drum(x,y,[(0,foot.fields["size"][0]/2),(2,2.4),(7,2),(24,1.77),
                       (trunk.fields["size"][2],1.95)],"Кора",16)
        self.part("Ветви")
        for i,(a,b) in enumerate([(-17,7),(17,7),(-13,17),(13,18),(-5,22),(6,24),(0,12)]):
            start = V((x,y,z+4))
            end = start+V((a*.7,self.rng.uniform(-7,7),b))
            bend = start.lerp(end,.48)+UP*3
            self.mesh.tube([(start,1.35),(bend,.93),(end,.4)],"Кора",self.rng)
            for j in range(8):
                p = bend.lerp(end,j/8)
                q = p+radial(j*2.4+i)*self.rng.uniform(2,6)+UP*self.rng.uniform(3,8)
                self.mesh.tube([(p,.42),(p.lerp(q,.5)+UP,.22),(q,.08)],"Побеги",self.rng,5)
        self.part("Крона")
        center = V((x,y,z+h*.38))
        radius = w*.31
        self.drum(x,y,[(center.z+sin(a)*h*.345,cos(a)*radius)
                       for a in [pi*i/24 for i in range(-11,12)]],"Зелень 0",32)
        self.part("Листья")
        for i in range(1250):
            t = 2*(i+.5)/1250-1
            d = radial(i*2.4+seed)*sqrt(1-t*t)+UP*t
            p = center+d*(radius+self.rng.uniform(-.4,1.25))
            side = d.orthogonal().normalized()
            way = (d*.67-UP*.6+side*self.rng.uniform(-.78,.78)).normalized()
            color = max(0,min(4,int(2+t*1.7-d.x*.65+self.rng.uniform(-1.1,1.1))))
            self.mesh.leaf(p,way,way.cross(d).normalized(),self.rng.uniform(3.4,5.4),"Зелень "+str(color))

    def hedge(self,w,d,h):
        self.part("Сердцевина")
        self.box((w/2,d/2,h/2),(w-.7,d-.7,h-.7),"Зелень 0",.8)
        self.part("Листья")
        for i in range(round((w*d+2*h*(w+d))*.56)):
            x,y,z = self.rng.uniform(0,w),self.rng.uniform(0,d),self.rng.uniform(.4,h)
            wall = self.rng.random() < 2*h*(w+d)/(w*d+2*h*(w+d))
            if wall:
                if self.rng.random()<w/(w+d):
                    y = self.rng.choice([0,d])
                else:
                    x = self.rng.choice([0,w])
            else:
                z = h
            p = V((x,y,z))+UP*self.rng.uniform(-.65,.55)
            way = radial(i*2.4)
            tone = self.rng.choice([1,2,3,4] if not wall else [0,1,1,2])
            self.mesh.leaf(p,(way-UP*.5).normalized(),way.cross(UP),self.rng.uniform(.9,1.75),"Зелень "+str(tone))

    def segment(self,doc):
        for index,node in enumerate(doc["body"].args[0]):
            if node.name=="Group":
                block = node.fields["parts"][0]
                points = node.fields["at"]
            else:
                block = node
                points = [block.fields["at"]]
            w,d,h = block.fields["size"]
            for j,(x,y,z) in enumerate(points):
                tag = f"body[{index}]"
                if node.name=="Group":
                    tag += f".at[{j}]"
                self.part(tag)
                skin = block.fields["skin"]
                if skin=="Leaves":
                    hedge = Avenue()
                    hedge.rng.seed(self.rng.randrange(100000))
                    hedge.hedge(w,d,h)
                    for name,data in hedge.parts.items():
                        for p in data.vertices:
                            p += V((x,y,z))
                        self.parts[tag+" • "+name] = data
                elif getattr(skin,"name",None)=="Slabs":
                    sx,sy = skin.fields["step"]
                    for u in range(0,w,sx):
                        for v in range(0,d,sy):
                            if sx>sy and (u==0 or u+sx>=w):
                                # Угловые плитки принадлежат продольному бордюру.
                                start,end = max(u,5),min(u+sx,w-5)
                            else:
                                start,end = u,min(u+sx,w)
                            if end<=start:
                                continue
                            self.box((x+(start+end)/2,y+v+sy/2,z+h/2),
                                     (end-start-.16,sy-.16,h),self.rng.choice(["Плита","Плита","Известняк"]),.23)
                else:
                    self.box((x+w/2,y+d/2,z+h/2),(w,d,h),"Гравий" if skin=="Gravel" else "Земля")
                    if skin=="Gravel":
                        self.part("Камешки")
                        for i in range(540):
                            p = V((x+self.rng.uniform(1,w-1),y+self.rng.uniform(1,d-1),z+h))
                            self.box(p,(self.rng.uniform(.3,1.5),self.rng.uniform(.25,.85),.28),
                                     self.rng.choice(["Плита","Гравий","Земля"]),.08)

    def ring(self,center,inner,outer,z,h,mat,n=32):
        x,y = center
        for i in range(n):
            a,b = i*tau/n+.002,(i+1)*tau/n-.002
            self.loft([[V((x+r*cos(t),y+r*sin(t),level)) for t,r in
                        [(a,inner),(a,outer),(b,outer),(b,inner)]] for level in (z,z+h)],mat)

    def basin(self,doc):
        nodes = doc["body"].args[0]
        for i,node in enumerate(nodes[:3]):
            x,y,z = node.fields["at"]
            w,d,h = node.fields["size"]
            center = (x+w/2,y+d/2)
            self.part(f"body[{i}]")
            if i<2:
                r = w/2
                self.ring(center,r-(4 if i==0 else 5),r,z,h,"Плита" if i==0 else "Известняк")
            else:
                water = min(z+h,nodes[1].fields["at"][2]+nodes[1].fields["size"][2]-.3)
                self.drum(*center,[(0,w/2+2.2),(water-.4,w/2+2.2)],"Земля",80)
                self.drum(*center,[(water-.4,w/2+2.2),(water,w/2+2.2)],"Вода",80)
        self.part("Рябь")
        for r in (4,7,11,15):
            self.ring(center,r,r+.22,water+.06,.1,"Блик",44)
        return V((*center,water))

    def fountain(self,doc):
        center = self.basin(doc)
        self.part("Струя")
        self.drum(center.x,center.y,[(center.z,2.3),(center.z+16,1.4),(center.z+23,.68)],"Вода",14)
        for i in range(16):
            d = radial(i*tau/16)
            path = [center+d*(.8+t*9)+UP*(22*(1-t*t)) for t in [j/14 for j in range(15)]]
            self.rod(path,.34,"Блик" if i%3==0 else "Струя",6)
            self.ball(path[-2],.45,"Блик")

    def fish(self,doc):
        center = self.basin(doc)
        nodes = doc["body"].args[0]
        for i,node in enumerate(nodes[3:5],3):
            self.part(f"body[{i}]")
            self.box(V(node.fields["at"])+V(node.fields["size"])*.5,node.fields["size"],
                     "Плита" if i==3 else "Известняк",.44)
        self.part("body[5] • Рыба")
        group = nodes[5].fields
        x0,y0,z0 = group["at"][0]
        half = len(group["at"])/2
        origin = V((x0+half,y0,z0))
        # Продольные сечения от головы до завитка хвоста. Профиль следует
        # рисунку восточной грани, глубина ограничена девятью слоями RON.
        sections = [(6,11,1,2),(8,12,3.1,6),(12,13,4.4,8),(18,14,4.5,9),
                    (24,15,4.3,9.2),(29,18,3.9,8),(31,24,3.2,5.3),
                    (31,30,2.9,4.5),(29,35,2.6,4.3),(25,38,2.2,3.9),
                    (20,37,1.8,3.4),(17,34,1.5,2.5),(18,31,1.2,1.6)]
        rings = []
        for i,(y,z,w,h) in enumerate(sections):
            a,b = sections[max(0,i-1)],sections[min(i+1,len(sections)-1)]
            direction = V((0,b[0]-a[0],b[1]-a[1])).normalized()
            side = direction.cross(X)
            rings.append([origin+V((0,y,z))+X*w*cos(t)+side*h*sin(t)
                          for t in [k*tau/32 for k in range(32)]])
        self.loft(rings,"Плита")
        self.part("Рельеф рыбы")
        for sign in (-1,1):
            eye = origin+V((sign*4.1,14,16))
            self.ball(eye,1.85,"Известняк")
            self.ball(eye+X*sign*1.45,.86,"Земля")
            self.rod([eye+V((0,3,2)),eye+V((0,5,0)),eye+V((0,4,-4))],.68,"Известняк")
            for i in range(3):
                p = eye+V((0,6+i*2,-4))
                self.rod([p,p+V((sign*1.4,2,1)),p+V((sign*.5,4,3))],.45,"Известняк")
            for i in range(4):
                p = origin+V((sign*2.5,17+i*3,7))
                self.rod([p,p+V((sign*1.1,1,-3)),p+V((sign*.9,3,-5))],.79,"Плита")
        self.rod([origin+V((x,y,z)) for x,y,z in [(-3,8,10),(0,5,11),(3,8,10)]],.85,"Известняк")
        self.rod([origin+V((0,y,z)) for y,z in [(25,20),(31,24),(34,31),(33,37),(30,41)]],
                 1.2,"Известняк")
        for i in range(5):
            p = origin+V((0,30+i,34+i*.9))
            self.rod([p,p+V((0,2.3,2)),p+V((0,3.4,4.3))],.82,"Плита")
        self.rod([origin+V((0,y,z)) for y,z in [(25,9),(27,5),(30,2),(31,-.5)]],3.2,"Плита")
        self.drum(origin.x,origin.y+30,[(z0-.25,5.8),(z0+1,5.5),(z0+2,4.1)],"Известняк")
        for side in (-1,1):
            self.rod([origin+V((side*2.4,23,7)),origin+V((side*3.4,24,3)),
                      origin+V((side*3.5,26,.4))],1.3,"Плита")
        self.part("body[6] • Струя")
        x,y,z = nodes[6].fields["at"][0]
        for i in range(5):
            path = [V((x+.5+i*.5,y+8-5*t,z+13*(1-t))) for t in [j/16 for j in range(17)]]
            self.rod(path,.36,"Струя" if i%2 else "Блик",7)
        for i in range(16):
            p = center+radial(i*2.4)*self.rng.uniform(1,4)+UP*self.rng.uniform(0,1)
            self.ball(p,.38,"Блик")
