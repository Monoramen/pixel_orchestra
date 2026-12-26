//! Касание и прыжок предметов. Чистые функции без ECS.

use bevy::math::Vec2;

use crate::song::Pulse;

/// Ближе этого герой касается предмета. Считается между центрами спрайтов.
pub const TOUCH_DISTANCE: f32 = 13.0;
/// Касание кончается чуть дальше, чтобы на границе предмет не звучал очередью.
const RELEASE_DISTANCE: f32 = 18.0;

pub const HOP_SECONDS: f32 = 0.35;
const HOP_HEIGHT: f32 = 7.0;
/// Отскок того, кого догоняют.
pub const LEAP_SECONDS: f32 = 0.45;
const LEAP_HEIGHT: f32 = 14.0;
/// Прыжок на громкой ноте: на полке и в мире. На тихой вдвое ниже.
pub const SHELF_LIFT: f32 = 3.0;
pub const DANCE_LIFT: f32 = 4.0;
/// На сколько точек шире круг фонаря в начале громкого аккорда и за сколько секунд это проходит.
const FLASH_SIZE: f32 = 8.0;
const FLASH_SECONDS: f32 = 0.5;

/// Какого предмета касается герой. Прежний держим, пока герой не отошёл
/// или пока другой предмет не оказался ближе.
pub fn touched<Id: Copy + PartialEq>(
    hero: Vec2,
    items: impl Iterator<Item = (Id, Vec2)>,
    previous: Option<Id>,
) -> Option<Id> {
    items
        .map(|(id, position)| (id, hero.distance(position)))
        .filter(|(id, distance)| {
            let reach = if previous == Some(*id) {
                RELEASE_DISTANCE
            } else {
                TOUCH_DISTANCE
            };
            *distance < reach
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// Высота прыжка в целых пикселях через `seconds` после толчка.
pub fn hop_height(seconds: f32) -> f32 {
    arc(seconds / HOP_SECONDS, HOP_HEIGHT)
}

/// Отскок через `seconds` после толчка: пройденная часть пути и высота.
pub fn leap(seconds: f32) -> (f32, f32) {
    let part = (seconds / LEAP_SECONDS).clamp(0.0, 1.0);
    (part, arc(part, LEAP_HEIGHT))
}

/// Высота прыжка на своей ноте, на громкой не выше `top`. Прыжок длится ровно шаг,
/// поэтому кончается раньше следующей ноты даже на самом быстром темпе.
pub fn note_lift(pulse: Pulse, top: f32) -> f32 {
    arc(pulse.part, by_loudness(pulse, top))
}

/// На сколько точек аккорд расширяет круг фонаря.
pub fn flash(pulse: Pulse) -> f32 {
    let left = 1.0 - (pulse.age / FLASH_SECONDS).clamp(0.0, 1.0);
    (by_loudness(pulse, FLASH_SIZE) * left).round()
}

fn by_loudness(pulse: Pulse, loud: f32) -> f32 {
    if pulse.loud { loud } else { loud / 2.0 }
}

fn arc(progress: f32, height: f32) -> f32 {
    let progress = progress.clamp(0.0, 1.0);
    (4.0 * progress * (1.0 - progress) * height).round()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_item_is_touched() {
        let items = [(1, Vec2::new(10.0, 0.0)), (2, Vec2::new(-4.0, 0.0))];
        assert_eq!(touched(Vec2::ZERO, items.into_iter(), None), Some(2));
        let far = Vec2::new(0.0, 40.0);
        assert_eq!(touched(far, items.into_iter(), Some(2)), None);
    }

    #[test]
    fn touch_does_not_flicker_at_the_border() {
        let item = [(1, Vec2::ZERO)];
        let border = Vec2::new(TOUCH_DISTANCE + 1.0, 0.0);
        assert_eq!(touched(border, item.into_iter(), None), None);
        assert_eq!(touched(border, item.into_iter(), Some(1)), Some(1));
    }

    #[test]
    fn hop_starts_and_ends_on_the_ground() {
        assert_eq!(hop_height(0.0), 0.0);
        assert_eq!(hop_height(HOP_SECONDS / 2.0), HOP_HEIGHT);
        assert_eq!(hop_height(HOP_SECONDS), 0.0);
        assert_eq!(hop_height(f32::INFINITY), 0.0);
    }

    #[test]
    fn leap_lands_exactly_in_its_place() {
        assert_eq!(leap(0.0), (0.0, 0.0));
        assert_eq!(leap(LEAP_SECONDS / 2.0), (0.5, LEAP_HEIGHT));
        assert_eq!(leap(f32::INFINITY), (1.0, 0.0));
    }

    /// Удар, у которого шаг длится секунду.
    fn pulse(age: f32, loud: bool) -> Pulse {
        Pulse {
            age,
            part: age,
            is_held: false,
            loud,
        }
    }

    #[test]
    fn note_lifts_within_its_step_and_quiet_one_is_half_as_high() {
        for loud in [true, false] {
            let lifts = [0.0, 1.0, 5.0].map(|age| note_lift(pulse(age, loud), DANCE_LIFT));
            assert_eq!(lifts, [0.0; 3]);
        }
        let [loud, quiet] = [true, false].map(|loud| note_lift(pulse(0.5, loud), DANCE_LIFT));
        assert_eq!((loud, quiet), (DANCE_LIFT, DANCE_LIFT / 2.0));
        assert!(note_lift(pulse(0.5, false), SHELF_LIFT) > 0.0);
    }

    #[test]
    fn flash_starts_at_once_and_fades() {
        assert_eq!(flash(pulse(0.0, true)), FLASH_SIZE);
        assert_eq!(flash(pulse(0.0, false)), FLASH_SIZE / 2.0);
        assert!(flash(pulse(FLASH_SECONDS / 2.0, true)) < FLASH_SIZE);
        assert_eq!(flash(pulse(FLASH_SECONDS, true)), 0.0);
    }
}
