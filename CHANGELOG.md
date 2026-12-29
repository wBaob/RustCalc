# Changelog

Versions below correspond to the original commits and package versions in Cargo.toml.

## [2.10.0](https://github.com/wBaob/RustCalc/releases/tag/v2.10.0)

### Fixed

- Draw flat lines such as `y=3`, which vanished at 100% display scale, and use one scale for both graph axes, so circles look round.
- Keep full precision in `ln`, `asin`, `sinh` and `cosh`: `floor(exp(ln(3)))` gave 2 and `e^ln(5)-5` was not 0.
- Give Programmer operators the precedence of Windows Calculator, so `2 + 3 × 4` is 14, and keep typing after ± in decimal.
- Keep the button that leaves the pinned view off the equation.
- Ignore characters in Scientific that an expression can't hold.
- Name all Russian converter units in the same form.
- Enter graph keypad keys at the cursor.

### Added

- Edit inside a Scientific expression with Left, Right, Home, End or a click; long expressions scroll instead of shrinking.
- Group the digits of Scientific results, history and memory.
- Zoom graphs with Ctrl+wheel and a pinch.
- Remember the window position and the units of each converter.
- Keep Scientific history and memory beside the keys in a wide window, with a larger result.
- Show history and memory entries right aligned, with long results broken between digits.
- In the CLI, note how `1,000` was read in English, accept `hex`, `oct` and `bin` in any case and after `a =`, and add `--licenses`.
- Show the licenses of built-in libraries in Settings and include them in the ZIP.

### Changed

- The programs built from source are now `rustcalc-gui` and `rustcalc-cli`. The release files keep their names.
- The app draws with Windows fonts only, which makes it smaller.
- Release files get a build record that `gh attestation verify` checks.

## [2.9.0](https://github.com/wBaob/RustCalc/releases/tag/v2.9.0)

### Fixed

- Finish `4^0.5`, `16^0.25`, `2.25^0.5` and `root(4; 2)`, which never returned: in Scientific and Graphing the window stopped responding.
- Give whole numbers where rounding error hid them: `floor(1/3*3)` was 0, `ceil(sqrt(2)^2)` was 3 and `(1/3*3) % 1` was 1.
- Keep large powers exact and accept results up to 1e9999, so `10^3000` has a value and `1e40/3*3 - 1e40` is 0.
- Convert terabytes as terabytes in the Russian CLI: `convert 1 ТБ ГБ` read `ТБ` as terabits. Terabits are now `Тбит`.
- Use the international BTU, and fix short names that were wrong or shared, such as carats, centigrams, bars and the binary bit units.
- Type functions, brackets and `^ % ! ² ³` in Scientific from the keyboard, use the comma as the argument separator in English, keep the sign of a negative number raised to a power, and repeat the last operation when = is pressed again.
- Read `1,234` pasted as a number as one thousand two hundred thirty-four in English instead of 1.234.
- In Programmer, don't read `1,5` as 15, keep the sign on Backspace and keep the outer expression after a closing bracket.
- Show the menu and window icons on Windows 10, keep the Russian Graphing title off its buttons, and keep Escape on an open list from clearing the amount.

### Added

- Name every currency in English and Russian, sort the lists by name and search them by country, currency or code, and say when the rates are saved ones.
- Keyboard shortcuts for Scientific, Programmer and Graphing, and R and Q in Standard; the README lists them.
- Keep the open page, angle units, graph settings and the Programmer base and word size between runs, and save when the window loses focus.
- In the CLI, read more unit names, `to`, `в` and `=` between units and numbers written against their unit, list units with `units`, show help with `help`, read function names in any case with their Russian-textbook aliases, and say when a function is missing its brackets.

### Faster and smaller

- Draw graphs with floating-point arithmetic that tracks its own error and asks the decimal engine only where that can't be trusted: in tests of 900 points per curve this was 2 to 500 times faster.
- Ship no time zone database and optimize across crates, which makes the app about 10% smaller.
- Run the workflows on actions that use Node 24.

### Download

- Name the release files after RustCalc: `RustCalc.exe` for the app, `RustCalc-CLI.exe` for the command-line calculator and `RustCalc-VERSION.zip` for both, and start the release notes with a short guide to them in Russian and English. The download link is now `releases/latest/download/RustCalc.exe`.
- Keep the winget and Scoop manifests with the workflow run instead of the release's file list, and fix the paths in them: the programs sit in a `RustCalc` folder inside the ZIP.

## [2.8.0](https://github.com/wBaob/RustCalc/releases/tag/v2.8.0)

- Show 0 when a sum cancels every digit that rounded operands carried, instead of the rounding error: `(1/3)*3 - 1` and `√2² − 2` in Scientific, the CLI and Graphing, and 1 ÷ 3 × 3 − 1 in Standard, gave −1e-100. Sums of exact numbers keep every digit.
- Show 0 for `sin(π)`, `tan(π)` and other multiples of π in radians instead of about 1e-64.
- Take odd roots of negative numbers with a negative degree: `root(-8; -3)` is −0.5 instead of undefined.
- Read pasted numbers with a `0x`, `0o` or `0b` prefix in Programmer, and show Overflow for a pasted number too large for the word size instead of silently keeping its low bits.
- Store, recall and clear Programmer memory with Ctrl+M, Ctrl+R and Ctrl+L, and name the right-click that clears it on the memory button.
- Read the factorial sign, as in `5!`, in every mode and in the CLI.
- Let `min`, `max`, `gcd` and `lcm` take any number of arguments.
- Read `0x1F`, `0o17` and `0b101` in the CLI, and write whole results in other bases with `hex(…)`, `oct(…)` and `bin(…)`.
- Build the release executables with one code generation unit and abort on panic, which makes them about a fifth smaller.
- Rename the Cargo package to `rustcalc` and give it keywords and categories. The executables keep their names.
- Remove the shortcut for single integer products and quotients, so `1/7` keeps the same 100 digits as every other quotient.
- Keep each history in a queue and Standard memory in one list, name the evaluator's size limits, and split the longest page methods of the desktop app.
- Drop the trailing space from the name of millimeters of mercury.
- Update eframe and egui from 0.33 to 0.38, which draw text with a new renderer. Building now needs Rust 1.95 or newer.
- Sign the executables with SignPath, submit new versions to winget and update a Scoop bucket from the release workflow, once their secrets are set up as [docs/publishing.md](docs/publishing.md) explains.
- Update zbus to 5.19.1, which fixes RUSTSEC-2026-0724, and drop the exception for it from the audit settings.

## [2.7.1](https://github.com/wBaob/RustCalc/releases/tag/v2.7.1)

- Map the Segoe fonts from the Windows font folder instead of reading them into memory, so egui no longer keeps two private copies of each font file.
- Keep the glyph atlas at most 2048 pixels wide instead of the driver's largest texture size, usually 16384 pixels. The same glyphs take a quarter of the memory or less, in the app and in the graphics driver.
- Together these use about 11 MiB less RAM and private memory on Windows, with the same launch time, results and drawing. See the [measurements](https://github.com/wBaob/RustCalc/blob/main/docs/benchmarks.md).

## [2.7.0](https://github.com/wBaob/RustCalc/releases/tag/v2.7.0)

- Read implied multiplication such as `2pi` and `3(1 + 2)`, and the symbols `π`, `√`, `∛`, `²` and `³`, in every mode and in the CLI.
- Evaluate factorials of fractions and negative fractions with the gamma function, as Windows Calculator does.
- Add `gcd`, `lcm`, `nCr`, `nPr`, `round`, `min`, `max`, `atan2`, `hypot` and `rand()`.
- Keep the constant `e` instead of recomputing it for every use, which makes expressions with `e` about five times faster.
- Store variables with `a = 5` and reuse the last result as `ans` in the CLI.
- Add the CLI options `--version`, `--rad`, `--grad`, `--digits` and `--lang`, with English messages and help. The CLI now follows the system language.
- Convert units in the CLI, as in `convert 5 km mi`.
- Move the Programmer, unit, currency and date engines and all number formatting into the `rustcalc` library, with their own tests, and keep errors as values that the app translates.
- Split the desktop app into modules for the window, widgets, fonts, platform code and each page, without `#[path]` attributes, and move its remaining Russian text into the translation table.
- Keep the theme, window size, Standard and Scientific history and memory, and graph expressions between runs. The theme saved by earlier versions is read once.
- Download currency rates from Frankfurter first, keep a copy for offline use, and fall back to the Windows Calculator tables. The converter opens on US dollars and the currency of the Windows region instead of tenge.
- Mark roots, extrema, the y-intercept and intersections in Graphing with the new **Key points** setting.
- Zoom graphs toward the pointer, always label the axes, and draw the plot in the dark theme.
- Parse each graph expression once instead of on every frame.
- Keep at most 100 Scientific history entries, as in Standard, and show Scientific history and memory with the display language's decimal separator.
- Name the window buttons and resize edges for screen readers.
- Give RustCalc its own icon and window name instead of borrowing Windows Calculator's, and embed the icon and version details in the executables.
- Update eframe to 0.33, replace the unmaintained `chrono` with `jiff`, and drop the separate `getrandom` dependency.
- Publish releases from a tag with GitHub Actions, with a ZIP, SHA-256 checksums and Scoop and winget manifests, and check dependencies for security advisories every week.
- Replace the timing examples with `cargo bench`, and move the measurements out of the README into `docs/benchmarks.md`.
- Share the calculation engines through a `rustcalc` library and replace the unmaintained `meval` parser with one that keeps decimal literals exact.
- Evaluate command-line expressions with the decimal engine, including Scientific functions and the constants `pi` and `e`.
- Report Programmer shifts by the word size or more as undefined, as Windows Calculator does.
- Build the desktop app on Linux for headless tests and add GitHub Actions for Linux, Windows and the minimum Rust version.
- Move to Rust 2024 with Rust 1.88 as the minimum version, and release RustCalc under the MIT license.
- Write very large and very small results with one exponent style, such as `1.6069380442589902755419620923412e+60`, in the CLI and Scientific.
- Accept `;` between function arguments, so the CLI can call `root`, `logbase` and `pow`, and say when a function gets the wrong number of arguments.
- Report results that are too large as out of range instead of undefined, and `0^-1` as division by zero.
- Show why Scientific and Graphing have no value: division by zero, overflow or invalid input.
- Read implied multiplication in Graphing, such as `x sin(x)`, `2abs(x)`, `2exp(x)` and `2e`, and keep `2 3` from becoming 23.
- Use exact unit definitions for miles per hour, knots, kilometers per hour, electron volts, binary data units above pebibytes, pressure units and a few other ratios. Some results now differ from Windows Calculator, which rounds these ratios.
- Point the feedback and project links in Settings to the RustCalc repository.

## [2.6.3](https://github.com/wBaob/RustCalc/releases/tag/v2.6.3)

- Cache graph samples for an unchanged viewport and expression, and reuse exact decimal literals and evaluation storage.
- Load the converter font on demand and release graph samples when leaving Graphing.
- Optimize supporting Windows and image libraries for smaller executable size.

## [2.6.2](https://github.com/wBaob/RustCalc/releases/tag/v2.6.2)

- Reduce executable size with Thin LTO and symbol stripping.
- Parse CLI numbers without allocating intermediate strings and release oversized input buffers.
- Rasterize fonts on demand and avoid cloning all Scientific history and memory entries when drawing panels.

## [2.6.1](https://github.com/wBaob/RustCalc/releases/tag/v2.6.1)

- Open in Standard mode on every launch.

## [2.6.0](https://github.com/wBaob/RustCalc/releases/tag/v2.6.0)

- Preserve decimal values in memory, history, graphs and conversions.
- Extend scientific calculations to 32 significant digits and add reproducible benchmarks.

## [2.5.0](https://github.com/wBaob/RustCalc/commit/fe286c7fc34ad44da00ce2c9f918a370ad6ede91)

- Aligned converter data, date arithmetic and calculator keypads with Windows Calculator.
- Added local Windows currency table support with a fallback provider.
- Improved scientific calculations and added keypad regression tests.

## [2.4.0](https://github.com/wBaob/RustCalc/commit/d0457ac8e7bd436cbd50648bd8e7833af9921482)

- Matched the 320 × 500 window, Settings and persistent navigation scrollbar.

## [2.3.0](https://github.com/wBaob/RustCalc/commit/4ddabf96fe981325ef4db6a23c11000324ff4825)

- Refined the compact layout across calculator modes and converters.

## [2.2.0](https://github.com/wBaob/RustCalc/commit/0c0fd9bff0552ab9881a2269560090da67c582a7)

- Updated the Windows-style title bar, Standard keypad layout and icons.

## [2.1.0](https://github.com/wBaob/RustCalc/commit/0527eb530e4862188f1222cef63d54b0f21c3eed)

- Added Russian controls and automatic Windows display language detection.

## [2.0.0](https://github.com/wBaob/RustCalc/commit/861818a4d446d2676ca1dc0a4c3551dd87d206a6)

- Rebuilt the desktop calculator around the Windows 11 reference.

## [1.1.0](https://github.com/wBaob/RustCalc/commit/21fa5603f645028efb041de1ced85a6a9e8d7276)

- Added a desktop calculator with history and memory.

## [1.0.0](https://github.com/wBaob/RustCalc/commit/7c594303fc3f6108d171897c291982faec9bca83)

- Initial command-line calculator in Rust.
