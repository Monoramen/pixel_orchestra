//! Время года: место в круге из лета, осени, зимы и весны. Без ECS.

use crate::art::foliage::Foliage;

/// Сколько секунд длится одно время года.
const SEASON_SECONDS: f32 = 300.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Season {
    Summer,
    Autumn,
    Winter,
    Spring,
}

impl Season {
    pub const ALL: [Self; 4] = [Self::Summer, Self::Autumn, Self::Winter, Self::Spring];

    pub fn name(self) -> &'static str {
        match self {
            Self::Summer => "Лето",
            Self::Autumn => "Осень",
            Self::Winter => "Зима",
            Self::Spring => "Весна",
        }
    }

    /// Слово из командной строки: `cargo run -- autumn`.
    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            "summer" => Some(Self::Summer),
            "autumn" => Some(Self::Autumn),
            "winter" => Some(Self::Winter),
            "spring" => Some(Self::Spring),
            _ => None,
        }
    }

    /// С какого места начинается прогулка: время года уже видно, а перемены впереди.
    fn start(self) -> f32 {
        match self {
            Self::Summer => 0.5,
            Self::Autumn => 1.15,
            Self::Winter => 2.2,
            Self::Spring => 3.1,
        }
    }
}

/// Год идёт сам и плавно.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Year {
    /// От 0 до 4: целая часть — время года по порядку, дробная — сколько его прошло.
    moment: f32,
}

impl Year {
    pub fn new(season: Season) -> Self {
        Self::at(season.start())
    }

    pub fn at(moment: f32) -> Self {
        Self {
            moment: moment.rem_euclid(4.0),
        }
    }

    pub fn advance(&mut self, seconds: f32) {
        *self = Self::at(self.moment + seconds / SEASON_SECONDS);
    }

    pub fn foliage(self) -> Foliage {
        Foliage::at(self.moment)
    }

    pub(super) fn is_winter(self) -> bool {
        (2.0..3.0).contains(&self.moment)
    }

    /// Морозно ли: вместо дождя идёт снег, и он почти не тает.
    pub fn is_frosty(self) -> bool {
        (1.9..3.0).contains(&self.moment)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn year_goes_round_and_frost_comes_only_in_winter() {
        let mut year = Year::new(Season::Summer);
        let mut frosty = 0;
        let steps = (SEASON_SECONDS * 4.0) as i32;
        for _ in 0..steps {
            year.advance(1.0);
            frosty += i32::from(year.is_frosty());
        }
        assert!((year.moment - 0.5).abs() < 0.01);
        assert!((steps / 5..steps / 3).contains(&frosty));
        assert!(Year::new(Season::Winter).is_frosty());
        assert!(!Year::new(Season::Spring).is_frosty());
    }
}
