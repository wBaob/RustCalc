# RustCalc measurements

[Русский](benchmarks.ru.md) · [README](../README.md)

The 2.7.1 measurements were taken automatically on a GitHub Actions Windows runner. Earlier measurements were taken by hand on Windows for the releases named in each section. To time the calculation engines on your own PC, run `cargo bench`.

## Version 2.7.1 memory results

A GitHub Actions Windows runner (Windows Server 2025, image windows-2025-vs2026) compared the published 2.7.0 executable with a release build of 2.7.1. The runner has no graphics card, so both used Mesa's llvmpipe software OpenGL driver from mesa-dist-win, placed next to the executables. All 71 tests passed on Windows and on Linux (38 library, 13 CLI and 20 desktop), as did the live currency test on Windows. The test that reads the installed Windows Calculator currency tables was skipped because the runner doesn't have them.

| Metric | 2.7.0 | 2.7.1 | Change |
| --- | ---: | ---: | ---: |
| Idle working set, MiB | 77.92 | 66.84 | −14.2% |
| Idle private committed memory, MiB | 62.22 | 51.34 | −17.5% |
| Working set after use, MiB | 79.38 | 68.15 | −14.1% |
| Private committed memory after use, MiB | 62.60 | 51.43 | −17.8% |
| Peak working set, MiB | 80.43 | 68.15 | −15.3% |
| Peak private committed memory, MiB | 65.55 | 62.48 | −4.7% |
| Launch until visible window, ms | 46.6 | 44.0 | −5.6% |
| CPU time of the scripted use, ms | 797 | 719 | −9.8% |
| CLI 200,000 expressions, ms | 1,100 | 1,116 | +1.5% |

All values are medians of 15 launches per version in three alternating rounds. Each launch started without saved state, waited 3 seconds and took seven readings 0.5 seconds apart for the idle values. The scripted use then typed `12345 + 6789` and `123456789 ÷ 9` in Standard, `2^100` and `99999 + 88888 × 7` in Scientific, opened Graphing, typed `FF + 1` in Programmer, opened Date calculation and returned to Standard. The saved history confirmed in every launch that the keystrokes reached the app. The CPU time covers that scripted use and is mostly software drawing, so it varies by about ±40% between launches.

The command-line calculator did not change. Its 200,000 random expressions gave byte-identical output in both versions, and the timing difference is within the spread between rounds (1,083–1,214 ms).

With a hardware OpenGL driver the totals differ, because the driver's own memory replaces llvmpipe's. This comparison could not be repeated on a graphics card. The font saving does not depend on the driver.

### Where the memory went

- **Fonts:** 2.7.0 read `segoeui.ttf`, `seguisb.ttf` and `SegoeIcons.ttf` into memory, and egui copied each one again when it parsed it, about 4.6 MiB on the runner, plus 1.7 MiB more after a converter page loaded `segoeuil.ttf`. 2.7.1 maps the files read-only, so Windows shares their pages with other programs and only the pages that are read count toward the working set.
- **Glyph atlas:** egui made the atlas as wide as the driver's largest texture, 16384 pixels with llvmpipe and most graphics cards, and doubled its height as it filled. In a headless test of every page at 100% scale that was 16384 × 64 pixels, 4 MiB in the app and as much in llvmpipe. A 2048-pixel atlas holds the same glyphs in 1 MiB at 100% scale and 4 MiB at 300%, where it is still less than a quarter full.

### Drawing without GPU rendering

| Measurement | 2.7.0, ms | 2.7.1, ms |
| --- | ---: | ---: |
| First display of all 19 pages | 13.7 | 6.1 |
| Repeated frame, average over the pages | 0.099 | 0.084 |

Medians of three series of 15 headless egui runs on Linux with the same substitute font files for both versions, including text layout and glyph rasterization and excluding GPU rendering.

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
