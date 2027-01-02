//! Машины, которые ездят: рисунок под любым углом, тень и место в глубину. Отсюда же `traffic`
//! узнаёт, где идут улицы и что стоит у обочины. Без ECS.

use bevy::math::{IVec2, Rect, Vec2};

use super::{
    Building, SITES,
    buildings::{Car, Side},
    footing::Footing,
    park::{facing, straight},
    plan::{PLAN, from_estate, from_middle},
    relief,
};
use crate::{
    art::{palette, pixels::PixelSheet},
    world::iso::{STRIP, to_screen},
};

/// Сколько рисунков у машины: по одному на каждые пять градусов.
pub const HEADINGS: u8 = 72;
const STEP: f32 = 360.0 / HEADINGS as f32;
/// Уже этого улица на две полосы не делится.
const NARROW: f32 = 24.0;
/// Севернее этого в усадьбе склон с лесом: машины туда не заезжают.
const QUIET: f32 = 250.0;
/// Между воротами парка и дворца — пешеходная дорожка, хотя на карте это дорога.
const WALK: Rect = Rect {
    min: Vec2::new(-640.0, -80.0),
    max: Vec2::new(940.0, 60.0),
};

/// Модель машины: место в списке `Make::ALL`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Make(Car);

impl Make {
    pub const ALL: [Self; 8] = [
        Self(Car::Sedan),
        Self(Car::Hatch),
        Self(Car::Offroad),
        Self(Car::Estate),
        Self(Car::Pickup),
        Self(Car::Van),
        Self(Car::Bus),
        Self(Car::Truck),
    ];

    /// Ширина и длина.
    pub fn size(self) -> Vec2 {
        Building::Car(self.0, Side::South).size().as_vec2()
    }

    /// Высота нижнего края фар и задних фонарей, как в файлах машин.
    pub fn lamps(self) -> f32 {
        match self.0 {
            Car::Sedan | Car::Hatch | Car::Estate => 7.0,
            Car::Pickup | Car::Van | Car::Bus => 9.0,
            Car::Offroad => 10.0,
            Car::Truck => 11.0,
        }
    }

    /// Тяжёлая дымит гуще и темнее.
    pub fn is_heavy(self) -> bool {
        matches!(self.0, Car::Bus | Car::Truck)
    }
}

/// Номер рисунка для направления на плане.
pub fn heading(way: Vec2) -> u8 {
    let turn = way.to_angle().to_degrees() / STEP;
    (turn.round() as i32).rem_euclid(HEADINGS.into()) as u8
}

/// Куда смотрит капот на этом рисунке.
pub fn way_of(heading: u8) -> Vec2 {
    Vec2::from_angle((f32::from(heading) * STEP).to_radians())
}

/// Машина на плане.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub make: Make,
    pub middle: Vec2,
    pub heading: u8,
    /// Высота земли под ней.
    pub level: f32,
}

impl Pose {
    pub fn new(make: Make, middle: Vec2, heading: u8) -> Self {
        Self {
            make,
            middle,
            heading,
            level: relief::height(middle),
        }
    }

    pub fn way(&self) -> Vec2 {
        way_of(self.heading)
    }

    fn footing(&self) -> Footing {
        let (building, turn) = drawn_as(self.make, self.heading);
        Footing::around(self.middle, building.size().as_vec2(), turn)
    }

    /// Точка мира у земли, `ahead` — от середины к капоту, `right` — вправо.
    pub fn spot(&self, ahead: f32, right: f32) -> Vec2 {
        let way = self.way();
        to_screen(self.middle + way * ahead - way.perp() * right) + Vec2::Y * self.level
    }

    /// Середина на экране, по целым точкам: от неё отсчитан рисунок.
    fn screen(&self) -> IVec2 {
        self.spot(0.0, 0.0).round().as_ivec2()
    }

    /// Высота на экране, по которой столбец `x` мира встаёт в глубину.
    pub fn floor(&self, x: f32) -> f32 {
        self.footing().floor(x) + self.level
    }

    /// Накрывает ли кузов это место плана, не считая края шириной `edge`.
    #[cfg(test)]
    pub fn covers(&self, plan: Vec2, edge: f32) -> bool {
        self.footing().is_near(plan, -edge)
    }

    /// Стоит ли точка земли ближе `gap` к машине.
    pub fn is_near(&self, ground: Vec2, gap: f32) -> bool {
        let plan = crate::world::iso::to_plan(ground - Vec2::Y * self.level);
        self.footing().is_near(plan, gap)
    }
}

/// Какой из четырёх рисунков и на сколько градусов повернуть.
fn drawn_as(make: Make, heading: u8) -> (Building, i32) {
    let way = way_of(heading);
    let side = facing(way);
    let turn = straight(side).angle_to(way).to_degrees().round() as i32;
    (Building::Car(make.0, side), turn)
}

/// Готовый рисунок машины и её тени.
pub struct Frame {
    pub sheet: PixelSheet,
    pub shadow: PixelSheet,
    /// Левые нижние углы картинок от середины машины на экране.
    low: IVec2,
    shadow_low: IVec2,
}

impl Frame {
    /// Длится около миллисекунды, поэтому готовые рисунки надо запоминать.
    pub fn new(make: Make, heading: u8) -> Self {
        let (building, turn) = drawn_as(make, heading);
        let size = building.size();
        let (drawn, _) = super::draw(building, size, turn, 1);
        let half = size.as_vec2() / 2.0;
        let (shadow, shadow_low) = shadow(building, turn);
        Self {
            sheet: drawn.sheet,
            shadow,
            low: to_screen(-half).floor().as_ivec2() + drawn.low,
            shadow_low,
        }
    }

    /// Место картинки в мире.
    pub fn rect(&self, pose: &Pose) -> Rect {
        place(&self.sheet, pose.screen() + self.low)
    }

    pub fn shadow_rect(&self, pose: &Pose) -> Rect {
        place(&self.shadow, pose.screen() + self.shadow_low)
    }

    /// Столбцы картинки: место в мире и высота, по которой он встаёт в глубину.
    pub fn strips(&self, pose: &Pose) -> impl Iterator<Item = (Rect, f32)> {
        let (whole, pose) = (self.rect(pose), *pose);
        (0..self.sheet.width as u32 / STRIP).map(move |index| {
            let left = whole.min.x + (index * STRIP) as f32;
            let strip = Rect::new(left, whole.min.y, left + STRIP as f32, whole.max.y);
            (strip, pose.floor(strip.center().x))
        })
    }

    /// Закрывает ли машина большую часть героя.
    pub fn hides(&self, pose: &Pose, hero: Rect) -> bool {
        super::hides(&self.sheet, self.rect(pose), hero, |x| pose.floor(x))
    }
}

fn place(sheet: &PixelSheet, corner: IVec2) -> Rect {
    let size = Vec2::new(sheet.width as f32, sheet.height as f32);
    Rect::from_corners(corner.as_vec2(), corner.as_vec2() + size)
}

/// Тень на ровной земле, такая же, как у машин на обочине: солнце на западе.
fn shadow(building: Building, turn: i32) -> (PixelSheet, IVec2) {
    let footing = Footing::around(Vec2::ZERO, building.size().as_vec2(), turn);
    let long = building.shadow() as i32;
    let corners = footing.corners().into_iter();
    let corners = corners.flat_map(|corner| {
        let far = corner + Vec2::new(1.0, 0.3) * long as f32;
        [to_screen(corner), to_screen(far)]
    });
    let (low, high) = corners.fold((Vec2::MAX, Vec2::MIN), |(low, high), corner| {
        (low.min(corner), high.max(corner))
    });
    let (low, high) = (low.floor().as_ivec2(), high.ceil().as_ivec2());
    let size = high - low;
    let night = palette::rgba('z').expect("цвет ночи есть в палитре");
    let rgba = (0..size.x * size.y).flat_map(|index| {
        let dot = IVec2::new(index % size.x, size.y - 1 - index / size.x);
        let plan = crate::world::iso::to_plan((low + dot).as_vec2() + 0.5);
        let mut steps = (0..=long).step_by(2).map(|step| step as f32);
        let is_dark = steps.any(|step| footing.is_near(plan - Vec2::new(step, step * 0.3), 0.0));
        if is_dark { night } else { [0; 4] }
    });
    let sheet = PixelSheet {
        width: size.x as usize,
        height: size.y as usize,
        rgba: rgba.collect(),
    };
    (sheet, low)
}

/// Улицы, где разъедутся две машины: половина ширины и линия посередине.
pub fn streets() -> impl Iterator<Item = (f32, &'static [Vec2])> {
    let ways = PLAN.ways.iter().filter(|way| way.half >= NARROW);
    ways.map(|way| (way.half, way.points.as_slice()))
}

/// Что может мешать на дороге: машины у обочин и два дома, которые заходят на неё углом.
/// Это углы их оснований на плане.
pub fn obstacles() -> impl Iterator<Item = [Vec2; 4]> {
    let sites = SITES.iter().filter(|site| {
        matches!(
            site.building,
            Building::Car(..) | Building::Cafe | Building::RedHouse
        )
    });
    sites.map(|site| site.footing().corners())
}

/// Что делать с улицей в этой точке плана.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    Inside,
    /// Край карты: отсюда приезжают и сюда уезжают.
    Exit,
    /// Дальше машинам нельзя.
    Closed,
}

pub fn reach(plan: Vec2) -> Reach {
    if from_estate(plan) < 1.1 && plan.y > QUIET || WALK.contains(plan) {
        Reach::Closed
    } else if from_middle(plan) > 0.99 {
        Reach::Exit
    } else {
        Reach::Inside
    }
}

/// Какую постройку задевает машина шириной `wide` с серединой в этой точке.
#[cfg(test)]
pub fn taken_by(plan: Vec2, wide: f32) -> Option<String> {
    let mut sites = super::SITES_NEAR.at(plan).iter();
    let site = sites.find(|site| site.stops(plan, wide / 2.0))?;
    Some(format!("{:?}", site.building))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_heading_is_drawn_around_the_middle_of_the_car() {
        for make in Make::ALL {
            for heading in (0..HEADINGS).step_by(7) {
                let pose = Pose {
                    make,
                    middle: Vec2::ZERO,
                    heading,
                    level: 0.0,
                };
                let frame = Frame::new(make, heading);
                let rect = frame.rect(&pose);
                let middle = rect.center();
                // Картинка дополнена справа до целого столбца и выше основания на высоту кузова.
                assert!(middle.x.abs() < 12.0, "{make:?} {heading}: {rect:?}");
                assert!(rect.min.y < -8.0 && rect.max.y > 20.0, "{rect:?}");
                assert!(pose.is_near(pose.spot(make.size().y / 2.0 - 2.0, 0.0), 0.0));
                assert!(!pose.is_near(pose.spot(make.size().y / 2.0 + 3.0, 0.0), 0.0));
            }
        }
    }

    #[test]
    fn heading_and_way_agree() {
        for number in 0..HEADINGS {
            assert_eq!(heading(way_of(number)), number);
            let (_, turn) = drawn_as(Make::ALL[0], number);
            assert!(turn.abs() <= 45, "{number}: {turn}");
        }
    }
}
