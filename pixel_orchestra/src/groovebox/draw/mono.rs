//! Буквы прибора: слова и числа, по маске на каждый размер. Собирает их `tools/panel_font.py`.

use std::sync::LazyLock;

use crate::ui::mono::{Mono, is_number, read};

const UNITS: usize = 4;

/// Сначала слова всех размеров, потом числа.
static SIZES: LazyLock<Vec<Mono>> =
    LazyLock::new(|| read(include_bytes!("../../../assets/fonts/panel.bin")));

pub(super) fn letters(unit: i32, text: &str) -> &'static Mono {
    let row = if is_number(text) { UNITS } else { 0 };
    &SIZES[row + unit as usize - 1]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_has_words_and_numbers_of_every_size() {
        assert_eq!(SIZES.len(), 2 * UNITS);
        for unit in 1..=UNITS as i32 {
            let (words, numbers) = (letters(unit, "Шим"), letters(unit, "111"));
            assert!(words.width("Ш") > words.width("1"));
            assert_eq!(numbers.width("111"), numbers.width("808"));
        }
    }
}
