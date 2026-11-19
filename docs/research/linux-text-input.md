# Text input on the Linux desktop through winit: verdict

Experiment for ticket #7, run on 19 November 2026 on the Linux machine. The question: does the windowing library
deliver composing text and committed text under a real input method on Linux, and can it tell the input method where
the caret is? This report uses winit's words where it describes winit: "preedit" is composing text, "commit" is
committed text and "cursor area" is the caret rectangle.

## Verdict

- **Wayland: yes.** Under GNOME Shell 50.1 and IBus 1.5.34, winit 0.31.0-beta.4 delivered composing text with its
  caret, committed text and requests to delete text around the caret. It also passed the caret rectangle, the text
  around the caret with the selection, and the content type all the way through to the IBus engine.
- **X11: partly.** Under Xvfb with IBus's XIM server, composing text and committed text arrive. The caret reaches
  IBus only as a point, the bottom-right corner of the caret rectangle with no size. winit drops the surrounding text
  and the content type without an error. The IME's requests to delete text never arrive. The caret inside composing
  text was reported in the wrong place.
- **Plain composing works on both**, so no row is added to `docs/not-yet.md`. What X11 lacks is covered by the
  existing row "Input methods beyond plain composing and committing". The way out for X11 is under "The way out".
- **winit has no document the platform can query.** Every piece of information goes from the app to the platform
  as a push, and the platform can change the text only at the caret. The table under "What winit cannot express"
  lists every operation, call by call. On Wayland, winit uses almost all of what text-input-v3 offers, so on
  Wayland the limit is mostly the protocol's and not winit's.

## Versions

| Part | Version |
|---|---|
| Ubuntu | 26.04.1 LTS, kernel 7.0.0-43-generic |
| Rust | 1.99.0 (b940084d7 2026-09-28) |
| winit | 0.31.0-beta.4 (crates `winit-wayland` and `winit-x11` at the same version), pinned with `=` |
| softbuffer | 0.4.8, to give the window a buffer so that it maps |
| GNOME Shell and Mutter | 50.1, run as `gnome-shell --wayland --headless --no-x11` |
| IBus | 1.5.34-rc2 |
| Real IBus engine | ibus-libpinyin 1.16.5 (Chinese pinyin) |
| Probe IBus engine | an 81-line Python engine on the real IBus framework (see "Steps to repeat") |
| X server | Xvfb 21.1.22, libX11 1.8.13 |
| Key injection | Mutter's `org.gnome.Mutter.RemoteDesktop` D-Bus interface on Wayland, xdotool 3.20160805 on X11 |

## What was run

The probe is one winit window that behaves like a tiny document. It holds a text (`hello world`), a caret and a
selection anchor. It starts IME with all three capabilities (hint and purpose, cursor area, surrounding text). It
applies `Commit` and `DeleteSurrounding` to its text, and after each change it sends `ImeRequest::Update` with the
new surrounding text and a caret rectangle of 2×20 logical pixels at `x = 100 + 10 × caret byte`, `y = 200`. It logs
every `WindowEvent::Ime`, every `KeyboardInput` and every `Focused` event.

Two engines answered:

- **libpinyin**, the real input method. Keys `n i h a o` then space should compose and then commit 你好.
- **The probe engine**, a real IBus engine that records what IBus tells it: `set_cursor_location`,
  `set_surrounding_text`, `set_content_type` and `set_capabilities`. On `p` it shows composing text `pq` with its
  caret after `p`. On `c` it commits `Ω`, which is two UTF-8 bytes. On `d` it asks to delete one character before
  the caret (`delete_surrounding_text(-1, 1)`). On `s` it asks for the surrounding text.

Each run used its own session bus (`dbus-run-session`), its own `XDG_CONFIG_HOME`, `XDG_RUNTIME_DIR`,
`XDG_DATA_HOME` and `XDG_CACHE_HOME` under `/var/tmp`, its own IBus daemon and its own display. The owner's desktop
session and its settings were not touched. A `dbus-monitor` on IBus's private bus recorded every IBus call.

## Results

| What | Wayland (text-input-v3 through Mutter to IBus) | X11 (XIM through ibus-x11) |
|---|---|---|
| Composing text arrives | Yes: `Preedit("年")` … `Preedit("你好", Some((6, 6)))` | Yes, the same sequence |
| Caret inside composing text | Exact: the engine put it after `p` in `pq`, and winit reported `Some((1, 1))` | Wrong: the same engine gave `Some((2, 2))`, at the end. Which side loses it was not traced. |
| A selection inside composing text | Possible: the event carries begin and end, as bytes | Not possible: winit always reports `(caret, caret)` |
| Committed text arrives | Yes: `Commit("你好")`, `Commit("Ω")` | Yes |
| The IME deletes text around the caret | Yes: `DeleteSurrounding { before_bytes: 2, after_bytes: 0 }` for one character `Ω` | Never arrives. winit has no path for it. |
| Caret rectangle reaches IBus | Yes, with its size, in screen coordinates: `SetCursorLocation(470, 434, 2, 20)` for a rectangle at (150, 200) with size 2×20 | As a point only: `set_cursor_location x=212 y=220 w=0 h=0` for a rectangle at (210, 200) with size 2×20. winit sends `x + width, y + height` as the XIM spot. |
| Caret rectangle follows edits | Yes, it was resent after every commit and deletion | Yes, as a point |
| Surrounding text reaches IBus | Yes: `set_surrounding_text text='hello你好Ω world' cursor=8`. Mutter turns winit's byte offsets into character offsets. | No. IBus never received `SURROUNDING_TEXT` in the client's capabilities. |
| Selection in surrounding text | Yes: winit sent `set_surrounding_text("hello world", 5, 0)`, and the engine received `cursor=5 anchor=0` | No |
| Content type | Sent as `set_content_type(514, 0)` (multiline and spellcheck). Mutter passed only spellcheck on to IBus (`hints=0x1`). | Dropped |
| `request_ime_update` result | `Ok(())` for every request | `Ok(())` for every request, including the parts it drops. `ime_capabilities()` still reports `SURROUNDING_TEXT`. |
| Moving the caret while composing | The composition continued. The next commit landed at the app's new caret. | Not tried |
| `Disable` then `Enable` during composing | Discards the composing text with no commit (`ni` vanished, and `hao` then composed fresh) | Not tried |

### Things a host built on winit has to handle

- **Releases of keys the IME used.** On Wayland the app received `Key Released` for `n`, `i`, `p` and others, with
  no `Key Pressed` before it, while the IME used the press. On X11 the same happened for space and for the probe
  engine's keys. Shared code must ignore a release that had no press.
- **Composing text repeated after a commit.** On Wayland with libpinyin, `Commit("你好")` was followed by
  `Preedit("你好", Some((6, 6)))` and then, 1 to 3 ms later, by an empty `Preedit`. A frame drawn in between would
  show 你好 twice. The host should present a frame only after it has handled every IME event in the batch.
- **Several empty `Preedit` events.** Clearing arrives as `Preedit("", Some((0, 0)))`, then `Preedit("", None)`, and on
  X11 also as an empty `Preedit` at the start of each composition.
- **`Ime::Enabled` twice:** once when IME is enabled, before the window has focus, and again when the window gets
  focus.
- **Offsets are UTF-8 bytes** in `Preedit`, `ImeSurroundingText` and `DeleteSurrounding`, as in ADR 0004.
- **Surrounding text is at most 4,000 bytes** (`ImeSurroundingText::MAX_TEXT_BYTES`) and must leave out the
  composing text.

## What winit cannot express of "a document the platform queries"

ADR 0007 describes the document as answering four kinds of question: what is selected, what text surrounds the
caret, where a range sits on screen, and replace this range. The table takes every operation that the five
platforms' input systems perform on such a document and gives winit 0.31.0-beta.4's nearest equivalent. "Push"
means the app sends the value unasked and the platform cannot ask for it. The winit columns come from the source of
`winit-core`, `winit-wayland` and `winit-x11` 0.31.0-beta.4 and from the runs above.

| # | Operation | The platforms' calls | winit's nearest | Wayland | X11 |
|---|---|---|---|---|---|
| 1 | Read the text in a range | macOS `attributedSubstringForProposedRange:actualRange:`; iOS `textInRange:`; Android `getTextBeforeCursor`, `getTextAfterCursor`, `getSelectedText`, `getSurroundingText`, `getExtractedText`; web `EditContext.updateText` (push) | No query. Push only: `ImeRequestData::surrounding_text`, one excerpt of at most 4,000 bytes that holds the caret and leaves out the composing text | Pushed with `set_surrounding_text` and reached IBus | Dropped |
| 2 | Read the selection | macOS `selectedRange`; iOS `selectedTextRange`; Android `getSelectedText`, `ExtractedText.selectionStart/End`; web `updateSelection` (push) | Push only: `cursor` and `anchor` inside the surrounding text | Pushed and reached IBus | Dropped |
| 3 | Read the composing range | macOS `markedRange`, `hasMarkedText`; iOS `markedTextRange` | None. The app owns the composing text, and it always sits at the caret. | None | None |
| 4 | Screen rectangle of a range of text | macOS `firstRectForCharacterRange:actualRange:`; iOS `firstRectForRange:`, `selectionRectsForRange:`; Android `CursorAnchorInfo` character bounds (after `requestCursorUpdates`); web `updateCharacterBounds`, `updateSelectionBounds` | None for a range. Push of one rectangle: `ImeRequestData::cursor_area` | One rectangle: `set_cursor_rectangle` | One point, the rectangle's bottom-right corner (`XNSpotLocation`), plus `XNArea` |
| 5 | Screen rectangle of the caret | iOS `caretRectForPosition:`; Android `CursorAnchorInfo` insertion marker; IBus `SetCursorLocation` | `cursor_area`, pushed | Exact, in logical pixels | A point. IBus received `w=0 h=0`. |
| 6 | Text position at a point | macOS `characterIndexForPoint:`; iOS `closestPositionToPoint:`, `closestPositionToPoint:withinRange:`, `characterRangeAtPoint:` | None | None in text-input-v3 | None |
| 7 | Replace a range with text | macOS `insertText:replacementRange:`; iOS `replaceRange:withText:`; Android `setComposingRegion` then `commitText`; web `textupdate` (`updateRangeStart`, `updateRangeEnd`) | `Ime::Commit(String)` at the caret (text-input-v3 says only "insert commit string with the cursor at its end"; what happens to a selection is not defined), plus `Ime::DeleteSurrounding { before_bytes, after_bytes }` measured from the selection's ends. A range away from the caret cannot be expressed. | Commit and delete-around arrive. They are applied in the protocol's order: delete first, then commit. | Commit only |
| 8 | Set composing text, with its own selection and the range it replaces | macOS `setMarkedText:selectedRange:replacementRange:`; iOS `setMarkedText:selectedRange:`; Android `setComposingText(text, newCursorPosition)`, `setComposingRegion` | `Ime::Preedit(String, Option<(usize, usize)>)` at the caret. There is no replacement range, so existing text cannot become composing text again. | Begin and end are exact | One position, and it was wrong in this run |
| 9 | Style of the composing text, such as clause underlines and the active clause | macOS `validAttributesForMarkedText` and the attributes of the marked string; iOS `markedTextStyle`; IBus preedit attributes; web `textformatupdate` | None: `Preedit` has no attributes | None in text-input-v3 version 1 | XIM sends feedback per character, and winit drops it |
| 10 | The app ends or cancels a composition | macOS `unmarkText`, `NSTextInputContext.discardMarkedText`; Android `finishComposingText` (and `InputMethodManager.restartInput`); IBus `Reset`; XIM `XmbResetIC` | None. The only reset is `ImeRequest::Disable` followed by `Enable`, which throws the composing text away. | Disable and enable, which discarded the composing text | Disable and enable, which recreates the input context |
| 11 | The IME moves the selection | iOS `setSelectedTextRange:`; Android `setSelection` | None | None in text-input-v3 | None |
| 12 | The app says the text or the caret changed for another reason | iOS `inputDelegate` `textWillChange:`, `textDidChange:`, `selectionWillChange:`, `selectionDidChange:`; Android `InputMethodManager.updateSelection`, `restartInput`; text-input-v3 `set_text_change_cause(other)` | `ImeRequest::Update` with new surrounding text and cursor area. The cause cannot be stated. | winit never sends `set_text_change_cause`, although the protocol says a client "must issue this request" whenever the text, caret or anchor changes for another reason. The compositor therefore takes every change as the input method's own (the protocol's default). The composition carried on across a caret move. | Only the cursor area moves |
| 13 | Content type: purpose, autocorrect, capitalisation, multiline | iOS `keyboardType`, `autocorrectionType`, `autocapitalizationType`, `returnKeyType`; Android `EditorInfo.inputType`, `imeOptions`; text-input-v3 `set_content_type`; IBus `SetContentType` | `ImeHint` and `ImePurpose`, pushed | Sent. GNOME keeps spellcheck and drops multiline on its way to IBus. | Dropped |
| 14 | Editing commands from the input system: new line, delete backward, move, the Return key's action | macOS `doCommandBySelector:`; iOS `insertText:("\n")`, `deleteBackward`; Android `performEditorAction`, `sendKeyEvent`, `deleteSurroundingTextInCodePoints` | None. Keys arrive as `KeyboardInput`, and the app maps them to actions itself. | Keys | Keys |
| 15 | Group several changes into one | Android `beginBatchEdit`, `endBatchEdit`; iOS `inputDelegate` brackets; text-input-v3 `done` | Partly: winit sends a Wayland `done` group as consecutive events with no marker at the end. It ignores the `done` serial. | Events with no end marker | Not applicable |
| 16 | How positions move through the text: document ends, offset arithmetic, words and sentences, writing direction | iOS `beginningOfDocument`, `endOfDocument`, `positionFromPosition:offset:`, `offsetFromPosition:toPosition:`, `comparePosition:toPosition:`, `tokenizer`, `baseWritingDirectionForPosition:inDirection:`; Android `getCursorCapsMode` | None | None | None |
| 17 | Whether input is wanted, and focus | iOS `canBecomeFirstResponder`; Android `onCreateInputConnection`; text-input-v3 `enable`, `disable`, `enter`, `leave` | `ImeRequest::Enable`, `Disable`; `Ime::Enabled`, `Ime::Disabled` | Works | Works |

What follows for the host contract (ticket #11):

- The contract can keep the document on the app side and let a host query it. On Linux the host answers by pushing
  after each change: the surrounding text excerpt with the selection, the caret rectangle and the content type.
  Nothing in the table forces the contract into winit's push-only shape.
- What arrives from winit can be written as replacements of a range around the caret: deletion around the selection
  first, then commit. That is the same path as typing (ADR 0007).
- Operations 3, 4 beyond one rectangle, 6, 8's replacement range, 9, 11 and 16 never happen on Linux through winit.
  If a part of the contract is used by Apple, Android and the web but never on Linux, the Linux host never calls it.
  The contract does not have to leave it out.
- On X11, operations 1, 2, 7's deletion and 13 do not happen. A host ability is needed, such as "the input system
  reads the text around the caret". Shared code should never infer it from the platform.

## The way out

Plain composing works on both servers, so nothing is blocked. For what is missing:

- **Wayland.** Almost none of the gap is winit's. text-input-v3 version 1 has no range queries, no composing style
  and no selection move. Only `set_text_change_cause` is left unused, and the protocol requires it. If a later phase needs it, the host can patch
  winit or send it beside winit. That would be one call, on the `zwp_text_input_v3` object winit already holds.
- **X11.** IBus has a full D-Bus interface, `org.freedesktop.IBus.InputContext`. It offers `SetSurroundingText`,
  `SetContentType`, `SetCursorLocation` with a size, `Reset` and the `DeleteSurroundingText` signal, and GTK's IBus
  module uses it under X11 instead of XIM. A Linux host that talks to IBus over D-Bus when the session runs IBus,
  and falls back to winit's XIM otherwise, would close rows 1, 2, 5, 7, 10 and 13 on X11. Fcitx 5 has its own D-Bus
  interface and would need the same work. GTK4's `GtkIMContext`, which `docs/research/rust-stack.md` suggests as a
  fallback host, is a heavier way to reach the same calls.
- None of this is needed for Phase 1 on Wayland, which is GNOME's default session.

## Not tried

- X11 apps on the GNOME Wayland desktop, through Xwayland. They use the same XIM path as Xvfb.
- Fcitx 5, and compositors other than Mutter, such as KWin and the wlroots compositors with `input-method-v2`.
- Moving the caret, and `Disable` then `Enable`, while composing on X11.
- winit 0.30.13. According to `docs/research/rust-stack.md`, it lacks surrounding text and `DeleteSurrounding`.
- Typing that a person sees. Keys were injected, and on Wayland every injection session briefly took focus away
  from the window. That caused the extra `Focused(false)` and `Focused(true)` events in the logs.

## Steps to repeat

The throwaway code is at `/var/tmp/notebook-rust/ticket-7/` and is not committed:

- `probe/`: the winit probe (`src/main.rs`, 174 lines). Build it with
  `CARGO_TARGET_DIR=/var/tmp/notebook-rust/ticket-7/target livetree task --heavy -- cargo build --manifest-path /var/tmp/notebook-rust/ticket-7/probe/Cargo.toml`.
  Its environment variables: `PROBE_SECONDS` sets how long it runs. `PROBE_ANCHOR` sets the first selection
  anchor. `PROBE_MOVE_AT` moves the caret to 0 at that second. `PROBE_RESET_AT` sends `Disable` then `Enable` at that
  second.
- `probe-engine.py`: the logging IBus engine. It registers itself as engine `probe` on the running IBus.
- `inject-wayland.py`: presses keysyms through `org.gnome.Mutter.RemoteDesktop` (`CreateSession`, `Start`,
  `NotifyKeyboardKeysym`).
- `run-wayland.sh`, `run-wayland-2.sh`, `run-wayland-3.sh` and `run-x11.sh`, each with an `-inner.sh` that runs inside
  `dbus-run-session`. They write logs to `out/<run>/`: `probe.log`, `engine.log` and `ibus-bus.log` (a
  `dbus-monitor` of IBus's bus).

To rebuild it from nothing:

1. `sudo apt-get install xdotool ibus-libpinyin`. GNOME Shell, IBus, Xvfb and the Wayland and xkbcommon libraries
   were already installed.
2. Wayland: point the `XDG_*` folders at a scratch directory, then run
   `dbus-run-session -- bash -c '…'`. That script starts
   `gnome-shell --wayland --headless --no-x11 --virtual-monitor 1280x800 --wayland-display nb-t7`, waits for
   `ibus address`, runs `ibus engine libpinyin`, starts the probe with `WAYLAND_DISPLAY=nb-t7`, and presses Escape to
   leave the overview that a new GNOME session opens. Without Escape the keys go to the overview's search field.
   It then presses `n i h a o space`, switches with `ibus engine probe`, and presses `p c s d s`. Add
   `WAYLAND_DEBUG=client` to the probe to see the text-input-v3 requests.
3. X11: in the same kind of private session, start `Xvfb :77`, then
   `ibus-daemon --xim --panel disable --replace`, then the probe with `DISPLAY=:77 XMODIFIERS=@im=ibus`. Focus it
   with `xdotool search --name ime-probe`, then `xdotool windowfocus --sync`, and press the same keys with
   `xdotool key`.
4. Run each script through `livetree task -- bash <script>` from a Git worktree.

## Sources

- winit 0.31.0-beta.4 source, from crates.io: `winit-core/src/window.rs` (`ImeRequest`, `ImeRequestData`,
  `ImeSurroundingText::MAX_TEXT_BYTES`, `ImeCapabilities`), `winit-core/src/event.rs` (`Ime`),
  `winit-wayland/src/seat/text_input/mod.rs` (binds `zwp_text_input_manager_v3` version 1 and applies `done` in the
  protocol's order), `winit-x11/src/window.rs` (`request_ime_update` uses only `cursor_area`),
  `winit-x11/src/ime/context.rs` (`set_area` sends `x + width, y + height` as the spot; the preedit draw callback
  drops the feedback).
- The text-input-v3 protocol, `wayland-protocols` 1.47 as installed: `/usr/share/wayland-protocols/unstable/text-input/text-input-unstable-v3.xml`.
- The logs of the runs above, in `/var/tmp/notebook-rust/ticket-7/out/`.
- `docs/research/rust-stack.md` for winit's state on other platforms and for winit 0.30.
