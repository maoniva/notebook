import {
  authMessage,
  challengeReply,
  challengeRequest,
  claimLibraryRequest,
  devicesReply,
  okReply,
  prepareReply,
  pushRequest,
  sessionRequest,
  stringifyJson,
} from "../src/Protocol/index.ts";
import { afterAll, beforeAll, expect, test } from "vitest";

import { bytesOf, textOf } from "./Support/Bytes.ts";
import { Device } from "./Support/Device.ts";
import { Client, claimedLibrary, newLibraryID, refusalOf } from "./Support/Client.ts";
import { linkDevice } from "./Support/Linking.ts";
import { pausedSend } from "./Support/Paused.ts";
import { save } from "./Support/Records.ts";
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

test("the device list shows who added each device", async () => {
  const linked = await claimedLibrary(server.base);
  const second = await linkDevice(linked);
  const { devices } = await linked.client.call(linked.client.route("devices"), null, null, devicesReply);

  expect(devices.map((entry) => [entry.deviceID, textOf(entry.label), entry.addedBy, entry.revokedAt])).toEqual([
    [linked.device.deviceID, "first", null, null],
    [second.device.deviceID, "second", linked.device.deviceID, null],
  ]);
});

test("revoking a device kills its session and refuses its next sign-in", async () => {
  const linked = await claimedLibrary(server.base);
  const second = await linkDevice(linked);

  await linked.client.call({ kind: "revokeDevice", libraryID: linked.client.library, deviceID: second.device.deviceID }, null, null, okReply);

  const stale = await second.client.refused(second.client.route("prepare"));
  const nonce = await challenge(second.client, second.device);
  const signature = await second.device.sign(authMessage(second.client.library, nonce));

  const again = await second.client.refused(
    second.client.route("session"),
    stringifyJson(sessionRequest, { deviceID: second.device.deviceID, nonce, signature }),
  );

  expect([stale, again]).toEqual([
    { status: 401, body: { error: "unauthorized" } },
    { status: 401, body: { error: "deviceRevoked" } },
  ]);
});

test("a push that resumes after its device was revoked is refused and stores nothing", async () => {
  const linked = await claimedLibrary(server.base);
  const second = await linkDevice(linked);

  const paused = await pausedSend(
    server.base,
    second.client.route("push"),
    bytesOf(stringifyJson(pushRequest, { generation: 1, saves: [save()], deletions: [] })),
    second.client.token,
  );

  await linked.client.call({ kind: "revokeDevice", libraryID: linked.client.library, deviceID: second.device.deviceID }, null, null, okReply);

  const refused = refusalOf(await paused.finish());

  expect([refused, (await linked.client.pull({ generation: 1, seq: 0, floor: 0 })).records]).toEqual([{ status: 401, body: { error: "unauthorized" } }, []]);
});

test("revoking an unknown or already revoked device is notFound", async () => {
  const linked = await claimedLibrary(server.base);
  const second = await linkDevice(linked);
  const route = { kind: "revokeDevice", libraryID: linked.client.library, deviceID: second.device.deviceID } as const;

  await linked.client.call(route, null, null, okReply);

  expect([
    await linked.client.refused(route),
    await linked.client.refused({ kind: "revokeDevice", libraryID: linked.client.library, deviceID: (await Device.create()).deviceID }),
  ]).toEqual([
    { status: 404, body: { error: "notFound" } },
    { status: 404, body: { error: "notFound" } },
  ]);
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
