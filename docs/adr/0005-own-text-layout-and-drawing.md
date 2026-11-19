# Our own text layout and drawing, behind thin hosts

The app lays out and draws all of its text itself, with the same code on every platform. A host supplies a window,
something to draw into, and input, and nothing else that a person sees. We chose this so that the same content in the
same text layout environment has the same note height everywhere, so that scrolling a very large notebook stays under
our control, and so that the editor is written once.

## Considered options

- **Each platform's own text view.** Input methods, accessibility and selection come free, but layout differs per
  platform, the editor is written once per platform, and a text view cannot hold a notebook of any size.
- **A web view,** as in the TypeScript editor. One codebase, but layout and scrolling belong to the browser, and
  that editor spent much of its effort working around both.
- **A ready-made cross-platform interface framework.** These want to own the text system and the event loop, which
  leaves no room for the editor we need.

## Consequences

- We rebuild what platforms give for free: the caret, selection, scrolling, input method support, accessibility and
  spell checking. Where a platform does one of these better than we can, the host does it and says so (see ADR 0006).
- The layout and drawing libraries are young. Each is wrapped by one crate of ours, and the renderer is chosen by
  measurement in Phase 0 and recorded in its own decision.
