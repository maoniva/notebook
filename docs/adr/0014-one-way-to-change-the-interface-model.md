# One way to change the interface model: applying an action

The app keeps an interface model: what it holds about what the person is doing that is not content (the glossary's
**Interface model**). Five rules govern it, which the owner settled on 20 November 2026 (spec #87):

1. **The interface only sends out actions.** Keys, the toolbar, the platform's text input calls, pointer gestures,
   replies from host services and focus are input. The interface turns input into actions, and does nothing else
   with it: typing "a" is input, and "type a over the selection" is the action it produces.
2. **Applying an action changes the interface model, produces an edit, or both.** One function applies every
   action. It reads the loaded blocks and their layouts and gives back the edits to make and what to ask of the
   host; it never writes to the library itself.
3. **The document changes only through edits, and an edit makes a patch.** ADR 0003 stands unchanged.
4. **The interface model changes only when an action is applied, whoever sends it.** There is no back door: a paste
   arriving from the clipboard, the window gaining focus and the caret placed at launch are actions too.
5. **Drawing a frame changes neither model.** What depends only on time, such as the caret's blink phase, is worked
   out when drawing. What moves with time, such as momentum, edge scrolling and the toolbar's place, advances in a
   step before drawing.
   Since #331 a screen draws through `&mut` to keep the record of the frame drawn, so a test in
   `notebook-app/tests/drawing.rs` holds this rule, not the type.

`docs/design/interface-model.md` holds the design: the model's fields, the interface of applying an action, every
action, what each input turns into, what stays outside the model, and the stages of the move.

**Why.** Before this, the state of the interface was 47 fields of `NotebookApp` and structs in four other crates,
changed directly by about 145 functions. The selection was set from 14 places in 8 files and an undo step ended from
7. A rule such as "when does the toolbar show" had no one home, and two of the round's bugs came from two parts of
the app each working out the same thing. With one function that applies an action, a rule about the interface has
one home and is tested with no host and no window: an action, a model and loaded blocks go in, and the model
afterwards, the edits and the asks are compared with literals.

## Considered options

- **Widen nothing and leave the state where it is.** No move, and every script keeps passing for free. But the
  selection would still be set from 14 places, each with its own idea of what else changes with it: whether the
  typing format is let go of, whether the undo step ends, whether the toolbar shows, whether the platform is told.
  The toolbar's rules for the iPhone and the mouse (tickets #98 and #99) would be spread over the same places again,
  and a new input would be a new back door.
- **Put the scrolled place and the state of controls in the model too**, so that the model is everything on
  screen. Then every scroll event, every frame of momentum and every hover would be an action, applied and recorded
  as one. Scrolling has budgets per frame, the kit's scroll view owns its own momentum and bounce (ticket #102), and
  a host with its own scroller reports where it is whether or not the app asked. What only a control or the
  notebook view uses is better kept where it is used, as long as no rule about the interface reads it.
- **Let applying an action write to the open library**, so that it plans and applies the edit in one go. The shell
  would be thinner, but applying an action would need storage to test, and the library, its undo steps and the
  layouts would be changed from inside a function that should only decide.

## Consequences

- The interface model's fields are private to the crate that applies actions, and applying an action is the only
  method that takes it mutably. The rule is enforced by the type, not by review.
- Applying an action is pure: the same action on the same model and the same loaded blocks gives the same model,
  edits and asks. The ids of new blocks and notes are handed to it, as time and randomness are everywhere else.
- An action that needs blocks that are not loaded says which, changing nothing, and the app reads them and applies
  it again. Only the app waits for storage.
- Scripts keep driving the app through host events and never send actions, so they test the turning of input into
  actions as well as applying them.
- Sync, when it comes, applies a patch that another device planned; if that patch moves the selection, the move
  is an action.
