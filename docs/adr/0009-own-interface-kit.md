# Our own small interface kit

**Replaced** by ADR 0021, "The interface is a tree of views set up by functions". The kit stays our own and holds no
Notebook type; it is no longer a set of controls that each part of the app holds and calls by hand. ADR 0024 gives menus
and sheets on iOS and macOS to the platform.

The toolbar and its controls are our own, built from a small kit and drawn with the same code as the notebook view.
We chose this because the alternatives each take something the editor needs to own, and because controls we draw
ourselves look the same everywhere and can be tested without a screen.

## Considered options

- **A Rust interface framework** such as egui, iced or Slint. Each wants to own the window, the event loop and the
  text system, which collides with ADR 0005 and ADR 0007.
- **Each platform's native controls.** They feel right on their own platform, but they differ per platform, cannot
  be drawn in the same pass as the text, and cannot be tested without a screen.

## Consequences

- We build each control ourselves, and the kit stays small: it is not a general framework and will not grow into
  one.
- The kit holds no Notebook types, so another app could use it.
- The owner may later want native controls on iOS for some things, such as the toolbar. The host contract leaves
  room for that: a host could say it provides a native toolbar, and shared code would hand it the actions instead
  of drawing its own. This is listed in `docs/not-yet.md`.
