//! Шесть струн гитары: какая клавиша на какой струне и чем струны различаются.

/// Клавиши открытых струн, от толстой к тонкой: ми ля ре соль си ми.
const OPEN: [f32; 6] = [40.0, 45.0, 50.0, 55.0, 59.0, 64.0];

/// Жёсткость: на сколько верхние гармоники выше целых кратных, `f × n × √(1 + B × n²)`.
/// Три нижние струны в оплётке. Третья без оплётки, но толстая, поэтому жёстче четвёртой.
const STIFFNESS: [f32; 6] = [1.1e-4, 8e-5, 5e-5, 6e-5, 3e-5, 1.5e-5];
/// Во сколько раз быстрее теряется верх: витки оплётки трутся друг о друга.
const DULLNESS: [f32; 6] = [1.5, 1.35, 1.2, 1.0, 0.95, 0.9];

pub struct Gauge {
    pub stiffness: f32,
    pub dullness: f32,
}

/// Самая тонкая струна, на которой есть эта клавиша. Ниже открытой шестой — тоже шестая.
pub fn string_of(key: f32) -> usize {
    // Дрейф и вибрато не должны перекидывать ноту на соседнюю струну.
    let key = key.round();
    OPEN.iter().rposition(|open| *open <= key).unwrap_or(0)
}

/// Свойства струны, прижатой на этой клавише.
pub fn gauge(key: f32) -> Gauge {
    let string = string_of(key);
    // Чем короче струна, тем она жёстче: обратно квадрату длины.
    let fret = (key - OPEN[string]).clamp(-12.0, 36.0);
    Gauge {
        stiffness: STIFFNESS[string] * (fret / 6.0).exp2(),
        dullness: DULLNESS[string],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_lie_on_their_strings() {
        let strings = [30.0, 40.0, 44.0, 45.0, 59.9, 64.0, 90.0].map(string_of);
        assert_eq!(strings, [0, 0, 0, 1, 4, 5, 5]);
        assert!(gauge(52.0).stiffness > gauge(50.0).stiffness);
        assert!(gauge(40.0).dullness > gauge(64.0).dullness);
    }
}
