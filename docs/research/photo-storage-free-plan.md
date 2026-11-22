# Photo storage on Cloudflare's free plan (22 November 2026)

Ticket #177, for the map #169. ADR 0018 cut photo storage out of the sync Worker and says it returns with
transcription. This report says whether R2 can hold a library's photos without cost, what the Solid Worker's upload
costs beside the limits in `cloudflare-free-plan.md`, and what has to come back.

The Worker is `services/sync` on `origin/rewrite/solid` in `~/code/notebook`, read at that branch's tip. Paths below
are relative to `services/sync` unless they say otherwise. Every Cloudflare figure comes from a page of
developers.cloudflare.com, and every page was read on 22 November 2026. Nothing was deployed and no account was made.

The Worker's words differ from `GLOSSARY.md`: it stores **records** and **blobs**. A blob is one sealed file held
outside the records, here a photo of a page.

## Verdict

**Yes on the limits, with one catch about money.** R2's free allowance is 10 GB of storage, 1 million writes and
10 million reads a month. Storage is the only one a library comes near: 10 GB is about 3,100 pages at 3 MiB each.
The reserve-then-commit upload costs about 15 rows written a page, counting the push of the page's record, so a
day's 100,000 rows written allow about 6,600 pages.

The catch: R2 is not part of Workers Free. It is a subscription added through a checkout, and **usage past the
allowance is billed, not refused**. Cloudflare has no spending limit for R2, only alerts. The pages do not say in
so many words that the checkout takes a payment card; it is inferred below that it does. So the Worker's own quota
is the only thing that keeps photo storage free, and it must count blob bytes apart from record bytes and stop
below 10 GB.

What Phase 3 cut is one row of `docs/design/sync.md`, listed in full in section 5. The Worker's side returns
nearly unchanged. The client's side was never copied and is the larger part.

## 1. What R2 allows free

| Limit | Figure | Source (each read 22 November 2026) |
|---|---|---|
| Storage | 10 GB-month a month, Standard storage only | [R2 pricing](https://developers.cloudflare.com/r2/pricing/) |
| Class A operations (writes and lists) | 1 million a month | [R2 pricing](https://developers.cloudflare.com/r2/pricing/) |
| Class B operations (reads) | 10 million a month | [R2 pricing](https://developers.cloudflare.com/r2/pricing/) |
| Egress | Free, through the Workers API, the S3 API and `r2.dev` | [R2 pricing](https://developers.cloudflare.com/r2/pricing/) |
| Deletes | Free: `DeleteObject`, `DeleteBucket`, `AbortMultipartUpload` | [R2 pricing](https://developers.cloudflare.com/r2/pricing/) |
| Minimum storage duration | None for Standard storage | [R2 pricing](https://developers.cloudflare.com/r2/pricing/) |
| Object size | 5 TiB less 5 GiB | [R2 limits](https://developers.cloudflare.com/r2/platform/limits/) |
| Upload in one request | 5 GiB less 5 MiB | [R2 limits](https://developers.cloudflare.com/r2/platform/limits/) |
| Object key length | 1,024 bytes | [R2 limits](https://developers.cloudflare.com/r2/platform/limits/) |
| Writes to one key | 1 a second, then HTTP 429 | [R2 limits](https://developers.cloudflare.com/r2/platform/limits/) |
| Buckets | 100,000 included | [R2 pricing](https://developers.cloudflare.com/r2/pricing/), [R2 limits](https://developers.cloudflare.com/r2/platform/limits/) |
| Keys in one `delete` call | 1,000 | [Workers API reference](https://developers.cloudflare.com/r2/api/workers/workers-api-reference/) |
| Objects in one `list` call | 1,000, and it "may return less" | [Workers API reference](https://developers.cloudflare.com/r2/api/workers/workers-api-reference/) |
| Request body into a Worker | 100 MB on Cloudflare's Free plan, then `413` | [Workers limits](https://developers.cloudflare.com/workers/platform/limits/) |
| Subrequests to Cloudflare services | 1,000 per invocation on Workers Free; an R2 call is a subrequest | [Workers limits](https://developers.cloudflare.com/workers/platform/limits/) |

How the figures are counted, from the same pages:

- Class A is `PutObject`, `ListObjects`, `CopyObject` and the multipart calls. Class B is `GetObject` and
  `HeadObject`. The page lists the classes by S3 name and does not mention the Worker binding; that the binding's
  `put`, `list`, `get` and `head` fall in the same classes is inferred.
- "A GB-month is calculated by averaging the *peak* storage per day over a billing period (30 days)." A photo that
  is deleted stops counting the next day. The page does not say whether a GB is 10^9 or 2^30 bytes; this report
  takes the smaller, 10,000,000,000 bytes.
- "Cloudflare rounds up your usage to the next billing unit": 1.1 GB-month is billed as 2, and one million and one
  operations as two million.
- A request that fails after authorization is still counted in its class.
- "R2 writes are strongly consistent": once `put` resolves, every read sees the object. Deletes are the same.
- `put` takes a `ReadableStream` only when "its length must be known", which a request body with `Content-Length`
  satisfies. The Solid Worker reads the whole body first, so this does not arise.

### Does it need a card, and what happens past the allowance

- R2 is not on by default. "You need a Cloudflare account with an R2 subscription", got by "Complete the checkout
  flow to add an R2 subscription to your account", and "R2 is free to get started with included free monthly usage.
  You are billed for your usage on a monthly basis" ([R2 get started](https://developers.cloudflare.com/r2/get-started/)).
- "A primary payment method is required to purchase Cloudflare products and services"
  ([billing profile](https://developers.cloudflare.com/billing/get-started/create-billing-profile/)).
  **Inferred:** the R2 checkout asks for a payment method even when usage stays free. No page read says so of R2
  by name, and none says otherwise. Only the owner going through the checkout settles it.
- Past the allowance R2 charges: "you are only charged for usage that exceeds the included amount"
  ([usage-based billing](https://developers.cloudflare.com/billing/understand/usage-based-billing/)). The rates are
  $0.015 a GB-month, $4.50 a million Class A and $0.36 a million Class B
  ([R2 pricing](https://developers.cloudflare.com/r2/pricing/)). No page says R2 operations fail at the allowance,
  as Durable Objects' do on Workers Free.
- There is no cap to set. Spending limits exist "for Workers and Durable Objects", and a Workers limit "does not
  include Durable Objects, Workers AI, Workers KV, R2, or other products"
  ([spend management](https://developers.cloudflare.com/billing/manage/spend-management/)). "Budget alerts are
  informational only. They do not pause or limit usage"
  ([budget alerts](https://developers.cloudflare.com/billing/manage/budget-alerts/)).
- **Inferred:** adding R2 leaves the Worker and its Durable Object on Workers Free, where a passed limit is refused.
  R2's bucket allowance "applies regardless of your Workers plan", and nothing read ties the R2 subscription to
  Workers Paid.

The size of the risk: a full gigabyte past the allowance costs $0.015 a month, rounded up to whole gigabytes. A
library twice the allowance would cost $0.15 a month. `AGENTS.md` says free services only, so the design should make
passing the allowance impossible and not merely cheap.

## 2. What the Solid Worker's upload costs

Read from `src/RecordRoutes.ts`, `src/Blobs.ts`, `src/Alarm.ts`, `src/Records.ts` and `src/Schema.ts`.

### The upload, `PUT /lib/:id/blob/:key`

1. **Reserve.** In one `commit`, `reserveBlob` inserts a `blobs` row in state `uploading` with a random `attempt`. A
   key already present is refused `blobExists`.
2. `wake` sets the alarm for the row's deadline, if none is set or this one is sooner.
3. The object reads the whole body into memory, at most 33,554,432 bytes (`limits.blobBytes`, 32 MiB).
4. One R2 `put` under `<library>/<generation>/<key>/<attempt>`.
5. **Commit.** In a second `commit`, which checks the library and the session again, `storeBlob` refuses a changed
   generation or a passed quota, turns the row to `stored` with its byte count and `unreferenced_at = now`, and adds
   the bytes to `meta.used_bytes`.
6. On any failure it deletes the object and the `uploading` row.

The blob is then held for `BLOB_GRACE_MS`, 24 hours, waiting for a record to name it. A push whose save carries
`blob` checks the row is `stored` (`failed(missingBlob)` otherwise), writes `blob_key` and `blob_bytes` on the
record, and `settleReferences` clears `unreferenced_at`.

| Step | Worker requests | Durable Object requests | Rows written | R2 |
|---|---|---|---|---|
| Reserve: the `blobs` row, its primary key index, `blobs_state` | 1 | 1 | 3 | |
| `setAlarm`, when none is sooner | | | 1 | |
| `put` | | | | 1 Class A |
| Commit: the row, `blobs_state`, `meta.used_bytes` | | | 3 | |
| **The upload** | **1** | **1** | **7** | **1 Class A** |
| The push of the photo's record: the row, `name`, `records_seq`, `records_blobs`, `meta.next_seq` | 1 | 1 | 5 | |
| `settleReferences`: the `blobs` row and `blobs_state` | | | 2 | |
| The alarm 24 hours later: `doomDue` updates `meta` whatever it finds | | 1 | 1 | |
| **One page, start to end** | **2** | **3** | **15** | **1 Class A** |

The counts are upper bounds in the way `cloudflare-free-plan.md` explains: each index entry is counted as a row, and
whether Cloudflare counts automatic primary key indexes is not stated. Without indexes the page costs 8. The push
and the alarm are shared when several pages go together: one push can carry every page's record, and one alarm
serves every blob uploaded before it rings. Rows read are about 120 for the upload, the 90 of every request plus a
second `commit`, which is nothing beside 5 million a day.

A download, `GET /lib/:id/blob/:key`, is 1 Worker request, 1 Durable Object request, no rows written and 1 Class B.
It reads the `blobs` row before and after the R2 `get` and answers `notFound` if the attempt changed between.

Collecting a blob is free in R2: the alarm marks rows `doomed`, deletes up to 1,000 objects in one `delete` call,
then deletes the rows, 2 or 3 rows written each. Deleting a library lists its prefix, 1 Class A per 1,000 objects.

### Time and memory

- **Worker CPU**, 10 ms a request on Workers Free: the Worker in `src/index.ts` forwards the request to the object
  without reading it, and "waiting on network requests ... does not count toward CPU time"
  ([Workers limits](https://developers.cloudflare.com/workers/platform/limits/)). Inferred to be well inside 10 ms;
  not measured with a 5 MiB body.
- **The object's CPU** is 30 seconds a request by default
  ([DO limits](https://developers.cloudflare.com/durable-objects/platform/limits/)). The same page's FAQ says objects
  "have the same per invocation CPU limits as any Workers do", which on Workers Free would be 10 ms. The page does
  not resolve it. Buffering 5 MiB is a copy and no more, but this needs measuring on a free account.
- **Memory**: the object holds the whole body, at most 32 MiB, in an isolate of 128 MB
  ([Workers limits](https://developers.cloudflare.com/workers/platform/limits/)). Two 32 MiB uploads at once fit;
  four would not. A page of 5 MiB is far from it.
- **Duration**: the object is billed for wall-clock time while it runs, and "Pending I/O operations keep an object
  in memory" ([DO pricing](https://developers.cloudflare.com/durable-objects/platform/pricing/)), so it is billed
  for as long as a body takes to arrive or leave. A 5 MiB page over a slow link of 1 Mbit/s takes about 42 s, which
  is 5.2 GB-s of the day's 13,000. That allows about 2,500 such transfers a day.
- **The 8 MB limit on a row** does not apply: a blob's bytes go to R2, never into SQLite.
- **One write a second to a key** never applies: every upload has its own random `attempt` in its key.

## 3. A transcription against the limits

A page is one photo of 1 to 5 MiB. Solid seals a photo in segments of 1 MiB, each with 29 bytes added, so a sealed
page is its own size to within 0.003%.

| Page size | Pages in 10 GB |
|---|---|
| 1 MiB | 9,536 |
| 3 MiB | 3,178 |
| 5 MiB | 1,907 |

Assume a transcription of 4 pages at 3 MiB, which is an assumption and not a measurement of the owner's library:

| Usage | One transcription of 4 pages | Share of the free limit |
|---|---|---|
| R2 storage | 12 MiB | 0.13% of 10 GB; one a day fills it in about 2.2 years |
| Class A | 4 | 0.0004% of a month's 1 million |
| Class B, 2 other devices fetching each page once | 8 | 0.00008% of a month's 10 million |
| Rows written | 4 × 13 for the uploads, the records and the references, 1 for the push's `meta` and 1 for the alarm: about 54 | 0.05% of a day's 100,000 |
| Worker requests | 4 uploads, 1 push, 8 downloads: 13 | 0.013% of a day's 100,000 |
| Durable Object requests | the same and 1 alarm: 14 | 0.014% of a day's 100,000 |
| Duration at 1 Mbit/s | 12 transfers × 25 s × 0.125 GB: about 38 GB-s | 0.3% of a day's 13,000 |

Beside an ordinary day in `cloudflare-free-plan.md`, about 3,750 rows written and 2,300 requests, a transcription
adds about 1%. Storage is the only limit a library reaches, and it is reached by keeping photos, not by taking them.

**The first upload is the tight day.** The owner's library holds transcriptions imported from the Swift app, and
their photos would all go up on the day sync is first turned on with photo storage. That day already uses 63,083
rows written for 21,010 records, with no photo among them. At 13 rows a page, its record included, 1,000 pages add
13,000 rows, 76% in all, and about 2,840 pages reach 100,000. Past that the upload finishes after 00:00 UTC, as the
first report says of records. 2,840 pages at 3 MiB are 8.9 GB, so for pages of that size a day's rows and the
storage allowance run out at about the same library; smaller pages run out of rows first, and larger ones of
storage. The number of pages in the owner's library was not read: the data folders are not to be opened.

## 4. What the design has to settle

These follow from the facts above. They are for the 4.4 session, not decisions.

- **A quota for blob bytes alone.** Solid's `meta.used_bytes` counts record payloads and blobs together against one
  `QUOTA_BYTES`. `docs/design/sync.md` now sets that to 500,000,000 because an object's SQLite storage is 1 GB on the
  free plan. Photos need their own figure against R2's 10 GB, and it is the only guard against a bill. `storeBlob`
  already refuses `quotaExceeded` before the blob counts, but after the `put`, and the failure path deletes the
  object.
- **Blobs waiting to be collected still count.** An unreferenced blob stays 24 hours and a GB-month averages each
  day's peak, so the quota should stop some way below 10,000,000,000 bytes.
- **The quota is per library and the allowance per account.** One owner with one library makes them the same. A
  deleted library's blobs are removed by its alarm, and a second library on the same account would have its own
  quota.
- **The payment method** is a step only the owner can do, like the account itself, and belongs in the setup script's
  list beside the steps of `cloudflare-free-plan.md` section 4, with a budget alert at $1 as a second warning.
- **A lifecycle rule is a possible second guard** for stalled uploads: R2 can "delete objects after 90 days" by rule
  ([object lifecycles](https://developers.cloudflare.com/r2/buckets/object-lifecycles/)). It cannot replace the
  alarm's collection, because it knows nothing of references.

## 5. What Phase 3 cut for blobs

From the "Cut" table of `docs/design/sync.md` and its other mentions, checked against the Solid source.

**In the Worker**

| What | Where in Solid |
|---|---|
| The routes `PUT` and `GET /lib/:id/blob/:key`: `putBlob`, `getBlob`, `servedUpload` | `src/RecordRoutes.ts` |
| Reserve, commit and forget: `reserveBlob`, `storeBlob`, `forgetUpload`, `blobObjectKey` | `src/Blobs.ts` |
| The `blobs` table (`generation`, `key`, `attempt`, `state`, `bytes`, `uploaded_at`, `unreferenced_at`) and the `blobs_state` index | `src/Schema.ts` |
| `blob_key` and `blob_bytes` on `records`, and the `records_blobs` index | `src/Schema.ts`, `src/Records.ts` |
| `blob` on a save and on a served record; `storedBlobBytes`; the result `failed(missingBlob)` | `src/Records.ts`, `Protocol/Records.ts` |
| Reference counting: `touchedBlobs`, `settleReferences`, and `released` on a push, which wakes the alarm | `src/Records.ts`, `src/RecordRoutes.ts` |
| Collection: `nextCollection` in the alarm's time, `collectBlobs`, `doomDue`, `deletePrefix` for a deleted library | `src/Blobs.ts`, `src/Alarm.ts` |
| Blob bytes in `meta.used_bytes` and the quota | `src/Blobs.ts`, `src/Schema.ts` |
| The `BLOBS` binding, `BLOB_GRACE_MS`, `[[r2_buckets]]` with the bucket `notebook-sync-blobs` | `src/Env.ts`, `wrangler.toml` |
| `limits.blobBytes`, 33,554,432, and the two routes in the shared protocol | `Protocol/Limits.ts`, `Protocol/Routes.ts` |
| Tests: `test/Blobs.test.ts`, `test/Worker/HeldBucket.ts`, the blob test of `test/Limits.test.ts` | |

**Cut for other reasons, which blobs leaned on**

- `POST /lib/:id/reset` and `abandonBlobs`. The generation stays in the object key and the `blobs` primary key,
  fixed at 1, so "old generations" are never collected because there are none.

**On the client, never copied**

- Photos travelling as attachments outside the push batches, and a photo's record waiting for its blob.
- Sealing a photo in 1 MiB segments, with the name, the segment index and a final flag bound in.
- The `photo` subkey. `docs/design/sync.md` keeps its name reserved.
- Moving a payload over 1 MiB into a blob. `docs/not-yet.md` has the row: such a record is not pushed.
- Download with integrity checks.
- Contract scenarios 15 and 27 (attachments) and 23 (a missing blob), "dropped with what they test".
- The in-memory `sync-test-server` has no blobs, so it needs them before any client test can run.

## Not verified

- Whether the R2 checkout takes a payment card when usage stays free. Inferred yes.
- Whether the binding's calls are classed as the S3 operations of the same name. Inferred yes.
- Whether a GB of the allowance is 10^9 or 2^30 bytes.
- Whether an object on Workers Free has 30 s or 10 ms of CPU for a request, and what buffering a 5 MiB body costs.
  Uploading a 5 MiB and a 32 MiB body to a free deployment would settle both.
- Whether automatic primary key indexes count as rows written, as in the first report.
- How many pages the owner's library holds.
- R2's durability: no figure was on the pages read.
