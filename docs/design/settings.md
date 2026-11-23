# Settings

How a setting is held, stored and synced by its reach; how its value belongs to the library or to one notebook; the
settings pane and its place in the interface kit, the interface model and the host contract; the Theme section, the
colours worked out from the two a person sets, and the second bundled font; and how scripts reach all of it. It is
the design note Phase 4.1's spec rests on (#185), written before any of its code.

The owner's decisions of 22 November 2026 govern it and are in the spec; this note does not repeat their reasons.
It settles what the spec lists under "Things this spec assumes", and says where it departs from an assumption.

The design is fresh (ADR 0001). The reading report "the Swift settings sheet" on #169 says how the Swift app
behaved, and `docs/research/appearance-settings-in-text-layout.md` (#180) what each setting costs in the text
layout. Where this note agrees with the Swift app, the reason given here is the reason.

**What this note assumes of Phases 2 and 3**, as specs #121 and #147 deliver them and `docs/design/storage.md` and
`docs/design/sync.md` describe them: the change queue and its queue rule; `ApplyRemoteChange` and the remote change;
payloads with a format in byte 0 and records held when their format is newer; `notebook-merge`; the multi-device
harness; the kit's text field, dialog, menu and header button; `KeyboardFocus`; the notes sidebar's header; and the
Mac's menu bar naming actions (#139). The first build ticket checks each against the code on `main` and corrects
this note where they differ, as #151 did for the sync note.

**No decision record.** Nothing here contradicts one. ADR 0006 is kept by two additions to the host contract ("What
the host contract gains"), ADR 0014 by settings changing only through an action, and ADR 0019 by the merge of
settings living in the engine.

## Words this note uses

`GLOSSARY.md` holds setting, reach, settings pane, theme, appearance mode and text width. These are for how the
code is built:

- **Holder**: what a setting's value belongs to, the library or one notebook.
- **Synced value**: a value in the tables that sync. **Device value**: a value in the table that does not.
- **Kept on this device**: said of a setting whose reach a device has narrowed to this device, by the flag of the
  spec.
- **Theme choices**: the values of the Theme settings in effect for the current notebook on this device, with each
  default filled in.
- **Settings platform**: the name a host gives for the platform its each-platform values travel under.

## What 4.1 adds

| Added | Where in this note |
|---|---|
| A crate for what a setting is and how its value is looked up | "The crate", "Looking a value up" |
| Three tables, and `saved_text_size` moved into one of them | "Tables" |
| A record for the library's settings, and a notebook's values in its own record | "Records" |
| One merge rule | "The merge rule" |
| A panel, a form, a choice, a stepper, a switch and a swatch in the interface kit | "What the interface kit gains" |
| A crate for the settings pane, a field of the interface model and five actions | "The settings pane" |
| Two facts and one request in the host contract | "What the host contract gains" |
| The Theme section's rules, and both themes' colours from an ink and a paper | "The Theme section", "Colours" |
| EB Garamond, and a font as part of a paragraph's style | "Fonts" |
| What a saved note height is keyed by | "The text layout environment" |
| Steps and expectations for scripts | "Scripts" |

## The settings

Every setting has a name, fixed forever, built from glossary terms. The name is what storage and a record hold.

| Name | Value | Default | Reach | A notebook may hold one |
|---|---|---|---|---|
| `appearance_mode` | text: `system`, `light`, `dark` | `system` | this device | no |
| `font` | text: `inter`, `eb_garamond` | `inter` | every device | yes |
| `font_weight` | a number: 300, 350, 400 | the host's `body_text_weight` | each platform | yes |
| `text_size` | a number of pixels, one of `TEXT_SIZES` | the host's `body_text_size` | this device | yes |
| `text_colour_light`, `background_colour_light`, `text_colour_dark`, `background_colour_dark` | a number, `0xRRGGBB` | `0x37342C` on `0xFFFEFC`; `0xEDE9DF` on `0x000000` | every device | yes |
| `line_spacing` | a number of hundredths: 80, 90, 100, 115, 130 | 100 | every device | yes |
| `paragraph_spacing` | a number of hundredths: 50, 100, 200, 300 | 100 | every device | yes |
| `first_line_indent` | a number: 0 off, 1 on | 0 | every device | yes |
| `text_width` | a number of pixels: 520, 640, 800 | 640 | every device | yes |

- **A value is a whole number or text**, and nothing else. A colour, a switch and a factor are numbers; a choice
  among named things is text, so that a row in a library file and an entry in a record read without a key to them.
- **A quantity is stored as the quantity, not as the number of its choice.** `line_spacing` holds 115 and not
  "Relaxed", as `saved_text_size` holds pixels today. Which values a person can choose is the app's rule, not
  storage's: a number the app no longer offers is read back and the app uses the nearest it offers, and a text it
  does not know reads as the default. Either way the stored value stays until the person changes it.
- **The default dark background is black**, as the spec says; today's `Theme::DARK` paper is 18, 18, 18.
- **A default that differs by platform comes from the host**, as the text size's does today ("What the host
  contract gains").
- **Phase 4.3's choices join this table** with the reach every device, held by the library: the provider, each
  provider's model, thinking, crop pages, preselect and the prompts (#187). They are numbers and text, so nothing
  below changes for them. A provider key is not a setting: it lives in the host's key store.

## The crate

`notebook-settings`, new, at layer 1 beside `notebook-editing`. It depends on `notebook-model` alone and is pure
values: no storage, no time of its own, no platform.

| Crate | Owns | Must not contain |
|---|---|---|
| `notebook-model` | The plain values storage, the merge and a record share: `SettingValue`, a synced entry, and the entries of one holder in their canonical order | Which settings exist |
| `notebook-settings` | Which settings exist, each with its name, reach, default and choices; the values a library file holds, the lookup, and what a change writes; the theme choices | Storage, drawing, the kit, a platform check |
| `notebook-settings-pane`, new, layer 4 | What the settings pane shows: its sections and rows, built from kit controls that name actions | Another part's state, where the pane lies |

The interface, as a starting point for the ticket that builds it; the split of what is behind it is the decision:

```rust
/// One setting the app knows: a constant of this crate.
pub struct Setting { /* name, reach, default, what values it offers, whether a notebook may hold one */ }
pub enum Reach { EveryDevice, EachPlatform, ThisDevice }
pub enum Holder { Library, Notebook(NotebookId) }

/// What the host says of the device: the settings platform and the defaults that differ by platform.
pub struct DeviceFacts { pub settings_platform: String, pub body_text_size: u16, pub body_text_weight: u16 }

/// Every value a library file holds, as read at launch.
impl Settings {
    pub fn from_stored(stored: StoredSettings, device: DeviceFacts) -> Self;
    /// The value in effect in a notebook: the notebook's, else the library's, else the default.
    pub fn value(&self, setting: &Setting, notebook: NotebookId) -> SettingValue;
    /// The library's own value, which the settings pane shows and writes.
    pub fn library_value(&self, setting: &Setting) -> SettingValue;
    /// Makes one change at a time passed in, and says what to write.
    pub fn change(&mut self, change: SettingChange, time: Time) -> SettingWrites;
    /// Takes in a holder's synced entries as storage wrote them from another device.
    pub fn take_remote(&mut self, holder: Holder, entries: SyncedSettings);
    pub fn theme_choices(&self, notebook: NotebookId) -> ThemeChoices;
}

pub enum SettingChange {
    Set { holder: Holder, setting: &'static Setting, value: SettingValue },
    Clear { holder: Holder, setting: &'static Setting },
    ResetTheme,
    KeepOnThisDevice { setting: &'static Setting, kept: bool },
}
```

It is deep in the sense of `mattpocock-skills:codebase-design`. A caller asks for a value in a notebook and makes
a change; the reach, the flag, the settings platform, which table a value lives in, cleared values, the time a
change is given and the nearest offered value all stay behind `value` and `change`. Its tests feed it stored rows
and changes and read values and writes as literals, and it is the one place a new setting is declared.

- **Why one crate declares every setting**, and not each feature its own. The spec says the app gives each setting
  a reach; one table of names in one file cannot hold two settings of one name, and 4.3 adds its rows there without
  touching storage, sync or the lookup.
- **Why not in `notebook-library`.** The open library is where a change lands ("How a change flows"), but the
  lookup is arithmetic with literals to test, and `notebook-merge` and the pane would otherwise depend on the whole
  open library to name a setting.
- **`ThemeChoices`** is a struct of typed fields, one for each Theme setting, which `notebook-app` turns into what
  `notebook-drawing` and the kit draw with. `notebook-drawing` and `interface-kit` do not depend on
  `notebook-settings`.

## Looking a value up

A device holds two sets of values. **Synced values** arrive from and go to other devices. **Device values** never
leave.

For a setting in a notebook on this device:

1. The setting **is on this device alone** when its reach is this device, or when it is kept on this device. Its
   value is then the notebook's device value, else the library's device value, else the default.
2. Otherwise its value is the notebook's synced value, else the library's synced value, else the default. For the
   reach each platform, "synced value" is the one under this device's settings platform; for every device it is the
   one under no platform.

- **Each setting by itself.** A notebook with a font of its own and no colours follows the library's colours as
  they change.
- **A cleared value is no value.** Step 2 passes over an entry that holds none ("Tables").
- **A notebook's value of a setting it may not hold is ignored**, so `appearance_mode` is one choice for the app
  whatever a record says.
- **Keeping a setting on this device** copies its values in effect, the library's and each notebook's, into device
  values, and sets the flag, so nothing on screen changes. While it is kept, synced values still arrive and are
  stored, and nothing reads them. **Taking the flag off** removes the setting's device values and the flag, so
  step 2 gives the synced value from then on. This is the spec's "kept aside" with no third place to keep anything.
- **The current notebook's** theme choices are what the notebook view, the sidebars and the pane are drawn with. A
  note moved to another notebook is drawn with that notebook's, since a notebook view shows one notebook.

## Tables

Three tables, in storage's own file version, one step by the rules of `docs/design/storage.md`, "Upgrading a
file". The SQL below was run on SQLite 3.46.1: the index takes the upsert, a put that changes nothing queues
nothing, and deleting a notebook removes its values.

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
  holder. Row numbers start at 1, so 0 never names a notebook. A save writes with
  `ON CONFLICT (ifnull(notebook_row, 0), setting, platform) DO UPDATE`.
- **A cleared synced value keeps its row**, with a null value and the time it was cleared, so that clearing a value
  on one device beats an older value on another. A row is never removed but with its notebook, so no `DELETE`
  trigger is needed, and the rows stay few: the settings times the platforms.
- **`changed` is never earlier than the row it replaces.** A change is given the later of the time passed in and
  one millisecond after the `changed` of the entry it replaces. A person who changes a value they are looking at
  always beats it, whatever another device's clock said.
- **`saved_text_size` goes.** The step copies its row, when it has one, into `device_settings` as the library's
  `text_size`, and drops the table. The text size is read with the other settings from then on.
- **Two triggers queue a change**, `synced_setting_change_queued_on_insert` and `..._on_update`, the second
  `AFTER UPDATE OF value, changed` with a `WHEN` that compares them, as the queue's other triggers do. A library row
  queues the library's settings; a notebook's row queues its notebook, content kind 0:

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
  one. `unsynced_changes` is made again by the step with `CHECK (content_kind BETWEEN 0 AND 3)`, its rows copied
  and its index made again. `device_settings` and `settings_kept_on_device` queue nothing.
- **Reading.** One request, `ReadSettings`, sent right after the file opens in place of the read of the text size,
  and not waited for apart from it: every row of the three tables, a notebook named by its id. It is tens of rows.
- **Writing.** A save carries the rows a change wrote, and writes them in its transaction with its blocks.
  `Settings::change` says which.
- **Rebuilding** touches none of the three: they hold nothing worked out from blocks.
- **The version.** 4.1 and 4.2 are built beside each other from one `main` (#194), and each adds a step. The one
  that merges second takes the next number and renames its step and its saved file; neither edits the other's.

## Records

What syncs gains two things, and `docs/design/sync.md`'s table of what syncs gains them with the ticket that builds
them: the library's settings of the reach every device and each platform, and a notebook's. The text size and the
appearance mode stay on the device.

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

Entries are in order of their name's bytes, then their platform's, each pair once. Anything else is unreadable, by
the rules of "Payloads" in the sync note, which every other rule here follows too.

**The library's settings** are one record, `settings.00000000-0000-0000-0000-000000000000`, of the server's kind
`settings`. Its record kind in the engine's tables is 3, as the queue's content kind, so the engine's file part
gains a step that makes `sync_records` again with `CHECK (record_kind BETWEEN 0 AND 3)`.

| Bytes | Field |
|---|---|
| 0 | format, `01` |
| 1–2 | how many entries, 16-bit |
| next | the entries |

The font set to EB Garamond at 1,795,392,000,000 and the weight on the Mac set to 300 a minute later are 68 bytes:
`01 0200`
`04 666f6e74 00 00d0b305a2010000 02 0b000000 65625f676172616d6f6e64`
`0b 666f6e745f776569676874 05 6d61636f73 60bab405a2010000 01 2c01000000000000`.

- **A name that is not an id.** The name keeps the form every record name has, a kind and an id, so the engine's
  mapping between names and its tables stays one rule. The id is the same in every library, on purpose: a device
  that joins the oldest library finds that library's record under the name its own values have, and the two merge
  by the rule below, with no base.
- **It exists once any library row does**, and is never deleted, since its rows are not.

**A notebook's values ride on the notebook's record**, as the spec assumed. The notebook payload gains format
`02`: the fields of format `01`, then the count and the entries as above.

- **A notebook is written in the lowest format that holds it**: `01` while it has no entry, `02` once it has one.
  So no notebook record changes when 4.1 arrives, the bases Phase 3 stored still equal the payloads rebuilt from
  rows, and nothing is pushed again. `docs/design/generated-text.md` makes the same rule for a block.
- **A device on a build before 4.1** holds a notebook of format `02` as a newer format, by Phase 3's rule: its
  notes and blocks still sync, and a rename made on that device waits. It never meets one until some interface
  sets a notebook's value.
- **Why on the notebook's record, and not a record of its own.** A notebook that is deleted takes its values with
  it, and a notebook brought back by an edit elsewhere ("Deleting" in the sync note) comes back with them, with no
  second record to delete and bring back in step. A record of a notebook's settings could also arrive before its
  notebook, and would need holding until it came.
- **Why the library's values are one record and not one for each setting.** One setting is tens of bytes; a record
  each would make the merge free and cost a request's worth of names for one person's handful of choices. The
  entries carry their own times, so one record merges as finely as many.

**Storage's part.** `Content` gains the library's settings, and a notebook's value gains its entries.
`ApplyRemoteChange` writes an item's entries by the same upsert a save uses, and removes none, since a merged list
holds every entry either side had. `PartTransaction::read_content` reads both, and `queue_everything` queues the
library's settings when it has a row. A remote change that names only settings cuts no undo history, since it
changes no block. The open library saves an unsaved change to a holder's settings before a remote change that names
that holder, as it saves a note's edits.

### The merge rule

One pure function in `notebook-merge`, used for the library's record and inside the notebook's: of two lists of
entries, the result holds every name and platform either holds, and where both hold one, the entry whose `changed`
is later; when the times are equal, the server's.

- **It needs no base.** The rule is the same with or without one, and gives the same result in any order and any
  number of times, so two libraries that join merge their settings as two devices do.
- **Later wins, where a plain field takes the server's copy.** The spec assumed it and this note confirms it. A
  font chosen on the phone an hour after the Mac's should be the font, whichever device reached the server first;
  a notebook's name carries no time to say so, and an entry does. It trusts each device's clock to the degree
  `modified` already does.
- **A cleared value is an entry like any other**, so the later of a clearing and a setting wins.
- **An entry this build does not know** is merged by the same rule and kept.
- Generated: `merge(x, x) = x`; `merge(a, b)` and `merge(b, a)` hold the same entries but for equal times;
  merging a result with either side again changes nothing; no entry is ever lost.

## How a change flows

A setting changes only by an action (ADR 0014), and the change lands in the open library as an edit does
(`docs/architecture.md`, "How a change flows").

1. A row of the pane, a key or a script gives an action: `SetSetting`, `ResetTheme` or `ChangeTextSize`.
2. `InterfaceModel::apply` reads the settings beside the loaded blocks, and gives back a `SettingChange` among what
   it gives back. `ChangeTextSize` becomes a change to the current notebook's `text_size` when the notebook holds
   one, and to the library's otherwise.
3. `notebook-app` carries it out: `OpenLibrary` makes the change on its `Settings` at the time passed in, marks the
   rows unsaved and schedules a save. It is no undo step and joins none.
4. `notebook-app` compares the theme choices before and after. When a value that changes the layout differs, it
   lays out anew ("The text layout environment"); otherwise it asks for a frame.

A remote change that carries settings enters at step 3 through `Settings::take_remote`, and step 4 follows it the
same way. Switching notebooks runs step 4 too, since the notebook switched to may hold values of its own.

- **The text size leaves the interface model.** It is a setting, the open library holds it, and a second copy in
  the model would be a second thing to keep equal across a remote change and a switch of notebooks. The glossary's
  **Interface model** loses "the text size" and gains "whether the settings pane is open" with the ticket that
  moves it.
- **Why an action and not a call from the pane.** Scripts, the Mac's menu and a later interface for a notebook's
  values then name one thing, and the rule for the text size keys sits with the other rules.

## What the interface kit gains

Each is built once in the kit, shaped as `docs/design/controls.md`, "How a control is shaped", with a role and a
label, the theme's values and scripts on `ControlsApp`. Sizes are "mouse / finger".

**`Panel`**: a surface over the app area that holds what its user lays on it, and takes every key and press while
it shows. Phase 4.3's transcription dialog and prompt editor are each one too (#187), and Phase 4.6's
transcription viewer (#193). So three things are its user's to give, each with what the settings pane takes when
nothing is given: the size under `Centred`, the items at the header's two ends, and the layout of the body.

- **Two arrangements**, chosen by its user from `primary_pointer` as the sidebars' is. `Centred`: a size its user
  gives, 560 by 500 when none is given, or the room less 24 on each side where that is smaller, centred in the
  room, with corners of radius 14 and the dialog's hairline and shadow. Its user may give another size whenever the
  room changes. `Sheet`: the whole app area below `covered.top`, with corners of radius 24 at its top.
- **No scrim under `Centred`.** The notebook view behind it is the preview, and a dimmed preview would show
  colours the person did not choose. The shadow sets it apart.
- **A header**, 48 / 56 tall: its title, at the dialog's title type, centred, and a worded Done button at the
  trailing end.
  - **Its two ends are its user's.** A user may give one control of the kit's for the leading end, where none
    stands otherwise, and may give the trailing button other words or disable it. The panel places both as it
    places Done, passes them events, and puts them first and last in its Tab order. Done answers `closed`; a
    leading item, and a trailing button with other words, answer to their user.
  - The title is cut with an ellipsis where the two items leave it too little room.
- **The body** is the rest, below the header. With nothing said it is one scroll view, which its user fills, as
  the settings pane does. A user may lay the body out itself instead: the panel gives it the body's rectangle and
  clips to it, and whatever scrolls there is a scroll view of its user's own.
- **Closing.** Done, Escape when nothing inside took it, and under `Centred` a press outside the panel, which is
  taken and reaches nothing under it. Under `Sheet`, a downward drag that starts on the header, or on the panel's
  own scroll view while it is scrolled to its top, moves the sheet with the finger and closes it when let go past a
  third of its height or moving down faster than 600 pixels a second. Each answers `closed`, and its user closes
  it.
- **How it comes and goes.** `Centred` fades as a dialog does. `Sheet` rises and falls on `Theme::panel_spring`.
- **Keys.** Tab and Shift+Tab go round its controls and never leave it, as in a dialog, with the focus drawn from
  the start.
- **Described** as a `Dialog` that is `Modal`, labelled by its title: to a script and to a later screen reader it
  is one, and while it shows only its parts are reachable.

**`Form`**: a column of titled sections of rows, each row a label and one control. It lays the rows out, passes
events and the keyboard's focus to their controls, and answers which row changed to what. A section is described
as a `Group` labelled by its title.

- A row is 36 / 48 tall, its label at the leading side and its control at the trailing side, with 20 / 16 at each
  side and a hairline between rows. **A control that does not fit beside its label goes on a line below it**, at
  the row's whole width; this is the one rule for a narrow panel, so a form knows nothing of phones.
- A row can be hidden, and a hidden row takes no room and is not described.

| Control | What it is | Role, states and keys |
|---|---|---|
| `Choice` | A few values, one chosen: segments in one outline, the chosen one filled, sliding as the toolbar's segment does | A `Group` holding `Segment`s, the chosen one `On`. Left and Right choose, and one Tab stop holds all |
| `Stepper` | A value between a button that lessens it and one that grows it, each disabled at its end | A new role `Stepper`, word `stepper`, whose value reads as shown, such as "13"; its buttons are `Button`s labelled by its user, such as "Smaller" and "Larger". Left and Down lessen, Right and Up grow |
| `Switch` | On or off | A new role `Switch`, word `switch`, `On` when on. Space switches it |
| `Swatch` | A filled rounded square with a hairline, 20 / 28 | Only drawn, so not described |

- **The hex field** is Phase 2's `TextField`, `Rounded`, with a swatch before it. A field gains one thing: it can
  be **marked**, drawn with its hairline in the destructive colour, with its problem in its description.
- **Why a form in the kit.** The transcription dialog and 4.3's sections are rows of the same kinds, and a part of
  the app never lays out its own controls' focus order twice.

## The settings pane

`SettingsPane`, in `notebook-settings-pane`: a `Panel` titled "Settings" holding one `Form`. `notebook-app` keeps
it, hands it the room and the theme choices, routes input to it before anything else while it shows, and applies
the actions it answers with.

- **Sections** are in the fixed order Theme, Sync, Provider keys, Development. A section is a module of the crate
  that gives its title and rows and turns a changed row into an action. 4.1 has the Theme section alone, and a
  section with no rows is not shown. 4.3 adds two modules and touches no other.
- **It shows and writes the library's values**, whatever the current notebook holds, since no interface sets a
  notebook's yet. A row follows the library's value as it changes, from a remote change too.

**In the interface model**: one field, the settings pane, closed or open at a section. The actions:

| Action | Name | Keys | What applying it does |
|---|---|---|---|
| `ShowSettings` | "settings" | Cmd+, / Ctrl+, | Opens the pane at its top; ends an open composition, hides the toolbar and puts a dragged list item back. The gear and the Mac's "Settings…" name it |
| `ShowSettingsAt(section)` | none | | The same, scrolled to a section: 4.3's "Add Key…" sends it |
| `CloseSettings` | none | | Closes it. Sent when the panel answers `closed` |
| `SetSetting { setting, value }` | none | | Gives back a change to the library's value |
| `ResetTheme` | none | | Gives back the reset |
| `ChangeTextSize(change)` | as now | as now | "How a change flows" |

Two more exist for scripts, and for the interfaces the spec leaves out: `SetSettingOf { holder, setting, value }`,
whose value may be none to clear it, and `KeepSettingOnThisDevice { setting, kept }`.

- **The gear** is a `HeaderButton` labelled "Settings" in the notes sidebar's header, 4 to the leading side of the
  Note Order button, on every platform.
- **The keyboard's focus** moves into the pane as it opens and back to where it was as it closes; the notebook
  view's focus is `false` meanwhile, so no caret is drawn. Typing into a field of the pane is not the model's
  `Type`.
- **Escape** reaches the pane before it is an action, as it reaches a dialog (`docs/design/sidebars.md`, "The
  order of Escape", step 1): a focused field takes it first, and the pane closes on the next.
- **On a host that owns its scrollers**, the notebook still scrolls under the panel, as under a dialog
  (`docs/open-questions/0004-scrolling-behind-a-dialog.md`).

## The Theme section

| Row | Control | Shown |
|---|---|---|
| Appearance | `Choice`: System, Light, Dark | always |
| Font | `Choice`: Inter, EB Garamond | always |
| Weight | `Choice`: Light, Semilight, Regular | while the chosen font has all three weights |
| Text size | `Stepper` through `TEXT_SIZES`, reading the size | always |
| Light | Two hex fields, "Text" and "Background", each with its swatch | always |
| Dark | The same | always |
| Line spacing | `Choice`: Tighter, Tight, Normal, Relaxed, Loose | always |
| Paragraph spacing | `Choice`: Tight, Normal, Relaxed, Loose | always |
| First line indent | `Switch` | always |
| Note width | `Choice`: Narrow, Normal, Wide | where the primary pointer is not a finger |
| Reset | A worded button, "Reset Theme" | always |

- **The four fields are labelled in full** for a script and a screen reader: "Light text colour", "Light
  background colour", "Dark text colour" and "Dark background colour".
- **A hex field** shows its colour as `#RRGGBB` in capitals. Six hex digits, with or without `#`, are a colour and
  apply as they are typed. Three are a colour only at Return or when the field loses the focus, and are then
  written out as six: applying them sooner would flash a colour at the third digit of every six. Text that is not
  a colour at Return or on losing the focus changes nothing and marks the field, with the problem "Not a hex
  colour"; the mark goes when the text is a colour again, and the pane opens with every field showing its stored
  colour.
- **Appearance.** The appearance mode in effect is the setting's, or under System the host's
  `Preferences::appearance`. The app tells the host the mode it draws in ("What the host contract gains").
- **Weight.** The body's weight is the setting's. Every other weight keeps today's distance from it: bold 300
  above, a large heading 250 and a small heading 200, and their bold 450 and 400, each kept within what the font
  has. With EB Garamond, whose weights start at 400, the body is 400 and the stored weight is left as it is, so it
  is there when Inter is chosen again.
- **Line spacing** multiplies every line height of the typography and rounds to a whole pixel. **Paragraph
  spacing** multiplies the space below every block; the space above a heading stays, since it sets a heading
  apart and is not the gap between paragraphs.
- **First line indent** moves in the first line of a body block at indent 0 by 1.5 times the text size, rounded
  to a whole pixel. Headings, list items and a section break are not indented, and neither is a body block under a
  list item, whose first line would leave the list item's text it lines up with. The glossary has no quote kind,
  so the spec's "quotes" names nothing. `text-layout`'s paragraph style gains a first line indent, which parley
  0.13.0's line breaker has.
- **Text width** replaces `LONGEST_TEXT_WIDTH`: the text column is the width with a side margin on each side, or
  the room where that is narrower. Where the primary pointer is a finger the text column is the room, the setting
  is not read, and its synced value is left as it is.
- **Reset** clears the library's value of every Theme setting: the synced ones under no platform and under this
  device's settings platform, and the device ones. Another platform's weight is left alone. It is disabled while
  every library value equals its default, however it came to, and it leaves a notebook's own values and every
  flag as they are.

## Colours

A person sets two colours for each appearance mode: the **ink**, their text colour, and the **paper**, their
background colour. Every other colour the app draws with is worked out from those two, in the notebook view, the
sidebars, the toolbar, menus, dialogs and the pane alike. The owner ruled this for the sidebars in the spec and for
the rest on 23 November 2026, so that the app has one set of colours and no control can sit in the old paper beside
the new.

`drawing`'s `Colour` gains one function, a colour mixed into another at a share. `notebook_drawing::Theme` and
`interface_kit::Theme` are each made from an ink and a paper in place of their `LIGHT` and `DARK` constants. A
paper is **dark** when its relative luminance is under a half, and a share written "22% / 40%" is for a light
paper and a dark one. The rule asks about the paper and not the appearance mode, so a person who sets a dark
paper under Light gets a selection they can see.

| Colour | Worked out as | With the default colours, light and dark | Today |
|---|---|---|---|
| `checked_ink`, `secondary_ink` | the ink mixed into the paper at 50% | 155, 153, 148; 118, 116, 112 | 150, 146, 136; 128, 125, 118 |
| `separator` | the ink mixed into the paper at 15% / 19% | 225, 224, 221; 45, 44, 42 | 226, 223, 216; 60, 58, 54 |
| `field_fill` | the ink mixed into the paper at 7% | 241, 240, 237; 17, 16, 16 | 241, 240, 237; 43, 41, 38 |
| `selection`, `text_selection` | 0, 122, 255 mixed into the paper at 22% / 40% | 199, 225, 253; 0, 49, 102 | 199, 220, 250; 42, 70, 110 |
| `highlight` | 255, 214, 10 mixed into the paper at 40% | 255, 238, 155; 102, 86, 4 | 255, 236, 153; 94, 80, 24 |
| `panel_fill` | the paper | | |
| `destructive`, `on_destructive` | today's pair for a light paper or a dark one | | |
| `scrim`, the shadows | as today, by a light paper or a dark one | | |

- The kit's remaining colours, `row_edge`, `hovered_fill`, `on_fill`, `held_fill`, `focus_ring` and
  `disabled_ink`, follow the same two forms: the ink mixed into the paper, or a fixed hue mixed into it. The
  ticket gives each the share that comes nearest today's value under the default colours and adds it to this
  table.
- **The dark values move** because the default dark paper becomes black. The stored images of every script drawn
  in the dark are made again by the ticket, once.
- **No check of contrast.** An ink set equal to its paper gives a page nobody can read, and Reset in the pane,
  which is drawn in the same colours, with it. `docs/not-yet.md` gains the row.

## Fonts

- **EB Garamond is bundled as a subset** to what the bundled Inter covers, Latin and Latin Extended, upright and
  italic, in `assets/fonts/` with `EBGaramond-OFL.txt` beside it. The spec assumed the whole files, and the owner
  chose the subset on 23 November 2026: it keeps what a note can show the same in both fonts, where the whole
  files would draw Greek and Cyrillic in one font and boxes in the other, and it adds less than 1.6 MB to the
  program on every platform. The ticket measures the subset's size and writes it here. `docs/not-yet.md` gains the row for the scripts left out, beside Inter's.
- **A font is part of a paragraph's style**: `ParagraphStyle` gains a family beside `weight`, Inter or EB
  Garamond. It is not a property of `Fonts` as a whole, because the kit's labels are laid out with the same
  `Fonts` and stay in Inter whatever a person chooses for their notes.
- **The stack** of a paragraph in EB Garamond is EB Garamond, then Inter, then the emoji font, so a character the
  subset lacks and Inter has is drawn and not a box.
- **Registered when first asked for.** Both files are in the program; EB Garamond is given to the layout library
  the first time a paragraph asks for it, so a launch in Inter pays nothing for it.
- **`text-layout` says what weights a family has**, which the Weight row's showing and the weight rule read.

## The text layout environment

The font, the weight, the two spacings and the first line indent change how tall a block is, so each enters what
a saved note height is keyed by. The text width and the text size already do, as `text_width` and `text_size`.

- **They enter the layout fingerprint**, and `layout_environments` keeps its columns. `text-layout` still makes
  its 8 bytes from the layout library, the layout rules and the fonts, and `notebook-drawing` mixes the five
  choices into them, in a fixed order, to make the 8 bytes storage is given. Storage only ever compared them.
- **Why not five columns.** Nothing reads an environment's font or spacing; a row is only ever found by all of its
  key at once. Columns would make the table again now, and again for the next setting that changes the layout.
- **The bundled fonts' part of the fingerprint covers both families whichever is chosen**, so that choosing a
  font changes the fingerprint by the choice alone, and it is worked out without reading 1.6 MB more at launch:
  the ticket measures the cold open and, if it moves, works that part out when the program is built.
- **The glossary's text layout environment** grows to "the width given to text, the text size, the fonts, the
  weight, the line spacing, the paragraph spacing and the first line indent", with the ticket that builds it.
- **A change of any of them lays out anew**, by the path a change of text size takes today: the notebook view and
  every paragraph layout are dropped and built again, and the place kept is the caret's block when the caret is in
  the viewport and the viewport anchor's otherwise. Paragraph spacing could keep its line breaks; one path for all
  is one thing to test, and the budget below says whether it is fast enough.
- **Colours and the appearance mode** change no layout: they are given at drawing, and cost one frame.
- **Four environments are still kept.** A person trying fonts makes them faster than a resize does, and loses
  only saved heights of looks they left
  (`docs/open-questions/0008-saved-note-heights-when-notebooks-have-their-own-theme.md`).
- **Speed.** A change of text size has no budget today. The ticket measures one on the large generated library,
  sets its budget in `docs/architecture.md`, and holds a change of each layout setting to it
  (`livetree task speed`).

## What the host contract gains

| Added | What it is | Each host |
|---|---|---|
| `Preferences::body_text_weight: u16` | The weight the platform sets body text at: the default of `font_weight` | 350 on macOS and Linux, 400 on iOS |
| `HostAbilities::settings_platform: &'static str` | The name this host's each-platform settings travel under | `macos`, `ios`, `linux` |
| `HostRequest::SetAppearance(Appearance)` | Draw what the platform draws itself in this appearance mode: the keyboard, the edit menu, the title bar, a scroller | macOS: the window's appearance. iOS: the window's interface style. Linux: winit's theme |

- **The settings platform is data, not a platform check** (ADR 0006). Shared code never compares it with a
  literal and never branches on it: it is the key a value is stored and sent under, as a device id is. The test
  host reports whichever a script's `host` line names, so an iPhone's weight is tested on Linux, and a later
  platform names itself with no change to shared code.
- **The app sends `SetAppearance`** at launch and whenever the appearance mode in effect changes. Under System it
  sends what the host reported, so the host needs no "follow the system" case.
- **The Mac's "Settings…"** joins the app menu with Cmd+, and names `ShowSettings`, as #139's items name theirs.

## Scripts

`docs/design/scripts.md` gains these with the tickets that need them. The steps that set what no interface sets
apply the action of the same name, and only the test host takes them.

| Line or step | Meaning |
|---|---|
| `host of <name> <host>`, `app area of <name> <w> by <h>` | Scene lines after `devices`: that device reports another host, or has another app area, than the scene's |
| `set setting <name> to <value>` | `SetSetting`: the library's value, a number or text in quotes |
| `set setting <name> of notebook "<notebook>" to <value>`, `clear setting <name> of notebook "<notebook>"` | `SetSettingOf` |
| `keep setting <name> on this device`, `sync setting <name> again` | `KeepSettingOnThisDevice` |
| `expect setting <name> <value>` | The value in effect in the current notebook |
| `expect library setting <name> <value>` | The library's own value |
| `expect synced settings <holder>: <name> [on <platform>] <value> at <time>, ...` | The rows of `synced_settings` for the library or a notebook, as stored, a cleared value written `none`; `expect synced settings <holder>: none` |
| `expect appearance asked <light or dark>` | The last `SetAppearance` the app sent |

- A control of the pane is found by its role and label, with `stepper` and `switch` joining the roles' words, and
  `expect <control> is marked` reading a marked field.
- `ControlsApp` gains the pages `panel` and `form`. The page `panel` shows two panels: one with nothing given,
  and one at a size of its own with a worded button at the header's leading end, a trailing button reading "Next"
  that can be disabled, and a body of two scroll views side by side.
- A change of colours is checked in the display list, by the paper's fill and a glyph run's colour, and by a
  stored image only where a mix matters.

## Testing

By the spec's testing decisions, through the highest seam that shows each:

- **`notebook-settings`**: the lookup, each change's writes and the nearest offered value, as literals.
- **Storage**, on real files: the step from the version before with a saved text size and with none; each kind of
  write queuing its holder; a notebook's values gone with it; an unknown name and another platform's row kept
  through a save.
- **Payloads and the merge**: the literal above, generated lists that round-trip byte for byte, a notebook written
  as format `01` and as `02`, and the generated tests of the merge rule.
- **Scripts**: the pane opened by the key, the gear and the menu, and closed each way; each row changed, with the
  notebook view's frame and the stored rows; hex fields with good and bad literals; a notebook's value winning and
  a missing one following; the flag; the place kept across each layout setting.
- **The multi-device harness**: a font set on A shows on B; a weight set on an iOS device leaves a macOS device's
  alone and reaches a second iOS device; a text size and an appearance mode never leave a device; two devices
  setting one value, the later winning whichever syncs first; a kept setting staying while the other device's
  value arrives, and taking it when the flag is lifted; a record from a build that knows a setting this one does
  not, kept and pushed back whole.
- **`livetree task speed`** and **`livetree task end-to-end`**, as the spec says.

## Rows for `docs/not-yet.md`

Each is added by the ticket that leaves it out, and the rows on the settings sheet under "Left out of the sync
phase" are rewritten to say settings pane, the one for the pane itself removed.

- The interface for a notebook's own settings, and for keeping a setting on this device.
- Colour presets, sliders, and a check that a text colour can be read on its background.
- EB Garamond's Greek, Cyrillic and Vietnamese.
- Choosing the amount of the first line indent, and more bundled fonts.
- Removing the entries of a setting no build knows any more.

## Options weighed

- **A column for each setting**, in one row for the library and columns on `notebooks`. It reads well, but every
  new setting makes two tables again and needs a new payload format, a device on an older build could not keep
  what it does not know, and the spec asks that a notebook's value and the flag come later with no change to
  storage or records.
- **Numbers for names and for choices**, as storage's kinds are. Smaller by a few bytes a row, and every row and
  entry then needs a table to be read; two sub-phases built side by side would also have to agree on the next
  number, where names cannot collide by accident.
- **One table with a column saying whether a row syncs.** The queue's triggers and every read would then test it,
  and "the tables sync leaves alone" would stop being a list of tables.
- **The server's copy wins**, as for a plain field. No time to store, and the earlier of two choices can win
  ("The merge rule").
- **Device values for the flag kept inside the record, marked.** Other devices would then store one device's
  private choice.
- **The theme choices in the interface model.** Every remote change of a setting and every switch of notebooks
  would have to become an action that copies values in, to keep ADR 0014's rule that only an action changes the
  model.
- **A scrim behind the pane**, as behind a dialog. It dims the preview.
- **A menu button for a choice of four or five.** One more press for each look tried, and the choices are not
  seen side by side. The row's control goes on its own line where the panel is narrow instead.
- **A hex field that applies only at Return.** It contradicts "every change applies at once" for the common case
  of six digits.
- **The whole EB Garamond files.** More scripts in one font only ("Fonts").
- **The platform as a number in the host contract's own enum, read by shared code.** It is a platform check by
  another name, and a new platform would change shared code.

## What 4.1 builds from this

| Ticket | Its subject | What it takes from this note |
|---|---|---|
| #195 | The model of settings, with the text size as its first setting | "The settings", "The crate", "Looking a value up", "Tables", "How a change flows", the script steps that set and read a value |
| #196 | Settings sync by their reach | "Records", "The merge rule", `settings_platform`, the scene lines for a device's host |
| #197 | The kit's panel | `Panel`, with the size, the header's ends and the body that its user may give; the page `panel` |
| #198 | The kit's form and its controls | `Form`, `Choice`, `Stepper`, `Switch`, `Swatch`, the marked field, the page `form` |
| #199 | The settings pane, with Appearance, Text size and Reset | "The settings pane", the first rows of "The Theme section", `SetAppearance`, the gear, the key and the Mac's menu |
| #200 | Colours | "Colours", the hex fields |
| #201 | Weight, spacing, indent and width | The rest of "The Theme section", "The text layout environment", `body_text_weight`, the budget |
| #202 | EB Garamond and the Font row | "Fonts" |
| #203 | Closing checks | "Testing", end to end, the Mac and the iPhone, the rows for `docs/not-yet.md`, and the other notes brought in step |
