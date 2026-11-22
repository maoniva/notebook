# Open questions

Design questions that were raised, weighed and put off, one file each, numbered like the decision records. Each says
what would bring it up again. Remove a question's file when a decision record settles it.

This is not the list of things not built yet (`docs/not-yet.md`) and not the list of bugs (the issues).

| Question | Comes up again when |
|---|---|
| [0001 A parent pointer on each list item](0001-parent-pointer-on-list-items.md) | Indenting a long list item is slow in use, or merged indents break lists in use |
| [0002 A shared compile cache for the Linux machine's checkouts](0002-shared-compile-cache.md) | Worktrees often start from a `Cargo.lock` the primary checkout has not built, or a compile cache learns to cache incremental builds |
| [0003 Presenting on macOS without display sync](0003-macos-present-without-display-sync.md) | A camera or a slow-motion video can show when a frame reaches the Mac's glass, or a frame no longer has to share a commit with the scroll view's move |
| [0004 What the server does when the day's rows written run out](0004-the-days-write-limit.md) | The Worker is first deployed, or a run uses up the day's rows |
| [0005 What the sync status says for a refusal the app cannot act on](0005-a-refusal-the-app-cannot-act-on.md) | It first happens on the owner's devices, or a contract scenario fails this way |
| [0006 How long Cloudflare keeps a quiet socket open](0006-how-long-a-quiet-socket-stays-open.md) | The Worker is first deployed, or Cloudflare closes a socket in the owner's use |
