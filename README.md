# Calculator for Windows · Rust

[Русский](docs/README.ru.md)

An independent Rust implementation of Windows Calculator, with a desktop GUI and a separate command-line expression evaluator.

**Version:** 2.6.3 · **Desktop:** Windows x64

## Download

[Download the Windows x64 calculator](https://github.com/wBaob/RustCalc/releases/latest/download/calculator-windows-x64.exe) and run the EXE. No installation is required. [Release notes](https://github.com/wBaob/RustCalc/releases/latest).

## Language

The app follows the Windows display language automatically. Russian selects Russian. All other languages use English. Restart the app after changing the Windows display language. Earlier manual language selections are ignored.

## Precision

Standard shows up to 16 significant digits and Scientific shows up to 32. Both store decimal values in memory and history. Graphing evaluates expressions with the scientific engine and uses floating-point coordinates for drawing. Converters use decimal coefficients and exchange rates. The source data limits their accuracy. The separate command-line evaluator uses the same decimal engine as Scientific.

Run `cargo run --release --features gui --example standard_probe` or replace `standard_probe` with `complex_probe` for local timings in nanoseconds. These measure calculation time and exclude drawing and history updates.

## Calculator modes

| Shortcut | Mode | Example |
| --- | --- | --- |
| Alt+1 | Standard | `200 + 10 % =` gives `220`. Operations run left to right. |
| Alt+2 | Scientific | Enter `sin(90)` in DEG mode and press Enter. |
| Alt+3 | Graphing | Select **ƒₓ**, enter `y=x^2` or `x^2+y^2=4`. Return to the plot with the graph button. Scroll to zoom toward the pointer and drag to pan. **Key points** in the graph settings marks roots, minima, maxima, the y-intercept and intersections; point at a mark to see its coordinates. |
| Alt+4 | Programmer | Select HEX, DEC, OCT or BIN. Change word size or toggle bits. |
| Alt+5 | Date calculation | Compare two dates or add and subtract years, months and days. |

The default window measures 320 × 500 at 100% scale. Click either converter amount to change the direction. The menu also includes 13 converters. Currency downloads daily rates from [Frankfurter](https://frankfurter.dev/) and keeps a copy for offline use. Without a connection it uses that copy, then the Windows Calculator currency tables. It opens on US dollars and the currency of your Windows region. **Update rates** downloads them again. The conversion amount stays on your PC.

In Standard, Enter evaluates, Esc resets, Delete clears the current entry, Backspace removes a digit and F9 changes the sign. Ctrl+C and Ctrl+V copy and paste numbers. MS stores a value, MR recalls it and MC clears memory. The history icon opens recent calculations. The pin button keeps the calculator above other windows. The theme, window size, Standard and Scientific history and memory, and graph expressions are kept in `%LOCALAPPDATA%\RustCalc\state.json` between runs.

## Build and test

Use Rust 1.88 or newer. On Windows GNU, include MinGW-w64 `as.exe` and `dlltool.exe` in PATH. The desktop app targets Windows, but it also builds on Linux so that its headless tests can run there. GitHub Actions runs formatting, Clippy and the tests on Linux and Windows for every push and pull request.

```sh
cargo run --locked --features gui --bin calculator-gui
cargo test --locked --features gui
cargo build --locked --release --features gui --bin calculator-gui
```

Cargo writes the desktop executable to `target/release/calculator-gui.exe`.

The separate CLI evaluates expressions with precedence and parentheses and keeps decimal digits exact. Run `cargo run --quiet -- "(2 + 3) * 4"`, or run it without an expression to enter lines one by one.

- **Functions:** everything Scientific offers, such as `sqrt`, `sin`, `ln` and `fact` (which takes fractions through the gamma function), plus `gcd`, `lcm`, `nCr`, `nPr`, `round`, `min`, `max`, `atan2`, `hypot` and `rand()`.
- **Input:** a comma is a decimal separator, so a semicolon separates function arguments, as in `root(8; 3)`. `%` means remainder. The multiplication sign can be left out, as in `2pi` or `3(1 + 2)`, and `π`, `√`, `²` and `³` work too.
- **Variables:** `a = 5` stores a value for later lines, and `ans` holds the last result.
- **Units:** `convert 5 km mi` converts between any units of the converter pages, by name or short form, such as `convert 100 °F °C`.
- **Output:** results with more than 32 integer digits or below 1e-8 are written with one exponent, such as `1.6069380442589902755419620923412e+60`.
- **Options:** `--rad` or `--grad` change the angle unit from degrees, `--digits N` rounds to fewer digits, `--lang en` or `--lang ru` chooses the language (by default the system's), and `--version` prints the version.

## Version 2.6.3 optimization results

The same Ryzen 5 PRO 5650G Windows 11 Pro PC ran the published 2.6.2 and the 2.6.3 release build. All 34 tests passed (4 CLI and 30 GUI), including currency checks, graph cache and precision checks, and deferred font loading. All 20,007 CLI expressions and errors matched, as did the 15 scientific examples at 32 significant digits.

| Metric | 2.6.2 | 2.6.3 |
| --- | ---: | ---: |
| GUI EXE size, MiB | 7.30 | 6.98 |
| CLI EXE size, KiB | 337.00 | 337.00 |
| Idle GUI working set, MiB | 82.60 | 82.99 |
| GUI private committed memory, MiB | 77.19 | 76.27 |
| Launch until visible window, ms | 252.79 | 247.01 |
| CLI 200,000 expressions, ms | 179.52 | 166.27 |
| CLI working set after stress test, MiB | 9.10 | 9.10 |
| CLI private committed memory after stress test, MiB | 2.91 | 2.91 |

### On-screen response, ms

| Action | 2.6.2 | 2.6.3 |
| --- | ---: | ---: |
| Standard — 12345 + 6789 | 19.4 | 24.8 |
| Standard — 12345 × 6789 | 23.1 | 20.0 |
| Standard — 123456789 ÷ 9 | 21.8 | 23.5 |
| Scientific — 12345 × 6789 + 5 | 22.3 | 23.2 |
| Scientific — 123456789 ÷ 9 + 5 | 22.7 | 21.8 |
| Scientific — 99999 + 88888 × 7 | 20.9 | 24.8 |
| Plot x² | 62.2 | 61.0 |
| Plot 2x + 1 | 58.9 | 59.1 |
| Plot x² + y² = 4 | 95.6 | 62.9 |

All values are medians. GUI memory was sampled in Standard mode after warm-up over four independent launches per version, with seven readings each. The CLI stress test used an eight-million-digit number followed by short expressions. Response used eight trials per expression with clipboard verification. Graphing used ten repeated displays per function; cached samples apply when the expression and viewport match. Timings include screen capture. Startup used ten alternating fresh-process launches per version and required a visible Calculator window. The Windows file cache was left intact.

Engine speed ratios relative to 2.6.2 ranged from 1.04 to 1.07× for four Standard examples and from 0.96 to 1.02× for the 15 Scientific examples.

### Repeated graph frames without GPU rendering

| Function | 2.6.2, ms | 2.6.3, ms |
| --- | ---: | ---: |
| sin(x)+x^2 | 3.134 | 0.026 |
| x^2+y^2=4 | 7.934 | 0.024 |
| x^2+y^2<=4 | 7.858 | 0.028 |

Mean time of 30 frames after three warm-up frames in headless egui with a fixed viewport. Timing includes generating draw geometry and excludes GPU rendering and screen capture.

## Version 2.6.2 optimization results

The same Ryzen 5 PRO 5650G Windows 11 Pro PC ran the published 2.6.1 executables and the 2.6.2 release builds. All 31 tests passed (4 CLI and 27 GUI), including both currency tests. The CLI produced identical results and errors for 20,007 expressions. All 15 scientific examples agreed with the reference at 32 significant digits.

| Metric | 2.6.1 | 2.6.2 |
| --- | ---: | ---: |
| GUI EXE size, MiB | 16.87 | 7.30 |
| CLI EXE size, MiB | 1.19 | 0.33 |
| Idle GUI working set, MiB | 83.34 | 82.57 |
| GUI private committed memory, MiB | 78.01 | 77.65 |
| Launch until visible window, ms | 252.79 | 247.01 |
| CLI 200,000 expressions, ms | 259.46 | 183.58 |
| CLI working set after stress test, MiB | 15.56 | 9.03 |
| CLI private committed memory after stress test, MiB | 13.46 | 2.91 |
| CLI peak working set in stress test, MiB | 23.55 | 21.04 |

### On-screen response, ms

| Action | 2.6.1 | 2.6.2 |
| --- | ---: | ---: |
| Standard — 12345 + 6789 | 24.9 | 26.8 |
| Standard — 12345 × 6789 | 24.3 | 24.6 |
| Standard — 123456789 ÷ 9 | 27.3 | 25.8 |
| Scientific — 12345 × 6789 + 5 | 24.5 | 25.3 |
| Scientific — 123456789 ÷ 9 + 5 | 24.6 | 25.2 |
| Scientific — 99999 + 88888 × 7 | 31.8 | 24.0 |
| Plot x² | 57.4 | 57.8 |
| Plot 2x + 1 | 59.8 | 61.4 |

Values are medians. Idle GUI memory was sampled after warm-up over four independent launches per version, with seven readings per launch. The CLI stress test supplied an eight-million-digit number followed by short expressions. Response used eight trials per expression with clipboard verification, and graph display used ten trials from the plot button to the first colored curve. Screen capture time is included. Startup was measured with the normal Windows file cache.

The four Standard engine cases were 1.11–1.28× faster. Scientific engine speed ratios ranged from 0.98 to 1.09, close to the previous release with small changes in both directions. The Microsoft comparison below was measured on 2.6.1.

## Windows Calculator comparison (2.6.1)

Version 2.6.1 passed **31 tests** (4 CLI and 27 GUI), with zero failures or skips. The suite covers decimal memory and history, graph calculations, and unit and currency conversions.

Rust ran faster on all 19 measured expressions, by **11.72–21.04× in Standard** and **3.23–78.77× in Scientific**. All 15 Scientific results matched both engines and the mpmath reference at 32 significant digits.

Selected median times are in microseconds per expression. The comparison used a standalone build of Microsoft's Ratpack engine and excludes window startup, rendering, and history updates.

| Expression | Ratpack, µs | Rust, µs | Speedup |
| --- | ---: | ---: | ---: |
| 123456789 × 987654321 | 0.242 | 0.026 | 9.39× |
| 2¹⁰⁰ | 75.505 | 0.959 | 78.77× |
| √2 | 281.234 | 5.067 | 55.50× |
| sin(37°) | 38.064 | 10.779 | 3.53× |
| ln(3) | 42.112 | 12.741 | 3.31× |
| (42 + 7) × 3 ÷ 5 − 7 | 3.543 | 0.279 | 12.71× |

### App startup and response

RustCalc 2.6.1 and installed Windows Calculator 11.2607.0.0 ran on the same AMD Ryzen 5 PRO 5650G PC with Windows 11 Pro (build 26200). Times are in milliseconds, with the minimum and maximum in parentheses.

| Action | Windows Calculator, ms | RustCalc, ms |
| --- | ---: | ---: |
| Startup | 334.5 (299.0–368.0) | 278.5 (258.0–2715.0) |
| 12 345 + 6 789 | 45.8 (26.3–53.2) | 24.2 (18.8–29.1) |
| 12 345 × 6 789 | 47.9 (26.6–51.5) | 24.3 (18.7–26.6) |
| 123 456 789 ÷ 9 | 48.0 (25.9–59.9) | 21.8 (18.5–26.3) |

Startup used 10 launches per app with process exit between attempts. Timing ran from the launch command until a window titled Calculator was detected. Response used 20 timed trials per expression in Standard mode after warm-up. Timing ran from sending Enter until the first detected change in the on-screen result area. The result was checked via the clipboard after each trial. Response timing includes screen capture overhead.

### Resource use and disk size

| Metric | Windows Calculator | RustCalc 2.6.1 |
| --- | ---: | ---: |
| RAM working set, MiB | 110.44 | 118.01 |
| Private committed memory, MiB | 77.70 | 104.83 |
| Idle CPU, % of one logical core | 0.16 | 0.00 |
| Allocated on disk, MiB | 18.62 | 16.87 |

Memory and CPU were measured while the Standard window was active, in two 10-second idle intervals per app. The table reports medians. A reading of 0.00% means the process CPU counter did not increase during the short observation. Disk usage is the sum of allocated bytes for files in the main installed Windows Calculator package and the allocated bytes for the published RustCalc desktop EXE. Shared system dependencies and user data are excluded. A cold boot and cache-controlled startup comparison is pending. The startup table above reports fresh processes in a running Windows session.

### Scientific response and graph display

| Action | Windows Calculator, ms | RustCalc 2.6.1, ms |
| --- | ---: | ---: |
| 12 345 × 6 789 + 5 | 47.6 | 24.3 |
| 123 456 789 ÷ 9 + 5 | 47.7 | 24.5 |
| 99 999 + 88 888 × 7 | 47.8 | 25.3 |
| Plot x² | 101.9 | 57.1 |
| Plot 2x + 1 | 96.7 | 58.7 |

Times are medians. Scientific mode used 20 trials per expression from Enter until the result area changed, with each answer checked via the clipboard. Graphing used 10 trials per function from clicking the plot button after entering the formula until a colored curve became visible. Graph timings include switching views and drawing. Each app used its own graph scale. Both timings include screen capture.

## Scope and credits

This independent Rust implementation uses Windows Calculator 11.2607.0.0 as its reference. It uses floating-point arithmetic, numeric graph plotting and a fallback exchange-rate provider. Precision, graph analysis, advanced layouts and some shortcuts differ from the Windows app.

Icons, unit labels, conversion factors and navigation glyphs are adapted from [Microsoft Calculator](https://github.com/microsoft/calculator/tree/e6b8a4e). See the [MIT license](licenses/LICENSE-MICROSOFT-CALCULATOR) and [notices](licenses/NOTICE-MICROSOFT-CALCULATOR.txt).

RustCalc itself is released under the [MIT license](LICENSE).

## Project structure

```text
src/lib.rs          Calculation library shared by the app and the CLI
src/expr.rs         Expression parser with exact decimal literals
src/precise.rs      Scientific engine with 32 significant digits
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
src/gui/modes/      Scientific, Graphing, Programmer, Date and converter pages
src/gui/assets/     Embedded icons and fonts
.github/        Continuous integration
examples/       Calculation benchmarks
docs/           Russian documentation
licenses/       Third-party license and notices
Cargo.toml      Package manifest
Cargo.lock      Locked dependency versions
```

See [CHANGELOG.md](CHANGELOG.md) for the version history.
