import { fetchRequest, okReply, stringifyJson } from "../src/Protocol/index.ts";
import { afterAll, beforeAll, expect, test } from "vitest";

import { bytesOf } from "./Support/Bytes.ts";
import { Client, claimedLibrary } from "./Support/Client.ts";
import { linkDevice } from "./Support/Linking.ts";
import { pausedSend } from "./Support/Paused.ts";
import { blockKind, deletion, deviceOne, firstName, recordAt, save, secondName } from "./Support/Records.ts";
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

test("records by name answer the current version, a deletion or notFound in the order asked", async () => {
  const { client } = await claimedLibrary(server.base);

  await client.push({ generation: 1, saves: [save(), save({ name: secondName, text: "beta" })], deletions: [] });
  await client.push({ generation: 1, saves: [save({ name: secondName, text: "beta again", version: 2 })], deletions: [deletion(firstName, 1)] });

  expect(await client.fetchRecords({ generation: 1, names: [recordAt(9), secondName, firstName] })).toEqual({
    results: [
      { status: "notFound", name: recordAt(9) },
      { status: "current", record: { name: secondName, kind: blockKind, parent: null, writer: deviceOne, version: 3, payload: bytesOf("beta again"), blob: null } },
      { status: "deleted", name: firstName },
    ],
  });
});

test("records by name stop before the reply would pass 2,000,000 payload bytes", async () => {
  const { client } = await claimedLibrary(server.base);
  const payload = new Uint8Array(600_000).fill(120);
  const names = [1, 2, 3, 4].map((number) => recordAt(number));

  await client.push({ generation: 1, saves: names.slice(0, 3).map((name) => save({ name, payload })), deletions: [] });
  await client.push({ generation: 1, saves: [save({ name: recordAt(4), payload })], deletions: [] });

  const first = await client.fetchRecords({ generation: 1, names });
  const rest = await client.fetchRecords({ generation: 1, names: names.slice(first.results.length) });

  expect([first.results.map((result) => result.status), rest.results.map((result) => result.status)]).toEqual([
    ["current", "current", "current"],
    ["current"],
  ]);
});

test("records by name disclose nothing when the device is revoked while the request body is being read", async () => {
  const linked = await claimedLibrary(server.base);
  const second = await linkDevice(linked);

  await linked.client.push({ generation: 1, saves: [save({ text: "private record" })], deletions: [] });

  const paused = await pausedSend(server.base, second.client.route("fetchRecords"),
    bytesOf(stringifyJson(fetchRequest, { generation: 1, names: [firstName] })), second.client.token);

  await linked.client.call({ kind: "revokeDevice", libraryID: linked.client.library, deviceID: second.device.deviceID }, null, null, okReply);

  expect(await paused.finish()).toEqual({ status: 401, text: '{"error":"unauthorized"}' });
});

test("records by name refuse another generation, a repeated name, too many names and a stranger", async () => {
  const { client } = await claimedLibrary(server.base);
  const stranger = new Client(server.base, client.library);
  const route = client.route("fetchRecords");
  const many = Array.from({ length: 65 }, (_, index) => recordAt(index + 1));

  expect([
    await client.refused(route, stringifyJson(fetchRequest, { generation: 2, names: [firstName] })),
    await client.refused(route, JSON.stringify({ generation: 1, names: [firstName, firstName] })),
    await client.refused(route, JSON.stringify({ generation: 1, names: [] })),
    (await client.refused(route, JSON.stringify({ generation: 1, names: many }))).status,
    await stranger.refused(stranger.route("fetchRecords"), stringifyJson(fetchRequest, { generation: 1, names: [firstName] })),
  ]).toEqual([
    { status: 409, body: { error: "generationMismatch", generation: 1 } },
    { status: 400, body: { error: "badRequest", message: "$ names a record twice" } },
    { status: 400, body: { error: "badRequest", message: "$.names is empty" } },
    400,
    { status: 401, body: { error: "unauthorized" } },
  ]);
});
