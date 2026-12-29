# RustCalc measurements

[Русский](benchmarks.ru.md) · [README](../README.md)

These measurements of 2.7.1 were taken automatically on a GitHub Actions Windows runner. To time the calculation engines on your own PC, run `cargo bench`.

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
