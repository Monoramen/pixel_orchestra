//! Бой по струнам: ноты аккорда звучат не разом, а одна за другой, вниз или вверх.

use crate::phrases::{Chord, keys_of};

/// Сколько секунд рука идёт от струны к струне.
const BETWEEN_STRINGS: f64 = 0.013;

/// Клавиши аккорда и на сколько секунд каждая опаздывает. Удар вверх начинается с тонкой струны.
pub fn strum(keys: Chord, up: bool) -> impl Iterator<Item = (u8, f64)> {
    let mut keys: Vec<u8> = keys_of(keys).collect();
    if up {
        keys.reverse();
    }
    keys.into_iter()
        .enumerate()
        .map(|(index, key)| (key, index as f64 * BETWEEN_STRINGS))
}

/// Рука качается восьмыми: на долю вниз, между долями вверх.
pub fn goes_up(step: usize) -> bool {
    step % 4 >= 2
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phrases::chord;

    #[test]
    fn hand_goes_down_from_the_low_string_and_up_from_the_high_one() {
        let keys = chord(&[64, 40, 52]);
        let order = |up| strum(keys, up).map(|(key, _)| key).collect::<Vec<_>>();
        assert_eq!(order(false), [40, 52, 64]);
        assert_eq!(order(true), [64, 52, 40]);
        let late: Vec<_> = strum(keys, false).map(|(_, late)| late).collect();
        assert!(late[0] == 0.0 && late[1] < late[2]);
        assert_eq!([0, 2, 4, 6].map(goes_up), [false, true, false, true]);
    }

    /// Шесть струн успевают прозвучать за одну шестнадцатую даже в самом быстром темпе.
    #[test]
    fn whole_chord_fits_one_step() {
        let last = strum(chord(&[40, 47, 52, 56, 59, 64]), false).last();
        assert!(last.unwrap().1 < 0.08);
    }
}
