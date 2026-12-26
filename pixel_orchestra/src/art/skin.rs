//! Кем играет ребёнок. Походка, скорость и столкновения у всех одинаковы, меняется только рисунок.

use bevy::{math::IVec2, prelude::*};
use serde::{Deserialize, Serialize};

use super::{
    cat,
    folk::{self, Clip, DRAW_FRAMES, Look, STRUM_FRAMES, Scene, Shot},
    hero, painted,
    pixels::PixelSheet,
    style::Style,
};

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Skin {
    /// Волшебник в красной шляпе.
    #[default]
    Wizard,
    /// Золотисто-жёлтый кот-теоретик в круглых очках.
    Cat,
    /// Странствующий музыкант с лютней.
    Minstrel,
}

impl Skin {
    pub const ALL: [Self; 3] = [Self::Wizard, Self::Cat, Self::Minstrel];

    pub fn other(self) -> Self {
        match self {
            Self::Wizard => Self::Cat,
            Self::Cat => Self::Minstrel,
            Self::Minstrel => Self::Wizard,
        }
    }

    /// Герой из командной строки: `cargo run -- 42 cat`.
    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            "wizard" => Some(Self::Wizard),
            "cat" => Some(Self::Cat),
            "minstrel" => Some(Self::Minstrel),
            _ => None,
        }
    }

    /// Герой на прогулке.
    pub fn draw(self, figure: &hero::Figure, style: Style) -> PixelSheet {
        let figure = match self {
            Self::Minstrel => return minstrel(figure, style),
            Self::Wizard => *figure,
            Self::Cat => cat::squat(figure),
        };
        let mut sheet = match (self, style) {
            (Self::Wizard, Style::Classic) => hero::draw(&figure),
            (Self::Wizard, Style::Painted) => painted::hero::draw(&figure),
            (_, style) => cat::draw(&figure, style),
        };
        if let Some(axe) = &figure.axe {
            let stretch: fn(f32) -> f32 = match (self, style) {
                (Self::Wizard, Style::Classic) => hero::stretch,
                _ => |up| up,
            };
            axe.paint_trail(&mut sheet, stretch);
        }
        sheet
    }

    /// Тень героя без него самого, той же величины, что и картинка героя.
    pub fn shadow(self, style: Style) -> PixelSheet {
        match (self, style) {
            (Self::Wizard, Style::Classic) => hero::shadow(),
            (Self::Wizard, Style::Painted) => painted::hero::shadow(),
            (Self::Cat, style) => cat::shadow(style),
            (Self::Minstrel, style) => folk::shadow(style),
        }
    }

    /// Герой на поляне меню и пиксель кисти с палочкой. Музыкант вместо палочки играет на лютне.
    /// `beat` — номер удара с дробью.
    pub fn draw_conductor(self, figure: &hero::Figure, beat: f32) -> (PixelSheet, Option<IVec2>) {
        let hand = |figure: &hero::Figure| hero::on_picture(figure.arms[0][2]);
        match self {
            Self::Wizard => (hero::draw(figure), Some(hand(figure))),
            Self::Cat => {
                let figure = cat::squat(figure);
                (cat::draw(&figure, Style::Classic), Some(hand(&figure)))
            }
            Self::Minstrel => {
                let strum = (beat.rem_euclid(1.0) * STRUM_FRAMES as f32) as usize;
                let shot = Shot::of(figure).doing(Clip::Play, DRAW_FRAMES + strum);
                let sheet = folk::picture(&Look::MINSTREL, shot, Scene::default(), Style::Classic);
                ((*sheet).clone(), None)
            }
        }
    }
}

/// Музыкант в обычном вечернем свете. Свет мира и игру на лютне добавляет модуль `minstrel`.
fn minstrel(figure: &hero::Figure, style: Style) -> PixelSheet {
    let (look, scene, shot) = (&Look::MINSTREL, Scene::default(), Shot::of(figure));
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
            let side = hero::HERO_SIZE * style.detail();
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
