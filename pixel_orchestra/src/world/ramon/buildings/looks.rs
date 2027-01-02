//! Цвет построек из сцены Blender. Картинка ложится точка в точку на ту, что нарисована
//! по файлу RON: силуэт, глубина, снег и прозрачность остаются от неё.
//!
//! Какая модель сцены к какой постройке относится, сказано в `tools/ramon/buildings.ron`.

use bevy::math::IVec2;

use super::{Building, FILES, Roofing, own_file};
use crate::{
    art::palette,
    world::iso::{Drawn, Model, Up},
};

macro_rules! looks {
    ($($name:literal)*) => {
        &[$(($name, include_bytes!(concat!("../../../../assets/buildings/looks/", $name, ".png")))),*]
    };
}

/// Картинки по именам: их даёт `Building::look`.
const LOOKS: &[(&str, &[u8])] = looks! {
    "arch_leaf" "bench_-22" "bench_22" "bench_back" "bench_back_-22" "bench_back_-34"
    "bench_back_22" "bench_back_40" "bench_back_east" "bench_back_east_-22" "bench_back_east_-5"
    "bench_back_east_22" "bench_back_east_31" "bench_east" "bench_east_-22" "bench_east_-35"
    "bench_east_22" "bin" "cafe_33" "clock_tower" "double_lamp_lit" "education_center"
    "first_school" "fish" "fountain" "gate_arch" "gate_tower" "grotto" "house_1_grey_135x135"
    "house_1_grey_193x270" "house_1_grey_274x135" "house_1_grey_302x421" "house_1_grey_87x78"
    "house_1_red_186x290" "house_1_red_231x392" "house_1_red_244x233" "house_1_red_83x214"
    "house_1_red_98x164" "house_2_grey_195x415" "house_2_grey_258x156" "house_2_red_368x141"
    "house_2_red_374x155" "house_2_red_435x145" "january_13" "long_stair" "lovers_bridge"
    "palace" "red_house_33" "services" "single_lamp_lit" "sugar_mill" "suite" "utility"
    "water_tower" "wing" "workshop"
};

/// В сцене крыши этих построек серые и лиловые, а в игре железо везде одно, синее.
const GREY_ROOFS: [&str; 6] = [
    "cafe",
    "education_center",
    "first_school",
    "house_",
    "january_13",
    "red_house",
];
/// Ниже этого вверх смотрят ступени и цоколь, а не крыша.
const ROOF_FROM: f32 = 30.0;
/// Серые тона и синее железо той же светлоты.
const IRON: [(char, char); 9] = [
    ('#', '^'),
    ('i', '^'),
    ('$', '~'),
    ('m', '~'),
    ('*', '!'),
    ('x', '!'),
    ('+', '@'),
    ('q', '@'),
    ('=', '<'),
];

impl Building {
    /// Имя картинки. У домов с карты она своя на каждый размер, у повёрнутого — на каждый угол.
    fn look(self, size: IVec2, turn: i32) -> String {
        let mut name = FILES[self.file()].0.to_owned();
        if let Self::Service(floors, roofing) = self {
            let roof = match roofing {
                Roofing::Metal => "grey",
                Roofing::RedTiles => "red",
            };
            name += &format!("_{floors}_{roof}_{}x{}", size.x, size.y);
        }
        if self.is_turned() {
            name += "_east";
        }
        if turn != 0 {
            name += &format!("_{turn}");
        }
        name
    }

    fn turned_model(self, size: IVec2, turn: i32, seed: u32) -> Model {
        let model = self.varied(size, seed);
        match turn {
            0 => model,
            turn => model.turned(size.as_vec2() / 2.0, turn),
        }
    }

    /// Постройка, какой её видно в игре: `turn` — поворот вокруг середины в градусах.
    pub fn drawn(self, size: IVec2, turn: i32, seed: u32) -> Drawn {
        self.turned_model(size, turn, seed).draw_deep()
    }

    /// Красит нарисованное в цвета из Blender. Без картинки, или если файл постройки заменил
    /// игрок, всё остаётся как есть.
    pub fn paint(self, size: IVec2, turn: i32, drawn: &mut Drawn) {
        let name = self.look(size, turn);
        let Some((_, bytes)) = LOOKS.iter().find(|(known, _)| *known == name) else {
            return;
        };
        let (id, built_in) = FILES[self.file()];
        if own_file(id).is_some_and(|own| own != built_in) {
            return;
        }
        let look = crate::art::sources::decode(bytes);
        let sheet = &mut drawn.sheet;
        if (look.width, look.height) != (sheet.width, sheet.height) {
            return;
        }
        let is_grey = GREY_ROOFS.iter().any(|start| name.starts_with(start));
        let iron = IRON.map(|(grey, blue)| (palette::rgba(grey), palette::rgba(blue)));
        let dots = sheet.rgba.chunks_exact_mut(4);
        let places = drawn.ups.iter().zip(&drawn.highs);
        for ((dot, painted), (up, high)) in dots.zip(look.rgba.chunks_exact(4)).zip(places) {
            if dot[3] == 0 || painted[3] == 0 {
                continue;
            }
            dot.copy_from_slice(painted);
            if is_grey && *up != Up::No && *high > ROOF_FROM {
                let same = iron
                    .iter()
                    .find(|(grey, _)| grey.is_some_and(|grey| grey == painted));
                if let Some((_, Some(blue))) = same {
                    dot.copy_from_slice(blue);
                }
            }
        }
    }
}

#[cfg(test)]
mod export;
