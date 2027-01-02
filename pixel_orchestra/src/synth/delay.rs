//! Насколько колонки отстают от аудиочасов. Провод даёт около 30 мс, Bluetooth — больше 200.
//! Всё, что показывают или записывают в такт, считать от [`Delay::heard`], а не от самих часов.

use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

use bevy::prelude::*;
use bevy_seedling::prelude::{Audio, AudioTime};

/// Устройство ещё ничего не сообщило.
const UNKNOWN: f32 = -1.0;
/// Доля нового замера: система сообщает задержку с дрожью в пару миллисекунд.
const FOLLOW: f32 = 0.02;

/// Пишет звуковой поток, читает игра.
#[derive(Resource, Clone)]
pub struct Delay(Arc<AtomicU32>);

impl Default for Delay {
    fn default() -> Self {
        Self(Arc::new(AtomicU32::new(UNKNOWN.to_bits())))
    }
}

impl Delay {
    /// Больше не бывает: такой замер — ошибка драйвера.
    pub const LONGEST: f64 = 0.5;

    /// От готового звука до колонок, в секундах. Пока неизвестно — ноль.
    pub fn seconds(&self) -> f64 {
        f64::from(self.get().max(0.0))
    }

    /// Момент аудиочасов, который сейчас слышит игрок.
    pub fn heard(&self, clock: &Time<Audio>) -> f64 {
        clock.now().0 - self.seconds()
    }

    fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }

    pub(super) fn measured(&self, seconds: f32) {
        let seconds = seconds.clamp(0.0, Self::LONGEST as f32);
        let before = self.get();
        let next = if before < 0.0 {
            seconds
        } else {
            before + (seconds - before) * FOLLOW
        };
        self.0.store(next.to_bits(), Ordering::Relaxed);
    }

    /// Устройство сменилось, прежний замер не годится.
    pub(super) fn forget(&self) {
        self.0.store(UNKNOWN.to_bits(), Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delay_is_steady_and_starts_anew_with_another_device() {
        let delay = Delay::default();
        assert_eq!(delay.seconds(), 0.0);
        delay.measured(0.2);
        assert!((delay.seconds() - 0.2).abs() < 1e-6);
        delay.measured(0.21);
        assert!((delay.seconds() - 0.2).abs() < 0.001);
        delay.forget();
        delay.measured(0.03);
        assert!((delay.seconds() - 0.03).abs() < 1e-6);
        delay.forget();
        delay.measured(9.0);
        assert_eq!(delay.seconds(), Delay::LONGEST);
    }
}
