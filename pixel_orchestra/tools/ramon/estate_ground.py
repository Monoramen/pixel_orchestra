"""Площадка под ансамблем. Сетка рельефа и покрытия из assets/ramon/plan.txt."""
from math import hypot, floor


class Ground:
    def __init__(self,path,bounds=(-740,-90,820,920)):
        left,bottom,right,top = bounds
        self.areas = []
        self.ways = []
        rows = iter(path.read_text(encoding="utf8").splitlines())
        for line in rows:
            row = line.split()
            if not row:
                continue
            if row[0]=="heights":
                self.step = int(row[1])
                self.half = int(row[2])
                self.grid = [list(map(int,next(rows).split())) for _ in range(2*self.half+1)]
                break
            if row[0] not in ("area","way"):
                continue
            kind = row[1]
            if row[0]=="area":
                coords = list(map(int,row[2:]))
                points = list(zip(coords[::2],coords[1::2]))
                self.areas.append((kind,points))
            else:
                r = int(row[2])/2
                coords = list(map(int,row[3:]))
                points = list(zip(coords[::2],coords[1::2]))
                for (x,y),(a,b) in zip(points,points[1:]):
                    if ((a,b)==(x,y) or max(x,a)+r<left or min(x,a)-r>right
                            or max(y,b)+r<bottom or min(y,b)-r>top):
                        continue
                    self.ways.append((kind,r,x,y,a,b))
        self.areas.reverse()

    def height(self,x,y):
        # relief::natural и plan::height, в пределах парадного двора.
        distance = hypot(max(-130-x,x-440,0),max(60-y,y-860,0))
        t = min(1,distance/160)
        if not t:
            return 0
        def weights(v):
            p = v/self.step+self.half
            i = floor(p+.5)
            a = p-i
            return [(i-1,(.5-a)**2/2),(i,.75-a*a),(i+1,(.5+a)**2/2)]
        return t*t*(3-2*t)*sum(self.grid[j][i]*u*v for i,u in weights(x) for j,v in weights(y))

    def cover(self,x,y,ways=None):
        if -18<=x<=360 and 560<=y<=1016:
            return "brick"
        found = None
        for kind,r,a,b,c,d in self.ways if ways is None else ways:
            if x<min(a,c)-r or x>max(a,c)+r or y<min(b,d)-r or y>max(b,d)+r:
                continue
            u,v = c-a,d-b
            t = min(1,max(0,((x-a)*u+(y-b)*v)/(u*u+v*v)))
            if (x-a-t*u)**2+(y-b-t*v)**2<r*r:
                if kind=="road":
                    return kind
                if not found:
                    found = kind
        if found:
            return found
        for kind,points in self.areas:
            inside = False
            a,b = points[-1]
            for c,d in points:
                if (b>y)!=(d>y) and x<(a-c)*(y-d)/(b-d)+c:
                    inside = not inside
                a,b = c,d
            if inside:
                return kind
        return "lawn"

    def mesh(self):
        from trees import Mesh
        data = Mesh()
        step = 4
        xs,ys = range(-680,761,step),range(-40,881,step)
        for j,y in enumerate(ys):
            for i,x in enumerate(xs):
                data.vertices.append((x,y,self.height(x,y)-.18))
                if i and j:
                    k = len(data.vertices)-1
                    data.face([k-len(xs)-1,k-len(xs),k,k-1],self.cover(x-step/2,y-step/2))
        return data
