//! Небо: какая сейчас погода и сколько чего в воздухе. Без ECS.

use bevy::{math::Vec2, prelude::Resource};

use super::{
    clouds::Shade,
    season::{Season, Year},
};
use crate::{
    art::foliage::Foliage,
    world::{Biome, noise},
};

/// Сколько секунд держится погода: от и до.
const SHORTEST: f32 = 50.0;
const LONGEST: f32 = 100.0;
/// Прогулка начинается с солнца, но первую перемену долго ждать не нужно.
const FIRST: f32 = 40.0;
/// Осадки начинаются, только когда тучи уже собрались, и кончаются раньше, чем тучи разойдутся.
const THICK_CLOUDS: f32 = 0.7;
const LAST_DROPS: f32 = 0.3;
/// За сколько секунд снегопад укрывает землю и за сколько снег тает сам, под дождём и на солнце.
const SNOW_LIES: f32 = 40.0;
const SNOW_MELTS: f32 = 90.0;
const RAIN_MELTS: f32 = 15.0;
const SUN_MELTS: f32 = 45.0;
/// За сколько секунд дождя земля промокает и за сколько сохнет под тучами и на солнце.
const RAIN_SOAKS: f32 = 35.0;
const CLOUDS_DRY: f32 = 150.0;
const SUN_DRIES: f32 = 90.0;
/// Талая вода: столько влаги даёт весь растаявший снег.
const MELTWATER: f32 = 0.7;
/// На морозе снег почти не тает.
const FROST_KEEPS: f32 = 0.1;
/// Куда дует ветер: вправо и немного к зрителю.
const WAY: Vec2 = Vec2::new(0.98, -0.2);
/// Скорость теней от облаков в тихую погоду и прибавка от сильного ветра, пикселей в секунду.
const CLOUD_SPEED: f32 = 5.0;
const CLOUD_RUSH: f32 = 30.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weather {
    Sun,
    Clouds,
    Wind,
    Rain,
    Snow,
}

impl Weather {
    pub const ALL: [Self; 5] = [Self::Sun, Self::Clouds, Self::Wind, Self::Rain, Self::Snow];

    pub fn name(self) -> &'static str {
        match self {
            Self::Sun => "Солнце",
            Self::Clouds => "Облака",
            Self::Wind => "Ветер",
            Self::Rain => "Дождь",
            Self::Snow => "Снег",
        }
    }

    /// Слово из командной строки: `cargo run -- rain`.
    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            "sun" => Some(Self::Sun),
            "clouds" => Some(Self::Clouds),
            "wind" => Some(Self::Wind),
            "rain" => Some(Self::Rain),
            "snow" => Some(Self::Snow),
            _ => None,
        }
    }

    /// Та же погода в этой местности: на тёплом пляже вместо снега дождь.
    fn at(self, biome: Biome) -> Self {
        match (self, biome) {
            (Self::Snow, Biome::Beach) => Self::Rain,
            _ => self,
        }
    }

    /// Чем чаще погода, тем больше число.
    fn weight(self) -> f32 {
        match self {
            Self::Sun => 3.0,
            _ => 2.0,
        }
    }

    fn air(self) -> Air {
        let air = |cover, rain, snow, wind| Air {
            cover,
            rain,
            snow,
            wind,
        };
        match self {
            Self::Sun => air(0.22, 0.0, 0.0, 0.05),
            Self::Clouds => air(0.7, 0.0, 0.0, 0.2),
            Self::Wind => air(0.45, 0.0, 0.0, 1.0),
            Self::Rain => air(1.0, 1.0, 0.0, 0.35),
            Self::Snow => air(0.78, 0.0, 1.0, 0.2),
        }
    }
}

/// Сколько чего в воздухе, всё от 0 до 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Air {
    /// Какую часть земли закрывают облака.
    pub cover: f32,
    pub rain: f32,
    pub snow: f32,
    pub wind: f32,
}

#[derive(Resource, Debug, Clone)]
pub struct Sky {
    seed: u32,
    weather: Weather,
    /// Сколько раз погода уже менялась.
    changes: i32,
    /// Секунд до следующей перемены.
    left: f32,
    /// Погоду выбрал игрок, сама она не меняется.
    fixed: bool,
    /// Без года всегда лето, а снег идёт и летом: так в мире с лесом и пляжем.
    year: Option<Year>,
    /// Время года выбрал игрок: год стоит.
    held: Option<Season>,
    air: Air,
    /// Сколько снега лежит на земле, от 0 до 1.
    lying: f32,
    /// Насколько промокла земля, от 0 до 1.
    wet: f32,
    drift: Vec2,
    time: f32,
}

impl Sky {
    /// `fixed` — погода, которая не меняется, для проверки.
    pub fn new(seed: u32, fixed: Option<Weather>) -> Self {
        let weather = fixed.unwrap_or(Weather::Sun);
        Self {
            seed,
            weather,
            changes: 0,
            left: FIRST,
            fixed: fixed.is_some(),
            year: None,
            held: None,
            air: Weather::Sun.air(),
            lying: 0.0,
            wet: 0.0,
            drift: Vec2::ZERO,
            time: 0.0,
        }
    }

    pub fn with_year(mut self, year: Year) -> Self {
        self.year = Some(year);
        self
    }

    /// Погода, которую выбрал игрок. `None` — меняется сама.
    pub fn chosen_weather(&self) -> Option<Weather> {
        self.fixed.then_some(self.weather)
    }

    pub fn choose_weather(&mut self, weather: Option<Weather>) {
        self.fixed = weather.is_some();
        self.weather = weather.unwrap_or(self.weather);
        self.left = FIRST;
    }

    /// Сменяются ли здесь времена года.
    pub fn has_year(&self) -> bool {
        self.year.is_some()
    }

    /// Время года, которое выбрал игрок. `None` — год идёт сам.
    pub fn chosen_season(&self) -> Option<Season> {
        self.held
    }

    /// Без выбора год идёт дальше с того места, где стоял.
    pub fn choose_season(&mut self, season: Option<Season>) {
        if self.has_year() {
            self.held = season;
            self.year = season.map(Year::new).or(self.year);
        }
    }

    pub fn foliage(&self) -> Foliage {
        self.year.map(Year::foliage).unwrap_or_default()
    }

    pub(crate) fn is_winter(&self) -> bool {
        self.year.is_some_and(Year::is_winter)
    }

    /// Эта погода здесь и сейчас. Выбранную игроком время года не меняет.
    fn in_season(&self, weather: Weather, biome: Biome) -> Weather {
        let weather = match self.year.filter(|_| !self.fixed) {
            Some(year) => match (weather, year.is_frosty()) {
                (Weather::Rain, true) => Weather::Snow,
                (Weather::Snow, false) => Weather::Rain,
                _ => weather,
            },
            None => weather,
        };
        weather.at(biome)
    }

    pub fn air(&self) -> Air {
        self.air
    }

    /// Сколько снега лежит, от 0 до 1.
    pub fn lying(&self) -> f32 {
        self.lying
    }

    /// Насколько промокла земля, от 0 до 1. Лужи высыхают медленнее, чем кончается дождь.
    pub fn wet(&self) -> f32 {
        self.wet
    }

    pub fn time(&self) -> f32 {
        self.time
    }

    /// Ветер прямо сейчас, вместе с порывом. Длина от 0 до 1.
    pub fn wind(&self) -> Vec2 {
        let gust = |salt, seconds: f32| {
            let moment = (self.time * 60.0) as i32;
            noise::smooth(self.seed, salt, (moment, 0).into(), seconds * 60.0)
        };
        let gust = 0.7 * gust(91, 2.6) + 0.3 * gust(92, 0.8);
        WAY.normalize() * self.air.wind * (0.4 + 0.6 * gust)
    }

    /// Где сейчас тени облаков.
    pub fn shade(&self) -> Shade {
        Shade::new(self.air.cover, self.drift.floor().as_ivec2())
    }

    pub fn advance(&mut self, seconds: f32, biome: Biome) {
        self.time += seconds;
        if self.held.is_none()
            && let Some(year) = &mut self.year
        {
            year.advance(seconds);
        }
        if !self.fixed {
            self.left -= seconds;
            if self.left <= 0.0 {
                self.change(biome);
            }
        }
        let goal = self.in_season(self.weather, biome).air();
        let air = &mut self.air;
        let falling = air.rain.max(air.snow);
        if goal.cover > air.cover || falling < LAST_DROPS {
            approach(&mut air.cover, goal.cover, seconds / 9.0);
        }
        let ready = |amount: f32| {
            if air.cover > THICK_CLOUDS {
                amount
            } else {
                0.0
            }
        };
        let (rain, snow) = (ready(goal.rain), ready(goal.snow));
        approach(&mut air.rain, rain, seconds / 6.0);
        approach(&mut air.snow, snow, seconds / 8.0);
        approach(&mut air.wind, goal.wind, seconds / 5.0);

        let warmth = match self.year {
            Some(year) if year.is_frosty() => FROST_KEEPS,
            _ => 1.0,
        };
        let melting = if air.snow > 0.1 {
            0.0
        } else {
            1.0 / SNOW_MELTS
        };
        let change = melting + air.rain / RAIN_MELTS + (1.0 - air.cover) / SUN_MELTS;
        let change = air.snow / SNOW_LIES - change * warmth;
        let before = self.lying;
        self.lying = (self.lying + change * seconds).clamp(0.0, 1.0);

        let melted = (before - self.lying).max(0.0) * MELTWATER;
        let drying = (1.0 - air.rain) * (1.0 / CLOUDS_DRY + (1.0 - air.cover) / SUN_DRIES);
        let change = (air.rain / RAIN_SOAKS - drying) * seconds;
        self.wet = (self.wet + change + melted).clamp(0.0, 1.0);

        let speed = CLOUD_SPEED + CLOUD_RUSH * self.air.wind;
        self.drift += WAY.normalize() * speed * seconds;
    }

    /// Следующая погода: любая, кроме нынешней. В одном мире порядок всегда одинаков.
    fn change(&mut self, biome: Biome) {
        self.changes += 1;
        let at = (self.changes, 0).into();
        let now = self.in_season(self.weather, biome);
        let others = Weather::ALL
            .into_iter()
            .filter(|next| self.in_season(*next, biome) != now);
        let total: f32 = others.clone().map(Weather::weight).sum();
        let mut dice = noise::chance(self.seed, 93, at) * total;
        self.weather = others
            .clone()
            .find(|next| {
                dice -= next.weight();
                dice < 0.0
            })
            .unwrap_or(Weather::Sun);
        self.left = SHORTEST + (LONGEST - SHORTEST) * noise::chance(self.seed, 94, at);
    }

    /// Выглядывает солнце, и проходит столько секунд.
    #[cfg(test)]
    pub fn clear_up(&mut self, seconds: f32) {
        if seconds > 0.0 {
            self.weather = Weather::Sun;
        }
        for _ in 0..(seconds / 0.05) as usize {
            self.advance(0.05, Biome::Forest);
        }
    }

    /// Погода, которая стоит уже давно.
    #[cfg(test)]
    pub fn settled(weather: Weather) -> Self {
        let mut sky = Self::new(1, Some(weather));
        for _ in 0..1200 {
            sky.advance(0.05, Biome::Forest);
        }
        sky
    }
}

fn approach(value: &mut f32, goal: f32, step: f32) {
    *value += (goal - *value).clamp(-step, step);
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 0.05;

    #[test]
    fn every_weather_comes_and_nothing_jumps() {
        let mut sky = Sky::new(42, None);
        let mut met = Vec::new();
        let mut before = sky.air();
        for _ in 0..(30.0 * 60.0 / FRAME) as usize {
            sky.advance(FRAME, Biome::Forest);
            if met.last() != Some(&sky.weather) {
                met.push(sky.weather);
            }
            let air = sky.air();
            for (now, before) in [
                (air.cover, before.cover),
                (air.rain, before.rain),
                (air.snow, before.snow),
                (air.wind, before.wind),
            ] {
                assert!((0.0..=1.0).contains(&now) && (now - before).abs() < 0.02);
            }
            assert!(air.rain.max(air.snow) < 0.02 || air.cover > 0.6, "{air:?}");
            assert!(sky.wind().length() <= 1.0);
            before = air;
        }
        assert_eq!(met[0], Weather::Sun);
        for weather in Weather::ALL {
            assert!(met.contains(&weather), "{weather:?} не наступает");
        }
    }

    #[test]
    fn snow_covers_the_forest_and_melts_in_the_sun() {
        let mut sky = Sky::settled(Weather::Snow);
        assert!(sky.lying() > 0.95);
        sky.weather = Weather::Sun;
        for _ in 0..(60.0 / FRAME) as usize {
            sky.advance(FRAME, Biome::Forest);
        }
        assert_eq!(sky.lying(), 0.0);
    }

    #[test]
    fn ground_soaks_in_the_rain_and_dries_long_after_it() {
        let mut sky = Sky::settled(Weather::Rain);
        assert!(sky.wet() > 0.95);
        sky.weather = Weather::Sun;
        let mut wait = |seconds: f32| {
            for _ in 0..(seconds / FRAME) as usize {
                sky.advance(FRAME, Biome::Forest);
            }
            (sky.air().rain, sky.wet())
        };
        let (rain, wet) = wait(20.0);
        assert!(rain == 0.0 && wet > 0.5, "{rain}, {wet}");
        assert_eq!(wait(150.0).1, 0.0);
    }

    #[test]
    fn chosen_weather_and_season_stay_until_they_are_let_go() {
        let mut sky = Sky::new(42, None).with_year(Year::new(Season::Summer));
        sky.choose_weather(Some(Weather::Rain));
        sky.choose_season(Some(Season::Winter));
        let year = sky.year;
        for _ in 0..(600.0 / FRAME) as usize {
            sky.advance(FRAME, Biome::Forest);
        }
        assert_eq!(sky.chosen_weather(), Some(Weather::Rain));
        assert_eq!((sky.air().rain, sky.year), (1.0, year));

        sky.choose_weather(None);
        sky.choose_season(None);
        assert_eq!(sky.year, year, "год продолжается, а не начинается заново");
        for _ in 0..(120.0 / FRAME) as usize {
            sky.advance(FRAME, Biome::Forest);
        }
        assert_ne!(sky.year, year);
        assert!(sky.changes > 0);
    }

    #[test]
    fn it_never_snows_on_the_beach() {
        let mut sky = Sky::new(1, Some(Weather::Snow));
        for _ in 0..600 {
            sky.advance(FRAME, Biome::Beach);
            assert_eq!(sky.air().snow, 0.0);
        }
        assert_eq!((sky.air().rain, sky.lying()), (1.0, 0.0));
    }
}
