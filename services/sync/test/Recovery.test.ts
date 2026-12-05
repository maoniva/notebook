import { prepareReply, recoverRequest, recoveryCounterReply, stringifyJson } from "../src/Protocol/index.ts";
import { afterAll, beforeAll, expect, test } from "vitest";

import { sha256 } from "./Support/Bytes.ts";
import { Device } from "./Support/Device.ts";
import { answerChallenge, challenge, Client, claimedLibrary, type Refused, recoverySecret, refusalOf } from "./Support/Client.ts";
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

async function recover(client: Client, device: Device, proof: Uint8Array, next: Uint8Array): Promise<{ readonly status: number; readonly text: string }> {
  return client.send(client.route("recover"), stringifyJson(recoverRequest, { device: device.registration(), proof, nextVerifier: await sha256(next) }));
}

async function signInRefusal(client: Client, device: Device): Promise<Refused> {
  return refusalOf(await answerChallenge(client, device, await challenge(client, device)));
}

test("a recovery proof admits a new device and advances the counter", async () => {
  const { client } = await claimedLibrary(server.base, recoverySecret(0));
  const stranger = new Client(server.base, client.library);
  const before = await stranger.call(stranger.route("recoveryCounter"), null, null, recoveryCounterReply);
  const device = await Device.create("recovered");
  const recovered = await recover(stranger, device, recoverySecret(0), recoverySecret(1));

  await stranger.signIn(device);

  const prepared = await stranger.call(stranger.route("prepare"), null, null, prepareReply);
  const after = await stranger.call(stranger.route("recoveryCounter"), null, null, recoveryCounterReply);

  expect([before, recovered, prepared.deviceID, after]).toEqual([{ counter: 0 }, { status: 200, text: '{"counter":1}' }, device.deviceID, { counter: 1 }]);
});

test("a used proof is refused, admits nobody, and the next one works", async () => {
  const { client } = await claimedLibrary(server.base, recoverySecret(0));
  const stranger = new Client(server.base, client.library);

  const replayed = await Device.create();

  await recover(stranger, await Device.create(), recoverySecret(0), recoverySecret(1));

  const replay = refusalOf(await recover(stranger, replayed, recoverySecret(0), recoverySecret(1)));
  const replayedSignIn = await signInRefusal(stranger, replayed);
  const next = await recover(stranger, await Device.create(), recoverySecret(1), recoverySecret(2));

  expect([replay, replayedSignIn, next]).toEqual([
    { status: 404, body: { error: "notFound" } },
    { status: 401, body: { error: "notLinked" } },
    { status: 200, text: '{"counter":2}' },
  ]);
});

test("a wrong proof is notFound, admits nobody and leaves the counter", async () => {
  const { client } = await claimedLibrary(server.base, recoverySecret(0));
  const stranger = new Client(server.base, client.library);
  const refused = await Device.create();
  const wrong = refusalOf(await recover(stranger, refused, recoverySecret(9), recoverySecret(1)));

  expect([wrong, await signInRefusal(stranger, refused), await stranger.call(stranger.route("recoveryCounter"), null, null, recoveryCounterReply)]).toEqual([
    { status: 404, body: { error: "notFound" } },
    { status: 401, body: { error: "notLinked" } },
    { counter: 0 },
  ]);
});
