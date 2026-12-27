//! Как ведёт себя животное: отдыхает, гуляет у дома, пугается героя. Без ECS.

use bevy::math::{IVec2, Vec2};

use crate::{
    art::{
        animals::{AnimalKind, Pose},
        beasts::{self, HEADINGS, PHASES},
    },
    world::{noise::chance, tile_at},
};

/// Дальше от дома, чем столько пикселей, никто не убегает: чанк дома может выгрузиться.
const LEASH: f32 = 220.0;
/// Испуг проходит чуть дальше того места, где начался, чтобы животное не дрожало на границе.
const CALM_DOWN: f32 = 1.5;
/// Столько пикселей проходит животное за один кадр ходьбы.
const STRIDE: f32 = 5.0;
/// Как быстро птица набирает и теряет высоту, в пикселях за секунду.
const CLIMB: f32 = 45.0;
/// С какой скоростью птица улетает насовсем и на какой высоте её уже не видно.
const ESCAPE: Vec2 = Vec2::new(70.0, 110.0);
const OUT_OF_SIGHT: f32 = 320.0;
/// Повороты, которые пробует беглец, если прямо от героя не пройти.
const TURNS: [f32; 5] = [0.0, 0.8, -0.8, 1.6, -1.6];

/// Что животное делает, когда герой близко.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fright {
    RunsAway,
    /// Сворачивается, прячется в домик или замирает.
    Freezes,
    Fearless,
}

struct Habits {
    fright: Fright,
    /// С какого расстояния замечает героя, в пикселях.
    notices: f32,
    /// Пикселей в секунду на прогулке и в бегстве.
    walk: f32,
    run: f32,
    /// Как далеко гуляет от дома.
    roams: f32,
    /// Самый долгий отдых, в секундах.
    rests: f32,
    /// Высота прыжка на ходу или полёта. Кто взлетает от испуга, по земле ходит без прыжков.
    height: f32,
}

fn habits(kind: AnimalKind) -> Habits {
    use Fright::{Fearless, Freezes, RunsAway};
    let (fright, notices, walk, run, roams, rests, height) = match kind {
        AnimalKind::Squirrel => (RunsAway, 44.0, 34.0, 95.0, 40.0, 3.0, 3.0),
        AnimalKind::Hedgehog => (Freezes, 30.0, 9.0, 0.0, 36.0, 3.0, 0.0),
        AnimalKind::Hare => (RunsAway, 56.0, 30.0, 110.0, 48.0, 5.0, 5.0),
        AnimalKind::Dragonfly => (RunsAway, 30.0, 70.0, 90.0, 44.0, 1.5, 12.0),
        AnimalKind::Firefly => (Fearless, 0.0, 7.0, 0.0, 26.0, 1.0, 12.0),
        AnimalKind::Snail => (Freezes, 22.0, 2.0, 0.0, 16.0, 6.0, 0.0),
        AnimalKind::Butterfly => (RunsAway, 26.0, 18.0, 40.0, 34.0, 2.0, 8.0),
        AnimalKind::Duck => (RunsAway, 40.0, 10.0, 30.0, 44.0, 4.0, 0.0),
        AnimalKind::Woodpecker => (Freezes, 40.0, 0.0, 0.0, 0.0, 1.0, 0.0),
        AnimalKind::Fox => (RunsAway, 64.0, 20.0, 100.0, 60.0, 4.0, 0.0),
        AnimalKind::Owl => (Freezes, 72.0, 0.0, 0.0, 0.0, 1.0, 0.0),
        AnimalKind::Robin => (RunsAway, 34.0, 16.0, 80.0, 36.0, 2.5, 14.0),
        AnimalKind::Ladybird => (RunsAway, 18.0, 4.0, 26.0, 16.0, 3.0, 9.0),
        AnimalKind::Plover => (RunsAway, 48.0, 36.0, 85.0, 44.0, 1.5, 0.0),
        AnimalKind::Gull => (RunsAway, 44.0, 12.0, 85.0, 40.0, 5.0, 18.0),
        AnimalKind::Bee => (Fearless, 0.0, 26.0, 0.0, 30.0, 1.2, 8.0),
        AnimalKind::Fly => (RunsAway, 24.0, 62.0, 90.0, 24.0, 0.6, 7.0),
        AnimalKind::Pigeon => (RunsAway, 40.0, 11.0, 85.0, 34.0, 2.5, 20.0),
        AnimalKind::Crow | AnimalKind::Magpie => (Freezes, 60.0, 0.0, 0.0, 0.0, 4.0, 0.0),
    };
    Habits {
        fright,
        notices,
        walk,
        run,
        roams,
        rests,
        height,
    }
}

/// Одно животное. Место — точка на земле под ним, в пикселях мира.
#[derive(Debug, Clone, PartialEq)]
pub struct Life {
    pub kind: AnimalKind,
    /// Своё число у каждого: по нему выбираются прогулки.
    number: u32,
    home: Vec2,
    pub place: Vec2,
    goal: Option<Vec2>,
    /// Сколько секунд осталось отдыхать.
    rest: f32,
    /// Сколько прогулок уже было.
    walks: i32,
    scared: bool,
    moving: bool,
    /// Пройденный путь: от него зависят кадры ходьбы.
    path: f32,
    age: f32,
    /// Высота верхушки дерева, на которой сидит птица.
    pub top: f32,
    /// На сколько взлетела испуганная птица.
    lift: f32,
    /// Дерево срубили, и птица улетает насовсем.
    leaving: bool,
    pub looks_left: bool,
    /// Одна из восьми сторон, для изометрии.
    pub heading: usize,
}

impl Life {
    pub fn new(kind: AnimalKind, home: Vec2, number: u32) -> Self {
        let mut life = Self {
            kind,
            number,
            home,
            place: home,
            goal: None,
            rest: 0.0,
            walks: 0,
            scared: false,
            moving: false,
            path: 0.0,
            age: 0.0,
            top: 0.0,
            lift: 0.0,
            leaving: false,
            looks_left: false,
            heading: 0,
        };
        // Соседи двигаются не в такт.
        life.age = life.random(0) * 10.0;
        life.rest = life.random(1) * habits(kind).rests;
        life.looks_left = kind != AnimalKind::Woodpecker && life.random(2) < 0.5;
        life.heading = (life.random(4) * HEADINGS as f32) as usize;
        life
    }

    fn random(&self, what: i32) -> f32 {
        chance(self.number, 76, IVec2::new(self.walks, what))
    }

    /// Летает: деревья и вода не мешают.
    pub fn flies(&self) -> bool {
        matches!(
            self.kind,
            AnimalKind::Dragonfly
                | AnimalKind::Firefly
                | AnimalKind::Butterfly
                | AnimalKind::Bee
                | AnimalKind::Fly
        )
    }

    /// Живёт на земле, но от героя взлетает.
    fn takes_off(&self) -> bool {
        matches!(
            self.kind,
            AnimalKind::Robin | AnimalKind::Ladybird | AnimalKind::Gull | AnimalKind::Pigeon
        )
    }

    /// Сидит на верхушке дерева и всегда на виду.
    fn sits_on_top(&self) -> bool {
        matches!(self.kind, AnimalKind::Crow | AnimalKind::Magpie)
    }

    /// Показывается ли животное, если снега лежит `snow`. Зимой остаются только лисы,
    /// а остальные прячутся не все сразу. Пчёлы пропадают вместе с цветами: их раскрыто `flowers`.
    pub fn is_out(&self, snow: f32, flowers: f32) -> bool {
        let patience = chance(self.number, 76, IVec2::new(-1, 0));
        if self.kind == AnimalKind::Bee && flowers <= patience * 0.9 {
            return false;
        }
        self.kind == AnimalKind::Fox || snow < 0.05 + 0.3 * patience
    }

    /// Сидит ли животное на дереве, которое растёт на этом тайле.
    pub fn sits_on(&self, tile: IVec2) -> bool {
        let is_perched = matches!(self.kind, AnimalKind::Woodpecker | AnimalKind::Owl);
        (is_perched || self.sits_on_top()) && tile_at(self.home) == tile
    }

    pub fn leave(&mut self) {
        self.leaving = true;
        self.heading = if self.looks_left { HEADINGS / 2 } else { 0 };
    }

    pub fn is_leaving(&self) -> bool {
        self.leaving
    }

    /// Улетело так далеко, что его больше не видно.
    pub fn is_gone(&self) -> bool {
        self.lift > OUT_OF_SIGHT
    }

    /// `free` отвечает, может ли животное стоять в этой точке.
    pub fn advance(&mut self, seconds: f32, hero: Vec2, free: impl Fn(Vec2) -> bool) {
        if self.leaving {
            let side = if self.looks_left { -1.0 } else { 1.0 };
            self.place.x += side * ESCAPE.x * seconds;
            self.lift += ESCAPE.y * seconds;
            self.age += seconds;
            return;
        }
        self.act(seconds, hero, free);
        if self.takes_off() {
            let wanted = if self.scared && self.moving {
                habits(self.kind).height
            } else {
                0.0
            };
            let step = CLIMB * seconds;
            self.lift += (wanted - self.lift).clamp(-step, step);
        }
    }

    fn act(&mut self, seconds: f32, hero: Vec2, free: impl Fn(Vec2) -> bool) {
        let habits = habits(self.kind);
        self.age += seconds;
        self.moving = false;
        let away = self.place - hero;
        let limit = habits.notices * if self.scared { CALM_DOWN } else { 1.0 };
        let scared = habits.fright != Fright::Fearless && away.length() < limit;
        if scared != self.scared {
            self.scared = scared;
            self.goal = None;
            self.rest = 0.5;
        }
        if self.scared {
            if self.kind == AnimalKind::Owl {
                // Поворачивает голову за героем.
                self.looks_left = away.x > 0.0;
            }
            if self.sits_on_top() {
                self.looks_left = away.x > 0.0;
                self.heading = beasts::heading(-away, self.heading);
            }
            if habits.fright == Fright::RunsAway {
                let way = away.normalize_or(Vec2::X);
                let step = TURNS
                    .iter()
                    .map(|turn| Vec2::from_angle(*turn).rotate(way) * habits.run * seconds)
                    .find(|step| {
                        let next = self.place + *step;
                        free(next) && next.distance(self.home) < LEASH
                    });
                if let Some(step) = step {
                    self.go(step);
                }
            }
            return;
        }
        if self.rest > 0.0 {
            self.rest -= seconds;
            return;
        }
        let goal = *self.goal.get_or_insert_with(|| {
            let shift = Vec2::new(
                chance(self.number, 77, IVec2::new(self.walks, 0)),
                chance(self.number, 77, IVec2::new(self.walks, 1)),
            );
            self.home + (shift * 2.0 - 1.0) * habits.roams
        });
        let left = goal - self.place;
        let step = left.clamp_length_max(habits.walk * seconds);
        let blocked = !free(self.place + step);
        if !blocked {
            self.go(step);
        }
        if blocked || left.length() < 1.0 || habits.walk == 0.0 {
            self.moving = false;
            self.goal = None;
            self.walks += 1;
            self.rest = (0.3 + 0.7 * self.random(3)) * habits.rests;
            if self.sits_on_top() {
                // Оглядывается по сторонам.
                self.looks_left = self.random(2) < 0.5;
                self.heading = (self.random(4) * HEADINGS as f32) as usize;
            }
        }
    }

    fn go(&mut self, step: Vec2) {
        self.moving = true;
        self.place += step;
        self.path += step.length();
        if step.x.abs() > 0.3 * step.y.abs() {
            self.looks_left = step.x < 0.0;
        }
        self.heading = beasts::heading(step, self.heading);
    }

    pub fn pose(&self) -> Pose {
        let turns = |moment: f32| {
            if moment.rem_euclid(2.0) < 1.0 {
                Pose::Step
            } else {
                Pose::SecondStep
            }
        };
        match self.kind {
            // Крылья машут и на месте.
            AnimalKind::Dragonfly | AnimalKind::Bee | AnimalKind::Fly => turns(self.age * 14.0),
            AnimalKind::Butterfly => turns(self.age * if self.moving { 7.0 } else { 2.5 }),
            AnimalKind::Firefly => match self.age.rem_euclid(3.2) {
                ..0.3 | 1.7..2.0 => Pose::SecondStep,
                0.3..0.6 | 1.4..1.7 => Pose::Step,
                0.6..1.4 => Pose::Rest,
                _ => Pose::Alert,
            },
            _ if self.sits_on_top() && self.leaving => turns(self.age * 9.0),
            _ if self.takes_off() => match () {
                () if self.lift > 0.0 => turns(self.age * 9.0),
                () if self.moving && turns(self.path / STRIDE) == Pose::Step => Pose::Alert,
                () => Pose::Rest,
            },
            _ if self.scared && !self.moving => Pose::Alert,
            // Спит и иногда приоткрывает глаза.
            AnimalKind::Owl if self.age.rem_euclid(5.0) < 0.4 => Pose::Step,
            // Дробь из четырёх ударов, потом пауза.
            AnimalKind::Woodpecker => match self.age.rem_euclid(2.4) {
                beat if beat < 0.64 && (beat / 0.08) as i32 % 2 == 0 => Pose::SecondStep,
                _ => Pose::Rest,
            },
            _ if self.moving => turns(self.path / STRIDE),
            AnimalKind::Duck => turns(self.age * 1.2),
            _ => Pose::Rest,
        }
    }

    /// Кадр в круге шага, прыжка или взмаха, для изометрии: он вдвое плавнее, чем `pose`.
    pub fn phase(&self) -> usize {
        let circles = match self.kind {
            AnimalKind::Butterfly => self.age * if self.moving { 3.5 } else { 1.25 },
            AnimalKind::Dragonfly | AnimalKind::Bee | AnimalKind::Fly => self.age * 7.0,
            _ if self.lift > 0.0 => self.age * 4.5,
            // Прыгун вытягивается в воздухе и сжимается, приземляясь.
            _ if habits(self.kind).height > 0.0 => self.path / (4.0 * STRIDE),
            _ => self.path / (2.0 * STRIDE),
        };
        (circles.fract() * PHASES as f32) as usize
    }

    /// На сколько пикселей животное сейчас поднято над своим местом.
    pub fn height(&self) -> f32 {
        let height = habits(self.kind).height;
        if self.flies() {
            // Покачивание треугольной волной.
            let wave = (self.age * 0.8).rem_euclid(2.0) - 1.0;
            return height + (wave.abs() * 5.0).round();
        }
        if self.takes_off() || self.sits_on_top() || self.leaving {
            return self.top + self.lift.round();
        }
        if !self.moving {
            return 0.0;
        }
        let part = (self.path / (4.0 * STRIDE)).fract();
        (height * 4.0 * part * (1.0 - part)).round()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{art::plants::Plant, world::ecology::Dweller};

    const FRAME: f32 = 1.0 / 60.0;
    const FAR: Vec2 = Vec2::splat(10_000.0);
    const ALL: [AnimalKind; 20] = [
        AnimalKind::Squirrel,
        AnimalKind::Hedgehog,
        AnimalKind::Hare,
        AnimalKind::Dragonfly,
        AnimalKind::Firefly,
        AnimalKind::Snail,
        AnimalKind::Butterfly,
        AnimalKind::Duck,
        AnimalKind::Woodpecker,
        AnimalKind::Fox,
        AnimalKind::Owl,
        AnimalKind::Robin,
        AnimalKind::Ladybird,
        AnimalKind::Plover,
        AnimalKind::Gull,
        AnimalKind::Bee,
        AnimalKind::Fly,
        AnimalKind::Pigeon,
        AnimalKind::Crow,
        AnimalKind::Magpie,
    ];

    fn live(life: &mut Life, seconds: f32, hero: Vec2, free: impl Fn(Vec2) -> bool) {
        for _ in 0..(seconds / FRAME) as i32 {
            life.advance(FRAME, hero, &free);
        }
    }

    #[test]
    fn calm_animals_walk_near_home() {
        for (number, kind) in ALL.into_iter().enumerate() {
            let home = Vec2::new(-300.0, 50.0);
            let mut life = Life::new(kind, home, number as u32);
            let roams = habits(kind).roams;
            let mut farthest: f32 = 0.0;
            for _ in 0..60 {
                live(&mut life, 1.0, FAR, |_| true);
                farthest = farthest.max(life.place.distance(home));
            }
            assert!(farthest <= roams * 1.5, "{kind:?}: {farthest}");
            let sits = matches!(
                kind,
                AnimalKind::Woodpecker | AnimalKind::Owl | AnimalKind::Crow | AnimalKind::Magpie
            );
            assert_eq!(farthest > 0.0, !sits, "{kind:?}");
        }
    }

    #[test]
    fn only_foxes_stay_out_in_deep_snow() {
        for kind in ALL {
            for number in 0..20 {
                let life = Life::new(kind, Vec2::ZERO, number);
                assert!(life.is_out(0.0, 1.0), "{kind:?}");
                assert_eq!(life.is_out(0.0, 0.0), kind != AnimalKind::Bee, "{kind:?}");
                assert_eq!(life.is_out(1.0, 1.0), kind == AnimalKind::Fox, "{kind:?}");
            }
        }
    }

    #[test]
    fn crow_sits_on_the_tree_top_looks_at_the_hero_and_leaves_a_felled_tree() {
        let tile = IVec2::new(-2, 3);
        for is_ramon in [false, true] {
            let mut crow = super::super::settle(
                &Dweller {
                    kind: AnimalKind::Crow,
                    tile,
                    tree: Some(Plant::Birch),
                },
                is_ramon,
            );
            let top = crow.height();
            assert!(top > if is_ramon { 80.0 } else { 30.0 }, "{top}");
            let hero = crow.place + Vec2::X * 30.0;
            live(&mut crow, 0.1, hero, |_| true);
            assert_eq!((crow.pose(), crow.heading), (Pose::Alert, 0));
            assert!(crow.sits_on(tile) && crow.height() == top);
            crow.leave();
            live(&mut crow, 0.5, FAR, |_| true);
            assert!(crow.height() > top + 20.0);
            assert!(matches!(crow.pose(), Pose::Step | Pose::SecondStep));
        }
    }

    #[test]
    fn owl_flies_away_from_its_felled_tree() {
        let tile = IVec2::new(-2, 3);
        let owl = Dweller {
            kind: AnimalKind::Owl,
            tile,
            tree: None,
        };
        let mut owl = super::super::settle(&owl, false);
        assert!(owl.sits_on(tile) && !owl.sits_on(tile + IVec2::X));
        owl.leave();
        live(&mut owl, 0.5, FAR, |_| true);
        assert!(owl.height() > 20.0 && !owl.is_gone());
        live(&mut owl, OUT_OF_SIGHT / ESCAPE.y, FAR, |_| true);
        assert!(owl.is_gone());
    }

    #[test]
    fn nobody_steps_into_a_closed_place() {
        // Забор справа и слева от дома.
        let free = |place: Vec2| place.x.abs() < 12.0;
        for kind in ALL {
            let mut life = Life::new(kind, Vec2::ZERO, 5);
            for second in 0..40 {
                let hero = if second % 8 < 4 {
                    FAR
                } else {
                    Vec2::new(-14.0, 3.0)
                };
                live(&mut life, 1.0, hero, free);
                assert!(free(life.place), "{kind:?}: {}", life.place);
            }
        }
    }

    #[test]
    fn hare_runs_from_the_hero_and_calms_down() {
        let mut hare = Life::new(AnimalKind::Hare, Vec2::ZERO, 1);
        let hero = Vec2::new(20.0, 0.0);
        live(&mut hare, 2.0, hero, |_| true);
        assert!(!hare.scared && hare.place.distance(hero) > 56.0);
        // Как бы долго его ни гнали, от дома он далеко не уйдёт.
        for _ in 0..600 {
            let hero = hare.place + Vec2::X * 10.0;
            hare.advance(FRAME, hero, |_| true);
        }
        assert!(hare.place.length() < LEASH);
    }

    #[test]
    fn hare_turns_to_where_it_runs_and_stretches_in_the_air() {
        for (hero, side) in [
            (Vec2::new(-20.0, 0.0), 0),
            (Vec2::new(-20.0, -10.0), 1),
            (Vec2::new(20.0, -10.0), 3),
            (Vec2::new(0.0, 20.0), 6),
        ] {
            let mut hare = Life::new(AnimalKind::Hare, Vec2::ZERO, 1);
            let mut phases = [false; PHASES];
            for _ in 0..25 {
                hare.advance(FRAME, hero, |_| true);
                phases[hare.phase()] = true;
                // Второй кадр — вытянутое тело, он не бывает на земле.
                assert!(hare.phase() != 1 || hare.height() > 2.0);
            }
            assert_eq!((hare.heading, phases), (side, [true; PHASES]), "{hero}");
        }
    }

    #[test]
    fn birds_take_off_from_the_hero_and_land_again() {
        for kind in [
            AnimalKind::Robin,
            AnimalKind::Ladybird,
            AnimalKind::Gull,
            AnimalKind::Pigeon,
        ] {
            let mut bird = Life::new(kind, Vec2::ZERO, 3);
            live(&mut bird, 0.2, Vec2::new(12.0, 0.0), |_| true);
            assert!(bird.height() > 4.0, "{kind:?}");
            assert_ne!(bird.pose(), Pose::Rest, "{kind:?}");
            live(&mut bird, 1.0, FAR, |_| true);
            assert_eq!(bird.height(), 0.0, "{kind:?}");
        }
    }

    #[test]
    fn owl_wakes_up_and_looks_at_the_hero() {
        let mut owl = Life::new(AnimalKind::Owl, Vec2::ZERO, 1);
        for side in [-1.0, 1.0] {
            live(&mut owl, 0.1, Vec2::new(side * 30.0, 0.0), |_| true);
            assert_eq!((owl.pose(), owl.looks_left), (Pose::Alert, side < 0.0));
        }
        live(&mut owl, 0.1, FAR, |_| true);
        assert_ne!(owl.pose(), Pose::Alert);
    }

    #[test]
    fn hedgehog_curls_up_and_opens_again() {
        let mut hedgehog = Life::new(AnimalKind::Hedgehog, Vec2::ZERO, 1);
        live(&mut hedgehog, 1.0, Vec2::new(12.0, 0.0), |_| true);
        assert_eq!(hedgehog.pose(), Pose::Alert);
        live(&mut hedgehog, 1.0, FAR, |_| true);
        assert_ne!(hedgehog.pose(), Pose::Alert);
    }
}
