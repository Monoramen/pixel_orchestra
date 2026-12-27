//! Стереохорус и короткая комната после кабинета, до панорамы.

use crate::{ambient::Hall, dsp::smooth::Smooth};
use std::f32::consts::TAU;

pub(super) struct GuitarFx {
    rate: f32,
    delay: Box<[f32]>,
    cursor: usize,
    phase: f64,
    room: Hall,
    remaining: usize,
    chorus: Smooth,
    reverb: Smooth,
    levels: Option<(f32, f32)>,
}

impl GuitarFx {
    pub fn new(rate: f32) -> Self {
        let rate = rate.min(384_000.0);
        Self {
            rate,
            delay: vec![0.0; (rate * 0.025).ceil() as usize].into_boxed_slice(),
            cursor: 0,
            phase: 0.0,
            room: Hall::with_decay(rate, 0.95),
            remaining: 0,
            chorus: Smooth::with_time(0.012, rate),
            reverb: Smooth::with_time(0.012, rate),
            levels: None,
        }
    }

    pub fn set(&mut self, chorus: f32, reverb: f32) {
        let level = |x: f32| {
            if x.is_finite() {
                x.clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        self.levels = Some((level(chorus), level(reverb)));
    }

    pub fn update(&mut self, crunch: f32) {
        let clean = (1.0 - 2.5 * crunch).max(0.0);
        let (chorus, reverb) = self.levels.unwrap_or((0.14 * clean, 0.17 * clean));
        self.chorus.set(chorus);
        self.reverb.set(reverb);
    }

    pub fn reset(&mut self) {
        self.delay.fill(0.0);
        self.room.reset();
        self.remaining = 0;
        self.chorus.reset();
        self.reverb.reset();
    }

    pub fn is_silent(&self) -> bool {
        self.remaining == 0
    }

    pub fn process(&mut self, x: f32) -> (f32, f32) {
        let chorus = self.chorus.next();
        let reverb = self.reverb.next();
        if chorus == 0.0 && reverb == 0.0 {
            if !self.is_silent() {
                self.reset();
            }
            return (x, x);
        }
        if x != 0.0 {
            self.remaining = (2.0 * self.rate) as usize;
        } else if self.is_silent() {
            return (x, x);
        }

        self.delay[self.cursor] = x;
        let len = self.delay.len();
        let tap = |seconds: f32| {
            let back = self.rate * seconds;
            let i = (self.cursor + len - back as usize) % len;
            let j = (i + len - 1) % len;
            self.delay[i] + (self.delay[j] - self.delay[i]) * back.fract()
        };
        // Разные задержки и четверть периода между каналами сохраняют ширину на длинной ноте.
        let (sin, cos) = (TAU * self.phase as f32).sin_cos();
        let mut l = [x + chorus * tap(0.014 + 0.0018 * sin)];
        let mut r = [x + chorus * tap(0.019 + 0.0018 * cos)];
        self.cursor = (self.cursor + 1) % len;
        self.phase = (self.phase + 0.73 / f64::from(self.rate)).fract();
        self.room.process(&mut l, &mut r, reverb);
        self.remaining -= 1;
        if self.is_silent() {
            self.reset();
        }
        (l[0], r[0])
    }
}
