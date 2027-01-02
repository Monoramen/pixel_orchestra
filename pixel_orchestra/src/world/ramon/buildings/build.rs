//! Сборка: описание из файла → объёмная модель.

use bevy::math::{IVec2, IVec3, Vec2};

use super::{
    Roofing,
    format::{Body, Color, House, Layer, Mark, Part, Post, Row, Skin, Spot},
    parts::{self, Cover, Turn, at, facade},
};
use crate::{
    art::{grand, palette::TRANSPARENT},
    world::iso::{Face, GABLED, Model, RIDGED, Side, shaded},
};

impl Body {
    /// `size` — основание на карте, этажи и крыша нужны только дому, `seed` — ряду: куски
    /// одной ограды немного разные.
    pub fn model(
        &'static self,
        size: IVec2,
        faces_east: bool,
        floors: i32,
        roofing: Roofing,
        seed: u32,
    ) -> Model {
        match self {
            Self::Parts(parts) if faces_east => {
                let mut model = Model::default();
                // После поворота постройка лежит к западу от своего угла.
                model.join(at(size.x, 0, 0), assembled(parts, Turn::East));
                model
            }
            Self::Parts(parts) => assembled(parts, Turn::South),
            Self::Row(row) => row.model(size, seed),
            Self::House(house) => house.model(size, floors, roofing),
            Self::Flats(flats) => flats.model(size, floors, roofing == Roofing::Metal),
        }
    }
}

impl Body {
    /// Ствол и ветви плодового дерева: они сложены из цилиндров, а крона — из шаров.
    pub fn trunk(&'static self) -> Model {
        let mut model = Model::default();
        if let Self::Parts(parts) = self {
            let wood = parts
                .iter()
                .filter(|part| matches!(part, Part::Drum { .. }));
            wood.for_each(|part| part.build(&mut model, Turn::South));
        }
        model
    }

    /// Та же постройка без цветов или `None`, если их в ней нет.
    pub fn without_flowers(&'static self) -> Option<Model> {
        let Self::Parts(parts) = self else {
            return None;
        };
        let is_flower = |part: &Part| matches!(part, Part::Flowers { .. });
        parts.iter().any(is_flower).then(|| {
            let mut model = Model::default();
            for part in parts.iter().filter(|part| !is_flower(part)) {
                part.build(&mut model, Turn::South);
            }
            model
        })
    }
}

fn assembled(parts: &'static [Part], turn: Turn) -> Model {
    let mut model = Model::default();
    for part in parts {
        part.build(&mut model, turn);
    }
    model
}

fn skinned(skin: &'static Skin, size: IVec3) -> impl Fn(Face, IVec3) -> char + 'static {
    move |face, dot| skin.color(size, face, dot)
}

impl Part {
    fn build(&'static self, model: &mut Model, turn: Turn) {
        let square = |place: &Spot, side: i32| turn.put(place.0, at(side, side, 0)).0;
        match self {
            Self::Group { at, parts } => {
                for place in at {
                    model.join(turn.point(place.0), assembled(parts, turn));
                }
            }
            Self::Turned { at, degrees, parts } => {
                let parts = assembled(parts, turn).turned(Vec2::ZERO, *degrees);
                model.join(turn.point(at.0), parts);
            }
            Self::Block { at, size, skin } => {
                let (place, size) = turn.put(at.0, size.0);
                match (skin, turn) {
                    (Skin::Leaves, _) => model.hedge(place, size),
                    (Skin::Picture { south, east, .. }, Turn::East) => {
                        model.block(place, size, parts::turned_picture(south, east.as_ref()));
                    }
                    _ => model.block(place, size, skinned(skin, size)),
                }
                if skin.is_fine() {
                    model.fine();
                }
            }
            Self::Drum { at, size, skin } => {
                let (place, size) = turn.put(at.0, size.0);
                model.drum(place, size, skinned(skin, size));
            }
            Self::Ball { at, size, skin } => {
                let (place, size) = turn.put(at.0, size.0);
                model.ball(place, size, skinned(skin, size));
            }
            Self::Roof {
                at,
                size,
                shape,
                skin,
            } => {
                let (place, size) = turn.put(at.0, size.0);
                model.roof(place, size, turn.sides(shape.sides()), skinned(skin, size));
            }
            Self::Walls {
                at,
                size,
                south,
                east,
            } => {
                let (place, size) = turn.put(at.0, size.0);
                let (south, east) = turned(turn, south, east);
                let south = facade(size.x, size.z, south);
                model.walls(place, size, south, facade(size.y, size.z, east));
            }
            Self::Ruin {
                at,
                size,
                tops,
                south,
                east,
            } => {
                let (place, size) = turn.put(at.0, size.0);
                let (south, east) = turned(turn, south, east);
                let south = facade(size.x, size.z, south);
                parts::ruin(
                    model,
                    place,
                    size,
                    tops,
                    south,
                    facade(size.y, size.z, east),
                );
            }
            Self::RoundWalls {
                at: place,
                side,
                h,
                width,
                shift,
                marks,
            } => {
                let skin = facade(*width, *h, marks);
                let place = square(place, *side);
                parts::round_walls(model, place, at(*side, *side, *h), skin, *shift);
            }
            Self::Shaft {
                at,
                size,
                cut,
                south,
                east,
                front,
            } => {
                let (place, size) = turn.put(at.0, size.0);
                let (south, east) = turned(turn, south, east);
                let wall = |side: i32, marks| facade(side - 2 * cut, size.z, marks);
                let (south, east) = (wall(size.x, south), wall(size.y, east));
                let front = (!front.is_empty()).then(|| facade(2 * cut, size.z, front));
                parts::shaft(model, place, size, *cut, south, east, front);
            }
            Self::Prism {
                at,
                size,
                cut,
                skin,
            } => {
                let (place, size) = turn.put(at.0, size.0);
                model.octagon(place, size, *cut, skinned(skin, size));
            }
            Self::Tent {
                at: place,
                side,
                cut,
                h,
            } => {
                let size = at(*side, *side, *h);
                model.tent(
                    square(place, *side),
                    size,
                    *cut,
                    skinned(&Skin::Metal, size),
                );
            }
            Self::Arch {
                at,
                size,
                axis,
                half,
                vault,
            } => parts::arch(model, at.0, size.0, *axis, *half, *vault),
            Self::Battlement { at: place, size } => {
                let (place, size) = turn.put(place.0, at(size.0, size.1, 0));
                model.battlement(place, size.x, size.y);
            }
            Self::RoundMerlons { at, radius } => {
                parts::round_merlons(model, turn.point(at.0), *radius);
            }
            Self::Merlons { at: place, size } => {
                let (place, size) = turn.put(place.0, at(size.0, size.1, 0));
                parts::merlons(model, place, size.truncate());
            }
            Self::Truss { at, size } => parts::truss(model, at.0, size.0),
            Self::Smokestack { at, sides, h } => {
                parts::smokestack(model, square(at, sides.0), *sides, *h);
            }
            Self::BridgeSpan { at, size, up } => {
                parts::bridge_span(model, at.0, IVec2::from(*size), *up);
            }
            Self::Foot { side, cut } => {
                let mut foot = Model::default();
                parts::foot(&mut foot, *side, *cut);
                model.join(square(&Spot::default(), *side), foot);
            }
            Self::Crown { at, side, cut } => {
                parts::crown(model, square(at, *side), *side, *cut);
            }
            Self::ConeRoof { at, side, h, pole } => {
                parts::cone_roof(model, square(at, *side), *side, *h, *pole);
            }
            Self::Dome {
                at,
                radius,
                rings,
                tones,
            } => {
                let tones = tones.map(|Color(tone)| tone);
                parts::rings(model, turn.point(at.0), *rings, *radius, tones);
            }
            Self::Finial { at, h } => model.finial(turn.point(at.0), *h),
            Self::Chimney { at, h } => model.chimney(square(at, parts::CHIMNEY), *h),
            Self::Pipe { at, h } => model.pipe(square(at, parts::PIPE), *h),
            Self::Gable { at, size } => {
                model.gable(at.0, size.0.x, size.0.y, size.0.z, turn);
            }
            Self::Dormer { at, w, h, frame } => model.dormer(at.0, *w, *h, frame.0, turn),
            Self::Post { at, side, post } => model.join(square(at, *side), post.model(*side, turn)),
            Self::Flight {
                at,
                size,
                steps,
                falls,
                deep,
                foot,
                skin,
            } => {
                let way = parts::Rise {
                    up: if *falls { (size.0.z, 0) } else { (0, size.0.z) },
                    steps: *steps,
                    deep: *deep,
                    foot: *foot,
                };
                parts::flight(model, at.0, size.0, way, skin, turn);
            }
            Self::Arc {
                at,
                radii,
                turn: angles,
                up,
                inner,
                steps,
                deep,
                foot,
                skin,
            } => {
                let way = parts::Rise {
                    up: *up,
                    steps: *steps,
                    deep: *deep,
                    foot: *foot,
                };
                let start = match turn {
                    Turn::South => angles.0,
                    Turn::East => angles.0 + 90,
                };
                let angles = (start, angles.1 - angles.0);
                parts::arc(model, turn.point(at.0), *radii, angles, way, *inner, skin);
            }
            Self::Canopy {
                at,
                size,
                east,
                rainbow,
                tones,
            } => {
                let tones = tones.map_or(['e', 'n', 'K'], |(top, side, front)| {
                    [top.0, side.0, front.0]
                });
                parts::canopy(model, at.0, size.0, *east, *rainbow, tones);
            }
            Self::Mansard { at, size } => parts::mansard(model, at.0, size.0),
            Self::Lantern { at, glass } => model.lantern(turn.point(at.0), glass.0),
            Self::Bush { at, side } => model.bush(square(at, *side), *side),
            Self::LindenCrown { at, size } => {
                let rows = grand::clipped_crown(IVec2::from(*size));
                model.picture(turn.point(at.0), rows, 8.0);
            }
            Self::Flowers { at, side, colors } => {
                parts::flowers(model, square(at, *side), *side, colors);
            }
        }
    }
}

/// Рисунки южной и восточной стены, как их видно после поворота.
fn turned(
    turn: Turn,
    south: &'static [Mark],
    east: &'static [Mark],
) -> (&'static [Mark], &'static [Mark]) {
    match turn {
        Turn::South => (south, east),
        Turn::East => (east, south),
    }
}

/// Место вдоль длинной стороны, поперёк и вверх.
fn turn(is_wide: bool, along: i32, across: i32, up: i32) -> IVec3 {
    match is_wide {
        true => at(along, across, up),
        false => at(across, along, up),
    }
}

impl Post {
    fn model(&'static self, side: i32, turn: Turn) -> Model {
        let mut model = Model::default();
        match self {
            Self::Knobbed {
                h,
                skin,
                cap_out: out,
                cap,
                ball_inset: inset,
                base,
            } => {
                let size = at(side, side, *h);
                model.block(IVec3::ZERO, size, skinned(skin, size));
                if let Some(base) = base {
                    let size = at(side + 2, side + 2, *base);
                    model.block(at(-1, -1, 0), size, skinned(skin, size));
                }
                let wide = side + 2 * out;
                model.trim(at(-out, -out, *h), at(wide, wide, *cap));
                // Шар чуть утоплен в шапку.
                let ball = IVec3::splat(side - 2 * inset);
                let place = at(*inset, *inset, h + cap - 1);
                model.ball(place, ball, skinned(&Skin::Knob, ball));
            }
            Self::Stake { h } => {
                const IRON: Skin = Skin::Plain(Color('!'), Color('@'), Color('<'));
                let iron = |face, dot| IRON.color(IVec3::ONE, face, dot);
                model.block(IVec3::ZERO, at(side, side, 2), iron);
                model.block(at(1, 1, 2), at(side - 2, side - 2, *h - 2), iron);
                model.ball(at(1, 1, *h), IVec3::splat(side - 2), iron);
            }
            Self::Gabled {
                h,
                rise,
                base,
                globe,
            } => parts::pier(&mut model, side, *h, *rise, *base, *globe, turn),
        }
        model
    }
}

impl Row {
    fn model(&'static self, size: IVec2, seed: u32) -> Model {
        if let Some(post) = self.post.as_ref().filter(|_| size.x == size.y) {
            return post.model(size.x, Turn::South);
        }
        let mut model = Model::default();
        let is_wide = size.x > size.y;
        let (long, thick) = (size.max_element(), size.min_element());
        let turn = |along, across, up| turn(is_wide, along, across, up);
        let gaps = (long / self.gap).max(1);
        // Начало столба. Без крайних столбов ряд продолжают соседние куски, их столбы стоят
        // на стыках наполовину.
        let start = move |index: i32| match self.has_ends {
            true => (long - thick) * index / gaps,
            false => long * index / gaps - thick / 2,
        };
        for layer in &self.layers {
            match layer {
                Layer::Strip { inset, up, h, skin } => {
                    let size = turn(long, thick - 2 * inset, *h);
                    let place = turn(0, *inset, *up);
                    match skin {
                        Skin::Leaves => model.hedge(place, size),
                        Skin::OldBrick => {
                            // Целое число кирпичей: рисунок у каждого куска начинается со своего места.
                            let shift = turn((seed % 64) as i32 * 8, 0, 0);
                            model.block(place, size, move |face, dot| {
                                skin.color(size, face, dot + shift)
                            });
                        }
                        _ => model.block(place, size, skinned(skin, size)),
                    }
                    if skin.is_fine() {
                        model.fine();
                    }
                }
                Layer::Coping {
                    inset,
                    up,
                    h,
                    rise,
                    step,
                    tones: (Color(ridge), Color(light), Color(dark), Color(edge)),
                    seam: Color(seam),
                } => {
                    let wide = thick - 2 * inset;
                    let is_seam = move |along: i32| along % step == step - 1;
                    let place = turn(0, *inset, *up);
                    model.block(place, turn(long, wide, *h), move |face, dot| {
                        let along = if is_wide { dot.x } else { dot.y };
                        let color = if is_seam(along) { *seam } else { *edge };
                        if face == Face::South {
                            color
                        } else {
                            shaded(color)
                        }
                    });
                    let sides = if is_wide { RIDGED } else { GABLED };
                    let size = turn(long, wide, *rise);
                    model.roof(place + at(0, 0, *h), size, sides, move |face, dot| {
                        let Face::Slope(side, along) = face else {
                            return if face == Face::South {
                                *edge
                            } else {
                                shaded(*edge)
                            };
                        };
                        let across = if is_wide { dot.y } else { dot.x };
                        match side {
                            _ if is_seam(along) => *seam,
                            _ if across == wide / 2 => *ridge,
                            Side::South | Side::West => *light,
                            _ => *dark,
                        }
                    });
                }
                Layer::Creeper { h, every } => {
                    if seed.is_multiple_of(*every) {
                        parts::creeper(&mut model, is_wide, IVec2::new(long, thick), *h, seed);
                    }
                }
                Layer::Bars {
                    up,
                    tile,
                    rails,
                    clear,
                    middle,
                    is_shaded,
                } => {
                    let bars = move |_: Face, dot: IVec3| {
                        let along = if is_wide { dot.x } else { dot.y };
                        let is_free = clear.is_none_or(|clear| {
                            (0..=gaps).all(|index| (along - start(index) - thick / 2).abs() > clear)
                        });
                        let drawn = match middle {
                            None => tile.at(along % tile.width(), dot.z),
                            Some(drawing) => {
                                let from = (0..gaps).map(|index| {
                                    let middle = (start(index) + start(index + 1) + thick) / 2;
                                    along - middle + drawing.width() / 2
                                });
                                // Место от левого края ближайшего узора.
                                let x = from.min_by_key(|x| (x - drawing.width() / 2).abs());
                                let x = x.expect("между столбами есть хотя бы один пролёт");
                                let out = (-1 - x).max(x - drawing.width());
                                match out {
                                    ..0 => drawing.at(x, dot.z),
                                    _ => tile.at(out % tile.width(), dot.z),
                                }
                            }
                        };
                        let dot_color = match drawn {
                            color if is_free && color != TRANSPARENT => color,
                            _ => rails
                                .iter()
                                .find(|(up, _)| *up == dot.z)
                                .map_or(TRANSPARENT, |(_, color)| color.0),
                        };
                        match dot_color {
                            TRANSPARENT => TRANSPARENT,
                            color if *is_shaded && !is_wide => shaded(color),
                            color => color,
                        }
                    };
                    let h = middle.as_ref().map_or(0, |middle| middle.height());
                    let size = turn(long, 1, tile.height().max(h));
                    model.block(turn(0, thick / 2, *up), size, bars);
                    model.fine();
                }
            }
        }
        let posts = if self.has_ends { 0..gaps + 1 } else { 1..gaps };
        for (index, post) in posts.flat_map(|index| Some((index, self.post.as_ref()?))) {
            model.join(turn(start(index), 0, 0), post.model(thick, Turn::South));
        }
        model
    }
}

impl House {
    fn model(&'static self, size: IVec2, floors: i32, roofing: Roofing) -> Model {
        let mut model = Model::default();
        let IVec2 { x: w, y: d } = size - 2 * self.inset;
        let h = self.base + self.floor * floors;
        let is_wide = w > d;
        let wall = |width: i32, has_door: bool| {
            let mut facade = facade(width, h, &[]);
            // Дверь стоит в середине, поэтому мест на этой стене нечётное число.
            let count = (width / self.window_every).max(1) | i32::from(has_door);
            for floor in 0..floors {
                let up = self.window_up + self.floor * floor;
                if floor > 0 {
                    facade.band(up - self.band);
                }
                for index in 0..count {
                    let middle = width * (2 * index + 1) / (2 * count);
                    if has_door && floor == 0 && index == count / 2 {
                        facade.door(middle, self.door_up, self.door.0, self.door.1);
                    } else {
                        facade.window(middle, up, self.window.0, self.window.1, '@');
                    }
                }
            }
            facade
        };
        let corner = at(self.inset, self.inset, 0);
        model.walls(corner, at(w, d, h), wall(w, is_wide), wall(d, !is_wide));
        model.trim(corner + at(-2, -2, h), at(w + 4, d + 4, self.cornice));
        let (long, across) = (size.max_element(), size.min_element());
        let roof = size.extend(across * self.rise / 100);
        let sides = if is_wide { RIDGED } else { GABLED };
        let cover = match roofing {
            Roofing::Metal => Cover::Metal,
            Roofing::RedTiles => Cover::Tiles,
        };
        model.roof(at(0, 0, h + self.cornice), roof, sides, move |face, dot| {
            parts::roofing(cover, roof.z, face, dot)
        });
        for part in &self.chimneys {
            let along = long * part / 100 - 6;
            let up = h + roof.z / 2;
            // На скате, который виден зрителю.
            let place = match is_wide {
                true => at(along, across / 2 + 8, up),
                false => at(across / 2 - 20, along, up),
            };
            model.chimney(place, roof.z / 2 + self.chimney_up);
        }
        let step = self.step.0;
        let (place, step) = match is_wide {
            true => (at(w / 2 - 12, -2, 0), step),
            false => (at(size.x - 5, d / 2 - 12, 0), at(step.y, step.x, step.z)),
        };
        model.block(place, step, skinned(&self.step_skin, step));
        model
    }
}
