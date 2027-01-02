//! Дела героя кроме ходьбы, прыжка и топора: присел, взял предмет, упал. Без ECS.

use crate::art::hero::Deed;

/// Сколько секунд герой садится и столько же встаёт.
const SIT: f32 = 0.22;
/// Наклониться, взять и выпрямиться.
const REACH: f32 = 0.75;
/// Упасть, полежать и встать.
const DROP: f32 = 0.5;
const LIE: f32 = 0.45;
const GET_UP: f32 = 0.6;

#[derive(Debug, Clone, Copy, Default)]
pub struct Deeds {
    /// 0 — стоит, 1 — сидит на корточках.
    low: f32,
    wants_low: bool,
    /// Сколько секунд идёт дело.
    reach: Option<f32>,
    fall: Option<f32>,
}

impl Deeds {
    pub fn crouch(&mut self, wanted: bool) {
        self.wants_low = wanted;
    }

    /// Тянется к предмету. Начатое движение не начинается заново.
    pub fn reach(&mut self) {
        if !self.is_planted() && self.reach.is_none() {
            self.reach = Some(0.0);
        }
    }

    pub fn fall(&mut self) {
        *self = Self {
            fall: Some(0.0),
            ..Self::default()
        };
    }

    pub fn is_reaching(&self) -> bool {
        self.reach.is_some()
    }

    /// Бросает предмет на полпути: герой пошёл или замахнулся.
    pub fn let_go(&mut self) {
        self.reach = None;
    }

    /// Сидит или лежит: с места не сойти.
    pub fn is_planted(&self) -> bool {
        self.low > 0.0 || self.fall.is_some()
    }

    pub fn advance(&mut self, seconds: f32) {
        let older = |age: f32, long: f32| Some(age + seconds).filter(|age| *age < long);
        self.reach = self.reach.and_then(|age| older(age, REACH));
        self.fall = self.fall.and_then(|age| older(age, DROP + LIE + GET_UP));
        let way = if self.wants_low && self.fall.is_none() {
            self.reach = None;
            1.0
        } else {
            -1.0
        };
        self.low = (self.low + way * seconds / SIT).clamp(0.0, 1.0);
    }

    /// Что показывать и какая это доля движения.
    pub fn shown(&self) -> Option<(Deed, f32)> {
        if let Some(age) = self.fall {
            // Встаёт он теми же кадрами, что и падал.
            let up = (age - DROP - LIE).max(0.0) / GET_UP;
            return Some((Deed::Fall, (age / DROP).min(1.0) - up));
        }
        if self.low > 0.0 {
            return Some((Deed::Crouch, self.low));
        }
        self.reach.map(|age| (Deed::Reach, age / REACH))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait(deeds: &mut Deeds, seconds: f32) {
        for _ in 0..(seconds * 60.0) as i32 {
            deeds.advance(1.0 / 60.0);
        }
    }

    #[test]
    fn he_sits_while_asked_and_then_stands_up() {
        let mut deeds = Deeds::default();
        deeds.crouch(true);
        wait(&mut deeds, 1.0);
        assert_eq!(deeds.shown(), Some((Deed::Crouch, 1.0)));
        deeds.reach();
        assert!(!deeds.is_reaching(), "сидя не тянется");
        deeds.crouch(false);
        wait(&mut deeds, 0.3);
        assert!(deeds.shown().is_none() && !deeds.is_planted());
    }

    #[test]
    fn fall_ends_on_the_feet() {
        let mut deeds = Deeds::default();
        deeds.reach();
        deeds.fall();
        wait(&mut deeds, 0.7);
        assert_eq!(deeds.shown(), Some((Deed::Fall, 1.0)));
        assert!(deeds.is_planted());
        wait(&mut deeds, 1.0);
        assert!(deeds.shown().is_none() && !deeds.is_planted());
    }

    #[test]
    fn reach_ends_by_itself_and_holds_nobody() {
        let mut deeds = Deeds::default();
        deeds.reach();
        wait(&mut deeds, 0.3);
        assert!(deeds.is_reaching() && !deeds.is_planted());
        wait(&mut deeds, 0.6);
        assert!(deeds.shown().is_none());
    }
}
