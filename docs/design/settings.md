# Settings

How a setting is held, stored and synced by its reach; how its value belongs to the library or to one notebook; how
an amount is stored and turned into pixels; the settings pane and what the interface kit gains for it; how the
settings in effect reach the views; the note date in the notebook view and in a selection; and the platform's font.
It is the design note Phase 4.1's spec rests on (#185), written before any of its code.

The spec of 19 December 2026 governs it, and this note does not repeat the owner's reasons. It was first written for
the spec of 22 November 2026, on the branch `phase-4-settings-design-note`. #702 brought it into the phase's branch and
in line with the rewritten spec: the model of settings, its tables, records, merge rule and lookup are kept, each
checked against the code at `caa434c8`; the list of settings, the controls, the pane, and what the kit gains are
rewritten; and the colours, the stepper, the switch and the swatch went to #200 and the phases that need them.

The design is fresh (ADR 0001). The reading report "the Swift settings sheet" on #169 says how the Swift app behaved,
`docs/research/appearance-settings-in-text-layout.md` (#180), brought here from its own branch, what each setting costs
in the text layout, and `docs/research/macos-window-edge-and-system-font.md` what the platform's font is made of. Where
this note agrees with the Swift app, the reason given here is the reason.

## Decision records it touches

No record is contradicted, so none is written. Each that this note leans on, and how it is kept:

| Record | What this note does with it |
|---|---|
| ADR 0005, own text layout and drawing | The text layout environment grows by the settings that change a block's height ("What a saved note height is keyed by"), so "the same content in the same environment lays out the same" still holds. The platform's font is a file the host names, read and laid out by our code as the emoji font is, and nothing scans the system's fonts ("The platform's font"). |
| ADR 0006, one host contract | Every difference goes through the contract as data: the settings platform, the platform's font files, the time zone, and a request that the host draw its own parts in the mode in effect ("What the host contract gains"). Shared code never compares the settings platform with a literal. |
| ADR 0007, the platform queries our text | The note date is not text of the document the platform asks about. A selection that holds a note date is told to the platform as its text range alone ("The note date in a selection"). |
| ADR 0014, one way to change the interface model | A setting changes only by applying an action, a slider's drag too ("How a change flows"). The settings in effect live in the open library, not in the interface model; the model gains whether the settings pane is open and loses the text size. Scripts change a value only through the keys and the pane's views, as a person does, as rows of a device's library file stored before launch, or by a remote change synced from another device, and send no action, as ADR 0014's consequences ask ("Scripts"). A selection end at a hidden note date is read as its note's first text position, not moved, so nothing changes the model outside an action ("The note date in a selection"). |
| ADR 0019 and ADR 0021 | The merge of settings lives in `notebook-merge`, which the engine calls; the panel, the form and the slider are functions on the kit's views, and the pane a set-up function in a screen crate. |

ADR 0003 is not touched: a setting is not content of a notebook's text, so no change to one is an edit, a patch or an
undo step.

## Words this note uses

`GLOSSARY.md` holds setting, reach, settings pane, theme, appearance mode, text width, text size, note spacing, note
separator, note date, slider and selection end. These are for how the code is built:

- **Settings holder**: what a setting's value belongs to, the library or one notebook.
- **Synced value**: a value in the table that syncs. **Device value**: a value in the table that does not.
- **Kept on this device**: said of a setting whose reach a device has narrowed to this device, by the flag of the
  spec.
- **Settings in effect**: the value of every setting in the current notebook on this device, with each default
  filled in and each value read into its range.
- **Settings platform**: the name a host gives for the platform its each-platform values travel under.
- **Settled**: said of a setting's change that is saved. A slider's change while it is dragged is not settled.

## What 4.1 adds

| Added | Where in this note |
|---|---|
| A crate for what a setting is, how its value is looked up and read into its range | "The crate", "Looking a value up" |
| Three tables, and `saved_text_size` moved into one of them | "Tables" |
| A record for the library's settings, and a notebook's values in its own record | "Records" |
| One merge rule | "The merge rule" |
| An overlay of several views, a panel, a form, a segmented control and a slider in the interface kit | "What the interface kit gains" |
| A screen crate for the settings pane, a field of the interface model and its actions | "The settings pane" |
| The settings in effect as values in the root's scope | "How the settings reach the views" |
| A typography made from the settings | "How an amount becomes pixels" |
| The note date in the note view, in a selection and in copies | "The note date" |
| The platform's font, with its optical size | "The platform's font" |
| What a saved note height is keyed by | "What a saved note height is keyed by" |
| Three facts and one request in the host contract | "What the host contract gains" |
| Steps and expectations for scripts | "Scripts" |

## The settings

Every setting has a name, fixed forever, built from `GLOSSARY.md`'s terms and plain words, never from a word an entry
says to avoid: the space below a body block is `block_spacing`, since "paragraph" is the avoided word for a block, and
the note separator's are `note_separator_*`, though both are labelled otherwise on screen. The name is what storage and
a record hold. The rows are in the spec's order, which is the pane's.

| Name | On screen | Stored as | Range | Default | Reach |
|---|---|---|---|---|---|
| `appearance_mode` | Mode | text: `system`, `light`, `dark` | those three | `system` | this device |
| `font` | Font | text: `system`, `eb_garamond` | those two; `inter`, which earlier versions stored, reads as `system` | `system` | every device |
| `font_weight` | Weight | a weight: 300, 350, 400 | those three | 400 | each platform |
| `text_size` | Font size | whole pixels | 10 to 32 | the host's `body_text_size`: 13 on the Mac and Linux, 17 on the iPhone | this device |
| `line_height` | Line height | ten-thousandths of the text size | 10000 to 25000 | 15294 | every device |
| `text_width` | Note width | whole pixels | 400 to 1200 | 544 | every device |
| `side_margin` | Margin | whole pixels | 4 to 48 | 24 | this device |
| `block_spacing` | Paragraph spacing | ten-thousandths of a line | 0 to 10000 | 3077 | every device |
| `first_line_indent` | First line indent | ten-thousandths of the width of the digit 0 | 0 to 100000 | 0 | every device |
| `list_item_spacing` | List item spacing | ten-thousandths of a line | 0 to 10000 | 3077 | every device |
| `note_spacing` | Note spacing | ten-thousandths of the room a margin can take | 0 to 10000 | 10000 | every device |
| `note_separator_opacity` | Divider opacity | ten-thousandths | 0 to 10000 | 10000 | every device |
| `note_separator_width` | Divider width | ten-thousandths of the way from 40 pixels to the text column's width | 0 to 10000 | 10000 | every device |
| `note_date_shown` | Show | text: `none`, `written`, `modified` | those three | `none` | every device |
| `note_date_format` | Format | text: a pattern of Unicode's date codes | 1 to 64 bytes that read as a pattern | `MMMM d, yyyy` | every device |
| `note_date_opacity` | Opacity | ten-thousandths | 0 to 10000 | 6000 | every device |
| `note_date_size` | Size | ten-thousandths of the way from body text to a large heading | 0 to 10000 | 0 | every device |
| `note_date_space_below` | Space below | whole lines | 0 to 3 | 1 | every device |

Three more settings are typing switches, with no row in the settings pane, and resetting Appearance leaves them as they
are. Two are the switches of the menu bar's Edit menu (#715, `docs/design/spelling.md`, "The two switches"), the first
of them the info sidebar's Spell Check button too (#958). The third is that sidebar's Auto-Caps button (#959, "The
capitals switch" there).

| Name | On the menu | Stored as | Range | Default | Reach |
|---|---|---|---|---|---|
| `check_spelling` | Check Spelling While Typing | 1 for on, 0 for off | 0, 1 | 1 | this device |
| `correct_spelling` | Correct Spelling Automatically | 1 for on, 0 for off | 0, 1 | the host's `replaces_misspelled_words`, followed as it changes | this device |
| `capitalize_sentences` | None | 1 for on, 0 for off | 0, 1 | the host's `capitalizes_sentences`, followed as it changes | this device |

A notebook may hold a value of every setting but `appearance_mode`, `check_spelling`, `correct_spelling` and
`capitalize_sentences`.

- **A value is a whole number or text**, and nothing else. A choice among named things is text, so that a row in a
  library file and an entry in a record read without a key to them.
- **An amount is stored as the amount, relative to the text where it is relative**, as the spec says: a factor of the
  text size, a share of a line, a share of a range. A value set on the Mac then looks right on the iPhone. Which
  values a slider offers, its step, is the slider's, not storage's.
- **Ten-thousandths** for every factor and share, so that today's amounts, which are ratios of the 17 pixel table,
  are stored to four figures: 15294 is a line of 26 for a size of 17, and 3077 is a space of 8 for a line of 26. A
  slider's step is a whole number of them.
- **A value outside its range** reads as the nearest end of the range; a weight not offered reads as the nearest
  offered, the lower of two as near; a text a setting does not know, or a value of the wrong kind, such as text for
  `line_height`, reads as the default. A pattern that does not read reads as the default pattern. Either way the
  stored value stays until the person changes it, so a value from a newer build that offers more survives an older
  one.
- **The defaults are today's look.** With every setting at its default and `note_date_shown` `none`, every block top,
  line height, margin, colour and saved note height is what it was before this phase.
- **The weight's default is 400 on every platform**, which is what body text is today; it stays a setting of the
  reach each platform, so a weight chosen on the iPhone leaves the Mac's alone. The text size's default differs by
  platform, so it comes from the host, as it does today.
- **`note_date_format` is one pattern**, however it was chosen: a format of the menu is stored as its pattern, such as
  `EEEE, MMMM d, yyyy`, so a device that does not offer it shows it as a custom one. The pane shows the menu's entry
  whose pattern is equal, and Custom otherwise (#832) or once Custom is chosen (#707). So a custom pattern left equal to
  one of the menu's reads as that entry after a relaunch, and its field shows again once Custom is chosen. The menu's patterns, in the spec's order: `MMMM d, yyyy`,
  `EEEE, MMMM d, yyyy`, `EEE, MMM d, yyyy`, `MMM d, yyyy`, `d MMMM yyyy`, `M/d/yy` and `yyyy-MM-dd`. The last needs
  `MM` and `dd`, a month and a day of two figures, so the codes read are the spec's eight and those two, and the key
  to the codes lists all ten.
- **The text size keys** step the text size by one pixel within its range, and the key for the default clears it.
  `TEXT_SIZES` and `TextSizeSteps` go.
- **Phase 4.3's choices join this table** with the reach every device, held by the library: the provider, each
  provider's model, thinking, crop pages, preselect and the prompts (#187). They are numbers and text, so nothing
  below changes for them ("What Phase 4.3 builds on"). A provider key is not a setting: it lives in the host's key store.

## How an amount becomes pixels

`notebook-drawing`'s typography is made from the settings in effect, in place of `Typography::at_text_size`. Its 17
pixel table stays the one source of today's proportions, and each value of it is scaled by every factor that applies
and rounded once, at the end:

| Value of the table | Scaled by |
|---|---|
| A kind's font size | the text size / 17 |
| A kind's line height | the text size / 17, and `line_height` / 15294 |
| Body text's space below, after a block that is not a list item followed by one | a line, as defined below, × `block_spacing` / 10000 |
| Body text's space below, between two list items that follow one another | a line × `list_item_spacing` / 10000 |
| A heading's space above and below, a section break, the indent step, the marker gap, the checkbox | the text size / 17 |

- **At its default a factor is exactly 1**, so the defaults give today's line heights and sizes at every text size
  whatever the rounding. The spacings' default of 3077 gives 26 × 0.3077 = 8.0002 pixels of the table, so today's
  space, 8 scaled by the text size / 17, at every text size up to 32, where 8.0002 × 32 / 17 is still 15.06.
- **A line**, wherever the note counts in lines, is body text's line height of the table, 26, scaled by the text
  size / 17 and `line_height` / 15294, before rounding: the very number body text's drawn line height is rounded from.
  A whole line, 10000, of either spacing is a line by this one definition, since a spacing's pixels are worked out as
  that line × the spacing / 10000 and rounded once; the table's space of 8 is what 3077 of a line gives at the
  defaults. The note date's space below and note spacing's one line at 0 count the same line.
- **Headings keep their proportions to body text** in size and in line height, since the same factors scale them.
  The space above and below a heading stays as it is: it sets a heading apart and is not the gap between blocks.
- **List item spacing** is the space between two list items that follow one another, child blocks between them
  included. `block_spacing`, "Paragraph spacing" on screen, is the space after every other body block, and after a
  list's last item.
- **The first line indent** moves in the first line of a body block at indent 0 by `first_line_indent` / 10000 of the
  advance of the digit 0 in the font and weight in effect at the text size, rounded to a whole pixel. Headings, list
  items, a body block under a list item and a section break have none. `text-layout`'s `Paragraph` gains a first line
  indent, beside its text and style, since two blocks of one style can differ in it; parley
  0.13.0's line breaker has it.
- **The weight.** Body text is at `font_weight`. Every other weight keeps today's distance from body text's 400: bold
  300 above, a large heading 250 and a small heading 200, and their bold 450 and 400, each kept within what the font
  has. A font without all three weights, EB Garamond, whose weights start at 400, is laid out at 400, and the stored
  weight is left as it is.
- **The text width** replaces `LONGEST_TEXT_WIDTH`: the text column is `text_width` wide, or the room less a side
  margin on each side where that is narrower. Where the primary pointer is a finger the row is not shown and the
  setting is not read (#201): the column is at most its default, 544, so an iPhone in landscape or a wide touch screen
  keeps today's column, and a width chosen on the Mac travels to the iPhone without changing its look.
- **The side margin** (#1103) is the other half: shown, as "Margin" in Note width's place, and read only where the
  primary pointer is a finger. Elsewhere it is its default, 24. The text column is the room less the side margin on each
  side, still at most 544 wide and in the middle. Where the platform covers more of a side than the side margin, as the
  camera's cut-out does in landscape, the text keeps clear of what is covered instead.
  - Its least is 4 and not 0. At 0 half of the caret's width is off the screen at the start and at the end of a full
    line, 1 pixel of 2 at a text size of 17 and 2 of 4 at 32, and so are the tails of italic letters: EB Garamond's f and
    j reach 0.2 of their size left of where they start, which is 3.4 pixels at 17. At a text size of 17, 4 shows
    both whole with no rule for the edge. The caret is whole at every text size, but a longer tail still loses its tip:
    1.2 pixels of a large heading's at 17, and 2.4 of body text's at 32 (`docs/not-yet.md`).
  - Bullets, dashes, checkboxes and numbers keep their places beside their items' text. A number wider than its step has
    always reached into the side margin. Where that is narrower than 24, the item moves right by as much of the number as
    24 would have shown and it does not, so the whole number is on the screen. At a text size of 32 and a margin of 4,
    that is 7 pixels for item 20, which then stands out of line with item 19. A whole number was chosen over the usual
    place, since a number cut short reads as another number. A child block of such an item does not move with it
    (`docs/not-yet.md`).
  - A tap on the paper beside the text does what it does at 24, but beside a checkbox or a wide list number: its reach
    goes as far left of it as ever, which at 4 is all the paper there is for an item at the least indent and at ordinary
    text sizes, so a tap at the edge goes to the checkbox or the number and not to the text.
  - Where the room beside the text is narrower than 24, the caret stops at the end of it after spaces typed on past the
    end of a full line. Elsewhere, as on the desktop, it goes on past the text with each space.
  - The text is laid out again when only what the platform covers at the sides changes, as when an iPhone turns and
    tells its size and its covered parts apart.
- **Note spacing.** Each margin of a note view is one line of body text at 0, what it is today at 10000, and evenly
  in between: `line + note_spacing / 10000 × (today's margin − line)`, rounded. Today's margin still depends on the
  viewport's height and the note's (`notebook-view`, `NoteViewMargins`). The new note control, the margins' clicks and
  the info sidebar follow the margins. As built (#704), a change of it alone places the note views again round the
  viewport anchor and lays nothing out.
- **Where a margin is too short for what sits in it** (#704), at a low note spacing:
  - The new note control's place is 64 pixels tall. While the last note's bottom margin is shorter, the notebook view
    goes on below it by the pixels missing, so the place lies right below the note's last block and never over it.
    With a finger there is no such place, and the notebook view ends with the margin.
  - An info sidebar's header, 44 tall, is still level with its note's top. Where notes start closer together than
    headers are tall, as notes of one line can, a header gives way upwards: it ends where the next note's starts, so
    none covers another. In a run of such notes each gives way to the next, so the differences add up: with starts 34
    apart, each header lies 10 further above its note than the one after it, and all of them move as a note comes into
    reach below the view.
  - A note info header is pinned at its pin top, 12 below the header band and so at 54 beside the notebook view, and
    leaves with its note's last line. There, a note that starts above the pin top and whose text ends less than a note
    info header, 44, below it therefore has its note info header above the pin top, whole. Only where the text ends less
    than 32 below the pin top does the note info header reach under the header band, 42 tall, which takes the presses
    there ("The desktop: three parts side by side" in `docs/design/sidebars.md`). At 0%, at the start of the notebook, a
    first note of one or two lines has its note info header above the pin top: with one line it starts at 26, so 16 of
    its 44 pixels lie under the band, and with one paragraph on two lines at 42, clear of it. Any other note's note info
    header does the same once the end of its text is scrolled that near the top.
  - Going to a note shows as much of it as fits between what the platform covers at the top of the viewport, as an
    iPhone's status bar or a Mac window's title bar does, and at its foot, as the home indicator does (#1084). An
    on-screen keyboard does not count (`docs/open-questions/0030-going-to-a-note-with-the-keyboard-up.md`). The margins stay as they are, there to be scrolled to:
    - Its note view's top goes to the top of the viewport while the note's last block then ends clear of what is
      covered at the foot.
    - A note whose end that would push off the screen is scrolled on until its last block ends just clear of what is
      covered at the foot, so all of it shows.
    - It is scrolled on only until one line of body text, at the text size and line height in effect, is left between
      the covered top and its first line, or its note date where it has one (#1114). A note too tall for the room
      opens there, and so does one whose end would fit only without that line.
    - Where the top margin is shorter than the covered top and that line together, the viewport stops earlier, with the
      line above the note whether the note fits or not, so the place does not jump as a note grows. At a note spacing of
      0% the line is the whole top margin, and nothing of the note above shows below the covered top.
    - The notebook's two ends stop the viewport as ever. At a low note spacing on an iPhone the first note's first line
      therefore stays under the status bar (`docs/open-questions/0023-the-first-line-under-the-status-bar.md`), and
      a last note that only just fits can keep up to 8 pixels under the home indicator, whose 34 are more than a bottom
      margin of 26.
- **The note separator** is drawn at `note_separator_opacity` / 10000 of its colour's opacity, and `40 +
  note_separator_width / 10000 × (text column − 40)` wide, centred in the text column. At an opacity of 0 nothing is
  drawn and its space stays. A section break is drawn as it is today.

## The crate

`notebook-settings`, new, at layer 1 beside `notebook-editing`. It depends on `notebook-model` alone and is pure
values: no storage, no time of its own, no platform.

| Crate | Owns | Must not contain |
|---|---|---|
| `notebook-model` | The plain values storage, the merge and a record share: `SettingValue`, a synced entry, and the entries of one holder in their canonical order; and the rows of the three tables that storage reads and a save writes (`StoredSettings`, `SettingWrites`), since `notebook-store` sits beside `notebook-settings` at layer 1 and cannot depend on it | Which settings exist |
| `notebook-settings` | Which settings exist, each with its name, reach, default and range; the values a library file holds, the lookup, the reading into range, and what a change writes; the settings in effect | Storage, drawing, the kit, a platform check |
| `notebook-settings-pane`, new, layer 4 | The settings pane's set-up function: its page, groups and rows, built from the kit's views, and the actions they name | Another part's state, where the pane lies |

The interface, as a starting point for the ticket that builds it; the split of what is behind it is the decision:

```rust
/// One setting the app knows: a constant of this crate.
pub struct Setting { /* name, reach, default, range, whether a notebook may hold one */ }
pub enum Reach { EveryDevice, EachPlatform, ThisDevice }
pub enum SettingsHolder { Library, Notebook(NotebookId) }

/// What the host says of the device: the settings platform and the defaults that differ by platform.
pub struct SettingsDeviceFacts {
    pub settings_platform: SettingsPlatform,
    pub body_text_size: u16,
    pub replaces_misspelled_words: bool,
    pub capitalizes_sentences: bool,
}
/// The settings platform, a name such as `macos` that no shared code compares with a literal. A stored row's
/// platform stays text, any platform's, and is compared with this device's through `is_named`, or found by this
/// platform's stored name.
pub struct SettingsPlatform(&'static str);
impl SettingsPlatform { pub fn is_named(&self, stored_platform: &str) -> bool; }

/// Every value a library file holds, as read at launch.
impl Settings {
    pub fn from_stored(stored: StoredSettings, device: SettingsDeviceFacts) -> Self;
    /// Every setting of the Appearance panel in effect in a notebook: the notebook's, else the library's, else the
    /// default, read into range.
    pub fn in_effect(&self, notebook: NotebookId) -> SettingsInEffect;
    /// The two switches of spelling in effect on this device.
    pub fn spelling_in_effect(&self) -> SpellingInEffect;
    /// Takes in what the platform's own switch for corrected words says now.
    pub fn follow_platform_replacing_misspelled_words(&mut self, replaces: bool);
    /// Whether sentences get a capital on this device, and whether the platform or the person says so.
    pub fn capitals_in_effect(&self) -> CapitalsInEffect;
    /// Takes in what the platform's own switch for capitals says now.
    pub fn follow_platform_capitalizing_sentences(&mut self, capitalizes: bool);
    /// The library's own value, which the settings pane shows and writes.
    pub fn library_value(&self, setting: &Setting) -> Option<SettingValue>;
    /// Makes one change, and says what to write: nothing for a change that is not settled.
    pub fn change(&mut self, change: SettingChange, time: Time) -> SettingWrites;
    /// Takes in a holder's synced entries as storage wrote them from another device.
    pub fn take_remote(&mut self, holder: SettingsHolder, entries: SyncedSettings);
    /// Drops every value of a holder, settled or not, as a deleted notebook's rows go with it.
    pub fn drop_values_of(&mut self, holder: SettingsHolder);
}

pub enum SettingChange {
    Set { holder: SettingsHolder, setting: &'static Setting, value: SettingValue, settled: bool },
    Clear { holder: SettingsHolder, setting: &'static Setting },
    ResetAppearance,
    KeepOnThisDevice { setting: &'static Setting, kept: bool },
}
```

It is deep in the sense of `mattpocock-skills:codebase-design`. A caller asks for the settings in effect and makes a
change; the reach, the flag, the settings platform, which table a value lives in, cleared values, the time a change is
given, a change not yet settled and the reading into range all stay behind `in_effect` and `change`. Its tests feed
it stored rows and changes and read values and writes as literals, and it is the one place a new setting is declared.

- **Why one crate declares every setting**, and not each feature its own. One table of names in one file cannot hold
  two settings of one name, and 4.3 adds its rows there without touching storage, sync or the lookup.
- **Why not in `notebook-library`.** The open library is where a change lands ("How a change flows"), but the lookup
  is arithmetic with literals to test, and `notebook-merge` and the pane would otherwise depend on the whole open
  library to name a setting.
- **`SpellingInEffect`** holds the two switches of spelling apart from `SettingsInEffect`, since the settings pane
  compares the library's `SettingsInEffect` with the defaults to say whether there is anything to reset.
- **`CapitalsInEffect`** says who decides as well as what, `PlatformsOwn { on }` or `Chosen { on }`, since on the iPhone
  the app puts in capitals of its own only once the person has chosen them.
- **`SettingsInEffect`** is a struct of typed fields, one for each setting of the Appearance panel, which `notebook-app`
  turns into what `notebook-drawing`, `notebook-view` and the kit are made with. `notebook-drawing`, `notebook-view` and
  `interface-kit` do not depend on `notebook-settings`.

## Looking a value up

A device holds two sets of values. **Synced values** arrive from and go to other devices. **Device values** never
leave.

For a setting in a notebook on this device:

1. The setting **is on this device alone** when its reach is this device, or when it is kept on this device. Its
   value is then the notebook's device value, else the library's device value, else the default.
2. Otherwise its value is the notebook's synced value, else the library's synced value, else the default. For the
   reach each platform, "synced value" is the one under this device's settings platform; for every device it is the
   one under no platform.
3. The value is read into its range ("The settings").

- **Each setting by itself.** A notebook with a font of its own follows the library's spacing as it changes.
- **A cleared value is no value.** Step 2 passes over an entry that holds none ("Tables").
- **A notebook's value of a setting it may not hold is ignored**, so `appearance_mode`, say, is one choice for the app
  whatever a record says.
- **A change not yet settled** is held beside the stored values and read before them, for the holder it names, until
  a settled change of the same setting replaces it.
- **Keeping a setting on this device** copies its stored synced values, the library's and each notebook's, into
  device values, and sets the flag, so nothing on screen changes. While it is kept, synced values still arrive and are
  stored, and nothing reads them. **Taking the flag off** removes the setting's device values and the flag, so step 2
  gives the synced value from then on.
- **The current notebook's** settings in effect are what the notebook view, the sidebars and the pane are drawn with.
  A note moved to another notebook is drawn with that notebook's, since a notebook view shows one notebook.

## Tables

Three tables, in storage's own file version, one step from version 15 to 16 by the rules of `docs/design/storage.md`,
"Upgrading a file": `notebook-store`'s `src/upgrades/from_version_15.sql`. The SQL below was run on SQLite 3.46.1 for
the November note: the index takes the upsert, a put that changes nothing queues nothing, and deleting a notebook
removes its values.

```sql
CREATE TABLE synced_settings (
    notebook_row INTEGER REFERENCES notebooks (notebook_row) ON DELETE CASCADE,
    setting TEXT NOT NULL CHECK (length(setting) BETWEEN 1 AND 64),
    platform TEXT NOT NULL CHECK (length(platform) <= 16),
    value ANY CHECK (typeof(value) IN ('null', 'integer', 'text')),
    changed INTEGER NOT NULL
) STRICT;

CREATE UNIQUE INDEX synced_settings_by_holder ON synced_settings (ifnull(notebook_row, 0), setting, platform);

CREATE TABLE device_settings (
    notebook_row INTEGER REFERENCES notebooks (notebook_row) ON DELETE CASCADE,
    setting TEXT NOT NULL CHECK (length(setting) BETWEEN 1 AND 64),
    value ANY NOT NULL CHECK (typeof(value) IN ('integer', 'text'))
) STRICT;

CREATE UNIQUE INDEX device_settings_by_holder ON device_settings (ifnull(notebook_row, 0), setting);

CREATE TABLE settings_kept_on_device (
    setting TEXT PRIMARY KEY
) STRICT, WITHOUT ROWID;
```

| Table, column | Why |
|---|---|
| `synced_settings` | Content: one row for each value that syncs. It is queued and sent. |
| `notebook_row` | The holder: null for the library. Deleting a notebook drops its values with it. |
| `setting` | The setting's name. A name this build does not know is kept and sent on as it came, so a device on an older build loses nothing of a newer one's. |
| `platform` | Empty for a value that goes to every device; otherwise a settings platform, such as `macos`. A device reads the rows of its own platform and keeps every other platform's as they came. |
| `value` | The value, or null for a value that was cleared. `ANY` in a `STRICT` table keeps a number a number and text text, and the `CHECK` refuses the rest. |
| `changed` | When the value was last set or cleared, in milliseconds, which the merge compares. |
| `device_settings` | One row for each device value: the person's own state on one device, in a table sync leaves alone. No platform, since a device is on one. A cleared device value is a removed row. |
| `settings_kept_on_device` | The flag, a row for each setting kept on this device. |

- **The index is on an expression** because a primary key cannot hold a null, and the library's rows have a null
  holder. Row numbers start at 1, so 0 never names a notebook. A save writes with `ON CONFLICT (ifnull(notebook_row,
  0), setting, platform) DO UPDATE`.
- **A cleared synced value keeps its row**, with a null value and the time it was cleared, so that clearing a value on
  one device beats an older value on another. A row is never removed but with its notebook, so no `DELETE` trigger is
  needed, and the rows stay few: the settings times the platforms.
- **`changed` is never earlier than the row it replaces.** A change is given the later of the time passed in and one
  millisecond after the `changed` of the entry it replaces. A person who changes a value they are looking at always
  beats it, whatever another device's clock said.
- **`saved_text_size` goes.** The step copies its row, when it has one, into `device_settings` as the library's
  `text_size`, and drops the table. `StorageRequest::ReadTextSize`, `StorageAnswer::TextSize` and `Save::text_size`
  go with it.
- **Two triggers queue a change**, `synced_setting_change_queued_on_insert` and `..._on_update`, the second `AFTER
  UPDATE OF value, changed` with a `WHEN` that compares them, as the queue's other triggers do. A library row queues
  the library's settings; a notebook's row queues its notebook, content kind 0:

```sql
CREATE TRIGGER synced_setting_change_queued_on_insert AFTER INSERT ON synced_settings BEGIN
    INSERT INTO unsynced_changes (content_kind, id, change_number)
        VALUES (iif(NEW.notebook_row IS NULL, 3, 0),
            ifnull((SELECT id FROM notebooks WHERE notebook_row = NEW.notebook_row), zeroblob(16)),
            (SELECT next_change_number FROM unsynced_change_numbers))
        ON CONFLICT (content_kind, id) DO UPDATE SET change_number = excluded.change_number;
    UPDATE unsynced_change_numbers SET next_change_number = next_change_number + 1;
END;
```

- **Content kind 3 is the library's settings**, fixed forever, with an id of 16 zero bytes, since the library has
  one. Kinds 0, 1 and 2 are a notebook, a note and a block today. `unsynced_changes` is made again by the step with
  `CHECK (content_kind BETWEEN 0 AND 3)`, its rows copied and its index `unsynced_changes_in_order` made again.
  `device_settings` and `settings_kept_on_device` queue nothing.
- **Reading.** One request, `ReadSettings`, sent right after the file opens in place of `ReadTextSize`, and waited for
  where the text size is waited for today: every row of the three tables, a notebook named by its id. It is tens of
  rows.
- **Writing.** A save carries the rows a settled change wrote, and writes them in its transaction with its blocks.
  `Settings::change` says which.
- **Rebuilding** touches none of the three: they hold nothing worked out from blocks.
- **The version.** Version 16 is claimed by this phase's branch; a branch built beside it that also adds a step takes
  the next number by `cargo xtask check` of the numbers raised by hand.

## Records

What syncs gains two things, and `docs/design/sync.md`'s table of what syncs gains them with the ticket that builds
them (#196): the library's settings of the reach every device and each platform, and a notebook's. The text size and
the appearance mode stay on the device.

**An entry** is one row of `synced_settings` without its holder, and both payloads below hold a list of them:

| Bytes | Field |
|---|---|
| 1 | name length `n`, 1 to 64 |
| `n` | the setting's name, of `a-z`, `0-9` and `_` |
| 1 | platform length `p`, 0 to 16 |
| `p` | the settings platform, of `a-z` and `0-9`; none for every device |
| 8 | changed |
| 1 | what the value is: `00` none, `01` a whole number, `02` text |
| 8, for `01` | the number, signed |
| 4 and `t`, for `02` | the text's length in bytes, then the text, UTF-8 |

Entries are in order of their name's bytes, then their platform's, each pair once. Anything else is unreadable, by the
rules of "Payloads" in the sync note, which every other rule here follows too.

**The library's settings** are one record, `settings.00000000-0000-0000-0000-000000000000`, of the server's kind
`settings`. Its record kind in the engine's tables is 3, as the queue's content kind, so the engine's file part
`sync` gains a third step that makes `sync_records` again with `CHECK (record_kind BETWEEN 0 AND 3)`.

| Bytes | Field |
|---|---|
| 0 | format, `03` |
| 1–2 | how many entries, 16-bit |
| next | the entries |

The font set to EB Garamond at 1,795,392,000,000 and the weight on the Mac set to 300 a minute later are 68 bytes:
`03 0200`
`04 666f6e74 00 00d0b305a2010000 02 0b000000 65625f676172616d6f6e64`
`0b 666f6e745f776569676874 05 6d61636f73 60bab405a2010000 01 2c01000000000000`.

- **Format 3**, and not 1 as in November, because a payload's format is one number across every kind: format 2 is
  the dash's (#696), and a build that knows format 2 must hold a notebook payload with entries as newer, not read it
  as the format it knows.
- **A name that is not an id.** The name keeps the form every record name has, a kind and an id, so the engine's
  mapping between names and its tables stays one rule. The id is the same in every library, on purpose: a device that
  joins the oldest library finds that library's record under the name its own values have, and the two merge by the
  rule below, with no base.
- **A build before 4.1** passes over the record, as `content_of_record_name` passes over any name it never makes.
- **It exists once any library row does**, and is never deleted, since its rows are not.

**A notebook's values ride on the notebook's record.** The notebook payload gains format `03`: the fields of format
`01`, then the count and the entries as above.

- **A notebook is written in the lowest format that holds it**: `01` while it has no entry, `03` once it has one. So
  no notebook record changes when 4.1 arrives, the bases Phase 3 stored still equal the payloads rebuilt from rows,
  and nothing is pushed again. The dash's format follows the same rule for a block.
- **A device on a build before 4.1** holds a notebook of format `03` as a newer format, by Phase 3's rule: its notes
  and blocks still sync, and a rename made on that device waits. It never meets one until some interface sets a
  notebook's value.
- **Why on the notebook's record, and not a record of its own.** A notebook that is deleted takes its values with it,
  and a notebook brought back by an edit elsewhere ("Deleting" in the sync note) comes back with them, with no second
  record to delete and bring back in step. A record of a notebook's settings could also arrive before its notebook,
  and would need holding until it came.
- **Why the library's values are one record and not one for each setting.** One setting is tens of bytes; a record
  each would make the merge free and cost a request's worth of names for one person's handful of choices. The entries
  carry their own times, so one record merges as finely as many.

**Storage's part.** `Content` gains the library's settings, and a notebook's value gains its entries.
`ApplyRemoteChange` writes an item's entries by the same upsert a save uses, and removes none, since a merged list
holds every entry either side had. `PartTransaction::read_content` reads both, and `queue_everything` queues the
library's settings when it has a row. A remote change that names only settings cuts no undo history, since it changes
no block. The open library saves an unsaved change to a holder's settings before a remote change that names that
holder, as it saves a note's edits.

### The merge rule

One pure function in `notebook-merge`, beside `merge_notebook`, used for the library's record and inside the
notebook's: of two lists of entries, the result holds every name and platform either holds, and where both hold one,
the entry whose `changed` is later; when the times are equal, the server's.

- **It needs no base.** The rule is the same with or without one, and gives the same result in any order and any
  number of times, so two libraries that join merge their settings as two devices do.
- **Later wins, where a plain field takes the server's copy.** A font chosen on the phone an hour after the Mac's
  should be the font, whichever device reached the server first; a notebook's name carries no time to say so, and an
  entry does. It trusts each device's clock to the degree `modified` already does.
- **A cleared value is an entry like any other**, so the later of a clearing and a setting wins.
- **An entry this build does not know** is merged by the same rule and kept.
- Generated: `merge(x, x) = x`; `merge(a, b)` and `merge(b, a)` hold the same entries but for equal times; merging a
  result with either side again changes nothing; no entry is ever lost.

## How a change flows

A setting changes only by an action (ADR 0014), and the change lands in the open library as an edit does
(`docs/architecture.md`, "How a change flows").

1. A row of the pane or a key gives an action, also when a script presses them: `SetSetting`, `ResetAppearance` or
   `ChangeTextSize`.
2. `InterfaceModel::apply` gives back a `SettingChange` among what it gives back. `ChangeTextSize` becomes a change to
   the current notebook's `text_size` when the notebook holds one, and to the library's otherwise.
3. `notebook-app` carries it out: `OpenLibrary` makes the change on its `Settings` at the time passed in. A settled
   change marks the rows it wrote unsaved and schedules a save. No change is an undo step or joins one.
4. `notebook-app` makes the settings in effect again and stamps them into the root's scope ("How the settings reach
   the views"). When a value that enters the text layout environment differs, the next frame lays out anew ("What a
   saved note height is keyed by"); otherwise it only draws.

A remote change that carries settings enters at step 3 through `Settings::take_remote`, and step 4 follows it the same
way. A notebook deleted, here or by a remote change, has its values dropped through `Settings::drop_values_of`, so
that it holds none if a later remote change brings it back. Switching notebooks runs step 4 too, since the notebook
switched to may hold values of its own.

- **A slider's drag.** Each move of a slider gives `SetSetting` with `settled: false`, and the drag's end gives it
  once more with `settled: true`. A move is applied at once and drawn with the next frame; however many moves come
  between two frames, the notebook view lays out at most once for each frame, with the last value. Only the settled
  change is saved, given a `changed` time and queued, so a drag costs one row and one record. A settled change equal
  to the stored value writes nothing, which is how Escape during a drag puts back the value from before it. A press of
  the mouse is the start of a drag, so its change is settled as it is let go. An arrow key, a double-click back to the
  default and every control that is not dragged give a settled change at once.
- **The text size leaves the interface model.** It is a setting, the open library holds it, and a second copy in the
  model would be a second thing to keep equal across a remote change and a switch of notebooks. The glossary's
  **Interface model** loses "the text size" and gains "whether the settings pane is open" with #195.
- **Why an action and not a call from the pane.** Scripts, the Mac's menu and a later interface for a notebook's
  values then name one thing, and the rule for the text size keys sits with the other rules.
- **Reset Appearance** asks first, in a dialog opened from the panel. On its confirmation, `ResetAppearance` clears
  the library's value of every setting of the panel: the synced ones under no platform and under this device's
  settings platform, and the device ones. Another platform's weight is left alone. It is disabled while every
  library value equals its default, however it came to, and a value of a setting whose row a later ticket adds counts
  and is cleared too. It leaves a notebook's own values and every flag as they are. Putting back one slider is a
  change to its default and asks nothing.

## How the settings reach the views

The settings in effect are values in the root's scope, made and stamped after each action through the two functions
the app gives the kit's app, as the interface model's fields are (`notebook-app`'s `interface_values.rs`; Phase 3.2's
decision 37). No view keeps a handle on the open library.

- **`notebook-app` turns them into three values**: the notebook view's typography, margins and separator, which
  `notebook-drawing` and `notebook-view` are made with; the theme of the mode in effect, `notebook_drawing::Theme`
  and `interface_kit::Theme`; and the settings themselves, which the pane's rows read.
- **The mode in effect** is the setting's, or under System the host's `Preferences::appearance`. As built (#199),
  `NotebookApp` puts its appearance in place of the platform's in every `HostState` it hands on, to the kit and the
  shell alike, and hands them the state again when the mode in effect changes. Every view that reads
  `Preferences::appearance`, as `Theme::for_host` does, so draws in one mode with no second source to read. An open menu or dialog keeps the theme it opened with, as `docs/not-yet.md`
  says today.
- **The kit's own type**, its labels and the pane's, is in the platform's font at its own sizes whatever the settings
  say ("The platform's font").
- **What is drawn again.** A stamp marks dirty only the views that read a value that changed: a slider moving draws
  itself and what it changes, and a change of mode draws everything once.

## What the interface kit gains

Each is built once in the kit, as functions on its views with a role and a label for scripts, and a page on
`ControlsApp`. Sizes are "mouse / finger". The kit has today a dialog, a menu, a calendar, a text field, a bar's
segmented control, scroll views and animation views (`docs/design/components.md`).

**An overlay of several views** (#720), built first, since everything below lies on one. Today every view of one takes
pointers, scrolls, keys, the focus and text input (#757, #758, #781, #796, #759), and Escape and a press outside shut it
and give the focus back to the open overlay it came from, or to the main control when that overlay has no stop, and with
no overlay open under it to what had the text input before, or else to its opener (#782, #759, #760). An overlay opened
by a view inside another is shown over it and closes alone (#760, `docs/design/components.md`, "Views and components").

- Every view inside an open overlay takes pointers, scrolls, keys and text commands by the rules the views of the
  tree follow: hit by place, hovered, held, and focused by Tab and by a press. What no view in it takes goes where it
  goes today.
- A text field inside an overlay holds the host's text input while it has the focus, and gives it back. A leaf
  inside an overlay follows the focus, and its requests and their replies reach it.
- An overlay opened by a view inside another overlay is laid out, drawn above it, described and offered events
  first. Escape or a press outside closes the topmost alone, and the focus goes back to what opened it. So the
  panel's Format row opens a menu, and Reset Appearance a dialog, of their own.

**`panel`** (#197): a view over the app area that holds what its user lays on it, set up in its opener's scope and laid
out on top as an overlay of views, on the kit's scroll view and animation views, with a dialog's surface. Its user gives
its title, its body and the action that closes it. Both its arrangements are built
(`docs/design/components.md`, "The panel"). Phase 4.3's
transcription dialog and prompt editor may use it later and add what they need then.

- **Two arrangements**, chosen from `primary_pointer` as the sidebars' is.
  - **Floating**, under a mouse: at the top right of the room, clear of the window chrome and of the button that
    opens the info sidebar, 320 wide, as tall as its content and at most the room; its body scrolls inside it. Corners
    of the dialog's radius, its hairline and its shadow.
  - **A sheet**, with a finger: over the whole app area below `covered_top`, with a header holding its title and
    Done, which stays in place while the body scrolls. No host shows it since the iPhone's settings pane lies in a
    sheet of the platform's (#973); it is what a touch host without sheets would show.
- **No scrim when floating.** The notebook behind it is the person's preview, and a dimmed notebook would show a look
  they did not choose. The views behind it go on scrolling by the wheel and the trackpad, and are drawn as they
  change. A press outside closes it and reaches nothing else.
- **Closing.** Escape when nothing inside took it; Done; and for a sheet, a downward drag from its header or from its
  body scrolled to the top, which moves the sheet with the finger and closes it when let go past a third of its
  height or moving down faster than 600 pixels a second. Each sends the action its user gave.
- **Keys.** It takes every key while it shows, keeps Tab among its own views, and gives the focus back when it
  closes.
- **How it comes and goes.** Floating, it fades as a dialog does; a sheet rises and falls on the kit's spring, through
  the animation view.
- **Described** as a dialog labelled by its title.

**`form`** (#198): titled groups of rows, each a label and one view, or one view across the whole width, as a slider
is. It lays the rows out and passes events and the focus to their views. A group is described as a group labelled by
its title.

- A row is 36 / 48 tall, its label at the leading side and its view at the trailing side, with 16 / 20 at each side.
  **A view that does not fit beside its label goes below it**, by wrapping, which the kit's style gains here; that
  one rule is all a form knows of a narrow room.
- A hidden row takes no room and is not described.
- **A text field can be marked**: drawn with its hairline in the destructive colour, and described with its problem.

**`segmented_control`** (#198, `choice` until #1161): the kit's segmented control at the form's sizes, or
the platform's own where the host has one and the kit's default wants it (`docs/design/native-views.md`), for two to four
values, one chosen. Left and Right choose, and one Tab stop holds all. Described as a group of segments, the chosen one
on. For more values, as the note date's Format, a row opens the kit's menu.

**`slider`** (#703): a rounded bar with continuous corners, its label at the leading side and its value at the trailing
side, filled from the leading side to its value. The words stay readable where the fill passes under them.

- Its user gives a range, a step, a default, the words for a value, and the action that sets one. It sends a change
  as it moves and says when the drag has ended ("How a change flows").
- **Under a mouse**, a press sets it to where it lies, and a drag follows the pointer, also outside the bar. **With a
  finger**, a sideways drag moves it by as much as the finger moves, from where it was; an up-and-down drag goes to the
  scroll view behind it; a tap does nothing. Which way a finger's drag goes is settled by its first 10 pixels.
- Within a few pixels of its default it stays there, and on a host with haptics asks for the light haptic as it
  lands. A double-click or a double tap puts it at its default: the second press or tap makes that one
  change, and the first press of a double-click has set it where it lies, as any press does.
- Left and Right move it a step, with Shift ten; Home and End go to its ends. Escape during a drag puts back the value
  from before it.
- Described with a new role, slider, word `slider`: its label, its value in words, and steps up and down.

The stepper, the switch and the swatch of the November note are not built; the phases that need them add them.

## The settings pane

`notebook-settings-pane`, a screen crate under rule 27, on screen code, and rule 28, on blocking work, of
`docs/architecture.md`: one function that returns a `Sheet` of the kit's titled "Appearance", holding one form, which
the kit shows in its panel or in the iPhone's sheet (`docs/design/native-views.md`). `notebook-app` opens it with
`View::sheet_wanting` from the root, hands it the settings in effect, and applies the actions it names.

- **The page.** Four groups in the spec's order, Text, Paragraphs and lists, Between notes and Note date, with Reset
  Appearance at the end. #199 builds Text, with Mode and Font size, and Reset Appearance. #201 adds Weight, Line height
  and Note width to Text, and the group Paragraphs and lists, with Paragraph spacing, First line indent and List item
  spacing. #202 adds Font to Text, above Weight. #704 adds the group Between notes, with Note spacing, Divider opacity
  and Divider width. #706 adds the group Note date, with Show, Opacity, Size and Space below, and #832 its row Format, below Show.
  Phase 4.3's provider keys and prompts become further pages of this panel; until then it shows Appearance alone, with
  no way to change page.
- **Which row is which control.** Mode and Show are segmented controls. Font is one of System and EB Garamond on every
  host (#951): where the host names no font of its own, System is offered and drawn as Inter ("The platform's font").
  The two fit beside the label in the panel's 320, and on an iPhone 375 wide, since a segment is only as wide as its own
  words need: EB Garamond's is 97 under a mouse and 110 with a finger, and System's keeps 72 and 84 (#709,
  `docs/design/components.md`, "The segmented control"). Weight is one too, shown while the chosen font has all three
  weights. Format is a menu row (#832) of the seven formats, each written as today's date in the person's time zone,
  which the app hands the pane and which follows a change of the zone and, with the next event or frame, of the day. An
  open menu keeps the items and the check mark it opened with until it closes. The menu's last item is Custom ("The
  custom format", below). Space below is a segmented control of 0 to 3. Every other row is a slider. Note width is not
  shown where the primary pointer is a finger, and Margin only there. Format, Opacity, Size and Space below show only
  while Show is not None.
- **The custom format** (#707, `custom_note_date_format.rs`). The row Format reads "Custom" for a stored pattern none of
  the seven has, and once Custom is chosen, which stores nothing. Below the row are then a text field, "Custom format",
  holding the pattern in use, so it starts from the format before; today's date in that pattern, in the person's time
  zone; and a key to the ten codes, each with what it writes today, and to words in single quotes.
  - Each edit that reads is stored as `note_date_format` at once. One that does not read stores nothing: the field is
    marked with the reason, such as "Q is not a code.", which stands in the example's place until the text reads.
  - The field's text is the interface model's while the pane is open, since a remote change ends it too. It ends once
    the stored pattern becomes another one than the text, as from another device, once a format of the menu is chosen and
    with Reset Appearance; the row and the field then follow the stored pattern, and an ended text does not come back
    when that pattern returns.
  - Escape in the field puts a text that does not read back to the pattern in use, and closes the pane when the text
    reads. Return does nothing.
- **A slider's words.** The text size, the note width and the margin in pixels, such as "13" and "544"; the line height as a
  factor, such as "1.53"; the spacings in lines, such as "0.3"; the first line indent in widths of 0, such as "1.5";
  the note spacing as a percentage; the opacities from 0 to 1, such as "0.6"; the divider width and the date's size as
  percentages.
- **A slider's step** is 1 pixel for the text size and the margin and 10 for the note width, 0.01 for the line height, 0.1 of a line
  for the spacings, half a width of 0 for the first line indent, 5% for the note spacing and the divider width, 0.1 for
  the opacities of the divider and the note date, and 1% for the note date's size.
- **It shows and writes the library's values**, whatever the current notebook holds, since no interface sets a
  notebook's yet. A row follows the library's value as it changes, from a remote change too.
- **On the iPhone it lies in a sheet of the platform's** (#973, `docs/design/platform-sheet.md`), 300 pixels tall and
  with that about as tall as the keyboard, so the notebook above it shows each change as the person makes it.
  - Over it, 10 pixels from the sheet's top and trailing edges, floats a tick, a floating control described as the
    button "Done". It has a hairline, which the controls over the sidebars' feet do without
    (`docs/design/components.md`, "A floating control"). The page scrolls over the whole sheet, so its
    rows show up to the sheet's top edge, under the tick. This is the owner's choice over a strip that rows end at, and
    a press on the tick is the tick's alone.
  - The page starts with room as tall as the panel's header, so that scrolled to its top no row lies under the tick. In
    that room, on the tick's line and level with the labels, lies the title "Appearance" (`panel_title`), in the type of
    the panel's title and described as a heading. It scrolls with the settings. A pull down from their top moves the
    sheet, and the title with it.
  - It draws no paper. The background is the platform's (`docs/design/platform-sheet.md`), glass from iOS 26 on, over
    which the labels and values are in the kit's ink and the sliders, segmented controls and the field have the kit's
    fills.
  - The tick, Escape and a drag down that finds the page at its top close it. With the keyboard up for the custom
    format's field, `UIKit` takes a first drag down to put the keyboard away, and the next closes the pane.
  - The page behind it can only be scrolled (`PageBehindSheet::OnlyScrolls`): a press there edits, selects, opens and
    closes nothing, and leaves the focus in the pane, so the keyboard stays down. While the custom format's field has
    the keyboard, `UIKit` dims the page and it can't be scrolled either. The strip takes no pan, as while any settings
    pane or dialog shows, and a pull of the notebook past its end makes no new note.
  - The notebook view keeps room for the sheet below its last note (`docs/design/scroll-view.md`), so the end of the
    notebook can be read above it.
  - The place kept as a setting changes the layout is the caret's block only where the caret shows above the sheet. A
    caret hidden under it is out of sight, so the viewport anchor's block is kept then ("What a saved note height is
    keyed by").
  - The kit's `sheet` picks it by the host's abilities (`docs/design/native-views.md`), so a host without sheets shows
    the kit's panel. So does the iPhone where a script or a scenario asks for it.

**In the interface model**: whether the settings pane is open, and the text in the custom format's field, none until
Custom is chosen or a text is typed there. The actions:

| Action | Name | Keys | What applying it does |
|---|---|---|---|
| `ToggleSettingsPane` | "appearance" | Cmd+, / Ctrl+, | Opens the pane, or closes it when open; opening ends an open composition, brings back hidden chrome and puts a dragged list item back. The Mac's "Appearance…" and the info sidebar's button name it |
| `CloseSettingsPane` | none | | Closes it. Sent when the panel closes |
| `EditCustomNoteDateFormat(text)` | none | | Puts the text in the custom format's field, or ends it with none. Closing the pane ends it too |
| `SetSetting { setting, value, settled }` | none | | Gives back a change to the library's value |
| `ResetAppearance` | none | | Gives back the reset, after the dialog's confirmation |
| `ChangeTextSize(change)` | as now | as now | "How a change flows" |

No action gives a notebook a value it does not hold or keeps a setting on this device: no interface does, and
scripts send no actions (ADR 0014). `SettingChange` still holds a notebook holder, `Clear` and `KeepOnThisDevice`, on purpose: they are the
model the spec asks for, reached today by `notebook-settings`' own tests and by the scene lines that store rows, and
the interface for them, when it comes, adds its actions and nothing beneath them.

- **The button** is one of the info sidebar controls, labelled "Appearance", with a finger and with a mouse
  (`docs/design/sidebars.md`, "The info sidebar controls").
- **While it shows** the chrome does not hide, no caret is drawn, and the toolbar is gone; they come back as it
  closes. The model keeps whether the toolbar shows and answers that it is hidden meanwhile, so it comes back over the
  same selection.
- **Keys while it shows.** The panel and the sheet keep every key, so `NotebookApp` turns a key for an action that
  applies over the pane, its own key and the text size keys, into the choice of the menu bar's item of that name, as the
  Mac sends it (`NamedAction::applies_over_the_settings_pane`). While a dialog asks, the pane's own among them, the
  pane's key and menu item do nothing. While the menu of a row is open, such as Format's, they close the menu and the
  pane together, whichever way the menu was opened, and the focus goes back to the notebook view, as when the pane
  closes alone (#832).
- **Its scroller** on a host that owns its scrollers lies wholly inside the notebook's and clear of the note list's
  under a mouse, and in the iPhone's sheet spans the sheet area, as the scripts
  `settings-pane-scroller-lies-clear-of-the-sidebars-on-macos` and
  `settings-pane-opens-from-the-info-sidebar-with-a-finger` show.
- **Focus.** The notebook view's focus is `false` meanwhile, and typing into a field of the pane is not the model's
  `Type`.
- **Escape** reaches the pane before it is an action, as it reaches a dialog (`docs/design/sidebars.md`, "The order of
  Escape", step 1): an open menu takes it first, and so does the custom format's field while its text does not read, and
  the pane closes on the next.
- **On a host that owns its scrollers**, the notebook still scrolls under the panel, as it does under a dialog
  (`docs/open-questions/0004-scrolling-behind-a-dialog.md`), which is what the floating panel wants.

## The note date

The note date (`GLOSSARY.md`) is drawn above a note's first block when `note_date_shown` is not `none` (#706).

- **Its words** are the note's written day, or for a note with none the day it was made, or the day of
  its modified time, in the format in effect, in English, counted in the person's time zone ("Dates"). The written day
  is a day already and is never moved by a zone.
- **Its layout.** One line, at the text column's leading edge, in the font, weight and ink of body text at
  `note_date_opacity` / 10000 of the ink's opacity. Its size and its line height are body text's at 0 and a large
  heading's at 10000, each moved evenly by `note_date_size` and rounded, so its line height moves with its size in a
  heading's proportion. Below it lie `note_date_space_below` lines of body text. Words that do not fit are cut with an
  ellipsis; it never wraps.
- **Its height** is part of the note view, above the note's first block and below the top margin: the glossary's
  **Note height** holds it. Since it is one line, its words never change the height: only whether it shows, its size
  and the space below do, and those enter what a saved note height is keyed by. An estimated note height adds it
  exactly. Edited following an edit, or Written following a written day set in the info sidebar, draws only.
- **It is not text, but it can be selected** ("The note date in a selection"). It is laid out by `notebook-drawing` from
  the note's dates and the settings, as a margin is, and holds no text position: the caret never enters it, arrow keys
  pass it by, and no edit, Cut or Delete changes it. A plain click on its words, with either button or a finger, moves no
  caret, selects nothing and raises no keyboard; a tap on them only hides a showing toolbar, as a finger's press
  anywhere off the text does. A click beside them on its
  line, or on the space below, goes to the note's first line. The words are not bare paper.
- **A new note** shows its date at once.

### The note date in a selection

A selection lies between two **selection ends**, its anchor and its head, and an end is one of two: a text position,
or **the start of a note's date**, which lies after every text position of the note before and before every text
position of its own note. In `notebook-model` they are `SelectionEnd::Text(TextPosition)` and
`SelectionEnd::NoteDateStart(BlockId)`, which names the date by its note's first block, so that an end reads as a text
position without asking the notebook which block that is. A caret is still one text position. The shell notes the notes
of such ends before a remote change, and moves each to its note's first block after it by an action,
`MoveNoteDateEnds`; a date selected alone stays alone. A drag that selects from a note date, or a finger's hold on one,
ends when a remote change puts another block first in its note, or deletes the block under the date or leaves it no
longer loaded. After such a drag the toolbar still waits for the primary button's release, on every host
(`docs/design/toolbar.md`, "When it shows with a mouse").

- **A note date is selected** when the selection holds the start of its note's date and the place just after it, the
  first text position of its note. So a selection that runs from one note into the next, by a drag, by the keys or by
  Select All, holds the date between them, and the date's words are drawn over the selection's fill. Select All starts
  at its note's own date when that shows, but in a note with no text it leaves a caret, so that typing goes on.
- **A selection of the date alone** runs from the start of its date to its note's first text position. A double-click
  on the date gives it, as does a press on the date and a drag of more than 4 pixels; until then the press is a click,
  which does nothing. A drag that starts on the date and goes down keeps the start of the date as its anchor; one that
  goes up keeps the note's first text position, so the date is held either way. With a finger, a hold of half a second
  on the date gives it, and the toolbar offers Copy alone. With a pointer the toolbar has no Copy, so none shows.
  A press that selects on a date, and a drag from one, give the notebook view the focus.
- **Its text.** Every edit, the undo history, and the platform's text input see a selection as a `TextSelection`, two
  text positions, in which the start of a note's date reads as its note's first text position (ADR 0007). Typing, Cut,
  Delete and a paste over a selection that runs over a date act on the text alone. With the date alone selected there is
  no text and yet no caret, and they do nothing, as formats, kinds and indents do. An arrow key goes on from its note's
  first text position.
- **Copies.** Plain text and Markdown copies hold each selected date's words on a line of its own above its note's
  first copied block; in Markdown it is a paragraph of its own. The app's own clipboard format does not carry it, so a
  paste into Notebook leaves it out: a copy of the date alone carries a fragment with no text, whose paste changes
  nothing. Paste and Match Style reads text, so a copy that holds a date also carries its plain text without the dates,
  as `com.maoniva.notebook.text-without-note-dates`, which that paste wants first. Copy as Markdown writes plain text
  alone, dates and all, so a paste of it into Notebook puts them in as text, as it does Markdown's marks.
- **When the date stops showing**, by a setting or a remote change, a selection end at the start of a date is read
  as its note's first text position by the shell's one reader of the selection, `selection()`. Nothing changes the
  selection then: the model changes only when an action is applied (ADR 0014), and the next action, whatever it is,
  first makes such an end a text position.

## Dates

Every date the app shows is the day and hour it was where the person is (#705). The host gives the time zone in
`Preferences::time_zone` and gives it again when it changes ("What the host contract gains").

- **Where.** The note list, the info sidebar's dates, Note Actions' Created and Edited, the calendar's today, and the
  day shown for a note with no written day, and the note date. There is one way of writing a
  date, in `notebook-model`, at layer 0, as pure functions of a time, the time of now and a time zone, and of a
  pattern for the note date, so that `notebook-drawing` and both sidebars reach it; how a sidebar
  chooses between relative and full dates stays in the sidebar. The zone the date functions take is a value of
  `notebook-model`, `TimeZone`: the offsets from UTC and the times they change, in the model's own type, which finds
  the offset in effect at a time. The host gives the zone in `Preferences::time_zone` as a value of `host-contract`'s
  own, `TimeZoneOffsets`: the offsets from UTC and the times they change from 1970 to 2100, from the platform's own
  zone data. It holds a list, so `Preferences` is `Clone` and not `Copy`. `notebook-app`, the one crate that reaches
  both, holds the one conversion and builds `TimeZone` from it, so `host-contract`, a kit crate, stays clear of every
  `notebook-` crate (`docs/architecture.md`, rule 2) and depends on `geometry` and `drawing` alone. A kit crate at
  layer 0 holding one zone type for both was weighed and not chosen: it would be a crate for one value, and the
  model's type would then carry the host's shape. No time zone database is read in `notebook-model`.
- **The stored note order is unchanged.** A note with no written day is still placed by its created day in UTC
  (`docs/design/storage.md`, "The note order"), so no row of a library file moves, and the row of `docs/not-yet.md`
  for the written order's day stays. A written day a person set is a day, not a time, and reads the same in every
  zone.
- **A custom pattern** (#707) is read by Unicode's rules for the codes it offers: the spec's `EEEE`, `EEE`, `d`,
  `MMMM`, `MMM`, `M`, `yy` and `yyyy`, and `MM` and `dd` ("The settings"). Words go in single quotes, as `'on' MMMM
  d`, and two single quotes are one. Any character but a letter, a single quote or a line break stands for itself.
  Outside quotes a run of the same letter is read whole, and reads as a code only when the whole run is one of the
  ten, so `MMMMM`, `EE`, `y`, `yyy` and `ddd` do not read. Any other letter outside quotes, ASCII or not, a quote left
  open, a line break, in quotes or outside, which would put the note date on two lines, or nothing but white space, in
  quotes or outside, which would show no date, makes the pattern one that
  does not read: it changes nothing, marks the field with the reason, and a stored one reads as the default pattern.
  `DatePattern::read` in `notebook-model` is the one reader: it gives the pattern, which writes a day by `words`, or
  the `DatePatternProblem` that says why there is none. `notebook-settings` reads a stored pattern through it, and the
  settings in effect hold the pattern read, which writes the note date.

## The platform's font

"System" in the Font row, the default, is Apple's San Francisco, read from the device's own files (#709;
`docs/research/macos-window-edge-and-system-font.md`). The app's own labels are in it too (#951). Inter, which the
earlier versions offered and had as their default, stays in the program as System's stand-in where the host names no
font, and as the fallback behind both fonts. A library or a remote change that names `inter` reads as System, as any
name the setting does not know reads as its default, and the stored value is left as it is.

- **The host names the files**, the upright and the italic, by their known paths, and the program hands them to the app
  beside the emoji font (`ProgramPlaces::system_font_files`), not in `HostState`: like the emoji font they are part of
  what saved note heights are keyed by, which the app needs before the host starts it (`docs/design/host-contract.md`,
  "The platform's own font"). There are none where the platform has no such font, as on Linux. Nothing scans the
  system's fonts (ADR 0005).
- **Read when first asked for.** `text-layout` maps the two files into memory and registers them with its collection the first
  time a paragraph asks for the system font, as EB Garamond's compiled-in bytes are given when first asked for, so an
  app on Linux reads no file. The labels and the notes are laid out with a `Fonts` each, and each maps the files once.
  The stack is the font, then Inter, then the emoji font, so a
  character it lacks is drawn and not a box. They are registered under a name of our own, whatever the files call
  themselves, and opened once. When either cannot be opened or holds no font, the text is Inter.
- **To the renderer.** A glyph run already carries its font's bytes and its variation coordinates
  (`drawing::GlyphRun`). `drawing-skia` makes a typeface from the bytes as it does for Inter and EB Garamond: through
  Core Text on the Mac and the iPhone, through FreeType on Linux and in the tests.
- **Weight and optical size.** Both files are variable fonts, with a weight axis from 1 to 1000 and an optical size
  axis. `text-layout` sets the weight from the settings and the optical size from the paragraph's font size in
  pixels, kept within the axis, as Core Text sets it from the point size. Inter's optical size stays as it is today
  (`docs/not-yet.md`).
- **Where the host names no file**, as on Linux, System is still offered in the Font row and is laid out and drawn
  as Inter. The test host stands another bundled font in for it, so a script shows System differ from Inter.
- **Seen beside a text view of Apple's** on the Mac and in the simulator (#709;
  `docs/research/macos-window-edge-and-system-font.md`, "San Francisco beside a text view of Apple's"). A note of
  every format and heading breaks its lines where `NSTextView` and `UITextView` break the same text, and its glyphs
  stand within 0.05 pixels of theirs, at 13 and 17 pixels. Core Text adds no spacing from the fonts' `trak` tables to
  San Francisco, so `text-layout` adds none either.
- **EB Garamond** is bundled as a subset to what the bundled Inter covers, Latin and Latin Extended, upright and
  italic, in `assets/fonts/` with `EBGaramond-OFL.txt` beside it, by the owner's ruling of 23 November 2026 (#202).
  The two files are 272,492 and 214,200 bytes, 486,692 together, where the whole files are 1,605,644. They are
  `google/fonts`' version 1.003, cut by fontTools 4.69.1's `pyftsubset` to the 945 characters of the two Latin files of
  Inter, `--unicodes-file` holding those and every other option at its default, which keeps the weight axis, the
  kerning and the ligatures. The upright has 898 of the characters and the italic 814; the rest, most of them phonetic
  letters, and in the italic ² and ³ and ¹ too, are drawn in Inter.
- **A font is part of a paragraph's style**: `ParagraphStyle` gains a family beside its weight. It is not a property
  of `Fonts` as a whole, because the labels stay in the platform's font when the notes are in EB Garamond.

## What a saved note height is keyed by

A saved note height is keyed by its text layout environment: today `layout_environments`' `text_width`, `text_size`
and an 8 byte `layout_fingerprint` that `text-layout` makes from the layout library, the layout rules and the fonts.

- **What enters it.** The font, the weight, the line height, the block spacing, the list item spacing and the
  first line indent, and of the note date whether it shows, its size and its space below. The text width and the text
  size already do. So does the room beside the text where it is narrower than 24, since a wide list number then moves its
  item (`TextLayoutEnvironment::fingerprint`), which leaves the heights saved at the default side margin valid. Not the note spacing, the separator's opacity and width, the note date's words, format and opacity,
  or the mode, since none changes a note height. Margins are not part of a note height.
- **They enter the fingerprint**, and `layout_environments` keeps its columns. `notebook-drawing` mixes the values in
  effect into `text-layout`'s 8 bytes, in a fixed order, to make the 8 bytes storage is given. Storage only ever
  compares them. Nothing reads an environment's font or spacing on its own, and columns would make the table again
  now and for the next such setting.
- **At their defaults the mixing leaves the 8 bytes as they are**, so these settings alone cost a library none of
  its saved note heights. EB Garamond among the bundled fonts does change them, once: at the first launch of 4.1 the
  notes not laid out take estimated heights, as after any change of a bundled font.
- **The fonts' part** covers both bundled families whichever is chosen, so a choice of font changes the fingerprint by
  the choice alone; hashing EB Garamond's bytes does not move the cold open (`docs/speed-measurements.md`), so that part is
  worked out at launch. For System, the identity of the files the host names, their length and their first 4096 bytes as for the
  emoji font, is mixed in, read only once System is in effect, since an update of the system can change the font.
  A library last opened in Inter so takes estimated heights at its first launch in San Francisco, and opens at the
  viewport anchor it was left at (`a-library-opened-in-another-system-font-keeps-the-place`).
- **The glossary's text layout environment** names each of them (`GLOSSARY.md`, "Text layout environment").
- **A change of any of them lays out anew**, by the path a change of text size takes today: every paragraph layout is
  dropped and built again, and the place kept is the caret's block when the caret is in the viewport and the viewport
  anchor's otherwise. A slider's drag lays out at most once a frame.
- **Four environments are still kept.** A person trying a slider makes many in a row and keeps saved heights only of
  the four looks used last (`docs/open-questions/0022-saved-note-heights-when-notebooks-have-their-own-look.md`).
- **Speed.** A budget for a change of one layout setting on the large generated library, set from three runs, in
  `xtask/src/speed_budgets.rs` with its runs in `docs/speed-measurements.md` (#201), and one for a finger's drag of a
  slider in the iPhone's sheet (#973), measured with the processor kept busy between the moves (#319).

## What the host contract gains

| Added | What it is | Each host |
|---|---|---|
| `HostAbilities::settings_platform: &'static str` | The name this host's each-platform settings travel under (#196), which `notebook-app` makes a `SettingsPlatform` of, since `host-contract` depends on no crate of the settings | `macos`, `ios`, `linux`; the test host whichever a script's `host` line names |
| `SystemFontFiles`, handed to the app by the program as `EmojiFont` is | The upright and italic files of the platform's own font (#709) | macOS: `SFNS.ttf` and `SFNSItalic.ttf`. iOS: `SFUI.ttf` and `SFUIItalic.ttf`. Linux: none |
| `Preferences::time_zone: TimeZoneOffsets` | What the app needs to turn a time into the person's local day and hour: a type of `host-contract`'s own holding the offsets from UTC and the times they change from 1970 to 2100, sent again when it changes, from which `notebook-app` builds `notebook-model`'s `TimeZone` (#705) | The platform's zone; the test host's is set by a script |
| `HostRequest::SetAppearance(AppearanceAsked)` | Draw what the platform draws itself in this mode: the keyboard, the edit menu, the title bar, a scroller (#199) | macOS: the window's appearance. iOS: the window's interface style. Linux: winit's theme. The Apple hosts set none where the platform's own is asked for (`docs/design/host-contract.md`, "The appearance the platform draws in") |

- **The settings platform is data, not a platform check** (ADR 0006). Shared code never compares it with a literal and
  never branches on it: it is the key a value is stored and sent under, as a device id is. A later platform names
  itself with no change to shared code.
- **The app sends `SetAppearance`** at launch and whenever the mode in effect changes. Under System it asks for the
  platform's own, so that an Apple host leaves the window following the platform; under Light and Dark it asks for that
  one whatever the platform's is, so that the platform's change leaves the window as it is. What the Linux host does is
  in `docs/design/host-contract.md`, "The appearance the platform draws in".
- **The Mac's "Appearance…"** joins the app menu with Cmd+, and names `ToggleSettingsPane`, as the menu bar's other
  items name theirs. The menu bar's description gains an item in the app menu.
- **The light haptic** of a slider is the existing `PlayHaptic` service with the haptic `Caught`, asked only where `HostAbilities::haptics`
  says the host has it.

## Scripts

`docs/design/scripts.md` gains these with the tickets that need them. No step sends an action (ADR 0014), so ADR 0014
stands with no new record: a script changes a setting through the keys and, from #199, the pane's views, by the
pointer, finger and key steps it has; it gives what no interface sets as scene lines that write rows into a device's
library file before launch, as a library's notes are given today; and on another device a value changes mid-run by a
remote change, synced from a device whose library file held it.

The scene lines store their rows by calling `Settings::change`, the same change the app makes, at the time they give,
and write what it says, so the runner holds no rule of the lookup or of keeping a setting. They are read in order, so
`setting <name> kept on this device` copies the values the `setting` lines before it stored, and the lines after it
write device values. A time is written `<yyyy-mm-dd> <hh:mm:ss>`, in UTC, as `launched at` is,
or `<yyyy-mm-dd> <hh:mm:ss.mmm>` with milliseconds; an expectation always writes the milliseconds, as `expect note
<n> modified at` does, since a stored `changed` may be one millisecond after the one it replaces ("Tables"). Text is
always quoted, here and in every expectation, and a cleared value is the bare word `cleared`, so `"none"` of
`note_date_shown` and a cleared value never meet.

**In a scene of several devices**, each `setting` line names its device with the device prefix, as a step does
there, `on <device>: setting ...`, and writes only that device's file; in a scene of one device it has no prefix.
The device prefix of these scene lines is in `docs/design/scripts.md` and the runner since #195, and #196's scripts use
it. The devices start synced as `devices` says, each having pulled the library; only then are each device's setting
lines stored, every device's after that set-up sync, and their rows are left queued, unpushed, until the script's
first `sync`. So neither device has seen the other's row when they merge, no row is given a time after a row it never
replaced, and the later `changed at` wins whichever device syncs first. With `devices ... apart`, which syncs nothing
before launch, the rows are likewise stored before launch and left queued.

The three `setting` rows below take the device prefix after `devices` and none otherwise.

| Line or step | Meaning |
|---|---|
| `host of <name> <host>`, `app area of <name> <w> by <h>` | Scene lines after `devices`: that device reports another host, or has another app area, than the scene's |
| `time zone <zone>` | The test host's time zone, a scene line and a step; in a scene of several devices, every device's |
| `[on <device>:] setting <name> <value> [changed at <time>]` | A scene line: the library's value, a number or text in quotes, or `cleared`; a synced value at the time given, with or without milliseconds, the launch time when none is, or a device value for a setting on this device alone |
| `[on <device>:] setting <name> of notebook "<notebook>" <value> [changed at <time>]` | A scene line: a notebook's synced value, or `cleared`, at a time with or without milliseconds |
| `[on <device>:] setting <name> kept on this device` | A scene line: the flag, by `SettingChange::KeepOnThisDevice`, over the values the lines before it stored |
| `expect setting <name> <value>` | The value in effect in the current notebook |
| `expect library setting <name> <value>` | The library's own value, `cleared` when it holds none |
| `expect synced settings <holder>: <name> [on <platform>] <value> at <time>, ...` | The rows of `synced_settings` for the holder, `library` or `notebook "<name>"`, as stored, a cleared value written `cleared`, each time with milliseconds; `expect no synced settings <holder>` when it holds none |
| `expect appearance asked <light, dark or platform's>` | The last `SetAppearance` the app sent |

- A view of the pane is found by its role and label, with `slider` joining the roles' words; a slider is dragged by
  the existing pointer steps and read by `expect`.
- `ControlsApp` gains the pages `overlay`, `panel` and `form`, the last with a slider.
- Where what is drawn again matters, scripts say it: a slider moving draws itself and what it changes, and the sheet
  following a finger draws nothing again.

## Testing

By the spec's testing decisions, through the highest seam that shows each:

- **`notebook-settings`**: the lookup, each change's writes, a change not settled, and the reading into range, as
  literals.
- **`notebook-drawing`**: the typography at the defaults equal to today's at every text size from 10 to 32, and at
  each end of each range.
- **Storage**, on real files: the step from version 15 with a saved text size and with none; each kind of write
  queuing its holder; a notebook's values gone with it; an unknown name and another platform's row kept through a
  save.
- **Payloads and the merge**: the literal above, generated lists that round-trip byte for byte, a notebook written as
  format `01` and as `03`, and the generated tests of the merge rule.
- **Scripts**: each setting changed, with block tops, line heights, margins and colours as literals and the viewport
  anchor's block unmoved; every setting at its default laid out as before this phase; the note date's place, its
  selection and its copies; the time zone a fixed one, with a case on each side of midnight in UTC.
- **The multi-device harness**: a font, a spacing and a note date set on A drawn on B; a weight stored on an iOS
  device leaving a macOS device's alone and reaching a second iOS device; a text size and a mode never leaving a
  device; one value stored on two devices at different times, the later winning whichever syncs first; a kept
  setting on B staying while A's value arrives; a record from a build that knows a setting this one does not, kept and
  pushed back whole, below the harness (the table below).
- **`livetree task speed`** and **`livetree task end-to-end`**, as the spec says. The Mac and the simulator run the
  scripts when the Mac is free.

### Where #195's and #196's criteria are checked

Scripts send no actions, so what only an action no interface sends could show is checked a seam lower. #195 and #196
each carry a comment pointing here, and this table wins over their criteria:

| Criterion | Where it is checked |
|---|---|
| #195: keeping a setting shows its value unchanged; lifting the flag shows the synced value | `notebook-settings`' tests for both; a script waits for the interface that keeps and lifts |
| #195: the library's text size changed while the current notebook holds its own draws nothing again | `notebook-settings`' tests for the lookup, and a script in #199, whose pane changes the library's value |
| #195: setting and clearing a holder's value | `notebook-settings`' and storage's tests; scripts store both by scene lines, and Reset Appearance clears from #199 |
| #196: the later of two values wins, whichever syncs first | The harness, with values stored on each device at different times by scene lines |
| #196: a kept setting on B, A's value arriving, and lifting the flag | The harness for the arrival; lifting, as above, in `notebook-settings`' tests |
| #196: a weight, whose reach is each platform | The harness, with the weight stored on one iOS device by a scene line, reaching a second iOS device and leaving a macOS device's alone |
| #196: a record holding a name this build does not know, kept and pushed back whole | Storage's and `notebook-merge`'s tests and the payload's round trip, since no scene line can name a setting this build does not declare |
| #196: B laid out anew at a value A's change brought to it | `a-setting-from-another-device-lays-out-anew-and-keeps-the-anchor` (#201), with the line height, the first settings that travel and change the layout being #201's. The text size's reach is this device, also a notebook's, so none ever arrives |

### Where each story of the spec is checked

By scripts on the test host, named here by one or two of those that show it; `livetree task end-to-end` also opens the
pane in the real program on Linux, drags a slider and finds its value kept after a relaunch.

| Story | Scripts |
|---|---|
| 1, opening it | `settings-pane-opens-from-the-macs-application-menu`, `settings-pane-opens-and-closes-by-its-key` |
| 2, the iPhone's button | `settings-pane-opens-from-the-info-sidebar-with-a-finger` |
| 3, the notebook in view and scrolling | `settings-pane-lets-the-notebook-scroll-behind-it`, `panel-floats-at-the-top-right-of-a-wide-room` |
| 4, closing it | `settings-pane-opens-and-closes-by-its-key`, `settings-pane-in-the-iphone-s-sheet-leaves-the-notebook-only-its-scrolling` |
| 5 and 6, the preview at the foot | Replaced by the person's own notebook above the iPhone's sheet (#940, story 7): `settings-pane-in-the-iphone-s-sheet-leaves-the-notebook-only-its-scrolling`, `settings-pane-in-the-iphone-s-sheet-keeps-the-place-in-view-while-sizes-change` |
| 7, the notebook follows a slider | `settings-pane-font-size-and-its-keys-follow-each-other`, `settings-changed-in-the-middle-of-a-notebook-keep-the-anchor` |
| 8, one slider put back | `slider-put-at-its-default-by-a-double-click`, `slider-put-at-its-default-by-a-double-tap`, `slider-caught-at-its-default-plays-one-haptic` |
| 9, scrolling past sliders | `slider-passes-a-finger-s-upward-drag-to-the-scroll-view` |
| 10, the keyboard | `settings-pane-every-setting-reached-and-changed-by-the-keyboard` |
| 11, Light, Dark or the system's | `settings-pane-mode-draws-in-its-appearance-under-a-light-platform` |
| 12, font and weight | `eb-garamond-draws-the-notes-and-leaves-the-toolbar-and-the-note-list-in-the-systems-font`, `system-font-is-opened-once`, `labels-are-in-the-systems-font`, `inter-stored-by-an-earlier-version-is-system`, `weight-light-semilight-and-regular` |
| 13, font size and line height | `settings-pane-font-size-and-its-keys-follow-each-other`, `line-height-at-its-ends-and-between` |
| 14, note width | `note-width-at-its-ends-and-between` |
| 15, paragraphs and lists | `paragraph-spacing-at-its-ends-and-between`, `first-line-indent-at-its-ends-and-between`, `list-item-spacing-at-its-ends-and-between` |
| 16, note spacing | `note-spacing-at-its-ends-and-between` |
| 17, the divider | `note-separator-opacity-and-width-at-their-ends` |
| 18, the note date | `note-date-chosen-in-the-settings-pane-lies-above-the-first-block`, `note-date-follows-an-edit-and-a-written-day` |
| 19, how it reads | `settings-pane-format-row-chooses-the-note-dates-format`, `settings-pane-custom-format-typed-in-its-field` |
| 20, its strength, size and room below | `note-date-chosen-in-the-settings-pane-lies-above-the-first-block` |
| 21, selecting and copying it | `note-date-between-two-notes-is-selected-and-copied`, `note-date-selected-alone-takes-no-edit` |
| 22, the day it was here | `dates-read-in-a-time-zone-west-of-utc`, `note-date-in-the-time-zone` |
| 23, Reset Appearance | `settings-pane-reset-asks-first-and-clears-every-setting` |
| 24, each reach | `a-font-a-spacing-and-a-note-date-chosen-on-one-device-are-drawn-on-the-other`, `a-weight-chosen-on-an-iphone-is-drawn-on-another-and-not-on-the-mac`, `a-font-size-chosen-on-one-device-leaves-the-others-text-as-it-was`, `settings-pane-changes-stay-on-their-device` |
| 25, a notebook's own value | `a-setting-reaches-the-other-device-with-no-relaunch`, `switch-to-a-notebook-of-another-line-height-and-width-lays-out-at-them` |
| 26, Phase 4.3's pages | for its settings of text, `notebook-sync`'s test `a_new_setting_of_text_is_stored_synced_and_read_back_on_a_device_of_another_platform`; a further page is shown by reading the code ("What Phase 4.3 builds on"), and its check comes with the first one |

## What Phase 4.3 builds on

- **A setting of text.** `Setting::library_text_for_every_device` declares a setting any text is in the range of, such
  as a prompt, held by the library alone, with the reach every device. `Settings::change` writes it and
  `Settings::value_in_effect` reads it, with no new table, column, record or payload. `notebook-sync`'s test
  `a_new_setting_of_text_is_stored_synced_and_read_back_on_a_device_of_another_platform` declares one and shows it.
  Reset Appearance clears only `APPEARANCE_SETTINGS`, so it leaves such a setting alone.
- **A page.** The settings pane's body is one view of the kit's panel, and `appearance_page` is a function that makes
  one from the pane's props. A further page is a function beside it, shown in its place while a value of the interface
  model names it, as `shown_when` shows a row. Which page is open, the way to change it and a title that follows it come
  with the first page that needs them.

## What `docs/architecture.md` gains

- #195 adds `notebook-settings` and `notebook-settings-pane` to the crate table, the layer picture and `layers.toml`.
- #705 widens `notebook-model`'s row by the date words and the time zone ("Dates"). The `host-contract` row stays as
  it is: `TimeZoneOffsets` is its own type, so it still depends on `geometry` and `drawing` and nothing else.
- #202 and #709 bring the `text-layout` row and the launch path in step: with System in effect at launch, the two
  files the host names are read beside the emoji font.

## Rows for `docs/not-yet.md`

Each is added by the ticket that leaves it out.

- The interface for a notebook's own settings, and for keeping a setting on this device (#195).
- Removing the entries of a setting no build knows any more (#196).
- EB Garamond's Greek, Cyrillic and the Vietnamese letters U+1EA0 to U+1EF1 (#202).
- Dates and the names of days and months in other languages, and the time of day in the note date (#707).
- Further pages of the settings pane, and a way to change page (#203).

What else the spec leaves out has its place already: Dynamic Type and reading the Linux desktop's dark mode in
`docs/not-yet.md`, and, being on no phase's plan, custom colours (#200), more fonts, a setting for the interface's own
type and the sync section under "After Phase 4" in `docs/roadmap.md`.

## Options weighed

- **A column for each setting**, in one row for the library and columns on `notebooks`. It reads well, but every new
  setting makes two tables again and needs a new payload format, a device on an older build could not keep what it
  does not know, and the spec asks that a notebook's value and the flag come later with no change to storage or
  records.
- **Numbers for names and for choices**, as storage's kinds are. Smaller by a few bytes a row, and every row and entry
  then needs a table to be read.
- **One table with a column saying whether a row syncs.** The queue's triggers and every read would then test it.
- **The server's copy wins**, as for a plain field. No time to store, and the earlier of two choices can win.
- **Amounts in pixels**, or as the slider's place. A pixel set on a Mac at 13 is wrong on an iPhone at 17, and a
  slider's place changes meaning when its range does.
- **Spacing as a share of the rounded line.** No one stored share of a line rounded to whole pixels gives today's
  space of 8 at every text size from 11 to 24, so the defaults would move blocks by a pixel at some sizes; scaling the
  17 pixel table and rounding once does not ("How an amount becomes pixels").
- **Saving every move of a slider.** Hundreds of rows and queued records for one drag, each a sync push.
- **The note date as a block of the note**, with text positions of its own. It would be text the platform asks about
  and edits could reach, its words would be stored and synced as content, and every rule that a note's first block is
  its first line would gain an exception.
- **The note date's selection as a flag beside the selection.** A drag from the date up into the note before and one
  down into its own note would need the flag to say which side the date lies, which is what an end says already.
- **The settings in effect in the interface model.** Every remote change of a setting and every switch of notebooks
  would have to become an action that copies values in.
- **A scrim behind the floating panel**, as behind a dialog. It dims the notebook the person is choosing by.
- **The platform as a number in the host contract's own enum, read by shared code.** It is a platform check by another
  name, and a new platform would change shared code.

## What 4.1 builds from this

| Ticket | Its subject | What it takes from this note |
|---|---|---|
| #702 | This note, in line with the spec | All of it, the glossary's words and the open question |
| #195 | The model of settings, with the text size as its first setting | "The settings", "The crate", "Looking a value up", "Tables", "How a change flows", "How the settings reach the views", the scene lines that store a value with their device prefix `on <device>:`, added to `docs/design/scripts.md`, and the expectations that read one, "Where #195's and #196's criteria are checked" |
| #196 | Settings sync by their reach | "Records", "The merge rule", `settings_platform`, the scene lines for a device's host, and scripts of several devices using `changed at` and the device prefix, "Where #195's and #196's criteria are checked" |
| #720 | Overlays of several views | "An overlay of several views", the page `overlay` |
| #197 | The kit's panel | `panel`, the page `panel` |
| #198 | The kit's form and segmented control | `form`, `segmented_control`, the marked field, the page `form` |
| #703 | The kit's slider | `slider` |
| #199 | The Appearance panel, with Mode, Font size and Reset | "The settings pane", `SetAppearance`, the Mac's menu, Reset Appearance, and the script moved from #195: the library's text size changed while the current notebook holds its own draws nothing again |
| #201 | Line height, weight, spacings, indent and note width | "How an amount becomes pixels", "What a saved note height is keyed by", the budget |
| #704 | Note spacing and the divider | "How an amount becomes pixels", note spacing and the note separator |
| #202 | EB Garamond and the Font row | "The platform's font", EB Garamond and a paragraph's family |
| #709 | The system's font | "The platform's font", `SystemFontFiles` |
| #705 | Dates in the person's time zone | "Dates", `time_zone` |
| #706 | The note date | "The note date" |
| #832 | The row Format | "The settings pane", the seven formats, and the pane's key while a menu is open |
| #707 | How the note date reads | `note_date_format`, "Dates" for a custom pattern, "The settings pane", the custom format |
| #708 | Selecting and copying the note date | "The note date in a selection" |
| #710 | The appearance preview, taken out by #973 | |
| #973 | The settings pane in the iPhone's sheet | "The settings pane", on the iPhone |
| #203 | Closing checks | "Testing", end to end, the Mac and the iPhone, the rows for `docs/not-yet.md` |
