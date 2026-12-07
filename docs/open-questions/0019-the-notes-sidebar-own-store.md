# The notes sidebar's own store

**Comes up again when:** a value that only the notes sidebar reads and changes appears, such as a section of it that
opens and closes or a draft in a dialog it opens; a menu or dialog of the sidebar, which are kit overlays in the
sidebar's scope since #339 while the shell keeps which one is open, comes to keep that or other state of its own; or the
search text stops being emptied by actions of the root, such as New Note from the notebook view.

**The question:** #346 asked that the notes sidebar's search text, and whatever else belongs only to the sidebar, move
out of the interface model into a store in the sidebar's scope, as a proof of stores on a real screen. Its own rule,
written in `docs/design/components.md`, "Stores", keeps in the interface model anything more than one screen shares,
and says nothing outside a store changes it but its own actions.

**Why the search text stays in the interface model:**

- New Note empties it, and New Note is the root's action, sent by the notebook view's new note control, its key and
  the pull past the end as well as by the sidebar's button; Show Recently Deleted empties it too. A store would have
  to be changed from outside, which a store never is.
- The notebook view reads its changes: the found word's mark goes when the search text changes, and the shell moves
  the keyboard's focus off the search field when the text changes outside it.
- The root's search, a worker value on the storage thread made in the root's scope, reads it among its inputs, as it
  reads the current notebook and the note order.

**What else was looked for:** the rest of the sidebar's state is the shell's or the interface model's and is shared
in the same way: which notes the list shows (Recently Deleted is opened from a menu and by the notebook's actions), the
note order (it orders the notebook view too), the marked, revealed and glided rows (they follow the notebook view),
and the note order menu's being open (the menus are still the shell's wrapped controls). The sidebar holds no value
today that a script could see move without the behaviour changing.

**Decided for now** (#346): the notes sidebar keeps no store, and the store page of `ControlsApp` is the proof of
stores. The sidebar's scripts are unchanged, since nothing of it moved.
