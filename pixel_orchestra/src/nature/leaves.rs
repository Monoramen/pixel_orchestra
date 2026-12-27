//! Листья и травинки: лежат, взлетают от ног и плаща, кружатся и плывут по воде. Без ECS.
//!
//! Места в пикселях мира, `z` — высота над землёй.

use bevy::math::{IVec2, Vec2, Vec3, Vec3Swizzles};

use super::Dice;

const GRAVITY: f32 = 130.0;
/// Быстрее лист не падает: его держит воздух.
const FALL: f32 = 24.0;
const AIR: f32 = 2.4;
/// С какой скоростью лист скользит вбок.
const GLIDE: f32 = 18.0;
/// Насколько далеко от ступней листья взлетают.
const KICK: Vec2 = Vec2::new(8.0, 6.0);
/// Медленнее этого герой ступает осторожно и ничего не поднимает.
const KICK_SPEED: f32 = 12.0;
/// Плащ гонит воздух на таком расстоянии от подола.
const GUST: f32 = 9.0;
const GUST_SPEED: f32 = 45.0;
/// С какой силы ветер поднимает лежащие листья, как часто и с какой скоростью несёт.
const LIFTING_WIND: f32 = 0.45;
const LIFTS: f32 = 0.7;
const WIND_SPEED: f32 = 75.0;
const RIVER_SPEED: f32 = 15.0;
/// Сколько секунд лист плывёт по морю и сколько лежит травинка.
const SEA_SECONDS: f32 = 7.0;
const BLADE_SECONDS: f32 = 5.0;
/// Сколько секунд лежат листья со срубленного: иначе их накопилось бы слишком много.
const SHED_SECONDS: f32 = 25.0;
/// Долетевший лист скоро исчезает: дальше вместо него лежит такой же из `litter`.
const SETTLED_SECONDS: f32 = 5.0;
/// Больше стольких листьев с крон сразу не летит.
const MOST_FALLING: usize = 500;
/// Выше этого лист виден поверх крон, ниже — среди стволов.
const CROWN: f32 = 34.0;

pub const PILE_LEAVES: usize = 72;
pub const PILE_SIZE: Vec2 = Vec2::new(8.5, 5.5);
const PILE_HEIGHT: f32 = 6.0;
/// Куча разобрана, когда в ней осталась такая часть листьев.
const PILE_LEFT: f32 = 0.45;

const AUTUMN: [char; 6] = ['Z', '%', '&', '%', 'b', '&'];
const GREEN: [char; 3] = ['V', 'W', 'X'];
const BLADES: [char; 3] = ['2', '3', '4'];

#[derive(Debug, Clone)]
pub struct Leaf {
    pub place: Vec3,
    velocity: Vec3,
    pub color: char,
    /// В какую сторону лист скользит, когда планирует.
    glide: Vec2,
    /// Поворот в полуоборотах: по нему видно, что лист кружится.
    pub turn: f32,
    resting: bool,
    /// Центр кучи, в которой лист лежит.
    pile: Option<Vec2>,
    /// Чанк, вместе с которым лист исчезает.
    home: IVec2,
    /// Сколько секунд осталось. У обычного листа — сколько угодно.
    life: f32,
    /// Лист листопада: долетит и уступит место листве на земле.
    is_passing: bool,
}

/// На чём лежит лист.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Bed {
    Dry,
    /// Ручей с течением.
    River(Vec2),
    Sea,
}

/// Всё, что поднимает ветер.
#[derive(Debug, Clone, Copy)]
pub struct Walker {
    pub ground: Vec2,
    pub velocity: Vec2,
    /// Места и скорости подола плаща.
    pub hem: [(Vec3, Vec3); crate::art::hero::CAPE_COLUMNS],
    /// Ветер погоды, длина от 0 до 1.
    pub wind: Vec2,
}

/// Листья, которые срываются все сразу.
pub struct Shower<'a> {
    pub center: Vec2,
    /// Половина ширины и глубины кроны.
    pub spread: Vec2,
    pub height: f32,
    /// Скорость кроны, с которой они сорвались.
    pub push: Vec3,
    pub count: usize,
    pub colors: &'a [char],
    pub home: IVec2,
}

#[derive(Debug, Default)]
pub struct Leaves(Vec<Leaf>);

impl Leaves {
    pub fn iter(&self) -> impl Iterator<Item = &Leaf> {
        self.0.iter()
    }

    fn drop_leaf(&mut self, place: Vec3, color: char, pile: Option<Vec2>, home: IVec2) {
        self.0.push(Leaf {
            place,
            velocity: Vec3::ZERO,
            color,
            glide: Vec2::from_angle(place.x * 1.7 + place.y * 2.3),
            turn: (place.x * 0.37 + place.y * 0.61).rem_euclid(2.0),
            resting: true,
            pile,
            home,
            life: f32::INFINITY,
            is_passing: false,
        });
    }

    /// Насыпает кучу осенних листьев.
    pub fn pile_up(&mut self, center: Vec2, home: IVec2, dice: &mut Dice) {
        for _ in 0..PILE_LEAVES {
            let way = Vec2::from_angle(dice.roll() * std::f32::consts::TAU);
            let far = dice.roll().sqrt();
            let place = center + way * far * PILE_SIZE;
            let height = PILE_HEIGHT * (1.0 - far * far) * dice.roll();
            let color = dice.pick(&AUTUMN);
            self.drop_leaf(place.extend(height), color, Some(center), home);
        }
    }

    /// Роняет несколько листьев под деревом.
    pub fn litter(&mut self, tree: Vec2, home: IVec2, dice: &mut Dice) {
        for _ in 0..2 {
            let spread = Vec2::new(dice.roll() - 0.5, dice.roll() - 0.7) * Vec2::new(44.0, 26.0);
            let color = if dice.roll() < 0.5 {
                dice.pick(&GREEN)
            } else {
                dice.pick(&AUTUMN)
            };
            self.drop_leaf((tree + spread).extend(0.0), color, None, home);
        }
    }

    /// Травинки из-под ног.
    pub fn cut_grass(&mut self, place: Vec2, velocity: Vec2, home: IVec2, dice: &mut Dice) {
        for _ in 0..3 {
            let side = Vec2::new(dice.roll() - 0.5, dice.roll() - 0.5) * 30.0;
            let color = dice.pick(&BLADES);
            self.drop_leaf(place.extend(2.0), color, None, home);
            let blade = self.0.last_mut().expect("травинка только что добавлена");
            blade.velocity = (velocity * 0.4 + side).extend(35.0 + 25.0 * dice.roll());
            blade.resting = false;
            blade.life = BLADE_SECONDS;
        }
    }

    /// Срывает листья с кроны.
    pub fn shed(&mut self, shower: &Shower, dice: &mut Dice) {
        for _ in 0..shower.count {
            let away = Vec2::new(dice.roll() - 0.5, dice.roll() - 0.5) * 2.0;
            let place = shower.center + away * shower.spread;
            let color = dice.pick(shower.colors);
            let height = shower.height * (0.7 + 0.6 * dice.roll());
            self.drop_leaf(place.extend(height), color, None, shower.home);
            let leaf = self.0.last_mut().expect("лист только что добавлен");
            let scatter = (away * 30.0).extend(10.0 + 30.0 * dice.roll());
            leaf.fly(shower.push * (0.5 + 0.7 * dice.roll()) + scatter);
            leaf.life = SHED_SECONDS * (0.7 + 0.6 * dice.roll());
        }
    }

    /// Лист листопада срывается в точке `place`.
    pub fn let_go(&mut self, place: Vec3, velocity: Vec3, color: char, home: IVec2) {
        if self.0.iter().filter(|leaf| leaf.is_passing).count() >= MOST_FALLING {
            return;
        }
        self.drop_leaf(place, color, None, home);
        let leaf = self.0.last_mut().expect("лист только что добавлен");
        leaf.fly(velocity);
        leaf.is_passing = true;
    }

    /// Раскидывает листья вокруг точки. Возвращает, сколько их взлетело.
    pub fn burst(&mut self, center: Vec2, radius: f32, dice: &mut Dice) -> usize {
        let mut count = 0;
        for leaf in &mut self.0 {
            let away = leaf.place.xy() - center;
            if away.length() < radius && dice.roll() < 0.7 {
                let across = away.normalize_or(Vec2::Y) * (25.0 + 40.0 * dice.roll());
                leaf.fly(across.extend(40.0 + 45.0 * dice.roll()));
                count += 1;
            }
        }
        count
    }

    /// Оставляет только листья загруженных чанков.
    pub fn keep_homes(&mut self, loaded: impl Fn(IVec2) -> bool) {
        self.0.retain(|leaf| loaded(leaf.home));
    }

    pub fn has_near(&self, place: Vec2, radius: f32) -> bool {
        let near = |leaf: &Leaf| leaf.place.xy().distance_squared(place) < radius * radius;
        self.0.iter().any(|leaf| leaf.resting && near(leaf))
    }

    /// Какую часть кучи ещё не раскидали.
    fn share(&self, center: Vec2) -> f32 {
        let inside = |leaf: &&Leaf| leaf.pile == Some(center) && leaf.resting;
        self.0.iter().filter(inside).count() as f32 / PILE_LEAVES as f32
    }

    pub fn is_scattered(&self, center: Vec2) -> bool {
        self.share(center) < PILE_LEFT
    }

    /// Проходит время. Возвращает, сколько листьев взлетело.
    pub fn advance(
        &mut self,
        seconds: f32,
        walker: &Walker,
        bed: impl Fn(Vec2) -> Bed,
        dice: &mut Dice,
    ) -> usize {
        let speed = walker.velocity.length();
        let mut lifted = 0;
        for leaf in &mut self.0 {
            let place = leaf.place.xy();
            let away = place - walker.ground;
            // Дальше этого герой листу не мешает: почти все листья проверкой и кончаются.
            let near = away.length_squared() < 40.0 * 40.0;
            let was_resting = leaf.resting;
            if near
                && speed > KICK_SPEED
                && leaf.place.z < 6.0
                && (away / KICK).length_squared() < 1.0
                && dice.roll() < seconds * 14.0
            {
                let side = away.normalize_or(Vec2::Y) * 22.0 * dice.roll();
                let across = walker.velocity * (0.35 + 0.5 * dice.roll()) + side;
                leaf.fly(across.extend(25.0 + speed * 0.5 * dice.roll()));
            }
            if near {
                leaf.blow(seconds, walker);
            }
            lifted += usize::from(was_resting && !leaf.resting);
            leaf.drift(seconds, walker.wind, dice);
            leaf.step(seconds, &bed);
        }
        self.0.retain(|leaf| leaf.life > 0.0);
        lifted
    }

    /// Верхние листья кучи опускаются, когда нижних стало меньше.
    pub fn settle(&mut self, center: Vec2) {
        let top = PILE_HEIGHT * self.share(center);
        for leaf in &mut self.0 {
            if leaf.pile == Some(center) && leaf.resting {
                leaf.place.z = leaf.place.z.min(top);
            }
        }
    }
}

impl Leaf {
    #[cfg(test)]
    pub fn is_falling(&self) -> bool {
        self.is_passing && !self.resting
    }

    /// Летит ли лист у самой кроны: его рисует слой поверх деревьев.
    pub fn is_high(&self) -> bool {
        self.is_passing && self.place.z > CROWN
    }

    fn fly(&mut self, velocity: Vec3) {
        self.velocity = velocity;
        self.resting = false;
        self.pile = None;
    }

    /// Воздух от плаща увлекает лист за собой.
    fn blow(&mut self, seconds: f32, walker: &Walker) {
        for (place, velocity) in walker.hem {
            let wind = velocity.xy();
            let gap = place - self.place;
            let force = 1.0 - gap.xy().length() / GUST;
            if force <= 0.0 || gap.z.abs() > 9.0 || wind.length() < GUST_SPEED {
                continue;
            }
            if self.resting {
                self.fly(Vec3::ZERO);
            }
            let pull = (wind * 0.8 - self.velocity.xy()) * force * 5.0 * seconds;
            self.velocity += pull.extend(wind.length() * force * 2.0 * seconds);
        }
    }

    /// Ветер погоды. Кучу он не трогает: под ней может лежать клад, её разбирает только герой.
    fn drift(&mut self, seconds: f32, wind: Vec2, dice: &mut Dice) {
        let force = wind.length();
        if self.resting {
            let strong = (force - LIFTING_WIND).max(0.0) / (1.0 - LIFTING_WIND);
            if self.pile.is_none() && strong > 0.0 && dice.roll() < strong * LIFTS * seconds {
                self.fly((wind * WIND_SPEED).extend(30.0 + 35.0 * dice.roll()));
            }
        } else {
            self.velocity += (wind * WIND_SPEED * AIR * seconds).extend(0.0);
        }
    }

    fn step(&mut self, seconds: f32, bed: &impl Fn(Vec2) -> Bed) {
        self.life -= seconds;
        if self.resting && self.pile.is_some() {
            return;
        }
        if !self.resting {
            self.velocity *= Vec3::new(1.0, 1.0, 0.0) * (-AIR * seconds).exp() + Vec3::Z;
            self.velocity.z = (self.velocity.z - GRAVITY * seconds).max(-FALL);
            self.turn += seconds * (2.0 + self.velocity.length() * 0.06);
            if self.velocity.z < 0.0 {
                // Лист планирует, как качели: плашмя скользит вбок и почти висит,
                // а в крайней точке встаёт ребром и проваливается.
                let (side, edge) = (self.turn * 3.0).sin_cos();
                let sink = 1.45 - 0.9 * side * side;
                let across = self.glide * Vec2::new(1.0, 0.6) * edge * GLIDE;
                self.place +=
                    (across + self.velocity.xy()).extend(self.velocity.z * sink) * seconds;
            } else {
                self.place += self.velocity * seconds;
            }
            if self.place.z > 0.0 {
                return;
            }
            self.place.z = 0.0;
            self.resting = true;
            if self.is_passing {
                self.life = SETTLED_SECONDS;
            }
        }
        match bed(self.place.xy()) {
            Bed::Dry => {}
            Bed::River(flow) => {
                self.place += (flow * RIVER_SPEED * seconds).extend(0.0);
                self.turn += flow.length() * seconds * 0.7;
            }
            Bed::Sea => {
                self.life = self.life.min(SEA_SECONDS);
                self.turn += seconds * 0.5;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    fn walker(ground: Vec2, velocity: Vec2) -> Walker {
        Walker {
            ground,
            velocity,
            hem: [(ground.extend(4.0), velocity.extend(0.0)); 5],
            wind: Vec2::ZERO,
        }
    }

    fn still() -> Walker {
        walker(Vec2::splat(1e4), Vec2::ZERO)
    }

    /// Проводит героя через начало координат слева направо.
    fn walk_through(leaves: &mut Leaves, speed: f32, dice: &mut Dice) -> usize {
        let frames = (60.0 / speed / FRAME) as usize;
        (0..frames)
            .map(|frame| {
                let at = Vec2::new(-30.0 + speed * frame as f32 * FRAME, 0.0);
                leaves.advance(FRAME, &walker(at, Vec2::X * speed), |_| Bed::Dry, dice)
            })
            .sum()
    }

    #[test]
    fn running_scatters_the_pile_and_every_leaf_lands() {
        let (mut leaves, mut dice) = (Leaves::default(), Dice::default());
        leaves.pile_up(Vec2::ZERO, IVec2::ZERO, &mut dice);
        assert!(!leaves.is_scattered(Vec2::ZERO));
        assert!(walk_through(&mut leaves, 76.0, &mut dice) > 10);
        walk_through(&mut leaves, 76.0, &mut dice);
        assert!(leaves.is_scattered(Vec2::ZERO));
        for _ in 0..600 {
            leaves.advance(FRAME, &still(), |_| Bed::Dry, &mut dice);
        }
        assert_eq!(leaves.0.len(), PILE_LEAVES, "листья не пропадают");
        assert!(leaves.0.iter().all(|leaf| leaf.resting));
        assert!(leaves.0.iter().all(|leaf| leaf.place.xy().length() < 150.0));
    }

    #[test]
    fn standing_hero_does_not_disturb_leaves() {
        let (mut leaves, mut dice) = (Leaves::default(), Dice::default());
        leaves.pile_up(Vec2::ZERO, IVec2::ZERO, &mut dice);
        let calm = walker(Vec2::ZERO, Vec2::ZERO);
        let lifted: usize = (0..60)
            .map(|_| leaves.advance(FRAME, &calm, |_| Bed::Dry, &mut dice))
            .sum();
        assert_eq!(lifted, 0);
    }

    #[test]
    fn storm_carries_loose_leaves_but_not_the_pile() {
        let (mut leaves, mut dice) = (Leaves::default(), Dice::default());
        leaves.pile_up(Vec2::ZERO, IVec2::ZERO, &mut dice);
        for _ in 0..20 {
            leaves.drop_leaf(Vec3::new(0.0, 60.0, 0.0), 'Z', None, IVec2::ZERO);
        }
        let storm = Walker {
            wind: Vec2::X,
            ..still()
        };
        for _ in 0..600 {
            // Ветер — не герой: шороха от него нет.
            assert_eq!(leaves.advance(FRAME, &storm, |_| Bed::Dry, &mut dice), 0);
        }
        assert_eq!(leaves.share(Vec2::ZERO), 1.0);
        let gone = leaves.0.iter().filter(|leaf| leaf.place.x > 30.0).count();
        assert!(gone > 12, "{gone}");
    }

    #[test]
    fn river_carries_a_leaf_and_the_sea_takes_it() {
        let (mut leaves, mut dice) = (Leaves::default(), Dice::default());
        leaves.drop_leaf(Vec3::ZERO, 'Z', None, IVec2::ZERO);
        let bed = |place: Vec2| match place.x {
            x if x < 20.0 => Bed::River(Vec2::X),
            _ => Bed::Sea,
        };
        for _ in 0..120 {
            leaves.advance(FRAME, &still(), bed, &mut dice);
        }
        assert!(leaves.0[0].place.x > 19.0);
        for _ in 0..480 {
            leaves.advance(FRAME, &still(), bed, &mut dice);
        }
        assert!(leaves.0.is_empty());
    }

    #[test]
    fn cut_grass_disappears() {
        let (mut leaves, mut dice) = (Leaves::default(), Dice::default());
        leaves.cut_grass(Vec2::ZERO, Vec2::X * 70.0, IVec2::ZERO, &mut dice);
        assert_eq!(leaves.0.len(), 3);
        for _ in 0..320 {
            leaves.advance(FRAME, &still(), |_| Bed::Dry, &mut dice);
        }
        assert!(leaves.0.is_empty());
    }
}
