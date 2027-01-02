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
        Target::Family(Family::Drums) => "Пэды и дорожки ударных",
        Target::Family(Family::Synths) => "Клавиши: бас и два синта",
        Target::Family(Family::Guitar) => "Электрогитара: гриф и аккорды",
        Target::Tab(Page::Sound) => "Из чего сделан звук",
        Target::Tab(Page::Filter) => "Фильтр: срезает лишний верх или низ",
        Target::Tab(Page::Amp) => "Как звук начинается и затихает",
        Target::Tab(Page::Lfo1 | Page::Lfo2 | Page::Lfo3) => {
            "LFо: сам крутит выбранную ручку по кругу"
        }
        Target::Machine(_) => "Другая модель: как звук устроен внутри",
        Target::Sound(_) => "Другой найденный звук, ноты останутся",
        Target::Pad(pad) if !song.is_open(pad) => "Этот звук ещё не найден в мире",
        Target::Pad(_) => "Выбрать дорожку. Цифра слева: клавиша",
        Target::Model(_) => "Поставить этот звук на дорожку и сыграть",
        Target::Button(Button::Record) => "Запись: играй под музыку, ноты лягут на шаги",
        Target::Button(Button::PlayStop) => "Пуск и стоп",
        Target::Button(Button::Undo) => "Отменить последнюю правку",
        Target::Button(Button::Slower) => "Медленнее",
        Target::Button(Button::Faster) => "Быстрее",
        Target::Button(Button::Clear) => "Убрать все шаги этой дорожки",
        Target::Step(_) if !groovebox.has_steps(song) => start(groovebox, song),
        Target::Step(_) if panel.family == Family::Drums => "Шаг: поставить или убрать удар",
        Target::Step(_) => "Шаг: поставить последнее сыгранное или убрать",
        Target::Key(_) => "Сыграй ноту, потом нажми на шаг",
        Target::Octave(true) => "Клавиши на октаву выше",
        Target::Octave(false) => "Клавиши на октаву ниже",
        Target::Fret(string, fret) => return about_fret(string, fret),
        Target::Chord(_) => "Аккорд целиком: сыграй и нажми на шаг",
        Target::Quality => "Мажор светлый, минор грустный, квинта для хрипа",
        Target::Strum(false) => "Удар вниз: от толстой струны к тонкой",
        Target::Strum(true) => "Удар вверх: от тонкой струны к толстой",
        Target::PutGuitar => "Заменит звук дорожки синт 1, ноты останутся",
        Target::Knob(_) | Target::Volume => "",
    }
    .into()
}

fn about_fret(string: usize, fret: usize) -> String {
    let note = sounds::note_text(super::guitar::key(string, fret));
    // Струны считают от тонкой.
    let string = super::guitar::STRINGS - string;
    match fret {
        0 => format!("{note}: струна {string}, открытая"),
        _ => format!("{note}: струна {string}, лад {fret}"),
    }
}

fn start(groovebox: &Groovebox, song: &Song) -> &'static str {
    let panel = groovebox.panel(song);
    match panel.family {
        Family::Guitar if panel.no_guitar => "Нажми кнопку, чтобы взять гитару",
        _ if !song.is_open(groovebox.pad) => "Этот звук ещё не найден: он спит где-то в мире",
        _ if !groovebox.has_steps(song) => "Играй на клавишах: ноты этой дорожки задаёт партия",
        Family::Drums => "Выбери пэд и нажми на шаги внизу",
        Family::Synths => "Сыграй ноту и нажми на шаг, чтобы её поставить",
        Family::Guitar => "Выбери аккорд или ноту на грифе и нажми на шаг",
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
        [first, ..] => format!("Аккорд от {}", sounds::note_class(first)),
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
        Level => return "громкость дорожки",
        Pan => return "левее или правее",
        Drive => return "перегруз: гуще и грязнее",
        Drift => return "каждая нота чуть другая",
        FilterType => return "что оставить: низ, верх или середину",
        Cutoff => return "где резать. Левее глуше, правее ярче",
        Resonance => return "свист на самом срезе",
        FilterDepth => return "насколько срез движется на каждой ноте",
        FilterAttack => return "как долго фильтр открывается",
        FilterDecay => return "как долго фильтр возвращается",
        FilterSustain => return "где фильтр стоит, пока держат ноту",
        FilterRelease => return "как фильтр уходит после ноты",
        AmpAttack => return "как плавно нота начинается",
        AmpHold => return "сколько нота держится на пике",
        AmpDecay => return "как долго спадает до полки",
        AmpSustain => return "громкость, пока держат ноту",
        AmpRelease => return "сколько звучит после отпускания",
        Lfo1Speed | Lfo2Speed | Lfo3Speed => return "как быстро качает",
        Lfo1Mult | Lfo2Mult | Lfo3Mult => return "во сколько раз ускорить",
        Lfo1Fade | Lfo2Fade | Lfo3Fade => return "качание вступает не сразу",
        Lfo1Dest | Lfo2Dest | Lfo3Dest => return "какую ручку крутить",
        Lfo1Wave | Lfo2Wave | Lfo3Wave => return "форма качания",
        Lfo1Phase | Lfo2Phase | Lfo3Phase => return "с какого места начинать",
        Lfo1Mode | Lfo2Mode | Lfo3Mode => return "начинать ли заново с каждой нотой",
        Lfo1Depth | Lfo2Depth | Lfo3Depth => return "сила качания. Посередине ноль",
        _ => {}
    }
    match sounds::label(machine, param) {
        "ТОН" => "выше или ниже",
        "СПАД" => "как долго затихает",
        "СДВИГ" => "насколько выше начинается удар",
        "ВРЕМЯ" => "как быстро высота встаёт на место",
        "КЛИК" => "щелчок в начале удара",
        "ЯРКО" => "больше верха",
        "ЖАР" => "перегруз внутри самого звука",
        "УДАР" => "насколько резко начало",
        "ШУМ" => "сколько шума подмешать",
        "ФОРМА" => "от мягкой волны к жёсткой",
        "ПРУЖ" => "пружины под барабаном",
        "БАЛАНС" => "какой из двух тонов громче",
        "ХВОСТ" => "сколько тянется остаток звука",
        "ПАУЗА" => "промежуток между хлопками",
        "РУКИ" => "сколько ладоней хлопает",
        "ЭХО" => "сколько комнаты вокруг хлопка",
        "ФОКУС" => "уже и звонче",
        "ВОЗДУХ" => "шипение на самом верху",
        "ВТОРОЙ" => "высота второго тона",
        "КОЖА" => "шлепок по мембране",
        "МЕТАЛЛ" => "сколько металлического звона",
        "БЛЕСК" => "как долго светит верх",
        "ШИРИНА" => "форма волны: от полной к носовой",
        "ВОЛНА" | "ВОЛНА1" | "ВОЛНА2" => "форма волны, от неё окраска",
        "ХОР" => "тоны чуть расстроены, звук шире",
        "ИЗГИБ" => "насколько волна меняет окраску",
        "КОПИИ" => "сколько раз повторить волну сразу",
        "ДЫШИТ" => "окраска сама медленно плавает",
        "МЕСТО" => "от первой волны ряда к последней",
        "ТАБЛИЦА" => "ряд волн, от него окраска",
        "САБ" => "тон октавой ниже",
        "СКОЛЬЗ" => "нота плавно переезжает в следующую",
        "ИЗ ЧЕГО" => "материал предмета",
        "ТВЁРД" => "чем бьют: от войлока к дереву",
        "АРП" => "одна нота рассыпается на несколько",
        "ХРУСТ" => "грубее, как старая приставка",
        "СВИСТ" => "ветер поёт",
        "ПОРЫВ" => "как сильно меняется ветер",
        "КАПЛИ" => "как часто падают капли",
        "ДОЖДЬ" => "сколько ровного дождя",
        "ЗВОН" => "верхний звон камертона",
        "ДАТЧИК" => "где стоит датчик: мягче или резче",
        "РЫК" => "рычит на сильных нотах",
        "БИЕНИЕ" => "тон медленно плавает",
        "СТУК" => "слышно механику клавиш",
        "КАСАНИЕ" => "сильнее отвечает на силу нажатия",
        _ => "",
    }
}

fn guitar_knob(param: ParamId) -> Option<&'static str> {
    Some(match param {
        Knob1 => "сколько звенит струна",
        Knob2 => "от подушечки пальца к твёрдому медиатору",
        Knob3 => "где щипать: у подставки звонче, к грифу мягче",
        Knob4 => "слева датчик у подставки, справа у грифа",
        Knob5 => "ручка тона на гитаре: больше верха",
        Knob6 => "перегруз усилителя: от чистого к хрипу",
        Knob7 => "ладонь на струнах: короче и глуше",
        Knob8 => "усилитель выделяет верхнюю середину",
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
