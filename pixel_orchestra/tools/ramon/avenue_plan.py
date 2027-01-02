"""Покрытие и посадки парка по plan.txt и world/ramon/park.rs."""
from math import cos, sin, tau, hypot
from random import Random
from mathutils import Vector as V

from trees import Mesh, radial, UP

RING = V((119,-1381))
BOUNDS = (-680,-2360,720,-40)


def surfaces(ground):
    # Дорожка и газон разделяют рёбра, в том числе на перекрёстках.
    left,bottom,right,top = BOUNDS
    cells = {}
    for seg in ground.ways:
        _,r,x,y,a,b = seg
        for i in range(int((min(x,a)-r)//64),int((max(x,a)+r)//64)+1):
            for j in range(int((min(y,b)-r)//64),int((max(y,b)+r)//64)+1):
                cells.setdefault((i,j),[]).append(seg)
    def sample(x,y):
        kind = ground.cover(x,y,cells.get((x//64,y//64),()))
        return {"road":"Дорога","path":"Гравий","gravel":"Гравий","brick":"Плита"}.get(kind,"Газон")

    result = {}
    def polygon(points,mat):
        data = result.setdefault(mat,Mesh())
        start = len(data.vertices)
        data.vertices.extend(points)
        data.face(range(start,start+len(points)),mat)

    def triangle(a,b,c):
        points = (a,b,c)
        for mat in dict.fromkeys(p[1] for p in points):
            vertices = []
            for p,q in zip(points,(b,c,a)):
                if p[1]==mat:
                    vertices.append(p[0])
                if (p[1]==mat)!=(q[1]==mat):
                    vertices.append((p[0]+q[0])*.5)
            polygon(vertices,mat)

    step = 4
    def row(y):
        return [(V((x,y,ground.height(x,y)-.12)),sample(x,y)) for x in range(left,right+1,step)]
    last = row(bottom)
    for y in range(bottom+step,top+1,step):
        current = row(y)
        for i in range(1,len(last)):
            a,b,c,d = last[i-1],last[i],current[i],current[i-1]
            if a[1]==b[1]==c[1]==d[1]:
                polygon([p[0] for p in (a,b,c,d)],a[1])
            else:
                # На границе дорожки уточняем сетку до двух точек.
                def midpoint(p,q):
                    v = (p[0]+q[0])*.5
                    return v,sample(v.x,v.y)
                mid = midpoint(a,c)
                rim = [a,midpoint(a,b),b,midpoint(b,c),c,midpoint(c,d),d,midpoint(d,a)]
                for p,q in zip(rim,rim[1:]+rim[:1]):
                    triangle(p,q,mid)
        last = current
    return result


def planting():
    for radius,count,kind in [(20,6,7),(44,14,6),(66,22,7),(88,30,5)]:
        for i in range(count):
            a = i*tau/count
            yield "Круглая клумба",kind,RING+V((cos(a),sin(a)))*radius
    for index,bed in enumerate([(-206,-505),(442,-446)]):
        for i in range(13):
            for j in range(13):
                if i%4==0 or j%4==0:
                    kind = 6 if i%4==j%4==0 else 5
                elif i%4==j%4==2:
                    kind = 7
                else:
                    continue
                p = V(bed)+V(((i-j)*9,(i+j-12)*18*.866))
                yield f"Партер {index+1}",kind,p


def greenery(ground):
    mesh = Mesh()
    rng = Random(42)
    for i in range(4200):
        x,y = rng.uniform(-640,670),rng.uniform(-2280,-70)
        if ground.cover(x,y) in ("road","path","gravel","brick") or hypot(x-119,y+1381)<120:
            continue
        p = V((x,y,ground.height(x,y)-.29))
        for j in range(5):
            d = radial(j*2.4+i)
            mesh.leaf(p,(UP+d*rng.uniform(.25,.84)).normalized(),d.cross(UP),
                      rng.uniform(1.6,4.1),rng.choice(["Зелень 1","Зелень 2","Зелень 3"]),True)
    return mesh
