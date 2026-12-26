//! Два способа рисовать один и тот же мир. Карта, движение и музыка от них не зависят.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Какой рисунок просит игрок. Что уже показано, говорит `GameArt::style`.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Style {
    /// Вариант 1: точка картинки равна точке мира, цвета из `palette`.
    #[default]
    Classic,
    /// Вариант 2: вдвое плотнее, крупная листва, тёмный контур, бирюзовая вода. Рисует `painted`.
    Painted,
}

impl Style {
    pub const ALL: [Self; 2] = [Self::Classic, Self::Painted];

    pub fn other(self) -> Self {
        match self {
            Self::Classic => Self::Painted,
            Self::Painted => Self::Classic,
        }
    }

    /// Сколько точек картинки приходится на точку мира по каждой оси.
    pub fn detail(self) -> usize {
        match self {
            Self::Classic => 1,
            Self::Painted => 2,
        }
    }

    /// Стиль из командной строки: `cargo run -- 42 painted`.
    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            "classic" => Some(Self::Classic),
            "painted" => Some(Self::Painted),
            _ => None,
        }
    }
}
