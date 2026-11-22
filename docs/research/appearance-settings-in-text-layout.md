# The Swift app's appearance settings in our text layout

Research for ticket #180 of the map in issue #169, read on 22 November 2026 on the Linux machine at commit
`c3b69a38`. It asks which of the Swift app's appearance settings this app's text layout and drawing can honour, and
at what cost. Nothing was built and nothing was run on the Mac, so every statement about what a Mac or an iPhone
does is read from a header, a licence or a library's source, and what still has to be measured there is listed at
the end. A statement marked **inferred** is a conclusion of this report, not something a source says.

The settings themselves are in the reading report on the Swift settings sheet, the first comment of issue #169.

## Verdict

**Every setting can be honoured. Only the fonts cost more than a little, and only two of them need a decision.**

- **Theme, colours, text size, line spacing and paragraph spacing** are ours alone: the colours are given at
  drawing and invalidate no layout, and the other three change the typography, which is laid out anew exactly as a
  change of text size is today. Each of the three has to enter what a saved note height is keyed by.
- **Weight** already exists: `ParagraphStyle::weight` drives a font's `wght` axis, and the bundled Inter covers 100
  to 900, so 300, 350 and 400 work on every platform now.
- **EB Garamond** can be bundled. It is under the SIL Open Font License 1.1, and its two files are 1.6 MB whole,
  twice the four bundled Inter files; a subset to Inter's coverage would be smaller and is not measured.
- **San Francisco, New York, SF Rounded, SF Mono, Times New Roman and Baskerville** cannot be bundled and cannot
  reach Linux: Apple's licence allows them only on Apple's systems. On macOS and iOS they can be reached without
  the scan that was ruled out, the way the emoji font is: the host asks for one font, takes its file, and
  `text-layout` maps it. Core Text refuses the system fonts by name, so the host asks AppKit or UIKit for them by
  design. **This is not yet proven**: whether the file of a system font is given, and readable on an iPhone, has to
  be measured on the Mac.
- **Linux needs a stand-in for each Apple font.** Inter stands in for the system font with nothing added. The
  other four need either a bundled open font each (0.25 to 0.95 MB a family) or Inter again.
- A chosen font is part of the text layout environment, so the same notebook has different note heights on a Mac
  with New York and on Linux with its stand-in. ADR 0005's "same content in the same text layout environment" still
  holds, since the fonts are part of the environment, but a setting that syncs no longer means the same layout on
  every device.

## The settings, one by one

"Layout" is what the change invalidates: **none** means only a frame is drawn, **all** means every laid out
paragraph is dropped and the saved note heights of the old text layout environment no longer hold, which is what a
change of text size does today.

| Setting | macOS | iOS | Linux | Layout | What it costs |
|---|---|---|---|---|---|
| Theme: System, Light, Dark | Yes | Yes | Yes | None | A setting that overrides `Preferences::appearance` where `notebook-app` picks `Theme::LIGHT` or `Theme::DARK` and where the interface kit picks its colours. What the platform draws itself (the keyboard, the edit menu, the window's title bar, the scroller) follows the system unless the host is told, so a host ability for the appearance (ADR 0006). Inferred. |
| Colours: text and background, for light and for dark | Yes | Yes | Yes | None | `Theme` in `notebook-drawing` becomes data in place of two constants. Its other four colours (`checked_ink`, `highlight`, `separator`, `selection`) and the interface kit's own colours need a rule that derives them from the two a person picks. The colour picker itself is interface kit work outside this question. |
| Text size | Yes | Yes | Yes | All, as today | Exists. The Swift range is a scale of 0.75 to 1.75 of 13 pt on the Mac and 17 pt on iOS, so 9.75 to 22.75 and 12.75 to 29.75; `TEXT_SIZES` holds whole pixels from 11 to 24, so the iPhone's top sizes need more steps. The Swift app kept the size for each platform; here it is saved in the library. |
| Weight: 300, 350, 400 | Yes | Yes | Yes | All | `ParagraphStyle::weight` exists and is fixed at 400 by the typography. Bold and the headings (700, 650, 600 today) need a rule from the chosen weight. Applies to fonts with a `wght` axis; EB Garamond's starts at 400. |
| Font: System | Likely, to be measured | Likely, to be measured | Yes: Inter | All | Apple: the host asks for the system font and names its file. Linux: nothing, Inter is the stand-in. |
| Font: New York | Likely, to be measured | Likely, to be measured | Stand-in only | All | Apple: as System, with the serif design. Linux: a bundled open serif (for example Newsreader, 0.95 MB) or Inter. |
| Font: System Rounded | Likely, to be measured | Likely, to be measured | Stand-in only | All | Apple: the rounded design. Linux: a bundled open rounded font (for example Nunito, 0.56 MB) or Inter. |
| Font: System Monospaced | Likely, to be measured | Likely, to be measured | Stand-in only | All | Apple: the monospaced design. Linux: a bundled open monospaced font (for example JetBrains Mono, 0.38 MB), or Liberation Mono or DejaVu Sans Mono by path where installed. |
| Font: Times New Roman (Mac), Baskerville (iOS) | Likely, to be measured | Likely, to be measured | Stand-in only | All | Apple: one font asked for by name, which Core Text allows for these. Linux: Liberation Serif by path where installed, or a bundled Libre Baskerville (0.34 MB) or Baskervville (0.25 MB). |
| Font: EB Garamond | Yes | Yes | Yes | All | Bundled: 1.6 MB whole in the program on every platform, less as a subset, with its licence file beside it. |
| Line spacing: 0.8 to 1.3 | Yes | Yes | Yes | All | A factor on each `line_height` of the typography, rounded to a whole pixel. Line breaks stay; heights, baselines, the caret and the selection change. |
| Paragraph spacing: 0.5 to 3 | Yes | Yes | Yes | All heights, no line breaks | A factor on `space_below`, and on a heading's `space_above` if it should follow. |
| Reset Appearance | Yes | Yes | Yes | All | One action that sets each of the above to its default. |

## Fonts on macOS and iOS

### What was ruled out, and what was not

`docs/research/fonts-without-system-scan.md` ruled out fontique's `system` feature. On Apple that feature's backend
enumerates every font with `CTFontCollection::from_available_fonts`, reads each descriptor's
`kCTFontURLAttribute`, walks every `Library/Fonts` folder eight levels deep, and parses every file it found
(`fontique-0.13.0/src/backend/coretext.rs`, `scan_system_fonts` and `library_font_files`). The prototype measured a
cold scan at 905 ms on iOS (`docs/research/prototype.md`).

Asking Core Text for one font is another thing: one lookup, no enumeration and no file parsed by us. The app
already does the like for the emoji font, which the host names by path and `text-layout` maps into memory
(`Fonts::add_emoji_font`, `docs/research/emoji.md`). What one such lookup costs is **not measured**.

### How a font gets into `text-layout` with the scan compiled out

Read from `fontique-0.13.0/src/collection/mod.rs`, `source.rs` and `font.rs`:

- `Collection::register_fonts(blob, info_override)` registers every font in one file's bytes and returns each
  family with its fonts. The bytes may be a mapped file: `SourceCache::get` on a `SourceKind::Path` maps it, which
  is how the 192 MB Apple Color Emoji costs nothing until a glyph is drawn.
- `FontInfoOverride { family_name, width, style, weight, axes }` replaces what the file says of itself. So a file
  whose own family name is private or differs between systems can be registered under a name of ours, and `axes`
  can set the default of a variation axis, such as the optical size.
- With the `system` feature off there is no lookup by name beyond what was registered, and no call that asks for a
  font during layout. Whatever finds the file is the host's work.
- `FontInfo::synthesis` sets a font's `wght` axis to the weight asked for when the font has that axis, and
  otherwise suggests emboldening. `StyleProperty::FontWeight(FontWeight::new(350.0))` therefore gives a true
  semilight from a variable font.
- parley 0.13.0 has `StyleProperty::FontVariations`, and does not set `opsz` from the font size
  (`docs/not-yet.md`, the row on Inter's optical size).
- harfrust 0.15.0 applies a font's `trak` table (`src/aat/trak.rs`), at the point size parley passes it
  (`parley-0.13.0/src/shape/mod.rs:173`, `font_size / scale`).

`text-layout` today has one family for all text: `FONT_STACK` is a constant naming Inter, then the emoji font.
The interface kit's labels are laid out with the same `Fonts` (`crates/interface-kit/src/button.rs`), so a chosen
font has to be a property of the paragraph's style, beside `weight`, and not of `Fonts` as a whole, or the toolbar's
words would change with it. Inferred.

### The system fonts cannot be asked for by name

From `CTFont.h` in the macOS 26.5 SDK, copied to this machine by `tools/setup-apple-linux.sh`
(`CoreText.framework/Headers/CTFont.h`, the comment on `CTFontCreateWithName`):

> This function uses font descriptor matching so only registered fonts can be returned; see CTFontManager.h for
> more information. If you are trying to create a system UI font (with name beginning with a "."), you should use
> CTFontCreateUIFontForLanguage() or appropriate AppKit/UIKit APIs instead.

> Any font name beginning with a "." is reserved for the system and should not be used here.

Apple's session "Font Management and Text Scaling" (WWDC 2019, session 227,
<https://developer.apple.com/videos/play/wwdc2019/227/>, transcript read 22 November 2026) says the same of the
releases of that year: "any such font instantiation will fail. You need to use one of the high-level system calls
to instantiate such fonts."

The calls that do give them, from the same SDKs:

| Font | Call | Declared in |
|---|---|---|
| San Francisco at a weight | `+[NSFont systemFontOfSize:weight:]`, `+[UIFont systemFontOfSize:weight:]`, or `CTFontCreateUIFontForLanguage(kCTFontUIFontSystem, size, language)` for the regular weight | `NSFont.h` (macOS 10.11), `UIFont.h` (iOS 8.2), `CTFont.h` |
| New York | `-fontDescriptorWithDesign:` with `NSFontDescriptorSystemDesignSerif` or `UIFontDescriptorSystemDesignSerif` | `NSFontDescriptor.h` (macOS 10.15), `UIFontDescriptor.h` (iOS 13.0) |
| SF Rounded | the same with `…SystemDesignRounded` | the same |
| SF Mono | the same with `…SystemDesignMonospaced`, or `+monospacedSystemFontOfSize:weight:` | the same; `NSFont.h` (macOS 10.15), `UIFont.h` (iOS 13.0) |
| Times New Roman, Baskerville | `CTFontCreateWithName` with the PostScript name, since neither name starts with a "." | `CTFont.h` |

`UIFont.h` warns of `monospacedSystemFontOfSize:weight:` that the monospaced system font covers "Latin and common
symbols", and that other characters come from fonts of other widths.

The session says the serif design is "a serif system font"; that it is New York is from Apple's fonts page
(<https://developer.apple.com/fonts/>, read 22 November 2026), which calls New York the serif "companion to San
Francisco".

Baskerville is listed as preinstalled on iOS and macOS on Apple's list of system fonts
(<https://developer.apple.com/fonts/system-fonts/>, read 22 November 2026). The page was too long to read as far as
Times New Roman, so its row was **not seen**; the Swift app used it on the Mac only.

### From a font to its bytes

Two documented ways, both in the SDK's headers:

- **The file.** `kCTFontURLAttribute` (`CTFontDescriptor.h`, macOS 10.6, iOS 3.2): "This is the key for accessing
  the font URL from the font descriptor. The value associated with this key is a CFURLRef." The host turns the URL
  into a path and `text-layout` maps the file, as it maps the emoji font. `docs/not-yet.md` already names this
  attribute as the way to find Apple Color Emoji wherever Apple moves it.
- **The tables.** `CTFontCopyTable(font, tag, options)` (`CTFont.h`, macOS 10.5, iOS 3.2): "returns a retained
  reference to the font table data as CFDataRef or NULL if the table is not present." A font file can be put
  together again in memory from its tables, with a table directory written by us. This needs no file to be
  readable, and it copies the whole font into memory, which mapping does not.

Inferred, and the heart of what is unproven:

- An `NSFont` or `UIFont` is a `CTFont` by toll-free bridging, so the descriptor of a font that AppKit or UIKit
  gave can be asked for `kCTFontURLAttribute`. Whether a system font answers with a URL is **not known**.
  fontique's own comment says "Apple hides certain fonts from CTFontCollection (notably SFNS.ttf, the San Francisco
  system UI font)", which is about enumeration and not about this attribute, but shows that Apple treats these
  fonts apart.
- One file holds many fonts: a variable font holds every weight, and a collection such as Baskerville's holds
  every style. Registering the file registers all of them under one family, so one lookup of the regular font is
  enough for bold and the headings. Italic is a second file for the fonts that keep it apart, so a second lookup.
- The file's own family name of a system font is private and starts with a "." (fontique's backend looks for
  `System Font` and `.SF NS`), so it is registered under a name of ours with `FontInfoOverride`.
- An app on an iPhone may read the files under `/System/Library/Fonts`: the iOS host already opens the emoji font
  there, but `docs/research/emoji.md` verified that in the simulator only.
- The system fonts' outlines are ones vello draws. `docs/research/rust-stack.md` records that PingFang's `hvgl`
  outlines are not; none of the six fonts here is known to use them, and none was opened.

### What will differ from the Swift app even when the font loads

Inferred from the above, each to be measured beside `NSTextView` and `UITextView` as `docs/research/emoji.md` did
for emoji:

- **Optical size.** Core Text sets a font's `opsz` axis from the point size, and parley does not, so San Francisco
  and New York would be drawn at one optical size at every text size unless `text-layout` sets the axis itself,
  which the `docs/not-yet.md` row for Inter already asks for.
- **Tracking.** Core Text spaces the system font by its size. If that comes from the font's `trak` table, harfrust
  applies it; if Core Text does it apart from the font, the app's lines come out wider or narrower than the Swift
  app's.
- **Weights the font lacks.** Times New Roman and Baskerville have fixed weights, so the headings' 650 and 600
  match the nearest font or are emboldened.
- **Fallback.** A character the chosen font lacks falls to the emoji font and then to glyph 0 of the first font of
  the stack. The chosen font should be followed by Inter in the stack, which changes nothing of what
  `docs/not-yet.md` already lists.

### The layout fingerprint

`Fonts::layout_fingerprint` takes in the bundled files and the emoji font's identity: its length, its first 4,096
bytes and its sizing (`crates/text-layout/src/fingerprint.rs`). A system font differs between versions of macOS and
iOS just as the emoji font does, so its identity enters the fingerprint the same way, and an update of the system
then makes saved note heights unused instead of wrong. `NotebookApp::with_emoji_font` says "the font is part of the
layout fingerprint, so the app takes it before the host starts it"; a font chosen while the app runs means the
fingerprint changes while it runs, which nothing does today.

## The licences

Not legal advice: the clauses are quoted, and the reading of each is inferred.

**Fonts that come with macOS.** Software License Agreement for macOS Tahoe 26 (EA1955,
<https://www.apple.com/legal/sla/docs/macOSTahoe.pdf>, read 22 November 2026), section 2E:

> Fonts. Subject to the terms and conditions of this License, you may use the fonts included with the Apple
> Software to display and print content while running the Apple Software; however, you may only embed fonts in
> content if that is permitted by the embedding restrictions accompanying the font in question. These embedding
> restrictions can be found in the Font Book/Preview/Show Font Info panel.

The macOS Sequoia agreement (EA1885) has the same paragraph. Inferred: an app on a Mac that reads a system font's
file and draws a person's notes with it is displaying content while running macOS, which is the use allowed.
Nothing leaves the machine and nothing is embedded in content.

**Fonts that come with iOS.** The iOS and iPadOS 26 agreement (EA1956,
<https://www.apple.com/legal/sla/docs/iOS26_iPadOS26.pdf>, read 22 November 2026) has no paragraph on fonts.
Section 1(a) counts "fonts" among the Apple Software, and section 2 forbids to "copy (except as expressly permitted
by this License), decompile, reverse engineer, disassemble, attempt to derive the source code of, decrypt, modify,
or create derivative works of the Apple Software". Inferred: reading a font on the device to draw text there copies
nothing off it and is what every app's text does through Core Text; the agreement says nothing either way about
drawing a system font with a rasteriser that is not Apple's.

**The same fonts as downloads.** Apple offers San Francisco and New York as downloads at
<https://developer.apple.com/fonts/> (read 22 November 2026) under the "License Agreement for the Apple San
Francisco Font" (EA1370):

> you may use the Apple Font solely for creating mock-ups of user interfaces to be used in software products
> running on Apple's iOS, OS X or tvOS operating systems, as applicable.

> You may not embed the Apple Font in any software programs or other products.

The page shows the licence text for SF Pro and SF Compact only; the licences inside the New York and SF Mono
downloads were not read. So **none of Apple's fonts can be bundled in the app**, and none can be shipped to or
fetched on Linux. Times New Roman and Baskerville come to a Mac and an iPhone under the same agreements as above
and their own licences were not read; inferred, they cannot be bundled either.

**EB Garamond.** `OFL.txt` beside the font in `google/fonts` (`ofl/ebgaramond/`, read 22 November 2026 through
GitHub's API): "Copyright 2017 The EB Garamond Project Authors (https://github.com/octaviopardo/EBGaramond12)",
"licensed under the SIL Open Font License, Version 1.1". The copyright line declares no Reserved Font Name.

From the licence's text (<https://openfontlicense.org/open-font-license-official-text/>, read 22 November 2026),
condition 2: "Original or Modified Versions of the Font Software may be bundled, redistributed and/or sold with any
software", provided each copy holds the copyright notice and the licence. Its FAQ
(<https://openfontlicense.org/ofl-faq/>, version 1.1-update8, read the same day) says of a program that bundles a
font that only "the portions based on the Font Software are required to be released under the OFL" (1.3), and of
apps: "At a minimum you must include the copyright statement, the license notice and the license text" (1.20). It
counts a subset as a modification (2.6), which matters only for a font with a Reserved Font Name. The bundled
Inter is already kept this way, as subsets with `assets/fonts/Inter-OFL.txt` beside them.

## Bundling EB Garamond

Sizes from `google/fonts` on 22 November 2026, beside what is bundled now:

| Files | Bytes | Axes |
|---|---|---|
| `EBGaramond[wght].ttf` | 851,176 | `wght` 400 to 800 |
| `EBGaramond-Italic[wght].ttf` | 754,468 | `wght` 400 to 800 |
| Both | 1,605,644 | |
| The four bundled Inter files | 808,472 | `wght` 100 to 900, `opsz` 14 to 32 |

- The whole files cover Latin, Latin Extended, Vietnamese, Greek and Cyrillic (`METADATA.pb`), more than the
  bundled Inter does. A subset to Inter's Latin and Latin Extended coverage would be smaller; how much is **not
  measured**, since nothing was built.
- Its weight axis starts at 400, so the weight setting's 300 and 350 do not apply to it, as in the Swift sheet,
  which shows the weight only for the system fonts.
- It has no optical size axis, so nothing differs from Core Text there.
- Registering two Inter files from memory took 0.13 ms, and four from disk 0.36 ms
  (`docs/research/fonts-without-system-scan.md`). Inferred: registering EB Garamond costs the like, and only when
  it is the chosen font, so launch pays for it only then.
- It is built into the program with `include_bytes!` as Inter is, so it adds its size to the program on every
  platform, and to the layout fingerprint if it is always counted among the bundled files.

## Linux

Linux has none of Apple's fonts and may not be given them. A stand-in is either bundled, and then the same on every
Linux machine and available on Apple too, or opened by a known path where a distribution installs it, as Noto Color
Emoji is (`crates/host-shared/src/emoji_font.rs`), and then missing on some machines. fontconfig's own answer is
not read, since reading it scans the system's fonts.

Candidates, all inferred as matches of look; the sizes are of the variable upright and italic files in
`google/fonts` on 22 November 2026, each under the SIL Open Font License 1.1:

| Swift font | Stand-in that costs nothing | Bundled candidates | By path where installed |
|---|---|---|---|
| System, weights 300 to 400 | Inter, bundled, with a `wght` axis from 100 to 900 | | |
| New York | Inter | Newsreader, 451,664 + 495,684; Source Serif 4, 1,209,508 + 855,432 | |
| System Rounded | Inter | Nunito, 276,932 + 281,832 | |
| System Monospaced | Inter | JetBrains Mono, 187,208 + 191,556 | Liberation Mono, DejaVu Sans Mono |
| Times New Roman | Inter | | Liberation Serif, in Debian's `fonts-liberation` at `/usr/share/fonts/truetype/liberation/`, installed on this machine; fontconfig here answers "Times New Roman" with it |
| Baskerville | Inter | Libre Baskerville, 171,900 + 167,456; Baskervville, 140,076 + 114,676 | |

The owner tests on the Mac and the iPhone only (`AGENTS.md`), so the least Linux needs is that every choice lays
out and draws: Inter for all of them does that with nothing added, and a stand-in that looks the part is polish
that only improves Linux.

## What each change invalidates

### The text size, today

1. An action changes the text size in the interface model (`notebook-editor/src/text_size.rs`, stepping through
   `TEXT_SIZES`).
2. `NotebookApp::follow_text_size` saves it in the library (`saved_text_size`), then calls `lay_out_anew`: the
   notebook view and every paragraph layout are dropped and built again, and the place kept is the caret's block
   when the caret is in the viewport, else the viewport anchor (`notebook-app/src/notebook_app/text_size.rs`).
3. `Typography::at_text_size` scales every size of the 17 px table to the new size and rounds each to a whole
   pixel: font sizes, line heights, the spaces above and below, the indent step, the list marker's gap, the
   checkbox and the caret (`notebook-drawing/src/theme.rs`).
4. The text layout environment is `{ text_width, text_size }` (`text_layout::TextLayoutEnvironment`). Saved note
   heights are used only while it equals the environment of the launch (`open_view`); otherwise each note not laid
   out takes `estimated_note_height`, which counts a character as half the text size wide.
5. Storage names the environment by `text_width`, `text_size` and the 8-byte layout fingerprint, a row of
   `layout_environments`, and keeps the note heights of at most four environments (`docs/design/storage.md`).

### The other settings beside it

| Change | Paragraph layouts | Line breaks | Block and note heights | Saved note heights | Besides |
|---|---|---|---|---|---|
| Text size (today) | All dropped | Change | Change | A new environment by `text_size` | |
| Font | All dropped | Change | Change | Must be a new environment | The font is found and registered first; the fingerprint changes while the app runs; the estimate's half a text size for each character is further off for a monospaced font |
| Weight | All dropped | Change, a little | Change where a line count changes | Must be a new environment | |
| Line spacing | All dropped, since a layout holds each line's top and baseline | Stay | Change | Must be a new environment | The caret's and the selection's height, and where a checkbox and a list marker sit, follow the line height already |
| Paragraph spacing | None need be: a block's height is `space_above`, its text's height and `space_below` (`block_layout.rs:322`) | Stay | Change | Must be a new environment | |
| Colours, theme | None | Stay | Stay | Stay | One frame: `ParagraphLayout::draw` takes its `TextColours` at drawing |

"Must be a new environment" is the one trap. Today the weight, the line heights and the spacing are constants of
the typography, covered by `LAYOUT_RULES_VERSION` in the fingerprint, so `{ text_width, text_size }` and the
fingerprint say everything. Once a person can change them, a saved note height from before the change would be
taken as true after it unless each setting enters the key. Two ways, inferred:

- **Into the fingerprint.** `text-layout` owns how the fingerprint is made and storage only compares it
  (`docs/design/storage.md`), so mixing the chosen font, the weight and the two spacings into it needs no change of
  the library file's tables. The fingerprint then stands for more than fonts and line breaking, and the glossary's
  text layout environment, "the width given to text, the text size and the fonts", grows by the weight and the two
  spacings.
- **Into `TextLayoutEnvironment` and `layout_environments`,** as columns beside `text_size`. This says what each
  environment is, and changes the tables.

Either way a setting changed often makes environments faster than a resize does, and only four are kept.

The line spacing and paragraph spacing factors are plain in our typography: 0.8 to 1.3 on a body line height of 26
at 17 px, and 0.5 to 3 on a space below of 8. What the Swift app's factors multiplied, the font's own line height
or a fixed one, was not read here; the Swift source holds it if the two are to look alike.

## What has to be measured on the Mac

None of this was run. Each is a small experiment in the manner of `docs/research/emoji.md`:

1. Whether the descriptor of the system font, and of its serif, rounded and monospaced designs, answers
   `kCTFontURLAttribute` with a file, on macOS and in the iOS simulator, and what the files are.
2. Whether an app on an iPhone, not the simulator, can map those files; if not, what putting a font together from
   `CTFontCopyTable` costs in time and memory.
3. What one such lookup costs at launch, against the cold open budget in `docs/architecture.md`.
4. Whether parley and vello lay out and draw each font as Core Text does: the family and the axes each file names,
   the optical size, the tracking, and the weight 350.
5. The same for Times New Roman and Baskerville asked for by name.

## Sources

Read on 22 November 2026.

| What | Where |
|---|---|
| Core Text, AppKit and UIKit declarations | The macOS 26.5 and iPhoneOS 26.5 SDKs under `~/.local/share/notebook-rust-apple/sdks/`: `CTFont.h`, `CTFontDescriptor.h`, `NSFont.h`, `NSFontDescriptor.h`, `UIFont.h`, `UIFontDescriptor.h` |
| System fonts by name | <https://developer.apple.com/videos/play/wwdc2019/227/>, the transcript's first part |
| Apple's fonts and their download licence | <https://developer.apple.com/fonts/>, <https://developer.apple.com/fonts/system-fonts/> as far as the letter L |
| The macOS and iOS licence agreements | <https://www.apple.com/legal/sla/docs/macOSTahoe.pdf> (EA1955), `macOSSequoia.pdf` (EA1885), `iOS26_iPadOS26.pdf` (EA1956), read as text with `pdftotext` |
| The SIL Open Font License and its FAQ | <https://openfontlicense.org/open-font-license-official-text/>, <https://openfontlicense.org/ofl-faq/>, the FAQ as far as question 3.1 |
| EB Garamond and the candidate fonts | `google/fonts` on GitHub, `ofl/ebgaramond/` and the other families' folders: `OFL.txt`, `METADATA.pb` and the file sizes from the contents API |
| The text libraries | The sources of fontique 0.13.0, parley 0.13.0, parley_engine 0.13.0 and harfrust 0.15.0 in the cargo registry on this machine |
| This app | `crates/text-layout`, `crates/notebook-drawing/src/theme.rs`, `block_layout.rs` and `estimate.rs`, `crates/notebook-app/src/environment.rs` and `notebook_app/text_size.rs`, `crates/notebook-store/src/environments.rs`, `crates/host-contract/src/emoji_font.rs`, `docs/design/storage.md`, `docs/not-yet.md`, ADR 0005 |
