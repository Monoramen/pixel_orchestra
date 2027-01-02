//! Здания усадьбы и дома у дороги. Каждое описано файлом в `assets/buildings/`: `format` говорит,
//! что в нём бывает, `parts` — как выглядят детали, `build` собирает из них объёмную модель.
//!
//! Файлы вшиты в игру. Чтобы заменить здание, положите свой файл с тем же именем рядом с
//! программой, в `assets/buildings/`.
mod build;
mod flats;
mod format;
mod looks;
mod parts;

use std::{collections::HashMap, sync::LazyLock};

use bevy::{math::IVec2, prelude::*};

use super::yards::Module;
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
    /// Низкая кованая оградка вокруг партеров.
    LowFence,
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
    /// Дом или магазин за усадьбой: какой и куда смотрит фасадом, на юг или восток.
    Town(Home, Side),
    /// Дом в несколько этажей, контора или сарай: вид, этажи, скатная ли крыша.
    Flats(Flats, i32, bool),
    /// Ограда и газовая труба дома 9 на улице Ленина: за домом, у самой улицы.
    Lenina9Fence,
    /// Пятиэтажный дом с двумя башнями у площади. Основание у него изломано: см. `town::towers_are_near`.
    TwinTowers,
    /// Машина у обочины: какая и куда смотрит капотом. Рисунок у каждой стороны свой.
    Car(Car, Side),
    /// Урна или мусорный бак.
    Container(Container),
    /// Плодовое дерево во дворе. Его не рубят.
    Orchard(Fruit),
    /// Кусок забора частного дома: комплект, звено и тянется ли он на север, а не на восток.
    YardFence(Kit, Module, bool),
    /// Калитка или ворота в таком заборе.
    YardGate(Gateway),
    SquareFountain,
    /// Сцена на Центральной площади.
    Stage,
    Monument,
}

/// Дома и магазины кварталов, из `assets/buildings/neighborhood/`. Порядок тот же, что в `FILES`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Home {
    BalconyHouse,
    CarvedHouse,
    Magnit,
    ButterHouse,
    GreyStucco,
    IceSiding,
    /// Смотрит на улицу, на запад: зрителю виден двор, и файл описывает дом с этой стороны.
    Lenina9,
    MilkChalet,
    PyaterochkaGlass,
    SageVeranda,
    SilicateHouse,
    SkyHouse,
    WhiteSiding,
    Church,
    /// Отсюда — угол Ленина и 50 лет ВЛКСМ, места задаёт `corner`.
    RepairWorks,
    RepairWing,
    /// Ленина, 9/2: вытянут вдоль улицы, во дворе у него мастерская.
    Lenina9Part2,
    YardWorkshop,
    RedRoof,
    SlateWood,
    SlateBrick,
    TileManor,
    DarkVilla,
    PoolHouse,
    HalfRoof,
    PatchRoof,
    TwinRoof,
    OrangeRoof,
    BlueShed,
    SlateShed,
    RedShed,
}

/// Вид дома в несколько этажей, из `neighborhood/flats/`. Порядок тот же, что в `FILES`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Flats {
    Panel,
    Yellow,
    Brick,
    Office,
    Shop,
    Shed,
}

/// Заборы из `neighborhood/fences/`. Порядок тот же, что в `FILES`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Kit {
    Blue,
    Picket,
    Timber,
    Mesh,
    Garden,
    Green,
    Wine,
    Slats,
    Forge,
    /// Только у дома 9 на улице Ленина.
    Lenina,
}

/// Калитка или ворота: какие и в каком положении.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Gateway {
    pub kit: Kit,
    /// Ворота, а не калитка.
    pub is_wide: bool,
    /// Тянется ли проём на север, а не на восток.
    pub is_north: bool,
    /// В файлах створки открыты на север или на запад. Здесь — в другую сторону.
    pub is_flipped: bool,
    pub is_open: bool,
}

/// Машины из `neighborhood/street/cars/`. Порядок тот же, что в `FILES`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Car {
    Sedan,
    Hatch,
    Offroad,
    Bus,
    Estate,
    Van,
    Truck,
    Pickup,
}

/// Урны и баки из `neighborhood/street/bins/`. Порядок тот же, что в `FILES`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Container {
    Park,
    Hood,
    Street,
    Wheelie,
    Paper,
    Glass,
    Skip,
    Dumpster,
}

/// Деревья из `neighborhood/street/orchard/`. В `FILES` у каждого три рисунка подряд:
/// с плодами, с одной листвой и в цвету.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fruit {
    Apple,
    Pear,
    Cherry,
    Plum,
    Apricot,
}

/// Сторона плана, к которой постройка стоит лицом. Порядок тот же, что у машин в `FILES`.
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
const FILES: [(&str, &str); 260] = files! {
    "palace" "clock_tower" "gate_tower" "gate_arch" "wing" "fountain"
    "fence" "house" "water_tower" "balustrade" "fish" "suite" "workshop" "utility" "services"
    "brick_wall" "garden_gate" "avenue" "globe_post" "hedge" "double_lamp" "double_lamp_lit"
    "single_lamp" "bench" "bin" "long_stair" "stair" "curve_stair" "grotto"
    "single_lamp_lit" "bench_back" "clipped_linden" "gate_leaf" "arch_leaf"
    "globe_post_back" "sugar_mill" "lovers_bridge" "january_13" "first_school"
    "cafe" "red_house" "education_center" "low_fence"
    "neighborhood/balcony_house"
    "neighborhood/carved_house"
    "neighborhood/magnit"
    "neighborhood/lenina/butter_house"
    "neighborhood/lenina/grey_stucco"
    "neighborhood/lenina/ice_siding"
    "neighborhood/lenina/lenina_9_back"
    "neighborhood/lenina/milk_chalet"
    "neighborhood/lenina/pyaterochka_glass"
    "neighborhood/lenina/sage_veranda"
    "neighborhood/lenina/silicate_house"
    "neighborhood/lenina/sky_house"
    "neighborhood/lenina/white_siding"
    "neighborhood/street/landmarks/nikolskaya"
    "neighborhood/flats/panel"
    "neighborhood/flats/yellow"
    "neighborhood/flats/brick"
    "neighborhood/flats/office"
    "neighborhood/flats/shop"
    "neighborhood/flats/shed"
    "neighborhood/lenina/lenina_9_fence_back"
    "neighborhood/street/cars/sedan_south" "neighborhood/street/cars/sedan_east"
    "neighborhood/street/cars/sedan_north" "neighborhood/street/cars/sedan_west"
    "neighborhood/street/cars/hatch_south" "neighborhood/street/cars/hatch_east"
    "neighborhood/street/cars/hatch_north" "neighborhood/street/cars/hatch_west"
    "neighborhood/street/cars/offroad_south" "neighborhood/street/cars/offroad_east"
    "neighborhood/street/cars/offroad_north" "neighborhood/street/cars/offroad_west"
    "neighborhood/street/cars/bus_south" "neighborhood/street/cars/bus_east"
    "neighborhood/street/cars/bus_north" "neighborhood/street/cars/bus_west"
    "neighborhood/street/cars/estate_south" "neighborhood/street/cars/estate_east"
    "neighborhood/street/cars/estate_north" "neighborhood/street/cars/estate_west"
    "neighborhood/street/cars/van_south" "neighborhood/street/cars/van_east"
    "neighborhood/street/cars/van_north" "neighborhood/street/cars/van_west"
    "neighborhood/street/cars/truck_south" "neighborhood/street/cars/truck_east"
    "neighborhood/street/cars/truck_north" "neighborhood/street/cars/truck_west"
    "neighborhood/street/cars/pickup_south" "neighborhood/street/cars/pickup_east"
    "neighborhood/street/cars/pickup_north" "neighborhood/street/cars/pickup_west"
    "neighborhood/street/bins/park"
    "neighborhood/street/bins/hood"
    "neighborhood/street/bins/street"
    "neighborhood/street/bins/wheelie"
    "neighborhood/street/bins/paper"
    "neighborhood/street/bins/glass"
    "neighborhood/street/bins/skip"
    "neighborhood/street/bins/dumpster"
    "neighborhood/street/orchard/apple_fruit" "neighborhood/street/orchard/apple_summer" "neighborhood/street/orchard/apple_bloom"
    "neighborhood/street/orchard/pear_fruit" "neighborhood/street/orchard/pear_summer" "neighborhood/street/orchard/pear_bloom"
    "neighborhood/street/orchard/cherry_fruit" "neighborhood/street/orchard/cherry_summer" "neighborhood/street/orchard/cherry_bloom"
    "neighborhood/street/orchard/plum_fruit" "neighborhood/street/orchard/plum_summer" "neighborhood/street/orchard/plum_bloom"
    "neighborhood/street/orchard/apricot_fruit" "neighborhood/street/orchard/apricot_summer" "neighborhood/street/orchard/apricot_bloom"
    "neighborhood/street/landmarks/twin_towers"
    "neighborhood/fences/blue/short_south" "neighborhood/fences/blue/short_east" "neighborhood/fences/blue/fence_south" "neighborhood/fences/blue/fence_east"
    "neighborhood/fences/blue/wicket_south" "neighborhood/fences/blue/wicket_east" "neighborhood/fences/blue/gate_south" "neighborhood/fences/blue/gate_east"
    "neighborhood/fences/blue/wicket_open_south" "neighborhood/fences/blue/wicket_open_east" "neighborhood/fences/blue/gate_open_south" "neighborhood/fences/blue/gate_open_east"
    "neighborhood/fences/picket/short_south" "neighborhood/fences/picket/short_east" "neighborhood/fences/picket/fence_south" "neighborhood/fences/picket/fence_east"
    "neighborhood/fences/picket/wicket_south" "neighborhood/fences/picket/wicket_east" "neighborhood/fences/picket/gate_south" "neighborhood/fences/picket/gate_east"
    "neighborhood/fences/picket/wicket_open_south" "neighborhood/fences/picket/wicket_open_east" "neighborhood/fences/picket/gate_open_south" "neighborhood/fences/picket/gate_open_east"
    "neighborhood/fences/timber/short_south" "neighborhood/fences/timber/short_east" "neighborhood/fences/timber/fence_south" "neighborhood/fences/timber/fence_east"
    "neighborhood/fences/timber/wicket_south" "neighborhood/fences/timber/wicket_east" "neighborhood/fences/timber/gate_south" "neighborhood/fences/timber/gate_east"
    "neighborhood/fences/timber/wicket_open_south" "neighborhood/fences/timber/wicket_open_east" "neighborhood/fences/timber/gate_open_south" "neighborhood/fences/timber/gate_open_east"
    "neighborhood/fences/mesh/short_south" "neighborhood/fences/mesh/short_east" "neighborhood/fences/mesh/fence_south" "neighborhood/fences/mesh/fence_east"
    "neighborhood/fences/mesh/wicket_south" "neighborhood/fences/mesh/wicket_east" "neighborhood/fences/mesh/gate_south" "neighborhood/fences/mesh/gate_east"
    "neighborhood/fences/mesh/wicket_open_south" "neighborhood/fences/mesh/wicket_open_east" "neighborhood/fences/mesh/gate_open_south" "neighborhood/fences/mesh/gate_open_east"
    "neighborhood/fences/garden/short_south" "neighborhood/fences/garden/short_east" "neighborhood/fences/garden/fence_south" "neighborhood/fences/garden/fence_east"
    "neighborhood/fences/garden/wicket_south" "neighborhood/fences/garden/wicket_east" "neighborhood/fences/garden/gate_south" "neighborhood/fences/garden/gate_east"
    "neighborhood/fences/garden/wicket_open_south" "neighborhood/fences/garden/wicket_open_east" "neighborhood/fences/garden/gate_open_south" "neighborhood/fences/garden/gate_open_east"
    "neighborhood/fences/green/short_south" "neighborhood/fences/green/short_east" "neighborhood/fences/green/fence_south" "neighborhood/fences/green/fence_east"
    "neighborhood/fences/green/wicket_south" "neighborhood/fences/green/wicket_east" "neighborhood/fences/green/gate_south" "neighborhood/fences/green/gate_east"
    "neighborhood/fences/green/wicket_open_south" "neighborhood/fences/green/wicket_open_east" "neighborhood/fences/green/gate_open_south" "neighborhood/fences/green/gate_open_east"
    "neighborhood/fences/wine/short_south" "neighborhood/fences/wine/short_east" "neighborhood/fences/wine/fence_south" "neighborhood/fences/wine/fence_east"
    "neighborhood/fences/wine/wicket_south" "neighborhood/fences/wine/wicket_east" "neighborhood/fences/wine/gate_south" "neighborhood/fences/wine/gate_east"
    "neighborhood/fences/wine/wicket_open_south" "neighborhood/fences/wine/wicket_open_east" "neighborhood/fences/wine/gate_open_south" "neighborhood/fences/wine/gate_open_east"
    "neighborhood/fences/slats/short_south" "neighborhood/fences/slats/short_east" "neighborhood/fences/slats/fence_south" "neighborhood/fences/slats/fence_east"
    "neighborhood/fences/slats/wicket_south" "neighborhood/fences/slats/wicket_east" "neighborhood/fences/slats/gate_south" "neighborhood/fences/slats/gate_east"
    "neighborhood/fences/slats/wicket_open_south" "neighborhood/fences/slats/wicket_open_east" "neighborhood/fences/slats/gate_open_south" "neighborhood/fences/slats/gate_open_east"
    "neighborhood/fences/forge/short_south" "neighborhood/fences/forge/short_east" "neighborhood/fences/forge/fence_south" "neighborhood/fences/forge/fence_east"
    "neighborhood/fences/forge/wicket_south" "neighborhood/fences/forge/wicket_east" "neighborhood/fences/forge/gate_south" "neighborhood/fences/forge/gate_east"
    "neighborhood/fences/forge/wicket_open_south" "neighborhood/fences/forge/wicket_open_east" "neighborhood/fences/forge/gate_open_south" "neighborhood/fences/forge/gate_open_east"
    "neighborhood/fences/lenina/short_south" "neighborhood/fences/lenina/short_east" "neighborhood/fences/lenina/fence_south" "neighborhood/fences/lenina/fence_east"
    "neighborhood/fences/lenina/wicket_south" "neighborhood/fences/lenina/wicket_east" "neighborhood/fences/lenina/gate_south" "neighborhood/fences/lenina/gate_east"
    "neighborhood/fences/lenina/wicket_open_south" "neighborhood/fences/lenina/wicket_open_east" "neighborhood/fences/lenina/gate_open_south" "neighborhood/fences/lenina/gate_open_east"
    "neighborhood/street/square/fountain"
    "neighborhood/street/square/stage"
    "neighborhood/street/square/monument"
    "neighborhood/corner/repair_works"
    "neighborhood/corner/repair_wing"
    "neighborhood/corner/lenina_9_2"
    "neighborhood/corner/yard_workshop"
    "neighborhood/corner/red_roof"
    "neighborhood/corner/slate_wood"
    "neighborhood/corner/slate_brick"
    "neighborhood/corner/tile_manor"
    "neighborhood/corner/dark_villa"
    "neighborhood/corner/pool_house"
    "neighborhood/corner/half_roof"
    "neighborhood/corner/patch_roof"
    "neighborhood/corner/twin_roof"
    "neighborhood/corner/orange_roof"
    "neighborhood/corner/blue_shed"
    "neighborhood/corner/slate_shed"
    "neighborhood/corner/red_shed"
};

static STRUCTURES: LazyLock<Vec<Structure>> = LazyLock::new(|| {
    let files = FILES.iter();
    files
        .map(|(id, text)| read(id, text, own_file(id).as_deref()))
        .collect()
});

/// Открытые калитки и ворота, у которых створки смотрят в другую сторону, чем в файле:
/// по номеру файла.
static FLIPPED: LazyLock<HashMap<usize, Structure>> = LazyLock::new(|| {
    let files = FILES.iter().enumerate();
    files
        .filter(|(_, (id, _))| id.contains("fences/") && id.contains("_open_"))
        .map(|(index, (id, text))| {
            let file = read(id, text, own_file(id).as_deref());
            (index, file.flipped(id.ends_with("_east")))
        })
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
            Self::LowFence => 42,
            Self::Town(home, _) if home as usize > Home::Church as usize => {
                243 + home as usize - Home::RepairWorks as usize
            }
            Self::Town(home, _) => 43 + home as usize,
            Self::Flats(flats, ..) => 57 + flats as usize,
            Self::Lenina9Fence => 63,
            Self::TwinTowers => 119,
            Self::Car(car, side) => 64 + car as usize * 4 + side as usize,
            Self::Container(container) => 96 + container as usize,
            Self::Orchard(fruit) => 104 + fruit as usize * 3,
            Self::YardFence(kit, module, is_north) => {
                120 + kit as usize * 12 + module as usize * 2 + usize::from(is_north)
            }
            Self::YardGate(gate) => {
                let state = usize::from(gate.is_open) * 4 + usize::from(gate.is_wide) * 2;
                124 + gate.kit as usize * 12 + state + usize::from(gate.is_north)
            }
            Self::SquareFountain => 240,
            Self::Stage => 241,
            Self::Monument => 242,
        }
    }

    fn structure(self) -> &'static Structure {
        match self {
            Self::YardGate(gate) if gate.is_open && gate.is_flipped => &FLIPPED[&self.file()],
            _ => &STRUCTURES[self.file()],
        }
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
                | Self::Town(_, Side::East | Side::West)
                | Self::Lenina9Fence
                | Self::GateLeaf(Side::South | Side::North)
        )
    }

    /// Смотрит ли фасад на восток, а не на юг.
    pub fn faces_east(self) -> bool {
        self.structure().faces_east || self.is_turned()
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
        self.varied(size, 1)
    }

    /// То же, но у кусков ограды от `seed` зависят тёмные кирпичи и плющ.
    pub fn varied(self, size: IVec2, seed: u32) -> Model {
        let (floors, roofing) = match self {
            Self::Flats(_, floors, true) => (floors, Roofing::Metal),
            Self::Flats(_, floors, false) => (floors, Roofing::RedTiles),
            Self::Service(floors, roofing) => (floors, roofing),
            _ => (1, Roofing::Metal),
        };
        let structure = self.structure();
        structure
            .body
            .model(size, self.faces_east(), floors, roofing, seed)
    }

    /// Клумба, какой она стоит без цветов.
    pub fn without_flowers(self) -> Option<Model> {
        self.structure().body.without_flowers()
    }

    /// Плодовое дерево без плодов, в цвету и голое.
    pub fn orchard(self) -> Option<[Model; 3]> {
        let Self::Orchard(_) = self else {
            return None;
        };
        let model = |file: usize| {
            let body = &STRUCTURES[file].body;
            body.model(self.size(), false, 1, Roofing::Metal, 1)
        };
        let [summer, bloom] = [1, 2].map(|next| self.file() + next);
        let bare = STRUCTURES[summer].body.trunk();
        Some([model(summer), model(bloom), bare])
    }

    /// Светит ли постройка и на какой высоте середина круга света. Она ниже стекла: свет
    /// должен доставать до земли.
    pub fn light(self) -> Option<f32> {
        match self {
            Self::DoubleLamp | Self::SingleLamp => Some(44.0),
            Self::GlobePost(_) => Some(40.0),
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
            (Self::Flats(_, floors, _), _) => structure.shadow * floors.min(4) as f32,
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
        let mut known = FILES.map(|(id, _)| id).to_vec();
        // Квартал — отдельная папка: в игру из неё взято не всё.
        known.retain(|id| !id.contains('/'));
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
                "fence" | "hedge" | "balustrade" => {
                    [(156, 12), (12, 156)].map(IVec2::from).to_vec()
                }
                "brick_wall" => [(168, 12), (12, 168)].map(IVec2::from).to_vec(),
                _ if id.contains("flats") => vec![IVec2::new(420, 130), IVec2::new(130, 420)],
                "low_fence" => [(104, 5), (5, 104)].map(IVec2::from).to_vec(),
                _ if index > on_map || *id == "fish" => vec![STRUCTURES[index].size().unwrap()],
                _ => continue,
            };
            for (side, size) in ["", "-north"].into_iter().zip(sizes) {
                let structure = &STRUCTURES[index];
                let (faces_east, roofing) = (structure.faces_east, Roofing::Metal);
                let (sheet, _) = structure.body.model(size, faces_east, 1, roofing, 0).draw();
                let mut file = format!("P6 {} {} 255\n", sheet.width, sheet.height).into_bytes();
                for dot in sheet.rgba.chunks(4) {
                    file.extend(if dot[3] > 0 { &dot[..3] } else { &[255; 3] });
                }
                std::fs::write(
                    folder.join(format!("{}{side}.ppm", id.replace('/', "-"))),
                    file,
                )
                .unwrap();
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
