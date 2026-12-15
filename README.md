# Calculator for Windows · Rust

[English](#english) · [Русский](#русский)

## English

Open **calculator-win11-rust-2.3.exe** on Windows x64. No Rust installation is needed to run the executable.

### Language

The first launch follows your Windows display language. Russian selects the Russian interface. English and other languages select English. Open **☰ → Settings → Language** to switch immediately between **English**, **Русский** and **Use system setting**. The choice is saved in `%LOCALAPPDATA%\RustExpressionCalculator\language.txt`. The system option checks Windows again on launch.

### Calculator modes

| Shortcut | Mode | Example |
| --- | --- | --- |
| Alt+1 | Standard | `200 + 10 % =` gives `220`. Operations run left to right. |
| Alt+2 | Scientific | Enter `sin(90)` in DEG mode and press Enter. |
| Alt+3 | Graphing | Select **ƒₓ**, enter `y=x^2` or `x^2+y^2=4`. Return to the plot with the graph button. Scroll to zoom and drag to pan. |
| Alt+4 | Programmer | Select HEX, DEC, OCT or BIN. Change word size or toggle bits. |
| Alt+5 | Date calculation | Compare two dates or add and subtract years, months and days. |

The default window measures 322 × 509 at 100% scale. Click either converter amount to change the direction. The menu also includes 13 converters. Currency uses [Frankfurter](https://frankfurter.dev/) and needs internet access to load reference rates. The conversion amount stays on your PC.

In Standard, Enter evaluates, Esc resets, Delete clears the current entry, Backspace removes a digit and F9 changes the sign. Ctrl+C and Ctrl+V copy and paste numbers. MS stores a value, MR recalls it and MC clears memory. The history icon opens recent calculations. The pin button keeps the calculator above other windows.

### Build and test

Use current stable Rust and Cargo. On Windows GNU, include MinGW-w64 `as.exe` and `dlltool.exe` in PATH.

```sh
cargo run --locked --features gui --bin calculator-gui
cargo test --locked --features gui
cargo build --locked --release --features gui --bin calculator-gui
```

Cargo writes the desktop executable to `target/release/calculator-gui.exe`. The separate CLI evaluates expressions with precedence and parentheses. Run `cargo run --quiet -- "(2 + 3) * 4"`. In the CLI, `%` means remainder.

### Scope and credits

This independent Rust implementation uses Windows Calculator 11.2607.0.0 as its reference. It uses floating-point arithmetic, numeric graph plotting and a separate exchange-rate provider. Precision, graph analysis, advanced layouts and some shortcuts differ from the Windows app.

Icons, unit labels, conversion factors and navigation glyphs are adapted from [Microsoft Calculator](https://github.com/microsoft/calculator/tree/e6b8a4e). See the [MIT license](LICENSE-MICROSOFT-CALCULATOR) and [notices](NOTICE-MICROSOFT-CALCULATOR.txt).

## Русский

Откройте **calculator-win11-rust-2.3.exe** в Windows x64. Для запуска готовой программы установка Rust не требуется.

### Язык

При первом запуске приложение использует язык интерфейса Windows. Для русской системы выбирается русский, для английской и остальных — английский. Откройте **☰ → Параметры → Язык** и выберите **Русский**, **English** или **Как в Windows**. Интерфейс переключится сразу. Выбор сохраняется в `%LOCALAPPDATA%\RustExpressionCalculator\language.txt`. В системном режиме язык Windows проверяется при запуске.

### Режимы калькулятора

| Клавиши | Режим | Пример |
| --- | --- | --- |
| Alt+1 | Обычный | `200 + 10 % =` даёт `220`. Действия выполняются слева направо. |
| Alt+2 | Инженерный | В режиме DEG введите `sin(90)` и нажмите Enter. |
| Alt+3 | Построение графиков | Нажмите **ƒₓ** и введите `y=x^2` или `x^2+y^2=4`. Вернитесь к графику кнопкой с диаграммой. Колесо мыши меняет масштаб, перетаскивание сдвигает график. |
| Alt+4 | Программист | Выберите HEX, DEC, OCT или BIN. Можно менять разрядность и переключать биты. |
| Alt+5 | Вычисление даты | Сравните две даты или прибавьте и вычтите годы, месяцы и дни. |

При масштабе 100% размер окна по умолчанию составляет 322 × 509. Чтобы изменить направление пересчёта, нажмите на нужное число. В меню есть 13 конвертеров. Для загрузки справочных курсов валют с [Frankfurter](https://frankfurter.dev/) нужен интернет. Сумма конвертации остаётся на компьютере.

В обычном режиме Enter вычисляет результат, Esc сбрасывает вычисление, Delete очищает ввод, Backspace удаляет цифру, F9 меняет знак. Ctrl+C и Ctrl+V копируют и вставляют числа. MS сохраняет значение, MR вызывает его, MC очищает память. Значок журнала открывает недавние вычисления. Кнопка закрепления оставляет калькулятор поверх других окон.

### Сборка и проверка

Установите стабильную версию Rust с Cargo. Для Windows GNU добавьте в PATH каталог с `as.exe` и `dlltool.exe` из MinGW-w64.

```sh
cargo run --locked --features gui --bin calculator-gui
cargo test --locked --features gui
cargo build --locked --release --features gui --bin calculator-gui
```

Cargo создаст файл `target/release/calculator-gui.exe`. Отдельная консольная версия учитывает приоритет операций и скобки. Запустите `cargo run --quiet -- "(2 + 3) * 4"`. В консоли `%` означает остаток от деления.

### Особенности реализации и источники

Образцом для этой реализации на Rust послужил Windows Calculator 11.2607.0.0. Программа использует числа с плавающей точкой, численное построение графиков и отдельный источник валютных курсов. Точность, анализ графиков, компоновка дополнительных режимов и некоторые клавиатурные сокращения отличаются от приложения Windows.

Значки, названия единиц, коэффициенты пересчёта и символы меню адаптированы из [Microsoft Calculator](https://github.com/microsoft/calculator/tree/e6b8a4e). См. [лицензию MIT](LICENSE-MICROSOFT-CALCULATOR) и [уведомления](NOTICE-MICROSOFT-CALCULATOR.txt).
