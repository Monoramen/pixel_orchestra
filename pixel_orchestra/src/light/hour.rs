//! Время суток: насколько темно и какого цвета темнота. Без ECS.

use bevy::prelude::Resource;

/// За столько секунд одно время суток переходит в другое.
const CHANGE_SECONDS: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Hour {
    Morning,
    Day,
    /// Обычный свет игры.
    #[default]
    Evening,
    Night,
}

impl Hour {
    pub const ALL: [Self; 4] = [Self::Morning, Self::Day, Self::Evening, Self::Night];

    pub fn name(self) -> &'static str {
        match self {
            Self::Morning => "УТРО",
            Self::Day => "ДЕНЬ",
            Self::Evening => "ВЕЧЕР",
            Self::Night => "НОЧЬ",
        }
    }

    /// Каким станет вечерний цвет слоя. `light` — сколько здесь света лампы, от 0 до 1.
    pub(super) fn tint(self, (color, alpha): ([u8; 3], f32), light: f32) -> ([u8; 3], f32) {
        let toward = |goal: [u8; 3], part: f32| {
            std::array::from_fn(|channel| {
                let (from, to) = (f32::from(color[channel]), f32::from(goal[channel]));
                (from + (to - from) * part).round() as u8
            })
        };
        match self {
            Self::Evening => (color, alpha),
            Self::Day => (color, alpha * 0.25),
            Self::Morning => (toward([0xff, 0xb4, 0x98], 0.4), alpha * 0.6),
            Self::Night => {
                let dark = 1.0 - light;
                let color = toward([0x06, 0x0c, 0x34], 0.8 * dark);
                (color, alpha + (1.0 - alpha) * 0.42 * dark)
            }
        }
    }
}

/// Сколько сейчас от каждого времени суток, вместе — единица.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct Daytime {
    hour: Hour,
    parts: [f32; Hour::ALL.len()],
}

impl Default for Daytime {
    fn default() -> Self {
        Self::at(Hour::default())
    }
}

impl Daytime {
    pub fn at(hour: Hour) -> Self {
        Self {
            hour,
            parts: Hour::ALL.map(|one| f32::from(u8::from(one == hour))),
        }
    }

    pub fn hour(&self) -> Hour {
        self.hour
    }

    /// Свет сменится плавно.
    pub fn choose(&mut self, hour: Hour) {
        self.hour = hour;
    }

    pub(super) fn is_changing(&self) -> bool {
        self.parts[self.hour as usize] < 1.0
    }

    pub(super) fn advance(&mut self, seconds: f32) {
        let goal = self.hour as usize;
        let rest = 1.0 - self.parts[goal];
        let left = (rest - seconds / CHANGE_SECONDS).max(0.0);
        if rest <= 0.0 {
            return;
        }
        for part in &mut self.parts {
            *part *= left / rest;
        }
        self.parts[goal] = 1.0 - left;
    }

    /// Смешивает таблицы цветов всех времён суток.
    pub(super) fn mix(&self, tables: &[Vec<[u8; 4]>; Hour::ALL.len()]) -> Vec<[u8; 4]> {
        if !self.is_changing() {
            return tables[self.hour as usize].clone();
        }
        let color = |place: usize| {
            std::array::from_fn(|channel| {
                let parts = tables.iter().zip(self.parts);
                let sum = parts.map(|(table, part)| f32::from(table[place][channel]) * part);
                sum.sum::<f32>().round() as u8
            })
        };
        (0..tables[0].len()).map(color).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hours_change_smoothly_even_when_the_choice_changes_halfway() {
        let mut daytime = Daytime::default();
        daytime.choose(Hour::Night);
        daytime.advance(CHANGE_SECONDS / 2.0);
        let before = daytime.parts;
        daytime.choose(Hour::Day);
        assert_eq!(daytime.parts, before);
        for _ in 0..200 {
            let before = daytime.parts;
            daytime.advance(CHANGE_SECONDS / 100.0);
            assert!((daytime.parts.iter().sum::<f32>() - 1.0).abs() < 0.001);
            for (now, before) in daytime.parts.into_iter().zip(before) {
                assert!((now - before).abs() < 0.02);
            }
        }
        assert_eq!(daytime, Daytime::at(Hour::Day));
    }

    #[test]
    fn night_is_the_darkest_and_day_is_the_lightest() {
        let evening = ([0x08, 0x1a, 0x40], 0.4);
        let alpha = |hour: Hour| hour.tint(evening, 0.0).1;
        assert!(alpha(Hour::Day) < alpha(Hour::Morning));
        assert!(alpha(Hour::Morning) < alpha(Hour::Evening));
        assert!(alpha(Hour::Evening) < alpha(Hour::Night));
        // У самого фонаря ночью светло так же, как вечером.
        assert_eq!(Hour::Night.tint(evening, 1.0), evening);
    }
}
