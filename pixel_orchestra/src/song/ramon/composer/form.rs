//! Из чего складывается трек сочинителя: стиль, тональность, форма и её части. Без ECS.

use bevy::{math::IVec2, prelude::Resource};
use serde::{Deserialize, Serialize};

use super::Part;
use crate::world::{
    ecology::Zone,
    noise::{chance, hash},
};

/// Каталог треков один и тот же при каждом запуске, чтобы понравившийся можно было найти снова.
const CATALOG: u32 = 0x0a11_ce55;
pub(crate) const LAST_TRACK: u32 = 999;
const TEMPOS: std::ops::RangeInclusive<u32> = 50..=170;
const TEMPO_STEP: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Genre {
    /// Длинные волны без ударных.
    Ambient,
    /// Ломаный ритм, дробь хэта, неровные повторы.
    Idm,
    /// Куплеты и припевы.
    Song,
    /// Ровная бочка, нарастание и дроп.
    Club,
}

impl Genre {
    pub const ALL: [Self; 4] = [Self::Ambient, Self::Idm, Self::Song, Self::Club];

    pub fn name(self) -> &'static str {
        match self {
            Self::Ambient => "Ambient",
            Self::Idm => "IDM",
            Self::Song => "Песня",
            Self::Club => "Клуб",
        }
    }

    /// Самый медленный темп стиля.
    fn bpm(self) -> u32 {
        match self {
            Self::Ambient => 56,
            Self::Idm => 84,
            Self::Song => 74,
            Self::Club => 108,
        }
    }

    /// Прибавка к густоте: в клубе ударные слышны, даже когда герой стоит.
    fn lift(self) -> f32 {
        match self {
            Self::Ambient | Self::Song => 0.05,
            Self::Idm => 0.15,
            Self::Club => 0.2,
        }
    }
}

/// Лад. Все они лежат на одних и тех же белых клавишах, разница в том, какая из них главная.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Scale {
    Major,
    Minor,
    Dorian,
    Mixolydian,
}

impl Scale {
    /// Каким ладом звучит место.
    pub fn of(place: Zone) -> Self {
        match place {
            Zone::Lawn => Self::Major,
            Zone::Park => Self::Minor,
            Zone::Wild => Self::Dorian,
            Zone::Street => Self::Mixolydian,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Major => "Мажор",
            Self::Minor => "Минор",
            Self::Dorian => "Дорийский",
            Self::Mixolydian => "Миксолид",
        }
    }

    /// Главная клавиша лада, если мажор начинается с «до».
    fn tonic(self) -> u8 {
        match self {
            Self::Major => 0,
            Self::Minor => 9,
            Self::Dorian => 2,
            Self::Mixolydian => 7,
        }
    }
}

const LETTERS: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// Тональность.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Key {
    /// Место на квинтовом круге: 0 — до мажор и ля минор, дальше по часовой стрелке.
    pub fifths: u8,
    pub scale: Scale,
}

impl Key {
    /// На сколько полутонов сдвинуть белые клавиши: от −5 до 6, чтобы музыка не уходила далеко.
    pub fn shift(self) -> i8 {
        ((self.fifths % 12 * 7 + 5) % 12) as i8 - 5
    }

    pub fn letter(self) -> &'static str {
        LETTERS[usize::from((self.fifths % 12 * 7 + self.scale.tonic()) % 12)]
    }
}

/// Что игрок выбрал в меню сочинителя. `None` — решает сам трек.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Wishes {
    /// Номер в каталоге, от единицы.
    pub track: u32,
    pub genre: Option<Genre>,
    pub key: Option<Key>,
    pub bpm: Option<u32>,
}

impl Default for Wishes {
    fn default() -> Self {
        Self {
            track: 1,
            genre: None,
            key: None,
            bpm: None,
        }
    }
}

impl Wishes {
    /// Числа из файла настроек возвращаются в свои границы.
    pub fn checked(mut self) -> Self {
        self.track = self.track.clamp(1, LAST_TRACK);
        self.bpm = self
            .bpm
            .map(|bpm| bpm.clamp(*TEMPOS.start(), *TEMPOS.end()));
        if let Some(key) = &mut self.key {
            key.fifths %= 12;
        }
        self
    }

    /// Соседний трек. Каталог замкнут в круг.
    pub fn turn(&mut self, forward: bool) {
        let step = if forward { 1 } else { LAST_TRACK - 1 };
        self.track = (self.track - 1 + step) % LAST_TRACK + 1;
    }

    /// Темп чуть быстрее или медленнее нынешнего.
    pub fn change_tempo(&mut self, faster: bool) {
        let bpm = self.bpm.unwrap_or_else(|| Plan::new(self).bpm);
        let bpm = if faster {
            bpm + TEMPO_STEP
        } else {
            bpm - TEMPO_STEP
        };
        self.bpm = Some(bpm);
        *self = self.checked();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Intro,
    Verse,
    /// Нарастание: дробь малого, фильтр открывается.
    Build,
    /// Припев или дроп: самое густое место.
    Chorus,
    /// Середина: другие аккорды и мелодия.
    Bridge,
    /// Провал: ни ударных, ни баса.
    Break,
    Outro,
}

impl Kind {
    pub fn name(self, genre: Genre) -> &'static str {
        match self {
            Self::Intro => "Вступление",
            Self::Verse if genre == Genre::Song => "Куплет",
            Self::Verse => "Тема",
            Self::Build => "Нарастание",
            Self::Chorus => match genre {
                Genre::Song => "Припев",
                Genre::Ambient => "Вершина",
                Genre::Idm | Genre::Club => "Дроп",
            },
            Self::Bridge => "Середина",
            Self::Break => "Провал",
            Self::Outro => "Конец",
        }
    }
}

/// Часть трека.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Section {
    pub kind: Kind,
    pub bars: usize,
    /// Буква в схеме: у одинаковых одни и те же аккорды и мелодия.
    pub theme: usize,
    /// Сколько раз такая часть уже была: вернувшись, она играет немного иначе.
    pub round: usize,
}

const A: usize = 0;
const B: usize = 1;
const C: usize = 2;
const D: usize = 3;

/// Части трека по порядку.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Form {
    sections: [Section; Self::LONGEST],
    count: usize,
}

impl std::ops::Deref for Form {
    type Target = [Section];

    fn deref(&self) -> &[Section] {
        &self.sections[..self.count]
    }
}

impl Form {
    const LONGEST: usize = 16;

    /// Схема собирается для каждого трека заново по правилам его стиля.
    /// `roll(n)` — каждый раз новое случайное число меньше `n`.
    fn compose(genre: Genre, mut roll: impl FnMut(usize) -> usize) -> Self {
        let empty = Section {
            kind: Kind::Intro,
            bars: 0,
            theme: A,
            round: 0,
        };
        let mut form = Self {
            sections: [empty; Self::LONGEST],
            count: 0,
        };
        match genre {
            Genre::Song => form.song(&mut roll),
            Genre::Club => form.club(&mut roll),
            Genre::Idm => form.broken(&mut roll),
            Genre::Ambient => form.waves(&mut roll),
        }
        form
    }

    fn push(&mut self, kind: Kind, bars: usize, theme: usize) {
        let round = self.iter().filter(|one| one.kind == kind).count();
        self.sections[self.count] = Section {
            kind,
            bars,
            theme,
            round,
        };
        self.count += 1;
    }

    fn song(&mut self, roll: &mut impl FnMut(usize) -> usize) {
        let way = roll(4);
        // Иногда песня начинается сразу с припева.
        if way != 1 && roll(4) == 0 {
            self.push(Kind::Chorus, 4, B);
        } else {
            self.push(Kind::Intro, 4, A);
        }
        let has_build = roll(3) > 0;
        let chorus = |form: &mut Self, theme| {
            if has_build {
                form.push(Kind::Build, 4, theme);
            }
            form.push(Kind::Chorus, 8, theme);
        };
        match way {
            // AABA, как в старых песнях.
            1 => {
                self.push(Kind::Verse, 8, A);
                self.push(Kind::Verse, [4, 8][roll(2)], A);
                self.push(Kind::Bridge, 8, B);
                chorus(self, A);
                if roll(2) == 0 {
                    self.push(Kind::Bridge, 4, B);
                    self.push(Kind::Chorus, 8, A);
                }
            }
            // Рондо: припев возвращается после каждой новой темы.
            2 => {
                self.push(Kind::Chorus, 8, B);
                self.push(Kind::Verse, 8, A);
                chorus(self, B);
                self.push([Kind::Bridge, Kind::Break][roll(2)], 8, C);
                chorus(self, B);
            }
            _ => {
                self.push(Kind::Verse, 8, A);
                chorus(self, B);
                self.push(Kind::Verse, [4, 8][roll(2)], A);
                chorus(self, B);
                let middle = [Kind::Bridge, Kind::Break][roll(2)];
                self.push(middle, [4, 8][roll(2)], C);
                // Последний припев бывает с новыми аккордами.
                chorus(self, [B, B, D][roll(3)]);
            }
        }
        self.push(Kind::Outro, 4, A);
    }

    fn club(&mut self, roll: &mut impl FnMut(usize) -> usize) {
        let drop = |form: &mut Self, bars, theme, build| {
            form.push(Kind::Build, build, theme);
            form.push(Kind::Chorus, bars, theme);
        };
        let opening = [Kind::Intro, Kind::Intro, Kind::Break][roll(3)];
        self.push(opening, [4, 8][roll(2)], A);
        self.push(Kind::Verse, 8, A);
        if roll(3) == 0 {
            self.push(Kind::Break, 4, C);
        }
        drop(self, [8, 16][roll(2)], B, [4, 8][roll(2)]);
        if roll(2) == 0 {
            self.push(Kind::Verse, 8, A);
        }
        self.push(Kind::Break, [4, 8][roll(2)], C);
        drop(self, [8, 16][roll(2)], [B, D][roll(2)], [4, 8][roll(2)]);
        if roll(2) == 0 {
            self.push(Kind::Bridge, 4, C);
            drop(self, 8, B, 4);
        }
        self.push(Kind::Outro, [4, 8][roll(2)], A);
    }

    /// Ни одна схема не похожа на другую: спокойные куски и дропы идут вперемешку.
    fn broken(&mut self, roll: &mut impl FnMut(usize) -> usize) {
        self.push([Kind::Intro, Kind::Break][roll(2)], 4, A);
        let first = roll(3);
        for index in 0..4 {
            let calm = [Kind::Verse, Kind::Bridge, Kind::Break][(first + index) % 3];
            self.push(calm, [4, 8][roll(2)], [A, C, A, D][index]);
            if index % 2 == 1 || roll(3) == 0 {
                // Дроп бывает и внезапным, без нарастания.
                if roll(3) > 0 {
                    self.push(Kind::Build, 4, B);
                }
                self.push(Kind::Chorus, [4, 8, 8][roll(3)], [B, D][roll(2)]);
            }
        }
        self.push(Kind::Outro, 4, A);
    }

    /// Волны: музыка прибывает, стоит и уходит.
    fn waves(&mut self, roll: &mut impl FnMut(usize) -> usize) {
        self.push(Kind::Intro, [4, 8][roll(2)], A);
        let count = 1 + roll(3);
        for (index, theme) in [B, D, B].into_iter().take(count).enumerate() {
            if index > 0 {
                self.push(Kind::Break, [4, 8][roll(2)], C);
            }
            if index == 0 || roll(2) == 0 {
                self.push(Kind::Verse, [8, 12][roll(2)], A);
            }
            if roll(2) == 0 {
                self.push(Kind::Build, 4, theme);
            }
            self.push(Kind::Chorus, [8, 12][roll(2)], theme);
        }
        self.push(Kind::Outro, 8, A);
    }
}

fn rotate(genre: Genre, track: u32, salt: u32, count: usize) -> usize {
    let roll = |place: i32, count: usize| {
        let part = chance(CATALOG, salt, IVec2::new(-1 - place, genre as i32));
        (part * count as f32) as usize
    };
    // Шаг без общих делителей с `count` обходит весь список.
    let is_prime_to = |step: &usize| {
        (2..=*step).all(|one| !step.is_multiple_of(one) || !count.is_multiple_of(one))
    };
    let steps: Vec<usize> = (1..count.max(2)).filter(is_prime_to).collect();
    (roll(0, count) + track as usize * steps[roll(1, steps.len())]) % count
}

/// Схема одного трека.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Plan {
    pub track: u32,
    /// Что о стиле просил игрок, когда трек начался.
    pub asked: Option<Genre>,
    pub genre: Genre,
    pub form: Form,
    pub seed: u32,
    pub bpm: u32,
    fifths: u8,
}

impl Plan {
    pub fn new(wishes: &Wishes) -> Self {
        let track = wishes.track;
        let one_of = |salt, count: usize| {
            let part = chance(CATALOG, salt, IVec2::new(track as i32, 0));
            (part * count as f32) as usize
        };
        // Каждые четыре трека подряд — четыре разных стиля.
        let block = chance(CATALOG, 1, IVec2::new(track as i32 / 4, 0));
        let own = Genre::ALL[((block * 4.0) as usize + track as usize) % 4];
        let genre = wishes.genre.unwrap_or(own);
        let mut salt = 200 + 100 * genre as u32;
        let form = Form::compose(genre, |count| {
            salt += 1;
            one_of(salt, count)
        });
        Self {
            track,
            asked: wishes.genre,
            genre,
            form,
            seed: hash(CATALOG, 3, IVec2::new(track as i32, genre as i32)),
            bpm: genre.bpm() + 2 * rotate(genre, track, 4, 16) as u32,
            // Сам трек не уходит от «до» дальше трёх шагов по кругу.
            fifths: ((rotate(genre, track, 5, 7) + 9) % 12) as u8,
        }
    }

    /// Одно из `count`. У соседних треков оно всегда разное, а весь список проходит по кругу.
    pub fn rotate(&self, salt: u32, count: usize) -> usize {
        rotate(self.genre, self.track, salt, count)
    }

    pub fn is_for(&self, wishes: &Wishes) -> bool {
        self.track == wishes.track && self.asked == wishes.genre
    }

    /// Тактов в треке.
    pub fn bars(&self) -> usize {
        self.form.iter().map(|section| section.bars).sum()
    }

    /// Номер части и такт внутри неё.
    pub fn find(&self, bar: usize) -> (usize, usize) {
        let mut left = bar;
        for (index, section) in self.form.iter().enumerate() {
            if left < section.bars {
                return (index, left);
            }
            left -= section.bars;
        }
        let last = self.form.len() - 1;
        (last, self.form[last].bars - 1)
    }

    /// Тональность: выбор игрока, иначе место на круге от трека, а лад от места прогулки.
    pub fn key(&self, wishes: &Wishes, place: Zone) -> Key {
        wishes.key.unwrap_or(Key {
            fifths: self.fifths,
            scale: Scale::of(place),
        })
    }

    /// Темп и сдвиг высоты.
    pub fn clock(&self, wishes: &Wishes) -> (u32, i8) {
        let key = self.key(wishes, Zone::Park);
        (wishes.bpm.unwrap_or(self.bpm), key.shift())
    }
}

/// Такт трека: какая это часть и далеко ли до её конца.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Moment {
    pub genre: Genre,
    pub section: Section,
    /// Такт внутри части.
    pub place: usize,
    /// Насколько густы куплеты этого трека, от 0 до 1.
    busy: f32,
}

impl Moment {
    pub fn new(plan: &Plan, bar: usize) -> Self {
        let (index, place) = plan.find(bar);
        Self {
            genre: plan.genre,
            section: plan.form[index],
            place,
            busy: plan.rotate(6, 4) as f32 / 3.0,
        }
    }

    pub fn is_last_bar(&self) -> bool {
        self.place + 1 == self.section.bars
    }

    /// Какая доля части уже прошла, от 0 до 1.
    pub fn done(&self) -> f32 {
        self.place as f32 / (self.section.bars - 1).max(1) as f32
    }

    /// Сколько партий играет. Часть задаёт основу, шаги добавляют сверху.
    pub fn density(&self, energy: f32) -> f32 {
        let lift = match self.section.kind {
            Kind::Intro => 0.25 * self.done() - 0.05,
            Kind::Verse => 0.1 + 0.15 * self.busy,
            Kind::Build => 0.15 + 0.3 * self.done(),
            // Дроп звучит целиком, даже когда герой стоит.
            Kind::Chorus => match self.genre {
                Genre::Club | Genre::Idm => 0.7,
                Genre::Song => 0.62,
                Genre::Ambient => 0.42,
            },
            Kind::Bridge => 0.22,
            Kind::Break => 0.3,
            Kind::Outro => 0.25 - 0.35 * self.done(),
        };
        0.7 * energy + lift + self.genre.lift()
    }

    /// Может ли партия играть в этой части. Части различает прежде всего то, чего в них нет.
    pub fn allows(&self, part: Part) -> bool {
        let is_beat = matches!(part, Part::Kick | Part::Snare | Part::Pulse);
        if self.genre == Genre::Ambient && is_beat {
            return false;
        }
        let is_late = self.done() >= 0.5;
        match self.section.kind {
            Kind::Intro if is_late => !matches!(part, Part::Melody | Part::Snare),
            Kind::Intro => matches!(part, Part::Chords | Part::Texture | Part::Arp),
            // Перед дропом бочка молчит целый такт: после тишины удар сильнее.
            Kind::Build => {
                part != Part::Melody
                    && !(self.is_last_bar() && matches!(part, Part::Kick | Part::Bass))
            }
            Kind::Break => !is_beat && part != Part::Bass,
            Kind::Outro if is_late => matches!(part, Part::Chords | Part::Texture | Part::Bass),
            Kind::Outro => !matches!(part, Part::Melody | Part::Snare),
            Kind::Verse | Kind::Chorus | Kind::Bridge => true,
        }
    }

    /// Во сколько раз открыт фильтр.
    pub fn light(&self) -> f32 {
        match self.section.kind {
            Kind::Intro => 0.55 + 0.35 * self.done(),
            Kind::Build => 0.5 + 1.7 * self.done(),
            Kind::Chorus => 1.7,
            Kind::Break => 0.7,
            Kind::Outro => 0.9 - 0.4 * self.done(),
            Kind::Verse | Kind::Bridge => 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wishes(track: u32, genre: Option<Genre>) -> Wishes {
        Wishes {
            track,
            genre,
            ..Wishes::default()
        }
    }

    #[test]
    fn circle_of_fifths_gives_every_key_once_and_stays_near() {
        let key = |fifths, scale| Key { fifths, scale };
        let mut shifts: Vec<_> = (0..12).map(|at| key(at, Scale::Major).shift()).collect();
        shifts.sort_unstable();
        assert_eq!(shifts, (-5..=6).collect::<Vec<_>>());
        for (fifths, major, minor) in [(0, "C", "A"), (1, "G", "E"), (3, "A", "F#"), (11, "F", "D")]
        {
            assert_eq!(key(fifths, Scale::Major).letter(), major);
            assert_eq!(key(fifths, Scale::Minor).letter(), minor);
        }
        assert_eq!(key(0, Scale::Dorian).letter(), "D");
        assert_eq!(key(1, Scale::Mixolydian).letter(), "D");
    }

    #[test]
    fn every_genre_has_a_form_with_a_beginning_a_top_and_an_end() {
        for genre in Genre::ALL {
            let mut forms = Vec::new();
            for track in 1..60 {
                let plan = Plan::new(&wishes(track, Some(genre)));
                assert_eq!(plan.genre, genre);
                assert!((28..=112).contains(&plan.bars()));
                assert_eq!(plan.form.last().unwrap().kind, Kind::Outro);
                assert!(plan.form.iter().any(|one| one.kind == Kind::Chorus));
                assert!(
                    plan.form
                        .iter()
                        .all(|one| one.bars % super::super::PHRASE == 0)
                );
                if !forms.contains(&plan.form) {
                    forms.push(plan.form);
                }
            }
            assert!(forms.len() > 20, "{genre:?}: {}", forms.len());
        }
        let genres = Genre::ALL.map(|genre| {
            let mut tracks = 4..8;
            tracks.any(|track| Plan::new(&wishes(track, None)).genre == genre)
        });
        assert_eq!(genres, [true; 4]);
    }

    #[test]
    fn catalogue_goes_round_and_wishes_stay_in_bounds() {
        let mut one = Wishes::default();
        one.turn(false);
        assert_eq!(one.track, LAST_TRACK);
        one.turn(true);
        assert_eq!(one.track, 1);
        for faster in [true, false] {
            for _ in 0..100 {
                one.change_tempo(faster);
            }
            let limit = if faster { TEMPOS.end() } else { TEMPOS.start() };
            assert_eq!(one.bpm, Some(*limit));
        }
        let broken = Wishes {
            track: 0,
            bpm: Some(9_000),
            ..one
        };
        assert_eq!(broken.checked().track, 1);
        assert_eq!(broken.checked().bpm, Some(170));
    }

    #[test]
    fn chorus_is_the_thickest_and_break_has_no_beat() {
        for genre in Genre::ALL {
            let plan = Plan::new(&wishes(2, Some(genre)));
            let moments: Vec<_> = (0..plan.bars())
                .map(|bar| Moment::new(&plan, bar))
                .collect();
            let top = |kind: Kind| {
                let bars = moments.iter().filter(|one| one.section.kind == kind);
                bars.map(|one| one.density(0.3)).fold(0.0, f32::max)
            };
            assert!(top(Kind::Chorus) > top(Kind::Verse));
            assert!(top(Kind::Verse) > top(Kind::Intro) - 0.11);
            for one in moments.iter().filter(|one| one.section.kind == Kind::Break) {
                assert!(!one.allows(Part::Kick) && !one.allows(Part::Bass));
            }
        }
    }
}
