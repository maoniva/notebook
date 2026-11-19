# The platform queries our text as a document

The app presents its text to the platform's input system as a document that the platform can ask about and change:
what is selected, what text surrounds the caret, where a range sits on screen, replace this range. It does not treat
input as a stream of finished key presses.

Chinese and Japanese input, dictation, autocorrect and the iPhone keyboard all work by asking about ranges and
replacing them. An editor built on key presses has to be rewritten along its whole input path to support them.

## Considered options

- **Key events, with input methods added afterwards.** Simple on a desktop with a Latin keyboard, and wrong
  everywhere else.
- **A hidden native text field that mirrors the content.** The platform's own field handles input, but keeping two
  copies of the text and the selection in step was a steady source of bugs in the TypeScript editor.

## Consequences

- The contract is designed against the input systems of iOS, macOS, Android, Linux and the web together, before any
  host is built.
- Typed text reaches the core as a replacement of a range, so typing and input methods share one path.
- How much of this the desktop windowing library supports is measured in Phase 0.
