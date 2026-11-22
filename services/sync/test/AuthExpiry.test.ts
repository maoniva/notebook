import {
  authMessage,
  challengeReply,
  challengeRequest,
  type LibraryID,
  pushRequest,
  type SessionToken,
  sessionRequest,
  stringifyJson,
} from "../src/Protocol/index.ts";
import { afterAll, beforeAll, expect, test } from "vitest";

import { bytesOf } from "./Support/Bytes.ts";
import { Client, claimedLibrary, refusalOf, type Reply } from "./Support/Client.ts";
import type { Device } from "./Support/Device.ts";
import { pausedSend, setClock } from "./Support/Paused.ts";
import { save } from "./Support/Records.ts";
import { removeState, startServer, stateDirectory, type TestServer } from "./Support/Server.ts";

const issuedAt = 1_800_000_000_000;

let state: string;

let server: TestServer | null = null;

beforeAll(async () => {
  state = await stateDirectory();
});

afterAll(async () => {
  await server?.miniflare.dispose();
  await removeState(state);
});

async function clockAt(clockMs: number): Promise<string> {
  await server?.miniflare.dispose();
  server = await startServer({ persist: state, clockMs });

  return server.base;
}

function clientAt(base: string, library: LibraryID, token: SessionToken | null): Client {
  const client = new Client(base, library);

  client.token = token;

  return client;
}

async function challenge(client: Client, device: Device): Promise<Uint8Array> {
  const { nonce } = await client.call(client.route("challenge"), challengeRequest, { deviceID: device.deviceID }, challengeReply);

  return new Uint8Array(nonce);
}

async function answer(client: Client, device: Device, nonce: Uint8Array): Promise<Reply> {
  const signature = await device.sign(authMessage(client.library, nonce));

  return client.send(client.route("session"), stringifyJson(sessionRequest, { deviceID: device.deviceID, nonce, signature }));
}

test("a challenge lives 60 seconds and a session 7 days, to the millisecond", async () => {
  const { client, device } = await claimedLibrary(await clockAt(issuedAt));
  const { library, token } = client;
  const kept = await challenge(client, device);
  const lapsed = await challenge(client, device);
  const justInTime = await answer(clientAt(await clockAt(issuedAt + 59_999), library, null), device, kept);
  const tooLate = await answer(clientAt(await clockAt(issuedAt + 60_000), library, null), device, lapsed);
  const lastMoment = await clientAt(await clockAt(issuedAt + 604_799_999), library, token).send(client.route("prepare"));
  const expired = await clientAt(await clockAt(issuedAt + 604_800_000), library, token).send(client.route("prepare"));

  expect([justInTime.status, tooLate, lastMoment.status, expired]).toEqual([
    200,
    { status: 401, text: '{"error":"unauthorized"}' },
    200,
    { status: 401, text: '{"error":"unauthorized"}' },
  ]);
});

test("a push suspended while its session expires is refused at commit and stores nothing", async () => {
  const base = await clockAt(issuedAt);
  const { client, device } = await claimedLibrary(base);
  const paused = await pausedSend(base, client.route("push"), bytesOf(stringifyJson(pushRequest, { generation: 1, saves: [save()], deletions: [] })), client.token);

  await setClock(base, issuedAt + 604_800_000);

  const refused = refusalOf(await paused.finish());

  await client.signIn(device);

  expect([refused, (await client.pull({ generation: 1, seq: 0, floor: 0 })).records]).toEqual([{ status: 401, body: { error: "unauthorized" } }, []]);
});

test("an ordinary build ignores CLOCK_MS", async () => {
  await server?.miniflare.dispose();
  server = await startServer({ persist: state, build: "ordinary", bindings: { CLOCK_MS: "1000000000000" } });

  const before = Date.now();
  const { client, device } = await claimedLibrary(server.base);
  const { expiresAt } = await client.call(client.route("challenge"), challengeRequest, { deviceID: device.deviceID }, challengeReply);
  const after = Date.now();

  expect([expiresAt >= before + 60_000, expiresAt <= after + 60_000]).toEqual([true, true]);
});
