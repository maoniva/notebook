# The sync Worker on Cloudflare's free plan (22 November 2026)

Ticket #144. ADR 0018 makes the Solid rewrite's Worker the sync server and says it is reopened if the Worker cannot
run within Cloudflare's free plan. This report answers that question and says what deploying it needs.

The Worker is `services/sync` on `origin/rewrite/solid` in `~/code/notebook`, read at that branch's tip. Paths below
are relative to `services/sync` unless they say otherwise. Every Cloudflare figure comes from a page of
developers.cloudflare.com, and every page was read on 22 November 2026. Crate versions come from the crates.io API
on the same day. Nothing was deployed and no account was made.

The Worker's words differ from `GLOSSARY.md` in one place: it stores **records**, and each notebook, note and block
of a library is one record (`nb.<id>`, `note.<id>`, `blk.<id>`; see `old-app-sync-transcription.md`).

## Verdict

**Yes.** One person with three devices and a library of 20,000 blocks stays inside every free limit, on the day of
the first upload and on an ordinary day. The tightest limit is rows written: the first upload uses about 63% of a
day's 100,000, and an ordinary day about 4%. Nothing is ever billed on the free plan; a passed limit makes further
operations of that kind fail until 00:00 UTC.

Two things need changing before it deploys, both small: `wrangler.toml` turns off its only public address
(`workers_dev = false`, no routes), and the code calls the R2 bucket in more places than the binding.

## 1. What the free plan allows

The free plan is called Workers Free. It includes SQLite Durable Objects, and only those: "Workers Free plan can only
create and access SQLite-backed Durable Objects"
([Durable Objects pricing](https://developers.cloudflare.com/durable-objects/platform/pricing/), read 22 November
2026). Hibernating WebSockets and alarms are part of the same product and nothing on the pages limits them to the
paid plan.

| Limit on Workers Free | Figure | Source (each read 22 November 2026) |
|---|---|---|
| Worker requests | 100,000 a day, reset at midnight UTC | [Workers limits](https://developers.cloudflare.com/workers/platform/limits/) |
| Worker CPU time | 10 ms per HTTP request | [Workers limits](https://developers.cloudflare.com/workers/platform/limits/), [Workers pricing](https://developers.cloudflare.com/workers/platform/pricing/) |
| Worker duration | No hard limit for HTTP requests | [Workers limits](https://developers.cloudflare.com/workers/platform/limits/) |
| Subrequests | 50 per invocation | [Workers limits](https://developers.cloudflare.com/workers/platform/limits/) |
| Durable Object requests | 100,000 a day | [DO pricing](https://developers.cloudflare.com/durable-objects/platform/pricing/) |
| Durable Object duration | 13,000 GB-s a day | [DO pricing](https://developers.cloudflare.com/durable-objects/platform/pricing/) |
| Rows read | 5 million a day | [DO pricing](https://developers.cloudflare.com/durable-objects/platform/pricing/) |
| Rows written | 100,000 a day | [DO pricing](https://developers.cloudflare.com/durable-objects/platform/pricing/) |
| Stored data | 5 GB in total for the account | [DO pricing](https://developers.cloudflare.com/durable-objects/platform/pricing/), [DO limits](https://developers.cloudflare.com/durable-objects/platform/limits/) |
| Storage per object | 10 GB in the table; the same page's FAQ says 1 GB on the free plan | [DO limits](https://developers.cloudflare.com/durable-objects/platform/limits/) |
| Durable Object classes | 100 per account | [DO limits](https://developers.cloudflare.com/durable-objects/platform/limits/) |
| CPU per Durable Object request | 30 s by default, reset by each request or message | [DO limits](https://developers.cloudflare.com/durable-objects/platform/limits/) |
| Row, string or BLOB | 8 MB | [DO limits](https://developers.cloudflare.com/durable-objects/platform/limits/) |
| WebSockets per object | 32,768 | [DurableObjectState](https://developers.cloudflare.com/durable-objects/api/state/) |
| Socket attachment | 16,384 bytes serialized | [WebSockets](https://developers.cloudflare.com/durable-objects/best-practices/websockets/) |

How the Durable Object figures are counted, from the same pages:

- A request is an HTTP request, an RPC session, a WebSocket message or an alarm invocation. Incoming WebSocket
  messages count at 20 to 1, and outgoing messages are free
  ([DO pricing](https://developers.cloudflare.com/durable-objects/platform/pricing/)).
- An object is billed for duration only while it runs or sits idle and cannot hibernate. With hibernating WebSockets
  it hibernates after 10 seconds without events
  ([lifecycle](https://developers.cloudflare.com/durable-objects/concepts/durable-object-lifecycle/)). Duration is
  charged on 128 MB whatever the object uses, so 13,000 GB-s is 104,000 seconds of a running object a day.
- `setWebSocketAutoResponse` answers a matching message "without waking WebSockets in hibernation" and without
  billable duration ([DurableObjectState](https://developers.cloudflare.com/durable-objects/api/state/)). The pages do
  not say whether such a message still counts as a request.
- Each `setAlarm()` is one row written, and a delete is a row written
  ([DO pricing](https://developers.cloudflare.com/durable-objects/platform/pricing/)). "Every row update of an index
  counts as an additional row" ([SQLite storage API](https://developers.cloudflare.com/durable-objects/api/sqlite-storage-api/)).
  The billed count is the cursor's final `rowsWritten` and `rowsRead`.

## 2. What happens when a limit is passed

It is refused, not billed. The pricing page says: "If you exceed any one of the free tier limits, further operations
of that type will fail with an error", and the daily limits reset at 00:00 UTC
([DO pricing](https://developers.cloudflare.com/durable-objects/platform/pricing/)). A Worker past its 100,000
requests gets Error 1027 ([Workers limits](https://developers.cloudflare.com/workers/platform/limits/)). A full object
fails writes with `SQLITE_FULL` and still allows reads and deletes
([DO limits](https://developers.cloudflare.com/durable-objects/platform/limits/)). Charges appear only on the Workers
Paid plan, which has a minimum of $5 a month
([Workers pricing](https://developers.cloudflare.com/workers/platform/pricing/)); nothing moves an account onto it by
itself. The pages do not say whether the free plan needs a payment card.

What the Worker does then, read from its code:

- A SQL write that fails throws inside `Library.fetch` (`src/Library.ts`). It is not a `Refusal`, so the Worker's
  `handle` in `src/index.ts` logs it and answers `500 {error: "internal"}`. The old client treats that as transient
  and retries.
- `prepare` writes a row (`touchDevice` in `src/Devices.ts`), and every sync round starts with `prepare`
  (`packages/engine/src/Sync/SyncRoundSteps.ts`). So once rows written run out, **pulls stop too**, not only pushes.
  Making `prepare` read-only, or letting its write fail quietly, would keep devices catching up on such a day.
- `QUOTA_BYTES` is 5 GiB in `wrangler.toml`. That is more than the free account's 5 GB and the FAQ's 1 GB per
  object, so a full library would get `SQLITE_FULL` as a 500 before it ever got `quotaExceeded`. A free deployment
  should set it below 1,000,000,000.

## 3. What one person uses

### Assumptions

- Three devices, one library: 20,000 blocks in 1,000 notes and 10 notebooks, so 21,010 records.
- A sealed block payload of about 250 bytes, so a record row of about 500 bytes with its indexes.
- Photos are left out, as in Phase 3, so the `blobs` table stays empty.
- An ordinary day: 300 edits, each sent in its own push of two records (the block and its note). The old client
  gathers typing into one push after a debounce, so this is high. Each device opens the app 4 times and the
  socket drops 4 more times, and the app is open 6 hours on each device.
- The Rust client behaves like the old one: a round is `prepare`, then pull pages, then push batches of at most 400
  records (`docs/sync-client.md`, `packages/engine/src/Sync/`); a session token lives in memory, so each launch signs in
  again; a push sends `changesAvailable` to the other devices, and each runs a round.

### Rows per request, from the code

Every authenticated request to a `Library` object does this before its own work:

- `repair` (`src/Alarm.ts`) reads the alarm. When none is set, which is the normal state without photos, it calls
  `libraryState` (`src/Schema.ts`).
- `dispatch` (`src/Dispatch.ts`), `signedRequest` and `commit` (`src/Context.ts`) each call `activeMeta`, which is
  `libraryState` again, and the last two call `sessionFor` (`src/Devices.ts`).
- `libraryState` reads `sqlite_master` to see whether `meta` exists, then the one `meta` row. The schema has 8 tables,
  5 named indexes and about 6 automatic primary-key indexes, so that scan visits about 20 rows if Cloudflare counts
  it. It is called 4 times.
- `sessionFor` joins one `sessions` row to one `devices` row.

That is up to about 90 rows read per request, almost all of it the `sqlite_master` check. Whether reads of
`sqlite_master` are billed is not stated, so this is an upper bound. Then:

| Operation | Rows written | Rows read beyond the 90 |
|---|---|---|
| `prepare` | 1 (`devices.last_seen_at`) | 1 |
| Push, per new record | 3: the row, the `name` key, the `records_seq` index | 1 (`liveRecord`) |
| Push, per changed record | 3 or 4: the row and the moved `records_seq` entry | 1 |
| Push, once | 1 (`meta.next_seq`) | a few (`pruneTombstones` walks only tombstones older than 90 days) |
| Pull page of n records | 0 | about 2n (`pageEnd` reads up to 401 rows, then the page again) |
| Sign-in: challenge, then session | about 8 across the two | a few |
| Socket connect | 1 (`setAlarm` for the hello deadline) | the 90 |
| Alarm, 10 s after connect | 0 | about 20 |
| `{"type":"ping"}` | 0, answered without waking | 0 |

### The day of the first upload

- Pushes: 21,010 ÷ 400 = 53.
- Rows written: 21,010 × 3 + 53 = **63,083**, about 63% of 100,000.
- Rows read: the first device does about 21,010 + 53 × 90 ≈ 26,000. Each of the other two pulls 53 pages:
  53 × (800 + 90) ≈ 47,000. In all about **120,000**, 2.4% of 5 million.
- Requests: about 110 for the uploading device and about 110 for each of the others, a few hundred in all, well
  under 1% of either 100,000.
- Duration: X5 measured a 400-record push at 62 ms and a pull page at 12 ms locally
  (`spikes/X5-do-limits/REPORT.md` on `origin/spike/X5-do-limits`). Even at ten times that, the day uses under
  20 GB-s of 13,000.
- Storage: 21,010 × about 500 bytes ≈ **11 MB**, 1% of the FAQ's 1 GB per object.
- Worker CPU: the Worker in `src/index.ts` only parses the route and forwards to the object; waiting for the object
  is not CPU time. Only `/link/claim` and `/link/result` read a body, of at most 16,384 bytes. The 10 ms limit is not
  close. The object's own work has 30 s.

The margin on rows written is the one to watch. A library of more than about 33,000 records, or a reset followed by
a second full upload on the same day, passes 100,000 and finishes after 00:00 UTC. That is slow, not broken, as long
as the client keeps retrying with a long backoff.

### An ordinary day

| Usage | Arithmetic | Total | Share of the free limit |
|---|---|---|---|
| Requests for edits | 300 × (3 on the writing device + 2 on each of 2 others) | 2,100 | |
| Requests for launches | 12 × (2 to sign in + 2 for the first round) | 48 | |
| Socket connects and alarms | 24 × 2 | 48 | |
| Pings, if counted | 3 devices × 6 h × 120 an hour ÷ 20 | 108 | |
| **Durable Object requests** | | **≈ 2,300** | 2.3% of 100,000 |
| **Worker requests** | the same less alarms and pings | **≈ 2,150** | 2.2% of 100,000 |
| Rows written for edits | 300 × (1 + 2 × 4 + 1 on the writer + 1 on each other device) | 3,600 | |
| Rows written otherwise | sign-ins 12 × 8, alarms 24, launch rounds 12 | 132 | |
| **Rows written** | | **≈ 3,750** | 3.7% of 100,000 |
| **Rows read** | ≈ 2,300 × 90, plus small pull pages | **≈ 210,000** | 4.2% of 5 million |
| **Duration** | ≈ 2,300 × 50 ms × 0.125 GB | **≈ 15 GB-s** | 0.1% of 13,000 |

Even if the object never hibernated and each request kept it running for the full 10 seconds, duration would be
2,300 × 10 × 0.125 ≈ 2,900 GB-s, 22% of the limit. Rows written allow about 8,000 edit pushes a day before the
limit.

## 4. Deploying it

### Does `wrangler.toml` deploy as it stands without R2?

The migration is right for the free plan: `[[migrations]] tag = "v1"`, `new_sqlite_classes = ["Library",
"Directory"]`. Classes made with `new_sqlite_classes` use SQLite, and classes made with `new_classes` use the
key-value backend that the free plan cannot create
([migrations](https://developers.cloudflare.com/durable-objects/reference/durable-objects-migrations/)). There is no
documented way to move a class from key-value to SQLite later, so this must be right on the first deploy, and it is.

Two things stop it from working as it stands:

- **`workers_dev = false` with no `routes`.** That turns off the `workers.dev` address on deploy
  ([workers.dev](https://developers.cloudflare.com/workers/configuration/routing/workers-dev/)), and nothing else gives
  the Worker a public address apart from version and preview URLs. Set `workers_dev = true`, or add a route on a
  domain the owner has.
- **R2 is used in code, not only in the binding.** wrangler bundles TypeScript without type-checking, so removing
  `[[r2_buckets]]` deploys, but `env.BLOBS` is then `undefined`, and these places reach it:
  - `src/Env.ts`: `BLOBS: R2Bucket` in `Env`, and `BLOB_GRACE_MS` in `Settings`.
  - `src/RecordRoutes.ts`: `putBlob` and `getBlob`, the routes `PUT` and `GET /lib/:id/blob/:key`.
  - `src/Blobs.ts`: `deletePrefix` and `collectBlobs` delete objects from the bucket.
  - `src/Alarm.ts`: `ring` calls `collectBlobs` on every alarm. For a **deleted library** it calls `deletePrefix`
    whether or not any photo was ever stored, so the alarm after `DELETE /lib/:id` would throw every time. Alarms
    retry, so each retry costs a request.
  - `src/Records.ts`: a save with a `blob` checks `storedBlobBytes`; harmless with an empty table.
  - Tests: `test/Blobs.test.ts`, `test/Worker/HeldBucket.ts`, `test/Worker/Entry.ts` and `test/Support/Server.ts`.
  - The shared protocol: the `putBlob` and `getBlob` routes in `packages/sync-client/src/Protocol/Routes.ts`.

  Cutting photo storage means removing the two routes, `collectBlobs`, the `blobs` table's use in `Alarm.ts` and the
  binding together, as ADR 0018 already says.

The `[vars]` block holds every setting. The Worker has **no secrets**, so no `wrangler secret put` is needed.

### The owner's steps, in order

"Owner" marks a step only the owner can do, because it needs their identity, their email or their browser session.
The rest a script can do once it has the token.

1. **Owner: make a Cloudflare account**, or choose an existing one, and confirm the email. The free plan is the
   default.
2. **Owner: choose the account's `workers.dev` subdomain** in the dashboard under Workers & Pages, "Your subdomain"
   ([workers.dev](https://developers.cloudflare.com/workers/configuration/routing/workers-dev/)). The Worker's address
   is then `notebook-sync.<subdomain>.workers.dev`, from `name` in `wrangler.toml`. A domain of the owner's own is
   optional and needs its DNS on Cloudflare; the docs call `workers.dev` suitable for "personal or hobby projects".
   Whether the first `wrangler deploy` asks for a subdomain when none is set is not on the pages read; doing it in
   the dashboard first avoids the question.
3. **Owner: make an API token** for wrangler: dashboard, Account API tokens, Create Token, and under Permission
   policies choose **Edit Cloudflare Workers**, scoped to this one account
   ([GitHub Actions guide](https://developers.cloudflare.com/workers/ci-cd/external-cicd/github-actions/)). The owner
   pastes it into the setup script, which keeps it outside the repository. The other way is `wrangler login`, which
   opens the browser for OAuth with every scope and listens on `localhost:8976`
   ([general commands](https://developers.cloudflare.com/workers/wrangler/commands/general/)); a token is narrower
   and works over `ssh`. A token in `CLOUDFLARE_API_TOKEN` takes priority over a stored login.
4. **Owner: copy the account ID** from the dashboard. A script can also read it with `wrangler whoami` once the
   token works.
5. Script: run `wrangler whoami` with `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID` set
   ([system environment variables](https://developers.cloudflare.com/workers/wrangler/system-environment-variables/)).
   It exits non-zero when the token does not work.
6. Script: install the Worker's packages and run `wrangler deploy` from the Worker's folder, with the R2 code removed
   and `workers_dev = true`. The first deploy applies migration `v1` and creates both classes.
7. Script: check `GET https://notebook-sync.<subdomain>.workers.dev/health` answers `{"ok":true}`, sending a
   descriptive `User-Agent` (see section 5).
8. Script: write the server's address where the app reads it.

## 5. What the Rust client needs

The client speaks plain HTTPS with JSON bodies and one WebSocket per library (`docs/sync-service.md`, Endpoints and
WebSocket). ADR 0008 puts sync on its own thread with no async runtime, and blocking crates fit that directly.

One trap applies to both: `workers.dev` runs a Browser Integrity Check that cannot be turned off. "Automated clients
that send some default library User-Agent headers" get error 1010 before the Worker runs, and it does not show in the
Worker's logs. The fix is to send a descriptive `User-Agent` that names the app
([workers.dev](https://developers.cloudflare.com/workers/configuration/routing/workers-dev/)).

| Crate | Version (released) | Role | Notes |
|---|---|---|---|
| [`ureq`](https://docs.rs/ureq/3.5.2/ureq/) | 3.5.2 (12 Nov 2026) | HTTPS requests | Blocking, "keeps dependencies to a minimum". Default TLS is rustls with ring. The `platform-verifier` feature with `RootCerts::PlatformVerifier` checks certificates the platform's way. Timeouts per call and per agent. No WebSocket. Needs Rust 1.85. |
| [`tungstenite`](https://docs.rs/tungstenite/0.30.0/tungstenite/) | 0.30.0 (11 Jul 2026) | The WebSocket | No runtime. `client_tls_with_config` takes a `Connector::Rustls` with the app's own `ClientConfig`. Queues pong replies itself. Treats `WouldBlock` as not fatal, so a read timeout on the socket lets one thread both read and send pings. Its `rustls-tls-webpki-roots` feature pulls an old `webpki-roots` 0.26, so pass a connector instead. Needs Rust 1.85. |
| [`rustls`](https://crates.io/crates/rustls) | 0.23.46 (14 Oct 2026) | TLS for both | Its default provider is aws-lc-rs; turn defaults off and use `ring`, as ureq does, to avoid building aws-lc for iOS. 0.24 is still `-dev`. |
| [`rustls-platform-verifier`](https://docs.rs/rustls-platform-verifier/0.7.1/rustls_platform_verifier/) | 0.7.1 (24 Sep 2026) | Certificate checks | Security.framework on macOS and iOS; the system CA bundle through rustls-native-certs on Linux. Gives one `ClientConfig` for ureq and tungstenite. Android would need a Kotlin part. |
| [`minreq`](https://crates.io/crates/minreq) | 3.0.0 (15 Jun 2026) | Alternative to ureq | Smaller, blocking; `https-rustls-probe` uses the platform verifier. Fewer features and fewer users. |
| [`native-tls`](https://crates.io/crates/native-tls) | 0.2.18 (18 Feb 2026) | Alternative TLS | Security.framework on Apple, but OpenSSL on Linux, which the app would then link. |

Recommendation: **ureq 3.5.2 and tungstenite 0.30.0 over one rustls 0.23.46 configuration with ring and
rustls-platform-verifier 0.7.1.** It is one TLS stack on Linux, macOS and iOS, no OpenSSL, and the certificate check
each platform expects. Two things are unchecked here: that `ring` cross-compiles for `aarch64-apple-ios` with the SDK
copied by `tools/setup-apple-linux.sh`, and how long Cloudflare keeps a quiet WebSocket open. The old client sends no
pings; the Worker already answers `{"type":"ping"}` without waking (`src/Library.ts`), so a ping every 30 seconds
costs at most the 108 requests a day counted above.

## 6. A Worker written in Rust

For ADR 0018's record. workers-rs, the crate `worker` 0.9.0 (11 November 2026, Rust 1.91), covers what this Worker
uses. `Storage::sql()` returns a `SqlStorage` with cursors over `ctx.storage.sql`. `State` has `accept_web_socket`,
`get_websockets` and `set_websocket_auto_response`. The `DurableObject` trait has `websocket_message`,
`websocket_close`, `websocket_error` and `alarm` handlers, and `WebSocket` has `serialize_attachment` and
`deserialize_attachment`. `Storage` has `set_alarm`, `get_alarm` and `delete_alarm`
([docs.rs `worker`](https://docs.rs/worker/0.9.0/worker/),
[`DurableObject`](https://docs.rs/worker/0.9.0/worker/durable/trait.DurableObject.html),
[`State`](https://docs.rs/worker/0.9.0/worker/durable/struct.State.html),
[`Storage`](https://docs.rs/worker/0.9.0/worker/durable/struct.Storage.html),
[`WebSocket`](https://docs.rs/worker/0.9.0/worker/struct.WebSocket.html)). The one gap found is `transactionSync`:
`Storage` wraps only the async `transaction`, and the Worker's `commit` (`src/Context.ts`) depends on a synchronous
transaction so that no other request runs between its check and its writes. It would have to be reached through the
raw binding (`State::as_raw`). The handlers are `async`, compiled to WebAssembly and driven by the Workers runtime,
so ADR 0008 does not apply to them. So a Rust Worker could do the same job, at the cost of rewriting 2,300 lines and
their race tests, which is ADR 0018's reason for not doing it.

## What would reopen ADR 0018

Nothing found here. These would:

- Cloudflare lowering rows written below what a first upload needs, or making SQLite Durable Objects paid only.
- A real library far above 33,000 records, where a first upload taking several days is not acceptable.
- Error 1010 or idle socket closing proving impossible to work around from a native client on `workers.dev`.

## Not verified

- Whether reads of `sqlite_master` and writes to automatic primary-key indexes are counted. The figures above count
  both, so they are upper bounds. Running the Worker under `wrangler dev` and summing each cursor's `rowsRead` and
  `rowsWritten` for a push, a pull and a sign-in would settle it, and suits the sync design note.
- Whether the free plan asks for a payment card, and whether `wrangler deploy` prompts for a subdomain.
- Whether an auto-answered ping counts as a request.
- How long Cloudflare keeps an idle hibernating WebSocket open.
