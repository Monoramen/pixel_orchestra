//! Места на панели дорожек. Она прижата к нижнему краю окна.

use bevy::math::{IRect, IVec2};

use crate::{
    sequencer::STEPS_PER_BEAT,
    song::TRACKS,
    ui::{contains, note_end, rect},
};

pub const PANEL: IRect = rect(7, 88, 306, 90);
/// Дорожки и под ними строка с голосами, которых в песне нет.
pub const LANES: usize = TRACKS + 1;
/// Строка подсказки.
pub const HELP: IVec2 = IVec2::new(16, 169);

const LANES_TOP: i32 = 104;
const LANE_PITCH: i32 = 9;
const CELLS_LEFT: i32 = 54;
const CELL: IVec2 = IVec2::new(14, 8);
/// Просвет между долями.
const BEAT_GAP: i32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Record,
    PlayStop,
    Undo,
    /// Стереть свои ноты выбранной дорожки.
    Clear,
    Octave(bool),
    /// Другое звуковое устройство.
    Output,
    /// Быстрый режим звука.
    Fast,
    Close,
    /// Включить или выключить партию усадьбы на дорожке.
    Estate(usize),
    /// Выбрать дорожку.
    Lane(usize),
    /// Просто панель: нажатие в мир не проходит.
    Panel,
}

impl Target {
    pub fn all() -> impl Iterator<Item = Self> {
        [
            Self::Record,
            Self::PlayStop,
            Self::Undo,
            Self::Clear,
            Self::Octave(false),
            Self::Octave(true),
            Self::Output,
            Self::Fast,
            Self::Close,
        ]
        .into_iter()
        .chain((0..TRACKS).map(Self::Estate))
        .chain((0..TRACKS).map(Self::Lane))
        .chain([Self::Panel])
    }

    pub fn rect(self) -> IRect {
        let button = |x, width| rect(x, 92, width, 11);
        match self {
            Self::Record => button(14, 40),
            Self::PlayStop => button(55, 14),
            Self::Undo => button(70, 34),
            Self::Clear => button(105, 38),
            Self::Octave(false) => button(144, 12),
            Self::Octave(true) => button(157, 12),
            Self::Output => button(171, 81),
            Self::Fast => button(253, 40),
            Self::Close => button(294, 12),
            Self::Estate(track) => {
                let lane = lane(track);
                rect(lane.max.x - 18, lane.min.y, 18, CELL.y)
            }
            Self::Lane(track) => lane(track),
            Self::Panel => PANEL,
        }
    }

    pub fn at(point: IVec2, is_open: bool) -> Option<Self> {
        if !is_open {
            return None;
        }
        Self::all().find(|target| contains(target.rect(), point))
    }
}

/// Строка целиком. Последняя, с номером `TRACKS`, — остальные голоса усадьбы.
pub fn lane(index: usize) -> IRect {
    rect(14, LANES_TOP + index as i32 * LANE_PITCH, 292, CELL.y)
}

pub fn cell(index: usize, step: usize) -> IRect {
    let step = step as i32;
    let left = CELLS_LEFT + step * CELL.x + step / STEPS_PER_BEAT as i32 * BEAT_GAP;
    rect(left, lane(index).min.y, CELL.x, CELL.y)
}

/// Правый край ноты, которая начинается в шаге `step` и тянется `length` шагов: не дальше конца такта.
pub fn right(index: usize, step: usize, length: f64) -> i32 {
    note_end(step, length, |step| cell(index, step))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{camera::UI_SIZE, sequencer::LOOP_STEPS, ui::SIDE};

    #[test]
    fn everything_fits_and_nothing_overlaps() {
        let screen = IRect::from_corners(IVec2::ZERO, UI_SIZE.as_ivec2());
        assert_eq!(PANEL.intersect(screen), PANEL);
        let sides = IVec2::new(SIDE, 3);
        let inside = IRect::from_corners(PANEL.min + sides, PANEL.max - sides);
        let buttons: Vec<_> = Target::all()
            .filter(|target| *target != Target::Panel)
            .collect();
        for target in &buttons {
            let area = target.rect();
            assert_eq!(area.intersect(inside), area, "{target:?}");
            assert_eq!(Target::at(area.min, true).map(Target::rect), Some(area));
        }
        let last = cell(TRACKS, LOOP_STEPS - 1);
        assert!(last.max.x <= Target::Estate(0).rect().min.x);
        assert!(last.max.y < HELP.y);
    }

    #[test]
    fn closed_panel_is_not_pressed() {
        assert_eq!(Target::at(lane(0).center(), false), None);
        assert_eq!(Target::at(PANEL.min, true), Some(Target::Panel));
    }

    #[test]
    fn long_note_stops_at_the_end_of_the_bar() {
        assert_eq!(right(0, 3, 1.0), cell(0, 3).max.x);
        assert_eq!(right(0, 14, 9.0), cell(0, 15).max.x);
        assert!(right(0, 3, 0.1) > cell(0, 3).min.x);
    }
}
