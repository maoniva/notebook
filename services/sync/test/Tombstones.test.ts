import { pullRequest, stringifyJson } from "../src/Protocol/index.ts";
import { afterAll, beforeAll, beforeEach, expect, test } from "vitest";

import { bytesOf } from "./Support/Bytes.ts";
import { claimedLibrary, refusalOf } from "./Support/Client.ts";
import { pausedSend, setClock } from "./Support/Paused.ts";
import { deletion, firstName, recordAt, save, texts } from "./Support/Records.ts";
import { removeState, startServer, stateDirectory, type TestServer } from "./Support/Server.ts";

let state: string;

let server: TestServer;

beforeAll(async () => {
  state = await stateDirectory();
  server = await startServer({ persist: state, retentionMs: 1 });
});

beforeEach(async () => {
  await setClock(server.base, 1_800_000_000_000);
});

afterAll(async () => {
  await server.miniflare.dispose();
  await removeState(state);
});

test("a cursor older than the oldest retained tombstone has expired and a full pull still works", async () => {
  const { client } = await claimedLibrary(server.base);

  await client.push({ generation: 1, saves: [save(), save({ name: recordAt(2), text: "kept" })], deletions: [] });

  const cursor = (await client.pull({ generation: 1, seq: 0, floor: 0 })).cursor;

  await client.push({ generation: 1, saves: [], deletions: [deletion(firstName, 1)] });
  await setClock(server.base, 1_800_000_000_002);
  await client.push({ generation: 1, saves: [save({ name: recordAt(3), text: "later" })], deletions: [] });

  const full = await client.pull({ generation: 1, seq: 0, floor: 0 });

  expect([await client.refused(client.route("pull"), JSON.stringify({ cursor })), texts(full.records), full.deletions]).toEqual([
    { status: 410, body: { error: "cursorExpired" } },
    ["kept", "later"],
    [],
  ]);
});

test("a cursor at or past the pruned tombstone keeps pulling", async () => {
  const { client } = await claimedLibrary(server.base);

  await client.push({ generation: 1, saves: [save()], deletions: [] });
  await client.push({ generation: 1, saves: [], deletions: [deletion(firstName, 1)] });

  const cursor = (await client.pull({ generation: 1, seq: 0, floor: 0 })).cursor;

  await setClock(server.base, 1_800_000_000_002);
  await client.push({ generation: 1, saves: [save({ name: recordAt(2), text: "after" })], deletions: [] });

  expect(texts((await client.pull(cursor)).records)).toEqual(["after"]);
});

test("a full pull keeps paging below the tombstone floor until the floor moves", async () => {
  const { client } = await claimedLibrary(server.base);
  const saves = Array.from({ length: 402 }, (_, index) => save({ name: recordAt(index + 1), text: `page-${String(index + 1)}` }));

  await client.push({ generation: 1, saves: saves.slice(0, 400), deletions: [] });
  await client.push({ generation: 1, saves: saves.slice(400), deletions: [] });
  await client.push({ generation: 1, saves: [], deletions: [deletion(recordAt(402), 402)] });
  await setClock(server.base, 1_800_000_000_002);
  await client.push({ generation: 1, saves: [save({ name: recordAt(500), text: "late" })], deletions: [] });

  const first = await client.pull({ generation: 1, seq: 0, floor: 0 });
  const second = await client.pull(first.cursor);

  await client.push({ generation: 1, saves: [], deletions: [deletion(recordAt(1), 1)] });
  await setClock(server.base, 1_800_000_000_004);
  await client.push({ generation: 1, saves: [save({ name: recordAt(501), text: "later" })], deletions: [] });

  expect([first.cursor, texts(second.records), second.cursor, await client.refused(client.route("pull"), JSON.stringify({ cursor: first.cursor }))]).toEqual([
    { generation: 1, seq: 400, floor: 403 },
    ["page-401", "late"],
    { generation: 1, seq: 404, floor: 403 },
    { status: 410, body: { error: "cursorExpired" } },
  ]);
});

test("a pull that resumes after its cursor's tombstones were pruned has expired", async () => {
  const { client } = await claimedLibrary(server.base);

  await client.push({ generation: 1, saves: [save(), save({ name: recordAt(2), text: "kept" })], deletions: [] });

  const cursor = (await client.pull({ generation: 1, seq: 0, floor: 0 })).cursor;

  await client.push({ generation: 1, saves: [], deletions: [deletion(firstName, 1)] });

  const paused = await pausedSend(server.base, client.route("pull"), bytesOf(stringifyJson(pullRequest, { cursor })), client.token);

  await setClock(server.base, 1_800_000_000_002);
  await client.push({ generation: 1, saves: [save({ name: recordAt(3), text: "later" })], deletions: [] });

  expect(refusalOf(await paused.finish())).toEqual({ status: 410, body: { error: "cursorExpired" } });
});

test("a save against a pruned tombstone is notFound, and a create succeeds", async () => {
  const { client } = await claimedLibrary(server.base);

  await client.push({ generation: 1, saves: [save()], deletions: [] });
  await client.push({ generation: 1, saves: [], deletions: [deletion(firstName, 1)] });
  await setClock(server.base, 1_800_000_000_002);
  await client.push({ generation: 1, saves: [save({ name: recordAt(2), text: "prunes" })], deletions: [] });

  expect([
    (await client.push({ generation: 1, saves: [save({ text: "back", version: 2 })], deletions: [] })).results,
    (await client.push({ generation: 1, saves: [save({ text: "created" })], deletions: [] })).results,
  ]).toEqual([[{ status: "notFound", name: firstName }], [{ status: "saved", name: firstName, version: 4 }]]);
});
