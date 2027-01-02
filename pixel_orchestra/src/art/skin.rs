//! Кем играет ребёнок. Походка, скорость и столкновения у всех одинаковы, меняется только рисунок.

use bevy::{math::IVec2, prelude::*};
use serde::{Deserialize, Serialize};

use super::{
    folk::{self, Clip, Look, Scene, Shot},
    hero,
    modelled::{self, Who},
    pixels::PixelSheet,
    style::Style,
};

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Skin {
    /// Волшебница: розовые волосы и платье, чёрный колпак, посох за спиной.
    /// Кота больше нет, но в старых настройках он остался.
    #[default]
    #[serde(alias = "Cat")]
    Wizard,
    /// Странствующий музыкант с лютней.
    Minstrel,
    /// Странник в чёрном балахоне с капюшоном, взрослых пропорций.
    Street,
}

impl Skin {
    pub const ALL: [Self; 3] = [Self::Wizard, Self::Minstrel, Self::Street];

    /// Следующий герой по кругу.
    pub fn other(self) -> Self {
        match self {
            Self::Wizard => Self::Minstrel,
            Self::Minstrel => Self::Street,
            Self::Street => Self::Wizard,
        }
    }

    /// Герой из командной строки: `cargo run -- minstrel`.
    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            "wizard" => Some(Self::Wizard),
            "minstrel" => Some(Self::Minstrel),
            "street" => Some(Self::Street),
            _ => None,
        }
    }

    /// Герой на прогулке.
    pub fn draw(self, figure: &hero::Figure, style: Style) -> PixelSheet {
        match self {
            Self::Wizard => person(&Look::WIZARD, figure, style),
            Self::Minstrel => (*modelled::picture(Who::Bard, figure, style)).clone(),
            Self::Street => (*modelled::picture(Who::Street, figure, style)).clone(),
        }
    }

    /// Тень героя без него самого, у всех одна. Картинка со стороной `HERO_SIZE`.
    pub fn shadow(self, style: Style) -> PixelSheet {
        folk::shadow(style)
    }

    /// Сторона его картинки в точках мира. Середина картинки у всех на одном месте.
    pub fn side(self) -> usize {
        match self {
            Self::Wizard => hero::HERO_SIZE,
            Self::Minstrel | Self::Street => modelled::SIDE,
        }
    }

    /// Герой на главном экране и пиксель кисти с палочкой. Музыкант вместо палочки играет на лютне.
    /// `beat` — номер удара с дробью.
    pub fn draw_conductor(self, figure: &hero::Figure, beat: f32) -> (PixelSheet, Option<IVec2>) {
        match self {
            Self::Wizard => {
                let frame = beat.rem_euclid(2.0) / 2.0 * Clip::Conduct.frames() as f32;
                let shot = Shot::of(figure).doing(Clip::Conduct, frame as usize);
                let hand = folk::raised_hand(&Look::WIZARD, shot);
                let picture = folk::picture(&Look::WIZARD, shot, Scene::default(), Style::Classic);
                ((*picture).clone(), Some(hand))
            }
            Self::Minstrel => ((*modelled::on_stage(Who::Bard, figure, beat)).clone(), None),
            Self::Street => (
                (*modelled::on_stage(Who::Street, figure, beat)).clone(),
                None,
            ),
        }
    }
}

/// Персонаж из генератора в обычном вечернем свете.
fn person(look: &Look, figure: &hero::Figure, style: Style) -> PixelSheet {
    let (scene, shot) = (Scene::default(), Shot::of(figure));
    match &figure.axe {
        Some(axe) if shot.clip == Clip::Chop => folk::chopping(look, figure, axe, scene, style),
        _ => (*folk::picture(look, shot, scene, style)).clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{player::Player, world::drawn_map::parse};

    /// Восемь сторон по часовой стрелке, первая — лицом к зрителю.
    const WAYS: [Vec2; 8] = [
        Vec2::NEG_Y,
        Vec2::new(-0.7, -0.7),
        Vec2::NEG_X,
        Vec2::new(-0.7, 0.7),
        Vec2::Y,
        Vec2::new(0.7, 0.7),
        Vec2::X,
        Vec2::new(0.7, -0.7),
    ];

    /// Герой прошёл в сторону `way` столько кадров и потом постоял.
    fn walked(way: Vec2, going: usize, standing: usize) -> Player {
        let mut rows = ["........"; 8];
        rows[4] = "...@....";
        let map = parse(&rows);
        let mut player = Player::new(map.start_position());
        for frame in 0..going + standing {
            let wanted = if frame < going { way } else { Vec2::ZERO };
            player.walk(&map, wanted, 1.0 / 60.0);
        }
        player
    }

    /// Все герои с восьми сторон: стоят, шагают, бегут.
    /// `cargo test save_hero_directions -- --ignored`, картинки в `target/heroes/`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_hero_directions() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/heroes");
        std::fs::create_dir_all(&folder).unwrap();
        let moments = [(20, 60, 1.0), (40, 0, 0.45), (46, 0, 0.45), (34, 0, 1.0)];
        for (skin, style) in Skin::ALL
            .into_iter()
            .flat_map(|skin| Style::ALL.map(|style| (skin, style)))
        {
            let side = skin.side() * style.detail();
            let width = side * WAYS.len();
            let mut rgb = [140, 150, 156].repeat(width * side * moments.len());
            for (row, (going, standing, speed)) in moments.into_iter().enumerate() {
                for (column, way) in WAYS.into_iter().enumerate() {
                    let picture = walked(way * speed, going, standing).picture(skin, style);
                    for (index, dot) in picture.rgba.chunks_exact(4).enumerate() {
                        let (x, y) = (index % side + column * side, index / side + row * side);
                        let alpha = u16::from(dot[3]);
                        for (old, new) in rgb[(y * width + x) * 3..][..3].iter_mut().zip(dot) {
                            let mixed = u16::from(*new) * alpha + u16::from(*old) * (255 - alpha);
                            *old = (mixed / 255) as u8;
                        }
                    }
                }
            }
            let mut file = format!("P6\n{width} {}\n255\n", side * moments.len()).into_bytes();
            file.extend(rgb);
            std::fs::write(folder.join(format!("{skin:?}_{style:?}.ppm")), file).unwrap();
        }
    }
}
