# Прежний герой: рыжий кот

Рисунок кота на четырёх лапах, третьего облика героя. В сборку файл не входит.
Чтобы вернуть: положить `cat.rs` в `src/art/`, добавить `Skin::Cat` в `src/art/skin.rs` и лицо на кнопку паузы.
Опущенные руки даёт `cat::squat`, с топором и палочкой кот садится (`sitting` в `cat::draw` равен 1).

Лицо для `src/pause/view.rs`:

```rust
const CAT_FACE: [&str; 14] = [
    ".YY..........YY.",
    ".ypY........Ypy.",
    ".yppyYyYYyYyppy.",
    ".yyyyYyYYyYyyyy.",
    "yyyyyyyyyyyyyyyy",
    "ywkkkwyyyywkkkwy",
    "ykwwkkyyyykwwkky",
    "ykwkkkyyyykwkkky",
    "ykkkkkyyyykkkkky",
    "ywkkkwsppswkkkwy",
    "YyssksskksskssyY",
    ".YsssskrrkssssY.",
    "..YssssppssssY..",
    "....YYYYYYYY....",
];
```
