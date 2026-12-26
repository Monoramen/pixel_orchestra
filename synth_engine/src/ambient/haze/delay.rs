//! Дилей в темп: повторы звучат по очереди слева и справа.

use super::filters::{Band, soft_clip};
use super::lines::{DelayBank, Taps};
use crate::dsp::flush;

/// Время в четвертях. Восьмая с точкой — три шага сетки.
const BEATS: f32 = 0.75;
/// Насколько каждый повтор тише прошлого. Меньше 1.
const FEEDBACK: f32 = 0.5;
const HPF: f32 = 220.0;
const LPF: f32 = 4500.0;
/// Уровень повторов. Прямой звук остаётся как был.
const WET: f32 = 0.5;

/// Самый медленный темп движка.
const SLOWEST_BPM: f32 = 20.0;
/// За столько секунд звук переходит к новому времени, если сменился темп.
const FADE_SECONDS: f32 = 0.03;

pub(crate) struct PingPong {
    rate: f32,
    lines: DelayBank<2>,
    tempo: f32,
    /// Прежнее и нынешнее место чтения.
    taps: [Taps<1>; 2],
    /// 1 — слышно только нынешнее.
    fade: f32,
    fade_step: f32,
    back: [f32; 2],
    tone: [Band; 2],
}

impl PingPong {
    /// Выделяет всю память сразу, поэтому создавать вне звукового потока.
    pub(crate) fn new(rate: f32) -> Self {
        Self {
            rate,
            lines: DelayBank::new((BEATS * 60.0 / SLOWEST_BPM * rate).ceil() as usize),
            tempo: 0.0,
            taps: [Taps::new([2.0]), Taps::new([2.0])],
            fade: 1.0,
            fade_step: 1.0 / (FADE_SECONDS * rate),
            back: [0.0; 2],
            tone: std::array::from_fn(|_| Band::new(rate, HPF, LPF)),
        }
    }

    /// Добавляет повторы к прямому звуку.
    pub(crate) fn process(&mut self, left: &mut [f32], right: &mut [f32], tempo: f32) {
        self.set_tempo(tempo);
        for (l, r) in left.iter_mut().zip(right) {
            let [wet_l, wet_r] = self.repeat([*l, *r]);
            *l += WET * wet_l;
            *r += WET * wet_r;
        }
    }

    /// Пока идёт прошлый переход, новый темп ждёт.
    fn set_tempo(&mut self, bpm: f32) {
        if bpm == self.tempo || self.fade < 1.0 {
            return;
        }
        if self.tempo > 0.0 {
            self.fade = 0.0;
        }
        self.tempo = bpm;
        let delay = BEATS * 60.0 / bpm.max(SLOWEST_BPM) * self.rate;
        self.taps.swap(0, 1);
        self.taps[1] = Taps::new([delay]);
    }

    #[inline]
    fn repeat(&mut self, [left, right]: [f32; 2]) -> [f32; 2] {
        // Вход идёт только в левую линию: иначе звук из середины не ходил бы по сторонам.
        let input = [0.5 * (left + right) + self.back[0], self.back[1]];
        self.lines.write(input.map(|x| {
            if x.is_finite() {
                flush(soft_clip(x))
            } else {
                0.0
            }
        }));
        let mut out: [f32; 2] = std::array::from_fn(|i| self.lines.read(i, &self.taps[1], 0));
        if self.fade < 1.0 {
            for (i, out) in out.iter_mut().enumerate() {
                let old = self.lines.read(i, &self.taps[0], 0);
                *out = old + (*out - old) * self.fade;
            }
            self.fade = (self.fade + self.fade_step).min(1.0);
        }
        self.back = [out[1] * FEEDBACK, out[0] * FEEDBACK];
        std::array::from_fn(|i| self.tone[i].process(out[i]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeats_keep_the_tempo_and_change_sides() {
        let mut delay = PingPong::new(48_000.0);
        delay.set_tempo(90.0);
        let step = (BEATS * 60.0 / 90.0 * 48_000.0) as usize;
        // Звук ровно из середины.
        let out: Vec<_> = (0..4 * step)
            .map(|i| delay.repeat([if i == 0 { 0.9 } else { 0.0 }; 2]))
            .collect();
        let peak = |from: usize, side: usize| {
            out[from..from + 200]
                .iter()
                .fold(0.0_f32, |p, x| p.max(x[side].abs()))
        };
        assert_eq!(peak(step - 300, 0), 0.0);
        let [first, second, third] = [1, 2, 3].map(|n| peak(n * step - 1, (n + 1) % 2));
        assert!(first > second && second > third && third > 0.01);
        assert_eq!(peak(step - 1, 1), 0.0);
        assert!(peak(2 * step - 1, 0) < 0.01);
    }

    #[test]
    fn new_tempo_does_not_click() {
        let mut delay = PingPong::new(48_000.0);
        let mut steepest = [0.0_f32; 2];
        let mut last = 0.0;
        for i in 0..120_000 {
            delay.set_tempo(if i < 90_000 { 90.0 } else { 100.0 });
            let x = 0.5 * (std::f32::consts::TAU * 300.0 * i as f32 / 48_000.0).sin();
            let [left, _] = delay.repeat([x, x]);
            if i > 60_000 {
                let steepest = &mut steepest[usize::from(i >= 90_000)];
                *steepest = steepest.max((left - last).abs());
            }
            last = left;
        }
        assert!(steepest[1] < 1.6 * steepest[0], "{steepest:?}");
    }
}
