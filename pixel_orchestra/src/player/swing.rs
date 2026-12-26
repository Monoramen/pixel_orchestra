//! Удар топором: замах, удар, лезвие на миг застревает, возврат. Без ECS.

use bevy::math::Vec3;

const WINDUP: f32 = 0.17;
const STRIKE: f32 = 0.07;
const STUCK: f32 = 0.07;
const RECOVER: f32 = 0.16;
/// В этот момент лезвие входит в дерево.
const HIT: f32 = WINDUP + STRIKE;
/// К этому моменту герой снова готов бить.
const READY: f32 = HIT + STUCK + RECOVER;
/// После удара топор ещё немного остаётся в руке и только потом убирается.
const CARRY: f32 = 0.9;
const PUT_AWAY: f32 = 0.12;
/// Сколько секунд за лезвием тянется светлый след.
const TRAIL: f32 = 0.05;

/// Как герой держит топор.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grip {
    /// Ведущая кисть относительно груди: вперёд, в сторону своего плеча, вверх.
    pub hand: Vec3,
    /// Поворот топора в радианах: 0 — вперёд, больше — вверх и за плечо.
    pub angle: f32,
    /// Насколько руки заняты топором, от 0 до 1.
    pub hold: f32,
    /// Наклон корпуса вперёд в пикселях и поворот плеч от ведущего плеча в радианах.
    pub lean: f32,
    pub twist: f32,
    /// 0 — топор убран, 1 — вынут.
    pub size: f32,
}

const AWAY: Grip = Grip {
    hand: Vec3::new(3.0, 2.5, -4.0),
    angle: 1.1,
    hold: 0.0,
    lean: 0.0,
    twist: 0.0,
    size: 0.0,
};
const RAISED: Grip = Grip {
    hand: Vec3::new(0.5, 4.0, 3.0),
    angle: 2.0,
    hold: 1.0,
    lean: -1.2,
    twist: -0.6,
    size: 1.0,
};
const STRUCK: Grip = Grip {
    hand: Vec3::new(5.5, 0.0, -2.5),
    angle: -0.15,
    hold: 1.0,
    lean: 2.4,
    twist: 0.35,
    size: 1.0,
};
const CARRIED: Grip = Grip { size: 1.0, ..AWAY };

impl Grip {
    fn mix(self, to: Self, part: f32) -> Self {
        let mix = |from: f32, to: f32| from + (to - from) * part;
        Self {
            hand: self.hand.lerp(to.hand, part),
            angle: mix(self.angle, to.angle),
            hold: mix(self.hold, to.hold),
            lean: mix(self.lean, to.lean),
            twist: mix(self.twist, to.twist),
            size: mix(self.size, to.size),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Swing {
    /// Сколько секунд идёт удар. `None` — топор убран.
    age: Option<f32>,
    /// Из какого положения начат замах.
    from: Grip,
    /// Кнопку нажали ещё раз, не дождавшись конца удара.
    again: bool,
    has_struck: bool,
}

impl Default for Swing {
    fn default() -> Self {
        Self {
            age: None,
            from: AWAY,
            again: false,
            has_struck: false,
        }
    }
}

impl Swing {
    /// Начинает удар, а если он уже идёт, запоминает ещё один.
    pub fn start(&mut self) {
        if self.is_busy() {
            self.again = true;
        } else {
            self.restart();
        }
    }

    fn restart(&mut self) {
        self.from = self.grip();
        self.age = Some(0.0);
        self.again = false;
    }

    pub fn advance(&mut self, seconds: f32) {
        self.has_struck = false;
        let Some(age) = self.age else {
            return;
        };
        let next = age + seconds;
        self.has_struck = age < HIT && next >= HIT;
        self.age = (next < READY + CARRY).then_some(next);
        if self.again && next >= HIT + STUCK + RECOVER / 2.0 {
            self.restart();
        }
    }

    /// Вошло ли лезвие в дерево за последний кадр.
    pub fn has_struck(&self) -> bool {
        self.has_struck
    }

    pub fn is_busy(&self) -> bool {
        self.age.is_some_and(|age| age < READY)
    }

    /// Держит ли удар героя на месте: до касания и пока лезвие застряло.
    pub fn is_planted(&self) -> bool {
        self.age.is_some_and(|age| age < HIT + STUCK)
    }

    pub fn grip(&self) -> Grip {
        self.age.map_or(AWAY, |age| self.at(age))
    }

    fn at(&self, age: f32) -> Grip {
        let part = |from: f32, long: f32| ((age - from) / long).clamp(0.0, 1.0);
        let smooth = |part: f32| part * part * (3.0 - 2.0 * part);
        match age {
            age if age < WINDUP => self.from.mix(RAISED, smooth(part(0.0, WINDUP))),
            // Топор разгоняется до самого касания.
            age if age < HIT => RAISED.mix(STRUCK, part(WINDUP, STRIKE).powi(2)),
            age if age < HIT + STUCK => STRUCK,
            age if age < READY => STRUCK.mix(CARRIED, smooth(part(HIT + STUCK, RECOVER))),
            _ => CARRIED.mix(AWAY, part(READY + CARRY - PUT_AWAY, PUT_AWAY)),
        }
    }

    /// Прежние положения топора в этом взмахе, от нынешнего к старым, пока след виден.
    pub fn trail<const N: usize>(&self) -> Option<[Grip; N]> {
        let age = self.age?;
        (WINDUP..HIT + TRAIL).contains(&age).then(|| {
            std::array::from_fn(|index| {
                let back = TRAIL * index as f32 / (N - 1) as f32;
                self.at((age - back).max(WINDUP))
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_press_strikes_once_at_any_frame_rate() {
        for rate in [20.0, 60.0, 144.0] {
            let mut swing = Swing::default();
            let mut hits = 0;
            swing.start();
            for frame in 0..(rate * 3.0) as i32 {
                // Второе нажатие посреди первого удара.
                if frame == (rate * 0.1) as i32 {
                    swing.start();
                    swing.start();
                }
                swing.advance(1.0 / rate);
                hits += i32::from(swing.has_struck());
            }
            assert_eq!(hits, 2, "{rate}");
            assert_eq!(swing.grip(), AWAY);
            assert!(!swing.is_busy() && !swing.is_planted());
        }
    }

    #[test]
    fn only_the_strike_itself_is_fast() {
        let mut swing = Swing::default();
        swing.start();
        swing.start();
        let mut old = swing.grip();
        for _ in 0..240 {
            swing.advance(1.0 / 120.0);
            let new = swing.grip();
            let is_strike = swing.trail::<2>().is_some();
            let turn = (new.angle - old.angle).abs();
            assert!(is_strike || turn < 0.3, "{turn}");
            old = new;
        }
    }
}
