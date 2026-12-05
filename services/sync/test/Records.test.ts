import { prepareReply, pushRequest, type RecordSave, stringifyJson } from "../src/Protocol/index.ts";
import { afterAll, beforeAll, expect, test } from "vitest";

import { bytesOf } from "./Support/Bytes.ts";
import { admitDevice, Client, claimedLibrary, newLibraryID } from "./Support/Client.ts";
import { rowsWritten } from "./Support/Paused.ts";
import { blockKind, deletion, deviceOne, firstName, recordAt, save, savedVersion, secondName, texts } from "./Support/Records.ts";
import { removeState, startServer, stateDirectory, type TestServer } from "./Support/Server.ts";

let state: string;

let server: TestServer;

beforeAll(async () => {
  state = await stateDirectory();
  server = await startServer({ persist: state });
});

afterAll(async () => {
  await server.miniflare.dispose();
  await removeState(state);
});

test("prepare names the library, its first generation and the signed-in device", async () => {
  const { client, device } = await claimedLibrary(server.base);

  expect(await client.call(client.route("prepare"), null, null, prepareReply)).toEqual({
    libraryID: client.library,
    generation: 1,
    deviceID: device.deviceID,
  });
});

test("an empty library pulls nothing", async () => {
  const { client } = await claimedLibrary(server.base);

  expect(await client.pull({ generation: 1, seq: 0, floor: 0 })).toEqual({ records: [], deletions: [], cursor: { generation: 1, seq: 0, floor: 0 }, moreComing: false });
});

test("a full pull returns every live record with its writer and version", async () => {
  const { client } = await claimedLibrary(server.base);

  await client.push({ generation: 1, saves: [save(), save({ name: secondName, text: "beta" })], deletions: [] });

  expect(await client.pull({ generation: 1, seq: 0, floor: 0 })).toEqual({
    records: [
      { name: firstName, kind: blockKind, parent: null, writer: deviceOne, version: 1, payload: bytesOf("alpha") },
      { name: secondName, kind: blockKind, parent: null, writer: deviceOne, version: 2, payload: bytesOf("beta") },
    ],
    deletions: [],
    cursor: { generation: 1, seq: 2, floor: 0 },
    moreComing: false,
  });
});

test("an incremental cursor returns only later changes", async () => {
  const { client } = await claimedLibrary(server.base);
  const version = savedVersion((await client.push({ generation: 1, saves: [save()], deletions: [] })).results);
  const before = await client.pull({ generation: 1, seq: 0, floor: 0 });

  await client.push({ generation: 1, saves: [save({ text: "updated", version })], deletions: [] });

  const after = await client.pull(before.cursor);

  expect([texts(after.records), after.cursor]).toEqual([["updated"], { generation: 1, seq: 2, floor: 0 }]);
});

test("a stale update conflicts with the server record", async () => {
  const { client } = await claimedLibrary(server.base);

  await client.push({ generation: 1, saves: [save()], deletions: [] });
  await client.push({ generation: 1, saves: [save({ text: "server", version: 1 })], deletions: [] });

  expect((await client.push({ generation: 1, saves: [save({ text: "client", version: 1 })], deletions: [] })).results).toEqual([
    {
      status: "conflict",
      name: firstName,
      server: { name: firstName, kind: blockKind, parent: null, writer: deviceOne, version: 2, payload: bytesOf("server") },
    },
  ]);
});

test("creating over an existing record conflicts, which is how a lost push response replays", async () => {
  const { client } = await claimedLibrary(server.base);

  await client.push({ generation: 1, saves: [save()], deletions: [] });

  const replay = await client.push({ generation: 1, saves: [save({ text: "duplicate" })], deletions: [] });

  expect(replay.results).toEqual([
    {
      status: "conflict",
      name: firstName,
      server: { name: firstName, kind: blockKind, parent: null, writer: deviceOne, version: 1, payload: bytesOf("alpha") },
    },
  ]);
  expect(texts((await client.pull({ generation: 1, seq: 0, floor: 0 })).records)).toEqual(["alpha"]);
});

test("a stale deletion conflicts and leaves the record", async () => {
  const { client } = await claimedLibrary(server.base);

  await client.push({ generation: 1, saves: [save()], deletions: [] });
  await client.push({ generation: 1, saves: [save({ text: "server", version: 1 })], deletions: [] });

  const result = await client.push({ generation: 1, saves: [], deletions: [deletion(firstName, 1)] });

  expect(result.results.map((item) => item.status)).toEqual(["conflict"]);
  expect(texts((await client.pull({ generation: 1, seq: 0, floor: 0 })).records)).toEqual(["server"]);
});

test("updating a deleted record answers its tombstone's version, and deleting a missing one is deleted", async () => {
  const { client } = await claimedLibrary(server.base);

  await client.push({ generation: 1, saves: [save()], deletions: [] });
  await client.push({ generation: 1, saves: [], deletions: [deletion(firstName, 1)] });

  expect((await client.push({ generation: 1, saves: [save({ version: 1 })], deletions: [deletion(secondName, null)] })).results).toEqual([
    { status: "tombstone", name: firstName, version: 2 },
    { status: "deleted", name: secondName },
  ]);
});

test("deleting a tombstone answers deleted and takes no new sequence number", async () => {
  const { client } = await claimedLibrary(server.base);

  await client.push({ generation: 1, saves: [save()], deletions: [] });
  await client.push({ generation: 1, saves: [], deletions: [deletion(firstName, 1)] });

  expect([
    (await client.push({ generation: 1, saves: [], deletions: [deletion(firstName, null)] })).results,
    (await client.push({ generation: 1, saves: [], deletions: [deletion(firstName, 2)] })).results,
    await client.pull({ generation: 1, seq: 0, floor: 0 }),
  ]).toEqual([
    [{ status: "deleted", name: firstName }],
    [{ status: "deleted", name: firstName }],
    { records: [], deletions: [firstName], cursor: { generation: 1, seq: 2, floor: 0 }, moreComing: false },
  ]);
});

test("a deletion shows up after the cursor that saw the record", async () => {
  const { client } = await claimedLibrary(server.base);

  await client.push({ generation: 1, saves: [save()], deletions: [] });

  const before = await client.pull({ generation: 1, seq: 0, floor: 0 });

  expect((await client.push({ generation: 1, saves: [], deletions: [deletion(firstName, 1)] })).results).toEqual([{ status: "deleted", name: firstName }]);
  expect(await client.pull(before.cursor)).toEqual({ records: [], deletions: [firstName], cursor: { generation: 1, seq: 2, floor: 0 }, moreComing: false });
});

test("a save against a tombstone's version brings the record back with a new version", async () => {
  const { client } = await claimedLibrary(server.base);

  await client.push({ generation: 1, saves: [save()], deletions: [] });
  await client.push({ generation: 1, saves: [], deletions: [deletion(firstName, null)] });

  expect([
    (await client.push({ generation: 1, saves: [save({ text: "again", version: 2 })], deletions: [] })).results,
    await client.pull({ generation: 1, seq: 0, floor: 0 }),
  ]).toEqual([
    [{ status: "saved", name: firstName, version: 3 }],
    {
      records: [{ name: firstName, kind: blockKind, parent: null, writer: deviceOne, version: 3, payload: bytesOf("again") }],
      deletions: [],
      cursor: { generation: 1, seq: 3, floor: 0 },
      moreComing: false,
    },
  ]);
});

test("creating over a tombstone answers the tombstone's version and changes nothing", async () => {
  const { client } = await claimedLibrary(server.base);

  await client.push({ generation: 1, saves: [save()], deletions: [] });
  await client.push({ generation: 1, saves: [], deletions: [deletion(firstName, 1)] });

  expect([
    (await client.push({ generation: 1, saves: [save({ text: "again" })], deletions: [] })).results,
    await client.pull({ generation: 1, seq: 0, floor: 0 }),
  ]).toEqual([
    [{ status: "tombstone", name: firstName, version: 2 }],
    { records: [], deletions: [firstName], cursor: { generation: 1, seq: 2, floor: 0 }, moreComing: false },
  ]);
});

test("two saves against one tombstone's version: the first brings it back and the second conflicts with it", async () => {
  const linked = await claimedLibrary(server.base);
  const second = await admitDevice(linked);
  const { client } = linked;

  await client.push({ generation: 1, saves: [save()], deletions: [] });
  await client.push({ generation: 1, saves: [], deletions: [deletion(firstName, 1)] });

  const first = await client.push({ generation: 1, saves: [save({ text: "first back", version: 2 })], deletions: [] });
  const later = await second.client.push({ generation: 1, saves: [save({ text: "second back", version: 2 })], deletions: [] });

  expect([first.results, later.results]).toEqual([
    [{ status: "saved", name: firstName, version: 3 }],
    [{ status: "conflict", name: firstName, server: { name: firstName, kind: blockKind, parent: null, writer: deviceOne, version: 3, payload: bytesOf("first back") } }],
  ]);
});

test("prepare writes no row", async () => {
  const { client } = await claimedLibrary(server.base);

  await client.call(client.route("prepare"), null, null, prepareReply);

  const afterPrepare = await rowsWritten(server.base, client.library);

  await client.push({ generation: 1, saves: [save()], deletions: [] });

  expect([afterPrepare, (await rowsWritten(server.base, client.library)) > 0]).toEqual([0, true]);
});

test("each record in a batch gets its own result", async () => {
  const { client } = await claimedLibrary(server.base);

  await client.push({ generation: 1, saves: [save()], deletions: [] });

  const batch = await client.push({ generation: 1, saves: [save({ text: "stale" }), save({ name: secondName, text: "beta" })], deletions: [] });

  expect(batch.results.map((result) => result.status)).toEqual(["conflict", "saved"]);
  expect(texts((await client.pull({ generation: 1, seq: 0, floor: 0 })).records)).toEqual(["alpha", "beta"]);
});

test("pull pages at 400 records", async () => {
  const { client } = await claimedLibrary(server.base);
  const saves = Array.from({ length: 405 }, (_, index) => save({ name: recordAt(index + 1), text: `page-${String(index + 1)}` }));

  await client.push({ generation: 1, saves: saves.slice(0, 400), deletions: [] });
  await client.push({ generation: 1, saves: saves.slice(400), deletions: [] });

  const first = await client.pull({ generation: 1, seq: 0, floor: 0 });
  const second = await client.pull(first.cursor);

  expect([first.records.length, first.moreComing, first.cursor, second.records.length, second.moreComing, second.cursor]).toEqual([
    400,
    true,
    { generation: 1, seq: 400, floor: 0 },
    5,
    false,
    { generation: 1, seq: 405, floor: 0 },
  ]);
});

test("pull pages before a page would pass 2,000,000 payload bytes", async () => {
  const { client } = await claimedLibrary(server.base);
  const payload = new Uint8Array(600_000).fill(120);

  await client.push({ generation: 1, saves: [1, 2, 3].map((number) => save({ name: recordAt(number), payload })), deletions: [] });
  await client.push({ generation: 1, saves: [save({ name: recordAt(4), payload })], deletions: [] });

  const first = await client.pull({ generation: 1, seq: 0, floor: 0 });
  const second = await client.pull(first.cursor);

  expect([first.records.length, first.moreComing, second.records.length, second.moreComing]).toEqual([3, true, 1, false]);
});

test("a full batch of 400 records and 2,000,000 bytes saves and pulls back whole", async () => {
  const { client } = await claimedLibrary(server.base);
  const saves = Array.from({ length: 400 }, (_, index) => save({ name: recordAt(index + 1), payload: new Uint8Array(5000).fill(120) }));
  const pushed = await client.push({ generation: 1, saves, deletions: [] });
  const page = await client.pull({ generation: 1, seq: 0, floor: 0 });

  expect([
    pushed.results.filter((result) => result.status === "saved").length,
    page.records.length,
    page.records.reduce((total, record) => total + record.payload.length, 0),
    page.moreComing,
  ]).toEqual([400, 400, 2_000_000, false]);
});

test("a stale generation is a generation mismatch for push and pull", async () => {
  const { client } = await claimedLibrary(server.base);

  expect([
    await client.refused(client.route("push"), stringifyJson(pushRequest, { generation: 2, saves: [save()], deletions: [] })),
    await client.refused(client.route("pull"), JSON.stringify({ cursor: { generation: 2, seq: 0, floor: 0 } })),
  ]).toEqual([
    { status: 409, body: { error: "generationMismatch", generation: 1 } },
    { status: 409, body: { error: "generationMismatch", generation: 1 } },
  ]);
});

test("a cursor ahead of the library has expired", async () => {
  const { client } = await claimedLibrary(server.base);

  expect(await client.refused(client.route("pull"), JSON.stringify({ cursor: { generation: 1, seq: 7, floor: 0 } }))).toEqual({ status: 410, body: { error: "cursorExpired" } });
});

test("requests without a session are unauthorized", async () => {
  const { client } = await claimedLibrary(server.base);
  const stranger = new Client(server.base, client.library);

  expect(await stranger.refused(stranger.route("pull"), JSON.stringify({ cursor: { generation: 1, seq: 0, floor: 0 } }))).toEqual({ status: 401, body: { error: "unauthorized" } });
});

test("an unknown library is notFound before any session check", async () => {
  const client = new Client(server.base, newLibraryID());

  expect([await client.refused(client.route("prepare")), await client.refused(client.route("challenge"), "{}")]).toEqual([
    { status: 404, body: { error: "notFound" } },
    { status: 404, body: { error: "notFound" } },
  ]);
});

function encoded(saves: readonly RecordSave[]): string {
  return stringifyJson(pushRequest, { generation: 1, saves, deletions: [] });
}

test("malformed and oversized pushes are refused", async () => {
  const { client } = await claimedLibrary(server.base);
  const many = Array.from({ length: 401 }, (_, index) => save({ name: recordAt(index + 1) }));

  const refusals = await Promise.all([
    client.refused(client.route("push"), "{"),
    client.refused(client.route("push"), JSON.stringify({ generation: 1, saves: [], deletions: [], extra: 1 })),
    client.refused(client.route("push"), encoded(many)),
    client.refused(client.route("push"), encoded([save(), save()])),
    client.refused(client.route("push"), encoded([save({ payload: new Uint8Array(1_048_577) })])),
    client.refused(client.route("push"), "x".repeat(4_194_305)),
  ]);

  expect(refusals).toEqual([
    { status: 400, body: { error: "badRequest", message: "body is not JSON" } },
    { status: 400, body: { error: "badRequest", message: "$.extra is not allowed" } },
    { status: 400, body: { error: "badRequest", message: "$.saves must be a list of at most 400 items" } },
    { status: 400, body: { error: "badRequest", message: "$ names a record twice" } },
    { status: 400, body: { error: "badRequest", message: "$.saves[0].payload must be base64url of 0 to 1048576 bytes" } },
    { status: 413, body: { error: "tooLarge" } },
  ]);
});
