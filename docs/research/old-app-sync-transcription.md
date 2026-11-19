# Old Notebook app: sync and transcription, as input to the Rust roadmap

Sources: `/home/avinoam/code/notebook`, read-only. "Swift" means the original app under `Sources/` and the original docs under `docs/` (working tree, branch `rewrite/solid`). "Solid" means the TypeScript rewrite at `origin/rewrite/solid`. The local working tree is 723 commits behind it. The sync and transcription branches (`sv-sync-service`, `se-engine-sync*`, `sc-sync-client`, `rs-sync-reliability`, `te0`/`te1`/`te2`, `tp-providers`, `se2a`/`se2b`) are all merged into `origin/rewrite/solid`. The only extra material on a branch is `spike/X5-do-limits/REPORT.md`. Anything inferred rather than read is marked *(inferred)*.

---

## SYNC

### 1. Backends, and Convex

**Convex appears nowhere.** I grepped the tip of every remote branch for `convex` and found nothing. `git log -S convex` finds only CSS comments about "convex corners". There is no Convex schema, no Convex functions and no Convex client. Two backends exist:

**Swift: CloudKit.**
- The code is `Sources/NotebookSyncCloudKit/CloudKitSyncProvider.swift`, about 500 lines, and it is the only code that imports CloudKit.
- It uses the private database of `iCloud.com.avinoam.notebook`, with one custom zone for the whole library (`Library-5`; the older `Library` zone is deleted once).
- A `CKRecordZoneSubscription` sends silent pushes.
- Settings sync through `NSUbiquitousKeyValueStore`. API keys sync through iCloud Keychain.

**Solid: a self-hosted Cloudflare Worker with SQLite Durable Objects and R2.**
- The service is in `services/sync/`. `wrangler.toml` binds `LIBRARIES` to `Library` and `DIRECTORY` to `Directory` (both `new_sqlite_classes`), and the R2 bucket `notebook-sync-blobs`.
- It runs only under local `wrangler dev`. Nothing is deployed.
- There is one `Library` Durable Object per 16-byte library id.
- `Directory` is sharded into 64 objects and only maps link-offer ids to library ids.
- The client is `packages/sync-client` (protocol, crypto, account, transport). The docs are `docs/sync-service.md` and `docs/sync-client.md`.

**Both sit behind one provider-neutral interface.** It is the Swift `Sources/NotebookEngine/Sync/Provider/SyncProvider.swift`, ported as `packages/engine/src/Sync/SyncProvider.ts`. All merge logic lives in the engine. The backend is a dumb record store with per-record compare-and-swap. **This is the single most important fact for a Convex plan: the backend was always meant to be swappable.**

### 2. The sync data model

**Unit of sync.**
- Sync is state-based, not an operation log. One whole JSON record is kept per entity, with names `<prefix>.<id>` (`packages/engine/src/Sync/SyncRecordID.ts`):

  | Record name | Entity |
  |---|---|
  | `nb.<uuid>` | notebook |
  | `note.<uuid>` | note |
  | `blk.<uuid>` | block (paragraph) |
  | `cap.<cap>` | capture |
  | `cver.<cap>.<uuid>` | capture version |
  | `creq.<cap>.<uuid>` | capture request |
  | `photo.<cap>.<filename>` | photo (Solid adds `pref.<key>` and `secret.<key>`) |

- There are no edge records. A block names its note and a note names its notebook. The server also gets an opaque `parent`.
- The payload is `{"v":N,"body":…}` UTF-8 JSON (`SyncPayloads.ts`/`.swift`):
  - Swift uses v3, dates as seconds, and rejects any other version.
  - Solid uses v1, dates as milliseconds, and parks a newer `v` as `newerFormat`.
- The payload bodies are:
  ```
  NotePayload  { notebook, createdAt, modifiedAt, deletedAt|null, hidden, chosenWrittenDate|null }
  BlockPayload { createdAt, modifiedAt, note, position /*fractional key*/, content }
  NotebookPayload { name, createdAt }          ValuePayload { value, changedAt }
  ```
- Block content holds kind, list number, checked, indent, text, style runs and annotation runs.
- Derived fields are never synced: title, `written_date`, `trailing_date`, `is_blank`, search rows, crop caches.

**Ids.**
- Solid uses lowercase UUIDv7 with a monotonic 12-bit counter (`src/Library/Identity.ts` `uuid7Identity`; status says v7 "halve[s] WAL frames per pasted block").
- Swift uses `UUID` (v4) *(inferred from Foundation defaults)*.
- Photo filenames are `transcription-<uuid>.jpg` and keep their exact case.

**Versions and clocks.**
- There are no HLC, Lamport or per-field clocks.
- The server assigns an opaque version:
  - CloudKit uses encoded system fields and the change tag.
  - The Durable Object uses a library-wide sequence number. Sequence numbers never repeat, even across a reset.
- The pull cursor is opaque: a CloudKit `CKServerChangeToken`, or for the Durable Object `{generation, seq, floor}` serialised as `<gen>.<seq>.<floor>`.
- `createdAt` and `modifiedAt` are data, not clocks.

**Conflict resolution** is three-way, done on the client against a stored base: `sync_records.base`, the last agreed payload (`packages/engine/src/Sync/SyncMerge.ts`, Swift `Library/SyncMerge.swift`).
- **Scalars:** a side that left the base unchanged loses. If both sides changed a field, **remote wins**. With no base, remote wins.
- **Block text:** a real character-level merge (`BlockSaveMerge.ts`, Swift `RichUnits.merge`).
  - Each side's change is reduced to a single prefix/suffix edit against the base (grapheme clusters in Solid, UTF-16 in Swift).
  - Disjoint edits combine. Style and annotation attributes merge three-way per character, and a clash goes to remote.
  - Overlapping edits produce **keepBoth**. Remote keeps the block, and the local text becomes a new block with a new id right after it.
  - Special case: transcription text appended to the same block by both sides is ordered by page, then by request.
  - The project rule is "sync conflict resolution never deletes text" (`docs/captures-spec-4-6.md`).
- **Note fields:**
  - `deletedAt`: if both sides changed it and either is null, **null (undelete) wins**. Otherwise the later value wins.
  - `modifiedAt` takes the max. `createdAt` takes the earlier value, or the later when both changed it.
- **Notebook:**
  - The name merges as a scalar.
  - Name collisions get a numeric suffix.
  - Two "default" notebooks merge through `sync_meta alias.<id>` entries.
- **Capture:** pages are a union keyed by filename. The later `activatedAt` wins `activeVersion`, with ties broken by the larger version id.
- **Write-once records** keep no base: versions, requests and photos. SQLite triggers `RAISE(ABORT)` on any update.
- **Values and secrets:** incoming wins.

**Ordering.**
- `position` is a fractional-index key (`FractionalIndex.ts`/`.swift`), with `UNIQUE INDEX blocks_in_order(note_seq, position)`.
- If two blocks arrive on the same key, the smaller id keeps it. The other gets `keyBetween` and is queued as a `repair`.
- Moving a block is just a change to its `note` or `position`.

**Deletion and restore.**
- **Tombstones:**
  - Locally, `sync_tombstones(name)` holds echo detection plus the names this device deleted.
  - The Durable Object keeps tombstones for 90 days. Pruning raises `tombstone_floor`, and a cursor below the floor gets `cursorExpired`, then a full re-pull.
- **Notes:**
  - An edit beats a deletion. A remotely deleted note that has unsent local edits is **re-keyed**: it gets new note and block ids, the old names are tombstoned, and the mapping goes in `sync_renames` (`SyncRekey.ts`). Undo history and in-flight saves resolve old ids through these aliases.
  - Without unsent edits, the note is hidden at once and deleted in slices of 25 blocks (`SyncDeletion.ts`).
  - Remote deletions are first exported to the OS Trash (`SyncTrash`; three attempts, then deleted anyway).
- **Notebooks:** a remote notebook deletion moves notes with unsent edits into a replacement notebook (`SyncApplyNotebookDeletion.ts`).
- **"Never empty":** blank placeholder notes are recognisable locally (`unsentBlank()`) and never pushed. A fresh install's starter notebook is dropped or kept by `restore-pending`, `restore-starter` and `restore-selection-chosen` (`SyncRestore.ts`).

**Scope.**
- Sync is per *library*, the whole local database, never per notebook.
- Swift is per iCloud account. The account id hash is compared locally, and a change pauses sync until the user confirms.
- Solid has **no user accounts at all**:
  - A library identity `{libraryID(16), seed M(16)}` is created offline.
  - Each device holds an ECDSA P-256 key. The device signs a challenge and gets a 7-day bearer token, of which the server stores only the SHA-256.
  - Devices join with a 20-symbol base32 link code or QR code: an HKDF-derived offer and key, a MAC'd claim, approval on the offering device, then an ECDH-wrapped hand-off of the seed.
  - There is a one-shot ratcheting recovery key, plus revocation and "departure".
  - Departure rotates both the library and device keys (`packages/sync-client/src/Account/*`, `Crypto/*`).

**End-to-end encryption (Solid).**
- Payload, parent, photo bytes and device labels are encrypted as `0x01‖nonce‖AES-256-GCM`, with the record name as associated data.
- The subkeys `payload`, `parent`, `photo`, `pref`, `secret` and `device` come from HKDF of the library key.
- The server sees only name, kind, writer, version, sequence and sizes.
- CloudKit used `encryptedValues` for payloads up to 700 kB. Larger payloads and photo assets went in plain `CKAsset` fields.

**Blobs.**
- Photos travel as attachments outside the push batches.
- Solid seals photos in 1 MiB segments. The associated data binds the name, the segment index and a final flag.
- Uploads go to R2 under `<lib>/<gen>/<blobKey>/<attempt>` in two steps: reserve the key as `uploading`, then commit as `stored` after rechecking.
- Blobs are reference-counted from live records. An alarm collects blobs unreferenced for 24 h, stalled uploads and old generations.
- A payload over 1 MiB is also moved to a blob. A blob may be at most 32 MiB. The quota is 5 GiB per library.
- Blob keys are random. The design's "content-addressed" was not built.

**Offline.**
- The durable outbox *is* the offline queue. There is no separate queue.
- Swift pushes 2 s after a local edit, Solid 500 ms.
- Retries back off from 2 s, doubling to 5 min, and honour the server's `retry` delay.
- `remoteReset` and `deviceRevoked` persist a pause that the user resolves.

**Reliability rules.**
- **No request ids on the wire.** A lost push reply replays as a create over an existing record, which comes back `conflict` and is merged on the client (`services/sync/test/Records.test.ts`).
- **Single writer:** one SQLite writer (the worker). The inbox is applied in time-sliced, savepointed units:
  - ~6 ms slices in Swift, 6–8 ms in Solid, with block saves in chunks of 8;
  - re-keys and deletions resume after a crash (`sync.resume`).
  - Measured in `SyncApplyBudget.measure.ts`: 20k remote edits with a save every 15 ms, every save must start within 50 ms, slice p95 ≤ 8 ms.
- **Push passes and conflicts:** a push runs at most 8 passes. A conflict re-applies the inbox. A `notFound` save pulls first.
- **Server transactions:** each Durable Object handler does its awaits, then one `transactionSync` that re-validates the session and the library.
- **Rate limit:** 1,200 requests per device per minute.
- **Unreadable records:** a record that won't decrypt is skipped and tracked, up to 10k names, and retried by name later. Sync reports `incomplete` meanwhile.
- **Save receipts are a separate mechanism.** "Durable replies" and `save_receipts(id)` (engine.md "Save receipts") make editor-to-engine saves idempotent. They are not part of the sync protocol.

### 3. Local schema needed for sync (Solid `packages/engine/src/Library/Schema.ts`)

```sql
sync_outbox(name PK, seq, origin /*1 user, 0 repair*/, note_seq)  -- partial index on user block edits per note; kept by triggers
sync_records(name PK, version, base BLOB)                         -- server version + last agreed payload
sync_inbox(name PK, parent, payload, attachment_bytes, version, writer, deleted,
           waiting_on, waiting_since, download, priority GENERATED)  -- staged pulls; children wait for parents
sync_tombstones(name PK); sync_meta(key PK, value); sync_values(name PK, value, changed_at)
sync_rekeys(note_seq PK, cursor, last); sync_renames(old PK, new, kind, note_seq); sync_deletions(note_seq PK, cursor)
```

**Columns on content tables.**
- `notes`: `incoming`, `remote_revision`, `purging`, `hidden`, `deleted_at`, `chosen_written_date`.
- `notebooks`: `deleting`.
- `blocks`: `created_at`, `modified_at`, `position`.

**Dirty tracking.**
- Every library write queues `(name, seq)` in the same transaction, using a library-wide counter.
- After a push, a row is removed only if its `seq` still matches. So an edit made during a push stays queued.
- Payloads are rebuilt from live rows at push time; the outbox holds no payloads.

**Other mechanics.**
- Echo detection compares `writer` with the device id.
- Inbox priority applies records in this order: values → notebooks → captures → versions → requests → photos → notes → blocks → deletions.

**Invariants the engine must keep** are listed in §11.

### 4. Convergence and test strategy

- **Provider contract.** Swift has 26 scenarios; Solid has 26–27 in `packages/engine/test/Sync/SyncProviderContract.ts`, exported as `@notebook/engine/sync-contract`. The same scenarios run against:
  - an in-memory server (`test/Support/InMemorySyncServer.ts`, `InMemorySyncProvider.ts`);
  - the real Worker via Miniflare (`packages/sync-client/test/Provider/ServiceProviderContract.test.ts`).

  Knobs on the real service: a frozen clock to expire cursors, low quota and rate limits, a forged missing blob, and request gates that pause a handler mid-request to force races.
- **Multi-device harness.** `test/Support/SyncDevices.ts` runs N engines on `node:sqlite` against one server. Each test asserts what each device *shows*.
  - Suites: `SyncConvergence`, `SyncMerge` (~20 text-merge cases), `SyncDeletion`, `SyncNotebookDeletion`, `SyncRestore*`, `SyncUndo`, `SyncHistoryAliases`, `SyncRekey*`, `WrittenDateSync`, `SyncCapture*`, `SyncPhoto*`, `SyncPushBatches`, `SyncDeviceChange`.
  - Relaunch and crash: `SyncRelaunch`, `SyncCrashLibrary`, `SyncRekeyReopen`, `SyncUnsentEdits`.
- **Client-level convergence.** `Convergence.test.ts` and `CaptureConvergence.test.ts` run two engines through the real service: concurrent edits, deletes, a re-key, a 1,000-block paste and revocation.
- **Browser e2e.** `apps/notebook/test/Sync/{account,sync,linking}.e2e.ts` link two browser contexts; a note must appear on the other within 2.5 s.
- **No property-based or randomized tests exist.** This is a gap worth filling in Rust (proptest over the merge, plus a model-checked multi-device sequence).

### 5. Implications for a Rust client on Convex

**What Convex must provide** *(inferred design; Convex limits not looked up here)*:
- **Push mutation** `push({saves, deletions})`:
  - per-record compare-and-swap on `expectedVersion`, with results per record in request order (`saved(version)`, `deleted`, `conflict(serverRecord)`, `notFound`, `failed`);
  - all in one transaction, with a library-wide monotonic `seq` stamped on each write;
  - every push touches the per-library counter document. Convex's optimistic concurrency then serialises writers, which is fine for one library per user.
- **Pull query** over an index `(library, seq)`: pages of ≤400 records or ≤2,000,000 bytes with `moreComing`, and tombstones kept as rows with a floor. Also `fetchByName` (≤64).
- **Subscription:** a reactive query on the library's max `seq` replaces the Durable Object's `changesAvailable` frame. Revocation and library deletion become watched fields.
- **File storage** for photos:
  - Upload URLs plus a commit mutation that records the reference, matching the reserve-then-commit ledger.
  - A scheduled function for reference-counted collection with a grace period (replacing the Durable Object alarm).
- **Auth:**
  - If the Durable Object model is kept (no accounts, device keys, E2EE), Convex needs custom auth: challenge and response in an action, bearer-token hashes in a table, link offers, the recovery verifier, quotas and rate limits.
  - If Convex Auth or OIDC is used instead, the "account" concept returns (closer to Swift's iCloud model), and E2EE key distribution still needs the link-code hand-off or a key escrow decision.

**Constraints to check against Convex's documented limits.** Inline sealed payloads ≤1 MiB + 29 B; push batches ~2 MiB and 400 rows in one transaction; pull pages ≤2 MB; blobs ≤32 MiB. *(I did not verify Convex's per-document, per-transaction or per-function-runtime limits; the Rust plan should fit batch sizes to them.)*

**Interface rule.** Keep the engine's `SyncProvider` trait backend-neutral and plaintext-in/plaintext-out. Encryption sits below it, and Convex sits below that. Rust on Convex needs an HTTP or WebSocket client to Convex (*inferred*: there is no official Rust client in this repo; check Convex's Rust crate).

---

## TRANSCRIPTION / CAPTURES

### 6. The user-facing feature

**Status.**
- Swift built the full flow.
- Solid built the engine half only: contracts, drafts, commit, parser, prompts, 5 providers, sealed keys, photo stores and the alt review half (#265 in review).
- Solid has no camera or picker UI, no run loop and no provider settings. Settings says "Photo transcription is coming soon." (`apps/notebook/src/SettingsPane/SettingsPane.tsx:74`). The remaining steps are listed in `docs/status.md` "Next".

**Capture (Swift `Sources/Notebook/PhotoCapture`).**
- **Sources:** camera, photo library or Files.
  - The camera is a custom `AVCaptureSession` with a framing guide and a normalised crop at capture time (`iOS/CameraPhotoCapture.swift`, `CameraFraming.textGuide`).
  - The library uses `PHPickerViewController`, Files uses `.fileImporter`, and the Mac uses `MacPhotoPicker`.
- **Image preparation:** upright, long edge ≤2576 px, JPEG quality 0.8, ≤5 MiB (`TranscriptionImage.swift`).
- **Page selection:** a grid with drag-reorder, retake or replace, and remove (`TranscriptionPageSelection.swift`).
- **Drafts are durable as photos are taken:** `Captures/<draft>/transcription-<uuid>.jpg`. Start turns the draft into a capture with the same UUID.
- **Solid engine equivalents:** `captures.beginDraft`, `addDraftPage` (JPEG ≤5 MiB), `setDraftPages`, `discardDraft`, `start`, `addPages`, `incomplete` (`packages/engine/src/Transcription/CaptureDrafts.ts`, `CaptureOperations.ts`).
- **Cropping (Swift phase 5):**
  - Vision `VNDetectDocumentSegmentationRequest`, used when confidence ≥0.8 and the page covers ≥30% of the photo, then a Core Image perspective correction.
  - The four corners are cached locally and never synced; the originals stay untouched.
  - Solid stores only a `cropping` flag and sends original photos where no detector exists.

**Options panel (per run).**
- Provider, model and Thinking (Low, Medium or High). Data: `CaptureRunSettings {provider, model, thinking, prompt, splitIntoNotes, pagesPerRequest, contextImage, cropping}`.
- Toggles: Split into notes, Crop pages, Preselect obvious corrections (confidence ≥0.95).
- Cost estimate, for example "About $4.46 · 180 pages in 23 requests":
  - 8,000 prompt tokens per request, plus the context image;
  - output of 900, 1,200 or 2,400 tokens per page by thinking level;
  - `null` for unpriced models and for OpenRouter.
  - Files: `CaptureEstimate.ts`/`.swift`, `Pricing.ts` dated 2026-10-14.
- The same panel serves Add Pages and Rerun.

**Providers** (`Providers/ProviderTable.ts`, Swift `TranscriptionProvider.swift`):
- Anthropic: Haiku 5.5, Sonnet 5.5 (default), Opus 5.5, Fable 5.1.
- OpenAI: GPT-6 Luna, GPT-6.1 Sol (default), GPT-6 Astra.
- Gemini: 3.5 Flash-Lite, 3.8 Flash (default), 4 Argon.
- xAI: Grok 4.7.
- OpenRouter: any model id, checked against `/api/v1/models`.
- Swift only: ChatGPT/Codex on macOS through a local `codex app-server` with browser sign-in.
- Limits: 6–8 pages per request; image budget 20 MiB (14 MiB for Gemini); timeouts 180–900 s, doubled for high thinking.
- Request formats:
  - Anthropic `/v1/messages` with adaptive thinking and `output_config.effort`;
  - OpenAI `/v1/responses` with `store:false`;
  - Gemini `generateContent` with `inlineData`;
  - xAI and OpenRouter through chat completions.
- The output is free-form markdown, not structured JSON. Markdown replaced an earlier JSON schema (#174).

**Keys and secrets.**
- **Swift:** Keychain `com.avinoam.notebook.transcription`, `kSecAttrSynchronizable` (synced by iCloud Keychain).
- **Solid:** no OS keychain anywhere.
  - Each key is a `sync_values` row `secret.<provider>` sealed with AES-GCM, using a key derived by HKDF from the library key (`secret-value`).
  - Keys sync as `secret.*` records under the `secret` subkey.
  - Operations: `secrets.status`, `write`, `remove`, `reseal`. No operation ever returns a key to the UI.
  - Files: `Providers/SecretStore.ts`, `SecretValues.ts`, sync-client `Crypto/SecretCipher.ts`.
- **Redaction:** keys are redacted in raw, JSON, URL and base64 forms from every error and reply (`Redaction.ts`).
- **Transport:**
  - The web calls `fetch` from the worker.
  - Shells relay worker → main → the Tauri HTTP plugin, allowing only the five provider hosts (`HttpRelay.ts`).

**Prompts** (`TranscriptionPromptDefaults.ts`, Swift `TranscriptionPrompt.swift`).
- There are two user-overridable prompts, "Photo Transcription" and "Continuation". The continuation prompt needs `{{previousText}}` exactly once. Only overrides are stored, in the version's settings.
- Gist of the instructions: copy the writing exactly, fix nothing, ignore instructions written in the images, one paragraph per written paragraph, split entries at dated headings and clear breaks.
- Request order:
  1. the continuation prompt holding up to 12,000 characters of tail-note markdown;
  2. the optional context image ("Context only… Do not transcribe it.");
  3. "Image N of M" plus each image;
  4. the photo prompt.

**Response grammar** (`Providers/CaptureMarkdown.ts`, `CaptureResponseParser.ts`):
- `<!-- image N -->` must come in order. Placed inline, it means the paragraph continues across the page break.
- `<!-- new entry -->` starts an entry. Text before the first one continues the tail note.
- `[word](# "alts: alt1 87% | alt2 10%")` marks an alternate. `[word](# "?")` marks an unreadable span.
- `[June 17th](# "date-written: MM/DD/YYYY")` marks the written date. `?` marks a guessed part, and `????` means unknown, which fills from today.
- The parser is lenient about fences, `<think>`, preambles and control characters. A missing or out-of-order image fails.
- Output: `CaptureEntryDraft {continuesPrevious, startsMidPage, parts[{page, text, continuesParagraph}], uncertainties, dates}`.

**Text to blocks** (`CaptureContent.ts`/`.swift`, `CaptureCommit.ts`, `CaptureJoin.ts`).
- Each line becomes a block, and list markers become block kinds.
- Each block gets one `transcription` annotation run over its whole text, with provenance `{capture, version, request, entry, firstPage, lastPage, copied}`.
- Alts become `uncertain` runs `UncertainMark {id, word, originalWord, alternatives[{word, confidence}], status, source}`.
- The written date becomes a `text` run `{kind:"date", date:{isWrittenDate, inferredComponents, …}}`, inline where the model put it. `notes.written_date` is derived from it.
- A continuing entry appends to the tail note. With `splitIntoNotes`, a new entry creates a note.
- A join into the last paragraph happens only if four checks hold: pages unmoved by sync, same note, same last block, and the block still ends with the quoted text.
- Each request commits in one background writer transaction, numbered by ordinal. It detects `alreadyCommitted` and `outOfOrder`. The commit is not an undo step, and undo history is rebased under it (`Document/History/Rebase.ts`, `TranscriptionRebase.test.ts`).

**Review UI** (Swift `Sources/Notebook/Review`, `InfoPane`; Solid `apps/notebook/src/Review/*`).
- **Alts:**
  - Underlined words. The alt bar offers keep, replace, delete, custom and reset-to-original. Reset reads the original by mark id from the write-once request.
  - Next and previous walk all notes of the version, unaddressed alts first (Solid `captures.altStops`, paged at 200 blocks).
  - **Hide Alts** lives in the alt-bar menu, the note ⋯ menu and a floating button (`suggestionsVisible`).
  - Editing inside an alt span drops the mark once the covered text no longer equals `mark.word` (`JoinedRun.ts validated()`).
- **Dates:**
  - Only the written date is annotated, with a light-blue underline. Inferred parts stay marked until confirmed.
  - Editing a date recomputes the whole version.
  - "Set as Written Date" and the note-header "Set Written Date" write `chosen_written_date`. Written is the default sort.
- **Info pane:** one row per capture, with thumbnail and "Pages 12–19 of 180".
  - Its ⋯ menu offers Add Pages, Continue, View Original Transcript, View Original Capture, Versions and Rerun.
  - Original Transcript shows the photos beside the entries.
  - Original Capture shows the raw markdown, timing and tokens.
- **Versions:** a rerun commits hidden notes. Switching flips `notes.hidden` with no confirmation and no undo.

**Retries and errors.**
- Typed failures: `rateLimited{retryAfter}`, `serverError`, `network`, `refused`, `truncated`, `invalidResponse`, `missingAPIKey`, `invalidAPIKey`, `unsupportedModel`, `cancelled`.
- Swift splits a `truncated` or `invalidResponse` request into two ordered halves. Any other failure, or a single-page failure, pauses the capture. There is no automatic retry on 429: it pauses with "Try again in N seconds".
- Continue resumes from the durable request coverage. Nothing calls a provider automatically on relaunch.
- An iOS background task keeps a run alive.
- Usage is recorded per request: input, cached, cache-write, output and reasoning tokens, plus duration.
- Solid progress events: `running{preparingImage|uploading|committing}`, `paused{failed|keptAfterStop|noteDeleted|earlierTranscriptionMissing}`, `finished`, `dismissed` (`CaptureProgress.ts`).

### 7. The capture data model and how it syncs

Spec in `docs/captures-spec.md` §Storage; Solid `Library/Schema.ts`.

**Synced tables.**
- `captures(id, created_at, record)`: mutable record `{notebookID, pages[{filename, addedAt}], activeVersion, activatedAt}`.
- `capture_versions(id, capture_id, created_at, record)`: write-once run settings, including prompt overrides.
- `capture_requests(id, version_id, first_page, page_count, record)`: write-once `{pages, model, responses[{output, model, receivedAt, duration, billing}], entries}`. **The original transcript is the raw `output`, kept forever.**

**Derived and local tables.**
- `capture_blocks(block_seq, note_seq, capture_seq, version_seq, entry, first_page, last_page)` and `capture_keys`: indexes kept by triggers from the `transcription` runs in `blocks.annotations`.
- Local only: `capture_drafts`, `local_photos`, `purge_captures`, `purged_capture_folders`.

**Where alts live.**
- **There is no alt table.** Alts, dates and provenance live only in `blocks.annotations` JSON, as runs at UTF-16 offsets.
- So they sync inside block payloads, and the character merge carries them.

**Sync.**
- Records: `cap.` (merged), `cver.` and `creq.` (write-once), `photo.<cap>.<filename>` (write-once metadata plus the blob).
- Children wait in the inbox (`waiting_on`) for their parent. Triggers release them when the parent arrives.
- A capture is collected only when no block references it, including blocks in Recently Deleted, and it is released and nothing is pending (`CaptureCollectionStorage.ts`).
- Notes of inactive versions sync `hidden`.

### 8. Native vs portable

**Native (Swift):**
- capture: AVFoundation camera, PHPicker, Files, ImageIO/Core Image preparation, Vision page detection and perspective crop;
- system services: Keychain with iCloud sync, `NSUbiquitousKeyValueStore`, CloudKit and silent push, iOS background tasks, Trash export;
- the Codex app-server on macOS.

**On-device models: none.** Vision only finds pages. There is no `VNRecognizeText` and no FoundationModels.

**Native (Solid):**
- the photo store: OPFS on the web; Rust `apps/shell/src-tauri/src/photos.rs` (`photo_write`, `read`, `copy`, `delete`, `list`; directory descriptors that refuse symlinks);
- the HTTP relay to the Tauri plugin.

**Portable:**
- providers' HTTP and JSON, prompts, parser, request sizing, estimates and billing;
- commit and block building, date inference, alt operations;
- the secrets crypto, the sync engine and the payloads.

### 9. Audio

**None.** No audio recording, dictation or speech feature exists in Swift or Solid. The only `getUserMedia` call is video-only, for the sync QR scanner. "Dictation" appears only as OS keyboard dictation, an input path the editor must tolerate.

---

## CROSS-CUTTING

### 10. Phased checklists

**Sync (dependency order)**

1. Freeze the record catalogue and names: `nb.`, `note.`, `blk.`, `cap.`, `cver.`, `creq.`, `photo.`, `pref.`, `secret.`.
2. Define versioned JSON payloads `{v, body}` per kind, with a decode path for newer formats and sanitisation.
3. Define the backend-neutral `SyncProvider` trait: `prepare`, `pull(cursor)`, `push(batch)` with per-record results, `attachment`, `subscribe`, typed errors, `limits`.
4. Port the provider contract scenarios and an in-memory server first.
5. Local tables: `sync_outbox` (name, seq, origin, note_seq), `sync_records` (version, base), `sync_inbox` (priority, waiting_on, download), `sync_tombstones`, `sync_meta`, `sync_values`, `sync_renames`, `sync_rekeys`, `sync_deletions`.
6. Queue changes in the same transaction as every library write, including a user-vs-repair origin.
7. Build the push: batch by count and bytes, order parents first and deletions last, CAS with the stored version, clear only on a matching `seq`, at most 8 passes.
8. Build the pull: page into the inbox; on `cursorExpired`, pull from zero; detect echoes by writer.
9. Apply in time-sliced, savepointed, crash-resumable jobs on the single writer within a ~6–8 ms budget.
10. Merge: scalar three-way with remote winning, then the block character merge with keepBoth, the note `deletedAt` rule, notebook name suffixes and default-notebook aliases.
11. Ordering repair for duplicate fractional keys.
12. Deletion: an edit beats a delete through re-keying with alias tables, sliced note and notebook deletion, Trash export.
13. Rebase undo history across remote deletions and re-keys.
14. Restore and first contact: the starter notebook rules, "never push an unsent blank".
15. Write a multi-device convergence harness, and add property-based tests the old project lacked.
16. Convex schema: `libraries` (seq counter, generation, floor, quota), `records` (name, kind, parent, writer, version/seq, payload, blob ref, deleted, changed_at), `devices`, `sessions`.
17. Convex push mutation (transactional CAS, per-record results) and paged pull query.
18. Convex reactive subscription on the library's max seq, replacing the push socket.
19. Tombstone retention and floor with a scheduled prune.
20. Decide auth and identity: Convex Auth/OIDC accounts, or the old device-key, link-code and recovery-key model.
21. End-to-end encryption below the provider: HKDF subkeys, an AES-GCM envelope with the name as associated data; keys in the OS keychain or a platform store.
22. Device linking (code or QR), revocation, departure and recovery-key flows.
23. Photo blobs: segmented sealing, Convex file-storage upload plus a commit ledger, download with integrity checks, reference-counted grace-period collection.
24. Settings and secrets as `pref.` and `secret.` records with incoming-wins.
25. Status UI: paused (library changed, revoked, reset), incomplete (unreadable), quota.
26. Service tests with clock freeze, request gates for races, and an end-to-end two-client test within 2.5 s.

**Transcription (dependency order)**

1. Annotation run types in the block model: `uncertain(UncertainMark)`, `transcription(CaptureProvenance)`, `text(date)`. Merge and inheritance rules: provenance extends on typing, `copied` on paste, an alt dies when its covered text changes.
2. Written-date derivation (`notes.written_date`, `chosen_written_date`), sort by written date, "Set as Written Date".
3. Capture tables: `captures`, write-once `capture_versions` and `capture_requests`, triggers enforcing write-once.
4. The derived `capture_blocks` and `capture_keys` index, kept from annotations.
5. The photo store trait and a per-platform implementation: `Captures/<capture>/transcription-<uuid>.jpg`, symlink-safe.
6. Durable drafts: begin, add page, reorder or remove, discard, reconcile on open.
7. Image preparation: upright, ≤2576 px, JPEG 0.8, ≤5 MiB.
8. A secret store per platform (keychain, or sealed `sync_values`), with redaction everywhere and no read-back API.
9. The model table: providers, models, pages per request, output tokens, timeouts, image budgets, thinking mapping.
10. Provider HTTP clients: Anthropic, OpenAI Responses, Gemini, chat-completions for xAI and OpenRouter, the OpenRouter catalogue.
11. A recorded fake transcriber keyed by request hash, for tests and e2e with no network.
12. Prompt defaults and overrides (`{{previousText}}` validation).
13. The response parser for the markdown grammar (image markers, new entry, alts, `?`, date-written), lenient cleanup.
14. Markdown rendering back from blocks (round trip), used for continuation context.
15. Request sizing and continuation: the 12,000-character tail, the context image, the join target.
16. Cost estimate and the billing record.
17. Commit: entries to blocks, tail-note append or split into notes, the four-check join, ordinal and placement checks, one transaction per request, undo rebase.
18. The run loop: durable coverage, the progress event model, pause/continue/cancel, split-in-half retry on truncated or invalid responses, pause on rate limits.
19. Preselection of confident alternatives (≥0.95).
20. Capture UI: source picker (camera, library, files), page grid, options panel with model picker and cost.
21. Camera with a framing guide (native per platform).
22. The alt review bar: accept, replace, delete, custom, reset, plus undo.
23. Alt navigation across the version's notes, unaddressed first; Hide Alts.
24. Date review: inferred parts, confirm, version-wide recompute.
25. Info pane capture rows with thumbnail and page range.
26. Original Transcript viewer (photos beside entries) and Original Capture viewer (raw response, tokens).
27. Add Pages, then Continue.
28. Versions: rerun into hidden notes, switch through `hidden`, the versions menu.
29. Page detection and perspective crop (Vision on Apple; elsewhere *inferred*: OpenCV or none), crops cached locally.
30. Sync captures: write-once records, waiting children, photo blobs, collection only after the last reference.
31. Garbage collection of captures and photos, including blocks in Recently Deleted.
32. Errors that open Settings for missing or invalid keys and unsupported models; background-run handling on mobile.
33. Optional: Codex/ChatGPT sign-in provider on macOS; split and merge of capture notes (spec unit 20).

### 11. What Phase 1's Rust model, ids, schema and engine must get right now

1. **Stable, globally unique ids** for notebooks, notes, blocks and captures, generated on the client. Use lowercase UUIDv7 (Solid's choice). A block keeps its id across edits and moves. A split makes a new id for the new half. Never use row ids as identity across devices; keep integer `seq` columns internal.
2. **The block (paragraph) is the sync and merge unit.** It carries its full content plus `created_at` and `modified_at`. Never model a note as one text blob or as an ordered child list.
3. **Order is a fractional key per block, unique within a note**, with a deterministic tie-break for duplicates and a repair path. Never use a sibling array or linked list. A move is a change to `note` or `position`.
4. **Notes and notebooks hold mergeable data fields:**
   - notes: `created_at`, `modified_at`, soft-delete `deleted_at` (Recently Deleted), `hidden`, `chosen_written_date`;
   - notebooks: `name`, `created_at`.

   Title, written and trailing dates, the blank flag and search are derived and must be recomputable locally.
5. **Annotations are runs at offsets inside a block's text** (UTF-16 in both old apps; pick one unit and keep it everywhere). They are open-ended enough for `uncertain`, `transcription` provenance and `date` payloads, with per-run edit-inheritance rules. They live in the block content so that sync and character merge carry them.
6. **Every library write goes through one writer** and queues `(record name, seq, origin)` in the same transaction. That is cheap from day one, even with sync off: a trigger or a central write function. User edits must be told apart from system repairs, and "unsent user edits in note X" must be a cheap query.
7. **Keep room to store a base payload per record** (`sync_records`) and to rebuild a payload from live rows deterministically: canonical JSON with sorted keys.
8. **The command engine must accept external writes**, such as remote applies and transcription commits, under open documents, with undo/redo history that can be rebased or remapped:
   - history entries name blocks by stable id;
   - ids can be remapped through an alias table (re-key);
   - remote deletions drop or rebase the steps that name those blocks;
   - external commits are not undo steps.
9. **Writes are sliceable:** large applies and deletions run in bounded, resumable chunks so typing never waits more than ~50 ms. The old budget was a 6–8 ms slice, 50 ms save start.
10. **Idempotent saves from the UI to the engine** (save receipts), so a replay after a crash or a lost reply never duplicates text.
11. **Blank placeholder notes are recognisable** and excluded from sync. Default and starter notebooks must merge by alias, not be duplicated.
12. **Deletion is soft first** (`deleted_at`, Recently Deleted). Hard deletion is a separate, sliced step that a remote edit can pre-empt (the re-key path).
13. **Write-once record kinds** (capture versions and requests, photos) are enforced at the schema level. Capture records are separate from blocks and linked only by provenance runs, with a derived index.
14. **Photo and blob storage is behind a trait** with names that are stable per capture (`transcription-<uuid>.jpg`), so a later blob sync only adds transport.
15. **Settings and secrets as named key/value records** (`pref.*`, `secret.*`) with a changed-at field. Secrets never round-trip to the UI.
16. **The schema keeps derived tables rebuildable**, matching this repo's "schema version is a hash of the DDL, no migrations". Synced state must be reconstructible from records alone, so a schema bump can re-pull.
17. **Keep the provider trait plaintext and backend-neutral** (CloudKit, the Durable Object and Convex all fit it). Do not let Convex types or document ids leak into the engine; the record name is the identity.
