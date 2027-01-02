"""Ограды усадьбы: кованые панели, столбы, стена и балюстрада. Единица — точка плана.

Кованый узор описан один раз, линиями на плоскости: по ним строится и объём, и рисунок для RON.
"""
from math import acos, cos, sin, sqrt, pi, tau

from mathutils import Vector as V, noise

from park import Model, IRON, EDGE, GLASS

BRICK, DARK, STONE, SLAB, ROOF = "Кирпич", "Обожжённый кирпич", "Камень", "Бурая плита", "Железо крыши"
PALE = "Выцветший кирпич"
GREENS = ["Лист • тень", "Лист", "Лист • свет", "Лист • блик"]
IVY = ["Плющ • тень", "Плющ", "Плющ • свет"]


def spiral(x, z, r, start, turns, inner=.3, n=40):
    """Завиток от внешнего конца к середине. `start` и `turns` — в долях круга."""
    out = []
    for i in range(n + 1):
        t = i / n
        a = (start + turns * t) * tau
        k = r * (1 - (1 - inner) * t)
        out.append((x + k * cos(a), z + k * sin(a)))
    return out


def curve(*dots, n=14):
    """Плавная линия через точки."""
    dots = [V(d) for d in dots]
    ends = [2 * dots[0] - dots[1], *dots, 2 * dots[-1] - dots[-2]]
    out = []
    for a, b, c, d in zip(ends, ends[1:], ends[2:], ends[3:]):
        for i in range(n):
            t = i / n
            out.append(tuple(.5 * (2*b + (c-a)*t + (2*a-5*b+4*c-d)*t*t + (3*b-a-3*c+d)*t**3)))
    return out + [tuple(dots[-1])]


def wave(a, ra, b, rb):
    """Лежачая S: завиток `a` закручен сверху, `b` — снизу, между ними плавный спуск."""
    left = spiral(*a, ra, .25, 1.1, .3)[::-1]
    right = spiral(*b, rb, .75, 1.1, .28)
    (x0, z0), (x1, z1) = left[-1], right[0]
    third = (x1 - x0) / 3
    return left[:-1] + curve((x0, z0), (x0+third, z0-.22*(z0-z1)), (x1-third, z1+.22*(z0-z1)), (x1, z1)) + right[1:]


class Panel:
    """Кованая панель шириной `w`: линии `(точки, радиус)` и пики `(x, низ, размер)`."""

    def __init__(self, w):
        self.w, self.lines, self.spears, self.knobs = w, [], [], []

    def line(self, points, r=.55):
        self.lines.append((points, r))

    def pair(self, points, r=.55):
        self.line(points, r)
        self.line([(self.w - x, z) for x, z in points], r)

    def bar(self, x, low, high, r=.5, spear=1.):
        self.line([(x, low), (x, high)], r)
        if spear:
            self.spears.append((x, high, spear))

    def ring(self, x, z, r):
        self.line([(x + r*cos(i*tau/24), z + r*sin(i*tau/24)) for i in range(25)], .5)

    def build(self, model, y=0., x0=0., up=0., side=1):
        """`side` −1 кладёт панель от `x0` влево: ряд идёт от середины пролёта в обе стороны."""
        for points, r in self.lines:
            model.rod([(x0 + side*x, y, up + z) for x, z in points], r)
        for x, z, k in self.spears:
            x, z = side*x, up + z
            # Лист пики: шейка, кольцо, широкие плечи, остриё.
            rings = []
            for rise, wide in [(-1.2, .5), (-.8, 1.1), (-.2, 1.1), (.1, .55), (1.1*k, 1.55*k), (4.1*k, .1)]:
                rings.append([V((x0+x+wide*cos(i*tau/8), y+.6*wide*sin(i*tau/8), z+rise)) for i in range(8)])
            model.loft(rings, EDGE)
        for x, z, r in self.knobs:
            model.ball((x0+side*x, y, up+z), r, EDGE)


def fence_middle():
    """Середина пролёта ограды: сердце из завитков над прогнувшимся поручнем."""
    p = Panel(41)
    c = 20.5
    p.bar(c, 0, 28, .6, 1.25)
    p.line([(0, 2.5), (41, 2.5)])
    # Поручень уходит вниз к середине и держит верхние завитки.
    p.pair(curve((0, 19.5), (7, 19.5), (11, 18.5), (15, 15.5), (c, 13.5)))
    p.pair(curve((c, 15), (c-4, 17.5), (c-8.4, 21)) + spiral(c-5, 22.5, 3.9, .5, -1.02, .26))
    # Внизу волна: большой завиток у стержня, малый у крайнего прута. Средний прут стоит на ней.
    p.pair(wave((c-15.8, 6), 3.1, (c-4.9, 7.2), 4))
    for x, low in ((8.5, 7.5), (.5, 0)):
        p.pair([(x, low), (x, 23)], .5)
        p.spears += [(x, 23, 1.), (41-x, 23, 1.)]
    for x in (4.5, 36.5):
        p.ring(x, 16.5, 2)
    p.knobs.append((c, 13.5, 1.5))
    return p


def fence_tile():
    """Кольца между прутьями и прут с пикой, шаг 8. Считается от середины пролёта к столбу."""
    p = Panel(8)
    p.bar(7.5, 0, 23, .5, 1.)
    p.ring(3.5, 5.5, 2)
    p.ring(3.5, 16.5, 2)
    for z in (2.5, 19.5):
        p.line([(0, z), (8, z)])
    return p


def leaf(h):
    """Створка ворот 28 точек шириной: рама, завитки вверху и внизу, частые прутья."""
    w, c = 28, 14
    p = Panel(w)
    top = h - 8.5
    low, high = 10.5, top - 8.5
    for x in (1, w-1):
        p.line([(x, 0), (x, top + 2)], 1.)
        p.knobs.append((x, top + 3.4, 1.7))
    for z in (.8, low, high, top):
        p.line([(0, z), (w, z)], .75 if z in (.8, top) else .5)
    # Верхние завитки закручены вниз, нижние вверх, у стержня они сходятся.
    for mid, r, turn in (((low+.8)/2, 4.1, -1), ((high+top)/2, 3.6, 1)):
        p.pair(spiral(c-1.6-r, mid, r, 0, 1.25*turn, .28))
    p.line([(c, 0), (c, top)], .55)
    for x in (4.5, 7.5, 10.5):
        p.pair([(x, low), (x, high)], .5)
    for x, up in ((5.5, 2.5), (9.5, 3.5), (c, 5)):
        for x in {x, w-x}:
            p.bar(x, top, top + up, .5, .85)
    return p


def low_middle():
    """Середина низкой оградки: лира из двух завитков над прогнувшейся перекладиной."""
    p = Panel(41)
    c = 20.5
    p.bar(c, 0, 15.5, .55, 1.)
    p.line([(0, 1.5), (41, 1.5)])
    p.pair(curve((0, 12.5), (7, 12.5), (12, 11.5), (16.5, 9), (c, 7.5)))
    p.pair(spiral(c-4.5, 13.2, 3.4, .92, .95, .28))
    p.pair(wave((c-15.8, 4.5), 2.9, (c-4.6, 4.5), 2.9))
    for x, low in ((8.5, 5), (.5, 1.5)):
        p.pair([(x, low), (x, 14)], .5)
        p.spears += [(x, 14, .8), (41-x, 14, .8)]
    return p


def low_tile():
    p = Panel(8)
    p.bar(7.5, 1.5, 14, .5, .8)
    p.ring(3.5, 4.5, 2)
    for z in (1.5, 12.5):
        p.line([(0, z), (8, z)])
    return p


# Профиль столбика балюстрады: высота и радиус, от плинта до капители.
BALUSTER = [(1.5, 2.2), (1.9, 2.2), (2.1, 1.5), (2.6, 1.5), (3.3, 2.4), (4.1, 2.85), (4.9, 2.95), (5.7, 2.7),
            (6.7, 2), (7.7, 1.4), (8.6, 1.2), (8.8, 1.75), (9.2, 1.75), (9.4, 1.4), (9.7, 2.1), (10, 2.1)]


class Fence(Model):
    # Вытянутость шаров вверх. В снимках точка в точку проекция 2:1 их сжимает, в общей сцене нет.
    ROUND = 1.22

    def ball(self, p, r, color=IRON):
        x, y, z = p
        self.drum(x, y, [(z+self.ROUND*r*sin(a), r*cos(a)) for a in [pi*j/20 for j in range(-9, 10)]], color)

    def bricks(self, x0, y0, z0, w, d, h):
        """Кладка вперевязку: каждый кирпич отдельно, чуть неровный, на тёмном растворе."""
        self.box((x0+w/2, y0+d/2, z0+h/2), (w-.5, d-.5, h), "Раствор", 0)
        rows = round(h / 3)
        tall = h / rows
        for row in range(rows):
            z = z0 + tall*(row + .5)
            for south, long, across in ((True, w, y0), (False, d, x0+w)):
                start = -3 * (row % 2)
                while start < long:
                    a, b = max(0, start), min(long, start+6)
                    start += 6
                    if b - a < .8:
                        continue
                    out = self.rng.uniform(-.06, .06)
                    size = (b-a-.4, .7, tall-.45)
                    mid = (a+b)/2
                    if south:
                        self.box((x0+mid, across+.1-out, z), size, self.tone(), .16)
                    else:
                        self.box((across-.1+out, y0+mid, z), size, self.tone(), .16, (V((0,1,0)), V((1,0,0)), V((0,0,1))))

    def tone(self):
        luck = self.rng.random()
        return DARK if luck < .06 else PALE if luck < .24 else BRICK

    def arch(self, c, y, side, h, rise, base):
        """Кирпичный обод: пилястры по углам и стрельчатая арка из клинчатых кирпичей под щипцом."""
        outer, inner = side/2 + 1, side/2 - 1.6
        spring = h - 3
        # Дуги чертят из пяты напротив: центр у внутренней и внешней общий.
        def dot(r, a):
            return V((-inner + (inner + r)*cos(a), 0, spring + (inner + r)*sin(a)))
        def brick(ring):
            for sign in (-1, 1):
                self.loft([[V((c+sign*p.x, yy, p.z)) for p in ring] for yy in (y-1.5, y+.3)], self.tone())
        z = base
        while z < spring - .5:
            top = min(spring, z + 2.9)
            brick([V((inner, 0, z+.2)), V((outer, 0, z+.2)), V((outer, 0, top-.2)), V((inner, 0, top-.2))])
            z = top
        # Угол, на котором дуга доходит до середины, свой у каждого края обода.
        ends = [acos(inner/(inner + r)) for r in (inner, outer)]
        count = 6
        for i in range(count):
            a, b = (i+.06)/count, (i+.94)/count
            brick([dot(inner, ends[0]*a), dot(outer, ends[1]*a), dot(outer, ends[1]*b), dot(inner, ends[0]*b)])

    def pier(self, x, y, side=12, h=46, rise=11, base=9):
        self.part("Кирпич столба")
        self.bricks(x, y, base, side, side, h-base-4)
        c = x + side/2
        self.box((c, y+side/2, h-2), (side+2, side+2, 4), BRICK, .3)
        self.box((c, y+side/2, h-4.6), (side+1, side+1, 1.2), DARK, .2)
        # Щипец и стрельчатая арка: две дуги с радиусом в ширину проёма.
        wide = side/2 + 1
        self.loft([[V((c-wide, yy, h)), V((c+wide, yy, h)), V((c, yy, h+rise))] for yy in (y-.6, y+side+1)], BRICK)
        self.arch(c, y, side, h, rise, base)
        self.part("Камень столба")
        for out, z, high in ((2, 0, base-3), (1, base-3, 3)):
            self.box((c, y+side/2, z+high/2), (side+2*out+1, side+2*out+1, high), STONE, .7)
        self.part("Крыша столба")
        far = side/2 + 2.4
        for sign in (-1, 1):
            a, b = V((c, 0, h+rise+1.4)), V((c+sign*far, 0, h-.6))
            for i in range(3):
                y0, y1 = y-1+i*(side+3)/3, y-1+(i+1)*(side+3)/3
                way = (b-a).normalized()
                normal = V((-way.z, 0, way.x)) * sign
                self.box((a+b)/2 + V((0, (y0+y1)/2, 0)), ((b-a).length, y1-y0-.35, 1.1), ROOF, .2,
                         (way, V((0, 1, 0)), normal))
        self.rod([(c, y-1.6, h+rise+1.6), (c, y+side+2.4, h+rise+1.6)], .8, EDGE)

    def coping(self, x, y, w, d, z, rise, step, color):
        """Двускатные плиты со слезником: каждая лежит чуть по-своему."""
        at = x
        while at < x + w - .5:
            long = min(step, x + w - at)
            j = self.rng.uniform(-.25, .25)
            rings = [[V((s, y+j, z)), V((s, y+d+j, z)), V((s, y+d+j, z+2)), V((s, y+d/2+j, z+2+rise)), V((s, y+j, z+2))]
                     for s in (at+.25, at+long-.25)]
            self.loft(rings, color)
            at += long

    def iron(self):
        """Пролёт кованой ограды от столба до столба."""
        self.pier(0, 0)
        self.pier(72, 0)
        self.part("Стенка")
        self.bricks(12, 3, 0, 60, 6, 8)
        self.part("Плиты")
        self.coping(12, 1.5, 60, 9, 7.6, 1, 12, STONE)
        self.part("Решётка")
        fence_middle().build(self, 6, 21.5, 10)
        for x, side in ((21.5, -1), (62.5, 1)):
            fence_tile().build(self, 6, x, 10, side)

    def wall(self):
        self.pier(0, 0)
        self.pier(84, 0)
        self.part("Цоколь")
        for i in range(5):
            self.box((12+7.2+14.4*i, 6, 3.5), (14, 11, 7), STONE, .6)
        self.part("Кладка")
        self.bricks(12, 2, 7, 72, 8, 24)
        self.part("Поясок")
        for i in range(12):
            self.box((12+3+6*i, 1.6, 30.2), (3.4, 1.4, 2.2), BRICK, .2)
        self.box((48, 6, 32), (72, 10, 1.4), DARK, .2)
        self.part("Плиты")
        self.coping(12, 0, 72, 12, 32.6, 2, 9, SLAB)

    def balustrade(self):
        tall = 1.3
        rail = 4 + 11*tall
        for x in (0, 72):
            self.part("Тумбы")
            c = x + 4.5
            top = rail + 3
            mid, high = (6 + top) / 2, top - 7
            self.box((c, 4.5, 2.4), (11.4, 11.4, 4.8), STONE, .6)
            self.box((c, 4.5, top/2), (9, 9, top), STONE, .3)
            # Рама филёнки на южной и восточной гранях, поле внутри темнее.
            for shift in (-3.2, 3.2):
                self.box((c+shift, -.1, mid), (.7, .8, high), STONE, .2)
                self.box((c+4.6, 4.5+shift, mid), (.8, .7, high), STONE, .2)
            for z in (mid-high/2, mid+high/2):
                self.box((c, -.1, z), (7.1, .8, .7), STONE, .2)
                self.box((c+4.6, 4.5, z), (.8, 7.1, .7), STONE, .2)
            self.box((c, .05, mid), (5.7, .3, high-.8), "Кромка камня", .05)
            self.box((c+4.45, 4.5, mid), (.3, 5.7, high-.8), "Кромка камня", .05)
            self.box((c, 4.5, top+.4), (10, 10, .9), STONE, .3)
            self.box((c, 4.5, top+2), (11.5, 11.5, 2.4), STONE, .5)
            self.drum(c, 4.5, [(top+3, 3), (top+3.7, 3), (top+4, 1.9), (top+4.8, 1.7), (top+5.4, 2.4)], STONE)
            self.ball((c, 4.5, top+8.2), 4, STONE)
        self.part("Поручни")
        for i in range(3):
            self.box((19.5+21*i, 4.5, 2), (20.8, 7, 4), STONE, .4)
            self.box((19.5+21*i, 4.5, rail+1.5), (20.8, 7, 3), STONE, .5)
        self.part("Столбики")
        for i in range(8):
            x = 12.5 + 8*i
            self.drum(x, 4.5, [(4+z*tall, r) for z, r in BALUSTER], STONE)
            for z, high in ((4.9, 1.8), (rail-.7, 1.4)):
                self.box((x, 4.5, z), (5, 5, high), STONE, .25)

    def low(self):
        self.part("Столбики")
        for x in (0, 64):
            self.box((x, 0, .9), (5, 5, 1.8), IRON, .4)
            self.box((x, 0, 2.3), (3.6, 3.6, 1.2), IRON, .3)
            self.box((x, 0, 9), (2.2, 2.2, 14), IRON, .3)
            self.box((x, 0, 15.6), (3.2, 3.2, .9), IRON, .25)
            self.ball((x, 0, 17.5), 1.7, EDGE)
        self.part("Решётка")
        low_middle().build(self, 0, 11.5)
        for x, side in ((11.5, -1), (52.5, 1)):
            low_tile().build(self, 0, x, 0, side)

    def globe(self, side=14, z=40):
        """Матовый плафон на чугунном кронштейне у южной грани."""
        self.part("Кронштейн")
        c = side/2
        turned = Model()
        turned.part("розетка")
        for a, b in ((3.4, .9), (2.4, 1.6)):
            turned.drum(0, 0, [(0, a), (b, a*.92)], IRON)
        self.append(turned.mesh, lambda v: V((c+v.x, -.9-v.z, z+v.y)))
        self.rod([(c, -1, z-2.6), (c, -3, z-4), (c, -4.6, z-4.4), (c, -5.2, z-3.4)], .55, IRON)
        self.ball((c, -5.2, z-4.6), .8, EDGE)
        self.drum(c, -5.2, [(z-3.8, 1.4), (z-3.2, 2.1), (z-2.7, 2)], IRON)
        self.part("Плафон")
        self.ball((c, -5.2, z+.6), 3.9, GLASS)

    def append(self, mesh, place):
        """Переносит готовую сетку в свою, `place` ставит каждую точку на место."""
        start = len(self.mesh.vertices)
        self.mesh.vertices.extend(place(v) for v in mesh.vertices)
        for face, color in zip(mesh.faces, mesh.colors):
            self.mesh.face([start+i for i in face], color)

    def post(self):
        self.pier(0, 0, 14, 56, 12, 10)
        self.globe()

    def gate(self):
        """Ворота парка: два столба с плафонами, створки распахнуты на север."""
        far = 66
        for x in (0, far):
            self.pier(x, 0, 14, 56, 12, 10)
        post = Fence()
        post.globe()
        for name, mesh in post.parts.items():
            self.part(name)
            for x in (0, far):
                self.append(mesh, lambda v, x=x: V((v.x+x, v.y, v.z)))
        self.part("Створки")
        flat = Model()
        flat.part("створка")
        leaf(46).build(flat)
        for x in (14.6, far-.6):
            self.append(flat.mesh, lambda v, x=x: V((x+v.y, 13+v.x, 3+v.z)))
        self.part("Петли")
        for x in (14.2, far-.2):
            for z in (9, 40):
                self.box((x, 13.2, z), (1.8, 3, 1.6), IRON, .25)

    def leaf_on(self, at, normal, down, size, tones, light, pointed=False):
        """Лист на поверхности: смотрит наружу и свисает, `light` от 0 до 1 выбирает тон."""
        rand = self.rng.uniform
        side = normal.cross(down).normalized()
        turn = rand(-.9, .9)
        way = (down*cos(turn) + side*sin(turn) + normal*rand(.02, .16)).normalized()
        across = way.cross(normal).normalized()
        tone = tones[max(0, min(len(tones)-1, int(light*len(tones) + rand(-.45, .45))))]
        self.mesh.leaf(at, way, across, size*rand(.8, 1.2), tone, pointed)

    def hedge(self):
        """Стриженая изгородь: плотная тёмная сердцевина и листья на всех видимых сторонах."""
        w, d, h = 72, 12, 20
        self.part("Сердцевина")
        self.box((w/2, d/2, h/2), (w-1.6, d-1.6, h-1.6), GREENS[0], .8)
        self.part("Листья")
        rand = self.rng.uniform
        up = V((0, 0, 1))
        sides = [(V((0, -1, 0)), 4200, lambda: V((rand(0, w), 0, rand(.4, h)))),
                 (V((1, 0, 0)), 760, lambda: V((w, rand(0, d), rand(.4, h)))),
                 (up, 3200, lambda: V((rand(0, w), rand(0, d), h))),
                 (V((0, 1, 0)), 450, lambda: V((rand(0, w), d, rand(h*.7, h)))),
                 (V((-1, 0, 0)), 140, lambda: V((0, rand(0, d), rand(h*.7, h))))]
        for normal, count, place in sides:
            for _ in range(count):
                p = place()
                # Стрижка неровная: гроздья выступают, между ними тёмные ямки.
                bump = noise.noise(p*.33)
                fine = noise.noise(p*.9 + V((40, 0, 0)))
                p = p + normal*(bump*.6 + fine*.4 + rand(-.3, .3) - .5)
                down = -up if abs(normal.z) < .5 else V((rand(-1, 1), rand(-1, 1), 0)).normalized()
                light = .26 + bump*.5 + fine*.5 + (.3 if normal.z > .5 else p.z/h*.18)
                self.leaf_on(p, normal, down, 1.2, GREENS, light)

    def ivy_wall(self):
        """Стена, по которой поднимается плющ: побеги расходятся от корня и свисают с плиты."""
        self.wall()
        rand = self.rng.uniform
        for index in range(11):
            self.part("Побеги")
            x = 50 + rand(-3, 3)
            lean = (index-5)*.27 + rand(-.08, .08)
            high = 42*(1 - abs(index-5)/8.5) * rand(.7, 1.1)
            path, z = [], 0.
            while z < min(high, 33):
                path.append(V((x + lean*z*.95 + 1.8*sin(z*.24 + index*2), 1.35 if z > 7.3 else .1, z)))
                z += 1.1
            if high > 33:
                # Дотянулся до плиты: перевешивается через неё и ложится сверху.
                last = path[-1].x
                path += [V((last+rand(-.4, .4), y, zz)) for y, zz in
                         ((-.5, 33.2), (-.7, 34.4), (.4, 35.4), (2, 36.2), (3.8, 37))][:int(rand(3, 6))]
            self.rod(path, .22, "Побег", 5)
            self.part("Плющ")
            for i, p in enumerate(path):
                part = i/len(path)
                over = p.y > .2 and p.z > 34.8
                normal = V((0, -.35, 1)).normalized() if over else V((0, -1, 0))
                for _ in range(5 if part < .7 else 3):
                    spread = 2.1*(1-part*.5)
                    q = p + V((rand(-spread, spread), 0, rand(-1, 1) if not over else 0)) + normal*rand(.1, .7)
                    clump = noise.noise(q*.3)
                    self.leaf_on(q, normal, V((0, -.2, -1)).normalized(), 1.9, IVY, .52+clump*.8+(.2 if over else 0), True)
