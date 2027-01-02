//! Гребёнка: звук возвращается через период среза и складывается сам с собой,
//! поэтому отзывается эта нота и все её гармоники.

use super::drive::soft_clip;
use super::flush;

/// Степень двойки. При 48 кГц хватает до 24 Гц.
const LINE: usize = 2_048;
const HEADROOM: f32 = 4.0;
/// Отзвук не тянется дольше этого, в секундах: низкие ноты гудели бы вечно.
const LONGEST: f32 = 2.5;
/// Какая часть верха теряется на каждом круге.
const DAMPING: f32 = 0.25;

pub struct Comb {
    line: [f32; LINE],
    head: usize,
    sample_rate: f32,
    /// Задержка в сэмплах: нынешняя и куда она едет.
    delay: f32,
    goal: f32,
    glide: f32,
    feedback: f32,
    dull: f32,
    /// Самое громкое за последнее время.
    loud: f32,
}

impl Comb {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            line: [0.0; LINE],
            head: 0,
            sample_rate,
            delay: 0.0,
            goal: 2.0,
            glide: 1.0 - (-1.0 / (0.003 * sample_rate)).exp(),
            feedback: 0.0,
            dull: 0.0,
            loud: 0.0,
        }
    }

    pub fn set(&mut self, hz: f32, resonance: f32) {
        // Половину сэмпла добавляет потеря верха.
        self.goal =
            (self.sample_rate / hz - DAMPING / (1.0 - DAMPING)).clamp(2.0, (LINE - 3) as f32);
        if self.delay == 0.0 {
            self.delay = self.goal;
        }
        // За `LONGEST` секунд отзвук стихает на 60 дБ.
        let most = 0.001_f32.powf(self.goal / self.sample_rate / LONGEST);
        self.feedback = (0.3 + 0.68 * resonance).min(most);
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        self.delay += self.glide * (self.goal - self.delay);
        let place = (self.head + LINE) as f32 - self.delay;
        let index = place as usize;
        let part = place - index as f32;
        let (near, far) = (self.line[index % LINE], self.line[(index + 1) % LINE]);
        let echo = near + (far - near) * part;
        self.dull = flush(echo + DAMPING * (self.dull - echo));
        let y = soft_clip(x + self.feedback * self.dull, HEADROOM);
        self.line[self.head] = y;
        self.head = (self.head + 1) % LINE;
        self.loud = (self.loud * 0.9995).max(y.abs());
        y * (1.0 - 0.6 * self.feedback)
    }

    pub fn level(&self) -> f32 {
        self.loud
    }

    pub fn reset(&mut self) {
        if self.loud > 0.0 {
            self.line.fill(0.0);
        }
        (self.delay, self.dull, self.loud) = (0.0, 0.0, 0.0);
    }
}
