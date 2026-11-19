# No async runtime

The core runs on plain threads that pass messages: one for the interface and one for storage. It does not use Rust's
`async` functions or a runtime such as tokio. The app's work is short and local, and async would spread into the
signature of every function it touches, add a large dependency and complicate the web and iOS builds.

This is hard to undo for the same reason it is worth avoiding: once functions are async, their callers are too.

## Considered options

- **An async runtime throughout.** It suits a program that waits on many network connections. This one waits on a
  local database and a screen.

## Consequences

- Nothing on the interface thread waits for storage, except once at launch while the window opens.
- Work that answers later, such as a save or a file dialog, is a message out and an event back.
- When sync arrives, its networking runs on its own thread. If it needs a runtime, that runtime stays inside that
  thread and the core does not change.
