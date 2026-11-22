import { prepareReply, pullRequest, pushRequest, stringifyJson } from "../src/Protocol/index.ts";
import { afterAll, beforeAll, beforeEach, expect, test } from "vitest";

import { claimedLibrary, newBlobKey, refusalOf, tokenOf } from "./Support/Client.ts";
import { linkDevice } from "./Support/Linking.ts";
import { setClock } from "./Support/Paused.ts";
import { deletion, firstName, save, savedVersion, secondName, texts } from "./Support/Records.ts";
import { removeState, startServer, stateDirectory, type TestServer } from "./Support/Server.ts";

let state: string;

let server: TestServer;

beforeAll(async () => {
  state = await stateDirectory();
  server = await startServer({ persist: state, quotaBytes: 16, rateLimitRequests: 4, rateLimitWindowMs: 3000 });
});

beforeEach(async () => {
  await setClock(server.base, 1_800_000_000_000);
});

afterAll(async () => {
  await server.miniflare.dispose();
  await removeState(state);
});

const quotaExceeded = { status: 507, body: { error: "quotaExceeded" } };

test("a push past the quota is refused whole, pulls still work and the budget is inclusive", async () => {
  const { client } = await claimedLibrary(server.base);

  await client.push({ generation: 1, saves: [save({ text: "12345" })], deletions: [] });

  const over = refusalOf(await client.send(client.route("push"), stringifyJson(pushRequest, { generation: 1, saves: [save({ name: secondName, text: "abcdefghijkl" })], deletions: [] })));
  const page = await client.pull({ generation: 1, seq: 0, floor: 0 });
  const fits = await client.push({ generation: 1, saves: [save({ name: secondName, text: "abcdefghijk" })], deletions: [] });

  expect([over, texts(page.records), page.moreComing, savedVersion(fits.results)]).toEqual([quotaExceeded, ["12345"], false, 2]);
});

test("blob uploads count against the quota and deletions free it", async () => {
  const { client } = await claimedLibrary(server.base);
  const key = newBlobKey();

  await client.push({ generation: 1, saves: [save({ text: "sixteen bytes!!!" })], deletions: [] });

  const full = refusalOf(await client.send({ kind: "putBlob", libraryID: client.library, key }, new Uint8Array([1])));

  await client.push({ generation: 1, saves: [], deletions: [deletion(firstName, 1)] });

  const freed = await client.send({ kind: "putBlob", libraryID: client.library, key }, new Uint8Array([1]));

  expect([full, freed.status]).toEqual([quotaExceeded, 200]);
});

test("a device past its request rate is told when to retry, alone, until the window passes", async () => {
  const linked = await claimedLibrary(server.base);
  const second = await linkDevice(linked);
  const { client } = linked;

  await client.call(client.route("prepare"), null, null, prepareReply);
  await client.call(client.route("prepare"), null, null, prepareReply);

  const pulled = await client.send(client.route("pull"), stringifyJson(pullRequest, { cursor: { generation: 1, seq: 0, floor: 0 } }));
  const pushed = await client.send(client.route("push"), stringifyJson(pushRequest, { generation: 1, saves: [save()], deletions: [] }));
  const other = await second.client.send(second.client.route("prepare"));

  await setClock(server.base, 1_800_000_002_999);

  const stillThrottled = await client.send(client.route("prepare"));

  await setClock(server.base, 1_800_000_003_000);

  const later = await client.send(client.route("prepare"));

  expect([refusalOf(pulled), refusalOf(pushed), other.status, refusalOf(stillThrottled), later.status]).toEqual([
    { status: 429, body: { error: "retry", retryAfter: 3 } },
    { status: 429, body: { error: "retry", retryAfter: 3 } },
    200,
    { status: 429, body: { error: "retry", retryAfter: 1 } },
    200,
  ]);
});

test("a throttled reply carries Retry-After", async () => {
  const { client } = await claimedLibrary(server.base);
  const headers = { authorization: `Bearer ${tokenOf(client.token)}` };
  const url = new URL(`/lib/${client.library}/prepare`, server.base);
  const statuses: number[] = [];
  let retryAfter: string | null = null;

  for (let attempt = 0; attempt < 5; attempt += 1) {
    const response = await fetch(url, { headers });

    statuses.push(response.status);
    retryAfter = response.headers.get("retry-after");
    await response.arrayBuffer();
  }

  expect([statuses, retryAfter]).toEqual([[200, 200, 200, 200, 429], "3"]);
});
