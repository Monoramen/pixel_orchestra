//! Генераторы волн. Фаза идёт от 0 до 1.

/// Возвращает фазу в промежуток от 0 до 1. Годится для чисел меньше 2 и намного быстрее,
/// чем `fract`: тот без новых инструкций процессора становится вызовом функции.
#[inline]
pub fn wrap(phase: f32) -> f32 {
    if phase >= 1.0 { phase - 1.0 } else { phase }
}

/// Прямоугольник: `width` — доля периода, когда волна вверху.
/// Скачки сглажены (PolyBLEP), чтобы высокие ноты не свистели. `step` — приращение фазы за сэмпл.
#[inline]
pub fn pulse(phase: f32, step: f32, width: f32) -> f32 {
    let naive = if phase < width { 1.0 } else { -1.0 };
    let fall = wrap(phase - width + 1.0);
    naive + smooth_jump(phase, step) - smooth_jump(fall, step)
}

/// Пила: плавно вверх, скачок вниз сглажен.
#[inline]
pub fn saw(phase: f32, step: f32) -> f32 {
    2.0 * phase - 1.0 - smooth_jump(phase, step)
}

/// Треугольник: без резких скачков, поэтому сглаживать нечего.
#[inline]
pub fn triangle(phase: f32) -> f32 {
    1.0 - 4.0 * (wrap(phase + 0.25) - 0.5).abs()
}

/// Поправка к скачку вверх в нулевой фазе, действует один сэмпл до и один после него.
#[inline]
fn smooth_jump(phase: f32, step: f32) -> f32 {
    if phase < step {
        let x = phase / step;
        x + x - x * x - 1.0
    } else if phase > 1.0 - step {
        let x = (phase - 1.0) / step;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}
