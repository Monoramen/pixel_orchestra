//! Трафик на один миг, чтобы нарисовать его в кадре мира без окна. Только для тестов.

use bevy::math::{Rect, Vec2};

use super::{
    ROADS,
    drive::{Car, Traffic},
    lamps::{self, lamps},
    smoke::{self, Smoke},
};
use crate::{
    art::pixels::PixelSheet,
    light::{Hour, Light},
    world::{plan_at, ramon::garage::Frame},
};

/// Рисунок в кадре: высота в глубину, лист, ширина кадра, его номер и левый верхний угол.
pub type Standing = (f32, PixelSheet, usize, usize, Vec2);

pub struct Moment {
    pub hour: Hour,
    pub standing: Vec<Standing>,
    pub shadows: Vec<(PixelSheet, Vec2)>,
    pub lights: Vec<Light>,
}

impl Moment {
    /// Первый миг, когда рядом с `middle` есть машина, которая подходит под `wish`.
    pub fn find(middle: Vec2, hour: Hour, wind: Vec2, wish: impl Fn(&Car) -> bool) -> Self {
        const FRAME: f32 = 1.0 / 30.0;
        let hero = plan_at(middle);
        let (mut traffic, mut smoke) = (Traffic::default(), Smoke::default());
        for frame in 0..30 * 600 {
            traffic.advance(&ROADS, FRAME, hero, false);
            let cars = || traffic.cars.iter().map(|car| (car, car.pose(&ROADS)));
            smoke.advance(FRAME, cars(), wind, 0.0);
            let is_right = cars().any(|(car, pose)| {
                wish(car) && pose.spot(0.0, 0.0).distance(middle) < 190.0 && frame > 90
            });
            if is_right {
                break;
            }
        }
        let mut moment = Self {
            hour,
            standing: Vec::new(),
            shadows: Vec::new(),
            lights: Vec::new(),
        };
        let corner = |rect: Rect| Vec2::new(rect.min.x, rect.max.y);
        for car in &traffic.cars {
            let pose = car.pose(&ROADS);
            let frame = Frame::new(car.make, pose.heading);
            for (index, (strip, floor)) in frame.strips(&pose).enumerate() {
                let wide = strip.width() as usize;
                let sheet = frame.sheet.clone();
                moment
                    .standing
                    .push((floor, sheet, wide, index, corner(strip)));
            }
            let under = corner(frame.shadow_rect(&pose));
            moment.shadows.push((frame.shadow, under));
            let lit = lamps(car, &pose);
            let glows = lamps::glows(car, &pose, &lit, hour).into_iter();
            for lamp in lit {
                let half = lamps::SIDE as f32 / 2.0;
                let corner = lamp.place + Vec2::new(-half, half);
                let index = lamp.kind as usize;
                let piece = (lamp.floor, lamps::sheet(), lamps::SIDE, index, corner);
                moment.standing.push(piece);
            }
            moment
                .lights
                .extend(glows.map(|(place, glow)| glow.shine(place)));
        }
        for puff in &smoke.puffs {
            let mut sheet = smoke::sheet();
            let alphas = sheet.rgba.iter_mut().skip(3).step_by(4);
            alphas.for_each(|alpha| *alpha = (f32::from(*alpha) * puff.alpha()) as u8);
            let half = smoke::SIDE as f32 / 2.0;
            let corner = puff.middle() + Vec2::new(-half, half);
            let floor = puff.ground.y - 1.0;
            let piece = (floor, sheet, smoke::SIDE, puff.frame(), corner);
            moment.standing.push(piece);
        }
        moment
    }
}
