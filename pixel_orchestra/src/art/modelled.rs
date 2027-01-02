//! Герои с готовыми кадрами: странник в чёрном балахоне и музыкант в шляпе с пером.
//!
//! Их кадры не рисует код: они сняты с объёмных моделей из `tools/ramon/Ramon.blend`, скелет у моделей общий.
//! Листы делает `tools/ramon/hero_frames.py`, по одному на каждый вариант рисунка: в колонках восемь сторон,
//! в рядах кадры движений.

use std::sync::{Arc, LazyLock};

use bevy::math::Vec2;

use super::{
    axe::Axe,
    folk::{self, DRAW_FRAMES, STRUM_FRAMES, View},
    hero::{Deed, Figure, HERO_SIZE},
    pixels::PixelSheet,
    sources::decode,
    style::Style,
};

/// Движения в порядке рядов листа и число кадров. Тот же порядок — `shots` в `hero_frames.py`.
/// Последние [`MUSIC`] движений есть только у музыканта.
const ROWS: [(Clip, usize); 12] = [
    (Clip::Idle, 8),
    (Clip::Walk, 16),
    (Clip::Run, 10),
    (Clip::Jump, 5),
    (Clip::Chop, 5),
    (Clip::Carry, 1),
    (Clip::Crouch, 4),
    (Clip::Reach, 8),
    (Clip::Fall, 8),
    (Clip::Play, DRAW_FRAMES + STRUM_FRAMES),
    (Clip::Listen, 6),
    (Clip::Celebrate, 8),
];
const MUSIC: usize = 3;
/// Сторона кадра в точках мира. Эти герои выше волшебницы, им нужно больше места.
/// Подошвы, как у всех, на 16 точек ниже середины.
pub const SIDE: usize = 72;
/// Кадров дыхания в секунду.
const BREATH: f32 = 4.0;
/// С этой скоростью герой отрывается от земли.
const TAKE_OFF: f32 = 112.0;
/// Поворот топора в конце удара и на самом верху замаха, в радианах.
const STRUCK: f32 = -0.15;
const RAISED: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    Street,
    Bard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clip {
    Idle,
    /// Круг из двух шагов, первой вперёд встаёт левая нога.
    Walk,
    Run,
    /// От толчка до приземления.
    Jump,
    /// От удара до верха замаха.
    Chop,
    /// Топор опущен.
    Carry,
    /// Садится на корточки.
    Crouch,
    Reach,
    /// Падает на спину.
    Fall,
    /// Достаёт лютню, потом бьёт по струнам вниз и вверх.
    Play,
    Listen,
    Celebrate,
}

/// Готовые картинки вместе с тенью под ногами: ряд за рядом, в ряду восемь сторон.
type Frames = Vec<Arc<PixelSheet>>;

static STREET: LazyLock<Frames> = LazyLock::new(|| {
    cut(
        include_bytes!("../../assets/heroes/street.png"),
        Who::Street,
        Style::Classic,
    )
});
static STREET_PAINTED: LazyLock<Frames> = LazyLock::new(|| {
    cut(
        include_bytes!("../../assets/heroes/street_painted.png"),
        Who::Street,
        Style::Painted,
    )
});
static BARD: LazyLock<Frames> = LazyLock::new(|| {
    cut(
        include_bytes!("../../assets/heroes/bard.png"),
        Who::Bard,
        Style::Classic,
    )
});
static BARD_PAINTED: LazyLock<Frames> = LazyLock::new(|| {
    cut(
        include_bytes!("../../assets/heroes/bard_painted.png"),
        Who::Bard,
        Style::Painted,
    )
});

fn frames(who: Who, style: Style) -> &'static Frames {
    match (who, style) {
        (Who::Street, Style::Classic) => &STREET,
        (Who::Street, Style::Painted) => &STREET_PAINTED,
        (Who::Bard, Style::Classic) => &BARD,
        (Who::Bard, Style::Painted) => &BARD_PAINTED,
    }
}

fn cut(bytes: &[u8], who: Who, style: Style) -> Frames {
    let sheet = decode(bytes);
    let side = SIDE * style.detail();
    let own = match who {
        Who::Street => ROWS.len() - MUSIC,
        Who::Bard => ROWS.len(),
    };
    let rows: usize = ROWS[..own].iter().map(|(_, frames)| frames).sum();
    assert_eq!(
        (sheet.width, sheet.height),
        (side * View::ALL.len(), side * rows),
        "размер листа: {who:?}"
    );
    let shadow = shadow(style);
    let frame = |index: usize| {
        let (column, row) = (index % View::ALL.len(), index / View::ALL.len());
        let mut rgba = Vec::with_capacity(side * side * 4);
        for y in 0..side {
            let start = ((row * side + y) * sheet.width + column * side) * 4;
            rgba.extend_from_slice(&sheet.rgba[start..start + side * 4]);
        }
        // В прыжке тень остаётся на земле, её показывает отдельный спрайт.
        if clip_of(row) != Clip::Jump {
            for (dot, under) in rgba.chunks_exact_mut(4).zip(shadow.rgba.chunks_exact(4)) {
                if dot[3] == 0 {
                    dot.copy_from_slice(under);
                }
            }
        }
        Arc::new(PixelSheet {
            width: side,
            height: side,
            rgba,
        })
    };
    (0..rows * View::ALL.len()).map(frame).collect()
}

/// Общая тень героев посередине этого кадра.
fn shadow(style: Style) -> PixelSheet {
    let small = folk::shadow(style);
    let side = SIDE * style.detail();
    let margin = (SIDE - HERO_SIZE) / 2 * style.detail();
    let mut rgba = vec![0; side * side * 4];
    for (y, row) in small.rgba.chunks_exact(small.width * 4).enumerate() {
        let start = ((y + margin) * side + margin) * 4;
        rgba[start..start + row.len()].copy_from_slice(row);
    }
    PixelSheet {
        width: side,
        height: side,
        rgba,
    }
}

fn clip_of(row: usize) -> Clip {
    let mut first = 0;
    for (clip, frames) in ROWS {
        first += frames;
        if row < first {
            return clip;
        }
    }
    unreachable!("в листе нет ряда {row}")
}

/// Кадр для позы героя.
pub fn picture(who: Who, figure: &Figure, style: Style) -> Arc<PixelSheet> {
    let (clip, part) = moment(figure);
    frame(who, clip, part, View::of(figure.forward), style)
}

/// Герой на главном экране: странник стоит и покачивается в такт, музыкант играет.
pub fn on_stage(who: Who, figure: &Figure, beat: f32) -> Arc<PixelSheet> {
    let (clip, part) = match who {
        Who::Street => (Clip::Idle, beat.rem_euclid(4.0) / 4.0),
        Who::Bard => {
            let strum = (beat.rem_euclid(1.0) * STRUM_FRAMES as f32) as usize;
            return still(who, figure, Clip::Play, DRAW_FRAMES + strum, Style::Classic);
        }
    };
    frame(who, clip, part, View::of(figure.forward), Style::Classic)
}

/// Кадр движения по номеру: такие движения ведёт `minstrel`.
pub fn still(who: Who, figure: &Figure, clip: Clip, index: usize, style: Style) -> Arc<PixelSheet> {
    let view = View::of(figure.forward);
    frames(who, style)[(first_row(clip) + index) * View::ALL.len() + view as usize].clone()
}

fn first_row(clip: Clip) -> usize {
    let before = ROWS.iter().take_while(|(other, _)| *other != clip);
    before.map(|(_, frames)| frames).sum()
}

fn frame(who: Who, clip: Clip, part: f32, view: View, style: Style) -> Arc<PixelSheet> {
    let own = ROWS.iter().find(|(other, _)| *other == clip);
    let count = own.expect("у каждого движения есть ряды").1;
    let row = first_row(clip) + ((part * count as f32) as usize).min(count - 1);
    frames(who, style)[row * View::ALL.len() + view as usize].clone()
}

/// Какое движение и какая его доля, от 0 до 1.
fn moment(figure: &Figure) -> (Clip, f32) {
    let is_slow = figure.going < 0.3;
    match &figure.axe {
        _ if let Some((Deed::Fall, part)) = figure.deed => (Clip::Fall, part),
        Some(axe) if is_slow => chop(axe, figure),
        _ if figure.airborne => (Clip::Jump, (0.5 - figure.climb / TAKE_OFF / 2.0).max(0.0)),
        _ if let Some((deed, part)) = figure.deed.filter(|_| is_slow) => match deed {
            Deed::Crouch => (Clip::Crouch, part),
            Deed::Reach => (Clip::Reach, part),
            Deed::Fall => (Clip::Fall, part),
        },
        _ if !is_slow => {
            let clip = if figure.run > 0.5 {
                Clip::Run
            } else {
                Clip::Walk
            };
            (clip, figure.phase)
        }
        _ => {
            let (_, frames) = ROWS[0];
            (
                Clip::Idle,
                (figure.clock * BREATH / frames as f32).rem_euclid(1.0),
            )
        }
    }
}

fn chop(axe: &Axe, figure: &Figure) -> (Clip, f32) {
    let ahead = axe.way.truncate().dot(figure.forward);
    let angle = Vec2::new(ahead, axe.way.z).to_angle();
    // В опущенной руке топор смотрит вверх, но сама рука ниже, чем в любой миг удара.
    if axe.size < 1.0 || axe.hand.z - figure.chest.z < -3.4 {
        (Clip::Carry, 0.0)
    } else {
        let part = (angle - STRUCK) / (RAISED - STRUCK);
        (Clip::Chop, part.clamp(0.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_frame_is_drawn_and_has_clean_colors() {
        let heroes = [Who::Street, Who::Bard].into_iter();
        for (who, style) in heroes.flat_map(|who| Style::ALL.map(|style| (who, style))) {
            let mut colors = std::collections::HashSet::new();
            let shadow = shadow(style);
            for (index, sheet) in frames(who, style).iter().enumerate() {
                let own = sheet.rgba.chunks_exact(4).zip(shadow.rgba.chunks_exact(4));
                let own = own.filter(|(dot, under)| dot[3] > 0 && dot != under);
                let body: Vec<_> = own
                    .map(|(dot, _)| <[u8; 4]>::try_from(dot).unwrap())
                    .collect();
                let detail = style.detail() * style.detail();
                assert!(
                    body.len() > 200 * detail,
                    "{who:?}, {style:?}, кадр {index} пуст"
                );
                colors.extend(body.into_iter().filter(|dot| dot[3] == 255));
            }
            assert!(
                colors.len() <= 28,
                "{who:?}, {style:?}: цветов {}",
                colors.len()
            );
        }
    }
}
