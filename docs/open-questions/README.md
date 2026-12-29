# Open questions

Design questions that were raised, weighed and put off, one file each, numbered like the decision records. Each says
what would bring it up again. Remove a question's file when a decision record settles it.

This is not the list of things not built yet (`docs/not-yet.md`) and not the list of bugs (the issues).

| Question | Comes up again when |
|---|---|
| [0002 A shared compile cache for the Linux machine's checkouts](0002-shared-compile-cache.md) | Worktrees often start from a `Cargo.lock` the primary checkout has not built, or a compile cache learns to cache incremental builds |
| [0003 Presenting on macOS without display sync](0003-macos-present-without-display-sync.md) | A camera or a slow-motion video can show when a frame reaches the Mac's glass, or a frame no longer has to share a commit with the scroll view's move |
| [0004 Scrolling behind a dialog on a host that owns its scrollers](0004-scrolling-behind-a-dialog.md) | The owner scrolls the notebook under the dialog with a calendar on the Mac and minds it, or the host contract gains a way to switch a scroller off |
| [0005 The notebook's scroll bar beside the info sidebar](0005-notebook-scroll-bar-beside-the-info-sidebar.md) | The owner sees the scroll bar at the far edge of the open info sidebar on the Mac and wants it beside the text, or the interface kit draws scroll bars of its own |
| [0006 The window's width after a sidebar closes](0006-window-width-after-a-sidebar-closes.md) | The owner finds the window left wider than they made it after closing a sidebar, or a platform can shrink a window in step with a sidebar's spring |
| [0007 Running a transcription on the sync server](0007-running-a-transcription-on-the-sync-server.md) | Runs on the iPhone are often paused by the system, the owner wants to start a run and close the Mac, or the sync server is rewritten |
| [0013 Graphite in place of Ganesh](0013-graphite.md) | A new kind of display item or a view much heavier than today's, a raised Skia version, or a frame or first use budget that fails with Ganesh |
| [0014 Laying out on macOS before AppKit's display cycle](0014-macos-laying-out-before-appkits-display-cycle.md) | The owner types or scrolls in the Mac app on a display other than the main one, at another rate, and minds a stutter, or the macOS host moves the scroll view itself for a wheel's scroll |
| [0015 The iOS host's own warm-up views](0015-ios-warm-up-views.md) | The owner tries a first use on the iPhone and minds the notes sidebar's first opening or a touch that waits just after launch, or the app's warm-up views change for another host |
| [0016 Less motion when the platform asks for it](0016-reduced-motion.md) | The owner turns on reduced motion and minds a spring, a screen animates something large, or another app uses the kit's animation |
| [0017 A derive of our own that writes the stamping](0017-a-derive-for-the-stamping.md) | There are several models stamped into reactive values, or the hand-written stamping is wrong in a way the compiler did not catch |
| [0018 Handles checked by the compiler through lifetimes](0018-handles-checked-by-lifetimes.md) | A dead read is found by a person rather than a script, or the language gains a way to tie a value to a scope without lifetimes on every signature |
| [0019 The notes sidebar's own store](0019-the-notes-sidebar-own-store.md) | A value that only the notes sidebar reads and changes appears, its menus or dialogs come to keep which one is open, or other state, themselves, or the search text stops being emptied by actions of the root |
| [0020 Skipping a stamp with nothing changed](0020-skipping-a-stamp-with-nothing-changed.md) | After #539, the rest of a stamp grows past 0.3 ms a key, or the speed report counts more than two stamps a key |
| [0021 A note that came inside the selection Undo puts back](0021-a-note-that-came-inside-the-selection-undo-puts-back.md) | The owner loses text of a note from their other device by deleting right after an Undo, or Undo comes to keep more than one selection |
| [0022 Saved note heights when notebooks have their own look](0022-saved-note-heights-when-notebooks-have-their-own-look.md) | The interface for a notebook's own settings is built, or a library is seen opening with estimated note heights after a switch of notebooks |
| [0023 The first line under the status bar at a low note spacing](0023-the-first-line-under-the-status-bar.md) | The owner sets a low note spacing on the iPhone and minds the oldest note's first line, or a library of one short note is seen with its text under the status bar |
| [0024 Apple's spell checkers off the main thread](0024-apples-spell-checkers-off-the-main-thread.md) | A checker crashes or answers wrongly on its thread, or Apple says whether it may be called there |
| [0028 Frame layers](0028-frame-layers.md) | The app shows content that is expensive to draw, such as large images or blur, or an iPhone with a 120 Hz screen misses frames |
| [0029 Glass behind floating controls](0029-glass-behind-floating-controls.md) | The owner minds the floating controls beside native menus, an iPhone can be used to try things, or Apple's glass can see a Metal layer |
| [0030 Going to a note with the keyboard up](0030-going-to-a-note-with-the-keyboard-up.md) | The owner opens a note with the keyboard up and minds its end lying under it, or a touch screen shows the note list and the keyboard together |
| [0031 The height of the notes sidebar controls on the desktop](0031-height-of-the-notes-sidebar-controls-on-the-desktop.md) | The owner finds the notes sidebar controls too tall beside the info sidebar's, or the look of either sidebar's controls is changed |
