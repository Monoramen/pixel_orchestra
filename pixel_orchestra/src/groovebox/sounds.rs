//! Кнопки шести дорожек: названия и цвета. Все подписи прибора.

use synth_engine::{Curve, Destination, MachineKind, ParamId, ParamId::*, ParamInfo, Unit};

use crate::{song::TRACKS, synth::bank::BANK};

/// Ручек у каждого звука.
pub const KNOBS: usize = 8;

pub struct Pad {
    pub name: &'static str,
    /// Символ палитры.
    pub color: char,
}

/// Порядок как в `Track::ALL`, последним — гость.
pub const SOUNDS: [Pad; TRACKS + 1] = [
    Pad {
        name: "БОЧКА",
        color: 'o',
    },
    Pad {
        name: "МАЛЫЙ",
        color: 'r',
    },
    Pad {
        name: "ХЭТ",
        color: 'y',
    },
    Pad {
        name: "БАС",
        color: 'e',
    },
    Pad {
        name: "СИНТ 1",
        color: 'u',
    },
    Pad {
        name: "СИНТ 2",
        color: 'p',
    },
    Pad {
        name: "РОДЕС",
        color: 't',
    },
];

/// Вместо модели у звука, которого ещё нет.
pub const NOT_FOUND: &str = "НЕ НАЙДЕН";

/// Надпись на корпусе.
pub const TITLE: &str = "ГРУВБОКС";
pub const TEMPO: &str = "ТЕМП";

/// Название звука для окошка банка. `sound` — место в `BANK`.
pub fn sound_name(sound: usize) -> &'static str {
    match BANK[sound].id {
        "kick" => "БОЧКА",
        "tom" => "ТОМ",
        "woodblock" => "КОРОБКА",
        "snare" => "МАЛЫЙ",
        "hat" => "ХАЙ-ХЭТ",
        "maracas" => "МАРАКАС",
        "bass" => "БАС",
        "bass_synth" => "БАС СИНТ",
        "boulder" => "ВАЛУН",
        "horn" => "ТРУБА",
        "synth" => "СИНТ",
        "keytar" => "КЕЙТАР",
        "mushroom" => "ГРИБ",
        "lantern" => "ФОНАРЬ",
        "sea_lantern" => "ФОНАРЬ 2",
        "drop" => "КАПЛЯ",
        "star" => "ЗВЕЗДА",
        "cave_kick" | "cave_snare" | "cave_hat" => "ПЕЩЕРА",
        "robot_kick" | "robot_snare" | "robot_hat" | "robot_lead" => "РОБОТ",
        _ => "",
    }
}

/// Название модели звука.
pub fn machine_name(machine: MachineKind) -> &'static str {
    match machine {
        MachineKind::KickDeep => "БОЧКА 1",
        MachineKind::KickHard => "БОЧКА 2",
        MachineKind::Snare => "МАЛЫЙ",
        MachineKind::Clap => "ХЛОПОК",
        MachineKind::Rim => "ОБОД",
        MachineKind::Tom => "ТОМ",
        MachineKind::Hat => "ХЭТ",
        MachineKind::Cymbal => "ТАРЕЛКА",
        MachineKind::Cowbell => "КОВБЕЛЛ",
        MachineKind::DualVco => "ДВА ТОНА",
        MachineKind::Modal => "ПРЕДМЕТ",
        MachineKind::Chip => "ЧИП",
        MachineKind::Air => "ВОЗДУХ",
        MachineKind::Rhodes => "РОДЕС",
    }
}

fn knob_names(machine: MachineKind) -> [&'static str; KNOBS] {
    match machine {
        MachineKind::KickDeep => [
            "ТОН",
            "СПАД",
            "СДВИГ",
            "ВРЕМЯ",
            "КЛИК",
            "ЯРКО",
            "ЖАР",
            "УДАР",
        ],
        MachineKind::KickHard => [
            "ТОН",
            "СПАД",
            "СДВИГ",
            "ВРЕМЯ",
            "ШУМ",
            "КЛИК",
            "ЖАР",
            "ФОРМА",
        ],
        MachineKind::Snare => [
            "ТОН",
            "СПАД",
            "ПРУЖ",
            "ЯРКО",
            "БАЛАНС",
            "СДВИГ",
            "УДАР",
            "ЖАР",
        ],
        MachineKind::Clap => [
            "ТОН",
            "ХВОСТ",
            "ПАУЗА",
            "РУКИ",
            "ЭХО",
            "ФОКУС",
            "ВОЗДУХ",
            "ЖАР",
        ],
        MachineKind::Rim => [
            "ТОН",
            "СПАД",
            "ВТОРОЙ",
            "БАЛАНС",
            "КЛИК",
            "ВРЕМЯ",
            "УДАР",
            "ЖАР",
        ],
        MachineKind::Tom => [
            "ТОН",
            "СПАД",
            "СДВИГ",
            "ВРЕМЯ",
            "ШУМ",
            "ЯРКО",
            "КОЖА",
            "ЖАР",
        ],
        MachineKind::Hat => [
            "ТОН",
            "СПАД",
            "ЯРКО",
            "МЕТАЛЛ",
            "ШУМ",
            "ФОКУС",
            "УДАР",
            "ЖАР",
        ],
        MachineKind::Cymbal => [
            "ТОН",
            "СПАД",
            "ЯРКО",
            "БЛЕСК",
            "МЕТАЛЛ",
            "ШУМ",
            "ФОКУС",
            "ЖАР",
        ],
        MachineKind::Cowbell => [
            "ТОН",
            "СПАД",
            "ВТОРОЙ",
            "ЯРКО",
            "ФОКУС",
            "ШИРИНА",
            "ХВОСТ",
            "ЖАР",
        ],
        MachineKind::DualVco => [
            "ВОЛНА1",
            "ВОЛНА2",
            "ВТОРОЙ",
            "ХОР",
            "ШИРИНА",
            "БАЛАНС",
            "САБ",
            "СКОЛЬЗ",
        ],
        MachineKind::Modal => [
            "ТОН",
            "СПАД",
            "ИЗ ЧЕГО",
            "ТВЁРД",
            "ЯРКО",
            "СДВИГ",
            "ВРЕМЯ",
            "ШУМ",
        ],
        MachineKind::Chip => [
            "ТОН",
            "СПАД",
            "СДВИГ",
            "ВРЕМЯ",
            "ВОЛНА",
            "ШУМ",
            "АРП",
            "ХРУСТ",
        ],
        MachineKind::Air => [
            "ТОН",
            "СВИСТ",
            "ПОРЫВ",
            "ВРЕМЯ",
            "КАПЛИ",
            "ЯРКО",
            "СПАД",
            "ДОЖДЬ",
        ],
        MachineKind::Rhodes => [
            "СПАД",
            "ТВЁРД",
            "ЗВОН",
            "ДАТЧИК",
            "РЫК",
            "БИЕНИЕ",
            "СТУК",
            "КАСАНИЕ",
        ],
    }
}

/// Короткая подпись ручки.
pub fn label(machine: MachineKind, param: ParamId) -> &'static str {
    if let Some(name) = knob_names(machine).get(param.index()) {
        return name;
    }
    match param {
        Level => "ГРОМКО",
        Pan => "ПАНОР",
        Drive => "ЖАР",
        Drift => "ЖИВОСТЬ",
        FilterType => "ФИЛЬТР",
        Cutoff => "СРЕЗ",
        Resonance => "РЕЗОН",
        FilterDepth => "СИЛА",
        AmpHold => "ДЕРЖИТ",
        AmpAttack | FilterAttack => "АТАКА",
        AmpDecay | FilterDecay => "СПАД",
        AmpSustain | FilterSustain => "ПОЛКА",
        AmpRelease | FilterRelease => "ОТПУСК",
        Lfo1Speed | Lfo2Speed => "СКОР",
        Lfo1Mult | Lfo2Mult => "МНОЖ",
        Lfo1Fade | Lfo2Fade => "ВХОД",
        Lfo1Dest | Lfo2Dest => "КУДА",
        Lfo1Wave | Lfo2Wave => "ВОЛНА",
        Lfo1Phase | Lfo2Phase => "ФАЗА",
        Lfo1Mode | Lfo2Mode => "РЕЖИМ",
        Lfo1Depth | Lfo2Depth => "ГЛУБ",
        _ => "",
    }
}

const NOTES: [&str; 12] = [
    "ДО",
    "ДО#",
    "РЕ",
    "РЕ#",
    "МИ",
    "ФА",
    "ФА#",
    "СОЛЬ",
    "СОЛЬ#",
    "ЛЯ",
    "ЛЯ#",
    "СИ",
];

/// Нота без октавы.
pub fn note_class(key: u8) -> &'static str {
    NOTES[usize::from(key % 12)]
}

/// Нота и номер октавы. Клавиша 60 — «до» четвёртой октавы.
pub fn note_text(key: u8) -> String {
    let octave = i32::from(key / 12) - 1;
    format!("{} {octave}", note_class(key))
}

/// Название варианта у ручки, которая выбирает из списка.
fn choice_text(machine: MachineKind, param: ParamId, index: usize) -> String {
    let names: &[&str] = match (param, machine) {
        (Knob5, MachineKind::Chip) => &["1/8", "1/4", "1/2", "ТРЕУГ"],
        (Knob7, MachineKind::Chip) => &["НЕТ", "ОКТАВА", "МАЖОР", "МИНОР", "КВИНТА"],
        (Knob1 | Knob2, MachineKind::DualVco) => &["ПИЛА", "КВАДРАТ", "ТРЕУГ", "СИНУС"],
        (Knob3, MachineKind::Modal) => &["ДЕРЕВО", "МАРИМБА", "КОЛОКОЛ", "КОЖА", "КАПЛЯ"],
        (FilterType, _) => &["НИЗ 12", "НИЗ 24", "ПОЛОСА", "ВЕРХ", "ВЫРЕЗ"],
        (Lfo1Mult | Lfo2Mult, _) => return format!("Х{}", 1_u32 << index),
        (Lfo1Wave | Lfo2Wave, _) => &[
            "ТРЕУГ",
            "СИНУС",
            "КВАДРАТ",
            "ПИЛА",
            "ЭКСП",
            "ПОДЪЁМ",
            "СЛУЧАЙ",
        ],
        (Lfo1Mode | Lfo2Mode, _) => &["САМ", "ЗАНОВО", "ЗАМЕР", "РАЗ", "ПОЛРАЗА"],
        (Lfo1Dest | Lfo2Dest, _) => {
            return match Destination::ALL.get(index) {
                Some(Destination::Pitch) => "ВЫСОТА".into(),
                Some(Destination::Param(Lfo1Speed)) => "СКОР 1".into(),
                Some(Destination::Param(Lfo1Depth)) => "ГЛУБ 1".into(),
                Some(Destination::Param(param)) => label(machine, *param).into(),
                Some(Destination::None) | None => "НИКУДА".into(),
            };
        }
        _ => &[],
    };
    names.get(index).copied().unwrap_or("").into()
}

/// Значение ручки для экрана.
pub fn value_text(machine: MachineKind, param: ParamId, position: f32) -> String {
    let info: &ParamInfo = param.info(machine);
    let units = info.to_units(position);
    match info.unit {
        Unit::Hertz => format!("{units:.0} ГЦ"),
        Unit::Seconds if units < 0.01 => format!("{:.1} МС", units * 1000.0).replace('.', ","),
        Unit::Seconds if units < 0.1 => format!("{:.0} МС", units * 1000.0),
        Unit::Seconds => format!("{units:.2} С").replace('.', ","),
        Unit::Semitones => format!("{:+} ПТ", units.round() as i32),
        Unit::Decibels if position <= 0.0 => "ТИШИНА".into(),
        Unit::Decibels => format!("{:+} ДБ", units.round() as i32),
        Unit::Octaves => format!("{units:+.1} ОКТ").replace('.', ","),
        Unit::Number if info.curve == Curve::Exponential => format!("{units:.2}").replace('.', ","),
        Unit::Number => format!("{}", units.round() as i32),
        Unit::Amount | Unit::Pan => format!("{} %", (units * 100.0).round() as i32),
        Unit::Choice => choice_text(machine, param, units as usize),
    }
}

#[cfg(test)]
mod tests {
    use super::super::layout::{BANK_WINDOW, Page, Target};
    use super::*;
    use crate::art::palette;
    use crate::ui::font;

    #[test]
    fn pads_differ_by_name_and_color() {
        for (index, pad) in SOUNDS.iter().enumerate() {
            assert!(palette::rgba(pad.color).is_some());
            for other in &SOUNDS[index + 1..] {
                assert!(pad.name != other.name && pad.color != other.color);
            }
        }
    }

    /// Звуки и дорожки подписаны словами: слова помещаются на кнопки и в окошко банка.
    #[test]
    fn every_sound_has_a_name_that_fits() {
        for (index, pad) in SOUNDS.iter().enumerate() {
            assert!(font::width(pad.name) <= Target::Pad(index).rect().width() - 4);
        }
        for (index, preset) in BANK.iter().enumerate() {
            let name = sound_name(index);
            assert!(!name.is_empty(), "{}", preset.id);
            assert!(font::width(name) <= BANK_WINDOW.width() - 4, "{name}");
            assert!(name.chars().all(font::is_known), "{name}");
        }
        for text in [TITLE, TEMPO] {
            assert!(text.chars().all(font::is_known), "{text}");
        }
    }

    /// Все надписи помещаются на свои места, и для каждой есть буквы.
    #[test]
    fn every_label_and_value_fits_the_screen() {
        for page in Page::ALL {
            assert!(page.name().chars().all(font::is_known), "{}", page.name());
        }
        assert!(font::width(NOT_FOUND) <= 70);
        for machine in MachineKind::ALL {
            assert!(font::width(machine_name(machine)) <= 70);
            for param in ParamId::ALL {
                let name = label(machine, param);
                assert!((1..=36).contains(&font::width(name)), "{param:?}: {name}");
                for step in 0..=40 {
                    let value = value_text(machine, param, step as f32 / 40.0);
                    let width = font::width(name) + font::width(&value);
                    assert!(!value.is_empty() && width <= 92, "{name} {value}");
                    assert!(value.chars().all(font::is_known), "{value}");
                }
            }
        }
        assert_eq!(note_text(60), "ДО 4");
        assert_eq!(note_text(70), "ЛЯ# 4");
    }
}
