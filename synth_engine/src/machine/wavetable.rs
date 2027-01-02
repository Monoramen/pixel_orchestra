//! Волновая таблица: ряд из восьми волн, ручка `Position` плавно ведёт от первой к последней.

use super::unison::{Copy, Unison, Wave};
use crate::dsp::tables::{TABLES, Table};
use crate::params::ParamInfo;

pub type Wavetable = Unison<Table>;

impl Wave for Table {
    const CHOICE: ParamInfo = ParamInfo::choice("Table", TABLES, 0);
    const CHANGE: ParamInfo = ParamInfo::amount("Position", 0.4);

    fn new(choice: usize, room: f32) -> Self {
        Self::new(choice, room)
    }

    #[inline]
    fn at(&self, copy: &Copy, change: f32) -> f32 {
        1.2 * self.at(change, copy.phase)
    }
}
