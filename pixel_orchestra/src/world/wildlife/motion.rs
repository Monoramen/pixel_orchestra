//! Как ведёт себя животное: отдыхает, гуляет у дома, настораживается и спасается от героя.
//! Белка прячется на дереве, пчёлы облетают цветы, голуби летают с крыши на лужайку. Без ECS.

use std::f32::consts::PI;

use bevy::math::{IVec2, Vec2};

use crate::{
    art::{
        animals::{AnimalKind, Pose},
        beasts::{self, HEADINGS, PHASES},
    },
    world::{
        ecology::{Bloom, Roost},
        noise::chance,
        tile_at,
    },
};

/// Дальше от дома, чем столько пикселей, никто не убегает: чанк дома может выгрузиться.
const LEASH: f32 = 220.0;
/// Испуг проходит чуть дальше того места, где начался, чтобы животное не дрожало на границе.
const CALM_DOWN: f32 = 1.5;
/// То же для настороженности.
const LOOK_AWAY: f32 = 1.15;
/// Столько секунд слышно героя после его шага. Кто стоит тихо, того подпускают ближе.
const HEARD: f32 = 0.5;
const QUIET: f32 = 0.6;
/// Столько пикселей проходит животное за один кадр ходьбы.
const STRIDE: f32 = 5.0;
/// Как быстро птица набирает и теряет высоту, в пикселях за секунду.
const CLIMB: f32 = 45.0;
/// С какой скоростью птица улетает насовсем и на какой высоте её уже не видно.
const ESCAPE: Vec2 = Vec2::new(70.0, 110.0);
const OUT_OF_SIGHT: f32 = 320.0;
/// Повороты, которые пробует беглец, если прямо от героя не пройти.
const TURNS: [f32; 7] = [0.0, 0.6, -0.6, 1.2, -1.2, 2.2, -2.2];
/// На столько пикселей вперёд он смотрит, чтобы не забежать в тупик.
const AHEAD: [f32; 3] = [10.0, 22.0, 34.0];
/// Повороты, которыми обходят дерево на прогулке.
const DETOURS: [f32; 5] = [0.0, 0.8, -0.8, 1.5, -1.5];
/// Раз в столько секунд дорогу выбирают заново.
const THINKS: f32 = 0.35;
/// Дольше этого к одной цели не идут.
const PATIENCE: f32 = 9.0;

/// Ствол стоит на непроходимом тайле: так близко к нему белке можно подойти.
const BARK: f32 = 17.0;
/// С какой скоростью белка лезет и на какой доле высоты дерева её скрывают листья.
const SCRAMBLE: f32 = 75.0;
const LEAVES: f32 = 0.6;
/// Сколько секунд она сидит в листве после того, как герой ушёл.
const HIDES: f32 = 3.0;

/// Круг стайки: столько секунд между вылетами и столько из них на крыше.
const ROUND: f32 = 80.0;
const ON_ROOF: f32 = 55.0;
const FLIGHT: f32 = 95.0;
/// Стайка рассаживается по лужайке не теснее и не шире этого.
const FLOCK: Vec2 = Vec2::new(22.0, 11.0);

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
    /// С какого расстояния замирает и следит за героем. Ноль — не следит.
    wary: f32,
    /// С какого расстояния пугается, в пикселях.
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
    let (fright, wary, notices, walk, run, roams, rests, height) = match kind {
        AnimalKind::Squirrel => (RunsAway, 76.0, 48.0, 34.0, 95.0, 44.0, 4.0, 3.0),
        AnimalKind::Hedgehog => (Freezes, 0.0, 30.0, 9.0, 0.0, 36.0, 3.0, 0.0),
        AnimalKind::Hare => (RunsAway, 120.0, 66.0, 30.0, 115.0, 52.0, 6.0, 5.0),
        AnimalKind::Dragonfly => (RunsAway, 0.0, 30.0, 70.0, 90.0, 26.0, 1.8, 9.0),
        AnimalKind::Firefly => (Fearless, 0.0, 0.0, 7.0, 0.0, 26.0, 1.0, 12.0),
        AnimalKind::Snail => (Freezes, 0.0, 22.0, 2.0, 0.0, 16.0, 6.0, 0.0),
        AnimalKind::Butterfly => (RunsAway, 0.0, 24.0, 18.0, 40.0, 34.0, 5.0, 8.0),
        AnimalKind::Duck => (RunsAway, 0.0, 40.0, 10.0, 30.0, 44.0, 4.0, 0.0),
        AnimalKind::Woodpecker => (Freezes, 0.0, 40.0, 0.0, 0.0, 0.0, 1.0, 0.0),
        AnimalKind::Fox => (RunsAway, 140.0, 78.0, 20.0, 105.0, 70.0, 5.0, 0.0),
        AnimalKind::Owl => (Freezes, 0.0, 72.0, 0.0, 0.0, 0.0, 1.0, 0.0),
        AnimalKind::Robin => (RunsAway, 54.0, 34.0, 16.0, 80.0, 36.0, 2.5, 14.0),
        AnimalKind::Ladybird => (RunsAway, 0.0, 18.0, 4.0, 26.0, 16.0, 3.0, 9.0),
        AnimalKind::Plover => (RunsAway, 0.0, 48.0, 36.0, 85.0, 44.0, 1.5, 0.0),
        AnimalKind::Gull => (RunsAway, 0.0, 44.0, 12.0, 85.0, 40.0, 5.0, 18.0),
        AnimalKind::Bee => (Fearless, 0.0, 0.0, 26.0, 0.0, 30.0, 4.0, 7.0),
        AnimalKind::Fly => (RunsAway, 0.0, 24.0, 62.0, 90.0, 24.0, 0.6, 7.0),
        AnimalKind::Pigeon => (RunsAway, 72.0, 50.0, 11.0, 85.0, 30.0, 2.5, 20.0),
        AnimalKind::Crow | AnimalKind::Magpie => (Freezes, 0.0, 60.0, 0.0, 0.0, 0.0, 4.0, 0.0),
    };
    Habits {
        fright,
        wary,
        notices,
        walk,
        run,
        roams,
        rests,
        height,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mood {
    Calm,
    /// Замер и смотрит на героя.
    Wary,
    Scared,
}

/// Дерево, на котором спасается белка.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trunk {
    pub tile: IVec2,
    /// Точка на земле у ствола и высота верхушки.
    pub place: Vec2,
    pub top: f32,
}

/// Перелёт с крыши на лужайку или обратно.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Flight {
    from: Vec2,
    to: Vec2,
    /// Высота в начале и в конце.
    highs: [f32; 2],
    part: f32,
}

/// Что творится вокруг, всё от 0 до 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outdoors {
    /// Сколько снега лежит, сколько цветов раскрыто.
    pub snow: f32,
    pub flowers: f32,
    /// Насколько промокла земля и как сильно идёт дождь.
    pub wet: f32,
    pub rain: f32,
}

impl Default for Outdoors {
    /// Сухой летний день.
    fn default() -> Self {
        Self {
            snow: 0.0,
            flowers: 1.0,
            wet: 0.0,
            rain: 0.0,
        }
    }
}

/// Одно животное. Место — точка на земле под ним, в пикселях мира.
#[derive(Debug, Clone, PartialEq)]
pub struct Life {
    pub kind: AnimalKind,
    /// Своё число у каждого: по нему выбираются прогулки.
    number: u32,
    /// Где поселилось и вокруг чего гуляет сейчас.
    den: Vec2,
    home: Vec2,
    pub place: Vec2,
    goal: Option<Vec2>,
    /// Сколько секунд осталось отдыхать и сколько оно уже идёт к цели.
    rest: f32,
    walked: f32,
    /// Сколько прогулок уже было.
    walks: i32,
    mood: Mood,
    /// Сколько секунд ещё слышно героя и где он был в прошлый раз.
    noise: f32,
    heard: Option<Vec2>,
    /// Насколько беглец отклонился от прямой и когда выберет дорогу заново.
    turn: f32,
    thinks: f32,
    moving: bool,
    /// Пройденный путь: от него зависят кадры ходьбы.
    path: f32,
    age: f32,
    /// Высота верхушки дерева или крыши, на которой сидит птица.
    pub top: f32,
    /// На сколько поднялись испуганная птица, белка на стволе или пчела над цветком.
    lift: f32,
    /// Дерево срубили, и птица улетает насовсем.
    leaving: bool,
    /// Дерево рядом с белкой. Высоко в листве её не видно.
    pub trunk: Option<Trunk>,
    /// Бежит к дереву и не остановится, пока не спрячется.
    seeks_leaves: bool,
    hidden: bool,
    /// Цветы, которые облетает пчела или бабочка, и номер нужного.
    blooms: Vec<Bloom>,
    bloom: usize,
    /// Место голубя на крыше, его перелёт и круг, в котором лужайка уже не безопасна.
    roost: Option<Roost>,
    flight: Option<Flight>,
    clock: f32,
    spooked: i32,
    /// Какая влага нужна стрекозе.
    pub thirst: f32,
    pub looks_left: bool,
    /// Одна из восьми сторон, для изометрии.
    pub heading: usize,
}

impl Life {
    pub fn new(kind: AnimalKind, home: Vec2, number: u32) -> Self {
        let mut life = Self {
            kind,
            number,
            den: home,
            home,
            place: home,
            goal: None,
            rest: 0.0,
            walked: 0.0,
            walks: 0,
            mood: Mood::Calm,
            noise: HEARD,
            heard: None,
            turn: 0.0,
            thinks: 0.0,
            moving: false,
            path: 0.0,
            age: 0.0,
            top: 0.0,
            lift: 0.0,
            leaving: false,
            trunk: None,
            seeks_leaves: false,
            hidden: false,
            blooms: Vec::new(),
            bloom: 0,
            roost: None,
            flight: None,
            clock: 0.0,
            spooked: -1,
            thirst: 0.0,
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

    /// Сажает голубя на крышу. Стайка живёт по одним часам, каждый чуть отстаёт от соседа.
    pub fn settle_on(&mut self, roost: Roost) {
        self.clock = chance(roost.flock, 76, IVec2::NEG_ONE) * ROUND + ROUND - self.random(5) * 1.5;
        self.top = roost.top;
        self.roost = Some(roost);
    }

    /// Даёт пчеле или бабочке цветы, и дальше она летает между ними.
    pub fn feed_on(&mut self, blooms: Vec<Bloom>) {
        if let Some(bloom) = blooms.first() {
            self.lift = bloom.high + habits(self.kind).height;
        }
        self.blooms = blooms;
    }

    #[cfg(test)]
    pub fn has_flowers(&self) -> bool {
        !self.blooms.is_empty()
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
    pub fn sits_on_top(&self) -> bool {
        matches!(self.kind, AnimalKind::Crow | AnimalKind::Magpie)
    }

    /// Лезет по стволу или сидит на нём.
    pub fn climbs(&self) -> bool {
        self.trunk.is_some() && self.lift > 0.0
    }

    /// Показывается ли животное. Зимой остаются только лисы, остальные прячутся не все сразу.
    pub fn is_out(&self, outdoors: &Outdoors) -> bool {
        let Outdoors {
            snow,
            flowers,
            wet,
            rain,
        } = *outdoors;
        let patience = chance(self.number, 76, IVec2::new(-1, 0));
        let is_ready = match self.kind {
            // Без цветов и пчёлам, и бабочкам здесь делать нечего.
            AnimalKind::Bee | AnimalKind::Butterfly => flowers > patience * 0.9,
            // Немного улиток сидит в траве всегда, остальные ждут дождя.
            AnimalKind::Snail => patience < 0.2 || wet > 0.1 + 0.6 * patience,
            AnimalKind::Dragonfly => wet >= self.thirst,
            _ => true,
        };
        // Дождь прибивает мелочь к земле, она пережидает его под листьями.
        let is_dry = !self.flies() || rain < 0.1 + 0.3 * patience;
        let is_warm = self.kind == AnimalKind::Fox || snow < 0.05 + 0.3 * patience;
        is_ready && is_dry && is_warm && !self.hidden
    }

    /// Сидит ли животное на дереве, которое растёт на этом тайле.
    pub fn sits_on(&self, tile: IVec2) -> bool {
        let is_perched = matches!(self.kind, AnimalKind::Woodpecker | AnimalKind::Owl);
        (is_perched || self.sits_on_top()) && tile_at(self.den) == tile
    }

    /// Дерево срубили: белка спрыгивает, птица улетает насовсем.
    pub fn lose_tree(&mut self, tile: IVec2) {
        if self.sits_on(tile) {
            self.leaving = true;
            self.heading = if self.looks_left { HEADINGS / 2 } else { 0 };
        }
        if self.trunk.is_some_and(|trunk| trunk.tile == tile) {
            self.trunk = None;
            self.seeks_leaves = false;
            self.hidden = false;
            self.lift = 0.0;
        }
    }

    pub fn is_leaving(&self) -> bool {
        self.leaving
    }

    /// Улетело так далеко, что его больше не видно.
    pub fn is_gone(&self) -> bool {
        self.lift > OUT_OF_SIGHT
    }

    /// `free` отвечает, может ли животное стоять в этой точке, `rain` — идёт ли дождь, от 0 до 1.
    pub fn advance(&mut self, seconds: f32, hero: Vec2, rain: f32, free: impl Fn(Vec2) -> bool) {
        self.age += seconds;
        self.moving = false;
        if self.leaving {
            let side = if self.looks_left { -1.0 } else { 1.0 };
            self.place.x += side * ESCAPE.x * seconds;
            self.lift += ESCAPE.y * seconds;
            return;
        }
        self.look_out(seconds, hero);
        if let Some(roost) = self.roost
            && self.keep_to_flock(seconds, roost, rain, &free)
        {
            return;
        }
        if !self.blooms.is_empty() {
            self.forage(seconds, hero);
            return;
        }
        // К стволу белка подходит вплотную, хотя тайл под ним занят.
        let trunk = self.trunk;
        let free = |place: Vec2| {
            free(place) || trunk.is_some_and(|trunk| trunk.place.distance(place) < BARK)
        };
        if self.mood != Mood::Scared && self.seeks_leaves && self.climb_up(seconds, hero, free) {
            return;
        }
        match self.mood {
            Mood::Scared => self.escape(seconds, hero, free),
            _ if self.climbs() => self.climb_down(seconds),
            Mood::Wary => self.face(hero),
            Mood::Calm => self.stroll(seconds, free),
        }
        if self.takes_off() {
            let wanted = if self.mood == Mood::Scared && self.moving {
                habits(self.kind).height
            } else {
                0.0
            };
            self.rise(wanted, CLIMB * seconds);
        }
    }

    fn rise(&mut self, wanted: f32, step: f32) {
        self.lift += (wanted - self.lift).clamp(-step, step);
    }

    /// Далеко ли герой и слышно ли его. Кто стоит на месте, того боятся меньше.
    fn look_out(&mut self, seconds: f32, hero: Vec2) {
        let has_moved = self.heard.is_some_and(|heard| heard != hero);
        self.heard = Some(hero);
        self.noise = if has_moved {
            HEARD
        } else {
            (self.noise - seconds).max(0.0)
        };
        let habits = habits(self.kind);
        let loud = if self.noise > 0.0 { 1.0 } else { QUIET };
        let far = self.place.distance(hero);
        let is_scared = self.mood == Mood::Scared;
        let near = habits.notices * loud * if is_scared { CALM_DOWN } else { 1.0 };
        let is_wary = self.mood == Mood::Wary;
        let sees = habits.wary * loud * if is_wary { LOOK_AWAY } else { 1.0 };
        let mood = match habits.fright {
            Fright::Fearless => Mood::Calm,
            _ if far < near => Mood::Scared,
            _ if far < sees => Mood::Wary,
            _ => Mood::Calm,
        };
        if mood != self.mood {
            self.mood = mood;
            self.goal = None;
            self.rest = 0.5;
            self.thinks = 0.0;
            self.turn = 0.0;
        }
    }

    /// Поворачивается к герою.
    fn face(&mut self, hero: Vec2) {
        let way = hero - self.place;
        if way.x != 0.0 {
            self.looks_left = way.x < 0.0;
        }
        self.heading = beasts::heading(way, self.heading);
    }

    fn escape(&mut self, seconds: f32, hero: Vec2, free: impl Fn(Vec2) -> bool) {
        let habits = habits(self.kind);
        if self.kind == AnimalKind::Owl || self.sits_on_top() {
            // Дятел занят стволом, а остальные поворачивают голову за героем.
            self.face(hero);
        }
        if habits.fright != Fright::RunsAway || self.climb_up(seconds, hero, &free) {
            return;
        }
        let mut way = (self.place - hero).normalize_or(Vec2::X);
        if self.kind == AnimalKind::Hare {
            // Петляет.
            let side = if (self.age * 2.2) as i32 % 2 == 0 {
                0.35
            } else {
                -0.35
            };
            way = Vec2::from_angle(side).rotate(way);
        }
        let to = |turn: f32| Vec2::from_angle(turn).rotate(way);
        let is_open = |turn: f32, far: f32| {
            let next = self.place + to(turn) * far;
            free(next) && next.distance(self.den) < LEASH
        };
        let step = habits.run * seconds;
        self.thinks -= seconds;
        if self.thinks <= 0.0 || !is_open(self.turn, step) {
            // Лучше та сторона, где дальше свободно, а из равных — та, что прямее от героя.
            let room = |turn: &f32| {
                let ahead = std::iter::once(step).chain(AHEAD);
                ahead.take_while(|far| is_open(*turn, *far)).count()
            };
            let mut best = (0, 0.0);
            for turn in TURNS {
                let room = room(&turn);
                if room > best.0 {
                    best = (room, turn);
                }
            }
            self.thinks = THINKS;
            if best.0 == 0 {
                return;
            }
            self.turn = best.1;
        }
        let step = Vec2::from_angle(self.turn).rotate(way) * step;
        self.go(step);
    }

    /// Белка бежит к стволу и прячется в листве. `false` — дерева нет или герой ближе к нему.
    fn climb_up(&mut self, seconds: f32, hero: Vec2, free: impl Fn(Vec2) -> bool) -> bool {
        self.seeks_leaves = false;
        let Some(trunk) = self.trunk else {
            return false;
        };
        let left = trunk.place - self.place;
        if left.length() < 1.5 {
            self.place = trunk.place;
            self.heading = HEADINGS / 4;
            self.rest = HIDES;
            let leaves = trunk.top * LEAVES;
            self.hidden = self.lift >= leaves;
            self.seeks_leaves = !self.hidden;
            if !self.hidden {
                self.lift = (self.lift + SCRAMBLE * seconds).min(leaves);
                self.path += SCRAMBLE * seconds;
                self.moving = true;
            }
            return true;
        }
        let step = left.clamp_length_max(habits(self.kind).run * seconds);
        let is_cut_off = trunk.place.distance(hero) < left.length();
        if is_cut_off || !free(self.place + step) {
            return false;
        }
        self.go(step);
        self.seeks_leaves = true;
        true
    }

    fn climb_down(&mut self, seconds: f32) {
        self.rest -= seconds;
        if self.rest > 0.0 {
            return;
        }
        self.hidden = false;
        self.lift = (self.lift - SCRAMBLE * 0.5 * seconds).max(0.0);
        self.path += SCRAMBLE * 0.5 * seconds;
        self.heading = HEADINGS * 3 / 4;
        self.moving = true;
    }

    /// Отдыхает и гуляет у дома, обходя преграды.
    fn stroll(&mut self, seconds: f32, free: impl Fn(Vec2) -> bool) {
        let habits = habits(self.kind);
        if self.rest > 0.0 {
            self.rest -= seconds;
            return;
        }
        if self.goal.is_none() {
            // Туда, где стоять нельзя, не собирается.
            let spots = (0..4).map(|index| {
                let part = |axis| chance(self.number, 77, IVec2::new(self.walks, index * 2 + axis));
                self.home + (Vec2::new(part(0), part(1)) * 2.0 - 1.0) * habits.roams
            });
            self.goal = spots.into_iter().find(|spot| free(*spot));
            self.walked = 0.0;
        }
        let goal = self.goal.unwrap_or(self.place);
        self.walked += seconds;
        let left = goal - self.place;
        let step = left.clamp_length_max(habits.walk * seconds);
        let detour = DETOURS
            .iter()
            .map(|turn| Vec2::from_angle(*turn).rotate(step))
            .find(|step| free(self.place + *step));
        let has_come = left.length() < 1.0 || habits.walk == 0.0;
        if let Some(step) = detour.filter(|_| !has_come) {
            self.go(step);
        }
        if has_come || detour.is_none() || self.walked > PATIENCE {
            if !has_come && self.place.distance(self.home) > habits.roams * 1.5 {
                // Убежал так далеко, что домой не пройти: остаётся здесь.
                self.home = self.place;
            }
            self.moving = false;
            self.goal = None;
            self.walks += 1;
            self.rest = (0.3 + 0.7 * self.random(3)) * habits.rests;
            if self.sits_on_top() {
                self.look_around();
            }
        }
    }

    fn look_around(&mut self) {
        self.looks_left = self.random(2) < 0.5;
        self.heading = (self.random(4) * HEADINGS as f32) as usize;
    }

    /// Перелетает с цветка на цветок и подолгу сидит на каждом.
    fn forage(&mut self, seconds: f32, hero: Vec2) {
        let habits = habits(self.kind);
        let bloom = self.blooms[self.bloom];
        if self.mood == Mood::Scared {
            let way = (self.place - hero).normalize_or(Vec2::X);
            if self.place.distance(self.den) < LEASH {
                self.go(way * habits.run * seconds);
            }
            self.rise(bloom.high + 2.0 * habits.height, CLIMB * seconds);
            self.next_bloom();
            return;
        }
        let left = bloom.place - self.place;
        if left.length() > 0.5 {
            // Облетает цветы дугой, а у самого цветка тормозит и снижается.
            let sway = (self.age * 3.0).sin() * 0.7 * (left.length() / 30.0).min(1.0);
            let speed = habits.walk * (0.35 + left.length() / 20.0).min(1.0);
            let step = left.clamp_length_max(speed * seconds);
            self.go(Vec2::from_angle(sway).rotate(step));
            let above = (left.length() / 16.0).min(1.0) * habits.height;
            self.rise(bloom.high + above, CLIMB * seconds);
            self.rest = (0.4 + 0.6 * self.random(3)) * habits.rests;
            return;
        }
        self.rise(bloom.high, CLIMB * seconds);
        self.rest -= seconds;
        // Ползает по соцветию.
        let is_turn = (self.age * 1.3) as i32 != ((self.age - seconds) * 1.3) as i32;
        if self.kind == AnimalKind::Bee && is_turn {
            self.heading = (self.heading + 1) % HEADINGS;
        }
        if self.rest <= 0.0 {
            self.next_bloom();
        }
    }

    /// Следующий цветок — один из ближних, но не тот же самый.
    fn next_bloom(&mut self) {
        self.walks += 1;
        let mut near: Vec<_> = (0..self.blooms.len()).collect();
        near.retain(|index| *index != self.bloom);
        let far = |index: &usize| self.blooms[*index].place.distance(self.place);
        near.sort_by(|a, b| far(a).total_cmp(&far(b)));
        near.truncate(3);
        if let Some(next) = near.get((self.random(6) * near.len() as f32) as usize) {
            self.bloom = *next;
        }
    }

    /// Сидит ли сейчас на цветке.
    fn feeds(&self) -> bool {
        let bloom = self.blooms.get(self.bloom);
        bloom.is_some_and(|bloom| self.place.distance(bloom.place) < 1.0 && self.lift <= bloom.high)
    }

    /// Голубь на крыше и в перелёте. `false` — он на лужайке и живёт там сам.
    fn keep_to_flock(
        &mut self,
        seconds: f32,
        roost: Roost,
        rain: f32,
        free: impl Fn(Vec2) -> bool,
    ) -> bool {
        self.clock += seconds;
        if let Some(mut flight) = self.flight {
            let far = flight.from.distance(flight.to) + (flight.highs[0] - flight.highs[1]).abs();
            flight.part += FLIGHT * seconds / far.max(1.0);
            let part = flight.part.min(1.0);
            let eased = part * part * (3.0 - 2.0 * part);
            self.place = flight.from.lerp(flight.to, eased);
            let [low, high] = flight.highs;
            // Чуть выше нуля и на земле: пока летит, крылья не складывает.
            self.lift = (low + (high - low) * eased + (part * PI).sin() * 14.0).max(0.1);
            self.moving = true;
            self.flight = Some(flight);
            if part == 1.0 {
                self.flight = None;
                (self.top, self.lift) = (high, 0.0);
                (self.home, self.den) = (self.place, self.place);
                self.rest = 1.0;
                self.goal = None;
            }
            return true;
        }
        let round = (self.clock / ROUND) as i32;
        let is_day_out = self.clock % ROUND > ON_ROOF && rain < 0.1 && self.spooked != round;
        let is_on_roof = self.top > 0.0;
        if is_on_roof {
            let scatter = Vec2::new(self.random(7), self.random(8)) * 2.0 - 1.0;
            let spot = roost.lawn.map(|lawn| lawn + scatter * FLOCK);
            if let Some(spot) = spot.filter(|spot| is_day_out && free(*spot)) {
                self.take_wing(spot, 0.0);
                return true;
            }
            self.rest -= seconds;
            if self.rest <= 0.0 {
                self.walks += 1;
                self.rest = (0.5 + self.random(3)) * habits(self.kind).rests;
                self.look_around();
            }
            return true;
        }
        if self.mood == Mood::Scared {
            // До следующего круга на лужайку не вернётся.
            self.spooked = round;
        }
        if !is_day_out || self.mood == Mood::Scared {
            self.take_wing(roost.place, roost.top);
            return true;
        }
        false
    }

    fn take_wing(&mut self, to: Vec2, high: f32) {
        self.flight = Some(Flight {
            from: self.place,
            to,
            highs: [self.top, high],
            part: 0.0,
        });
        // Высота переходит в подъём: в первый миг голубь всё ещё там, где сидел.
        self.lift = self.top.max(0.1);
        self.top = 0.0;
        self.looks_left = to.x < self.place.x;
        self.heading = beasts::heading(to - self.place, self.heading);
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
            // На цветке пчела складывает крылья, а бабочка медленно ими поводит.
            AnimalKind::Bee if self.feeds() => Pose::Rest,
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
                // На крыше иногда вытягивает шею.
                () if self.top > 0.0 => match (self.age * 0.3).fract() < 0.2 {
                    true => Pose::Alert,
                    false => Pose::Rest,
                },
                () if self.mood == Mood::Wary => Pose::Alert,
                () if self.moving && turns(self.path / STRIDE) == Pose::Step => Pose::Alert,
                () => Pose::Rest,
            },
            _ if self.climbs() => turns(self.path / STRIDE),
            _ if self.mood != Mood::Calm && !self.moving => Pose::Alert,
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
            _ if self.climbs() => self.path / (2.0 * STRIDE),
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
            let wave = ((self.age * 0.8).rem_euclid(2.0) - 1.0).abs() * 5.0;
            let Some(bloom) = self.blooms.get(self.bloom) else {
                return height + wave.round();
            };
            // Чем ниже к цветку, тем оно слабее.
            let above = ((self.lift - bloom.high) / height).clamp(0.0, 1.0);
            return (self.lift + wave * above).round();
        }
        let is_bird = self.takes_off() || self.sits_on_top();
        if is_bird || self.leaving || self.climbs() {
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
    use crate::{
        art::plants::Plant,
        world::{ecology::Dweller, wildlife::settle},
    };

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
            life.advance(FRAME, hero, 0.0, &free);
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
    fn everyone_has_their_own_weather() {
        let summer = Outdoors::default();
        let out = |kind, outdoors: Outdoors| {
            let lives = (0..50).map(|number| Life::new(kind, Vec2::ZERO, number));
            lives.filter(|life| life.is_out(&outdoors)).count()
        };
        for kind in ALL {
            let is_snail = kind == AnimalKind::Snail;
            assert_eq!(out(kind, summer) == 50, !is_snail, "{kind:?}");
            let snow = 1.0;
            let in_snow = out(kind, Outdoors { snow, ..summer });
            assert_eq!(
                in_snow,
                50 * usize::from(kind == AnimalKind::Fox),
                "{kind:?}"
            );
            let flowers = 0.0;
            let feeds = matches!(kind, AnimalKind::Bee | AnimalKind::Butterfly);
            let without = out(kind, Outdoors { flowers, ..summer });
            assert_eq!(without == 0, feeds, "{kind:?}");
            // В ливень прячутся все, кто летает.
            let (wet, rain) = (1.0, 1.0);
            let in_rain = out(
                kind,
                Outdoors {
                    wet,
                    rain,
                    ..summer
                },
            );
            let flies = Life::new(kind, Vec2::ZERO, 0).flies();
            assert_eq!(in_rain, if flies { 0 } else { 50 }, "{kind:?}");
        }
        // Без дождя в траве всего несколько улиток.
        assert!((1..20).contains(&out(AnimalKind::Snail, summer)));
    }

    #[test]
    fn dragonfly_waits_for_its_puddle() {
        let mut dragonfly = Life::new(AnimalKind::Dragonfly, Vec2::ZERO, 1);
        dragonfly.thirst = 0.4;
        let is_out = |wet| {
            dragonfly.is_out(&Outdoors {
                wet,
                ..Outdoors::default()
            })
        };
        assert!(!is_out(0.0) && is_out(0.5));
    }

    fn on_tree(kind: AnimalKind, tile: IVec2, tree: IVec2) -> Dweller {
        Dweller {
            tree: Some((tree, Plant::Birch)),
            ..Dweller::new(kind, tile)
        }
    }

    #[test]
    fn crow_sits_on_the_tree_top_looks_at_the_hero_and_leaves_a_felled_tree() {
        let tile = IVec2::new(-2, 3);
        for is_ramon in [false, true] {
            let mut crow = settle(&on_tree(AnimalKind::Crow, tile, tile), is_ramon);
            let top = crow.height();
            assert!(top > if is_ramon { 80.0 } else { 30.0 }, "{top}");
            let hero = crow.place + Vec2::X * 30.0;
            live(&mut crow, 0.1, hero, |_| true);
            assert_eq!((crow.pose(), crow.heading), (Pose::Alert, 0));
            assert!(crow.sits_on(tile) && crow.height() == top);
            crow.lose_tree(tile);
            live(&mut crow, 0.5, FAR, |_| true);
            assert!(crow.height() > top + 20.0);
            assert!(matches!(crow.pose(), Pose::Step | Pose::SecondStep));
        }
    }

    #[test]
    fn squirrel_hides_in_the_leaves_and_comes_back() {
        let tree = IVec2::new(3, 0);
        let mut squirrel = settle(&on_tree(AnimalKind::Squirrel, IVec2::ZERO, tree), true);
        let trunk = squirrel.trunk.unwrap();
        // Тайл под стволом занят.
        let free = |place: Vec2| tile_at(place) != tree;
        let hero = squirrel.place - Vec2::X * 15.0;
        live(&mut squirrel, 3.0, hero, free);
        assert_eq!(squirrel.place, trunk.place);
        assert!(squirrel.height() > 50.0 && !squirrel.is_out(&Outdoors::default()));
        live(&mut squirrel, 1.0, FAR, free);
        assert!(squirrel.hidden, "рано спускаться");
        live(&mut squirrel, 20.0, FAR, free);
        assert!(squirrel.is_out(&Outdoors::default()) && !squirrel.climbs());
        // Без дерева она просто убегает.
        squirrel.lose_tree(tree);
        let hero = squirrel.place - Vec2::X * 15.0;
        live(&mut squirrel, 1.0, hero, |_| true);
        assert_eq!(squirrel.lift, 0.0);
    }

    #[test]
    fn bees_and_butterflies_go_from_flower_to_flower() {
        let blooms: Vec<_> = (0..5)
            .map(|index| Bloom {
                place: Vec2::new(index as f32 * 18.0, (index % 2) as f32 * 9.0),
                high: 11.0,
            })
            .collect();
        for kind in [AnimalKind::Bee, AnimalKind::Butterfly] {
            let mut insect = Life::new(kind, Vec2::new(-20.0, 5.0), 4);
            insect.feed_on(blooms.clone());
            let (mut visited, mut fed, mut highest) = (vec![0; 5], 0, 0.0_f32);
            for _ in 0..60 * 120 {
                insect.advance(FRAME, FAR, 0.0, |_| true);
                highest = highest.max(insect.height());
                if insect.feeds() {
                    // Сидит на соцветии, а не висит над ним.
                    assert_eq!(insect.height(), 11.0);
                    visited[insect.bloom] += 1;
                    fed += 1;
                }
            }
            let seen = visited.iter().filter(|frames| **frames > 0).count();
            assert!(seen >= 4, "{kind:?}: {visited:?}");
            assert!((60 * 30..60 * 110).contains(&fed), "{kind:?}: {fed}");
            assert!(highest > 15.0, "{kind:?}: {highest}");
        }
    }

    fn pigeon(number: u32) -> Life {
        let mut pigeon = Life::new(AnimalKind::Pigeon, Vec2::ZERO, number);
        pigeon.settle_on(Roost {
            place: Vec2::new(number as f32 * 12.0, 0.0),
            top: 60.0,
            lawn: Some(Vec2::new(20.0, -120.0)),
            flock: 7,
        });
        pigeon
    }

    #[test]
    fn pigeons_fly_down_to_the_lawn_together_and_home_from_the_hero() {
        let mut flock: Vec<_> = (0..4).map(pigeon).collect();
        let is_down = |pigeon: &Life| pigeon.flight.is_none() && pigeon.top == 0.0;
        let (mut on_lawn, mut apart) = (0, 0);
        for _ in 0..60 * ROUND as i32 {
            for pigeon in &mut flock {
                pigeon.advance(FRAME, FAR, 0.0, |_| true);
                // Летит с раскрытыми крыльями и без рывков вниз под землю.
                assert!(pigeon.height() >= 0.0);
                assert!(pigeon.flight.is_none() || pigeon.pose() != Pose::Rest);
            }
            match flock.iter().filter(|pigeon| is_down(pigeon)).count() {
                0 => {}
                4 => on_lawn += 1,
                _ => apart += 1,
            }
        }
        // Чаще они на крыше, а срываются почти разом.
        assert!((60 * 12..60 * 30).contains(&on_lawn), "{on_lawn}");
        assert!(apart < 60 * 8, "{apart}");

        while !flock.iter().all(is_down) {
            for pigeon in &mut flock {
                pigeon.advance(FRAME, FAR, 0.0, |_| true);
            }
        }
        for pigeon in &mut flock {
            let hero = pigeon.place + Vec2::X * 10.0;
            live(pigeon, 6.0, hero, |_| true);
            assert_eq!(pigeon.height(), 60.0, "вернулся на крышу");
            live(pigeon, 4.0, FAR, |_| true);
            assert_eq!(pigeon.height(), 60.0, "и сразу обратно не летит");
        }
    }

    #[test]
    fn pigeons_sit_out_the_rain_on_the_roof() {
        let mut pigeon = pigeon(1);
        for _ in 0..60 * ROUND as i32 {
            pigeon.advance(FRAME, FAR, 1.0, |_| true);
            assert_eq!(pigeon.height(), 60.0);
        }
    }

    #[test]
    fn hare_watches_first_and_lets_a_quiet_hero_closer() {
        let hero = Vec2::new(90.0, 0.0);
        // Герой ходит на месте: его слышно.
        let step = |frame: i32| hero + Vec2::Y * (frame % 2) as f32;
        let mut hare = Life::new(AnimalKind::Hare, Vec2::ZERO, 1);
        for frame in 0..60 {
            hare.advance(FRAME, step(frame), 0.0, |_| true);
        }
        assert_eq!((hare.mood, hare.pose()), (Mood::Wary, Pose::Alert));
        assert_eq!((hare.place, hare.heading), (Vec2::ZERO, 0));
        // Герой замер, и заяц успокоился.
        live(&mut hare, 2.0, hero, |_| true);
        assert_eq!(hare.mood, Mood::Calm);
    }

    /// Слева улица: заяц сворачивает, а не выбегает на неё.
    #[test]
    fn runaway_turns_before_the_street() {
        let free = |place: Vec2| place.x > -30.0;
        for number in 0..20 {
            let mut hare = Life::new(AnimalKind::Hare, Vec2::ZERO, number);
            let mut hero = Vec2::new(30.0, 0.0);
            for _ in 0..90 {
                hare.advance(FRAME, hero, 0.0, free);
                hero += (hare.place - hero).normalize_or_zero();
                assert!(free(hare.place));
            }
            assert!(hare.place.y.abs() > 50.0, "{}", hare.place);
        }
    }

    #[test]
    fn owl_flies_away_from_its_felled_tree() {
        let tile = IVec2::new(-2, 3);
        let mut owl = settle(&Dweller::new(AnimalKind::Owl, tile), false);
        assert!(owl.sits_on(tile) && !owl.sits_on(tile + IVec2::X));
        owl.lose_tree(tile);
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
        assert!(hare.mood != Mood::Scared && hare.place.distance(hero) > 50.0);
        // Как бы долго его ни гнали, от дома он далеко не уйдёт.
        for _ in 0..600 {
            let hero = hare.place + Vec2::X * 10.0;
            hare.advance(FRAME, hero, 0.0, |_| true);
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
                hare.advance(FRAME, hero, 0.0, |_| true);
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
