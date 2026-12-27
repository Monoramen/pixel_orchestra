//! Здания усадьбы и дома у дороги. Каждое описано файлом в `assets/buildings/`: `format` говорит,
//! что в нём бывает, `parts` — как выглядят детали, `build` собирает из них объёмную модель.
//!
//! Файлы вшиты в игру. Чтобы заменить здание, положите свой файл с тем же именем рядом с
//! программой, в `assets/buildings/`.
mod build;
mod format;
mod parts;

use std::sync::LazyLock;

use bevy::{math::IVec2, prelude::*};

use crate::world::iso::Model;
pub(super) use format::Fill;
use format::{Body, Structure};
pub(super) use parts::{fieldstone, shaded_fieldstone};

/// Постройка на карте.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Building {
    Palace,
    ClockTower,
    GateTower,
    /// Свод ворот: под ним проходят.
    GateArch,
    /// Дом с ризалитами.
    Wing,
    /// Свитский корпус.
    Suite,
    /// Мастерские во дворе служб.
    Workshop,
    /// Длинный хозяйственный корпус и его крыло к воротам, вместе — буква «Г».
    Utility,
    Services,
    /// Руины сахарного завода под склоном.
    SugarMill,
    Fountain,
    /// Кованая решётка между кирпичными столбами.
    Fence,
    /// Кирпичный дом служб: сколько этажей и какая крыша. Конёк идёт вдоль длинной стороны.
    Service(i32, Roofing),
    WaterTower,
    /// Каменные перила над обрывом.
    Balustrade,
    /// Парадная лестница к дороге.
    LongStair,
    /// Две лестницы по кругу с нижней террасы, между ними площадка и каскад.
    Grotto,
    /// Чаша с рыбой.
    Fish,
    /// Стена вокруг парка.
    BrickWall,
    /// Открытая створка ворот парка: на какую сторону смотрит её рисунок, юг или восток.
    GateLeaf(Side),
    /// Створка под аркой с часами.
    ArchLeaf,
    /// Столб с плафоном у выхода из парка: на какой стороне плафон.
    GlobePost(Side),
    Hedge,
    /// Мост влюблённых над дорогой.
    LoversBridge,
    DoubleLamp,
    SingleLamp,
    Bench(Side),
    Bin,
    /// Стриженая липа главной аллеи.
    ClippedLinden,
    /// Дом 13 по улице 9 Января, у водонапорной башни.
    January13,
    /// Первая школа: деревянный дом с резными наличниками на Школьной улице.
    FirstSchool,
    /// Кафе «У Графини» у водонапорной башни.
    Cafe,
    /// Дом в красной обшивке рядом с кафе.
    RedHouse,
    /// Образовательный центр на Школьной, 1.
    EducationCenter,
}

/// Сторона плана, к которой постройка стоит лицом.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    South,
    East,
    North,
    West,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Roofing {
    Metal,
    RedTiles,
}

macro_rules! files {
    ($($id:literal)+) => {
        [$(($id, include_str!(concat!("../../../assets/buildings/", $id, ".ron")))),+]
    };
}

/// Имя файла и вшитый текст. Номера отсюда даёт `Building::file`. Аллеи,
/// погашенных фонарей, прямого марша и поворота лестницы на карте нет: чтобы поставить, нужны вариант в `Building` и место.
const FILES: [(&str, &str); 42] = files! {
    "palace" "clock_tower" "gate_tower" "gate_arch" "wing" "fountain"
    "fence" "house" "water_tower" "balustrade" "fish" "suite" "workshop" "utility" "services"
    "brick_wall" "garden_gate" "avenue" "globe_post" "hedge" "double_lamp" "double_lamp_lit"
    "single_lamp" "bench" "bin" "long_stair" "stair" "curve_stair" "grotto"
    "single_lamp_lit" "bench_back" "clipped_linden" "gate_leaf" "arch_leaf"
    "globe_post_back" "sugar_mill" "lovers_bridge" "january_13" "first_school"
    "cafe" "red_house" "education_center"
};

static STRUCTURES: LazyLock<Vec<Structure>> = LazyLock::new(|| {
    let files = FILES.iter();
    files
        .map(|(id, text)| read(id, text, own_file(id).as_deref()))
        .collect()
});

impl Building {
    /// Место в `FILES`.
    fn file(self) -> usize {
        match self {
            Self::Palace => 0,
            Self::ClockTower => 1,
            Self::GateTower => 2,
            Self::GateArch => 3,
            Self::Wing => 4,
            Self::Fountain => 5,
            Self::Fence => 6,
            Self::Service(..) => 7,
            Self::WaterTower => 8,
            Self::Balustrade => 9,
            Self::Fish => 10,
            Self::Suite => 11,
            Self::Workshop => 12,
            Self::Utility => 13,
            Self::Services => 14,
            Self::BrickWall => 15,
            Self::GateLeaf(_) => 32,
            Self::ArchLeaf => 33,
            Self::GlobePost(Side::South | Side::East) => 18,
            Self::GlobePost(Side::North | Side::West) => 34,
            Self::Hedge => 19,
            Self::DoubleLamp => 21,
            Self::Bench(Side::South | Side::East) => 23,
            Self::Bin => 24,
            Self::LongStair => 25,
            Self::Grotto => 28,
            Self::SingleLamp => 29,
            Self::Bench(Side::North | Side::West) => 30,
            Self::ClippedLinden => 31,
            Self::SugarMill => 35,
            Self::LoversBridge => 36,
            Self::January13 => 37,
            Self::FirstSchool => 38,
            Self::Cafe => 39,
            Self::RedHouse => 40,
            Self::EducationCenter => 41,
        }
    }

    fn structure(self) -> &'static Structure {
        &STRUCTURES[self.file()]
    }

    /// Основание постройки, у которой оно всегда одно.
    pub fn size(self) -> IVec2 {
        let size = self.structure().size();
        let size = size.unwrap_or_else(|| panic!("{self:?} бывает разного размера"));
        if self.is_turned() { size.yx() } else { size }
    }

    /// Поставлена ли постройка боком к тому, как описана в файле.
    fn is_turned(self) -> bool {
        matches!(
            self,
            Self::Bench(Side::East | Side::West)
                | Self::GlobePost(Side::East | Side::West)
                | Self::GateLeaf(Side::South | Side::North)
        )
    }

    /// На сколько срезаны углы основания: у восьмигранной башни стороны равны.
    pub fn cut(self) -> f32 {
        match self {
            Self::WaterTower => self.size().x as f32 * (1.0 - std::f32::consts::FRAC_1_SQRT_2),
            _ => 0.0,
        }
    }

    /// Высота пола над основанием: есть у лестниц, по которым ходят.
    pub fn floor(self, place: Vec2) -> Option<f32> {
        self.structure().floor(place)
    }

    /// Где вход, от западного угла.
    pub fn axis(self) -> i32 {
        self.structure().axis
    }

    pub fn model(self, size: IVec2) -> Model {
        let (floors, roofing) = match self {
            Self::Service(floors, roofing) => (floors, roofing),
            _ => (1, Roofing::Metal),
        };
        let structure = self.structure();
        let faces_east = structure.faces_east || self.is_turned();
        structure.body.model(size, faces_east, floors, roofing)
    }

    /// Клумба, какой она стоит без цветов.
    pub fn without_flowers(self) -> Option<Model> {
        self.structure().body.without_flowers()
    }

    /// Светит ли постройка и на какой высоте середина круга света. Она ниже стекла: свет
    /// должен доставать до земли.
    pub fn light(self) -> Option<f32> {
        match self {
            Self::DoubleLamp | Self::SingleLamp => Some(44.0),
            Self::GlobePost(_) => Some(30.0),
            Self::GateArch => Some(60.0),
            _ => None,
        }
    }

    /// Какой длины тень лежит на земле.
    pub fn shadow(self) -> f32 {
        let structure = self.structure();
        match (self, &structure.body) {
            (Self::Service(floors, _), Body::House(house)) => {
                structure.shadow + house.floor_shadow * floors as f32
            }
            _ => structure.shadow,
        }
    }
}

/// Постройка из файла игрока, а если его нет или он не подходит — из вшитого.
fn read(id: &str, built_in: &str, own: Option<&str>) -> Structure {
    let built = format::parse(built_in);
    let built = built.unwrap_or_else(|error| panic!("вшитый {id}.ron испорчен: {error}"));
    // При `cargo run` рядом с программой лежат те же файлы, что и вшиты.
    let Some(own) = own.filter(|own| *own != built_in) else {
        return built;
    };
    match format::parse(own) {
        // Тому, что стоит на карте одним куском, без размера не найти места.
        Ok(own) if own.size.is_some() == built.size.is_some() => {
            info!("Постройка {id} взята из assets/buildings/{id}.ron");
            own
        }
        Ok(_) => {
            warn!("{id}.ron не подходит: `size` есть только в одном из файлов. Беру встроенный");
            built
        }
        Err(error) => {
            warn!("{id}.ron не подходит: {error}. Беру встроенный");
            built
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn own_file(id: &str) -> Option<String> {
    let path = bevy::asset::io::file::FileAssetReader::get_base_path()
        .join(format!("assets/buildings/{id}.ron"));
    std::fs::read_to_string(&path)
        .inspect_err(|error| {
            if error.kind() != std::io::ErrorKind::NotFound {
                warn!("Не удалось прочитать {}: {error}", path.display());
            }
        })
        .ok()
}

#[cfg(target_arch = "wasm32")]
fn own_file(_: &str) -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::hero::HERO_HEIGHT;
    use format::Part;

    #[test]
    fn every_file_in_the_folder_is_built_in_and_reads() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/buildings");
        let mut found: Vec<_> = std::fs::read_dir(folder)
            .unwrap()
            .map(|file| file.unwrap().path())
            .filter(|path| path.extension().is_some_and(|end| end == "ron"))
            .map(|path| path.file_stem().unwrap().to_str().unwrap().to_owned())
            .collect();
        found.sort();
        let mut known = FILES.map(|(id, _)| id);
        known.sort();
        assert_eq!(found, known);
        for (id, text) in FILES {
            if let Err(error) = format::parse(text) {
                panic!("{id}.ron: {error}");
            }
        }
    }

    #[test]
    fn broken_file_of_the_player_leaves_the_built_in_one() {
        let (id, text) = FILES[Building::Fountain.file()];
        let size = |own: &str| read(id, text, Some(own)).size;
        assert_eq!(size("(size: (90, 90), body: Parts([]))"), Some((90, 90)));
        for own in [
            "(size: (90, 90)",
            "(body: Parts([]))",
            // Цвета нет в палитре, размер нулевой, опечатка в имени.
            "(size: (90, 90), body: Parts([Block(at: (0, 0, 0), size: (1, 1, 1), skin: Plain('¤', 'ё', 'ё'))]))",
            "(size: (90, 90), body: Parts([Block(at: (0, 0, 0), size: (1, 0, 1), skin: Brick)]))",
            "(size: (90, 90), body: Parts([Block(at: (0, 0, 0), size: (1, 1, 1), skn: Brick)]))",
        ] {
            assert_eq!(size(own), Some((104, 104)), "{own}");
        }
    }

    /// Парк, терраса и ограды отдельно, на белом фоне:
    /// `cargo test save_structure_pictures -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_structure_pictures() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/buildings");
        std::fs::create_dir_all(&folder).unwrap();
        let on_map = Building::Services.file();
        for (index, (id, _)) in FILES.iter().enumerate() {
            // Длина того, что тянется, здесь выбрана на глаз.
            let sizes = match *id {
                "fence" | "brick_wall" | "hedge" => {
                    [(156, 12), (12, 156)].map(IVec2::from).to_vec()
                }
                _ if index > on_map || *id == "fish" => vec![STRUCTURES[index].size().unwrap()],
                _ => continue,
            };
            for (side, size) in ["", "-north"].into_iter().zip(sizes) {
                let structure = &STRUCTURES[index];
                let (faces_east, roofing) = (structure.faces_east, Roofing::Metal);
                let (sheet, _) = structure.body.model(size, faces_east, 1, roofing).draw();
                let mut file = format!("P6 {} {} 255\n", sheet.width, sheet.height).into_bytes();
                for dot in sheet.rgba.chunks(4) {
                    file.extend(if dot[3] > 0 { &dot[..3] } else { &[255; 3] });
                }
                std::fs::write(folder.join(format!("{id}{side}.ppm")), file).unwrap();
            }
        }
    }

    #[test]
    fn hero_of_usual_height_fits_under_the_gate() {
        let Body::Parts(parts) = &Building::GateArch.structure().body else {
            panic!("ворота собраны из частей");
        };
        let mut vaults = parts.iter().filter_map(|part| match part {
            Part::Arch { vault, .. } => Some(*vault),
            _ => None,
        });
        assert!(vaults.next().unwrap() as f32 > HERO_HEIGHT + 8.0);
    }
}
