# Calculator for Windows · Rust

[English](#english) · [Русский](#русский)

## English

Open **calculator-win11-rust-2.5.exe** on Windows x64. No Rust installation is needed to run the executable.

### Language

The app follows the Windows display language automatically. Russian selects Russian. All other languages use English. Restart the app after changing the Windows display language. Earlier manual language selections are ignored.

### Calculator modes

| Shortcut | Mode | Example |
| --- | --- | --- |
| Alt+1 | Standard | `200 + 10 % =` gives `220`. Operations run left to right. |
| Alt+2 | Scientific | Enter `sin(90)` in DEG mode and press Enter. |
| Alt+3 | Graphing | Select **ƒₓ**, enter `y=x^2` or `x^2+y^2=4`. Return to the plot with the graph button. Scroll to zoom and drag to pan. |
| Alt+4 | Programmer | Select HEX, DEC, OCT or BIN. Change word size or toggle bits. |
| Alt+5 | Date calculation | Compare two dates or add and subtract years, months and days. |

The default window measures 320 × 500 at 100% scale. Click either converter amount to change the direction. The menu also includes 13 converters. Currency reads the Windows Calculator currency tables when available. **Update rates** reloads those local files. To obtain a newer Windows quote, update the original app first. If the tables are missing or unreadable, the app requests rates from [Frankfurter](https://frankfurter.dev/). The conversion amount stays on your PC.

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

This independent Rust implementation uses Windows Calculator 11.2607.0.0 as its reference. It uses floating-point arithmetic, numeric graph plotting and a fallback exchange-rate provider. Precision, graph analysis, advanced layouts and some shortcuts differ from the Windows app.

Icons, unit labels, conversion factors and navigation glyphs are adapted from [Microsoft Calculator](https://github.com/microsoft/calculator/tree/e6b8a4e). See the [MIT license](LICENSE-MICROSOFT-CALCULATOR) and [notices](NOTICE-MICROSOFT-CALCULATOR.txt).

## Русский

Откройте **calculator-win11-rust-2.5.exe** в Windows x64. Для запуска готовой программы установка Rust не требуется.

### Язык

Калькулятор автоматически использует язык интерфейса Windows. Для русской системы включается русский, для остальных языков — английский. После смены языка Windows перезапустите приложение. Ранее сохранённый выбор языка игнорируется.

### Режимы калькулятора

| Клавиши | Режим | Пример |
| --- | --- | --- |
| Alt+1 | Обычный | `200 + 10 % =` даёт `220`. Действия выполняются слева направо. |
| Alt+2 | Инженерный | В режиме DEG введите `sin(90)` и нажмите Enter. |
| Alt+3 | Построение графиков | Нажмите **ƒₓ** и введите `y=x^2` или `x^2+y^2=4`. Вернитесь к графику кнопкой с диаграммой. Колесо мыши меняет масштаб, перетаскивание сдвигает график. |
| Alt+4 | Программист | Выберите HEX, DEC, OCT или BIN. Можно менять разрядность и переключать биты. |
| Alt+5 | Вычисление даты | Сравните две даты или прибавьте и вычтите годы, месяцы и дни. |

При масштабе 100% размер окна по умолчанию составляет 320 × 500. Чтобы изменить направление пересчёта, нажмите на нужное число. В меню есть 13 конвертеров. Курсы и названия валют берутся из локальных таблиц калькулятора Windows. Кнопка **Обновить курсы** перечитывает их. Для получения свежих курсов Windows сначала обновите их в оригинальном приложении. Если таблицы недоступны, используется [Frankfurter](https://frankfurter.dev/). Сумма конвертации остаётся на компьютере.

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

Образцом для этой реализации на Rust послужил Windows Calculator 11.2607.0.0. Программа использует числа с плавающей точкой, численное построение графиков и резервный источник валютных курсов. Точность, анализ графиков, компоновка дополнительных режимов и некоторые клавиатурные сокращения отличаются от приложения Windows.

Значки, названия единиц, коэффициенты пересчёта и символы меню адаптированы из [Microsoft Calculator](https://github.com/microsoft/calculator/tree/e6b8a4e). См. [лицензию MIT](LICENSE-MICROSOFT-CALCULATOR) и [уведомления](NOTICE-MICROSOFT-CALCULATOR.txt).
