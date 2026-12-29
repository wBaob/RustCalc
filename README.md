# RustCalc

[Русский](docs/README.ru.md)

A calculator for Windows written in Rust, modeled on Windows Calculator, with a desktop app and a separate command-line calculator.

[![Latest release](https://img.shields.io/github/v/release/wBaob/RustCalc)](https://github.com/wBaob/RustCalc/releases/latest)

**Desktop:** Windows x64

| Standard | Scientific |
| :---: | :---: |
| ![Standard mode with history](docs/screenshots/standard.png) | ![Scientific mode](docs/screenshots/scientific.png) |

| Graphing | Programmer | Converter |
| :---: | :---: | :---: |
| ![Graphing mode](docs/screenshots/graphing.png) | ![Programmer mode](docs/screenshots/programmer.png) | ![Length converter](docs/screenshots/converter.png) |

## Download

[Download RustCalc.exe](https://github.com/wBaob/RustCalc/releases/latest/download/RustCalc.exe) and run it. No installation is required. Each [release](https://github.com/wBaob/RustCalc/releases/latest) lists four files:

- **RustCalc.exe:** the calculator for Windows x64.
- **RustCalc-CLI.exe:** the command-line calculator.
- **RustCalc-VERSION.zip:** both programs, this README and the licenses.
- **SHA256SUMS.txt:** checksums to verify the files.

### If Windows warns when you start it

The programs are not code signed, so Windows SmartScreen may show a blue **Windows protected your PC** window. Choose **More info**, then **Run anyway**.

If the window comes back every time:

1. Take the program out of the ZIP first. Started from inside the ZIP, it is a new file on each launch.
2. Right-click the file, open **Properties**, tick **Unblock** and press **OK**. For a ZIP, do this before extracting it.

From version 2.10.0, each release file has a build record that the [GitHub CLI](https://cli.github.com/) can check: `gh attestation verify RustCalc.exe --repo wBaob/RustCalc`.

## Language

The app follows the Windows display language automatically. Russian selects Russian. All other languages use English. Restart the app after changing the Windows display language. Earlier manual language selections are ignored.

## Precision

Standard shows up to 16 significant digits and Scientific shows up to 32. Both store decimal values in memory and history. Scientific and the CLI keep whole powers exact up to 4096 digits and accept results from 1e-9999 to 1e9999. Graphing evaluates expressions with the scientific engine and uses floating-point coordinates for drawing. Converters use decimal coefficients and exchange rates. The source data limits their accuracy. The separate command-line evaluator uses the same decimal engine as Scientific.

The desktop app draws with the Windows fonts, which it maps instead of copying, and keeps its glyph atlas small.

Run `cargo bench` to time Standard and Scientific calculations without drawing or history updates. Memory measurements of the app are in [docs/benchmarks.md](docs/benchmarks.md).

## Calculator modes

| Shortcut | Mode | Example |
| --- | --- | --- |
| Alt+1 | Standard | `200 + 10 % =` gives `220`. Operations run left to right. |
| Alt+2 | Scientific | Type `sin(90)` in DEG mode and press Enter. Press = again to repeat the last operation. Left, Right, Home, End or a click move the cursor to edit inside an expression. F3, F4 and F5 choose DEG, RAD and GRAD, F9 changes the sign, Ctrl+M, Ctrl+R, Ctrl+L, Ctrl+P and Ctrl+Q work memory (MS, MR, MC, M+, M−) and Ctrl+H opens history. |
| Alt+3 | Graphing | Select **ƒₓ**, enter `y=x^2` or `x^2+y^2=4`. Return to the plot with the graph button. Scroll, Ctrl+scroll or pinch to zoom toward the pointer and drag to pan. **Key points** in the graph settings marks roots, minima, maxima, the y-intercept and intersections; point at a mark to see its coordinates. Arrows move the plot, + and − zoom and 0 or Home returns to the opening view. |
| Alt+4 | Programmer | Select HEX, DEC, OCT or BIN. Operators take precedence as in Windows Calculator, so `2 + 3 × 4` is 14. Change word size or toggle bits. Pasted numbers may start with `0x`, `0o` or `0b`; a number too large for the word size shows Overflow. Ctrl+M stores, Ctrl+R recalls and Ctrl+L clears memory, as does a right-click on the memory button. F5 to F8 choose HEX, DEC, OCT and BIN; F12, F2, F3 and F4 choose 64, 32, 16 and 8 bits. |
| Alt+5 | Date calculation | Compare two dates or add and subtract years, months and days. |

The default window measures 320 × 500 at 100% scale. Click either converter amount to change the direction. Each converter remembers the units last chosen. The menu also includes 13 converters. Currency downloads daily rates from [Frankfurter](https://frankfurter.dev/) and keeps a copy for offline use. Without a connection it uses that copy, then the Windows Calculator currency tables. It opens on US dollars and the currency of your Windows region. The currency lists are sorted by name and have a search box that takes a country, currency or code. **Update rates** downloads them again. The conversion amount stays on your PC.

In Standard, Enter evaluates, Esc resets, Delete clears the current entry, Backspace removes a digit and F9 changes the sign, R takes 1/x, Q squares and @ takes the square root. Ctrl+C and Ctrl+V copy and paste numbers. MS stores a value, MR recalls it and MC clears memory. The history icon opens recent calculations. The pin button keeps the calculator above other windows. The theme, window size and position, converter units, open page, Standard and Scientific history and memory, graph expressions and settings, angle units and the Programmer base and word size are kept in `%LOCALAPPDATA%\RustCalc\state.json` between runs.

## Build and test

Use Rust 1.95 or newer. On Windows GNU, include MinGW-w64 `as.exe` and `dlltool.exe` in PATH. The desktop app targets Windows, but it also builds on Linux so that its headless tests can run there. GitHub Actions runs formatting, Clippy and the tests on Linux and Windows for every pull request and every push to `main`, and checks the dependencies for security advisories every week. On Windows, `build.rs` adds the icon and version details to the executables.

```sh
cargo run --locked --features gui --bin rustcalc-gui
cargo test --locked --features gui
cargo build --locked --release --features gui --bin rustcalc-gui
```

Cargo writes the desktop executable to `target/release/rustcalc-gui.exe`.

The programs carry the licenses of the libraries built into them. After adding, removing or updating a library, run `packaging/third-party-licenses.py`; CI checks that `licenses/THIRD-PARTY.txt` is current. The publishing steps for winget and Scoop are in [docs/publishing.md](docs/publishing.md).

To publish a release, set the version in `Cargo.toml` and give the `Unreleased` section of `CHANGELOG.md` that version. Once that is on `main`, open **Actions → Release → Run workflow** on GitHub and run it on `main`, or push a tag such as `v2.7.1`. The release workflow then builds, tests and publishes the executables and creates the tag if it doesn't exist yet. Don't create the release on the Releases page, because the workflow would then fail to publish it.

The separate CLI evaluates expressions with precedence and parentheses and keeps decimal digits exact. Run `cargo run --quiet -- "(2 + 3) * 4"`, or run it without an expression to enter lines one by one; `help` shows what a line can hold.

- **Functions:** everything Scientific offers, such as `sqrt`, `sin`, `ln` and `fact` (which takes fractions through the gamma function), plus `gcd`, `lcm`, `nCr`, `nPr`, `round`, `min`, `max`, `atan2`, `hypot` and `rand()`. `min`, `max`, `gcd` and `lcm` take any number of arguments, and `5!` is a factorial. Names work in any case, and `tg`, `ctg`, `lg`, `arcsin`, `arctg` and the like name the same functions.
- **Input:** a comma is a decimal separator, so a semicolon separates function arguments, as in `root(8; 3)`. In English, a line with a number such as `1,000` gets a note that it was read as 1. `%` means remainder. The multiplication sign can be left out, as in `2pi` or `3(1 + 2)`, and `π`, `√`, `²` and `³` work too.
- **Other bases:** integers can be written as `0x1F`, `0o17` or `0b101`, and `hex(255)`, `oct(…)` or `bin(…)` around the whole line, or after `a =`, writes a whole result in base 16, 8 or 2.
- **Variables:** `a = 5` stores a value for later lines, and `ans` holds the last result.
- **Units:** `convert 5 km mi` converts between any units of the converter pages, by name or short form, such as `convert 100 °F to °C`, `convert 5km m` or `convert 2 fl oz mL`. `units` lists them all.
- **Output:** results with more than 32 integer digits or below 1e-8 are written with one exponent, such as `1.6069380442589902755419620923412e+60`.
- **Options:** `--rad` or `--grad` change the angle unit from degrees, `--digits N` rounds to fewer digits, `--lang en` or `--lang ru` chooses the language (by default the system's), `--licenses` prints the licenses and `--version` prints the version.

## Scope and credits

This independent Rust implementation uses Windows Calculator 11.2607.0.0 as its reference. It calculates with exact decimals, plots graphs from samples and takes exchange rates from Frankfurter. Precision, graph analysis, advanced layouts and some shortcuts differ from the Windows app.

Key and navigation glyphs, unit labels and conversion factors are adapted from [Microsoft Calculator](https://github.com/microsoft/calculator/tree/e6b8a4e). See the [MIT license](licenses/LICENSE-MICROSOFT-CALCULATOR) and [notices](licenses/NOTICE-MICROSOFT-CALCULATOR.txt).

The licenses of the Rust libraries built into the programs are in [licenses/THIRD-PARTY.txt](licenses/THIRD-PARTY.txt).

RustCalc itself is released under the [MIT license](LICENSE).

## Project structure

```text
src/lib.rs          Calculation library shared by the app and the CLI
src/expr.rs         Expression parser with exact decimal literals
src/precise.rs      Scientific engine with 32 significant digits
src/plot.rs         Fast graph evaluation with error bounds
src/standard.rs     Standard keypad engine
src/programmer.rs   Programmer keypad engine
src/units.rs        Unit tables and conversion
src/currency.rs     Currency cross rates
src/dates.rs        Date difference and date arithmetic
src/format.rs       Number formatting for every mode
src/main.rs         CLI expression evaluator
src/gui/main.rs     Desktop application entry point
src/gui/app.rs      Window, Standard, panels and Settings
src/gui/widgets.rs  Keys, labels and colors
src/gui/locale.rs   English and Russian text
src/gui/state.rs    What the app keeps between runs
src/gui/modes/      Scientific, Graphing, Programmer, Date and converter pages
src/gui/assets/     Embedded icons and fonts
benches/        Calculation benchmarks
build.rs        Windows icon and version details
packaging/      Scoop, winget and license file generators
.github/        Continuous integration, audits and releases
docs/           Russian documentation and measurements
licenses/       Third-party licenses and notices
Cargo.toml      Package manifest
Cargo.lock      Locked dependency versions
```

See [CHANGELOG.md](CHANGELOG.md) for the version history.
