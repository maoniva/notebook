import { blobReference, type BlobKey, libraryReply, okReply, parseJson, prepareReply, type Route, type SessionToken } from "../src/Protocol/index.ts";
import { afterAll, beforeAll, beforeEach, expect, test } from "vitest";

import { claimedLibrary, Client, type Linked, newBlobKey, type Refused, refusalOf, type Reply, sendRoute } from "./Support/Client.ts";
import { linkDevice, type LinkedDevice } from "./Support/Linking.ts";
import { clearAlarm, type Paused, pausedDownload, pausedSend, setClock } from "./Support/Paused.ts";
import { deletion, firstName, recordAt, save, secondName } from "./Support/Records.ts";
import { removeState, startServer, stateDirectory, type TestServer } from "./Support/Server.ts";
import { pause, until } from "./Support/Wait.ts";

let state: string;

let server: TestServer;

beforeAll(async () => {
  state = await stateDirectory();
  server = await startServer({ persist: state, blobGraceMs: 1500 });
});

beforeEach(async () => {
  await setClock(server.base, 1_800_000_000_000);
});

afterAll(async () => {
  await server.miniflare.dispose();
  await removeState(state);
});

function blobRoute(client: Client, kind: "putBlob" | "getBlob", key: BlobKey): Route {
  return { kind, libraryID: client.library, key };
}

function upload(client: Client, key: BlobKey, bytes: readonly number[]): Promise<Reply> {
  return client.send(blobRoute(client, "putBlob", key), new Uint8Array(bytes));
}

async function download(client: Client, key: BlobKey): Promise<readonly [number, readonly number[]]> {
  const response = await fetch(new URL(`/lib/${client.library}/blob/${key}`, client.base), { headers: { authorization: `Bearer ${client.token ?? ""}` } });

  return [response.status, [...new Uint8Array(await response.arrayBuffer())]];
}

async function storedKeys(client: Client): Promise<number> {
  const bucket = await server.miniflare.getR2Bucket("BLOBS");

  return (await bucket.list({ prefix: `${client.library}/` })).objects.length;
}

async function reserveOnceFree(route: Route, bytes: readonly number[], token: SessionToken | null): Promise<Paused> {
  const deadline = Date.now() + 10_000;

  for (;;) {
    const held = await pausedSend(server.base, route, new Uint8Array(bytes), token).catch(() => null);

    if (held !== null) {
      return held;
    }

    if (Date.now() > deadline) {
      throw new Error("the key was never freed");
    }

    await pause(50);
  }
}

async function collected(client: Client, key: BlobKey): Promise<boolean> {
  return (await download(client, key))[0] === 404;
}

test("an uploaded blob downloads byte for byte and cannot be overwritten", async () => {
  const { client } = await claimedLibrary(server.base);
  const key = newBlobKey();
  const uploaded = parseJson(blobReference, (await upload(client, key, [5, 6, 7])).text);
  const again = refusalOf(await upload(client, key, [9]));

  expect([uploaded, await download(client, key), again]).toEqual([
    { key, bytes: 3 },
    [200, [5, 6, 7]],
    { status: 409, body: { error: "blobExists" } },
  ]);
});

test("a record can point at an uploaded blob and pulls its reference", async () => {
  const { client } = await claimedLibrary(server.base);
  const key = newBlobKey();

  await upload(client, key, [0, 1, 2, 255]);
  await client.push({ generation: 1, saves: [save({ blob: key })], deletions: [] });

  const page = await client.pull({ generation: 1, seq: 0, floor: 0 });

  expect([page.records.map((record) => record.blob), await download(client, key)]).toEqual([[{ key, bytes: 4 }], [200, [0, 1, 2, 255]]]);
});

test("a record pointing at a missing blob fails alone", async () => {
  const { client } = await claimedLibrary(server.base);

  expect((await client.push({ generation: 1, saves: [save({ blob: newBlobKey() })], deletions: [] })).results).toEqual([
    { status: "failed", name: firstName, reason: "missingBlob" },
  ]);
});

test("a dropped blob stays readable through the grace period and is collected after it", async () => {
  const { client } = await claimedLibrary(server.base);
  const first = newBlobKey();
  const second = newBlobKey();

  await upload(client, first, [1]);
  await upload(client, second, [2]);
  await client.push({ generation: 1, saves: [save({ blob: first })], deletions: [] });
  await client.push({ generation: 1, saves: [save({ blob: second, version: 1 })], deletions: [] });
  await client.push({ generation: 1, saves: [], deletions: [deletion(firstName, 2)] });

  const during = [await download(client, first), await download(client, second)];

  await setClock(server.base, 1_800_000_001_500);
  await until(async () => (await storedKeys(client)) === 0);

  expect([during, await collected(client, first), await collected(client, second)]).toEqual([
    [
      [200, [1]],
      [200, [2]],
    ],
    true,
    true,
  ]);
});

test("a blob two records share survives deleting one of them", async () => {
  const { client } = await claimedLibrary(server.base);
  const shared = newBlobKey();
  const dropped = newBlobKey();

  await upload(client, shared, [7]);
  await upload(client, dropped, [8]);
  await client.push({ generation: 1, saves: [save({ blob: shared }), save({ name: secondName, blob: shared }), save({ name: recordAt(3), blob: dropped })], deletions: [] });
  await client.push({ generation: 1, saves: [], deletions: [deletion(firstName, 1), deletion(recordAt(3), 3)] });
  await setClock(server.base, 1_800_000_001_500);
  await until(() => collected(client, dropped));

  expect(await download(client, shared)).toEqual([200, [7]]);
});

test("an upload no record references is collected after the grace period", async () => {
  const { client } = await claimedLibrary(server.base);
  const orphan = newBlobKey();
  const kept = newBlobKey();

  await upload(client, orphan, [3]);
  await upload(client, kept, [4]);
  await client.push({ generation: 1, saves: [save({ blob: kept })], deletions: [] });
  await setClock(server.base, 1_800_000_001_500);
  await until(() => collected(client, orphan));

  expect(await download(client, kept)).toEqual([200, [4]]);
});

test("two uploads racing for one key store exactly one of them", async () => {
  const { client } = await claimedLibrary(server.base);
  const key = newBlobKey();
  const first = await pausedSend(server.base, blobRoute(client, "putBlob", key), new Uint8Array([1, 1]), client.token);
  const second = refusalOf(await upload(client, key, [2, 2]));

  expect([(await first.finish()).status, second, await download(client, key)]).toEqual([200, { status: 409, body: { error: "blobExists" } }, [200, [1, 1]]]);
});

test("an upload that resumes after its reservation was collected leaves the newer upload of its key intact", async () => {
  const { client } = await claimedLibrary(server.base);
  const key = newBlobKey();
  const stale = await pausedSend(server.base, blobRoute(client, "putBlob", key), new Uint8Array([1, 1]), client.token);

  await setClock(server.base, 1_800_000_001_500);
  await until(async () => (await upload(client, key, [2, 2])).status === 200);
  await client.push({ generation: 1, saves: [save({ blob: key })], deletions: [] });

  expect([refusalOf(await stale.finish()), await download(client, key), await storedKeys(client)]).toEqual([
    { status: 409, body: { error: "blobExists" } },
    [200, [2, 2]],
    1,
  ]);
});

test("an upload that resumes after its reservation was collected keeps the newer reservation of its key", async () => {
  const { client } = await claimedLibrary(server.base);
  const key = newBlobKey();
  const route = blobRoute(client, "putBlob", key);
  const stale = await pausedSend(server.base, route, new Uint8Array([1, 1]), client.token);
  await setClock(server.base, 1_800_000_001_500);

  const newer = await reserveOnceFree(route, [2, 2], client.token);
  const staleReply = refusalOf(await stale.finish());
  const meanwhile = refusalOf(await upload(client, key, [3, 3]));

  expect([staleReply, meanwhile, (await newer.finish()).status, await download(client, key)]).toEqual([
    { status: 409, body: { error: "blobExists" } },
    { status: 409, body: { error: "blobExists" } },
    200,
    [200, [2, 2]],
  ]);
});

async function downloadAfter(change: (linked: Linked, second: LinkedDevice) => Promise<void>): Promise<Refused> {
  const linked = await claimedLibrary(server.base);
  const second = await linkDevice(linked);
  const key = newBlobKey();

  await upload(second.client, key, [9]);
  await second.client.push({ generation: 1, saves: [save({ blob: key })], deletions: [] });

  const paused = await pausedDownload(server.base, { kind: "getBlob", libraryID: linked.client.library, key }, second.client.token);

  await change(linked, second);

  return refusalOf(await paused.finish());
}

test("a download that resumes after its device was revoked, a reset or a deletion is refused", async () => {
  const revoked = await downloadAfter(async (linked, second) => {
    await linked.client.call({ kind: "revokeDevice", libraryID: linked.client.library, deviceID: second.device.deviceID }, null, null, okReply);
  });

  const reset = await downloadAfter(async (linked) => {
    await linked.client.call(linked.client.route("reset"), null, null, libraryReply);
  });

  const deleted = await downloadAfter(async (linked) => {
    await linked.client.call(linked.client.route("deleteLibrary"), null, null, okReply);
  });

  expect([revoked, reset, deleted]).toEqual([
    { status: 401, body: { error: "unauthorized" } },
    { status: 404, body: { error: "notFound" } },
    { status: 404, body: { error: "notFound" } },
  ]);
});

test("an upload that resumes after a reset is refused and leaves no object", async () => {
  const { client } = await claimedLibrary(server.base);
  const paused = await pausedSend(server.base, blobRoute(client, "putBlob", newBlobKey()), new Uint8Array([1, 2, 3]), client.token);

  await client.call(client.route("reset"), null, null, libraryReply);

  expect([refusalOf(await paused.finish()), await storedKeys(client)]).toEqual([{ status: 409, body: { error: "generationMismatch", generation: 2 } }, 0]);
});

test("an upload that resumes after the library was deleted is refused and leaves no object", async () => {
  const { client } = await claimedLibrary(server.base);
  const paused = await pausedSend(server.base, blobRoute(client, "putBlob", newBlobKey()), new Uint8Array([1, 2, 3]), client.token);

  await client.call(client.route("deleteLibrary"), null, null, okReply);

  expect([refusalOf(await paused.finish()), await storedKeys(client)]).toEqual([{ status: 404, body: { error: "notFound" } }, 0]);
});

test("reset deletes the old generation's blobs", async () => {
  const { client } = await claimedLibrary(server.base);
  const key = newBlobKey();

  await upload(client, key, [1, 2, 3]);
  await client.push({ generation: 1, saves: [save({ blob: key })], deletions: [] });

  const before = await storedKeys(client);

  await client.call(client.route("reset"), null, null, libraryReply);
  await until(async () => (await storedKeys(client)) === 0);

  expect(before).toEqual(1);
});

test("deleting a library deletes its blobs", async () => {
  const { client } = await claimedLibrary(server.base);
  const key = newBlobKey();

  await upload(client, key, [1, 2, 3]);
  await client.push({ generation: 1, saves: [save({ blob: key })], deletions: [] });

  const before = await storedKeys(client);

  await client.call(client.route("deleteLibrary"), null, null, okReply);
  await until(async () => (await storedKeys(client)) === 0);

  expect(before).toEqual(1);
});

test("blobs need a session and stay under 32 MiB, and a refused upload frees its key", async () => {
  const { client } = await claimedLibrary(server.base);
  const key = newBlobKey();
  const anonymous = refusalOf(await sendRoute(server.base, blobRoute(client, "putBlob", key), new Uint8Array([1])));
  const large = refusalOf(await client.send(blobRoute(client, "putBlob", key), new Uint8Array(33_554_433)));
  const missing = refusalOf(await client.send(blobRoute(client, "getBlob", newBlobKey())));
  const retried = (await upload(client, key, [1])).status;

  expect([anonymous, large, missing, retried]).toEqual([
    { status: 401, body: { error: "unauthorized" } },
    { status: 413, body: { error: "tooLarge" } },
    { status: 404, body: { error: "notFound" } },
    200,
  ]);
});

test("a library whose alarm was lost collects its overdue blobs after the next request", async () => {
  const { client } = await claimedLibrary(server.base);
  const orphan = newBlobKey();

  await upload(client, orphan, [6]);
  await clearAlarm(server.base, client.library);
  await server.miniflare.dispose();
  server = await startServer({ persist: state, blobGraceMs: 1500, clockMs: 1_800_000_001_500 });

  const restarted = new Client(server.base, client.library);

  restarted.token = client.token;
  await restarted.call(restarted.route("prepare"), null, null, prepareReply);
  await until(async () => (await storedKeys(restarted)) === 0);

  expect(await collected(restarted, orphan)).toEqual(true);
});
