//! Партии сочинителя: рисунки аккордов, баса, арпеджио, мелодии и ударных на один такт. Без ECS.

use super::{super::*, *};
use crate::groovebox::guitar::{self, Quality};

/// Каким бывает дроп. Второй в треке всегда другой, чем первый.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Drop {
    /// Играют все.
    Full,
    /// Вдвое медленнее: малый один на такт, бас качается.
    Half,
    /// Аккорды отступают, ведёт бас.
    Bass,
    /// Ломаный барабанный рисунок.
    Breaks,
}

/// Как берут аккорд.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Strum {
    /// Тянется весь такт.
    Hold,
    /// Голоса вступают по одному и остаются.
    Broken,
    /// Короткие удары со сбивкой.
    Stabs,
    /// Между долями.
    Offbeat,
    /// Ровные восьмые.
    Pulse,
}

impl Strum {
    pub fn is_short(self) -> bool {
        matches!(self, Self::Stabs | Self::Offbeat | Self::Pulse)
    }
}

/// Кто в куплете молчит, чтобы было чего ждать в припеве.
fn resting(cast: usize) -> Option<Part> {
    match cast {
        0 => None,
        1 => Some(Part::Arp),
        2 => Some(Part::Melody),
        _ => Some(Part::Chords),
    }
}

impl Composer {
    pub(super) fn drop(&self, moment: &Moment) -> Option<Drop> {
        const DROPS: [Drop; 4] = [Drop::Full, Drop::Half, Drop::Bass, Drop::Breaks];
        let has_drops = matches!(moment.genre, Genre::Club | Genre::Idm);
        (has_drops && moment.section.kind == Kind::Chorus)
            .then(|| DROPS[(self.plan.rotate(30, 4) + moment.section.round) % 4])
    }

    pub(super) fn strum(&self, moment: &Moment) -> Strum {
        const ALL: [Strum; 5] = [
            Strum::Hold,
            Strum::Stabs,
            Strum::Broken,
            Strum::Offbeat,
            Strum::Pulse,
        ];
        let calm = [Strum::Hold, Strum::Broken][self.pick(31, moment.section.theme, 2)];
        match moment.section.kind {
            _ if moment.genre == Genre::Ambient => calm,
            Kind::Intro | Kind::Break | Kind::Outro => calm,
            Kind::Build => Strum::Pulse,
            _ => ALL[(self.plan.rotate(32, 5) + moment.section.theme) % 5],
        }
    }

    pub(super) fn page(&self, density: f32) -> Page {
        let moment = self.moment();
        let is_idle = moment.section.kind == Kind::Verse && density > 0.35;
        Page {
            steps: (0..LOOP_STEPS).map(|_| Vec::new()).collect(),
            density,
            moment,
            resting: resting(self.plan.rotate(33, 4)).filter(|_| is_idle),
            swing: match moment.genre {
                Genre::Ambient => 0.0,
                // Почти ровно, слегка вразвалку или с настоящим свингом.
                _ => [0.0, 0.14, 0.3][self.plan.rotate(34, 3)],
            },
        }
    }

    pub(super) fn chords(&self, page: &mut Page) {
        let moment = page.moment;
        let is_end = moment.section.kind == Kind::Outro && moment.is_last_bar();
        // Последний аккорд трека короткий: его хвост стихает до следующего трека.
        let end = if is_end { 4 } else { LOOP_STEPS };
        // В басовом дропе от аккордов остаётся первый удар фразы.
        let strum = match self.drop(&moment) {
            Some(Drop::Bass) if moment.place % 2 == 1 => return,
            Some(Drop::Bass) => Strum::Stabs,
            _ => self.strum(&moment),
        };
        let stabs = [
            [0, 3, 6, 10],
            [0, 3, 8, 11],
            [0, 6, 8, 14],
            [2, 5, 10, 13],
            [0, 5, 7, 12],
        ][self.pick(35, moment.section.theme, 5)];
        let eighths: Vec<usize> = (0..LOOP_STEPS).step_by(2).collect();
        let (starts, length): (&[usize], f64) = match strum {
            Strum::Hold if page.density > 0.6 && self.chance(2, moment.section.theme, 0) < 0.5 => {
                (&[0, 10], 16.0)
            }
            Strum::Hold | Strum::Broken => (&[0], 16.0),
            Strum::Stabs => (&stabs, 1.6),
            Strum::Offbeat => (&[2, 6, 10, 14], 1.3),
            Strum::Pulse => (&eighths, 1.1),
        };
        // Каждый трек берёт аккорды в своей октаве.
        let octave = [0, 0, 12][self.plan.rotate(36, 3)];
        for start in starts.iter().filter(|start| **start < end) {
            for (index, key) in self.voices.iter().enumerate() {
                let (step, late) = match strum {
                    Strum::Broken => ((start + 2 * index) % end, 0.0),
                    Strum::Hold => (*start, 0.07 * index as f64),
                    _ => (*start, 0.02 * index as f64),
                };
                let length = length.min((end - step) as f64);
                let force = if start % 4 == 0 { 0.65 } else { 0.55 };
                page.play(Part::Chords, key + octave, force, step, late, length);
            }
        }
    }

    /// Гитара: бой или перебор по настоящим аппликатурам. `crunch` — хрипит, тогда аккорды из двух ступеней.
    pub(super) fn strum_guitar(&self, page: &mut Page, root: u8, crunch: bool) {
        /// Шаг и вверх ли идёт рука.
        type Strokes = &'static [(usize, bool)];
        const STRUMS: [Strokes; 5] = [
            &[
                (0, false),
                (3, false),
                (6, true),
                (8, false),
                (11, false),
                (14, true),
            ],
            &[
                (0, false),
                (4, false),
                (6, true),
                (10, true),
                (12, false),
                (14, true),
            ],
            &[(0, false), (6, true), (8, false), (14, true)],
            &[(2, true), (6, true), (10, true), (14, true)],
            &[(0, false), (3, true), (6, false), (10, false), (13, true)],
        ];
        /// Какую струну щиплет палец на каждой восьмой, считая от баса.
        const PICKING: [[usize; 8]; 3] = [
            [0, 2, 3, 4, 1, 3, 2, 3],
            [0, 1, 2, 3, 4, 3, 2, 1],
            [0, 3, 2, 4, 1, 3, 4, 2],
        ];
        /// На столько шагов рука опаздывает от струны к струне.
        const BETWEEN_STRINGS: f64 = 0.09;

        let moment = page.moment;
        let theme = moment.section.theme;
        let degree = WHITE.iter().position(|key| *key == root).unwrap_or(0);
        let quality = match root {
            _ if crunch => Quality::Power,
            2 | 4 | 9 => Quality::Minor,
            _ => Quality::Major,
        };
        let keys = crate::phrases::keys_of(guitar::keys(guitar::shape(degree, quality)));
        let keys: Vec<u8> = keys.collect();
        let is_calm = moment.genre == Genre::Ambient
            || matches!(moment.section.kind, Kind::Intro | Kind::Break | Kind::Outro);
        let is_end = moment.section.kind == Kind::Outro && moment.is_last_bar();
        let is_picked = !crunch && (is_calm || self.pick(54, theme, 3) == 0);
        if is_picked && !is_end {
            let order = PICKING[self.pick(55, theme, PICKING.len())];
            for (index, string) in order.into_iter().enumerate() {
                // Восьмые собраны по три, три и две: на первой палец бьёт сильнее.
                let force = if index % 3 == 0 { 0.74 } else { 0.54 };
                let length = if string == 0 { 14.0 } else { 6.0 };
                let key = keys[string % keys.len()];
                page.play(Part::Chords, key, force, index * 2, 0.0, length);
            }
            return;
        }
        let steady: Vec<_> = (0..8).map(|index| (2 * index, false)).collect();
        let strokes: &[(usize, bool)] = match moment.section.kind {
            _ if is_calm => &[(0, false)],
            // Перед дропом струны бьют ровными восьмыми.
            Kind::Build => &steady,
            _ => STRUMS[(self.plan.rotate(56, STRUMS.len()) + theme) % STRUMS.len()],
        };
        for (index, (step, up)) in strokes.iter().enumerate() {
            let end = strokes.get(index + 1).map_or(LOOP_STEPS, |next| next.0);
            let end = if is_end { 4 } else { end };
            for late in 0..keys.len() {
                let string = if *up { keys.len() - 1 - late } else { late };
                let late = BETWEEN_STRINGS * late as f64;
                let force = if step % 8 == 0 { 0.75 } else { 0.55 };
                let length = (end - step) as f64 - late - 0.1;
                page.play(Part::Chords, keys[string], force, *step, late, length);
            }
        }
    }

    pub(super) fn texture(&self, page: &mut Page, mood: &Mood) {
        let moment = page.moment;
        if moment.section.kind == Kind::Outro && moment.is_last_bar() {
            return;
        }
        // Дождь капает чаще.
        let drops = 1 + self.plan.rotate(37, 4) + (4.0 * mood.rain).round() as usize;
        let turn = 3 + self.pick(3, self.bar, LOOP_STEPS);
        for (index, step) in spread(drops, turn).enumerate() {
            let voice = self.pick(4, self.bar * LOOP_STEPS + index, self.voices.len());
            let force = 0.35 + 0.3 * self.chance(5, self.bar, index);
            let key = self.voices[voice] + 24;
            page.play(Part::Texture, key, force, step, 0.0, 3.0);
        }
    }

    pub(super) fn bass(&self, page: &mut Page, root: u8) {
        // Рисунки: шаг и на сколько полутонов выше основного тона.
        const LINES: [&[(usize, u8)]; 9] = [
            &[(0, 0), (8, 0)],
            &[(2, 0), (6, 0), (10, 0), (14, 0)],
            &[(0, 0), (3, 0), (6, 12), (8, 0), (11, 0), (14, 12)],
            &[(0, 0), (6, 0), (10, 0)],
            &[(0, 0), (3, 0), (6, 0), (9, 0), (12, 0), (14, 12)],
            &[
                (0, 0),
                (2, 12),
                (4, 0),
                (6, 12),
                (8, 0),
                (10, 12),
                (12, 0),
                (14, 12),
            ],
            &[(0, 0), (7, 0), (8, 12), (14, 0)],
            &[(0, 0), (4, 0), (7, 12), (10, 0), (13, 0)],
            &[(0, 0), (1, 0), (4, 12), (7, 0), (10, 0), (11, 12)],
        ];
        // Три коротких ноты после каждой доли: так бас не спорит с бочкой.
        const ROLL: [usize; 12] = [1, 2, 3, 5, 6, 7, 9, 10, 11, 13, 14, 15];
        let low = BASS + root;
        let moment = page.moment;
        let theme = moment.section.theme;
        // Рисунок держится всю тему, меняется только аккорд.
        let line = LINES[(self.plan.rotate(6, LINES.len()) + 2 * theme) % LINES.len()];
        let roll = || {
            ROLL.map(|step| (step, if step % 8 == 7 { 12 } else { 0 }))
                .to_vec()
        };
        let notes: Vec<(usize, u8)> = match (moment.genre, self.drop(&moment)) {
            (Genre::Ambient, _) => vec![(0, 0)],
            (_, Some(Drop::Half)) if moment.place.is_multiple_of(2) => vec![(0, 0)],
            (_, Some(Drop::Half)) => vec![(0, 0), (10, 0), (12, 12)],
            (_, Some(Drop::Bass)) => roll(),
            _ if page.density > 0.45 => line.to_vec(),
            _ => vec![(0, 0), (8, 0)],
        };
        let is_short = self.plan.rotate(38, 2) == 0;
        for (index, (step, up)) in notes.iter().enumerate() {
            let end = notes.get(index + 1).map_or(LOOP_STEPS, |next| next.0);
            let force = if step % 4 == 0 { 0.85 } else { 0.7 };
            let gap = (end - step) as f64;
            let length = if is_short { gap.min(1.4) } else { 0.85 * gap };
            let length = if moment.genre == Genre::Ambient {
                gap
            } else {
                length
            };
            page.play(Part::Bass, low + up, force, *step, 0.0, length);
        }
    }

    pub(super) fn arp(&self, page: &mut Page) {
        let moment = page.moment;
        let theme = moment.section.theme;
        let octaves = 1 + self.plan.rotate(39, 2) as u8;
        let base = 12 * self.plan.rotate(40, 2) as u8 + 12 * (2 - octaves);
        let ladder: Vec<u8> = (0..octaves)
            .flat_map(|up| self.voices.iter().map(move |key| key + base + 12 * up))
            .collect();
        let (way, count) = (
            (self.plan.rotate(8, 5) + theme + moment.section.round) % 5,
            ladder.len(),
        );
        let hits = match moment.genre {
            Genre::Ambient => 2 + self.pick(9, theme, 5),
            // Нечётное число нот не ложится на доли, поэтому узор всё время смещается.
            Genre::Idm => [5, 7, 9, 11, 13][self.pick(9, theme, 5)],
            _ => [5, 6, 8, 10, 12, 16][self.pick(9, theme, 6)],
        };
        // Перед дропом ноты сыплются всё чаще.
        let hits = if moment.section.kind == Kind::Build && moment.genre != Genre::Ambient {
            [8, 8, 12, 16][((4.0 * moment.done()) as usize).min(3)]
        } else {
            hits
        };
        let length = [0.6, 1.2, 2.4][self.plan.rotate(41, 3)];
        let length = if moment.genre == Genre::Ambient {
            3.5
        } else {
            length
        };
        for (index, step) in spread(hits, self.pick(18, theme, 2)).enumerate() {
            let rung = match way {
                0 => index % count,
                1 => count - 1 - index % count,
                // Вверх и обратно, крайние ноты не повторяются.
                2 => {
                    let place = index % (2 * count - 2);
                    place.min(2 * count - 2 - place)
                }
                // Через одну.
                3 => (index * 2 + index / 2) % count,
                _ => self.pick(42, theme * LOOP_STEPS + index, count),
            };
            let force = if step % 4 == 0 { 0.7 } else { 0.5 };
            page.play(Part::Arp, ladder[rung], force, step, 0.0, length);
        }
    }

    /// Мелодия темы: вопрос, повтор и ответ. Вернулась тема — вернулась и мелодия, лишь конец фразы другой.
    pub(super) fn melody(&self, page: &mut Page) {
        const PHRASES: [[usize; PHRASE]; 4] =
            [[0, 1, 0, 2], [0, 0, 1, 2], [0, 1, 2, 1], [0, 2, 0, 1]];
        let moment = page.moment;
        let phrase = moment.place / PHRASE;
        // Вторая фраза куплета — передышка, чтобы припев было чего ждать.
        if moment.section.kind == Kind::Verse && phrase % 2 == 1 {
            return;
        }
        // Дропы держатся на басе и ударных, мелодия в них лишь отвечает.
        let is_pause = match self.drop(&moment) {
            Some(Drop::Bass) => true,
            Some(Drop::Half | Drop::Breaks) => moment.place.is_multiple_of(2),
            _ => false,
        };
        if is_pause {
            return;
        }
        let order = PHRASES[self.plan.rotate(43, PHRASES.len())];
        let is_ending = moment.place % PHRASE == PHRASE - 1;
        let fresh = if is_ending {
            phrase + moment.section.round
        } else {
            0
        };
        let half = moment.section.theme * 4 + order[moment.place % PHRASE] + 16 * fresh;
        // Одни треки поют длинно, другие сыплют нотами.
        let busy = self.plan.rotate(44, 3);
        let hits = match moment.genre {
            Genre::Ambient => 1 + busy,
            _ if is_ending => 2 + busy,
            Genre::Idm => 4 + 2 * busy + self.pick(10, half, 2),
            _ => 3 + 2 * busy + self.pick(10, half, 2),
        };
        let steps: Vec<_> = spread(hits, self.pick(11, half, 4)).collect();
        let base = [57, 64, 69][self.plan.rotate(45, 3)];
        let keys: Vec<u8> = (base..=base + 19)
            .filter(|key| PENTATONIC.contains(&(key % 12)))
            .collect();
        // Размах: от шага на соседнюю ступень до скачков.
        let reach = 1 + self.plan.rotate(46, 3) as i32;
        let mut rung = 2 + self.pick(12, half, keys.len() - 4);
        for (index, step) in steps.iter().enumerate() {
            let end = steps.get(index + 1).copied().unwrap_or(LOOP_STEPS);
            let way = (self.chance(13, half, index) * (2 * reach + 1) as f32) as i32 - reach;
            rung = rung.saturating_add_signed(way as isize).min(keys.len() - 1);
            let mut key = keys[rung];
            // На сильной доле и в конце стоит нота аккорда.
            if step % 8 == 0 || end == LOOP_STEPS {
                key = self.nearest_in_chord(key);
            }
            let force = 0.55 + 0.25 * self.chance(14, half, index);
            let length = 0.9 * (end - step) as f64;
            page.play(Part::Melody, key, force, *step, 0.03, length);
        }
    }

    fn nearest_in_chord(&self, key: u8) -> u8 {
        let fits = |place: &u8| self.voices.iter().any(|voice| voice % 12 == place % 12);
        let near = MELODY.filter(fits).min_by_key(|place| place.abs_diff(key));
        near.unwrap_or(key)
    }

    fn kicks(&self, page: &Page) -> Vec<usize> {
        const SONG: [&[usize]; 6] = [
            &[0, 8],
            &[0, 6, 10],
            &[0, 7, 10],
            &[0, 3, 8, 11],
            &[0, 10],
            &[0, 2, 10],
        ];
        const BREAKS: [&[usize]; 4] = [&[0, 2, 10, 11], &[0, 6, 10], &[0, 3, 10], &[0, 2, 9, 11]];
        let moment = page.moment;
        let theme = moment.section.theme;
        match (moment.genre, self.drop(&moment)) {
            (_, Some(Drop::Half)) => [vec![0, 6], vec![0, 3, 11]][moment.place % 2].clone(),
            (_, Some(Drop::Breaks)) => {
                BREAKS[(self.pick(47, theme, 4) + moment.place % 2) % 4].to_vec()
            }
            (Genre::Club, _) => vec![0, 4, 8, 12],
            // Два рисунка чередуются, первый удар всегда на месте.
            (Genre::Idm, _) => {
                let half = theme * 2 + moment.place % 2;
                let hits = 3 + self.pick(15, half, 4);
                let off = spread(hits, 1 + self.pick(19, half, 7));
                [0].into_iter()
                    .chain(off.filter(|step| step % 4 != 0))
                    .collect()
            }
            _ if page.density > 1.1 => vec![0, 4, 8, 12],
            _ => SONG[(self.plan.rotate(15, 6) + theme) % 6].to_vec(),
        }
    }

    pub(super) fn drums(&self, page: &mut Page) {
        let moment = page.moment;
        let theme = moment.section.theme;
        let is_idm = moment.genre == Genre::Idm;
        let drop = self.drop(&moment);
        for step in self.kicks(page) {
            page.play(Part::Kick, BASE_KEY, 0.9, step, 0.0, 0.5);
        }
        if moment.section.kind == Kind::Build {
            self.build_up(page);
        } else {
            let second = 2 * theme + moment.place % 2;
            let strong: &[usize] = match drop {
                Some(Drop::Half) => &[8],
                Some(Drop::Breaks) => &[4, 7, 9, 12],
                // В IDM второй удар сбивается с места.
                _ if is_idm => {
                    [&[4, 10], &[4, 11], &[4, 13], &[3, 12], &[4, 12]][self.pick(20, second, 5)]
                }
                _ if moment.genre == Genre::Song => {
                    [&[4, 12][..], &[8], &[4, 12], &[4, 11]][self.plan.rotate(48, 4)]
                }
                _ => &[4, 12],
            };
            for (index, step) in strong.iter().enumerate() {
                let is_ghost = drop == Some(Drop::Breaks) && (index == 1 || index == 2);
                let force = if is_ghost { 0.4 } else { 0.78 };
                page.play(Part::Snare, BASE_KEY, force, *step, 0.0, 0.5);
            }
            if self.chance(16, self.bar, 0) < 0.4 {
                page.play(Part::Snare, BASE_KEY, 0.35, 15, 0.0, 0.5);
            }
        }
        self.pulse(page);
        // Сбивка предупреждает о новой части, тарелка её открывает.
        let is_fill = moment.is_last_bar() && moment.section.kind != Kind::Build;
        if is_fill && page.hears(Part::Snare) {
            let fill: &[(usize, u8)] = [
                &[(13, 7), (14, 3), (15, 0)][..],
                &[(10, 0), (12, 5), (14, 9)],
                &[(12, 9), (13, 9), (14, 4), (15, 0)],
                &[(8, 7), (11, 3), (14, 0)],
            ][self.pick(49, self.bar, 4)];
            for (step, up) in fill {
                page.add(TOM, BASE_KEY - 5 + up, 0.6, *step, 0.0, 0.5);
            }
        }
        let is_opening = moment.place == 0 && moment.section.kind == Kind::Chorus;
        if is_opening && page.hears(Part::Pulse) {
            page.add(CYMBAL, BASE_KEY, 0.8, 0, 0.0, 0.5);
            // Удар, с которым обрушивается дроп.
            page.add(TOM, BASE_KEY - 12, 0.9, 0, 0.0, 0.5);
        }
    }

    /// Нарастание: дробь малого или томы, которые лезут вверх. Чем ближе дроп, тем чаще и громче.
    fn build_up(&self, page: &mut Page) {
        let moment = page.moment;
        let has_toms = self.pick(50, moment.section.round, 2) == 1;
        let gap = [4, 2, 1][((moment.done() * 3.0) as usize).min(2)];
        for step in (0..LOOP_STEPS).step_by(gap) {
            let passed = (moment.place * LOOP_STEPS + step) as f32;
            let done = passed / (moment.section.bars * LOOP_STEPS) as f32;
            let force = 0.25 + 0.5 * done;
            if has_toms && step % 2 == 0 && page.hears(Part::Snare) {
                let key = BASE_KEY - 7 + (19.0 * done) as u8;
                page.add(TOM, key, force, step, 0.0, 0.5);
            } else {
                page.play(Part::Snare, BASE_KEY, force, step, 0.0, 0.5);
            }
        }
    }

    fn pulse(&self, page: &mut Page) {
        let moment = page.moment;
        let theme = moment.section.theme;
        let is_idm = moment.genre == Genre::Idm;
        let way = (self.plan.rotate(17, 6) + theme) % 6;
        let steps: Vec<usize> = match way {
            _ if is_idm => spread([9, 11, 13][way % 3], 2 + way).collect(),
            // Между долями, восьмые, шестнадцатые, три ровных и неровных рисунка.
            0 => vec![2, 6, 10, 14],
            1 => (0..LOOP_STEPS).step_by(2).collect(),
            2 => (0..LOOP_STEPS).collect(),
            3 => spread(7, 2).collect(),
            4 => vec![2, 3, 6, 10, 11, 14],
            _ => spread(5, 1).collect(),
        };
        // В спокойных местах половина рисунка.
        let every = if page.density < 0.6 && steps.len() > 5 {
            2
        } else {
            1
        };
        for (index, step) in steps.into_iter().step_by(every).enumerate() {
            let accent = if step % 4 == 2 { 0.2 } else { 0.0 };
            let force = 0.4 + accent + 0.25 * self.chance(17, theme, index);
            page.play(Part::Pulse, BASE_KEY, force, step, 0.04, 0.5);
            // Дробь внутри одного шага.
            if is_idm && self.chance(21, self.bar, index) < 0.18 {
                for (echo, late) in [0.36, 0.68].into_iter().enumerate() {
                    let force = force * (0.8 - 0.25 * echo as f32);
                    page.play(Part::Pulse, BASE_KEY, force, step, late, 0.25);
                }
            }
        }
    }
}

/// Такт, который сейчас пишут.
pub(super) struct Page {
    steps: Vec<Vec<Strike>>,
    density: f32,
    moment: Moment,
    /// Эта партия ждёт припева.
    resting: Option<Part>,
    /// На какую долю шага запаздывают чётные шестнадцатые.
    swing: f64,
}

impl Page {
    fn hears(&self, part: Part) -> bool {
        self.density >= part.enters_at() && self.moment.allows(part) && self.resting != Some(part)
    }

    /// Нота партии, если та уже вступила.
    fn play(&mut self, part: Part, key: u8, force: f32, step: usize, late: f64, length: f64) {
        if self.hears(part) {
            self.add(part.channel(), key, force, step, late, length);
        }
    }

    fn add(&mut self, track: usize, key: u8, force: f32, step: usize, late: f64, length: f64) {
        let swing = if step % 2 == 1 { self.swing } else { 0.0 };
        self.steps[step].push(Strike {
            track,
            key,
            velocity: force,
            offset: late + swing * (1.0 - late),
            length,
        });
    }

    /// Готовый такт. Если дальше дроп, музыка перед ним обрывается на последней доле: удар после тишины сильнее.
    pub(super) fn finish(mut self, has_stop: bool) -> Vec<Vec<Strike>> {
        const STOP: usize = 12;
        let is_edge = self.moment.section.kind == Kind::Build && self.moment.is_last_bar();
        if is_edge && has_stop && self.moment.genre != Genre::Ambient {
            self.steps[STOP..].iter_mut().for_each(Vec::clear);
            for (step, strikes) in self.steps.iter_mut().enumerate().take(STOP) {
                for strike in strikes {
                    let room = (STOP - step) as f64 - strike.offset;
                    strike.length = strike.length.min(room);
                }
            }
        }
        settle(self.steps)
    }
}
