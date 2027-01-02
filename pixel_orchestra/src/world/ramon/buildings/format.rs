//! Из чего состоит файл постройки в `assets/buildings/`. Описание для людей — `README.md` там же.
//! Место: X на восток вдоль фасада, Y на север от фасада, Z вверх. Всё в точках.

use bevy::math::{IVec2, IVec3, Vec2};
use serde::Deserialize;

use crate::{
    art::palette::{self, TRANSPARENT},
    world::iso,
};

/// Файл целиком.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Structure {
    /// Основание. У того, что тянется по карте, его нет: размер приходит с места.
    #[serde(default)]
    pub size: Option<(i32, i32)>,
    /// Стоит ли постройка фасадом на восток. В файле она всё равно описана фасадом на юг,
    /// `size` тоже. На юг тогда смотрит торец, описанный как восточный.
    /// `Arch` и рисунок `RoundWalls` не поворачиваются.
    #[serde(default)]
    pub faces_east: bool,
    /// Где вход, от западного угла.
    #[serde(default)]
    pub axis: i32,
    /// Какой длины тень лежит на земле.
    #[serde(default)]
    pub shadow: f32,
    /// Где по постройке ходят: лестницы и площадки. Нижние в списке ложатся поверх верхних.
    #[serde(default)]
    pub floor: Vec<Floor>,
    pub body: Body,
}

impl Structure {
    /// Отражение: створки, открытые на север, открываются на юг, а у проёма, который тянется
    /// на север (`is_north`), — на восток вместо запада. Годится для файлов из брусьев и шаров.
    pub fn flipped(mut self, is_north: bool) -> Self {
        let (Some(size), Body::Parts(parts)) = (self.size, &mut self.body) else {
            return self;
        };
        for part in parts {
            let (Part::Block {
                at,
                size: own,
                skin,
            }
            | Part::Ball {
                at,
                size: own,
                skin,
            }) = part
            else {
                continue;
            };
            if is_north {
                at.0.x = size.0 - at.0.x - own.0.x;
            } else {
                at.0.y = size.1 - at.0.y - own.0.y;
            }
            if let Skin::Picture { south, east, .. } = skin {
                let side = if is_north { Some(south) } else { east.as_mut() };
                if let Some(side) = side {
                    side.rows.iter_mut().for_each(|row| row.reverse());
                }
            }
        }
        self
    }
}

/// Кусок пола без ступеней: по нему герой поднимается ровно.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Floor {
    /// Прямоугольник. Северный край выше южного на `up`, у спуска на север `up` меньше нуля.
    Ramp {
        at: Spot,
        size: (i32, i32),
        #[serde(default)]
        up: i32,
    },
    /// Настил, выгнутый с запада на восток: посередине он выше краёв на `up`.
    Bow { at: Spot, size: (i32, i32), up: i32 },
    /// Кусок кольца, поля те же, что у части `Arc`.
    Ring {
        at: Spot,
        radii: (i32, i32),
        turn: (i32, i32),
        up: (i32, i32),
        #[serde(default)]
        inner: Option<i32>,
    },
}

/// Подъём дуги моста над её краями, `part` — от 0 до 1.
pub fn bow(part: f32, up: i32) -> f32 {
    up as f32 * 4.0 * part * (1.0 - part)
}

impl Floor {
    /// Высота над основанием постройки, если место на этом куске.
    fn height(&self, place: Vec2) -> Option<f32> {
        match self {
            Self::Ramp { at, size, up } => {
                let from = place - at.0.truncate().as_vec2();
                let size = IVec2::from(*size).as_vec2();
                let is_here = from.cmpge(Vec2::ZERO).all() && from.cmplt(size).all();
                is_here.then(|| at.0.z as f32 + *up as f32 * from.y / size.y)
            }
            Self::Bow { at, size, up } => {
                let from = place - at.0.truncate().as_vec2();
                let size = IVec2::from(*size).as_vec2();
                let is_here = from.cmpge(Vec2::ZERO).all() && from.cmplt(size).all();
                is_here.then(|| at.0.z as f32 + bow(from.x / size.x, *up))
            }
            Self::Ring {
                at,
                radii: (near, far),
                turn: (start, end),
                up,
                inner,
            } => {
                let out = place - at.0.truncate().as_vec2();
                let across = (out.length() - *near as f32) / (far - near) as f32;
                let angle = out.to_angle().to_degrees() - *start as f32;
                let part = angle.rem_euclid(360.0) / (end - start) as f32;
                if part > 1.0 || !(0.0..1.0).contains(&across) {
                    return None;
                }
                let edge = up.0 as f32 + (up.1 - up.0) as f32 * part;
                let inner = inner.map_or(edge, |inner| inner as f32);
                Some(at.0.z as f32 + inner + (edge - inner) * across)
            }
        }
    }
}

#[derive(Debug, Deserialize)]
pub enum Body {
    /// Постройка одного размера, собранная из частей по порядку.
    Parts(Vec<Part>),
    Row(Row),
    House(House),
    Flats(Flats),
}

/// Место от юго-западного нижнего угла того, внутри чего стоит часть.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(from = "(i32, i32, i32)")]
pub struct Spot(pub IVec3);

impl From<(i32, i32, i32)> for Spot {
    fn from(spot: (i32, i32, i32)) -> Self {
        Self(spot.into())
    }
}

/// Ширина, глубина и высота. Нулевых и отрицательных не бывает.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(try_from = "(i32, i32, i32)")]
pub struct Size(pub IVec3);

impl TryFrom<(i32, i32, i32)> for Size {
    type Error = String;

    fn try_from(size: (i32, i32, i32)) -> Result<Self, String> {
        let size = IVec3::from(size);
        match size.min_element() > 0 {
            true => Ok(Self(size)),
            false => Err(format!("размер {size} должен быть больше нуля")),
        }
    }
}

/// Символ цвета из `art/palette.rs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(try_from = "char")]
pub struct Color(pub char);

impl TryFrom<char> for Color {
    type Error = String;

    fn try_from(symbol: char) -> Result<Self, String> {
        match palette::rgba(symbol) {
            Some(_) => Ok(Self(symbol)),
            None => Err(format!("цвета {symbol:?} нет в палитре")),
        }
    }
}

/// Рисунок символами, верхняя строка — верх. Точка — проём насквозь.
#[derive(Debug, Deserialize)]
#[serde(try_from = "Vec<String>")]
pub struct Drawing {
    rows: Vec<Vec<char>>,
}

impl TryFrom<Vec<String>> for Drawing {
    type Error = String;

    fn try_from(rows: Vec<String>) -> Result<Self, String> {
        let rows: Vec<Vec<char>> = rows.iter().map(|row| row.chars().collect()).collect();
        let width = rows.first().map_or(0, Vec::len);
        if width == 0 || rows.iter().any(|row| row.len() != width) {
            return Err("строки рисунка должны быть одной длины и не пустыми".into());
        }
        for symbol in rows.iter().flatten() {
            Color::try_from(*symbol)?;
        }
        Ok(Self { rows })
    }
}

impl Drawing {
    pub fn width(&self) -> i32 {
        self.rows[0].len() as i32
    }

    pub fn height(&self) -> i32 {
        self.rows.len() as i32
    }

    /// Точка рисунка, `y` отсчитывается снизу. За краем пусто.
    pub fn at(&self, x: i32, y: i32) -> char {
        let row = usize::try_from(self.height() - 1 - y).ok();
        let row = row.and_then(|row| self.rows.get(row));
        let dot = usize::try_from(x).ok().and_then(|x| row?.get(x));
        dot.copied().unwrap_or(TRANSPARENT)
    }
}

/// Часть постройки. То, что стоит в списке ниже, ложится поверх стоящего вровень.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Part {
    /// Одни и те же части на каждом из мест.
    Group {
        at: Vec<Spot>,
        parts: Vec<Part>,
    },
    /// Части, повёрнутые вокруг `at` на угол до 45° против часовой стрелки. Поворачиваются
    /// только брусья, а квадратное и круглое переезжает на новое место.
    Turned {
        at: Spot,
        degrees: i32,
        parts: Vec<Part>,
    },

    // Простые тела.
    Block {
        at: Spot,
        size: Size,
        skin: Skin,
    },
    /// Стоячий цилиндр.
    Drum {
        at: Spot,
        size: Size,
        skin: Skin,
    },
    Ball {
        at: Spot,
        size: Size,
        skin: Skin,
    },
    /// Восьмигранный столб: углы срезаны на `cut`.
    Prism {
        at: Spot,
        size: Size,
        cut: i32,
        skin: Skin,
    },
    /// Восьмискатный железный шатёр над квадратом `side` со срезанными углами.
    Tent {
        at: Spot,
        side: i32,
        cut: i32,
        h: i32,
    },
    Roof {
        at: Spot,
        size: Size,
        shape: RoofShape,
        #[serde(default)]
        skin: Skin,
    },

    // Стены с рисунками. Под рисунком уже лежат кирпич и цоколь в 9 точек.
    Walls {
        at: Spot,
        size: Size,
        #[serde(default)]
        south: Vec<Mark>,
        #[serde(default)]
        east: Vec<Mark>,
    },
    /// Стена без крыши: верх идёт уступами по ломаной `tops` из пар «место вдоль стены, высота».
    /// Проёмы в ней сквозные.
    Ruin {
        at: Spot,
        size: Size,
        tops: Vec<(i32, i32)>,
        #[serde(default)]
        south: Vec<Mark>,
        #[serde(default)]
        east: Vec<Mark>,
    },
    /// Круглая стена. Рисунок шириной `width` обёрнут вокруг неё, `shift` сдвигает его влево.
    RoundWalls {
        at: Spot,
        side: i32,
        h: i32,
        width: i32,
        shift: i32,
        marks: Vec<Mark>,
    },
    /// Восьмигранный ствол: углы срезаны на `cut`, рисунки ложатся на прямые грани.
    /// `front` — рисунок скошенной грани, которая смотрит прямо на зрителя, её ширина `cut * 2`.
    Shaft {
        at: Spot,
        size: Size,
        cut: i32,
        #[serde(default)]
        south: Vec<Mark>,
        #[serde(default)]
        east: Vec<Mark>,
        #[serde(default)]
        front: Vec<Mark>,
    },
    /// Стена со сводом: под ним проходят. `axis` — середина проёма, `half` — половина ширины,
    /// `vault` — высота.
    Arch {
        at: Spot,
        size: Size,
        axis: i32,
        half: i32,
        vault: i32,
    },

    // Готовые детали.
    /// Карниз, кирпичный парапет и зубцы вдоль четырёх сторон.
    Battlement {
        at: Spot,
        size: (i32, i32),
    },
    /// Шестнадцать зубцов по кругу. `at` — середина.
    RoundMerlons {
        at: Spot,
        radius: i32,
    },
    /// Ряд зубцов под каменными шапками вдоль длинной стороны.
    Merlons {
        at: Spot,
        size: (i32, i32),
    },
    /// Железная ферма от южной стены до северной, верхний пояс дугой.
    Truss {
        at: Spot,
        size: Size,
    },
    /// Круглая кирпичная труба, кверху уже: ширина внизу и вверху.
    Smokestack {
        at: Spot,
        sides: (i32, i32),
        h: i32,
    },
    /// Пролёт моста с запада на восток: доски, под ними железные арки, по краям перила.
    /// Середина выше краёв на `up`.
    BridgeSpan {
        at: Spot,
        size: (i32, i32),
        up: i32,
    },
    /// Каменное основание восьмигранной башни.
    Foot {
        side: i32,
        cut: i32,
    },
    /// Белый венец восьмигранной башни. `at` — верх её ствола.
    Crown {
        at: Spot,
        side: i32,
        cut: i32,
    },
    /// Железный конус со шпилем высотой `pole`.
    ConeRoof {
        at: Spot,
        side: i32,
        h: i32,
        pole: i32,
    },
    /// Круглая крыша из колец по две точки. `at` — середина основания.
    Dome {
        at: Spot,
        radius: i32,
        rings: i32,
        tones: [Color; 4],
    },
    /// Шпиль с двумя шарами. `at` — остриё крыши.
    Finial {
        at: Spot,
        h: i32,
    },
    /// Труба с белым верхом.
    Chimney {
        at: Spot,
        h: i32,
    },
    /// Водосточная труба.
    Pipe {
        at: Spot,
        h: i32,
    },
    /// Щипец на южной стене и крыша за ним: ширина, длина крыши, высота.
    Gable {
        at: Spot,
        size: Size,
    },
    /// Слуховое окно на южном скате.
    Dormer {
        at: Spot,
        w: i32,
        h: i32,
        frame: Color,
    },
    /// Столб: такой же, как у оград. `side` — его сторона.
    Post {
        at: Spot,
        side: i32,
        post: Post,
    },
    /// Марш, который поднимается на север: ширина, длина и подъём. `at` — угол его основания.
    /// С `falls` он на север спускается.
    /// Со `steps` это ступени, без них — наклонная плита. Ниже `deep` точек под верхом пусто:
    /// там склон.
    Flight {
        at: Spot,
        size: Size,
        #[serde(default)]
        steps: Option<i32>,
        #[serde(default)]
        falls: bool,
        deep: i32,
        /// Ниже этой высоты — уже земля, там тоже пусто.
        #[serde(default)]
        foot: Option<i32>,
        skin: Skin,
    },
    /// Кусок кольца: ровный, наклонный или ступенями. `at` — середина круга.
    Arc {
        at: Spot,
        /// Внутренний и внешний радиусы.
        radii: (i32, i32),
        /// От какого угла до какого, в градусах против часовой стрелки: 0 — восток, 270 — юг.
        turn: (i32, i32),
        /// Высота верха в начале и в конце.
        up: (i32, i32),
        /// Высота у внутреннего края, если он выше внешнего: откос.
        #[serde(default)]
        inner: Option<i32>,
        #[serde(default)]
        steps: Option<i32>,
        deep: i32,
        /// Ниже этой высоты — уже земля, там тоже пусто.
        #[serde(default)]
        foot: Option<i32>,
        skin: Skin,
    },
    /// Выгнутый козырёк над дверью или окном: `size` — ширина вдоль стены, вынос и высота.
    /// `at` — юго-западный нижний угол, `east` — козырёк на восточной стене. `faces_east`
    /// его не поворачивает.
    Canopy {
        at: Spot,
        size: Size,
        #[serde(default)]
        east: bool,
        #[serde(default)]
        rainbow: bool,
        /// Цвета верха, боков и середины спереди. Без них козырёк зелёный.
        #[serde(default)]
        tones: Option<(Color, Color, Color)>,
    },
    /// Мансардная крыша с коньком с запада на восток: снизу крутые скаты, выше пологие.
    /// Восточный щипец обшит и несёт два окна и вывеску «КАФЕ».
    Mansard {
        at: Spot,
        size: Size,
    },
    /// Уличный фонарь без столба. `at` — середина его дна.
    Lantern {
        at: Spot,
        glass: Color,
    },
    /// Круглый куст у стены.
    Bush {
        at: Spot,
        side: i32,
    },
    /// Крона стриженой липы. `at` — середина её низа, размер на экране: ширина и высота.
    LindenCrown {
        at: Spot,
        size: (i32, i32),
    },
    /// Круглая клумба внутри квадрата `side`.
    Flowers {
        at: Spot,
        side: i32,
        colors: Vec<Color>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum RoofShape {
    /// Четыре ската.
    Hipped,
    /// Конёк с юга на север.
    Gabled,
    /// Конёк с запада на восток.
    Ridged,
}

impl RoofShape {
    pub fn sides(self) -> &'static [iso::Side] {
        match self {
            Self::Hipped => iso::HIPPED,
            Self::Gabled => iso::GABLED,
            Self::Ridged => iso::RIDGED,
        }
    }
}

/// Материал простого тела.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Skin {
    /// Горящий плафон, для шара.
    Globe,
    Brick,
    /// Старая кладка ограды: среди обычных кирпичей пережжённые и выцветшие.
    OldBrick,
    /// Зубчатый кирпичный поясок под плитой.
    Teeth,
    /// Камень светлой отделки.
    Trim,
    /// Он же с утопленной филёнкой на каждой стороне.
    Panelled,
    /// Каменные ряды тумбы.
    Stones,
    /// Плиты со швами: шаг вдоль и поперёк, цвета верха, юга и востока.
    Slabs {
        step: (i32, i32),
        colors: (Color, Color, Color),
        seam: Color,
    },
    /// Стена из дикого песчаника.
    Wild,
    /// Грот в стене: свод из дикого камня, темнота и решётка внизу. Вокруг свода пусто.
    Cave,
    /// Точёные каменные столбики, между ними пусто.
    Balusters,
    /// Плющ на стене: плотный снизу, кверху редеет, между листьями видна стена.
    Ivy,
    /// Стриженая зелень. Брус из неё получает неровные края.
    Leaves,
    Lawn,
    Gravel,
    /// Стоячая вода.
    Water,
    /// Вода, которая падает по уступам.
    Falls,
    /// Каменный цоколь ограды вперевязку.
    Rubble,
    /// Плоская железная крыша.
    Deck,
    /// Каменный шар: светлый, к востоку темнее.
    Knob,
    /// По цвету на верх, юг и всё остальное.
    Plain(Color, Color, Color),
    /// Круглая кладка: цвет стенки и цвет верха.
    Masonry(Color, Color),
    /// Кованая решётка: пруты через `step` точек, сквозь неё видно.
    Grille {
        step: i32,
        color: Color,
    },
    /// Рисунок символами. Без `east` восточная грань — затенённая южная.
    Picture {
        south: Drawing,
        #[serde(default)]
        east: Option<Drawing>,
        /// Тонкая ковка: рисуется без тёмного контура.
        #[serde(default)]
        is_fine: bool,
    },
    /// Венец цилиндра: из каждых `step` точек `fill` цвета `color`, остальные — `gap`.
    Rim {
        #[serde(default = "one")]
        step: i32,
        #[serde(default = "one")]
        fill: i32,
        color: Color,
        #[serde(default = "nothing")]
        gap: Color,
    },
    /// Кирпичный венец цилиндра.
    BrickRim,
    /// Железные листы, которые сходятся к середине круга.
    Sheets,
    /// Скаты двух цветов: на юг и запад, на север и восток.
    Slopes(Color, Color),
    /// Железная крыша с фальцами.
    #[default]
    Metal,
    /// Она же с дырами до стропил: место вдоль карниза и вверх, ширина и высота.
    TornMetal(Vec<(i32, i32, i32, i32)>),
    RedTiles,
    /// Старый шифер четырёхскатной крыши: волна, ржавые пятна, светлые рёбра.
    Slate,
    /// Двускатная или вальмовая крыша с волной или фальцами: цвет щипца `gable`.
    /// `tones` — свет, скат и тень. `step` — шаг фальцев, `is_rusty` — ржавые пятна,
    /// `clock` — часы на щипце и белый карниз по его краям.
    Gabled {
        gable: Color,
        tones: (Color, Color, Color),
        step: i32,
        #[serde(default)]
        is_rusty: bool,
        #[serde(default)]
        clock: bool,
    },
    /// Железная крыша и белая кайма на щипце: её ширина, тень под ней, полоса внизу.
    /// `valley` — на сколько точек северный конец
    /// врезан в скат соседнего корпуса той же высоты.
    FringedMetal {
        edge: i32,
        #[serde(default)]
        line: i32,
        #[serde(default)]
        foot: i32,
        #[serde(default)]
        valley: i32,
    },
}

fn one() -> i32 {
    1
}

fn iron() -> Color {
    Color('@')
}

fn nothing() -> Color {
    Color(TRANSPARENT)
}

/// Рисунок на стене. `x` — места, где он повторяется: у окон и дверей это середина,
/// у `Rect` левый край. `y` отсчитывается от земли вверх, `size` — ширина и высота.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Mark {
    /// Убирает цоколь: голый кирпич.
    Bare,
    /// Каменный цоколь такой высоты.
    Plinth(i32),
    /// Каменный поясок на такой высоте.
    Band(i32),
    /// Белый пояс с зубчиками на такой высоте.
    Dentils(i32),
    Rect {
        x: Vec<i32>,
        y: i32,
        size: (i32, i32),
        color: Color,
    },
    /// Окно с белым наличником, `bar` — переплёт.
    Window {
        x: Vec<i32>,
        y: i32,
        size: (i32, i32),
        #[serde(default = "iron")]
        bar: Color,
    },
    /// Белая бровка над окном, `y` — её верх.
    Hood {
        x: Vec<i32>,
        y: i32,
        w: i32,
    },
    /// Окно с наличником под бровкой.
    Hooded {
        x: Vec<i32>,
        y: i32,
        size: (i32, i32),
    },
    /// Окно в деревянной раме.
    Sash {
        x: Vec<i32>,
        y: i32,
        size: (i32, i32),
    },
    /// Окно с полукруглым верхом: наличник и переплёт. Ширина нечётная.
    Arched {
        x: Vec<i32>,
        y: i32,
        size: (i32, i32),
        frame: Color,
        bar: Color,
    },
    /// Проём с полукруглым верхом под каменной дугой, чем он закрыт — `fill`. Ширина нечётная.
    RoundArch {
        x: Vec<i32>,
        y: i32,
        size: (i32, i32),
        fill: Fill,
        /// Дуга кирпичная, белые в ней только замковый камень и подоконник.
        #[serde(default)]
        is_brick: bool,
    },
    /// Круглое окошко радиусом `r` в кирпичном кольце. `y` — его середина.
    Oculus {
        x: Vec<i32>,
        y: i32,
        r: i32,
    },
    /// Узкое окно с острым верхом и белым подоконником, без наличника. Ширина нечётная.
    Pointed {
        x: Vec<i32>,
        y: i32,
        size: (i32, i32),
    },
    /// Облезшая штукатурка поверх кирпича. `share` — какая доля стены под ней, в процентах.
    Plaster {
        share: i32,
        color: Color,
    },
    /// Оконный блок в белой раме, без наличника.
    Casement {
        x: Vec<i32>,
        y: i32,
        size: (i32, i32),
    },
    /// Облупившиеся пятна: на какой доле цвета `from` проступает `color`, в процентах.
    Peel {
        share: i32,
        from: Color,
        color: Color,
    },
    /// Бревенчатый сруб во всю стену.
    Logs,
    /// Торцы брёвен столбиками: левый край каждого.
    LogEnds(Vec<i32>),
    /// Фундамент из дикого камня такой высоты.
    Fieldstone(i32),
    /// Окно в резном деревянном наличнике: `frame` и `edge` — его свет и тень. У `is_shut`
    /// вместо нижних стёкол глухие створки.
    Carved {
        x: Vec<i32>,
        y: i32,
        size: (i32, i32),
        frame: Color,
        edge: Color,
        #[serde(default)]
        is_shut: bool,
    },
    /// Глухая арка на стене: заложена `fill`, вокруг неё обвод `rim`.
    Blind {
        x: Vec<i32>,
        y: i32,
        size: (i32, i32),
        fill: Color,
        rim: Color,
    },
    /// Кирпичные зубчики под карнизом, `y` — их низ.
    Corbels(i32),
    /// Стрельчатое окно под щипцом.
    Lancet {
        x: Vec<i32>,
        y: i32,
        size: (i32, i32),
    },
    /// Узкая бойница.
    Slit {
        x: Vec<i32>,
        y: i32,
        h: i32,
    },
    /// Подвальные окошки в цоколе.
    Cellar(Vec<i32>),
    Door {
        x: i32,
        y: i32,
        size: (i32, i32),
    },
    /// Филёнчатая дверь под белой перемычкой, сверху стекло. Широкая — из двух створок.
    PanelDoor {
        x: i32,
        y: i32,
        size: (i32, i32),
    },
    /// Дощатые ворота на железных петлях под пологой белой перемычкой.
    Gates {
        x: Vec<i32>,
        y: i32,
        size: (i32, i32),
    },
    /// Белые камни вперевязку по углам стены: с западного края, с восточного.
    Quoins(bool, bool),
    /// Парадный вход: `half` — половина ширины.
    GreatDoor {
        x: i32,
        half: i32,
        h: i32,
    },
    /// Часы радиусом `r`.
    Clock {
        x: i32,
        y: i32,
        r: i32,
    },
}

/// Чем закрыт проём.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Fill {
    /// Частая железная решётка и тёмные стёкла.
    Glass,
    /// Заложен новым кирпичом.
    Bricks,
    /// Заложен до половины, выше темно.
    HalfBricks,
    /// Пусто: видно насквозь.
    Empty,
    /// Ничем: от проёма одна дуга на стене.
    Wall,
    /// Неглубокая ниша: тот же кирпич, но темнее.
    Niche,
    /// Дощатая дверь на железных петлях.
    Planks,
}

/// То, что тянется вдоль длинной стороны: ограда, балюстрада. Квадратное место — один столб.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    pub layers: Vec<Layer>,
    /// Расстояние между столбами, примерно.
    pub gap: i32,
    /// Стоят ли столбы и на концах.
    pub has_ends: bool,
    /// У живой изгороди столбов нет.
    #[serde(default)]
    pub post: Option<Post>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Layer {
    /// Сплошная полоса: отступ от обоих краёв, высота над землёй и своя высота.
    Strip {
        inset: i32,
        up: i32,
        h: i32,
        skin: Skin,
    },
    /// Двускатная плита со швами через `step` точек: отступ от обоих краёв, высота над землёй,
    /// высота ребра и ската. Цвета: конёк, свет, тень, ребро, шов.
    Coping {
        inset: i32,
        up: i32,
        h: i32,
        rise: i32,
        step: i32,
        tones: (Color, Color, Color, Color),
        seam: Color,
    },
    /// Плющ на одном куске из `every`: побеги до высоты `h`, самые длинные ложатся на плиту.
    Creeper { h: i32, every: u32 },
    /// Решётка толщиной в точку посередине ряда, рисунок `tile` повторяется вдоль неё.
    /// С узором `middle` рисунок идёт от него в обе стороны зеркально.
    Bars {
        up: i32,
        tile: Drawing,
        /// Сплошные прутья вдоль: на какой высоте и какого цвета.
        #[serde(default)]
        rails: Vec<(i32, Color)>,
        /// На сколько точек от середины столба рисунка нет, только `rails`.
        #[serde(default)]
        clear: Option<i32>,
        /// Узор посередине между столбами. Прутьев на его месте нет.
        #[serde(default)]
        middle: Option<Drawing>,
        /// Темнее ли решётка, повёрнутая на восток.
        #[serde(default)]
        is_shaded: bool,
    },
}

/// Квадратный столб. В ряду его сторона — толщина ряда.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Post {
    /// С белой шапкой и шаром.
    Knobbed {
        h: i32,
        skin: Skin,
        /// Насколько шапка шире столба с каждой стороны и её высота.
        cap_out: i32,
        cap: i32,
        /// Насколько шар уже столба с каждой стороны.
        ball_inset: i32,
        /// Высота основания, которое шире столба на точку.
        #[serde(default)]
        base: Option<i32>,
    },
    /// Тонкий кованый столбик с шариком, `h` — высота до шарика.
    Stake { h: i32 },
    /// Кирпичный под острой железной крышей, со стрельчатой нишей на южной грани.
    Gabled {
        /// Высота кирпича до крыши и самой крыши.
        h: i32,
        rise: i32,
        /// Высота каменного основания.
        base: i32,
        /// Белый плафон на южной грани: высота его низа.
        #[serde(default)]
        globe: Option<i32>,
    },
}

/// Кирпичный дом любого размера. Этажи и крыша приходят с карты, конёк идёт вдоль длинной стороны.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct House {
    /// Насколько стены отступают от края основания: столько же свисает крыша.
    pub inset: i32,
    /// Стена ниже первого этажа и высота этажа.
    pub base: i32,
    pub floor: i32,
    /// Поясок между этажами, от низа верхнего.
    pub band: i32,
    /// Окно: одно на столько точек стены, высота подоконника, размер.
    pub window_every: i32,
    pub window_up: i32,
    pub window: (i32, i32),
    /// Дверь в середине длинной стороны и плита перед ней: длина, вынос, высота.
    pub door_up: i32,
    pub door: (i32, i32),
    pub step: Size,
    pub step_skin: Skin,
    pub cornice: i32,
    /// Высота крыши в процентах от короткой стороны.
    pub rise: i32,
    /// Места труб вдоль конька в процентах и насколько труба выше половины крыши.
    pub chimneys: Vec<i32>,
    pub chimney_up: i32,
    /// На сколько каждый этаж удлиняет тень.
    pub floor_shadow: f32,
}

/// Дом в несколько этажей любого размера. Этажи приходят с карты.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flats {
    /// Штукатурка или плита. Без неё стена кирпичная.
    #[serde(default)]
    pub wall: Option<Color>,
    /// Швы между плитами. Без них между этажами поясок цвета `edge`.
    #[serde(default)]
    pub seam: Option<Color>,
    pub edge: Color,
    pub plinth: Color,
    /// Ограждение балкона: обычное и у тех, кто обшил его сам. Без балконов это не жильё:
    /// дверь одна, а не по подъезду на пять окон.
    #[serde(default)]
    pub balcony: Option<(Color, Color)>,
    pub floor: i32,
    /// Одно окно на столько точек стены и его размер.
    pub bay: i32,
    pub window: (i32, i32),
    /// Высота скатной крыши в процентах от короткой стороны. У буквы «Г» крыша всегда плоская.
    pub rise: i32,
    /// На первом этаже витрины.
    #[serde(default)]
    pub has_windows_to_floor: bool,
}

pub fn parse(text: &str) -> Result<Structure, ron::error::SpannedError> {
    use ron::extensions::Extensions;
    ron::Options::default()
        .with_default_extension(Extensions::IMPLICIT_SOME | Extensions::UNWRAP_VARIANT_NEWTYPES)
        .from_str(text)
}

impl Structure {
    /// Высота пола в точке основания, если по ней ходят. Место уже повёрнуто, как на карте.
    pub fn floor(&self, place: Vec2) -> Option<f32> {
        let place = match self.size() {
            Some(size) if self.faces_east => Vec2::new(place.y, size.x as f32 - place.x),
            _ => place,
        };
        self.floor.iter().rev().find_map(|part| part.height(place))
    }

    pub fn size(&self) -> Option<IVec2> {
        let size = self.size.map(IVec2::from);
        size.map(|size| {
            if self.faces_east {
                IVec2::new(size.y, size.x)
            } else {
                size
            }
        })
    }
}
