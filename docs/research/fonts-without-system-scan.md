# Fonts without a system scan

The verdict of Phase 0's font experiment (issue #9), measured on 19 November 2026 on the Linux machine. The
experiment's code was thrown away. This report records what it found, and the commands and versions needed to repeat
it.

## Verdict

**Yes.** parley lays out Latin text using only the bundled Inter files, with the system font backend compiled out.
On launch the program opens no font file except the bundled ones (checked with `strace`). It links nothing beyond
`libc`, `libm` and `libgcc_s` (checked with `ldd`).

- **Launch cost:** registering the two Latin Inter files from memory takes a median of **0.13 ms**, and the first
  layout ends at **0.32 ms** after the font context is created. A system scan through fontconfig takes **27 ms**
  warm on the same machine, about 80 times as long.
- **Layout is the same on every run.** Five runs of the layout program gave byte-identical output (the values are
  below).
- **Fallback plugs into the font collection,** keyed by script, before layout. A character that no registered font
  covers is drawn as Inter's glyph 0, a tall black bar with "NO GLYPH" written sideways in it.
- **The app needs all four Inter files.** The two Latin files are the minimum. The two LatinExt files add letters
  such as Ł, ő, ș and č. They cost 0.2 ms more at launch and 549 KB more on disk.

## Versions

| What | Version |
|---|---|
| Rust | rustc 1.99.0 (b940084d7 2026-09-28), cargo 1.99.0 |
| parley | 0.13.0, `default-features = false, features = ["std"]` |
| fontique | 0.13.0 (through parley, `system` feature off) |
| parley_engine | 0.13.0 |
| harfrust | 0.15.0 |
| skrifa | 0.49.0 (read-fonts 0.46.0), used only to read the files' character maps |
| parlance | 0.1.1 |
| icu_segmenter | 2.3.0 |

The four font files, by SHA-256:

| File | Bytes | SHA-256 |
|---|---|---|
| `Inter-Latin.ttf` | 127,304 | `9b8c3d4e052fd42a41593b2609557f916ae0b75a01a1e61ccee4107cb7de0107` |
| `Inter-Latin-Italic.ttf` | 132,056 | `cdf75b9113ba557208c4468f485b9066cfa45fee843f3fac5670db479c443d62` |
| `Inter-LatinExt.ttf` | 268,772 | `85ea22e8eaa3b5b67795286510f222f5b08ad15aed2ecc12a5324e82534aba0a` |
| `Inter-LatinExt-Italic.ttf` | 280,340 | `62605c7f8acc6b55e92297aa282ac0f559ad032eee7b17b4ed08c56fcdb53c61` |

## How the fonts load with no scan

Turning off parley's default `system` feature removes fontique's platform backends (fontconfig, Core Text,
DirectWrite) at compile time. In fontique 0.13.0 the `system` feature is what pulls in `yeslogic-fontconfig-sys`,
`objc2-core-text` and `windows` (`fontique-0.13.0/Cargo.toml`, `[features]`). The collection is created empty and
the bundled files are registered by hand:

```rust
let mut font_context = FontContext {
    collection: Collection::new(CollectionOptions { shared: false, system_fonts: false }),
    source_cache: SourceCache::default(),
};
font_context.collection.register_fonts(Blob::from(bytes.to_vec()), None);
```

`bytes` came either from `include_bytes!` or from `std::fs::read`, and both work. Every one of the four files names
its own family `Inter`, so the text style asks for `FontFamily::named("Inter")` and renaming is unnecessary.

Each file is a variable font with the axes `opsz` 14 to 32 and `wght` 100 to 900. A weight of 700 comes from the
`wght` axis (the run's normalized coordinates were `[0, 8848]`), and italic text comes from the italic files, not
from a synthesized slant. parley does not set `opsz` from the font size: at 17 px it stayed at its default of 14.

### Four files, one family

The files are disjoint subsets of Inter. `Inter-LatinExt.ttf` holds no space and no A to Z. Its upright and italic
files cover the same 722 code points, and the Latin files cover the same 225, sharing only U+0304 and U+0308.

| File | Covers |
|---|---|
| Latin | U+0020-007E, U+00A0-00FF (except U+00AD), ı, Œ œ, ʻ ʼ, ˆ ˚ ˜, en and em dashes, curly quotes, •, …, ′ ″, ‹ ›, €, ™, ↑ ↓, − and a few spaces |
| LatinExt | almost all of U+0100-024F (Latin Extended-A and B; ı, Œ and œ are in the Latin file), most of IPA, U+1E00-1E9F and U+1EF2-1EFF, most currency signs from U+20A0 (₹, ₺, ₿ and others, not €), †, ℓ |

When all four files are registered, fontique keeps them as four fonts of one family. parley chooses a file for each
character, so `Łódź Straße ő ₹` came out as runs alternating between `Inter-LatinExt.ttf` and `Inter-Latin.ttf` with
no missing glyphs, in upright, bold and italic. The same text gave the same runs when the LatinExt files were
registered under a second family name and listed second in the font stack. That approach works too, but it is
unnecessary.

A run ends wherever the file changes, so no kerning applies between, say, `Ł` and `ó`.

### Which files the app needs

All four. Upright and italic Latin are the minimum, because italic is a format. Without LatinExt, ordinary words in
Polish, Czech, Hungarian, Romanian, Turkish, Latvian and Lithuanian, and names like Dvořák or Łódź, need a fallback
font. ā in `Straße ā` drew from the Latin file alone with no missing glyph, although that file has no ā. The likely reason
is that parley falls back to a and a combining macron (U+0304), which the Latin file has. That only helps letters
whose marks happen to be in the Latin file.

Vietnamese is not covered by any of the four. Most of its letters (U+1EA0-1EF1) are missing, as are the combining
marks they decompose into. `docs/not-yet.md` has a row for it.

## Launch cost

The program creates the font context, registers fonts, and lays out one 134-byte sample text at a width of 360 px.
Each mode ran 30 times, one process per run, under a quiet lease from `livetree`. Times are measured from the start
of `main`, so they exclude process start.

| Mode | Fonts registered | Median | Min | Max |
|---|---|---|---|---|
| Embedded in the binary | 2 (Latin, Latin italic) | registered 0.134 ms, first layout done 0.318 ms | 0.125 / 0.290 | 0.200 / 0.388 |
| Read from disk | 2 | 0.183 ms / 0.386 ms | 0.137 / 0.307 | 0.657 / 0.929 |
| Read from disk | 4 | 0.360 ms / 0.534 ms | 0.345 / 0.518 | 1.640 / 1.842 |
| fontique system scan, then the 2 embedded files | 250 system families | context 26.6 ms / 28.1 ms | 23.8 / 25.1 | 32.9 / 34.2 |

A second layout of the same text took 0.046 ms, so most of the first layout's time is spent warming up caches. The
process's peak memory was 5.3 MB. The system scan was measured warm, after fontconfig's caches were already built. A
cold scan is slower; the iOS prototype measured 905 ms (`docs/research/prototype.md`).

## Layout values

Inter at 17 px, `LineHeight::FontSizeRelative(1.5)`, a maximum width of 360, start alignment, `quantize = true`, scale
1. Ranges are UTF-8 byte offsets. "Top" is the sum of the heights of the lines above. These are the values that
ticket #16 can pin as literals.

Regular (weight 400):

| Sample | Line | Range | Height | Baseline | Advance | Text |
|---|---|---|---|---|---|---|
| A | 1 | 0..40 | 25.5 | 18 | 330.03076 | `The quick brown fox jumps over the lazy ` |
| A | 2 | 40..44 | 25.5 | 44 | 35.92578 | `dog.` |
| B | 1 | 0..33 | 25.5 | 18 | 280.06006 | `Notebook keeps every note in one ` |
| B | 2 | 33..75 | 25.5 | 44 | 335.12744 | `continuous scroll, so a person can read a ` |
| B | 3 | 75..117 | 25.5 | 69 | 352.50098 | `whole notebook from top to bottom without ` |
| B | 4 | 117..134 | 25.5 | 95 | 144.16797 | `opening anything.` |
| C | 1 | 0..52 | 25.5 | 18 | 348.5581 | `Café, naïve, façade, coöperate — “quoted” ` |
| C | 2 | 52..110 | 25.5 | 44 | 327.98877 | `and ‘single’… 1,234.56 € £ ¥ © ® ™ ½ fi fl ` |
| C | 3 | 110..117 | 25.5 | 69 | 50.750977 | `office.` |
| D | 1 | 0..73 | 25.5 | 18 | 583.3789 | `Supercalifragilisticexpialidociousandthensomemorelettersuntilitcannotfit ` |
| D | 2 | 73..85 | 25.5 | 44 | 93.03516 | `on one line.` |

Sample heights: A 51, B 102, C 76.5, D 51.

Bold (weight 700) breaks at the same places. The advances of A's first line, B's third line and C's first line are
338.25684, 362.2295 and 358.47754. Italic also breaks at the same places, with advances of 330.73633, 352.56738 and
353.14014.

What these show:

- The advance includes trailing spaces, which hang. B's third line in bold measures 362.2 against a width of 360.
- Line heights and line tops can be fractional (25.5), while baselines are rounded because `quantize` is on. The
  architecture wants whole-pixel heights. `LineHeight::Absolute(26.0)` gives lines of 26 with baselines at 19 and
  45.
- With the default `OverflowWrap`, a word longer than the width overflows it (sample D: 583 px). With
  `OverflowWrap::Anywhere`, D breaks into `Supercalifragilisticexpialidociousandthenso` (0..43, 348.18457) and
  `memorelettersuntilitcannotfit on one line.` (43..85, 328.2295).
- With `FontSizeRelative` or `Absolute`, glyphs from a fallback font do not change the line height: a line holding
  DejaVu, Noto CJK and Noto Color Emoji runs stayed 25.5 tall. parley's own test
  `fallback_font_glyphs_only_size_the_line_for_normal_line_height` (`parley-0.13.0/src/tests/test_style_metrics.rs`)
  shows that with `LineHeight::NORMAL` they do, which would make note heights depend on which fallback font a
  platform supplies.

## Where a fallback font plugs in

parley shapes text in segments of one script. At the start of each segment it calls
`query.set_fallbacks(FallbackKey::new(segment.script, language))` (`parley-0.13.0/src/shape/mod.rs`,
`FontSelector::begin_segment`). For each cluster it tries the style's font stack first and then the fallback families
for that key. An emoji cluster also gets `GenericFamily::Emoji` appended to the query. With the system backend
compiled out, `Collection::fallback_families` returns only what was registered
(`fontique-0.13.0/src/collection/mod.rs`, the `#[cfg(not(feature = "system"))]` branch). There is no callback that
asks for a font during layout.

So a fallback font plugs in **before layout**, through two calls on the collection:

```rust
let families = font_context.collection.register_fonts(Blob::from(bytes), None);
font_context.collection.append_fallbacks(
    FallbackKey::new(Script::from_bytes(*b"Grek"), None),
    [families[0].0].into_iter(),
);
font_context.collection.append_generic_families(GenericFamily::Emoji, [emoji_family].into_iter());
```

The experiment laid out `Aé Ωψ Жд 漢字 😀 U+E000 U+0378.` three times:

| Fonts registered | Result |
|---|---|
| Inter only | `Aé` and the spaces from Inter. Every other character was glyph 0 of `Inter-Latin.ttf`, 11.15625 px wide (1344 of 2048 units). |
| Inter, with DejaVu Sans as the fallback for `Grek` and `Cyrl` | `Ωψ` and `Жд` came from DejaVu Sans. The rest were unchanged. |
| Also Noto Sans CJK as the fallback for `Hani`, and Noto Color Emoji as the emoji family | `漢字` came from Noto Sans CJK (17 px each) and `😀` from Noto Color Emoji (21.17 px). U+E000 and U+0378 were still glyph 0. |

Registering DejaVu Sans (one file read from disk) took 1.3 ms. Registering Noto Sans CJK (a 19 MB collection of 10
families) and Noto Color Emoji took 35 ms. That is a reason to register a fallback only when text needs it, never at
launch.

Adding fallbacks under `Zyyy` and `Zzzz` did not help with U+E000 (private use) or U+0378 (unassigned). With these fonts
they show the missing-glyph mark.

### What a character with no font looks like

parley gives it glyph 0 from the first font in the stack, at that glyph's advance. Inter's glyph 0 is 10 contours
inside the bounds (328, -416) to (1016, 1856) in font units: a tall black bar, from below the baseline to above the
capitals, with "NO GLYPH" written sideways in it in white. The bar is 0.66 em wide, so one missing character takes
about as much room as a capital letter.

### What this means for `text-layout`

The seam is a function in `text-layout` that adds a font's bytes as the fallback for a script, or as the emoji
family, and then lays out again. Something must decide when to call it. The layout itself shows when a fallback is
needed: a cluster whose glyph id is 0. Finding the right font is platform work (fontconfig `FcFontSort` on Linux,
Core Text on Apple; `docs/research/rust-stack.md`), so it goes through the host, either as a host service that
answers by message or as a font the host provides on request. If the answer comes by message, the block shows
glyph-0 bars until it arrives and is then laid out again, which the viewport anchor absorbs. Choosing between these
is design work for the host contract. `docs/not-yet.md` already limits Phase 0 and 1 to one fallback font per
platform.

## How to repeat it

The code lived in `/var/tmp/notebook-rust/ticket-9/fonts-experiment`: a binary crate with these dependencies:

```toml
parley = { version = "=0.13.0", default-features = false, features = ["std"] }
fontique = { version = "=0.13.0", default-features = false, features = ["std"] }
skrifa = "=0.49.0"

[features]
scan = ["parley/system", "fontique/fontconfig-dlopen"]
```

Its `main` had one mode per question, and each mode printed its results:

```sh
livetree task --heavy -- cargo build --release --manifest-path <dir>/Cargo.toml
livetree task --heavy -- cargo build --release --features scan --target-dir <scan-target> --manifest-path <dir>/Cargo.toml
fonts-experiment fonts      # family, style, weight and axes of each file
fonts-experiment coverage   # code points of each file, and which file covers sample letters
fonts-experiment layout     # the layout values above; run 5 times and compared with md5sum
fonts-experiment ext        # four files as one family, and as two families
fonts-experiment fallback   # the fallback table above
fonts-experiment notdef     # outline bounds of Inter's glyph 0
fonts-experiment wrap       # OverflowWrap::Anywhere and LineHeight::Absolute(26.0)
fonts-experiment launch | launch-disk-2 | launch-disk-4   # 30 runs each, under livetree quiet acquire
fonts-experiment scan       # the scan build only; 30 runs under a quiet lease
strace -f -e trace=openat,statx fonts-experiment launch-disk-4
```

The picture of glyph 0 came from rendering U+E000 with Pillow 12.1.1 and `Inter-Latin.ttf`. The fallback fonts were
the system's own files at `/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf`,
`/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc` and
`/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf`, each opened by its path.
