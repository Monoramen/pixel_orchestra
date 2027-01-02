//! Рисунки подсказок: чем разбудить источник. Образцы — в `docs/interface/icons.txt`.

/// Рисунок 11×11 из символов палитры.
pub type Hint = [&'static str; HINT_SIZE];
pub const HINT_SIZE: usize = 11;

pub const KNOCK: Hint = [
    "...........",
    "..y..y..y..",
    "...y.y.y...",
    "...........",
    "..kkkkkkk..",
    ".kwwwwwwwk.",
    ".kwkwkwkwk.",
    ".kwwwwwwwk.",
    ".kwwwwwwk..",
    "..kwwwwk...",
    "...kkkk....",
];

pub const CHASE: Hint = [
    "...........",
    ".kk...kk...",
    ".kwk..kwk..",
    ".kwwk.kwwk.",
    "..kwwkkwwwk",
    "...kwwkkwwk",
    "..kwwkkwwwk",
    ".kwwk.kwwk.",
    ".kwk..kwk..",
    ".kk...kk...",
    "...........",
];

pub const RUSTLE: Hint = [
    ".....j.....",
    "..j..j..j..",
    "..jj.j.jj..",
    "...j.j.j...",
    "j..jjjjj..j",
    "jj.jgjgj.jj",
    ".jjjgjgjjj.",
    "..jgggggj..",
    "..ggGgGgg..",
    "..gGGGGGg..",
    "...........",
];

pub const HOLD: Hint = [
    "...yyyyy...",
    "..yy...yy..",
    ".yy.....yy.",
    ".y..www..y.",
    ".y.wwwww.y.",
    ".y.wwwww...",
    ".y.wwwww...",
    ".y..www....",
    ".yy........",
    "..yy.......",
    "...yyy.....",
];

/// То же кольцо целиком: пока кнопку держат, оно закрашивается по кругу.
pub const HOLD_RING: Hint = [
    "...yyyyy...",
    "..yy...yy..",
    ".yy.....yy.",
    ".y..www..y.",
    ".y.wwwww.y.",
    ".y.wwwww.y.",
    ".y.wwwww.y.",
    ".y..www..y.",
    ".yy.....yy.",
    "..yy...yy..",
    "...yyyyy...",
];

pub const GATHER: Hint = [
    ".....k.....",
    "....kyk....",
    "...kyyyk...",
    "....kyk....",
    ".....k.....",
    "..k.....k..",
    ".kck...kpk.",
    "kccck.kpppk",
    ".kck...kpk.",
    "..k.....k..",
    "...........",
];

pub const LIGHT: Hint = [
    ".....y.....",
    "....yy.....",
    "....yyy....",
    "...yyoyy...",
    "...yooyy...",
    "..yyoooyy..",
    "..yoowooy..",
    "..yowwwoy..",
    "..yyowoyy..",
    "...yyyyy...",
    "...........",
];

/// Огонёк, который надо собрать.
pub const SPARK: [&str; 9] = [
    "....y....",
    "....y....",
    "...yyy...",
    "..yywyy..",
    "yyywwwyyy",
    "..yywyy..",
    "...yyy...",
    "....y....",
    "....y....",
];

/// Калитка со стрелкой: её можно открыть или закрыть.
pub const GATE: Hint = [
    ".k.......k.",
    ".w.kkkkk.w.",
    ".w.w.w.w.w.",
    ".wkwkwkwkw.",
    ".w.w.w.w.w.",
    ".wkwkwkwkw.",
    ".w.w.w.w.w.",
    "...........",
    "..y.....y..",
    ".yyyyyyyyy.",
    "..y.....y..",
];
