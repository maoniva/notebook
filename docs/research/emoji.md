# Emoji

How emoji looked in the app before 22 November 2026, how `NSTextView`, `UITextView` and Core Text draw them, the
rule the app now takes from Core Text, and every difference that is left, measured. Asked for by the owner as a
follow-up to spec #87: "I want emojis to display properly, exactly like they do natively".

## What was wrong

The app loaded only the four bundled Inter files and scanned no system font, so on every platform each code point of
an emoji was drawn as Inter's glyph 0, a tall bar with "NO GLYPH" written in it:

- No colour and no emoji glyph at all, on Linux, the Mac and the iPhone, on the graphics card and on the processor.
- Each code point its own cluster: a family of four people joined by zero-width joiners was seven bars, a flag two,
  a keycap three. The caret stopped inside them, a selection could cover part of one, and Backspace deleted one code
  point of a family or a flag (issue #117).
- The bars are as wide as Inter's glyph 0, about 0.5 em, so lines broke and carets sat where nothing native would put
  them.

Pictures, each beside the platform's own text view, are in `/var/tmp/notebook-rust/implement-spec/emoji/`
(listed at the end).

## What the platforms do

Measured on 22 November 2026 on macOS 26.6.2 (M1), with Inter registered in the process and laid out by Core Text
and `NSTextView`, and on the iOS 26.5 simulator's `UITextView`.

### The font

- macOS draws emoji from Apple Color Emoji, `/System/Library/Fonts/Apple Color Emoji.ttc` (192 MB). Its first font,
  `AppleColorEmoji`, is the one Core Text falls back to beside Inter; the second, `.AppleColorEmojiUI`, beside the
  system font, with another tracking table.
- iOS draws from `/System/Library/Fonts/CoreAddition/AppleColorEmoji-160px.ttc`, under the runtime root in the
  simulator. Its `AppleColorEmoji` has the same units per em (800), advances and tracking table as the Mac's, and
  fewer bitmap sizes (40, 64, 96 and 160 pixels per em against nine on the Mac).
- Linux desktops draw from Noto Color Emoji (`CBDT` bitmaps of 136 pixels per em), at the size of the text, as wide
  as its advances say.
- Both Apple fonts lay out sequences with `morx`, which parley's shaper reads: a family, a flag and a keycap each come
  out as one glyph and one cluster.

### How Core Text sizes Apple Color Emoji

Core Text does not draw Apple Color Emoji at the size of the text around it. Measured from `CTLine` at every tenth of
a point from 6 to 40 (341 sizes) for the text size `s`:

- **The drawn size** `s′` is `1.25 s` up to 16, then `20 + (s − 16) / 2` up to 24, then `s`. At 13 points an emoji
  is drawn at 16.25, at 17 at 20.5, at 26 at 26. It is the same beside Inter, beside the system font and alone.
- **The tracking** comes from the font's `trak` table, which has one track (−1) with the values 0, 46, 46, 30 and 0
  font units at 0, 9, 16, 22 and 29 points. Core Text takes the value at the text size `s`, interpolated and rounded
  down to a whole unit `t`, and applies it at the drawn size: `t · s′ / 800` points.
- **The advance** is `round(s′ + t · s′ / 800)`: a whole number of points. At 13 it is 17, at 17 it is 22, at 26 it
  is 26. This matched all 341 sizes.
- **The picture** is drawn `t · s′ / 2000` points right of where the advance starts, and grown about the middle of
  the em box, 0.375 em above the baseline, so its bottom sits `0.375 (s′ − s)` below where it would sit at `s′`.
  Both matched every size to the thousandth of a point, but for four fractional sizes where the interpolated value
  falls on a whole unit and Core Text's arithmetic lands just below it.

### Characters that are emoji only sometimes

| Text | Core Text beside Inter |
|---|---|
| ❤ (U+2764) alone | Zapf Dingbats, in the ink colour |
| ☺ (U+263A) alone | Helvetica |
| ☀ (U+2600) alone | Hiragino Sans |
| ❤️ ☺️ ©️ ™️ ↔️, each with the emoji variation selector U+FE0F | Apple Color Emoji |
| ™ and © alone | Inter |
| ↑️ (U+2191 with U+FE0F, not an emoji sequence) | Lucida Grande |

### Lines

`NSTextView` with Inter and no fixed line height makes a line holding an emoji taller: 27 points against 20 at 17,
21 against 16 at 13, 34 against 31 at 26, since the emoji's drawn size has a larger ascent and descent. With the
line height fixed, as the app fixes it, the line keeps its height and its baseline whether or not it holds an emoji.

## What the app does now

- Each host names its platform's emoji font when the program makes the app (`host_contract::EmojiFont`,
  `docs/design/host-contract.md`): Noto Color Emoji at the text size on Linux, Apple Color Emoji with Core Text's
  sizing on macOS and iOS. The file is opened by its known path and mapped into memory, never read whole and never
  found by a scan; a missing file leaves the app as it was.
- `text-layout` puts the emoji font after Inter, and before Inter for a character followed by U+FE0F. A first layout
  finds the emoji's clusters; for Core Text's sizing, a second gives each the letter spacing that makes its advance
  Core Text's, and the glyph run is drawn at the drawn size, moved right and down as above. Lines keep their height.
- The layout fingerprint takes in the emoji font's length, its first 4,096 bytes (the table directory, with each
  table's checksum) and its sizing, so saved note heights are laid out again when the platform's font changes.
- `drawing-vello` draws Apple Color Emoji's pictures itself, on both targets: it reads the font's `sbix` table,
  takes the smallest picture size at least as large as the glyph is drawn on the screen, or the next one that has the
  glyph, and draws it as an image, kept between frames (a texture on the graphics card). It reads the three kinds of
  record the Apple fonts use: `png ` (all the Mac's), `emjc` (all the iPhone's, decoded below), and `dupe` and `flip`,
  which name another glyph's picture, the second mirrored (108 in each font, which vello's own glyph code leaves
  blank). The picture's bottom sits an eighth of an em below the baseline, as Core Text puts it.
- Noto Color Emoji's `CBDT` pictures are drawn by vello's glyph code, which on the graphics card draws them only from
  its glyph atlas: vello_gpu's `full_image_support` feature, and atlas caching for such fonts on both targets.

### The `emjc` format

The iOS Apple Color Emoji keeps every picture in `emjc`, Apple's own format, which nothing in vello reads; drawn
through vello's glyph code the iPhone showed no emoji at all, though the layout found them. `drawing-vello` decodes it
(`emjc.rs`) after the decoder of `PoomSmart/EmojiFonts` (MIT), itself after `cc4966/emjc-decoder`:

- A 16-byte header: `emj1`, a version, an unknown word, then the width, the height and an appendix length, each a
  little-endian `u16`.
- The rest is LZFSE (decompressed with `lzfse_rust`) of: the alpha of each pixel; one predictor for each row; three
  components of each pixel, each a zigzag-coded difference; and the appendix, which sets starting offsets of 0, 128,
  256 or 384 for some components.
- Each row's predictor adds nothing, the left pixel, the pixel above, their mean, or whichever of left and above is
  nearer the corner by the first component.
- The components are a reversible transform of red, green and blue in the manner of YCoCg-R, inverted with floor
  halving.

Decoded, the iPhone's pictures are byte for byte the Mac font's PNG pictures of the same glyphs, with the colours not
multiplied by alpha: checked on 😀 and ❤️ at 160 pixels per em with Apple's reference `lzfse` tool and the Python
decoder, and for all 3,446 glyphs that are `emjc` in the iOS font and PNG in the Mac's at 40 pixels per em with
`drawing-vello`'s decoder. The tests draw a picture encoded with that project's encoder from a Noto picture, so no Apple data is in
the repository.

