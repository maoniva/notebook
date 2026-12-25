# The Mac's spell checker off the main thread

`docs/design/spelling.md` has the macOS host ask `NSSpellChecker` for corrected words and suggestions on a thread of its
own. On the main thread a corrected word took up to 13.5 ms and suggestions up to 45, and a frame has 16
(`docs/research/spelling.md`).

## The question

Is the shared `NSSpellChecker` safe to call off the main thread? Apple's documentation does not say so.

## What was weighed

- **Off the main thread**, which was chosen. 1,000 corrected words asked for there, while the main thread checked
  blocks, all matched the main thread's answers. One Mac and one version of macOS were tried.
- **On the main thread between frames.** It is safe by AppKit's usual rule, and a slow answer then costs a frame while
  the person types.

## What would bring it up again

A crash or a wrong answer in the checker on that thread, a warning of the main thread checker, or a word from Apple
either way. The macOS host then asks on the main thread between frames, never within a key's own turn; nothing else
changes.
