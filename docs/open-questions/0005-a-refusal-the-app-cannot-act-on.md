# What the sync status says for a refusal the app cannot act on

**Comes up again when:** it first happens on the owner's devices, or a contract scenario fails this way.

**The question:** the server may refuse for a reason the app can do nothing about, such as an `internal` failure that
is not the day's limit, or a `badRequest` caused by a bug. The sync status has no words for it.

**Where it stands:** it shows "Offline – changes will sync when you're connected" (`docs/design/sync.md`, "The sync
status"), which is not true. A further state, such as "Sync isn't working right now", was not added, since nobody
yet knows how often it happens or what a person could do.
