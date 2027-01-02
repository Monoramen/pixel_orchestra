//! Машины — модели звука. Выбираются через `enum`, поэтому смена машины не выделяет память.

mod air;
mod chip;
mod clap;
mod cowbell;
mod cymbal;
mod dual_vco;
mod guitar;
mod hat;
mod kick_deep;
mod kick_hard;
mod modal;
mod rhodes;
mod rim;
mod snare;
mod spectra;
mod tom;
mod unison;
mod wavetable;

pub(crate) use guitar::string_of;

use crate::params::ParamInfo;

/// Число ручек, одинаковое у всех машин.
pub(crate) const KNOBS: usize = 8;

/// Голосов у машин, которые играют аккорды.
pub(crate) const VOICES: usize = 8;

/// Правила для каждой машины:
///
/// - `trigger` не смотрит на ручки: значения для этого удара могут прийти следующим событием;
/// - `update` вызывается перед первым сэмплом после любого события и раз в 16 сэмплов;
/// - новый удар продолжает звук с текущего места, поэтому дробь не щёлкает;
/// - в тишине вместо `next` вызывается `idle`: в нём крутятся шум и генераторы.
trait Model {
    const KNOBS: [ParamInfo; KNOBS];

    fn new(sample_rate: f32, seed: u32) -> Self;
    fn trigger(&mut self, strength: f32);
    /// `knobs` в единицах из описания, `semitones` — сдвиг высоты от клавиши `BASE_KEY`.
    fn update(&mut self, knobs: &[f32; KNOBS], semitones: f32);
    fn next(&mut self) -> f32;
    fn idle(&mut self) {}
    /// Удар затих сам. У машин, которые тянут ноту, не бывает.
    fn is_silent(&self) -> bool;
    /// Звук кончился: убрать остатки, чтобы они не прозвучали в следующем ударе.
    fn reset(&mut self);
}

macro_rules! machines {
    ($($(#[$doc:meta])* $name:ident = $model:ty,)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum MachineKind {
            $($(#[$doc])* $name,)*
        }

        impl MachineKind {
            pub const ALL: [Self; [$(Self::$name),*].len()] = [$(Self::$name),*];

            pub fn knobs(self) -> &'static [ParamInfo; KNOBS] {
                match self {
                    $(Self::$name => const { &<$model as Model>::KNOBS },)*
                }
            }
        }

        /// Струна гитары большая, но в `Box` её не убрать: машина меняется в звуковом потоке,
        /// где нельзя выделять память.
        #[expect(clippy::large_enum_variant)]
        pub(crate) enum Machine {
            $($name($model),)*
        }

        impl Machine {
            pub fn new(kind: MachineKind, sample_rate: f32, seed: u32) -> Self {
                match kind {
                    $(MachineKind::$name => Self::$name(Model::new(sample_rate, seed)),)*
                }
            }

            pub fn trigger(&mut self, strength: f32) {
                match self { $(Self::$name(machine) => machine.trigger(strength),)* }
            }

            pub fn update(&mut self, knobs: &[f32; KNOBS], semitones: f32) {
                match self { $(Self::$name(machine) => machine.update(knobs, semitones),)* }
            }

            #[inline]
            pub fn next(&mut self) -> f32 {
                match self { $(Self::$name(machine) => machine.next(),)* }
            }

            pub fn idle(&mut self) {
                match self { $(Self::$name(machine) => machine.idle(),)* }
            }

            pub fn is_silent(&self) -> bool {
                match self { $(Self::$name(machine) => machine.is_silent(),)* }
            }

            pub fn reset(&mut self) {
                match self { $(Self::$name(machine) => machine.reset(),)* }
            }
        }
    };
}

machines! {
    /// Глубокая бочка: контур, который раскачивает короткий импульс.
    KickDeep = kick_deep::KickDeep,
    /// Жёсткая бочка: генератор с быстрым спадом высоты.
    KickHard = kick_hard::KickHard,
    /// Малый барабан: два контура и шум пружин.
    Snare = snare::Snare,
    /// Хлопок: несколько быстрых всплесков шума и хвост.
    Clap = clap::Clap,
    /// Удар по ободу: два коротких контура.
    Rim = rim::Rim,
    /// Том: контур со спадом высоты.
    Tom = tom::Tom,
    /// Хэт: шесть расстроенных генераторов через фильтр.
    Hat = hat::Hat,
    /// Тарелка: тот же металл, но верх и середина затухают по-разному.
    Cymbal = cymbal::Cymbal,
    /// Ковбелл: два прямоугольных генератора.
    Cowbell = cowbell::Cowbell,
    /// Два генератора и суб. Тянет ноту, пока держат клавишу.
    DualVco = dual_vco::DualVco,
    /// Предмет, по которому ударили: дерево, маримба, колокол, капля.
    Modal = modal::Modal,
    /// Звуковой чип старой приставки: и ударные, и мелодия.
    Chip = chip::Chip,
    /// Ветер и дождь. Тянется, пока держат клавишу.
    Air = air::Air,
    /// Электропиано: камертон и магнитный датчик. Затухает само, а отпущенная клавиша его глушит.
    Rhodes = rhodes::Rhodes,
    /// Электрогитара: струна, два датчика и ламповый усилитель. Отпущенная клавиша глушит струну.
    Guitar = guitar::Guitar,
    /// Шесть посчитанных волн, до 14 расстроенных копий. Тянет ноту, пока держат клавишу.
    Spectra = spectra::Spectra,
    /// Двенадцать волновых таблиц, остальное как у `Spectra`.
    Wavetable = wavetable::Wavetable,
}

impl MachineKind {
    /// Нота звучит, пока держат клавишу. Остальные машины отпускания не замечают.
    pub fn is_held(self) -> bool {
        matches!(
            self,
            Self::DualVco
                | Self::Air
                | Self::Rhodes
                | Self::Guitar
                | Self::Spectra
                | Self::Wavetable
        )
    }

    /// Машина играет мелодии и аккорды, а не только удары.
    pub fn is_melodic(self) -> bool {
        matches!(
            self,
            Self::DualVco
                | Self::Modal
                | Self::Chip
                | Self::Rhodes
                | Self::Guitar
                | Self::Spectra
                | Self::Wavetable
        )
    }

    pub(crate) fn voices(self) -> usize {
        if self.is_melodic() { VOICES } else { 1 }
    }

    /// За сколько секунд высота доезжает от прошлой ноты до новой.
    pub(crate) fn glide(self, knobs: &[f32; KNOBS]) -> f32 {
        match self {
            Self::DualVco | Self::Spectra | Self::Wavetable => knobs[7],
            _ => 0.0,
        }
    }
}

/// Частота, сдвинутая на полутоны.
fn shifted(hz: f32, semitones: f32) -> f32 {
    hz * (semitones / 12.0).exp2()
}
