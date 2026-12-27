# Sync

How a library's copies on the person's devices are kept the same: the records the server stores, how the device
encrypts them, the tables that remember what was sent and agreed, pushing and pulling, the merge rules, deleting,
joining a library, the sync thread and the crates, the sync status, what changes in the server, and the tests. It is
the design note Phase 3's spec rests on (ticket #146), written before any of its code.

The owner's decisions of 22 November 2026 govern it (`docs/research/README.md` lists the research behind them):
sync is always on; a device gets the library key only through iCloud Keychain; a device holding the key is admitted
by a proof derived from it; a device that finds no key starts a library of its own at once, and every device settles
on the oldest library; an edit that meets a permanent delete brings the record back under the same ids; the server is
the Solid rewrite's Worker, copied in TypeScript (ADR 0018), with the changes listed under "The server".

The design is fresh (ADR 0001). The Worker and Solid's client (`~/code/notebook`, `origin/rewrite/solid`) were read
for every byte the Rust client must match; where this note agrees with Solid, the reason given here is the reason.

ADR 0017 says a device gets the key in three ways; for now there is one, iCloud Keychain, and the other two are rows
in `docs/not-yet.md`. ADR 0012 gains one named wait ("Applying a slice"). ADR 0008 holds: sync adds two plain
threads and no runtime. `docs/architecture.md` gains the crates, layers and threads below when their code lands.

The owner decided on 22 November 2026, after this note was first written, that the sync engine must be replaceable
without changing the app, the editor, the library's own behaviour or the sidebars (ADR 0019). The app sees sync only
through the sync contract ("The sync contract"); the merge happens in the engine alone ("Applying a slice"); and the
engine's tables are its own, in the library file ("The tables sync adds"). "What replacing the engine would consist
of" says what that buys.

**What this note assumes of Phase 2's tables.** Sync assumes that after Phase 2:

- a note has a **deleted** state, absent or the time in milliseconds it was moved to Recently Deleted, and moving a
  note there or back changes no block and not its modified time;
- a note has an optional **written** day, set by hand, which changes no block and not its modified time;
- a permanent delete removes the note's row, and its blocks with it;
- notebook names are unique without regard to case, by one comparison that `notebook-store` owns;
- moving a note to another notebook changes the note's notebook and nothing else of it; copying and duplicating make
  new ids;
- the chosen note order, the current notebook, the sidebars and whether dates read as relative are in tables of their
  own, which sync leaves alone, as are the text size, the viewport anchor and the window's place.

Checked against `docs/design/storage.md` after Phase 2 by #151: every point holds, as that note's "What sync will
need" says point by point. The deleted state is `notes.deleted` and the written day `notes.written`; the comparison
of names is SQLite's `NOCASE`, which folds only the letters A to Z, and `notebook-model`'s `same_notebook_name` makes
the same one, which the merge must use.

## What syncs

| Syncs | Stays on the device |
|---|---|
| Notebooks: name, created | The chosen note order, the current notebook |
| Notes: notebook, created, modified, written, deleted | The sidebars' widths and whether each is open, relative dates |
| Blocks: note, order key, kind, checked, indent, text, formats | The text size and the appearance mode, the viewport anchor, the window's place |
| The library's values of the settings that go to every device or to each platform, and a notebook's own (#196; `docs/design/settings.md`, "Records") | What a setting kept on this device is set to, and which settings are kept |
| The words the person ignored (#960) | The words the platform was told to learn, which are in its own dictionary |
| | Saved note heights, layout environments and every other rebuildable value |

What stays is the person's own state on one device, or worked out from blocks. Sending it would make one device's
window or scroll fight another's.

## Records

### Names

Each notebook, note and block is one record, named after its kind and its id, and so are the library's settings
and its ignored words:

| Kind | Record name | Server's `kind` |
|---|---|---|
| Notebook | `notebook.<id>` | `notebook` |
| Note | `note.<id>` | `note` |
| Block | `block.<id>` | `block` |
| The library's settings (#196) | `settings.00000000-0000-0000-0000-000000000000` | `settings` |
| The library's ignored words (#960) | `ignoredwords.00000000-0000-0000-0000-000000000000` | `ignoredwords` |

`<id>` is the 16-byte id (`docs/design/storage.md`, "Ids and row numbers") written as a UUID in lowercase
hexadecimal with hyphens, 8-4-4-4-12, such as `block.0190a4b2-6c00-7000-8000-000000000001`. The Worker allows names of
up to 160 characters of `A-Za-z0-9._:-` whose first is a letter or a digit, and kinds of up to 16 of `a-z0-9` whose
first is a letter; the longest name here is 49.

- **Glossary words, not abbreviations.** `nb.` and `blk.` save five bytes a record; the name is in every request and
  log, and a reader should not need a key to it.
- **The id's usual text form**, so a record name and an id in a test or a log read alike.
- **One record for every ignored word together**, under the same name in every library, as the settings have. A record for
  each word would need a name made from the word, and the server reads names.
- **One record per notebook, note and block, and one for the library's settings.** A notebook's own settings ride on
  its record. The id of the library's settings is the same in every library, so two libraries that join merge theirs;
  `settings.` before any other id names nothing. A block names its note and a note its notebook, in
  the payload. Nothing else links them, so a record changes only when its own content does.
- **No parent.** The Worker carries an optional sealed `parent`; the client always sends `null`. The payload already
  names the note or notebook, and a second copy would be a second thing to keep equal.
- **The writer is the device id** (below). Echoes are told by version; the client reads the writer only to know a
  push of its own whose reply it never stored ("A lost reply").

### Payloads

A payload is the plaintext of a record, before sealing. It is binary, with a fixed order of fields, so that the same
content gives the same bytes on every device and every time it is rebuilt. That matters because the last agreed
payload is kept as bytes (`sync_records.base`, below): a record whose payload rebuilt from its row equals its base
has nothing to send, and comparing bytes needs no decoding.

The rules for every payload:

- **Byte 0 is the payload format**: `0x04` for the library's ignored words (#960), `0x03` for the library's settings and for a notebook that holds a synced value of a
  setting (#196), `0x02` for a block whose kind is dash (#696), and `0x01` for every other payload.
  A block's fields are laid out alike in formats 1 and 2. A build from before the dash reads format 1 alone, so it passes over the dashes
  and goes on with everything else; it drops them until #276 holds them (`docs/not-yet.md`), so both of a person's
  devices are updated together. Each content has one format, so a dash in format 1, anything but a dash in
  format 2, or a notebook with no entry in format 3, is unreadable. The next change to a payload takes format 5, which
  this build's tests use for what an older build sees of a newer format. A build from before the ignored words names no
  record `ignoredwords`, so it passes over theirs, whatever its format, and never writes it.
- **A reader that finds a higher number than it knows** holds the record as written in a newer format ("Records that
  cannot be read"); one that finds `0x00` or a payload that breaks any rule below holds it as unreadable.
- **Numbers are little-endian**, as the spans in storage are. Times are signed 64-bit whole milliseconds since the
  Unix epoch in UTC, as storage keeps them. A day is a signed 32-bit count of days since 1970-01-01.
- **Ids are their 16 bytes.**
- **Text is UTF-8** with a 32-bit length in bytes before it (ADR 0004). A text offset is in UTF-8 bytes.
- **An optional field has a bit in a flags byte** and follows only when its bit is set. Bits not named are 0.
- **Nothing follows the last field.** A payload with bytes left over is unreadable.

A payload is decoded into `notebook-model`'s values, so it must also pass every rule a model value checks, such as a
kind from 0 to 6, an indent from 0 to 8, text with no NUL, and spans in their canonical form.

**Notebook**:

| Bytes | Field |
|---|---|
| 0 | format, `01` |
| 1–8 | created |
| 9–12 | name length `n` |
| 13 … 12+`n` | name, UTF-8 |

The notebook "Journal", created at 1,795,392,000,000 (23 November 2026, 00:00 UTC), is 20 bytes:
`01 00d0b305a2010000 07000000 4a6f75726e616c`.

A notebook that holds a synced value of a setting, set or cleared, is written in format `03`: the same fields, then how
many entries it holds in 16 bits, then the entries. The library's settings are format `03`, the count and the entries.
`docs/design/settings.md`, "Records", lays an entry out and gives a literal of 68 bytes.

**Ignored words**:

| Bytes | Field |
|---|---|
| 0 | format, `04` |
| 1–4 | how many words, 32-bit |
| next, for each word | its length in bytes, 32-bit, and the word, UTF-8 |

The words are in the order of their bytes, each once and none empty, so the same words give the same bytes on every
device; any other order is unreadable. "Teh" and "recieve" are 23 bytes:
`04 02000000 03000000 546568 07000000 72656369657665`.

**Note**:

| Bytes | Field |
|---|---|
| 0 | format, `01` |
| 1–16 | notebook id |
| 17–24 | created |
| 25–32 | modified |
| 33 | flags: 1 written is set, 2 deleted |
| next 4, if flag 1 | written, a day |
| next 8, if flag 2 | deleted, the time it was moved to Recently Deleted |

The note of notebook `0190a4b2-6c00-7000-8000-000000000003`, created at 1,795,392,000,000, modified a minute later,
written on 22 November 2026 (day 20,779) and not deleted, is 38 bytes:
`01 0190a4b26c0070008000000000000003 00d0b305a2010000 60bab405a2010000 01 2b510000`.

**Block**:

| Bytes | Field |
|---|---|
| 0 | format, `01`, or `02` when the kind is dash |
| 1–16 | note id |
| 17 | kind, the numbers of `docs/design/storage.md` ("How a block is stored") |
| 18 | flags: 1 checked |
| 19 | indent |
| 20–21 | order key length `k`, 16-bit |
| 22 … 21+`k` | order key |
| next 4 | text length `t` |
| next `t` | text, UTF-8 |
| next 4 | spans length in bytes, a multiple of 9 |
| next | spans: the 9-byte records of `docs/design/storage.md`, in their canonical form |

The block in note `0190a4b2-6c00-7000-8000-000000000002`, a body block at indent 0 with the order key `80` and the
text `Hello world`, bold on `Hello`, is 51 bytes:
`01 0190a4b26c0070008000000000000002 00 00 00 0100 80 0b000000 48656c6c6f20776f726c64 09000000 000000000500000001`.
The same block as a dash differs in two bytes, the format and the kind:
`02 0190a4b26c0070008000000000000002 06 00 00 0100 80 0b000000 48656c6c6f20776f726c64 09000000 000000000500000001`.

- **Spans keep storage's bytes,** so a block's spans go from row to payload with no conversion, and the canonical form
  storage already demands makes the payload canonical too.
- **A block carries no times.** Its note's modified time says when the note changed; nothing reads a block's own.
- **A checked flag on a block that is not a checkbox list item is unreadable**, as storage's `CHECK` refuses it.
- **Binary, not JSON.** JSON would need sorted keys, one way of writing each number and each escape, and a parser
  that refuses the rest, to be canonical. A fixed layout is canonical by construction, about half the size, and
  readable in a test as a literal. The server never reads a payload, so nothing outside this client depends on its form.

`notebook-sync` owns the encoding: one function from a row's values to bytes and one back, tested with every literal
above and with generated values that round-trip byte for byte.

### Records that cannot be read

A pulled record is **held** instead of applied when it fails to open (its envelope does not authenticate), when its
payload breaks a rule above, when its format is newer, or when it names a note or notebook this device does not have.
Holding means a row in `sync_held` (below); everything else keeps syncing, and the pull's cursor moves on.

- **Cannot be read** (failed to open, or broke a rule): retried by name (`POST /lib/:id/records`, 64 names at a time)
  at the end of every round, oldest attempt first, so one bad record cannot starve the others.
- **Newer format**: kept on the server as it is and never overwritten. This device sends no save for that name, and a
  local edit to it stays waiting. Retried once the app's payload format changes, which a new version of the app does.
- **Waits for its note or notebook**: retried when that record arrives or is pulled again.

A held record leaves `sync_held` when it is applied, or when the server says it is deleted or not found.

## The library key and the device

Every value below was checked byte for byte against the Worker (`services/sync/src`) and Solid's client
(`packages/sync-client/src/Crypto`, `Protocol`, `Account/Admission.ts`, `Transport/Session.ts`) at the tip of
`origin/rewrite/solid`. The vectors in "Test vectors" were computed with Node's own `crypto` from these rules, and
the two that Solid's tests hold as literals agree with them.

### The library key

**The library key is 16 random bytes** made by the device that starts the library, with the library's id: a UUID of
version 7 made from the time and random bytes, as every other id is. The server knows the id and never the key.

It is kept in the host's key store (below) as one item per library: the account is the library id written in
unpadded base64url, 22 characters (the Worker's form), and the value is 17 bytes, `01` followed by the key. The
version byte lets a later form of the item, such as one that names a server, be told apart.

### Derived keys

All are HKDF with SHA-256 (RFC 5869), 32 bytes long. Strings are their UTF-8 bytes.

| Key | Input key | Salt | Info |
|---|---|---|---|
| Sealing root | the library key (16 bytes) | `notebook/root/v1` followed by the library id's 16 bytes | `library` |
| Payload subkey | the sealing root | `notebook/v1` | `payload` |
| Device subkey | the sealing root | `notebook/v1` | `device` |
| Admission proof `P_n` | the library key | `notebook/root/v1` followed by the library id's 16 bytes | `recovery` followed by `n` as 4 bytes, big-endian (12 bytes) |

- **The library id is in the salt,** so two libraries never share a key even if two keys were ever equal, and a
  record sealed in one library does not open in another.
- **One subkey per use.** A payload and a device's name are sealed under different keys, so neither can be passed
  off as the other. Solid also derived `parent`, `photo`, `pref` and `secret`; nothing here uses them, and their
  names stay reserved.
- **`recovery` stays the info string** of the admission proof, though the recovery key is not built, because the
  Worker's verifier for a library is made from it at the claim (below). Changing it would change no security and
  would break the vectors.

### The envelope

Every sealed value is `01 ‖ nonce (12 bytes) ‖ AES-256-GCM ciphertext ‖ tag (16 bytes)`: 29 bytes longer than its
plaintext.

| Sealed value | Subkey | Associated data |
|---|---|---|
| A record's payload | payload | the record name, UTF-8 |
| The device's label | device | the device id, UTF-8 (43 characters) |

- **The record name is the associated data,** so the server cannot move a payload from one record to another: it
  fails to open under any other name.
- **The nonce is 12 random bytes,** passed in by the caller, so a test seals with a fixed nonce. Random nonces stay
  within AES-GCM's limit of 2^32 seals per key far past any library's life.
- **A first byte other than `01`, or fewer than 29 bytes,** fails to open, as does any tampering.

### The device key and the session

- **Each device has its own key**, an ECDSA P-256 key pair it makes once. It is kept in the host's key store as an
  item that stays on the device. It is not in the library file, so a library file copied to another device (as
  `tools/install-mac.sh` does) does not carry this device's identity with it.
- **The device id** is the SHA-256 of the public key's SPKI encoding (91 bytes: the fixed prefix
  `3059301306072a8648ce3d020106082a8648ce3d030107034200` and the 65-byte uncompressed point), in unpadded base64url:
  43 characters. The Worker checks that the id is that hash.
- **The label** is a device name sealed under the device subkey. The Worker requires one of 1 to 256 bytes; device
  names are not built, so the label is the empty name sealed, 29 bytes. It tells the server nothing.
- **Signing in** is two requests. `POST /lib/:id/auth/challenge {deviceID}` answers 32 random bytes `nonce`, single
  use and good for 60 seconds. The device signs `notebook/auth/v1 ‖ the library id's 22 characters ‖ nonce` (70
  bytes) with ECDSA P-256 and SHA-256 and sends the signature as `r ‖ s`, 64 bytes, to `POST /lib/:id/auth/session
  {deviceID, nonce, signature}`, which answers a token good for 7 days.
- **The token is kept in the library file** with its expiry (`sync_library`), and used until a day before it expires
  or until a request is refused `unauthorized`, when the device signs in again once. Keeping it, rather than signing
  in at every launch as Solid did, means a launch costs no rows written on the server. The token gives no more than
  the device key, which the same device holds.

### Admission

A device that holds a library's key and is not yet one of its devices admits itself, with no approval anywhere:

1. `GET /lib/:id/recovery` answers `{counter: n}`.
2. `POST /lib/:id/recover {device: {deviceID, label, signPub}, proof: P_n, nextVerifier: SHA-256(P_(n+1))}`. The
   server admits the device when `SHA-256(proof)` equals the verifier it holds, compared in constant time, then
   stores `nextVerifier` and answers `{counter: n + 1}`.
3. A refusal `notFound` with the counter moved since step 1 means another device was admitted at the same moment:
   read the counter again and try once more. `notFound` with the counter unchanged means the proof is wrong, or the
   library does not exist.

The device that starts a library claims it with `POST /lib/:id/claim {device, verifier: SHA-256(P_0)}`, which
answers `{libraryID, generation: 1}`, and answers the same again to any device the library has admitted, the one
that made it among them, so a lost reply is retried; a device it has not admitted is refused `libraryExists`.

**Each proof works once.** Every device with the key can work out every `P_n`, so a device is never shut out; but a
proof that crosses the network, or lands in a log, cannot admit anyone after it is used. This is the Worker's
recovery route unchanged, and it costs one request and one row a device.

Admission happens when a device first joins a library, and again whenever signing in answers `notLinked`, such as
after its device key was lost and remade.

### Test vectors

The library id `00 01 … 0f` (`AAECAwQFBgcICQoLDA0ODw`) and the library key `10 11 … 1f`:

| Value | Bytes |
|---|---|
| Sealing root | `f5db0e37c59f5065949de6a54352153ce774aa52c886699ca076e73e6e686e07` (Solid's literal) |
| `P_0` | `0782756a194a9b058fe664d084a3d8d4235ba3d52d55c728ad78471b73d4f236` (Solid's literal) |
| SHA-256(`P_0`), the claim's verifier | `692d089e184ffdbd1dca58047d7a75b2e968eec9821e4cf4cc41aed444f5bb0e` |
| `P_1` | `aaaad4a4e568b165b86f31b25f855ac636988b27e527f48c562e856ce584aeb4` |
| SHA-256(`P_1`) | `d3fd21126e10415274efdff1a7b153ed3ef3bb90ed298d9c07356fc95314b737` |
| Payload subkey | `c424686a75604d5fa4f50e50c19759589d3ac5ac8e7ee20511f86475c1c351e7` |
| Device subkey | `739dda5340ee2e6116069117df01e31a3225a65976fd2e7bfb34968e75feeab9` |
| The block payload above, sealed with the nonce `07` × 12 under the name `block.0190a4b2-6c00-7000-8000-000000000001` (80 bytes) | `01070707070707070707070707092d78d17bf09cee5086ce429a6b320536d54bac32ee35e0dec8feec6da699acfa4c17141f9c2bb29d310232ee780a2eac93469402d9f88b4779a12a3d1f2c0761bd7a` |

The library key `10 11 … 1f` with the library id `20 21 … 2f` gives the sealing root
`48f73b76d892c7bb2f55339be70d3b69e20381256d917ab31ad6f41c56bc345e` (Solid's literal).

The device key whose private scalar is `c9afa9d845ba75166b5c215767b1d6934e50c3db36e89b127b8a622b120f6721` (RFC 6979's
P-256 example):

| Value | Bytes |
|---|---|
| SPKI | `3059301306072a8648ce3d020106082a8648ce3d0301070342000460fed4ba255a9d31c961eb74c6356d68c049b8923b61fa6ce669622e60f29fb67903fe1008b8bc99a41ae9e95628bc64f2f1b20c2d7e9f5177a3c294d4462299` |
| Device id | `Wnp4zKSg9CDZvGK7Zpw8J1njn3I9OuENy-DwgVoH7NQ` |
| Its label, the empty name sealed with the nonce `07` × 12 | `01070707070707070707070707b8eebfc12942157e2d84001a6f2f62f8` |
| The message signed for the library above and the nonce `00 01 … 1f` | `6e6f7465626f6f6b2f617574682f763141414543417751464267634943516f4c4441304f4477000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f` |
| A signature of it that WebCrypto's verify accepts (ECDSA signatures are random, so the test checks this one verifies, and that one the Rust code makes verifies) | `50ec60bd8bf6e948b7a9d86f2275499183b21718da1c37ee4fe870b238f8e0e2037a5fc12d04004ee71a6c066c47e1540b6da0674c65d499d3513e86ddee019d` |

The Solid tests to port beside these:

| File | What it holds |
|---|---|
| `packages/sync-client/test/Crypto/LibraryKeys.test.ts` | The three literals above; a record sealed in one library does not open in another with the same key |
| `packages/sync-client/test/Crypto/Envelope.test.ts` | `hello` sealed is 34 bytes starting `01`; a flipped byte, another name, another subkey, another library, version byte `02` and an envelope cut to 28 bytes all fail; each subkey checked against an HKDF and AES-GCM worked out apart |
| `packages/sync-client/test/Protocol/Base64Url.test.ts` | `[] ""`, `[0] "AA"`, `[0,1] "AAE"`, `[0,1,2] "AAEC"`, `[251,255,191] "-_-_"`; `AA==`, `AA+/`, `A`, `AB`, `AAF` refused |
| `packages/sync-client/test/Protocol/Messages.test.ts`, `Routes.test.ts` | JSON bodies with bytes as base64url, unknown fields and tags refused, every route and its path |
| `services/sync/test/Auth.test.ts`, lines 43–128 | The claim and its retry; a key whose hash is not the device id refused; a challenge single use and bound to its device; a signature over another library's message refused; an unknown device `notLinked` |
| `services/sync/test/AuthExpiry.test.ts` | A challenge lives 60 s and a session 7 days, to the millisecond |
| `services/sync/test/Recovery.test.ts`, `packages/sync-client/test/Account/Recovery.test.ts` (first two tests) | A proof admits a device and moves the counter; a used proof is refused and the next works; a wrong proof leaves the counter |

`sync-protocol` holds the rules of these tests that need no server: the vectors, base64url, the bodies, the envelope,
a key whose hash is not the device id, a signature over another library's message, the lifetimes of a challenge and a
session, and a proof against its verifier and the next. What the server keeps between requests, such as the claim's
retry, a challenge used once and bound to its device, `notLinked`, and a counter that moves, is tested on
`sync-test-server` and the Worker by the contract scenarios under "Testing".

## Talking to the server

Every body is JSON; bytes travel as unpadded base64url. The Worker refuses a body with a field it does not know, so
the client sends exactly these fields (after the changes in "The server"):

| Request | Body | Reply |
|---|---|---|
| `POST /lib/:id/claim` | `{device, verifier}` | `{libraryID, generation}` |
| `GET /lib/:id/recovery` | | `{counter}` |
| `POST /lib/:id/recover` | `{device, proof, nextVerifier}` | `{counter}` |
| `POST /lib/:id/auth/challenge`, `…/auth/session` | as above | `{nonce, expiresAt}`, `{token, expiresAt}` |
| `GET /lib/:id/prepare` | | `{libraryID, generation, deviceID}` |
| `POST /lib/:id/pull` | `{cursor: {generation, seq, floor}}` | `{records, deletions, cursor, moreComing}` |
| `POST /lib/:id/records` | `{generation, names}` | `{results}` |
| `POST /lib/:id/push` | `{generation, saves: [{name, kind, parent, writer, expectedVersion, payload}], deletions: [{name, expectedVersion}]}` | `{results}` |
| `DELETE /lib/:id` | | `{ok}` |
| `GET /lib/:id/socket` | first frame `{"type":"hello","token":…}` | `ready`, `changesAvailable`, `libraryDeleted`, `unauthorized` |

- **Refusals** are `{error}` with the HTTP status of each: `badRequest` (400, with a `message`), `unauthorized`,
  and `notLinked` (401), `notFound` (404), `generationMismatch` (409, with the `generation`), `libraryExists` (409),
  `cursorExpired` (410), `tooLarge` (413), `retry` (429, with `retryAfter` in seconds, 1 to 86,400), `internal`
  (500) and `quotaExceeded` (507). `blobExists` and `deviceRevoked` are cut with the blobs and the revoke route.
- **The admission counter is at most 4,294,967,295**, since a proof's info holds it in four bytes; a reply with a
  larger counter is refused as a body that breaks the protocol.
- **A version is the server's sequence number** of the write that made it. A save with `expectedVersion: null`
  creates; with a version it updates and conflicts with any other live version. A deletion with a version conflicts
  with any other live version; with `expectedVersion: null` it deletes the live record whatever its version, and of
  a record that is missing or already deleted it answers `deleted`. The client sends a deletion with null when it
  holds no version for the record, as after `generationMismatch`, when the pull from the start forgets every
  version and keeps every base.
- **Limits the client keeps**: at most 400 records and 2,000,000 bytes of sealed payloads in one push, below the
  Worker's 400 and 2,097,152, as Solid kept them; a sealed payload of at most 1,048,576 bytes.
- **Every request** carries `User-Agent: NotebookRust/<version> (sync)`. `workers.dev` refuses some libraries'
  default agents with error 1010 before the Worker runs (`docs/research/cloudflare-free-plan.md`, section 5).
- **Timeouts**: 10 s to connect and 30 s for a request.
- **The socket** sends `{"type":"ping"}` every 30 s, which the Worker answers without waking, so Cloudflare does
  not close a quiet socket.
- **The server's address** is built into the program, from `config/sync-server` that the setup script writes, and a
  developer build reads `NOTEBOOK_SYNC_SERVER` first, such as `http://127.0.0.1:8787` for the local Worker. A program
  built with no address syncs nothing and holds no sync status. `notebook-sync-net`'s `SyncServerAddress::for_program`
  reads both: the address built in is `NOTEBOOK_BUILT_IN_SYNC_SERVER` as the build found it, which a build asked for
  the address sets from `config/sync-server`, and `NOTEBOOK_SYNC_SERVER` is read at launch only in a debug build,
  where a blank one leaves the address built in. `SyncServerAddress::for_build` makes the choice from the two
  addresses and the kind of build. The bundle and install scripts build with no address unless they are asked for
  one, so the owner's real library on the Mac is first synced only when the owner says so.

## The tables sync adds

Sync keeps its state in the library file, so that what is queued, agreed and applied is written in the same
transaction as the notebooks, notes and blocks it is about. The tables have two owners (ADR 0019):

| Tables | Owner | What they hold |
|---|---|---|
| `unsynced_changes`, `unsynced_change_numbers`, and the triggers that fill them | `notebook-store` | The **change queue**: which notebooks, notes and blocks changed on this device and have not been settled, and whether the library's settings or its ignored words did |
| `sync_library`, `sync_records`, `sync_held` | the sync engine, `notebook-sync` | This engine's own state: its library, what it and the server agreed on, and what it could not read |

Storage knows that content changed. It knows no record name, payload, version, base, cursor, library or server,
and none of the merge rules: those are this engine's, and `notebook-store` holds no statement that names a `sync_`
table.

### The change queue, which is storage's

```sql
CREATE TABLE unsynced_changes (
    content_kind INTEGER NOT NULL CHECK (content_kind BETWEEN 0 AND 4),
    id BLOB NOT NULL CHECK (length(id) = 16),
    change_number INTEGER NOT NULL,
    PRIMARY KEY (content_kind, id)
) STRICT, WITHOUT ROWID;

CREATE UNIQUE INDEX unsynced_changes_in_order ON unsynced_changes (change_number);

CREATE TABLE unsynced_change_numbers (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    next_change_number INTEGER NOT NULL DEFAULT 1
) STRICT;
INSERT INTO unsynced_change_numbers (only_row) VALUES (1);
```

`content_kind` is 0 for a notebook, 1 for a note, 2 for a block, 3 for the library's settings and 4 for its ignored
words, both with an id of 16 zero bytes, fixed forever as storage's kinds are. A synced value of a notebook's queues the notebook. One row
for each notebook, note or block changed on this device since it was last settled. It holds no value: whoever reads
the queue reads the row as it is then, so a queue row never goes stale.

**Every write queues what it changed.** Triggers on `notebooks`, `notes` and `blocks` put a row in the queue for
every insert, update and delete, in the transaction that made the change, so no write path can forget, as storage's
other triggers keep its rebuildable values:

```sql
CREATE TRIGGER block_change_queued_on_insert AFTER INSERT ON blocks BEGIN
    INSERT INTO unsynced_changes (content_kind, id, change_number)
        VALUES (2, NEW.id, (SELECT next_change_number FROM unsynced_change_numbers))
        ON CONFLICT (content_kind, id) DO UPDATE SET change_number = excluded.change_number;
    UPDATE unsynced_change_numbers SET next_change_number = next_change_number + 1;
END;
```

and the same `AFTER UPDATE` and `AFTER DELETE` (with `OLD.id`) on `blocks`, and on `notebooks` (kind 0) and `notes`
(kind 1). The note's triggers name their columns, `AFTER UPDATE OF notebook_row, created, modified, written,
deleted ON notes`, so the rebuildable counts that block triggers keep on a note do not queue it. Each update
trigger carries a `WHEN` that compares the content columns of `OLD` and `NEW`, since a save's put names every
column: a note or block put without a change raises no change number, so a save of one block does not make storage
refuse a change from another device to its neighbours ("Applying a slice").

**The search index is never queued.** `block_search` is derived from `blocks` and lives only on its device: its
triggers write to its own tables, which no queue trigger watches, and the queue's triggers write to theirs, which
no search trigger watches, so neither set fires the other. A remote change applied through `blocks` keeps the index
right by the same triggers as a local one. Rebuilding the index, or the counts it sits beside, queues nothing
(`notebook-store-sqlite`'s test `rebuilding_the_search_index_and_the_counts_queues_nothing`).

**The queue rule.** A row's `change_number` is raised by every change to its notebook, note or block, and the
counter never goes back, so a number is never given twice. A reader takes a row's number with the content, and
**settles** it when it has dealt with what it read, which removes the row only if its number is still the one read:

```sql
DELETE FROM unsynced_changes WHERE content_kind = :kind AND id = :id AND change_number = :change_number;
```

So a change made while its push was on the network stays queued, and goes in the next push, against the version that
push just made. The same number guards writing a change from another device ("Applying a slice").

**Why the queue is storage's and not the engine's.** The owner's decision gives the engine its tables, and the queue
was weighed as one of them. It stays with storage for reasons of its own:

- **Only storage can promise it.** "Every library write queues what it changed in the same transaction" is a
  promise about every write path of `notebook-store`. The triggers sit on storage's tables and name its columns;
  which of a note's columns are content and which are rebuildable is storage's knowledge; and an upgrade step that
  makes `notes` or `blocks` again drops their triggers, which the same step must put back. Triggers written in
  another crate would break silently at the first such step.
- **It holds none of this engine's rules.** A row says "this block changed", with a number. Any engine that sends
  what changed on the device needs exactly that, so replacing the engine does not touch it.
- **It queues with no engine.** A program built with no server address, or run where the key store is unavailable,
  still queues every change, so nothing is missed when sync starts.

Storage's tests, on real files, show every kind of write queuing, and the queue rule keeping a row changed after it
was read. `docs/design/storage.md` gains these two tables and their triggers with the ticket that builds them
(#151), as one more version by the rules of "Upgrading a file".

### The engine's tables

Three tables, in the library file, that only `notebook-sync` reads and writes:

```sql
CREATE TABLE sync_library (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    library_id BLOB CHECK (library_id IS NULL OR length(library_id) = 16),
    device_id TEXT,
    generation INTEGER,
    cursor_seq INTEGER NOT NULL DEFAULT 0,
    cursor_floor INTEGER NOT NULL DEFAULT 0,
    session_token TEXT,
    session_expires INTEGER,
    left_library_id BLOB CHECK (left_library_id IS NULL OR length(left_library_id) = 16)
) STRICT;
INSERT INTO sync_library (only_row) VALUES (1);

CREATE TABLE sync_records (
    record_kind INTEGER NOT NULL CHECK (record_kind BETWEEN 0 AND 4),
    id BLOB NOT NULL CHECK (length(id) = 16),
    version INTEGER,
    base BLOB NOT NULL,
    unconfirmed INTEGER NOT NULL DEFAULT 0 CHECK (unconfirmed IN (0, 1)),
    parent_id BLOB CHECK (parent_id IS NULL OR length(parent_id) = 16),
    never_held INTEGER NOT NULL DEFAULT 0 CHECK (never_held IN (0, 1)),
    PRIMARY KEY (record_kind, id)
) STRICT, WITHOUT ROWID;

CREATE INDEX sync_records_by_parent ON sync_records (record_kind, parent_id) WHERE parent_id IS NOT NULL;

CREATE TABLE sync_held (
    name TEXT PRIMARY KEY,
    version INTEGER NOT NULL,
    reason INTEGER NOT NULL CHECK (reason BETWEEN 1 AND 3),
    tried INTEGER NOT NULL
) STRICT;
```

`record_kind` has the numbers of the queue's `content_kind`. Version 3 of the part (#196) made `sync_records` again to
allow 3, the library's settings, with every row as it was, and version 4 (#960) made it again to allow 4, its
ignored words. Version 4 also puts the cursor back to the start, so that the next pull reads the whole library again: a build from
before #960 passed over the record of the ignored words and moved its cursor past it. It marks `unconfirmed` every row
that has a version, which the server held; the pull confirms each one it finds, and applies one it does not find as
deleted there. A row with no version keeps its mark as it was: a device that joined a library and has not pushed yet
has such rows, unmarked, for notes the library never held, and pushes them. Version 5 (#1021) added `never_held`, set
on every row with no version: an older build kept nothing that tells a record its library never held from one whose
version was forgotten, so the change queue decides ("What a pull from 0 may remove").

| Table, column | Why |
|---|---|
| `sync_library` | One row: which library this file syncs with, and where it is in it. Null until the device has a library. |
| `library_id` | The library this file belongs to. Its key is not here: it is in the host's key store. |
| `device_id` | The device id this file last synced as. A device that finds another id here is holding a copy of another device's file, and forgets every version (below, "A copied library file"). |
| `generation`, `cursor_seq`, `cursor_floor` | The pull cursor, `{generation, seq, floor}`, written in the same transaction as the last records of the page it ends. |
| `session_token`, `session_expires` | The session ("Signing in"). |
| `left_library_id` | A younger library this device left while joining the oldest, until the server has deleted it and its key is gone from the key store. |
| `sync_records` | One row for each record the server and this device have agreed on. |
| `version` | The server's version of that agreement. Null after joining another library: the bytes still say what was last agreed, but the version belongs to the library left. |
| `base` | The payload last agreed, as bytes: the base of every three-way merge. |
| `parent_id` | What the base belongs to: a block's note, a note's notebook; null for a notebook and for a row with no base. Version 2 of the part (#155) added it, so that a note this device deleted can find its blocks among what was agreed once storage holds none of them ("Deleting"). Rows agreed under version 1 have none |
| `unconfirmed` | Set on every row when a pull starts over from 0, and by version 4 of the part on every row with a version, and cleared as the pull sees each record; a row still set when the pull ends is a record the server no longer has, or one that waits for its first push. |
| `never_held` | Nothing shows that the library this file belongs to ever held the record. Set on every row when the device joins a library, on a row made with no version for a record queued beside a tombstone, and by version 5 of the part on every row with no version; cleared once a pull from 0 sees the record, or the row is given a version, by a pull or by the answer to a push. |
| `sync_held` | Records pulled and not applied ("Records that cannot be read"); `reason` 1 cannot be read, 2 newer format, 3 waits for its note or notebook; `tried` is when it was last tried. |

The library key, the device key and the server's address are not in the file. Everything in these three tables is
rebuildable from the server by pulling from 0, though not cheaply; the change queue is not.

### How the engine's tables live in the file and are reached

`notebook-store` gains two things that name no engine: **file parts**, by which another crate owns tables in the
library file, and **part work**, by which that crate reads and writes on the storage thread.

**A file part** is a name, a version number and one step for each version, as the file itself has
(`docs/design/storage.md`, "The version number"). The engine's part is named `sync`.

- **The program names the parts** when it starts the storage thread, before any file is opened. Storage keeps each
  part's number in a table of its own, `file_parts (name TEXT PRIMARY KEY, version INTEGER NOT NULL) STRICT`.
- **At `Open`**, after the file's own upgrade steps and under the copy they keep, storage runs each named part's
  missing steps, each in one transaction with the part's new number. No write of content can come before them.
- **A part of a newer number than the program's refuses the file**, as a file of a newer version is refused, never
  misread. A part the program does not name is left alone: its tables are another engine's, and with the change
  queue storage's, leaving them unattended loses nothing.
- **A part's tables start with its name**, `sync_`, and its statements name no other table. The part has the test
  storage has for itself: it fails when the part's tables change and its number does not.

**Part work** is a value the engine sends the storage thread, which runs it in one transaction, between its other
requests and in the order it arrived. Storage does not know what it does. It is given a `PartTransaction`:

| `PartTransaction` gives | For |
|---|---|
| The `Database` interface | The part's own statements, on its own tables |
| Reading notebooks, notes and blocks by id, and the library's settings and ignored words, as `notebook-model` values, each with its change number when queued | Rebuilding payloads, and the local copy of a merge |
| The blocks of a note, and the block holding an order key in a note | Order keys, and deleting a note's records |
| Whether a notebook holds any note | A notebook's deletion that would take an edited note with it ("Deleting") |
| Reading the change queue: up to a count of rows after a change number, oldest first, with what each names | Pushing |
| Settling a queue row, by the queue rule | A record the server saved |
| Queuing every notebook, note and block, and the library's settings and ignored words when it holds any | Joining |

Everything in the lower five rows is storage's own code and statements; the part's statements are only the first.
`docs/design/storage.md`, "File parts and part work", gives the Rust shape: a `Box<dyn PartWork>` sent through a
`PartWorkSender` into the storage thread's one channel, its `run` given a `PartTransaction` inside the transaction
and its `finish` called with the outcome after it.
So one piece of part work reads a record's row, its change number and its `sync_records` row together, in one visit
to the storage thread, as one request of storage's own did in this note's first form.

- **Part work carries its own way to answer**, the engine's channel, so storage has no reply type for it and still
  has one caller of its requests, the interface thread.
- **Part work never writes a notebook, note or block.** `PartTransaction` gives no write of storage's own for them.
  The `Database` it hands out could run any statement, so what keeps the part to its own tables is rule 4: the check
  `database-queries` allows statements only in its module of statements, `sync_tables.rs`, which names no table of
  storage's. Content from another
  device is written by storage's own request, `ApplyRemoteChange` ("Applying a slice"), which the interface thread
  sends.
- **Part work is short.** A piece reads or writes at most 64 rows, of tables no trigger follows, so a save sent
  behind it waits well under the 8 ms a slice may take; the
  speed check measures saves while a pull is applied. The results of a push are stored 64 to a piece, and what a record
  answered `tombstone` brings back is queued 64 records to a piece. A few pieces
  are longer still, among them the one statement that starts a pull from 0 ("Pulling") (`docs/not-yet.md`).
- **Rule 4 gains one place.** Database queries appear in `notebook-store`, and in `notebook-sync`'s module of
  statements for its own tables, `crates/notebook-sync/src/sync_tables.rs`, which the check `database-queries`
  allows (#151).

## Rounds

A **round** pulls everything new, then pushes everything queued. A round starts when the app opens, when the app
comes to the front, when a save has queued records, when the socket says `changesAvailable`, and after a failure, on
its backoff. One round runs at a time; a reason that comes during a round starts another after it.

- **Push at once after a save.** A save already comes 800 ms after the last edit (`docs/design/storage.md`, "When the
  app waits"), so a second delay would only add to the time a note takes to reach another device.
- **Pull before push,** so a push meets as few conflicts as possible and merges happen against the newest copy.
- **Backoff**: a failed connection retries after 2 s, doubling to 60 s while the app is in front; `retry` waits the
  `retryAfter` the server gave; every other refusal, `internal` and `quotaExceeded` among them, and a reply that
  breaks the protocol double from 30 s to 15 minutes, since the device can do nothing about any of them sooner. A
  round that fails on the device, in storage or the key store, or on an answer that does not fit what the round asked,
  waits as a refusal does, from 30 s doubling to 15 minutes. `SyncRounds` says how each round ended
  (`RoundEnding`), and the sync thread backs off on that, not on the last answer it saw. A
  round that ends without a failure starts the doublings again, and a request answered in a round that then fails
  does not, so a device that pulls and is refused its push waits longer each time. Coming to the front retries at
  once.
- **At `Background`** the round under way finishes, the socket closes, and any wait for a retry is forgotten. Rows
  that a failed round left in the change queue wait for the next `Saved` or `Foreground`. A device syncs only while
  the app is open.

### Pulling

`POST /lib/:id/pull` from the stored cursor answers a page of at most 400 records or 2,000,000 bytes, in the order
the server numbered them. The sync thread opens and decodes each record, then applies the page in slices. The cursor
is written by the receipt of the page's last remote change, the one that leaves none of the page's records refused, so
a crash part way through a page pulls the page again, and every record already applied is skipped because its version
equals the stored one.

- **A record whose version equals `sync_records.version`** is this device's own push coming back, or one already
  applied: skipped.
- **`cursorExpired`** (the device was away longer than the 90 days tombstones are kept): pull from 0, with every
  `sync_records` row set `unconfirmed`. When the pull ends, each row still unconfirmed, but for those that wait for
  their first push, is a record deleted on the server and is treated as a pulled deletion.
- **`generationMismatch`**: nothing in this client resets a library, so it means the server was reset by hand; pull
  from 0 as for an expired cursor, after forgetting every version and keeping the bases, in the generation the
  refusal names. A push refused this way does the same.
- **How a pull from 0 confirms.** One piece of part work points the cursor at 0 of the generation and sets every
  row `unconfirmed` (and, for a generation, forgets every version). Each page's records are then marked as held,
  by name and 64 rows to a piece of part work, before the page is applied, so a record skipped because its version
  equals the stored one, or one this client cannot read, still counts as held. Once the last page is applied, the
  rows still unconfirmed are read 64 at a time, notes first, then blocks, then the library's settings and ignored words, then notebooks,
  and all but those that wait for their first push (below) are applied as pulled deletions, so that a note kept for a block this device changed is no longer agreed by the time its other blocks
  are applied, which keeps them as "kept so before" however many come between (#434); only then is the cursor
  stored. **Every pull that starts from 0 does this**, a first pull after joining
  too, where no row is unconfirmed, and keeps its cursor back until the end, so a device that crashes part way
  through starts from 0 again rather than keeping a row unconfirmed past the pull that would delete it. A round
  pulls from 0 for a refusal at most once; refused again, it ends "Sync unavailable".
- **What a pull from 0 may remove** (#1021). A record this library held, which a pull saw or for which the server
  answered a push with a version, and with a note the library held, every block still in it that this device did
  not change, also one that waits for its first push: a block queued only because joining queued every record keeps
  no note, as for any pulled deletion ("Deleting"). A record the library never held is otherwise kept. A device
  that joined and has not pushed holds records of its own that the pull does not find because the library never had
  them, and it may have deleted the library it left, so no other copy is there. Such a record has `never_held` set
  and is in the change queue, where joining, or a tombstone answered for a record beside it, put it.
  `ReadUnconfirmed` leaves it out, and the push after the pull sends it. Both signs are needed. The queue alone
  would also keep a record that was edited and put back after the library held it, which a pull must still remove.
  `never_held` alone would, in a file from before version 5, also keep a record whose version was forgotten, which
  nothing would push again. That a version is missing says neither, since a pull cut off after it confirmed a
  record leaves one the library held without a version. In some cases the device cannot tell, and keeps the record
  and pushes it, though the library held it and it was deleted there: its first push was saved but the reply was
  lost, and the tombstone was pruned before the device came back; another device brought the record to the library,
  and it was deleted and its tombstone pruned before a pull of this device, which joined holding the same record,
  saw it; or, in a file from before version 5, its version was forgotten and it is queued.
- **`notFound` on the library** means the library is gone ("When a device's library is gone").

### Applying a slice

A slice is at most 16 records (`SLICE_RECORDS`). It reaches the library as a **remote change**, the one way the sync contract brings
content in ("The sync contract"), in five steps, so that it reaches the open library through step 4 of the change
path (`docs/architecture.md`, "How a change flows"), and storage's tables never hold a value the open library has
not taken in.

1. **The sync thread reads** the slice's records from storage, in one piece of part work: each one's notebook, note
   or block as stored, its `sync_records` row and its change number in the change queue, and for a block, any other
   block of its note holding its order key.
2. **The sync thread merges** each record with the rules below: the base, the row as stored, and the server's copy.
   The outcome of each is a value to store or a removal, the server's payload and version as the new base, and
   whether the record stays queued (when the merge differs from the server's copy). Merging off the storage thread
   keeps storage's transactions short.
3. **It sends the interface thread a remote change**, and wakes it. A remote change is storage's type and names
   nothing of the engine's:

   | Part of a remote change | What it is |
   |---|---|
   | Its items | For each notebook, note or block, or the library's settings or ignored words: its id; the whole value to store, or that it is removed; the change number step 1 read for it, or that it was not queued; and whether it stays queued |
   | Its receipt | Part work of the engine's, which storage runs in the transaction that writes the items, after them, told which were written. This engine's receipt writes each written record's base and version, and the cursor |

4. **The interface thread takes it in**, at the next `WokenByThread`, one remote change a turn. `notebook-app`
   hands it to `notebook-library`, which:
   - **saves first.** When the open library holds an unsaved edit in a note the change names, the note itself or any
     block of it, any unsaved notebook change, or an unsaved synced value of the library's settings or of a notebook the
     change names, or when the change removes a notebook and any block or note is unsaved, it saves now, as an ordinary
     save, and waits for it as for any save. That save carries every unsaved edit, those in other notes too, as the save
     due 800 ms after the last edit would; a change that meets no unsaved edit saves nothing (the script
     `a-remote-change-to-another-note-forces-no-save`). When storage refuses that save, the change still meets an
     unsaved edit, so the library sends storage nothing of it and answers every item refused: the engine reads and
     merges them again once the edit is saved (the script `a-remote-change-waits-while-the-save-before-it-is-refused`).
     Writing the change over the unsaved edit would leave the edit to be saved later over the other device's text;
   - sends storage one `ApplyRemoteChange` request and **waits for its answer**. In one transaction storage writes
     each item whose change number is still the one step 1 read, and removes the queue row that writing it made
     unless the item stays queued. It refuses an item whose number moved, and one whose write would break a rule of
     the tables, such as a block whose place another block holds or whose note is gone, and the removal of a notebook
     that still holds a note, such as one the save before it made. Then it runs the receipt;
   - applies what storage wrote to the open library through its one applier, as a patch that is not an undo step,
     cuts the undo history ("Undo"), and says which blocks changed. A block put that is loaded always replaces or
     leaves the loaded blocks, whatever they reach: it replaces the loaded block where it is when it keeps its note
     and its order key, and is removed from them when its new place is not one they reach. A loaded block left
     holding what storage no longer holds would be saved back over the other device's text at the next keystroke in
     it (#269; the scripts `remote-change-to-the-first-loaded-block-is-taken-in`,
     `remote-change-to-the-last-loaded-block-is-taken-in` and
     `remote-change-moving-the-first-loaded-block-out-of-reach-removes-it`).

   Ignored words need no save before: no change can take one away, so an unsaved one is saved in its turn beside those
   the change brings, and queues the words again. The words an item brings join those the library holds, and
   `notebook-app` takes their underlines away.

   The settings an item brings replace those the library holds for that holder, and `notebook-app` takes the settings in
   effect again, laying out anew when the text size differs (`follow_changed_settings`). A change of settings alone cuts
   nothing out of the undo history.

   Before the change is applied, `notebook-app` lays out every loaded block that has no layout yet, among them those that
   loaded while the app waited for storage. Only the change's own height is then counted in the note heights (the scripts
   `remote-change-that-renumbers-a-list-while-more-of-it-loads-keeps-the-note-height` and
   `remote-change-to-a-loaded-block-not-laid-out-yet-keeps-the-note-height`).

   `notebook-app` then moves the selection by an action when the change moved its
   text; lays out the changed blocks that are loaded; updates the note heights it estimates; and tells the sync
   thread which items were refused. A block the change moves to where the loaded blocks do not reach keeps the height it
   had, in the note that holds it now (the script
   `remote-change-moving-a-loaded-block-past-the-loaded-blocks-keeps-the-note-height`).
5. **The sync thread reads the refused records again** and merges them anew: a save of the person's landed between
   steps 1 and 4, or was made by step 4 itself.

**How an arriving change meets unsaved blocks: it never does.** The library saves them first, the save raises their
change numbers, storage refuses those items, and the sync thread merges them again, now against the saved text, with
the same rules as any other merge. So there is one place a merge happens, the sync thread, and one copy it merges
against, the row in storage. `notebook-library` holds no merge rule and does not depend on `notebook-merge`
(ADR 0019).

- **An unsaved block the engine could not have seen** is covered the same way. A block made on this device and not
  yet saved may hold the order key an arriving block has. The save writes it; storage then refuses the arriving
  block, whose place is held; and the sync thread, reading again, finds both and repairs the keys ("Order keys").
- **An unsaved notebook change is saved before every remote change.** Storage answers a change it writes with every
  notebook as stored, which the library lists and names its open notebook by. A rename, a new notebook or a removed
  one not yet saved would vanish from both, and a notebook then made under the name it held would meet it in one
  save, which storage refuses whole (the generated runs of seeds 1044 and 1045). Such changes are rare, so the
  extra save costs little. The script `an-unsaved-notebook-rename-outlasts-a-remote-change` shows it.
- **Saving when an edit is met, not for every change.** Typing in one note while a large pull applies to others
  forces no save. A change to the note being typed in forces one save for each remote change that names it, which
  is the save the app makes 800 ms after every edit, of every unsaved edit, made sooner.
- **The cost** is that such a change reaches the screen one visit to the sync thread later, a few milliseconds, and
  that a person who types into a block without a pause of that length keeps another device's change to the same
  note waiting. Their own text is saved each time, nothing is lost, and the change lands at the first pause.
- **Why not merge in the library**, as this note first had it: the stored value as base, the unsaved one as local
  and the arriving one as remote, with order keys repaired against the loaded blocks. It saved the early save and
  the second visit. It also put this engine's merge rules inside the open library, ran them in two places against
  two different bases, and made every other engine carry them or break the library. The case it speeds up needs
  two devices changing one note within the 800 ms before a save.

Why the wait for `ApplyRemoteChange`. Every save of the open library is sent by the interface thread to the one
storage thread, in order. If the interface sent the request and carried on, a save sent after it could write a
block from before the remote change over the merge. Waiting means nothing else is sent between writing a remote
change and taking it into the open library. A slice of 16 rows is a write like a save of a few blocks; the budget
asks it to take 95 in 100 within 8 ms, half a frame at 60 frames a second, which it holds on the Linux machine at
its slow speed and under load ("What sync will need" and "Writing a remote change" in `docs/design/storage.md`,
#215). This is a named wait to add to ADR 0012's list, for the same reason as the wait for a
save.

**A slice never keeps a save waiting longer than one slice.** The storage thread does one request at a time, so a
save sent while a slice is written waits for it. A slice is as many records as cost 95 in 100 within 8 ms on the
Linux machine: 16, measured with the storage changes of #215 (saved heights forgotten only when there is one, the
checkpoint off the wait, a run of block puts in one statement). The Mac's and the iPhone's frame is 8.3 ms, so #164
checks the size and the budget there (`docs/not-yet.md`). The
sync thread's own part work reads at most 64 rows for the same reason; its rows are the change queue's and the
engine's own tables', which no trigger follows. Budgets to add to
`xtask/src/speed_budgets.rs`, measured by `livetree task speed` while 20,000 records of the large generated library are
pulled and applied:

| What | Budget |
|---|---|
| Saving 3 unsaved blocks while a pull is applied | 95 in 100 within 3 ms, as now |
| The work for one keystroke while a pull is applied | 95 in 100 within 3 ms, as now |
| Taking in one remote change on the interface thread, from the wake to its patch applied, laying out what is loaded, when it forces no save | 95 in 100 within 2 ms |
| Writing one remote change on the storage thread (`ApplyRemoteChange`), with its receipt | 95 in 100 within 8 ms, and within 3 ms on Linux since its clock is held steady (#933) |

A remote change that forces a save adds that save, which has the budget of the first row. The slice size is a
count, not a time, so a test with a fixed clock applies the same slices every run. If the budget fails, the count
shrinks.

**What #153 built of this, and what it left.** The rounds are `notebook-sync`'s `SyncRounds`, a state machine whose
inputs are the contract's messages, the server's answers and the answers to part work, and whose outputs are
`RoundStep`s: a pull, a push, a piece of `SyncPartWork`, a message to the app, a wait, or rest. Step 1's part work is
`SyncPartWork::ReadForMerge`, step 4's receipt is `SyncReceipt`, and the library's operation is
`OpenLibrary::write_remote_change`, then `OpenLibrary::apply_remote`. Step 2 is `notebook-sync`'s `merging.rs`
(#154), which calls `notebook-merge`'s rules ("Merge rules"). A slice storage refuses is read and merged again at most
`SLICE_ATTEMPTS` (3) times in a round; after that its records wait for the next round and the round stores no
cursor, so the page is pulled again. A record whose name, envelope or payload cannot be read is left out of its page,
and `sync_held` is not used yet (`docs/not-yet.md`).

**A note never holds no block.** Records arrive in the order the other device pushed them, which is notebooks, then
notes, then blocks, so a note normally arrives before its blocks and a block's replacement in the same push. When a
slice leaves a note holding no block, as when its blocks were removed on one device and its new ones are still on
another, the merge gives it one empty body block, as an item of the slice's own remote change that stays queued, so it
is pushed like an edit. Only a block that leaves a note can leave it empty: a record of the slice whose copy on this
device is a block while the server's copy is gone or is in another note. The merge reading reads, for each note not in
Recently Deleted that such blocks leave, one more of its blocks than leave it, and the merge gives the block when every
one it read leaves and none comes. The given block is written together with a block that leaves, all or none of
their run (`RemoteItem::written_with_next`, which chains when that block is already written with another), so
storage never holds the note empty, whatever stops the round, and a refusal of any sends the slice again. Its id is
the note's, so two devices that each give the same note one give it the same block; when this device holds a change to
that id, such as its deletion, the item carries that change number, and when the slice removes that very block, the
removal becomes the empty block instead. When a block of that id is in another note, on this device or in the slice,
as when one device moved the note's given block away, the given block takes a new id from the rounds' random source
instead, so the moved block keeps its text; two devices that both give it then give the note two empty blocks.

### Pushing

1. **Read the change queue**, 64 rows at a time, oldest change number first, with each record's row, base and
   version.
2. **Rebuild each payload** from its row. A payload equal to its base has nothing to send: its queue row is settled
   by the queue rule. A record with no row and no base never reached the server: settled the same way.
3. **Build a batch** of at most 400 records and 2,000,000 sealed bytes: saves of the library's settings, then its ignored words, then notebooks, then notes, then blocks,
   so the other device meets each before what names it; then deletions, in the order of "Deleting". A record held
   as a newer format is left out, and so is one sealed past 1,048,576 bytes, which stays queued. A record that would
   take a batch past 2,000,000 sealed bytes closes it and goes in the next pass.
4. **Seal and send.** Each save's `expectedVersion` is its base version, or null when it has none.
5. **Each result:**

| Result | What the device does |
|---|---|
| `saved(version)` | Base := the payload sent, version := `version`, and settle the queue row by the queue rule, in one piece of part work |
| `deleted` | Remove the `sync_records` row, and settle the queue row by the queue rule |
| `conflict(server record)` | Apply the server's copy as a pulled record, in a slice; the merge, if it differs, stays queued and goes in the next pass |
| `tombstone(version)` | The record was deleted on the server: an edit meets a delete ("Deleting") |
| `notFound` | The server has no record and no tombstone of it, such as one pruned after 90 days: send it again as a create |

A round makes at most 8 passes, so that a large push yields to pulls and to stopping, and two devices that keep
conflicting cannot loop for ever. A round that stops there leaves the status "Syncing…", since the queue may still
hold changes: when its last pass met no conflict, another round follows at once, pulling first and then pushing on,
until a pass leaves the queue with nothing to send and the status says "Up to date"; when it met a conflict, what is
left waits for the next round that a save, the server or a return to the front starts. A device joining with the
large generated library's 20,152 records sends them in seven rounds, one after another.

**A lost reply** leaves the queue row and the old version. The next push sends the same save against the old
version and gets `conflict` with the record it already wrote; the merge finds local and remote equal and adopts the
server's version. The Worker carries no request ids, and needs none.

A save made after the lost reply and before the next round leaves the device's copy ahead of what it pushed, and its
base behind it: against that base the two would overlap and the merge would keep both, a second block nobody wrote.
So **a server's copy whose writer is this device is the base of its merge**: it can only be a push of this device's
whose reply it never stored, and the device's copy has changed only on top of it since, so the device's copy wins and
is pushed. A copy another device wrote on top of the lost push is merged against the old base, as any concurrent
edit is. The script `an-edit-after-a-lost-push-reply-replaces-the-pushed-text` shows it, and `notebook-sync-net`'s test
of a network cut mid-push shows it against the Worker.

**Limits and failures.** A push refused `quotaExceeded`, a request refused by any of the free plan's daily limits,
and any failure of the server keep everything queued. The device retries with its backoff and shows "Sync
unavailable" until a request succeeds. Phase 3 does not tell these apart, and does not sync a library larger than a
day's rows written, about 33,000 records (`docs/not-yet.md`).

### Crash and relaunch

| Interrupted | What survives, and what the next round does |
|---|---|
| A pull, part way through a page | The cursor from before the page; the page is pulled again, and what was applied is skipped by version |
| Applying a slice | Nothing of its remote change, or all that was not refused, with the receipt: `ApplyRemoteChange` is one transaction |
| A push, before its reply | The queue rows and old versions; replayed, as for a lost reply |
| A push, after its reply and before the bases were written | The same |
| Joining, at any step | `sync_library` says which library the file is on and which it left; each step is checked again from the start |

## Merge rules

Each rule is a pure function in `notebook-merge`, from the base, this device's copy and the server's copy to one
result, the same on every device and every run. Only the sync thread calls them, and this device's copy is always
the row in storage ("Applying a slice"). A record with no base is merged as if each field had no base:
equal values are kept, and otherwise the server's wins, except where a rule below says more. Each rule's reason is
its own, and each is guarded by generated-input tests (`proptest`, a seeded run of 256 cases on every test run, and
a stored file of the cases that once failed), listed with it.

### A plain field: the server's copy wins

A field changed on one side only takes that side's value. A field changed on both sides to different values takes the
server's. Plain fields are a notebook's name, a note's notebook and written day, a block's kind, checked and indent,
and a block's place.

- **Why the server's.** Either choice loses one person's change, and the server's copy is already on the other
  devices: taking it changes nothing there, where taking ours would change it everywhere and could flip back if the
  other device also merged. The device that merges sees both values and could show the loss; nothing shows it now.
- **A block's place is its note and its order key together,** one plain field, so a merge never puts a block in one
  side's note at the other side's key.
- **Checked** is cleared when the merged kind is not checkbox, by `notebook-model`'s rule.
- Generated: for any base, `merge(b, x, x) = x`, `merge(b, b, r) = r` and `merge(b, l, b) = l`, for every field.

### A block's text: three-way, keeping both on overlap

1. Each side's change against the base is reduced to one edit: the longest common start, then the longest common end
   of what remains, measured in characters; the edit replaces the base's middle with the side's middle.
2. If either edit is empty, the other side's text is the result.
3. If the edits do not overlap, both apply to the base. Two edits overlap when one starts before the other ends, or
   when both start at the same text offset, even if both insert: nothing says whose text goes first. They also
   overlap when the places each side's change could lie overlap so: a side's change could lie from the earliest
   start to the latest end that a smallest character diff of it gives, matching kept characters as late as it can
   and as early as it can (Myers's greedy diff, from either end).
4. If they overlap, **both are kept**: the server's copy keeps the block's id and its text, and this device's text
   becomes a new block with a new id right after it, with its kind, indent and checked. Its order key is
   `between(server block's key, the next block's key)`.

With no base, a block's text follows these rules against empty text, not the no-base rule of a plain field: equal
texts are kept, one side's empty text gives the other's, and two other texts keep both.

- **Why keep both.** No merge rule may lose text the person typed. Overlapping edits have no merge that keeps both
  meanings, and two blocks show each version whole, for the person to choose.
- **Characters, not bytes,** so an edit never splits a character and the result is UTF-8; offsets are counted in
  bytes as everywhere else (ADR 0004). **Not grapheme clusters,** because which characters form a cluster depends on
  the Unicode version each build carries, and a merge must not depend on which build ran it. Two edits can meet
  inside a cluster, such as an accent added beside a letter changed; the text stays valid (`docs/not-yet.md`).
- **Why the places a change could lie.** Rule 1 picks one way of matching the characters a side kept, and another
  way can be as good: when the server's copy holds two devices' changes, ` c1. d2.` after a deleted letter, its
  common end matches the base's `.` of ` c1.` to the `.` of ` d2.`, so this device's deletion of the `.` of ` c1.`
  seems to fall outside the server's edit and takes D's `.`. Text whose matching is ambiguous next to the other
  side's edit keeps both versions instead. The edits still apply as rule 1 reduces them, so formats of characters
  the wider places hold still merge. The script `a-deletion-at-the-end-of-typed-text-stays-in-that-text` shows it.
- **The server's copy keeps the id** because it is already on the other devices: only the new block is new
  anywhere.
- Generated: no text lost (every character either side inserted is in the result, in the merged block or the new
  one, and every base character neither side removed); disjoint edits give the same text in either order of local and
  remote; the result is valid UTF-8 with canonical spans; identical inputs give identical results.

### Formats: three-way for each character and each format

Each character of the result keeps the formats of where it came from: a character either side inserted keeps that
side's; a character of the base that neither side removed takes, for each of the five formats, the three-way merge
of that format's bit at that character. Then the spans are put in canonical form.

- **Why each format apart.** The five formats are independent: bold on one device and italic on the other, over the
  same word, is both. A single bit changed on both sides from the same base can only change to the same value, so
  this merge never has a clash to give to either side.
- Generated: a format added or removed on one side over text the other did not touch is in the result; the result's
  spans are canonical.

### A note's created and modified

**Created** is a plain field. A note's created never changes once it is first saved, so the rule is only there for a
copy that is wrong. An untouched note is in no save (`docs/design/sidebars.md`, "Blank notes").

A notebook's created is a plain field by the same rule, and it is stored as merged: a remote change writes a
notebook's name and created both, so the base its receipt records is what the file holds.

**Modified** is the later of the two copies, always. It says when a person last changed the note on any device, and
that is the later one; it means the merged note sorts where the latest edit puts it, under the Edited order, on
every device. A merge is not a person's change, so it never sets modified to now.

- Generated: modified of the result is the largest of local and remote; merging twice gives the same note.

### A note's deleted state: un-delete wins against an edit

The deleted state is a plain field, with two exceptions:

1. If one side moved the note to Recently Deleted and the other side edited it in its notebook (its modified changed
   from the base, and neither the base nor that side is deleted), the note is not deleted. Every save of a block
   changes its note's modified, so an edit to any block shows here. A merge keeps the later modified and never sets
   it to now, so an edit merged with a later edit of the same note elsewhere leaves the note as the server holds it,
   and only the block is pushed. So a device that moved the note to Recently Deleted also counts as an edit a block
   of that note it pulls from another device whose payload differs from what it agreed for the block: the note is
   not deleted (#161, "How a slice uses the rules"). That rule of the engine for a pulled block is separate from
   this exception and does not look at the base's deleted state: a note in Recently Deleted cannot be edited, so a
   block changed elsewhere was edited in its notebook, on a device that had not yet pulled the move. When the base
   here is already deleted, that device's note arrives not deleted, a restore against this base, so exception 2
   gives the same result; the engine only reaches it before the note arrives.
2. If one side deleted it and the other restored it, it is not deleted.

- **Why.** A move to Recently Deleted is a step a person can undo, an edit made elsewhere is work they meant to
  keep, and a note left in Recently Deleted would hide that work. Restoring is the one wrong outcome that is cheap:
  the person can delete it again.
- **An edit made in Recently Deleted keeps it there.** When the base is already deleted, one side deleted it again at
  a new time and the other edited it where it was, both sides hold the note in Recently Deleted, so no work is hidden:
  the note stays deleted, at the time that changed.

In the table, `-` is not deleted, `t1` and `t2` deleted at those times, and `edited` a modified changed from the base.
Each row holds with local and remote swapped, but for a clash of two times, which takes the server's.

| Base | Local | Remote | Merged | Why |
|---|---|---|---|---|
| `-` | `-` | `-` | `-` | Unchanged |
| `-` | `t1` | `-` | `t1` | Changed on one side |
| `-` | `t1`, edited or not | `-` edited | `-` | Exception 1 |
| `-` | `t1` | `t1` edited | `t1` | Changed alike |
| `-` | `t1` | `t2` | `t2`, the server's | A clash |
| `t1` | `t1`, edited or not | `t1`, edited or not | `t1` | Unchanged |
| `t1` | `-`, edited or not | `t1`, edited or not | `-` | Changed on one side |
| `t1` | `-` | `-` edited | `-` | Changed alike |
| `t1` | `-`, edited or not | `t2`, edited or not | `-` | Exception 2 |
| `t1` | `t2`, edited or not | `t1`, edited or not | `t2` | Changed on one side; an edit in Recently Deleted |
| `t1` | `t2` edited | `t2` | `t2` | Changed alike |

- Literal rows of this table, every row an exception touches among them, are the test.

### Notebook names: the later notebook is numbered

When a notebook arriving or merged has a name another notebook already has, by Phase 2's comparison without regard
to case, the notebook created later (by created, then by id) takes the name followed by a space and the smallest
whole number from 2 that makes it unique: `Journal 2`, then `Journal 3`. The rename is an item of a remote change
that stays queued, so it is pushed like an edit.

- **Why the later one.** Every device works out the same answer from the two notebooks alone, so two devices that
  both rename make the same name, and their merge finds them equal. The older notebook is the one the person has had
  longer.
- Generated: after any set of notebooks arrives in any order, every name is unique, each oldest holder keeps its name,
  and the result is the same for every order.

### Order keys: the smaller id keeps the key

Two devices can make the same order key in one note, such as both pressing Return at the end of the same block. When
an arriving or merged block's place is held by another block of the same note, the block with the smaller id keeps
the key, and the other gets `between(the key, the next key in the note)`, as an item of a remote change that stays
queued, so it is pushed like an edit.

- **Why the smaller id.** Any rule both devices can work out alone would do; ids are unique, so it always decides,
  and both devices repairing make the same key, which their merge finds equal. The moved block lands right after the
  one that kept the key, next to where both devices put it.
- An unsaved block is no exception: the library saves it before the remote change is written, storage refuses an
  arriving block whose place it holds, and the sync thread repairs the keys when it reads again ("Applying a slice").
  So neither a save nor a remote change meets `blocks_in_order`'s uniqueness, and the rule runs in one place.
- Generated: after any arrivals, keys in a note are unique, the smaller id of each collision keeps its key, and the
  new key lies between its neighbours.

### Settings: the later change wins

Each entry of the library's settings, and of a notebook's, merges apart: the one whose `changed` is later wins, and the
server's when the times are equal (`merge_synced_settings`; `docs/design/settings.md`, "The merge rule"). It needs no
base, so the merge runs whenever both sides hold the record, also when this device changed nothing since they agreed.
What this device holds later than the server then stays queued and is sent again. The library's settings are never
removed: when a pull from the start finds the server without them, they stay and are pushed as a new record.

### Ignored words: both sides' words are kept

The result holds every word either side holds (`merge_ignored_words`), so words ignored on two devices are both kept.
Since nothing takes a word back, it needs no base and no time, and merges whenever both sides hold the record, as the
settings do. A word the server's copy lacks keeps the record queued. The ignored words are never removed: a deletion the
server sends of them, or a pull from the start that finds none, leaves them to be pushed again.

### How a slice uses the rules

`notebook-sync`'s `merging.rs` (#154) merges a slice in its order, from what `SyncPartWork::ReadForMerge` read in one
visit to the storage thread: each record as stored with its change number and what was agreed; for a block, the
block holding its place in the server's copy and in this device's, with the order key after each; and, when the
slice holds a notebook, every notebook with its change number.

- **A record this device did not change** takes the server's copy, and a record changed on both sides is merged by
  its rule. Either is then checked against the names and places this device holds.
- **A notebook or block of this device's that the merge renames or moves** is an item of its own in the remote
  change, before the record that made it move, with the change number read for it, staying queued. Its receipt
  stores nothing (`ReceiptRecord::Unchanged`): what was agreed for it does not change.
- **The block that keeps this device's version** beside an overlapping edit is a new item, staying queued, before
  the block. Its id takes the time of the block whose version it keeps and random bytes from the rounds' source.
  Its key comes after the block's, and before a block this device moved away from that key. The two are written
  together or not at all (`RemoteItem::written_with_next`): storage refuses all of a run when it refuses one, as when a
  save just before the change put a new block at the kept block's key, so the server's text never replaces this
  device's while this device's is refused. Both are then read and merged again, and the kept block takes a place
  that is free (#267; the script `overlapping-edit-kept-when-an-unsaved-block-takes-its-place`).
- **A clash with a record of the same slice is left to storage.** When the holder of a place or a name is itself in
  the slice, the merge does not move it; storage refuses whichever item meets it first, and reading again finds
  the slice as written.
- **A block another device changed, in a note this device moved to Recently Deleted** and still has queued, is an
  edit of the note in its notebook, whatever the base's deleted state, since a note in Recently Deleted cannot be
  edited ("A note's deleted state", under exception 1). The merge reads the note beside each pulled block, and the
  note becomes not deleted: in its own merge when the slice brings the note's record new, and otherwise as an item of
  its own before the slice's records, staying queued only when it then differs from what was agreed, with nothing new
  agreed. A block this device wrote itself, or whose payload is what it agreed, is no edit.
- **With no base**, the deleted state is a plain field like the others: the server's copy wins a clash.
- **Formats differ from Solid's.** Solid gave a clash of formats over one word to the server's copy; here each format
  merges apart, so bold on one device and italic on the other is both.

### What the merge does not repair

The list item rule, that a list item is at most one deeper than the block before it, belongs to the edits (ADR 0002)
and is not checked by storage; a merge of indents from two devices can break it, and the blocks are drawn as they
are (`docs/not-yet.md`).

## Deleting

| On one device | Meets on another | Result |
|---|---|---|
| Move a note to Recently Deleted | An edit to it | The note is not deleted ("A note's deleted state") |
| Restore a note | Its deletion | Restored |
| Delete a note for good | An edit to it or any of its blocks | It comes back, under the same ids |
| Delete a notebook for good | An edit to a note in it | That note comes back, in the notebook, which comes back too; the notebook's other notes stay deleted |
| Remove a block by an edit, such as joining two blocks | An edit to that block | The block comes back |
| Delete a note or a block for good | No edit | Deleted |

**An edit that meets a permanent delete comes back under the same ids.** The device holding the edit pushes the edited
record against its base version and is answered `tombstone(version)`, the deletion's own version; it stores that version
with an empty base, which no payload equals, as the server holds no copy to merge against, and pushes the record again
against it, and the Worker brings it back under its name ("The server"). Once the reply is stored it queues what the
record needs that it holds: for a block, its note; for a note, its notebook and every block agreed for it, in part work
of at most 64 records a piece. Each is queued with its version forgotten and its base kept, so the next push sends it
with no expected version: the server answers `tombstone` for one it deleted, which comes back the same way, and
`conflict` for one still live, which merges against its base as any conflict does, so a note's live blocks edited
elsewhere keep their merge. A note answered `tombstone` this way queues its own blocks in turn, so a block whose note
was deleted too brings back the whole note. The tombstone's version of the record that started it is stored only by the
last piece, so a round that ends before then sends the record against its old version again, is answered `tombstone`
again, and queues the rest again. Within a round a block or notebook already queued so brings nothing more back. Other
devices pull them as new records. No id changes, so no undo step, selection or saved anchor needs mapping, and no alias
table exists.

- **Why bring it back.** The edit is work the person meant to keep. Giving the note new ids, as Solid did, would also
  keep the work, at the cost of remapping every id the device holds; the same ids need no remap.
- **Why the whole note.** A block alone, in a note that is gone, cannot be shown; the device holds the note's other
  blocks, and they come back with it as the note was.
- **Why a block removed by an edit comes back too.** The edit removing it may have moved its text into the block
  before, so the text can appear twice; but no rule may lose text, and duplicated text is the person's to tidy.

**On the deleting device.** A permanent delete is pushed note first: the note's deletion with its base version, and
the deletions of its blocks only once the note's has been answered `deleted`. A notebook's deletion is sent once
every note in it has been. Every edit to a block changes its note's modified, so a note edited elsewhere answers
`conflict`, and the edit wins: the device puts the note back from the server's copy, puts back its blocks from their
bases, drops the queued deletions of them and of its notebook, and the next pull brings the remote edits. Pushing
the note first means the server never holds a block whose note it has deleted.

Not every edit elsewhere changes the note's record, though: a merge keeps the later modified, so a device whose edit
is the earlier one pushes no note, and when its text was kept as a new block beside an overlapping edit, no record
the deleting device agreed has changed. So, as for a note moved to Recently Deleted ("A note's deleted state"), a
pulled block another device changed or made, in a note this device deleted for good and still has queued, is an
edit of the note, and the note comes back whole before that block: the note, its notebook when this device deleted
that too, and every block agreed for it, each from the server's copy when the slice brings news of it and from its
base otherwise, none staying queued (#268; the scripts `a-block-kept-beside-brings-back-a-note-deleted-for-good`,
`...-after-a-crash` and `a-block-kept-beside-in-a-later-slice-brings-back-a-note-deleted-for-good`). The merge
reads the note beside each pulled block, and, when it is gone here and queued, its notebook and its agreed blocks.

**A pulled deletion** of a record that this device has queued (its row or any record it needs is in the change queue) is
not applied: the record stays, and is pushed as above. So is the deletion of a block whose note stays for a block of
its own that this device changed, when the note's deletion is in the same page or was kept before, so that the note comes back whole whether
the deletion is pulled before the edit is pushed or after. Otherwise the record is removed, a note with its blocks, and
its `sync_records` row with it.

**What #155 built of this.** In `notebook-sync`, as the scripts `edit-meets-*`, `restore-and-permanent-delete-*` and
`note-moved-while-edited-*` of `notebook-test-support` show on two devices:

- **A deletion here meeting a change there brings the record back**, for a notebook, a note or a block alike: when
  this device's copy is gone and queued, and the server's copy differs from the base, the merge takes the server's
  copy. A note brought back brings back its notebook and each block agreed for it (`sync_records.parent_id`) that
  this device deleted, from their bases, as items of the same remote change, not queued, with nothing new agreed.
- **A pulled deletion is kept**, its record staying queued with nothing agreed, when this device changed it; when it
  is a block whose note this device changed and the server deleted (in the same page, or kept so before); when it is
  a note one of whose blocks this device changed, by the test a block's own deletion uses (its payload differs from
  its base), so that a note and its blocks are kept or removed together, and a block queued only because joining
  queued every record keeps no note (#433); and when it is a notebook that still holds a note. Kept records are pushed
  with no expected version, answered `tombstone(version)`, which `write_version` stores with an empty base, and sent
  again against it. Storage queues an item that stays queued even when writing it changes nothing, so a block that
  comes back unchanged is pushed too.
- **A page's deletions** come after its records, blocks first, then notes, then notebooks, and a notebook's deletion
  starts a slice of its own, so that it is read once the notes the page deletes are gone. A note's removal names each
  block it still holds as an item, so that the queue rows their removal makes are settled with it.
- **On the deleting device**, `ReadChangeQueue` marks a block's deletion held back while its note's record is gone
  and still agreed, and a notebook's while a note agreed for it is, so a push sends notes' deletions first, then
  their blocks' and the notebook's in later passes.
- **The open library** keeps Recently Deleted in step with remote changes while it is shown, and a note a remote
  change brings into the open notebook keeps the loaded blocks to the run beside the block on screen, as a restore
  does, so that its own blocks are read when they are reached.

## Undo

Changes from other devices are never undo steps. When one touches a block that an undo step names, the history is
cut at the newest step that names that block: it and every older step are dropped. The same goes for redo: the redo
step that names the block, and every one after it, are dropped. A step that makes or removes a note is touched too by
any block put in that note, so Undo of New Note never removes a block another device put there (#692). The step that
moved a note to Recently Deleted is not, since it leaves the note's blocks as they are.

A change that takes a note away, or brings one into the notebook, cuts nothing by itself (#693). It lets go of the steps
that can no longer be made and no others, by the rule of "Deleting and Recently Deleted" in `docs/design/sidebars.md`:

- **A note another device deletes, moves out or deletes permanently** takes each step that names it, with each that
  meets a step let go of. A note deleted here and then deleted permanently elsewhere does too, its deletion among them.
- **A note deleted here that another device restores** takes only the step that deleted it. The steps of its text stay,
  but for those that name a block the other device changed, which cut as above.
- **Any other note that comes** takes each step that names it, so Redo never makes a note that is there.

An undone deletion syncs as a restore does, since it saves the same change.

A remote change touches each block storage wrote of it, put or removed, that differs from what the undo steps left
there, but for a block removed with a note that went; an item storage refused touches nothing. A block written exactly
as it is here cuts nothing, since every step still fits it: another device made the same change, or this device's own
push came back after its reply was lost. What the block is here is read from the newest step done that names it, or from
the next step to redo when none does, so the block need not be loaded. The whole block is compared: its note, order key,
kind, indent, text and formats.

A step left by the cut goes too when making it would leave a note with no block, as when the other device removed the
blocks beside the one the step added. Each step that would be made after it and meets it goes with it, as when a note
goes ("Deleting and Recently Deleted" in `docs/design/sidebars.md`), and every other step stays. This goes by how many
blocks each note holds once the change is applied.

An edit after an Undo leaves nothing to redo, but the steps that could be redone before it come back if its step is
cancelled, as when it typed a character that is then deleted ("Every action" in `docs/design/interface-model.md`). While
they wait they are read and cut in the same way: a block none of the other steps names is compared with what the soonest
of them expects, and a change that touches one drops it and every one after it. One that would leave a note with no
block is let go of as above, by how many blocks each note would hold with the latest step cancelled. When the latest
step itself is cut or let go of, they all go, since it can no longer be cancelled.

The cut is the library's, made by `OpenLibrary::apply_remote` through `UndoSteps::cut_at_remote_change`, so it knows
nothing of the engine and happens whatever sent the change. A cut that drops a step to undo or to redo also ends the
open undo step, so typing after it starts a new one; one that drops only waiting steps does not. The scripts
`undo-cut-by-a-remote-change`, `redo-cut-by-a-remote-change` and `undo-steps-of-other-blocks-outlive-a-remote-change`
show it with a scripted sync engine, and `undo-and-redo-outlive-a-push-coming-back` and
`undo-and-redo-outlive-the-same-change-from-another-device` show with two devices what cuts nothing and what cuts.
`undo-leaves-a-block-after-another-device-removed-the-others` and its twin for Redo show a note keeping its only block.
`undo-after-another-device-restored-the-deleted-note`, `undo-after-another-device-deleted-the-deleted-note-for-good` and
`undo-after-another-device-deleted-a-note` show what a note that comes or goes lets go of.

**Why cut instead of rebase.** An undo step's inverse patch was planned against the blocks as they were. After another
device changed one of them, applying it would write over that change. Rebasing each step through the merge would keep
more history, but its rules would be a second merge to get right, for a case that needs two people at once on one
block. Steps newer than the cut name only untouched blocks and stay valid, since a patch names blocks by
id (ADR 0003), unless making one would leave a note with no block, or it meets one let go of for that.

## Joining

**Joining** is a device bringing the notes it holds into a library (`GLOSSARY.md`). It happens on a device's first
contact with a library and when it moves from a younger library into the oldest. Both are the same steps:

1. **Admit** this device to the library ("Admission"), sign in and `prepare`, for the generation.
2. **Point the file at the library**: `library_id`, the generation and a cursor of 0; forget every version and keep
   every base; queue every notebook, note and block in the change queue.
3. **Pull everything** and apply it, merging as above. Records with ids both sides hold merge against the kept bases,
   which is why the bases stay: a device moving between two libraries that hold the same notes finds the same
   records and merges them as edits, instead of keeping both copies of every block.
4. **Drop an untouched starter notebook**, when the library pulled holds a notebook: the only notebook of this
   device's library, named `Notebook`, every note in it blank. It holds nothing the person wrote. One the person
   renamed or wrote in stays, and is numbered if its name is taken.
5. **Push everything queued.**
6. **Leave the younger library**, when there was one: once the change queue is empty, `DELETE /lib/<younger>` with a
   session there, then delete its key from the key store, which removes it from every device. `left_library_id`
   holds it until both are done, so a crash finishes the job at the next launch.

Both sets of notes are kept, and duplicate notebook names are numbered by the merge's rule.

### Starting a library, and the oldest wins

At launch, at each return to the front, and every 10 minutes while in front, the device reads every library key in
the key store. The key store has no notice of an item arriving, so it is read again; a read costs little.

- **No key and no library**: start one at once. Make the library id and key; write the key to the key store (a
  duplicate means it is already there: read it, never overwrite); claim the library on the server; join it, which
  for a new library is steps 2, 4 and 5. Writing the key before the claim means a crash never leaves a claimed
  library whose key is nowhere. The device needs the server for the claim; offline, it waits, and reads the key
  store again first when it is back, so it starts no library when another device's key arrived meanwhile.
- **Keys present**: the **oldest library** is the one whose id is smallest. A UUID of version 7 starts with its time
  in milliseconds, so the smallest id is the earliest made, and ids made in the same millisecond still compare by
  their random bytes, so every device makes the same choice. A device on any other library joins the oldest.
- **A key whose library the server does not know** (`notFound` at admission) is skipped and tried at the next read:
  its device may have written the key and not yet claimed it.

Two devices that start at once each make a library and upload to it; when the keys reach each other, the younger
joins the older and deletes its own. Nothing is lost on either.

### When a device's library is gone

A library route answering `notFound`, or the socket closing with `libraryDeleted`, means the library this device is
on has been deleted: the device that joined the oldest library deleted it, or the server was emptied by hand. A
library this device has used cannot be "not yet claimed". The device:

1. deletes that library's key from the key store, which is safe because the Worker never lets a deleted library's id
   be claimed again;
2. reads the key store, and joins the oldest library there; or, when there is none, starts a library of its own.

Its notes are all on the device, and joining brings them in, so nothing is lost.

### As built (#158)

Joining is `notebook-sync`'s `Joining`, a state machine inside `SyncRounds` that every round starts with when it has
no session or was asked to read the key store again (`SyncRounds::read_key_store_again`, at each `Foreground`). Its
steps are the rounds' own: `ToApp::AskKeyStore` answered by `ToEngine::KeyStoreAnswered`, part work, and
`RoundStep::Account(AccountRequest)` answered by `SyncRounds::take_account_answer`, so the sync thread and the
multi-device harness run the same machine. What it settles:

- **The device key** is the item `device` of the device key store, `01` followed by the 32-byte private scalar,
  made from random bytes at the first round and never overwritten. The library key's item is `01` followed by its 16
  bytes ("The library key"); an item of another form is skipped.
- **The row of `sync_library`** says which library the file is on and as which device; a file whose `device_id` is
  another device's is treated as on no library ("A copied library file").
- **The same library as the file, with a session more than a day from expiry**: no request at all. Otherwise the
  device signs in, and is admitted first when signing in answers `notLinked`.
- **Joining** is `SyncPartWork::JoinLibrary`: in one piece of part work it finds an untouched starter notebook, points
  `sync_library` at the library with the session, a cursor of 0 and the younger library left, forgets every version
  and keeps every base, and queues every notebook, note and block (storage's `queue_everything`). The rounds then
  pull from 0. A record whose payload equals its kept base is still pushed when it has no version, as a create, since
  the library joined may not hold it.
- **The starter notebook is dropped before the first pulled page that brings another notebook**, not after the whole
  pull as step 4 first said: applied first, that notebook would meet the starter notebook's name, and the merge would
  number one of them, so the person's real notebook could end up named `Notebook 2` on every device. The drop is a
  remote change of its own that removes the starter notebook's blocks, notes and notebook, none of them staying queued,
  and the app switches to the first notebook listed once the open one is gone. A starter notebook that the server holds
  as a record of the library joined, or that was written in or renamed since joining, is kept. So is one written in
  while it is being dropped: the open library saves what is unsaved before the drop, storage then refuses the notebook's
  removal for the note the save made, or the item of a block it changed, and each item but the last is written only with
  the next, so the notebook stays whole. The drop's receipt lists every item as gone, but it records only the items
  written, so a notebook that stays is still queued and is pushed. The page is applied all the same, and the notebook is
  numbered if its name is taken (the script `starter-notebook-typed-in-as-another-library-is-joined-is-kept`). The
  engine keeps the starter notebook in mind until a page drops it or the pull has applied every page, so a round that
  fails before then, offline or refused, leaves it to be dropped by the next.
- **Leaving** happens at the end of a round whose push found nothing left to send: sign in to the younger library,
  `DELETE` it, delete its key, and clear `left_library_id`, so a crash leaves it to the next round.
- **A library that is gone** is found by `notFound` on a pull or a push, or on signing in to the file's own library:
  its key is deleted and the key store read again, which joins the oldest left or starts a library. `unauthorized`
  signs in again. A round connects again at most twice.
- **A key whose library the server does not know** is skipped until the next read. The key of a library this
  device is starting is remembered until its claim is answered, so a claim that met no reply is retried rather than
  skipped; the key is deleted if an older key arrives first.

`docs/not-yet.md` lists what this leaves out: the starter notebook kept in memory only, a key never claimed, the
joining part work's length, and leaving a library whose sign-in is refused.

### A copied library file

When `sync_library.device_id` is not this device's id, the file was made on another device and copied here. The
device forgets every version and the session, keeps the bases, and joins the library its key store holds, as above.
A copy then merges into the library like any device's notes, instead of replaying another device's pushes.

## Threads and crates

### The sync contract

The app does not know what syncs it. Between `notebook-app` and the sync engine stands the **sync contract**, the
crate `notebook-sync-contract`: the messages below, and the two ends they pass between. `notebook-app` depends on
it and on no crate of the engine; the engine's crates are everything listed under `sync-engine` in `layers.toml`,
and a check keeps every crate but them, the programs and the test-only crates from depending on one (rule 12, ADR
0019). The library, the editor and the sidebars see the same and less: `notebook-library` takes storage's remote
change, and the sidebars and `notebook-editor` see nothing of sync.

| To the engine | When |
|---|---|
| `Foreground`, `Background`, `Close` | The lifecycle |
| `Saved` | A save was written, one sent before a read of blocks included, so the change queue may hold more |
| `ChangeApplied { change, refused }` | Step 4 of "Applying a slice" is done for the remote change of that number |
| `KeyStoreAnswered(KeyStoreAnswer)` | The host answered a key store request the engine asked for |

| To the app | What the app does |
|---|---|
| `Status(SyncStatus)` | Keeps it as the newest sync status |
| `RemoteChange { change, remote_change }` | Takes it in ("Applying a slice") |
| `AskKeyStore(KeyStoreRequest)` | Sends the host service, and passes its reply back |

- **The app's end is `SyncEngine`**, made over a `SyncEngineLink` as `Storage` is over a `StorageLink`: sending
  never waits, messages are taken when the interface thread is woken, and the app hands the link a function that
  wakes it, which calls the host's `ThreadWaker` (`docs/design/host-contract.md`, "Wakes from another thread").
- **The program makes the engine and hands the app its end**, as it starts the storage thread and hands the app
  `Storage`. A program built with no server address makes none, the app holds no `SyncEngine`, and no sync status.
  The app sends `Close` in place of the first `Foreground` when the host's `secrets` ability is `Unavailable`.
- **The rules of the contract**, which every engine keeps:
  - it starts nothing before the first `Foreground`, and sends nothing after `Close`;
  - it never writes a notebook, note or block. Content from another device enters only as a remote change;
  - it sends one remote change at a time, the next after `ChangeApplied` for the one before;
  - the app answers each `AskKeyStore` once, in the order asked;
  - the newest `Status` is the one the app keeps.
- **It depends on `notebook-model` and `notebook-store`** and nothing else: a remote change is storage's type, and
  its items are model values. The key store requests are the contract's own three, read every key of a store,
  write one and delete one, for the library keys or the device key, with bytes that print as their count alone.
  `notebook-app` turns them into the host's `ReadSecrets`, `WriteSecret` and `DeleteSecret` with the service names,
  so the engine does not see the host contract, and a test's service names stay the app's to pass.
- **Why a crate of its own.** The messages are neither storage's (the status, the key store and the lifecycle are
  nothing a table holds) nor the library's (the engine would then depend on the whole open library to name a
  message, and the notes sidebar on it for a status). The host contract is a kit crate and may not hold a
  notebook's types. A small crate at layer 2 is seen by the app and the sidebar above it and by the engine beside
  them, and holds no behaviour.
- **Two things stand behind it from the start**: the sync thread of `notebook-sync-net`, and the multi-device
  harness, which steps the same engine with no thread ("Testing"). A test of the app alone can stand a scripted
  link there, to show a status or a remote change with no engine at all.

**The contract is the seam for another engine, and `SyncServer` is not a seam for another server.** `SyncServer`
in `sync-protocol` is this server's protocol: its routes, its versions, tombstones and cursors, its admission. It
has two things behind it, the network client and the in-memory server, so that tests run without a network. It is
not meant to front another kind of backend, such as CloudKit, Convex or a CRDT's relay, and nothing is to be
shaped so that one could stand there. Such a backend would be another engine behind the sync contract, with a
protocol of its own.

### The sync thread

Two threads of the engine's own, and no async runtime (ADR 0008):

- **The sync thread** runs the rounds: HTTP requests, which block it, sealing and opening, merging, and the messages
  of the contract. It waits on its channel with a timeout set to its next deadline (a backoff or the next key store
  read).
- **The socket thread** owns the WebSocket. It blocks reading with a 30 s timeout, sends the ping when the timeout
  passes, and passes every frame to the sync thread's channel. The sync thread stops it by shutting the connection
  down from its side. One thread cannot wait on both a socket and a channel without polling, and polling would keep an
  iPhone awake.

What the sync thread does with each message and event (`notebook-sync-net`'s `sync_thread.rs`):

| Arrives | The sync thread |
|---|---|
| `Foreground` | Starts the backoffs again, opens the socket if it is shut, and asks for a round |
| `Background` | Shuts the socket and forgets any wait for a retry; the round under way finishes, and a later `Saved` still runs one |
| `Saved` | Asks for a round |
| `Close`, or the app's end dropped | Shuts the socket and ends |
| `ready` on the socket | Starts the socket's backoff again and asks for a round, since a change may have come while it was shut |
| `changesAvailable` | Asks for a round |
| The socket closes or cannot open, while the app is in front | Opens it again after the socket's own backoff, from 2 s |
| A round ends on a failure, while the app is in front | Asks for a round again after the backoff of "Rounds" |

The socket thread holds a clone of the connection's TCP stream, which the sync thread shuts down to stop it; each
socket has a number, so news from one the sync thread has given up is dropped, and one that opens after it was
given up is shut at once.

A program's engine joins on its own (#158): the sync thread runs `notebook-sync`'s rounds, which ask the key store
through the app and the server through `RoundStep::Account`, and takes the time and random bytes from the system
(`notebook-sync-net`'s `SystemSources`). It waits for its backoffs and its reads of the key store by a
`SyncThreadClock`, the system's in a program and one the test moves in `notebook-sync-net`'s tests, which run it
against a scripted server on a local port. It reads the key store again at each `Foreground` and every
`KEY_STORE_READ_INTERVAL` (10 minutes) while the app is in front, and opens the socket again on whichever library
the device is signed in to after joining another or signing in again. A socket's `libraryDeleted` or
`unauthorized` asks for a round, whose requests then meet `notFound` or `unauthorized` and act on it.

The sync thread reaches the library file by part work ("How the engine's tables live in the file and are reached").
It never writes a notebook, note or block: those go through the interface thread ("Applying a slice").
`notebook-sync`'s rounds give each piece of part work as plain data, and its module of statements runs it against a
`PartTransaction`, so the thread and the harness run the same ones:

| Part work (`SyncPartWork`) | Answer |
|---|---|
| `ReadSyncLibrary` | `SyncLibrary`: the row of `sync_library`, the library, device, session and library left |
| `JoinLibrary(JoinedLibrary)` | `Joined { starter }`: the file pointed at the library with a cursor at its start, every version forgotten, every base kept and every notebook, note and block and the library's settings and ignored words queued; the device's untouched starter notebook, if it had one, which holds no synced value of its own |
| `WriteSession(StoredSession)` | `Done`: the session kept |
| `ForgetLeftLibrary` | `Done`: the younger library left forgotten |
| `ReadStarterToDrop(NotebookId)` | `StarterToDrop`: what dropping the starter notebook removes, blocks first, each with its change number |
| `ReadCursor` | `Cursor`: the pull cursor, or none before the first page |
| `WriteCursor(Cursor)` | `Done` |
| `ReadForMerge(Vec<RecordToRead>)` | `ForMerge`: each record's notebook, note or block, or the library's settings or ignored words, its base and version, its change number, and any block holding its order key |
| `ReadChangeQueue { after, count }` | `ChangeQueue`: up to `count` queue rows after `after`, oldest first, each with what it names, its base and version, and whether its deletion is held back behind its parent's |
| `RecordsPushed(Vec<PushedRecord>)` | `Done`: per record, a base and version written and the queue row settled, the queue row settled and what was agreed forgotten if asked, a version moved, or a tombstone's version with an empty base |
| `QueueBesideTombstone { record, version, after }` | `QueuedBeside`: the records queued beside a record answered `tombstone`, a piece at a time, and the tombstone's version once every one is |
| `StartPullFromStart { generation, forget_versions }` | `Done`: the cursor at the start of `generation`, every record agreed unconfirmed, and every version forgotten if asked |
| `ConfirmRecords(Vec<ContentId>)` | `Done`: the records seen by a pull from the start confirmed |
| `ReadUnconfirmed { after, count }` | `Unconfirmed`: of up to `count` records still unconfirmed, notes first, then blocks, then the library's settings and ignored words, then notebooks, those that do not wait for their first push, and the last one read |
| `Hold { … }`, `ReadHeld`, `Release { names }` | Not built: `sync_held` is in `docs/not-yet.md` (#276) |

The key store is reached through the host, which answers on the interface thread, so its requests pass through the
app, as every host service does.

### Crates

| Crate | Owns | Must not contain |
|---|---|---|
| `notebook-sync-contract` | The sync contract: the messages between the app and whatever syncs it, the sync status, the key store requests, and the app's end, `SyncEngine`. Not a crate of the engine | Behaviour, an engine's types, the host contract |
| `sync-protocol` | The Worker's protocol, as plain data: routes, request and reply bodies, base64url, cursors and results; and the client's cryptography: the derived keys, the envelope, the admission proofs, the device key, its id and the signed message. Nonces and keys are passed in. The trait `SyncServer`, each request and its reply, which the network client and the in-memory server stand behind. A kit crate: record names are text to it. | Input or output, time, randomness, Notebook types |
| `notebook-merge` | The merge rules: a notebook, a note and a block merged three ways against the last agreed copy, keeping both, the deleted state, numbered names and repaired order keys. Pure values. Used by `notebook-sync` alone | Storage, the network, payloads |
| `notebook-sync` | The engine: records and payloads, their canonical encoding, rounds as a state machine with inputs (replies, frames, answers to part work, the contract's messages) and outputs (requests, part work, the contract's messages), joining, the sync status, the remote change it hands the interface, and its file part: the three `sync_` tables and the statements on them | Input or output, threads, a TLS library, a statement that names a table of storage's |
| `notebook-sync-net` | The sync thread and the socket thread: HTTPS through ureq, the WebSocket through tungstenite, TLS through rustls with ring and rustls-platform-verifier, behind `SyncServer` as `NetworkServer`; drives `notebook-sync`'s state machine with its backoff, finds the server's address, and is the engine's end of the contract in the programs | Merge rules, queries |
| `sync-test-server` | The in-memory server: the Worker's rules on records, versions, tombstones, pages, cursors, quota, throttling, admission and sessions, behind `SyncServer`, with knobs a test turns; the contract scenarios | Shipped code |

Layers, as `layers.toml` would hold them:

```
3  notebook-editor     notebook-drawing   interface-kit    notebook-sync
2  notebook-library    notebook-view      text-layout      host-contract    notebook-sync-contract
1  notebook-editing    notebook-store     notebook-merge   drawing
0  notebook-model      geometry           sync-protocol

adapters:     … notebook-store-sqlite    notebook-sync-net
test-only:    … sync-test-server
sync-engine:  sync-protocol    notebook-merge    notebook-sync    notebook-sync-net    sync-test-server
```

- `sync-protocol` depends on nothing of ours, so it is a kit crate at layer 0.
- `notebook-sync-contract` depends on `notebook-model` and `notebook-store`. `notebook-app`, the notes sidebar and
  `notebook-sync` depend on it. `notebook-library` does not: it is handed storage's remote change.
- `notebook-merge` depends on `notebook-model`. It stays a crate of its own, though only `notebook-sync` uses it
  now, because its rules are tested alone with generated input, and it builds beside `notebook-store`.
- `notebook-sync` depends on `notebook-model`, `notebook-merge`, `notebook-store` (file parts, part work and the
  remote change), `sync-protocol` and `notebook-sync-contract`. Nothing below the programs depends on it but
  `notebook-sync-net`.
- `notebook-sync-net` is an adapter, like `notebook-store-sqlite`: heavy libraries and threads, used only by the
  programs and tests.
- `sync-test-server` depends only on `sync-protocol`, and is used by the tests of `notebook-sync` and by
  `notebook-test-support`, whose multi-device harness runs on it.
- **The layers alone do not hide the engine.** `sync-protocol` and `notebook-merge` sit below the library, where
  any crate above could depend on them, and they stay there so that rule 7 checks them for the web and Android,
  which it would not if they were adapters. So the engine's crates are listed by name under `sync-engine`, and rule
  12 forbids every crate but them, the programs, the tools and the test-only crates to depend on one, in tests too.
  A test of the app reaches the engine only through `notebook-test-support`.
- **`SyncServer` is in `sync-protocol`, not `notebook-sync`** (#152), so that `sync-test-server` stands behind it
  while depending only on `sync-protocol`, and the contract scenarios, which live in `sync-test-server`, run through
  it against both servers. It is plain data and a trait, with no input or output of its own: a reply is a
  `ServerAnswer`, a refusal, no reply (`NoReply`, which a lost reply and a network that is down both give), or a
  reply that breaks the protocol. A socket is a `SocketId` whose events, frames and its close, a caller asks for,
  waiting up to a time it gives.

### What replacing the engine would consist of

Another engine, for another server or another way of merging, would be:

| Written anew | Changed | Not touched |
|---|---|---|
| The engine's crates, which stand behind `SyncEngineLink`, keep the contract's rules and bring content in as remote changes | The programs' few lines that make the engine and hand the app its end | `notebook-app`, `notebook-library`, `notebook-editor`, the sidebars and the toolbar |
| Its file part, for whatever it must remember, whose first step may drop the `sync_` tables | The names under `sync-engine` in `layers.toml`, and the place rule 4 lets it keep statements | `notebook-store`'s tables, its change queue, file parts, part work and `ApplyRemoteChange` |
| Its server and the stand-in its tests run on | The multi-device harness in `notebook-test-support`, which steps the new engine; its script steps keep their meaning | The host contract and the key store; the notes sidebar's words for each status |

What the contract does not carry, and so what another engine could not change without changing the app: an engine
brings content in as whole notebooks, notes and blocks, written between saves; it reports one of the six states of
"The sync status"; and it keeps its secrets in the host's key store or nowhere. An engine that merged inside the
editor keystroke by keystroke, as a CRDT of the text would, does not fit this contract, and the contract is not
shaped to fit it.

Heavy libraries, each seen only by the crates beside it:

| Kind | Libraries | Crates |
|---|---|---|
| Cryptography | `p256` 0.14.0 (with `ecdsa`), `aes-gcm` 0.11.1, `hkdf` 0.13.0, `sha2` 0.11.1 | `sync-protocol` |
| JSON | `serde_json` 1.0.154, on `serde` 1.0.229 | `sync-protocol` |
| Network | `ureq` 3.5.2, `tungstenite` 0.30.0, `rustls` 0.23.46 (no default features, `ring`), `rustls-platform-verifier` 0.7.1, `ring` | `notebook-sync-net` |

Versions were read from crates.io on 22 November 2026; those below 1.0 are pinned exactly (`docs/architecture.md`,
"Libraries").

- **`serde` is not kept to one crate.** winit and parley reach it already, so `layers.toml` names only `serde_json`
  as heavy, seen by `sync-protocol` and by the `xtask` tool. A crate that depends on `sync-protocol` reaches
  `serde_json` and the cryptography through it, and is added beside them in `layers.toml` when its code lands.
- **No randomness in the cryptography.** `p256` and `aes-gcm` are built without default features, so neither brings
  `getrandom`, which does not build for the web without a feature of its own. The device key is made from a scalar
  of 32 random bytes the caller passes (and tries again in the rare case it is not below the curve's order), and a
  signature takes its nonce from RFC 6979, which needs none.

- **RustCrypto in the protocol, ring only under TLS.** `sync-protocol` must compile for the web and Android (rule 7).
  The RustCrypto crates are Rust alone; ring builds C and assembly for its target, which the check for Android cannot
  do on Linux. ring stays inside the adapter, where rustls needs a provider and adapters are exempt.
- **Base64url is written in `sync-protocol`,** a few dozen lines, because the Worker refuses padding and a tail with
  bits left over, and the client must refuse the same strings it does; Solid's tests above pin it.
- ring cross-compiles for `aarch64-apple-ios` on Linux with the SDK `tools/setup-apple-linux.sh` copies, with
  clang and `llvm-ar` as `tools/build-apple-linux.sh` sets them (checked on 23 November 2026 by #159, before
  anything else of `notebook-sync-net` was written). `cargo xtask check platforms` cannot build it without the SDK,
  as it cannot build rusqlite's SQLite, so `exceptions.txt` names it.

### The host's key store

A host service, since it answers later (`docs/design/host-contract.md`, "Host services"):

| `ServiceRequest` | Reply | Notes |
|---|---|---|
| `ReadSecrets { store }` | `SecretsRead(Vec<Secret { account, bytes }>)` | Every item of the store |
| `WriteSecret { store, account, bytes }` | `SecretWritten` or `SecretAlreadyThere(bytes)` | Never overwrites |
| `DeleteSecret { store, account }` | `SecretDeleted` | Also when the store did not hold it |

The bytes are `SecretBytes`, which print as their count alone, so that no log, panic or failed test prints a key.
A host refuses (`Failed(Refused)`) an account it cannot keep, such as one that is not a plain file name on Linux.

`SecretStore { service, shared }` names the items: `shared` true for library keys, which reach the person's other
devices, and false for the device key, which stays on this one. A host answers `Failed(Unavailable)` when it cannot
keep secrets.

| | iPhone, and the Mac once signed with a profile | Linux | The Mac signed ad hoc |
|---|---|---|---|
| Library keys (`shared`) | `kSecClassGenericPassword`, service `com.maoniva.notebook.library-key`, account the library id, `kSecAttrSynchronizable` true, `kSecUseDataProtectionKeychain` true, `kSecAttrAccessibleAfterFirstUnlock`; write `SecItemAdd`, where `errSecDuplicateItem` answers `SecretAlreadyThere` with the stored bytes; read `SecItemCopyMatching` without an account, `kSecReturnAttributes`, `kSecMatchLimitAll`, then each item; delete `SecItemDelete`, which removes it on every device; no update; `errSecMissingEntitlement` answers `Failed(Unavailable)` (`docs/research/apple-synced-keychain.md`) | A file per library, `library-keys/<library id>`, in the data folder; the folder mode 0700, each file 0600, written to a new name and hard-linked into place, which fails when the file is there, so not even another program writing at once overwrites a key | `Failed(Unavailable)` |
| The device key | The same calls with the service `com.maoniva.notebook.device-key`, `kSecAttrSynchronizable` false and `kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly` | `device-keys/<account>` in the data folder, kept as library keys are | `Failed(Unavailable)` |

The host ability `secrets: Secrets` says which: `Shared` (the iPhone, and the Mac once signed), `DeviceOnly`
(Linux) or `Unavailable` (the Mac signed ad hoc, and the test host unless a test gives it a store). Shared code runs
the same way for `Shared` and `DeviceOnly`; on Linux only a test or a developer tool puts another device's key in
place (`tools/sync-library-key.py`), and joining from the app on Linux is a row in `docs/not-yet.md`. With
`Unavailable` the app starts no sync and holds no sync status: a Mac app signed ad hoc cannot sync.

On Linux the service names the folder: the service's last part after a `.`, followed by `s`, so `library-keys` for
`…library-key`, `device-keys` for `…device-key` and `test-library-keys` for `…test-library-key`. One rule for every
store keeps each secret's account, which a single file named `device-key` would lose. The Linux host keeps its key
store in the data folder `WindowOptions::data_folder` names (`host_linux::FileKeyStore`); with none, it answers
`Failed(Unavailable)`. The iOS host answers from the keychain (`host_apple::SyncedKeychain`); the macOS host answers from the
keychain too and reports `Shared` when its signature claims `com.apple.application-identifier`
(`host_apple::signed_for_keychain`, `host_macos::macos_abilities`), which only a build signed with the owner's Mac
development profile does (`tools/bundle-mac-linux.sh`), and otherwise answers `Failed(Unavailable)` and reports
`Unavailable`. A window a script drives reports `Unavailable` either way. The test host answers from a
`host_test::TestKeyStore` a test gives it, when the test calls `answer_key_store_requests`; the shared items of one
test key store reach every key store made from it by `another_device`, as iCloud Keychain does, so the multi-device
harness gives each device its own.

`tools/sync-library-key.py <from data folder> <to data folder> [--library <id>] [--store <folder>]` copies library
keys between two data folders under `/var/tmp`, kept as the Linux host keeps them, never over a different key, and
refuses any path through `com.avinoam.notebook` or `com.avinoam.notebook2`.

On the iPhone, `notebook-ios` launched with `NOTEBOOK_KEY_STORE_CHECK` set opens no library: it writes a throwaway key
in the store `com.maoniva.notebook.test-library-key`, writes it again with other bytes, reads it back, deletes
it, prints each call and its answer without the bytes, and exits with success when each answer was right
(`host_shared::check_key_store`, which the Linux host's tests run on files). `notebook-desktop` does the same with
`NOTEBOOK_KEY_STORE_CHECK` set, on the Mac in the keychain and on Linux in the data folder's files, and
`tools/mac-app-linux.sh key-store-check` runs it on the Mac.
The app passes the service names, and every test that runs on the Mac or the iPhone passes
`com.maoniva.notebook.test-library-key` and `…test-device-key`, so no test reads, writes or deletes the owner's
real library key.

**A developer's address syncs through the test key stores (#164).** A program syncs through the app's own key
stores only with the address built in. With an address from `NOTEBOOK_SYNC_SERVER`, which only a developer build
reads, `notebook-desktop` and `notebook-ios` pass the test key stores' names, and `notebook-ios-scenarios`, which
reads the variable in any build in its own `start_sync_with_the_address_in_the_environment`, always passes them:
`start_program_sync` says where its address came from (`AddressSource`), and the program chooses the names by it.
So a developer's run against a local or deployed Worker never reads or writes the person's real library key, on any host; on Linux its keys are in `test-library-keys` in
the data folder. The test programs on the Mac and the iPhone, bundled as `com.maoniva.notebook.scenarios` beside the
app, claim the keychain access group of `com.maoniva.notebook.test`, never the app's, so iCloud Keychain carries a
test library key between them and no further (`tools/bundle-mac-linux.sh` and `tools/bundle-ios-linux.sh`,
`--identifier`).

- **No device name.** The label is the empty name sealed ("The device key and the session"), so no host service
  for the device's name is needed now.
- **No network reachability ability.** A request that fails is the only reliable answer to whether the server can be
  reached; the platform's reachability only says when to try again sooner, and the backoff is at most 60 s while the
  app is in front, and none at a return to the front. Reconnecting the moment the network returns is a row in
  `docs/not-yet.md`.

## The sync status

The engine reports the state as the sync contract's `SyncStatus`, and the app keeps the newest. Nothing shows it for
now (#511, `docs/not-yet.md`); the words below are what a way of showing it would say, as the notes sidebar's line
did, never a dialog. When more than one state holds, the first in this table is the one told:

| State | Shown when | Words |
|---|---|---|
| Offline | The last request could not reach the server: no connection, the name not found, TLS failed, or a timeout. Until a request succeeds | Offline – changes will sync when you’re connected |
| Unavailable | The server answered but refused or failed: down, over the quota, over a daily limit of the free plan, or any failure the app cannot act on. Until a request succeeds | Sync unavailable |
| Syncing | A round has had records to send or receive for a second or more, and until it ends; and all through joining | Syncing… |
| Not read | `sync_held` holds a record that cannot be read or that waits | Some changes couldn’t be read |
| Not read, newer | `sync_held` holds a record in a newer format | Some changes couldn’t be read. Update the app to see them. |
| Up to date | Nothing above: the change queue is empty, and the last pull reached the end of the library | Up to date |

- **A second before "Syncing…"**, so the push after each save, a fraction of a second, does not make the status flicker.
  While it waits, the status stays what it was.
- **How the engine tells it.** A round tells nothing as it starts. It tells `Syncing` at its first step once it has
  pulled a page that holds records or deletions, or sent a push, and `SYNCING_TOLD_AFTER_MILLISECONDS` (1,000) have
  passed on the engine's clock since it started; at once when it points the file at a library it joins or starts
  (`JoinLibrary`); and the state it ends in when it ends. So "Offline" and "Sync unavailable" stay until a round has
  had a request answered and either ended or synced for a second. The step comes after a request is answered, so a
  single request that takes longer tells `Syncing` only once it is answered (`docs/not-yet.md`).
- **The punctuation is typographic**: the dash is U+2013 with a space each side, the ellipsis U+2026, the
  apostrophe U+2019.
- The status is part of what a script reads: `expect sync status up to date`.
- A device with no key store or no server address holds no status.

## The server

The Worker is copied from `services/sync` on `origin/rewrite/solid` to `services/sync` here, with the protocol it
imports from `packages/sync-client/src/Protocol` copied into `services/sync/src/Protocol`, so it builds on its own.
Paths below are in `services/sync`. Its tests run with `pnpm` under `vitest` and Miniflare, as before, outside
`cargo xtask check` (ADR 0018).

### Kept

| What | Files | Why |
|---|---|---|
| One SQLite Durable Object per library, with `meta`, `records`, `devices`, `sessions`, `challenges` and `recovery` | `src/Library.ts`, `src/Schema.ts` | A library is one object, so one library's writes are serial and no lock is needed |
| Records with versions from one sequence, compare-and-swap on push, one transaction per push, results per record | `src/Records.ts`, `src/RecordRoutes.ts` | The base of the merge: the server refuses a write made against a stale copy and does nothing else with it |
| Pull pages of 400 records or 2,000,000 bytes, the cursor with the tombstone floor, `cursorExpired` | `src/Records.ts` | A page fits one request's CPU and memory; the floor says when a deletion may have been missed |
| `POST /records` by name, 64 at a time | `src/Records.ts` | Retrying held records |
| Tombstones kept 90 days, then pruned | `src/Records.ts`, `TOMBSTONE_RETENTION_MS` | A deletion must reach a device away for weeks; a device away longer pulls everything |
| The claim, admission by proof, sessions from a signed challenge | `src/DeviceRoutes.ts`, `src/Devices.ts`, `src/Recovery.ts`, `src/Crypto.ts` | As "The library key and the device" |
| `DELETE /lib/:id`, which leaves the id refused for ever | `src/DeviceRoutes.ts`, `src/Schema.ts` | Leaving a younger library; a deleted id can never be claimed again, which makes deleting its key safe |
| 1,200 requests a device a minute | `src/Throttle.ts`, `RATE_LIMIT_*` | A device in a loop cannot use up the free plan's day for every device |
| The hibernating WebSocket with `hello`, the hello deadline, `changesAvailable`, `libraryDeleted`, `unauthorized`, and pings answered without waking | `src/Sockets.ts`, `src/Alarm.ts`, `src/Library.ts` | Changes reach another device within a second while costing nothing when quiet |
| `commit`, which checks the library and the session again in the same synchronous transaction as the work | `src/Context.ts` | A request that awaited through a deletion or an expiry stores nothing |
| `/health`, and the test build's clock and request gates | `src/index.ts`, `test/Worker/Entry.ts`, `test/Worker/Hooks.ts` | The setup script checks the deploy; the tests pause a request midway to force races |

### Cut

| What | Files | Why |
|---|---|---|
| R2 and photos: `PUT` and `GET /lib/:id/blob/:key`, the `blobs` table, `collectBlobs`, the alarm's collection, `blob` on saves and records, `failed(missingBlob)`, `BLOBS`, `BLOB_GRACE_MS`, `[[r2_buckets]]` | `src/Blobs.ts`; `src/RecordRoutes.ts`, `src/Records.ts`, `src/Alarm.ts`, `src/Env.ts`, `src/Schema.ts`, `wrangler.toml`; `test/Blobs.test.ts`, `test/Worker/HeldBucket.ts`, the blob test of `test/Limits.test.ts`; `Protocol/Records.ts`, `Protocol/Routes.ts` | ADR 0018: photos return with transcription. As it stands the alarm after a deletion throws without the bucket |
| Link offers and the `Directory` | `src/Linking.ts`, `src/OfferRoutes.ts`, `src/Directory.ts`, their routes in `src/index.ts`, `src/Dispatch.ts`, `src/Context.ts`, the `link_offers` table, `linkClaimed`, the `DIRECTORY` binding and its class in the migration; `test/Linking.test.ts`, `test/Support/Linking.ts`; `Protocol/Linking.ts` | No link code. The `Directory` only maps offers to libraries |
| The device list and removing a device: `GET /lib/:id/devices`, `DELETE /lib/:id/devices/:deviceID`, `listDevices`, `revokeDevice`, `closeDevice`, the `revoked` frame | `src/DeviceRoutes.ts`, `src/Devices.ts`, `src/Sockets.ts`; the device list and revocation tests of `test/Auth.test.ts` (from line 130) and `test/Sockets.test.ts` | Not built: a removed device would admit itself again from the key store |
| `POST /lib/:id/reset` | `src/RecordRoutes.ts`, `resetRecords`; the reset tests of `test/Records.test.ts` (from line 265) and `test/Sockets.test.ts` | Nothing resets a library; `DELETE` and joining the oldest do that job. Generations stay in the cursor, at 1 |
| Departure | client only | There is no Stop Syncing |
| CORS: `withCors` and the `OPTIONS` answer | `src/index.ts`, `src/Http.ts` | No browser calls the server |

The Durable Object migration `v1` lists only `Library`. Nothing was ever deployed, so the first migration can
change.

What went with the cut, found while making it (#148):

- With no way to remove a device, the `revoked_at` column of `devices`, the `deviceRevoked` error, and the check of
  it in sessions went too. The close code 4401, which the `revoked` frame shared with `unauthorized`, stays as
  `unauthorizedCloseCode`.
- `DELETE /lib/:id` no longer sets an alarm: it was there to collect the library's blobs. The alarm now only closes
  sockets that never said hello.
- The `records` table loses `blob_key` and `blob_bytes`, and the `blobs` and `link_offers` tables are gone.
- The tests that linked a second device admit it by the recovery proof instead (`admitDevice` in
  `test/Support/Client.ts`). The test of records by name that revoked a device while its request was read now
  deletes the library instead, which goes through the same check in `commit`. `test/CutRoutes.test.ts` shows that every cut route answers `notFound` and
  that no answer carries a CORS header.

### Changed

| Change | Files | Why |
|---|---|---|
| `workers_dev = true` | `wrangler.toml` | Otherwise the Worker has no public address |
| `QUOTA_BYTES = "500000000"` | `wrangler.toml` | The free plan stores 1 GB per object; 5 GiB would fail as `SQLITE_FULL` before `quotaExceeded` |
| `prepare` writes no row | `src/RecordRoutes.ts`: the `prepare` case no longer calls `touchDevice`, which is removed from `src/Devices.ts`; `last_seen_at` is still written at each sign-in, when a session opens | Once the free plan's rows written are used up for the day, a write fails; a `prepare` that writes would then stop pulls too, and only pushes should stop. The write at each sign-in stays, a row a session, though nothing reads `last_seen_at` now that the device list is cut |
| A save against a tombstone | `src/Records.ts`, `Protocol/Records.ts` | Below |

**A save against a tombstone.** Today `Batch.save` reads only live rows: a save with a version against a deleted
record answers `notFound`, and a save with `expectedVersion: null` against one recreates it, without its writer ever
learning of the deletion. After the change it reads the row whether deleted or not:

| Row | `expectedVersion` | Result |
|---|---|---|
| Live, version `v` | `v` | `saved(new)` |
| Live | anything else, null too | `conflict(server record)` |
| Tombstone, version `t` | `t` | `saved(new)`: the record comes back under its name, `deleted = 0` |
| Tombstone, version `t` | anything else, null too | `tombstone(t)`, a new result `{status: "tombstone", name, version}` |
| None, or pruned | null | `saved(new)` |
| None, or pruned | a version | `notFound` |

So a record comes back only when its writer has seen the deletion and chose to bring it back, and two devices that
both bring it back meet as an ordinary conflict. The `pushResult` codec in `Protocol/Records.ts` gains the
`tombstone` case.

The Worker's tests that change, and the ones added:

| Test | File |
|---|---|
| "updating a deleted record is notFound and deleting a missing one is deleted" becomes "updating a deleted record answers its tombstone's version, and deleting a missing one is deleted": `[{status: "tombstone", name, version: 2}, {status: "deleted", name: second}]` | `test/Records.test.ts` |
| "a recreated record after a deletion starts a new version" becomes "a save against a tombstone's version brings the record back with a new version": saved at 3, and a pull from 0 shows it live at 3 with no deletion | `test/Records.test.ts` |
| New: "creating over a tombstone answers the tombstone's version and changes nothing" | `test/Records.test.ts` |
| New: "two saves against one tombstone's version: the first brings it back and the second conflicts with it", from two devices | `test/Records.test.ts` |
| New: "a save against a pruned tombstone is notFound, and a create succeeds", with the frozen clock past 90 days | `test/Tombstones.test.ts` |
| New: "prepare writes no row", through a test build hook that reports the rows the last request wrote | `test/Records.test.ts`, `test/Worker/Entry.ts` |
| New: "the deployed quota refuses a push past 500,000,000 bytes and still answers a pull", through a test build hook that sets a library's used bytes | `test/Quota.test.ts`, `test/Worker/Entry.ts` |
| Every test of a cut route is removed with it | as under "Cut" |

What the changes brought, found while making them (#149):

- The test build's `Library` counts the rows each request writes by wrapping `sql.exec` and summing each cursor's
  `rowsWritten`; `/__test/rows-written/<library>` answers the count for that library's last request. The same
  build answers `/__test/used-bytes/<library>?bytes=<n>`, so the 500 MB quota is tested without pushing 500 MB.
- A test server started without a setting takes it from the `[vars]` of `wrangler.toml`, so a test that sets
  nothing runs what is deployed, and a change to a deployed limit is seen by the tests.
- A save is checked against the row whether deleted or not; a deletion still reads only live rows, so deleting a
  tombstone answers `deleted`, as before.

## Testing

Tests check behaviour through the highest seam that shows it, against literal values, with a fixed clock and ids made
from a seeded source.

- **Encoding and cryptography**, in `sync-protocol` and `notebook-sync`: every literal and vector of this note, the
  Solid tests listed under "Test vectors", and generated payloads that round-trip byte for byte.
- **Merge rules**, in `notebook-merge`: the generated-input tests under each rule, and literal cases ported from
  Solid's `packages/engine/test/Sync/SyncMerge.test.ts` (the cases of lines 92–147 and 270–346 that do not involve
  transcription), with times and formats as this note's rules give them.
- **Storage**, in `notebook-store-sqlite` on real files, with no engine: every write queues what it changed; the queue
  rule keeps a row changed after it was read; `ApplyRemoteChange` refuses an item whose change number moved or whose
  place is held, writes the rest and runs the receipt in the same transaction, and refuses the removal of a notebook
  that still holds a note; a file part's steps run at `Open`, and a part of a newer number refuses the file; the version
  guard of `docs/design/storage.md` covers the queue's tables and `file_parts`.
- **The engine's tables**, in `notebook-sync` on real files: each piece of part work against the three `sync_`
  tables, and the part's own version guard.
- **The sync contract**: the rules under "The sync contract", through the multi-device harness; and in the app's
  own scripts, a scripted link that sends a status or a remote change with no engine behind it.
- **The in-memory server**, `sync-test-server`. **The contract scenarios** run against it and against the real Worker
  under `wrangler dev` (Miniflare) with state under `/var/tmp/notebook-rust/worktrees/<worktree>/sync-worker/<run>/`,
  so the two never differ. Ported from `packages/engine/test/Sync/SyncProviderContract.ts`:

| Scenario | |
|---|---|
| 01 prepare names the library, its generation and the device | ported |
| 02 an unknown device is `notLinked`, and is admitted by its proof | changed: admission in place of linking |
| 03 an empty library pulls an empty last page | ported |
| 04 a full pull returns every live record; 05 a cursor returns only later changes; 06 every record once across pages | ported |
| 07 a created record is pulled back; 08 an update at the current version saves; 09 at a stale version conflicts; 10 creating over a live record conflicts; 11 deleting at a stale version conflicts | ported |
| 12 updating a missing record is `notFound`; and updating a deleted one answers `tombstone` with its version | changed |
| 13 deleting a missing record is `deleted`; 14 a deletion reaches an incremental pull | ported |
| 16 the writer round-trips; 17 a push replayed after a lost reply conflicts with what it wrote; 18 a batch at the limits round-trips | ported |
| 19 an expired cursor fails and a pull from 0 recovers | ported |
| 20 a deleted library answers `notFound` on every route and its socket closes with `libraryDeleted` | changed: deletion in place of reset |
| 21 a push by another device sends `changesAvailable` | ported |
| 24 throttling refuses pull and push with a delay; 25 the quota refuses only pushes | ported |
| 26 a pull of 401 records whose reply never arrives gives no part of a page, and the next pull from the same cursor gives the whole first page of 400, its cursor and `moreComing`, then the last page: a pull that moved the server's state fails it | changed: a lost reply in place of a cancelled request, since no request is cancelled midway in Rust's blocking client, whose answer is a whole page or none by its type, which gives the "no part of a page" half |
| 28 a save against the tombstone's version brings the record back under its name | new |
| 29 two admissions at once both succeed, one after reading the counter again | new |
| 30 a claim retried by an admitted device, the one that made the library or one admitted by its proof, answers the same, another device's is `libraryExists`; 31 a challenge is used once and only by its device; 32 a signature over another library's message, and a device id that is not its key's hash, are refused; 33 a challenge lives 60 s and a session 7 days, to the millisecond; 34 a wrong proof leaves the counter and admits nobody | new: what the server keeps between requests, from the Worker's `Auth`, `AuthExpiry` and `Recovery` tests ("Test vectors") |
| 35 records by name answer the live copy, `deleted` or `notFound`; 36 a request of another generation is refused with the library's generation | new |
| 37 a device keeps its eight newest challenges: of nine a millisecond apart, the first no longer opens a session | new: the cap of the Worker's `Devices`, which the in-memory server keeps too |
| 38 a socket opened with a token that is no session is told `unauthorized` and closed with 4401; 39 once a ready socket's session has expired, the next push by another device closes it the same way, in place of `changesAvailable` | new: the two places the Worker's `Sockets` refuses a socket |
| 40 a cursor ahead of the library's last change is `cursorExpired`; 41 a pull from 0 whose first page ends below the tombstone floor keeps going while its cursor carries the current floor, and is `cursorExpired` once the floor moves again; 42 three records of 700,000 bytes come in two pages; 43 a fetch of three such records answers the first two; 44 once a tombstone is pruned, a save against its version is `notFound` and a create is `saved` | new: the Worker's rules on cursors, pages and fetches that the in-memory server keeps too |
| 45 a deletion with no expected version deletes the live record whatever its version | new: the rule of a deletion with null under "Talking to the server" |
| 46 a record of the kind `settings`, under the name of a library's settings, is saved, updated and pulled back | new: the record of the library's settings under "Names" (#196) |
| 47 a record of the kind `ignoredwords`, under the name of a library's ignored words, is saved, updated and pulled back | new: the record of the ignored words under "Names" (#960) |
| 15 and 27 (attachments), 22 (a revoked device), 23 (a missing blob) | dropped with what they test |

How the contract runs (#152):

- **Each scenario is a function in `sync_test_server::contract`** that asserts literal values, run through
  `ContractServer`: `SyncServer` and the three knobs both servers turn, setting the clock, losing the next reply,
  and counting a library as holding some bytes. Each scenario has a library of its own, claimed and signed into by
  its first device at a fixed time, 1,800,000,000,000 ms.
- **Against the Worker**, `livetree task sync-worker` starts the Worker's test build (`test/Worker/Entry.ts`, the
  real Worker with the test hooks of "Changed") under `wrangler dev` on a free port, and runs the same scenarios in
  `sync-test-server`'s tests through a plain HTTP/1.1 client and WebSocket client on `std::net`, which need no TLS
  and no heavy library. The clock is the test build's `/__test/clock/<ms>` and the bytes its
  `/__test/used-bytes/<library>`. Both clients reach them through one wrapper, `sync_test_server::contract`'s
  `WorkerTestBuild`, which calls the hooks and loses a reply: the client reads the reply and the wrapper answers
  `NoReply` in its place. The test build has one clock,
  so the scenarios run one at a time (the `sync-worker` profile of `.config/nextest.toml`), and the default profile
  leaves them out.
- **The network client against the Worker**: the same task runs every scenario once more through `notebook-sync-net`'s
  `NetworkServer`, by `sync-test-server`'s list `EVERY_SCENARIO`; then two sync threads, each on a library file of
  its own, sync an edit through the socket within 5 s, and a device whose network a test cuts once the Worker has
  answered its push, so that the reply is lost, shows Offline, then catches up when the network returns, pulling the
  other device's edit and pushing one it made while away. Last, `tools/sync-two-programs-linux.sh` starts two real
  desktop programs under Xvfb, types into a new note in one, and fails unless the other's library file holds the text
  within 5 s.
- **The throttle is the deployed one**, 1,200 requests a minute, so scenario 24 makes 1,200 requests, about 20 s
  against the Worker.
- **The in-memory server's settings are the deployed ones** of `wrangler.toml`, which a test reads, so a change to a
  deployed limit fails until the in-memory server follows it.

- **The multi-device harness**, in `notebook-test-support`: two to four apps on test hosts, each with its own library
  file under `/var/tmp/notebook-rust/sync/<test>/`, its own key store and device key, on one in-memory server. Each
  device's sync state machine is stepped by the harness rather than by a thread, so a test decides when each request
  is answered, lost, or answered twice, and when a device crashes and relaunches. Scripts gain a scene line
  `devices A B` and steps `on A: <step>`, `sync A`, `sync all` and `expect sync status`, and a test asserts what each
  device shows and holds in its rows. The cases to start from, as behaviour, from Solid's `SyncConvergence`,
  `LibrarySync`, `NoteStructureSync`, `WrittenDateSync`, `SyncDeletion`, `SyncRestore`, `SyncNeverEmpty`, `SyncUndo`,
  `SyncPushBatches` and `SyncRelaunch` tests: disjoint edits on two devices; overlapping edits keep both blocks; an
  edit meets Recently Deleted, and the note comes back; an edit meets a permanent delete, and the note comes back under
  its ids; a note moved to another notebook while edited elsewhere; a split on one device and a join on another; a
  written day set and cleared; a rename on both devices; two notebooks of one name; an untouched starter notebook
  dropped at joining; a library joining the oldest and deleting itself; a device finding its library gone; the same
  order key on two devices; an undo cut by a remote change; an unavailable server; an expired cursor; a crash between push and
  bases; a newer-format record held and never overwritten.
- **As built (#153)**: `notebook-test-support`'s `sync_harness` gave `HarnessServer`, which claimed one library on
  a `MemoryServer` for its first device and admitted each other by the proof of the key, each then signed in, so
  every device was given the library key directly (until #158, below); `DeviceEngine`, which runs a round of a device's `SyncRounds` on the
  caller's thread, running its part work through the device's storage thread and passing each message to the app
  through a `SyncEngineLink` of the harness's, and can stop where a device would store the bases of a push; and
  `sync_library_file`, which brings a library file in step with the server before any app opens it. A script's
  first device pushes the scene's library that way and each other device pulls it into a new file, so every device
  starts with the same library, synced. Rounds run only at a script's `sync` steps; no socket is opened and no
  request is lost or answered twice yet.
- **As built (#158)**: each device has a `host_test::TestKeyStore` of its own, and the devices of a scene share their
  library keys from the start, as iCloud Keychain carries them, so the first device starts a library before its
  app launches and every other joins it. With `devices A B apart`, each device starts with a key store of its own
  and syncs nothing before its app launches; `library keys reach every device` makes them share from then on. A
  device's engine takes its time from a clock that stays at the server's time and its seed in milliseconds, and its
  random bytes from the seed (`sync_harness::HarnessSources`), so the first device's library is the oldest and every
  run makes the same ids. The engine's key store requests go through the app to the test host, and before the app
  launches the harness answers them from the key store itself. A device launched again, as after a crash, takes the
  scene's launch time again and the next random seed of its own, so the ids it makes from then on are new, as on a
  device whose random bytes differ at each launch; with the same seed, a note made after the crash took the id of
  the note made before it and replaced it (#161).
- **Generated multi-device runs**: a seeded schedule of edits on each device (typing, deleting, Return, Backspace,
  moving a block, a new note, Recently Deleted, restoring, deleting for good, renaming and making notebooks, ignoring a word) mixed with
  sync steps, lost replies and crashes. After every device syncs twice with nothing new, every library holds the same
  rows; every live note holds a block; order keys and notebook names are unique; and an edit that met a delete is
  present, as is every word ignored. A failure prints its seed, and the schedule is shrunk to the shortest that fails.
- **As built (#161)**: `notebook-test-support`'s `GeneratedRun` makes a schedule from its seed, two to four devices
  and a list of entries, each a doing on one device and a number that chooses among what the device shows. It acts
  each entry out as script lines on the scene of a script of several devices, choosing list rows, menu items and
  notebooks from the app's control descriptions, so a run is a script, and its failure prints its seed and the
  shortest failing schedule as a script that fails the same way from `scripts/`. Shrinking takes out ever smaller
  runs of entries while the rest still fails, so every entry left is needed. The doings: typing a numbered piece of
  text such as ` b3.`, Return, Backspace, moving the caret, moving a block, a new note, going to a note from the list,
  moving one to Recently Deleted, restoring, deleting for good, renaming and making notebooks, switching notebooks,
  typing a misspelled word and choosing Ignore Spelling on it where it is underlined (#960), a wait that saves, and a sync plain, losing its push's reply, losing its first reply, or crashing before its bases
  are stored, after a wait that saves. An edit is left unsaved at a sync step unless a wait came between, in the note
  the remote change names or another, so saving first, storage's refusal and the second merge run under generated
  interleavings. Each device's clock starts 7 ms after the one before and 50 ms pass before each edit, since devices
  that edit in the same millisecond hide an edit from "A note's deleted state". The end: every device waits to save,
  `sync all`, then the script steps `expect every device syncs twice with nothing new`, `expect every library holds
  the same rows` (every notebook, note, block, synced value of a setting and ignored word, read through storage's part work), `expect every live note holds a
  block`, `expect unique order keys and notebook names`, and `expect every library holds text "<piece>" in a live
  note` for each piece still owed, and `expect every library ignores "<word>"` for each word ignored on any device. A piece is owed from when its device shows it until a device that showed it
  removes it, by an edit or by deleting or moving its note, so a piece in a note deleted on a device that never
  showed it is owed, which is how "an edit that met a delete is present" is checked. `sync all` takes up to 8 turns,
  as four devices need five turns for an edit that met a permanent delete to come back everywhere. `livetree task
  test` runs seeds 1 to 8 of 40 entries; `livetree task generated-runs` runs 300 more of 60, each seed in a program
  of its own, so that a run that never ends fails with its seed after 120 s, its shrinking after 1,200 s, and the
  seeds after it still run; such a seed is not shrunk, and its schedule is found by running its script lines one by
  one. Against the Worker,
  `GeneratedRun::run_once_on` runs one schedule through `notebook-sync-net`, unshrunk, since the Worker keeps each
  run's library.
- **Against the real Worker**: the contract scenarios, through the plain client above, and one two-device run of the
  generated schedule, through `notebook-sync-net`, to `wrangler dev` on the Linux machine, as
  `livetree task sync-worker`.
- **Speed**: the budgets under "Applying a slice", in `livetree task speed`.
- **The owner's real library is never synced in a test.** Tests use generated libraries under `/var/tmp`, a server on
  this machine and the test key store names; the shipped program has no server address until the owner asks for one.

## Deferred

What this note leaves out is in `docs/not-yet.md`, under "Left out of the sync phase".

## Questions that stay open

None. A parent pointer on each list item was weighed again for sync and set aside: blocks keep their indent (ADR
0002), and a merge does not repair the list item rule.
