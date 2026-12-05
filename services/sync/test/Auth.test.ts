import {
  authMessage,
  challengeReply,
  challengeRequest,
  claimLibraryRequest,
  okReply,
  prepareReply,
  sessionRequest,
  stringifyJson,
} from "../src/Protocol/index.ts";
import { afterAll, beforeAll, expect, test } from "vitest";

import { bytesOf } from "./Support/Bytes.ts";
import { Device } from "./Support/Device.ts";
import { admitDevice, Client, claimedLibrary, newLibraryID } from "./Support/Client.ts";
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

async function challenge(client: Client, device: Device): Promise<Uint8Array> {
  const { nonce } = await client.call(client.route("challenge"), challengeRequest, { deviceID: device.deviceID }, challengeReply);

  return new Uint8Array(nonce);
}

test("the first claim creates generation 1 and a retry by the founder answers the same", async () => {
  const client = new Client(server.base, newLibraryID());
  const device = await Device.create();
  const verifier = new Uint8Array(32).fill(1);

  expect([await client.claim(device, verifier), await client.claim(device, verifier)]).toEqual([
    { libraryID: client.library, generation: 1 },
    { libraryID: client.library, generation: 1 },
  ]);
});

test("a claim by a device the library admitted after it was made answers the library", async () => {
  const linked = await claimedLibrary(server.base);
  const second = await admitDevice(linked);

  expect(await second.client.claim(second.device, linked.verifier)).toEqual({ libraryID: linked.client.library, generation: 1 });
});

test("another device cannot claim a claimed library", async () => {
  const { client } = await claimedLibrary(server.base);
  const other = await Device.create();

  expect(await client.refused(client.route("claimLibrary"), stringifyJson(claimLibraryRequest, { device: other.registration(), verifier: new Uint8Array(32) }))).toEqual({
    status: 409,
    body: { error: "libraryExists" },
  });
});

test("a registration must carry a P-256 key whose hash is the device ID", async () => {
  const client = new Client(server.base, newLibraryID());
  const device = await Device.create();
  const other = await Device.create();

  const claim = (signPub: Uint8Array): string =>
    stringifyJson(claimLibraryRequest, { device: { deviceID: device.deviceID, label: device.label, signPub }, verifier: new Uint8Array(32) });

  expect([await client.refused(client.route("claimLibrary"), claim(other.signPub)), await client.refused(client.route("claimLibrary"), claim(new Uint8Array(91)))]).toEqual([
    { status: 400, body: { error: "badRequest", message: "deviceID is not the SHA-256 of signPub" } },
    { status: 400, body: { error: "badRequest", message: "signPub is not a P-256 public key" } },
  ]);
});

test("a signed challenge opens a session that prepare accepts", async () => {
  const { client, device } = await claimedLibrary(server.base);

  expect(await client.call(client.route("prepare"), null, null, prepareReply)).toEqual({ libraryID: client.library, generation: 1, deviceID: device.deviceID });
});

test("a challenge is single use", async () => {
  const { client, device } = await claimedLibrary(server.base);
  const nonce = await challenge(client, device);
  const signature = await device.sign(authMessage(client.library, nonce));
  const body = stringifyJson(sessionRequest, { deviceID: device.deviceID, nonce, signature });

  expect([(await client.send(client.route("session"), body)).status, await client.refused(client.route("session"), body)]).toEqual([
    200,
    { status: 401, body: { error: "unauthorized" } },
  ]);
});

test("a challenge issued to one device cannot sign in another", async () => {
  const { client, device } = await claimedLibrary(server.base);
  const nonce = await challenge(client, await Device.create());
  const signature = await device.sign(authMessage(client.library, nonce));

  expect(await client.refused(client.route("session"), stringifyJson(sessionRequest, { deviceID: device.deviceID, nonce, signature }))).toEqual({
    status: 401,
    body: { error: "unauthorized" },
  });
});

test("a signature over another library's message is refused", async () => {
  const { client, device } = await claimedLibrary(server.base);
  const nonce = await challenge(client, device);
  const signature = await device.sign(authMessage(newLibraryID(), nonce));

  expect(await client.refused(client.route("session"), stringifyJson(sessionRequest, { deviceID: device.deviceID, nonce, signature }))).toEqual({
    status: 401,
    body: { error: "unauthorized" },
  });
});

test("a device the library has never seen is not linked", async () => {
  const { client } = await claimedLibrary(server.base);
  const stranger = await Device.create();
  const nonce = await challenge(client, stranger);
  const signature = await stranger.sign(authMessage(client.library, nonce));

  expect(await client.refused(client.route("session"), stringifyJson(sessionRequest, { deviceID: stranger.deviceID, nonce, signature }))).toEqual({
    status: 401,
    body: { error: "notLinked" },
  });
});

test("a deleted library answers notFound everywhere and its ID cannot be claimed again", async () => {
  const { client, device } = await claimedLibrary(server.base);

  await client.call(client.route("deleteLibrary"), null, null, okReply);

  expect([
    await client.refused(client.route("prepare")),
    await client.refused(client.route("challenge"), JSON.stringify({ deviceID: device.deviceID })),
    await client.refused(client.route("claimLibrary"), stringifyJson(claimLibraryRequest, { device: device.registration(), verifier: bytesOf("x".repeat(32)) })),
  ]).toEqual([
    { status: 404, body: { error: "notFound" } },
    { status: 404, body: { error: "notFound" } },
    { status: 404, body: { error: "notFound" } },
  ]);
});
