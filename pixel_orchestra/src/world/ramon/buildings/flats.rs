//! Дома в несколько этажей по правилам: размер и этажи даёт карта, а окна, подъезды и балконы
//! раскладываются по стенам сами. Корпуса буквы «Г» стоят вплотную, поэтому стена идёт по
//! самому краю основания, а балконы и карниз выступают за него.

use bevy::math::{IVec2, IVec3};

use super::{
    format::Flats,
    parts::{self, Cover, at, facade},
};
use crate::world::{
    iso::{Face, HIPPED, Model},
    noise::hash,
    ramon::facade::Facade,
};

/// Стена под первым этажом: цоколь.
const BASE: i32 = 10;
/// Подоконник выше пола.
const SILL: i32 = 11;
/// Мест для окон на один подъезд: посередине дверь, по бокам от неё балконы.
const ENTRANCE: i32 = 5;
/// Дверь подъезда и козырёк над ней.
const DOOR: IVec2 = IVec2::new(20, 36);
const PORCH: IVec3 = IVec3::new(34, 11, 3);
/// Балкон: длина, вынос и высота ограждения.
const BALCONY: IVec3 = IVec3::new(32, 8, 13);
/// Бортик вокруг плоской крыши.
const RIM: i32 = 5;

/// Что стоит на одном месте стены.
#[derive(Clone, Copy, PartialEq)]
enum Bay {
    Windows,
    Balconies,
    Entrance,
}

impl Flats {
    pub(super) fn model(&self, size: IVec2, floors: i32, is_pitched: bool) -> Model {
        let mut model = Model::default();
        let high = BASE + self.floor * floors + 4;
        let is_wide = size.x > size.y;
        let south = self.wall(size.x, high, floors, is_wide);
        let east = self.wall(size.y, high, floors, !is_wide);
        model.walls(IVec3::ZERO, size.extend(high), south, east);
        for (width, is_east) in [(size.x, false), (size.y, true)] {
            self.stick_out(&mut model, size, width, is_east, floors);
        }
        let edge = self.edge.0;
        let cornice = (size + 4).extend(4);
        let skin = move |face: Face, _| match face {
            Face::East => crate::world::iso::shaded(edge),
            _ => edge,
        };
        model.block(at(-2, -2, high), cornice, skin);
        let top = high + cornice.z;
        if is_pitched && self.rise > 0 {
            let roof = (size + 10).extend((size.min_element() * self.rise / 100).clamp(12, 52));
            model.roof(at(-5, -5, top), roof, HIPPED, move |face, dot| {
                parts::roofing(Cover::Metal, roof.z, face, dot)
            });
            if size.min_element() > 70 {
                let place = at(size.x / 3, size.y / 2 + 4, top + roof.z / 2);
                model.chimney(place, roof.z / 2 + 16);
            }
            return model;
        }
        model.block(at(0, 0, top), size.extend(1), |_, dot| parts::deck(dot));
        for (place, side) in [
            (at(-2, -2, top), at(size.x + 4, 4, RIM)),
            (at(-2, size.y - 2, top), at(size.x + 4, 4, RIM)),
            (at(-2, 2, top), at(4, size.y - 4, RIM)),
            (at(size.x - 2, 2, top), at(4, size.y - 4, RIM)),
        ] {
            model.block(place, side, skin);
        }
        // Вентиляция вдоль середины крыши.
        let long = size.max_element();
        for index in 0..long / 150 {
            let along = 75 + index * 150 - 9;
            let across = size.min_element() / 2 - 6;
            let (place, box_size) = match is_wide {
                true => (at(along, across, top), at(20, 12, 15)),
                false => (at(across, along, top), at(12, 20, 15)),
            };
            model.block(place, box_size, |face, dot| match face {
                Face::Top => '~',
                _ if dot.z > 11 => 'q',
                Face::South => 'i',
                _ => 'x',
            });
        }
        model
    }

    /// Места на стене: середина каждого и что там. Подъезды — только на длинной стороне.
    fn bays(&self, width: i32, has_doors: bool) -> Vec<(i32, Bay)> {
        let count = match width / self.bay {
            0 if width >= self.window.0 + 10 => 1,
            count => count,
        };
        let middle = |index: i32| width * (2 * index + 1) / (2 * count);
        // Без балконов это не жильё: дверь одна.
        let doors = match self.balcony.is_some() {
            true => (count / ENTRANCE).max(1),
            false => 1,
        };
        let door_at = |index: i32| count * (2 * index + 1) / (2 * doors);
        let is_door = |bay: i32| has_doors && (0..doors).any(|index| door_at(index) == bay);
        let bay = |index: i32| match index {
            _ if is_door(index) => Bay::Entrance,
            _ if self.balcony.is_some() && (is_door(index - 1) || is_door(index + 1)) => {
                Bay::Balconies
            }
            _ => Bay::Windows,
        };
        (0..count)
            .map(|index| (middle(index), bay(index)))
            .collect()
    }

    fn wall(&self, width: i32, high: i32, floors: i32, has_doors: bool) -> Facade {
        let mut wall = facade(width, high, &[]);
        if let Some(color) = self.wall {
            wall.rect(0, 0, width, high, color.0);
        }
        wall.rect(0, 0, width, BASE - 2, self.plinth.0);
        wall.rect(0, BASE - 2, width, 2, self.edge.0);
        let bays = self.bays(width, has_doors);
        for floor in 1..floors {
            let y = BASE + self.floor * floor;
            match self.seam {
                Some(seam) => wall.rect(0, y, width, 1, seam.0),
                None => wall.rect(0, y - 1, width, 3, self.edge.0),
            }
        }
        if let Some(seam) = self.seam {
            for pair in bays.windows(2) {
                let middle = i32::midpoint(pair[0].0, pair[1].0);
                wall.rect(middle, BASE, 1, high - BASE, seam.0);
            }
        }
        let (w, h) = self.window;
        for (index, (x, bay)) in bays.iter().enumerate() {
            for floor in 0..floors {
                let y = BASE + self.floor * floor;
                let is_lit =
                    hash(0, 170 + floor as u32, IVec2::new(index as i32, width)).is_multiple_of(5);
                match bay {
                    Bay::Entrance if floor == 0 => wall.panel_door(*x, 6, DOOR.x, DOOR.y),
                    // Окна лестницы — между этажами.
                    Bay::Entrance if self.balcony.is_some() => {
                        window(&mut wall, *x, y - 2, (16, 18), false);
                    }
                    Bay::Balconies if floor > 0 => {
                        window(&mut wall, *x, y + 3, (26, h + SILL - 4), is_lit);
                    }
                    _ if self.has_windows_to_floor && floor == 0 => {
                        window(
                            &mut wall,
                            *x,
                            y + 2,
                            (self.bay - 8, h + SILL - 2),
                            index % 3 == 1,
                        );
                    }
                    _ => window(&mut wall, *x, y + SILL, (w, h), is_lit),
                }
            }
        }
        wall
    }

    /// Балконы, козырьки и ступени: всё, что выступает из стены.
    fn stick_out(&self, model: &mut Model, size: IVec2, width: i32, is_east: bool, floors: i32) {
        let mut put = |middle: i32, z: i32, part: IVec3, tones: [char; 3]| {
            let (place, part) = match is_east {
                true => (
                    at(size.x, middle - part.x / 2, z),
                    part.with_x(part.y).with_y(part.x),
                ),
                false => (at(middle - part.x / 2, -part.y, z), part),
            };
            model.block(place, part, move |face, dot| match face {
                Face::Top => tones[0],
                // Светлые перила поверх ограждения.
                _ if part.z > 6 && dot.z >= part.z - 2 => tones[0],
                Face::South => tones[1],
                _ => tones[2],
            });
        };
        let has_doors = is_east == (size.x <= size.y);
        for (x, bay) in self.bays(width, has_doors) {
            match (bay, self.balcony) {
                (Bay::Entrance, _) => {
                    put(x, 0, PORCH.with_z(5), ['a', 'i', 'x']);
                    put(x, BASE + DOOR.y, PORCH, ['~', '!', '@']);
                }
                (Bay::Balconies, Some((light, _))) => {
                    let side = crate::world::iso::shaded(light.0);
                    for floor in 1..floors {
                        let z = BASE + self.floor * floor;
                        put(x, z, BALCONY, [light.0, self.balcony_front(floor, x), side]);
                    }
                }
                _ => {}
            }
        }
    }

    /// Ограждения соседних балконов немного разные: каждый обшивал свой.
    fn balcony_front(&self, floor: i32, x: i32) -> char {
        let Some((light, other)) = self.balcony else {
            return self.edge.0;
        };
        match hash(0, 180, IVec2::new(x, floor)) % 3 {
            0 => other.0,
            _ => light.0,
        }
    }
}

/// Окно в белой раме. В некоторых уже горит свет.
fn window(wall: &mut Facade, x: i32, y: i32, (w, h): (i32, i32), is_lit: bool) {
    wall.casement(x, y, w, h);
    if is_lit {
        let left = x - w / 2 + 2;
        for (from, color) in [(2, 'Э'), (h / 3, 'λ')] {
            for dx in 0..w - 4 {
                for dy in from..h - 2 {
                    if wall.at(left + dx, y + dy) != 'w' {
                        wall.dot(left + dx, y + dy, color);
                    }
                }
            }
        }
    }
}
