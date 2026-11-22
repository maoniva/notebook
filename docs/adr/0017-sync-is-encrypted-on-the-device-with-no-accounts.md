# Sync is encrypted on the device, with no accounts

Every notebook, note and block is encrypted on the device before it leaves, with a key that only the person's
devices hold, and a library has no sign-in. The server stores records it cannot read. We chose this because the
notes are private writing, and because a server that cannot read them is small, cheap to run on a free service and
easy to replace.

This is hard to undo: the record format, the way a device joins and what the server may know all follow from it.

## Considered options

- **Accounts with a sign-in, and a server that can read the notes.** Merging could then happen on the server, and
  a new device would need only a password. It puts the owner's notes in the hands of whoever runs the server.
- **Accounts with a sign-in, and encryption on the device.** The sign-in says who a person is but cannot carry the
  key, so the key would still have to be handed from device to device. It adds a service to build and host and
  takes nothing away.
- **A passkey that decrypts.** A passkey proves who someone is. Deriving a key from one needs a web domain tied to
  the app and does nothing on Linux.

## Consequences

- All merging happens on the device, against the last copy both sides agreed on. The server only stores records,
  numbers changes and refuses a write made against a stale copy.
- The server sees that a record exists, whether it is a notebook, a note or a block, its random id, its size, when
  it changed and which device wrote it. It sees no text, name or date.
- A device gets the key in one of three ways: from the system's synced keychain on Apple devices, where signing
  allows it; from a link code shown on a device that already has it; or from the recovery key.
- Losing every device, the synced keychain and the recovery key loses the library. Nobody can reset it.
- Anyone who can read the person's synced keychain can read the library.
