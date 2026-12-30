# Scrolling behind a dialog on a host that owns its scrollers

**Comes up again when:** a host that owns its scrollers, such as the Mac's or the iPhone's, shows a dialog the kit draws; or the host contract
gains a way to switch a scroller off for a while, for any other reason.

**The question:** a dialog takes every key and every press while it shows (`docs/design/components.md`, "The
dialog"). Should a wheel or a trackpad over its scrim also scroll nothing?

**What happens now:** no host that owns its scrollers shows a dialog the kit draws. Their dialogs are the platform's
own alerts, and a note's written day, the last dialog the kit drew there, is set in iOS's own calendar on the iPhone
(#1152) and in the calendar's panel on the Mac. The kit would still draw a dialog with no `Cancel` button there, or
one whose use wants the kit's version (#1169), and the app has none of either. Where the kit draws one:

- On Linux, where the app makes the scrolling, the app takes the scroll events and gives none to a scroll view while
  a dialog shows.
- On iOS the dialog answers `HitKind::Control` everywhere but over its field's text. A press the app takes there keeps
  the notebook's pan from beginning, but not a child scroller's, such as the note list's, which may scroll under the
  scrim. It was not tried.
- On the Mac, under a dialog the kit draws, the platform's scroll views take a wheel's and a trackpad's events before the app sees them, so the
  notebook and the note list still scroll under the scrim. Nothing can be pressed or typed there, and the dialog
  does not move.

- The kit's panel as a sheet with a finger (`docs/design/components.md`, "The panel") has a header that no scroller of
  its own covers. On a host that owns its scrollers a scroll that starts on it moves the page's scroller behind the
  sheet, out of sight. The test host showed it with a wheel (#810). A finger's pan that starts there scrolls nothing
  since #203: the app answers `HitKind::KeepsPans` over it (`docs/design/host-contract.md`, "What lies under a point").
  A dialog's scrim could answer the same, for a finger alone.

- On a host whose dialogs are the platform's own alerts (`docs/design/host-contract.md`, "Alerts the platform shows")
  the platform says what scrolls behind one. Nothing does, on the iPhone (#1107) or on the Mac, where a window with a
  sheet on it drops a wheel's scroll events (#1108, tried on macOS 26.6.2 over the notebook and the note list).

**Ways to stop it:**

- **A scroller with nothing to scroll over the whole app area**, set while a dialog shows. It needs no new call, but
  what an `NSScrollView` with no length does with a gesture along its axis was not tried: it may swallow it, bounce,
  or hand it to the scroll view under it.
- **A field of `Scroller` that says it takes no input now.** A change to the host contract and to every host, for
  one case.
- **Removing every scroller while a dialog shows** and setting them again after. The scroll bars would vanish and
  come back, and a momentum under way would be lost.

**Why it is put off:** macOS itself scrolls a window that is not the key window when the pointer is over it, so the
behaviour is not foreign there, nothing is lost by it, and each way to stop it costs a contract change or an
untried trick.
