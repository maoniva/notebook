import { prepareReply, recoverRequest, recoveryCounterReply, stringifyJson } from "../src/Protocol/index.ts";
import { afterAll, beforeAll, expect, test } from "vitest";

import { bytesOf, sha256 } from "./Support/Bytes.ts";
import { Device } from "./Support/Device.ts";
import { Client, claimedLibrary, refusalOf } from "./Support/Client.ts";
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

function secret(counter: number): Uint8Array {
  return bytesOf(`recovery-${String(counter)}`.padEnd(32, "."));
}

async function recover(client: Client, device: Device, proof: Uint8Array, next: Uint8Array): Promise<{ readonly status: number; readonly text: string }> {
  return client.send(client.route("recover"), stringifyJson(recoverRequest, { device: device.registration(), proof, nextVerifier: await sha256(next) }));
}

test("a recovery proof admits a new device and advances the counter", async () => {
  const { client } = await claimedLibrary(server.base, secret(0));
  const stranger = new Client(server.base, client.library);
  const before = await stranger.call(stranger.route("recoveryCounter"), null, null, recoveryCounterReply);
  const device = await Device.create("recovered");
  const recovered = await recover(stranger, device, secret(0), secret(1));

  await stranger.signIn(device);

  const prepared = await stranger.call(stranger.route("prepare"), null, null, prepareReply);
  const after = await stranger.call(stranger.route("recoveryCounter"), null, null, recoveryCounterReply);

  expect([before, recovered, prepared.deviceID, after]).toEqual([{ counter: 0 }, { status: 200, text: '{"counter":1}' }, device.deviceID, { counter: 1 }]);
});

test("a used proof is refused and the next one works", async () => {
  const { client } = await claimedLibrary(server.base, secret(0));
  const stranger = new Client(server.base, client.library);

  await recover(stranger, await Device.create(), secret(0), secret(1));

  const replay = refusalOf(await recover(stranger, await Device.create(), secret(0), secret(1)));
  const next = await recover(stranger, await Device.create(), secret(1), secret(2));

  expect([replay, next]).toEqual([{ status: 404, body: { error: "notFound" } }, { status: 200, text: '{"counter":2}' }]);
});

test("a wrong proof is notFound and leaves the counter", async () => {
  const { client } = await claimedLibrary(server.base, secret(0));
  const stranger = new Client(server.base, client.library);
  const wrong = refusalOf(await recover(stranger, await Device.create(), secret(9), secret(1)));

  expect([wrong, await stranger.call(stranger.route("recoveryCounter"), null, null, recoveryCounterReply)]).toEqual([
    { status: 404, body: { error: "notFound" } },
    { counter: 0 },
  ]);
});
