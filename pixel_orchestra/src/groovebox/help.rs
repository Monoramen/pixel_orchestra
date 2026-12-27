//! Строка подсказки внизу прибора: одной фразой, что делает место под курсором. Без ECS.

use synth_engine::{MachineKind, ParamId, ParamId::*};

use super::{
    Groovebox,
    layout::{Button, Family, Page, Target},
    sounds::{self, SOUNDS},
};
use crate::song::Song;

/// Подсказка. Без цели — с чего начать на этой вкладке.
pub fn text(groovebox: &Groovebox, song: &Song, target: Option<Target>) -> String {
    let panel = groovebox.panel(song);
    let Some(target) = target else {
        return start(groovebox, song).into();
    };
    if let Some(param) = target.param(groovebox.page) {
        let machine = song.kit(groovebox.pad).machine;
        let label = sounds::label(machine, param);
        return format!("{label}: {}", knob(machine, param));
    }
    match target {
        Target::Family(Family::Drums) => "ПЭДЫ И ДОРОЖКИ УДАРНЫХ",
        Target::Family(Family::Synths) => "КЛАВИШИ: БАС И ДВА СИНТА",
        Target::Family(Family::Guitar) => "ЭЛЕКТРОГИТАРА: ГРИФ И АККОРДЫ",
        Target::Tab(Page::Sound) => "ИЗ ЧЕГО СДЕЛАН ЗВУК",
        Target::Tab(Page::Filter) => "ФИЛЬТР: СРЕЗАЕТ ЛИШНИЙ ВЕРХ ИЛИ НИЗ",
        Target::Tab(Page::Amp) => "КАК ЗВУК НАЧИНАЕТСЯ И ЗАТИХАЕТ",
        Target::Tab(Page::Lfo1 | Page::Lfo2) => "LFО: САМ КРУТИТ ВЫБРАННУЮ РУЧКУ ПО КРУГУ",
        Target::Machine(_) => "ДРУГАЯ МОДЕЛЬ: КАК ЗВУК УСТРОЕН ВНУТРИ",
        Target::Sound(_) => "ДРУГОЙ НАЙДЕННЫЙ ЗВУК, НОТЫ ОСТАНУТСЯ",
        Target::Pad(pad) if !song.is_open(pad) => "ЭТОТ ЗВУК ЕЩЁ НЕ НАЙДЕН В МИРЕ",
        Target::Pad(_) => "ВЫБРАТЬ ДОРОЖКУ. ЦИФРА СЛЕВА: КЛАВИША",
        Target::Model(_) => "ПОСТАВИТЬ ЭТОТ ЗВУК НА ДОРОЖКУ И СЫГРАТЬ",
        Target::Button(Button::Record) => "ЗАПИСЬ: ИГРАЙ ПОД МУЗЫКУ, НОТЫ ЛЯГУТ НА ШАГИ",
        Target::Button(Button::PlayStop) => "ПУСК И СТОП",
        Target::Button(Button::Undo) => "ОТМЕНИТЬ ПОСЛЕДНЮЮ ПРАВКУ",
        Target::Button(Button::Slower) => "МЕДЛЕННЕЕ",
        Target::Button(Button::Faster) => "БЫСТРЕЕ",
        Target::Button(Button::Clear) => "УБРАТЬ ВСЕ ШАГИ ЭТОЙ ДОРОЖКИ",
        Target::Step(_) if !groovebox.has_steps(song) => start(groovebox, song),
        Target::Step(_) if panel.family == Family::Drums => "ШАГ: ПОСТАВИТЬ ИЛИ УБРАТЬ УДАР",
        Target::Step(_) => "ШАГ: ПОСТАВИТЬ ПОСЛЕДНЕЕ СЫГРАННОЕ ИЛИ УБРАТЬ",
        Target::Key(_) => "СЫГРАЙ НОТУ, ПОТОМ НАЖМИ НА ШАГ",
        Target::Octave(true) => "КЛАВИШИ НА ОКТАВУ ВЫШЕ",
        Target::Octave(false) => "КЛАВИШИ НА ОКТАВУ НИЖЕ",
        Target::Fret(string, fret) => return about_fret(string, fret),
        Target::Chord(_) => "АККОРД ЦЕЛИКОМ: СЫГРАЙ И НАЖМИ НА ШАГ",
        Target::Quality => "МАЖОР СВЕТЛЫЙ, МИНОР ГРУСТНЫЙ, КВИНТА ДЛЯ ХРИПА",
        Target::Strum(false) => "УДАР ВНИЗ: ОТ ТОЛСТОЙ СТРУНЫ К ТОНКОЙ",
        Target::Strum(true) => "УДАР ВВЕРХ: ОТ ТОНКОЙ СТРУНЫ К ТОЛСТОЙ",
        Target::PutGuitar => "ЗАМЕНИТ ЗВУК ДОРОЖКИ СИНТ 1, НОТЫ ОСТАНУТСЯ",
        Target::Knob(_) | Target::Volume => "",
    }
    .into()
}

fn about_fret(string: usize, fret: usize) -> String {
    let note = sounds::note_text(super::guitar::key(string, fret));
    // Струны считают от тонкой.
    let string = super::guitar::STRINGS - string;
    match fret {
        0 => format!("{note}: СТРУНА {string}, ОТКРЫТАЯ"),
        _ => format!("{note}: СТРУНА {string}, ЛАД {fret}"),
    }
}

fn start(groovebox: &Groovebox, song: &Song) -> &'static str {
    let panel = groovebox.panel(song);
    match panel.family {
        Family::Guitar if panel.no_guitar => "НАЖМИ КНОПКУ, ЧТОБЫ ВЗЯТЬ ГИТАРУ",
        _ if !song.is_open(groovebox.pad) => "ЭТОТ ЗВУК ЕЩЁ НЕ НАЙДЕН: ОН СПИТ ГДЕ-ТО В МИРЕ",
        _ if !groovebox.has_steps(song) => "ИГРАЙ НА КЛАВИШАХ: НОТЫ ЭТОЙ ДОРОЖКИ ЗАДАЁТ ПАРТИЯ",
        Family::Drums => "ВЫБЕРИ ПЭД И НАЖМИ НА ШАГИ ВНИЗУ",
        Family::Synths => "СЫГРАЙ НОТУ И НАЖМИ НА ШАГ, ЧТОБЫ ЕЁ ПОСТАВИТЬ",
        Family::Guitar => "ВЫБЕРИ АККОРД ИЛИ НОТУ НА ГРИФЕ И НАЖМИ НА ШАГ",
    }
}

/// Что сейчас встанет на шаг: нота, аккорд или удар.
pub fn next_note(groovebox: &Groovebox, song: &Song) -> String {
    use crate::phrases::keys_of;
    let pad = groovebox.pad;
    if groovebox.panel(song).family == Family::Drums {
        return SOUNDS[pad].name.into();
    }
    if let (true, Some(root)) = (song.is_guitar(pad), groovebox.root) {
        let quality = groovebox.quality.name();
        return format!("{} {quality}", super::guitar::ROOTS[root]);
    }
    let keys: Vec<u8> = keys_of(groovebox.chords[pad]).collect();
    match keys[..] {
        [key] => sounds::note_text(key),
        [first, ..] => format!("АККОРД ОТ {}", sounds::note_class(first)),
        [] => "-".into(),
    }
}

/// Что слышно, если повернуть ручку вправо.
pub fn knob(machine: MachineKind, param: ParamId) -> &'static str {
    if machine == MachineKind::Guitar
        && let Some(text) = guitar_knob(param)
    {
        return text;
    }
    match param {
        Level => return "ГРОМКОСТЬ ДОРОЖКИ",
        Pan => return "ЛЕВЕЕ ИЛИ ПРАВЕЕ",
        Drive => return "ПЕРЕГРУЗ: ГУЩЕ И ГРЯЗНЕЕ",
        Drift => return "КАЖДАЯ НОТА ЧУТЬ ДРУГАЯ",
        FilterType => return "ЧТО ОСТАВИТЬ: НИЗ, ВЕРХ ИЛИ СЕРЕДИНУ",
        Cutoff => return "ГДЕ РЕЗАТЬ. ЛЕВЕЕ ГЛУШЕ, ПРАВЕЕ ЯРЧЕ",
        Resonance => return "СВИСТ НА САМОМ СРЕЗЕ",
        FilterDepth => return "НАСКОЛЬКО СРЕЗ ДВИЖЕТСЯ НА КАЖДОЙ НОТЕ",
        FilterAttack => return "КАК ДОЛГО ФИЛЬТР ОТКРЫВАЕТСЯ",
        FilterDecay => return "КАК ДОЛГО ФИЛЬТР ВОЗВРАЩАЕТСЯ",
        FilterSustain => return "ГДЕ ФИЛЬТР СТОИТ, ПОКА ДЕРЖАТ НОТУ",
        FilterRelease => return "КАК ФИЛЬТР УХОДИТ ПОСЛЕ НОТЫ",
        AmpAttack => return "КАК ПЛАВНО НОТА НАЧИНАЕТСЯ",
        AmpHold => return "СКОЛЬКО НОТА ДЕРЖИТСЯ НА ПИКЕ",
        AmpDecay => return "КАК ДОЛГО СПАДАЕТ ДО ПОЛКИ",
        AmpSustain => return "ГРОМКОСТЬ, ПОКА ДЕРЖАТ НОТУ",
        AmpRelease => return "СКОЛЬКО ЗВУЧИТ ПОСЛЕ ОТПУСКАНИЯ",
        Lfo1Speed | Lfo2Speed => return "КАК БЫСТРО КАЧАЕТ",
        Lfo1Mult | Lfo2Mult => return "ВО СКОЛЬКО РАЗ УСКОРИТЬ",
        Lfo1Fade | Lfo2Fade => return "КАЧАНИЕ ВСТУПАЕТ НЕ СРАЗУ",
        Lfo1Dest | Lfo2Dest => return "КАКУЮ РУЧКУ КРУТИТЬ",
        Lfo1Wave | Lfo2Wave => return "ФОРМА КАЧАНИЯ",
        Lfo1Phase | Lfo2Phase => return "С КАКОГО МЕСТА НАЧИНАТЬ",
        Lfo1Mode | Lfo2Mode => return "НАЧИНАТЬ ЛИ ЗАНОВО С КАЖДОЙ НОТОЙ",
        Lfo1Depth | Lfo2Depth => return "СИЛА КАЧАНИЯ. ПОСЕРЕДИНЕ НОЛЬ",
        _ => {}
    }
    match sounds::label(machine, param) {
        "ТОН" => "ВЫШЕ ИЛИ НИЖЕ",
        "СПАД" => "КАК ДОЛГО ЗАТИХАЕТ",
        "СДВИГ" => "НАСКОЛЬКО ВЫШЕ НАЧИНАЕТСЯ УДАР",
        "ВРЕМЯ" => "КАК БЫСТРО ВЫСОТА ВСТАЁТ НА МЕСТО",
        "КЛИК" => "ЩЕЛЧОК В НАЧАЛЕ УДАРА",
        "ЯРКО" => "БОЛЬШЕ ВЕРХА",
        "ЖАР" => "ПЕРЕГРУЗ ВНУТРИ САМОГО ЗВУКА",
        "УДАР" => "НАСКОЛЬКО РЕЗКО НАЧАЛО",
        "ШУМ" => "СКОЛЬКО ШУМА ПОДМЕШАТЬ",
        "ФОРМА" => "ОТ МЯГКОЙ ВОЛНЫ К ЖЁСТКОЙ",
        "ПРУЖ" => "ПРУЖИНЫ ПОД БАРАБАНОМ",
        "БАЛАНС" => "КАКОЙ ИЗ ДВУХ ТОНОВ ГРОМЧЕ",
        "ХВОСТ" => "СКОЛЬКО ТЯНЕТСЯ ОСТАТОК ЗВУКА",
        "ПАУЗА" => "ПРОМЕЖУТОК МЕЖДУ ХЛОПКАМИ",
        "РУКИ" => "СКОЛЬКО ЛАДОНЕЙ ХЛОПАЕТ",
        "ЭХО" => "СКОЛЬКО КОМНАТЫ ВОКРУГ ХЛОПКА",
        "ФОКУС" => "УЖЕ И ЗВОНЧЕ",
        "ВОЗДУХ" => "ШИПЕНИЕ НА САМОМ ВЕРХУ",
        "ВТОРОЙ" => "ВЫСОТА ВТОРОГО ТОНА",
        "КОЖА" => "ШЛЕПОК ПО МЕМБРАНЕ",
        "МЕТАЛЛ" => "СКОЛЬКО МЕТАЛЛИЧЕСКОГО ЗВОНА",
        "БЛЕСК" => "КАК ДОЛГО СВЕТИТ ВЕРХ",
        "ШИРИНА" => "ФОРМА ВОЛНЫ: ОТ ПОЛНОЙ К НОСОВОЙ",
        "ВОЛНА" | "ВОЛНА1" | "ВОЛНА2" => "ФОРМА ВОЛНЫ, ОТ НЕЁ ОКРАСКА",
        "ХОР" => "ТОНЫ ЧУТЬ РАССТРОЕНЫ, ЗВУК ШИРЕ",
        "САБ" => "ТОН ОКТАВОЙ НИЖЕ",
        "СКОЛЬЗ" => "НОТА ПЛАВНО ПЕРЕЕЗЖАЕТ В СЛЕДУЮЩУЮ",
        "ИЗ ЧЕГО" => "МАТЕРИАЛ ПРЕДМЕТА",
        "ТВЁРД" => "ЧЕМ БЬЮТ: ОТ ВОЙЛОКА К ДЕРЕВУ",
        "АРП" => "ОДНА НОТА РАССЫПАЕТСЯ НА НЕСКОЛЬКО",
        "ХРУСТ" => "ГРУБЕЕ, КАК СТАРАЯ ПРИСТАВКА",
        "СВИСТ" => "ВЕТЕР ПОЁТ",
        "ПОРЫВ" => "КАК СИЛЬНО МЕНЯЕТСЯ ВЕТЕР",
        "КАПЛИ" => "КАК ЧАСТО ПАДАЮТ КАПЛИ",
        "ДОЖДЬ" => "СКОЛЬКО РОВНОГО ДОЖДЯ",
        "ЗВОН" => "ВЕРХНИЙ ЗВОН КАМЕРТОНА",
        "ДАТЧИК" => "ГДЕ СТОИТ ДАТЧИК: МЯГЧЕ ИЛИ РЕЗЧЕ",
        "РЫК" => "РЫЧИТ НА СИЛЬНЫХ НОТАХ",
        "БИЕНИЕ" => "ТОН МЕДЛЕННО ПЛАВАЕТ",
        "СТУК" => "СЛЫШНО МЕХАНИКУ КЛАВИШ",
        "КАСАНИЕ" => "СИЛЬНЕЕ ОТВЕЧАЕТ НА СИЛУ НАЖАТИЯ",
        _ => "",
    }
}

fn guitar_knob(param: ParamId) -> Option<&'static str> {
    Some(match param {
        Knob1 => "СКОЛЬКО ЗВЕНИТ СТРУНА",
        Knob2 => "ОТ ПОДУШЕЧКИ ПАЛЬЦА К ТВЁРДОМУ МЕДИАТОРУ",
        Knob3 => "ГДЕ ЩИПАТЬ: У ПОДСТАВКИ ЗВОНЧЕ, К ГРИФУ МЯГЧЕ",
        Knob4 => "СЛЕВА ДАТЧИК У ПОДСТАВКИ, СПРАВА У ГРИФА",
        Knob5 => "РУЧКА ТОНА НА ГИТАРЕ: БОЛЬШЕ ВЕРХА",
        Knob6 => "ПЕРЕГРУЗ УСИЛИТЕЛЯ: ОТ ЧИСТОГО К ХРИПУ",
        Knob7 => "ЛАДОНЬ НА СТРУНАХ: КОРОЧЕ И ГЛУШЕ",
        Knob8 => "УСИЛИТЕЛЬ ВЫДЕЛЯЕТ ВЕРХНЮЮ СЕРЕДИНУ",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        groovebox::layout::{DEVICE, HELP, Panel},
        ui::font,
    };

    fn check(text: &str) {
        assert!(!text.is_empty());
        let room = DEVICE.max.x - 6 - HELP.x;
        assert!(font::width(text) <= room, "{}: {text}", font::width(text));
        assert!(text.chars().all(font::is_known), "{text}");
    }

    #[test]
    fn every_place_and_every_knob_is_explained() {
        for song in [Song::all_open(), Song::default()] {
            for family in Family::ALL {
                for no_guitar in [false, true] {
                    let mut groovebox = Groovebox::default();
                    groovebox.open_family(&song, family);
                    check(&text(&groovebox, &song, None));
                    check(&next_note(&groovebox, &song));
                    let panel = Panel {
                        family,
                        no_guitar,
                        guest: true,
                    };
                    for target in Target::all(panel) {
                        check(&text(&groovebox, &song, Some(target)));
                    }
                }
            }
        }
        for machine in MachineKind::ALL {
            for param in ParamId::ALL {
                let about = knob(machine, param);
                assert!(!about.is_empty(), "{machine:?}, {param:?}");
                check(&format!("{}: {about}", sounds::label(machine, param)));
            }
        }
    }
}
