import { approveRequest, devicesReply, linkResultReply, offerStatusReply, okReply, parseJson, prepareReply, stringifyJson } from "../src/Protocol/index.ts";
import { afterAll, beforeAll, beforeEach, expect, test } from "vitest";

import { bytesOf } from "./Support/Bytes.ts";
import { Device } from "./Support/Device.ts";
import { Client, claimedLibrary, newOfferID, refusalOf, tokenOf } from "./Support/Client.ts";
import { approve, claimOf, claimOffer, ecdhPub, fetchResult, linkDevice, mac, openOffer, wrapped } from "./Support/Linking.ts";
import { pausedSend, setClock } from "./Support/Paused.ts";
import { removeState, startServer, stateDirectory, type TestServer } from "./Support/Server.ts";
import { Socket } from "./Support/Socket.ts";

let state: string;

let server: TestServer;

beforeAll(async () => {
  state = await stateDirectory();
  server = await startServer({ persist: state });
});

beforeEach(async () => {
  await setClock(server.base, 1_800_000_000_000);
});

afterAll(async () => {
  await server.miniflare.dispose();
  await removeState(state);
});

const notFound = { status: 404, body: { error: "notFound" } };

test("offer, claim, approve and a result fetched exactly once", async () => {
  const linked = await claimedLibrary(server.base);
  const socket = await Socket.open(server.base, linked.client.library);

  expect(await socket.hello(tokenOf(linked.client.token))).toEqual({ type: "ready", deviceID: linked.device.deviceID });

  const newcomer = await Device.create("newcomer");
  const offerID = await openOffer(linked);
  const status = { kind: "offerStatus", libraryID: linked.client.library, offerID } satisfies Parameters<Client["send"]>[0];
  const before = await linked.client.call(status, null, null, offerStatusReply);
  const unclaimed = await fetchResult(server.base, offerID, newcomer);
  const claimed = await claimOffer(server.base, offerID, newcomer);
  const frame = await socket.next();
  const pending = await fetchResult(server.base, offerID, newcomer);
  const claim = await linked.client.call(status, null, null, offerStatusReply);
  const approved = await approve(linked, offerID, newcomer);
  const result = await fetchResult(server.base, offerID, newcomer);
  const again = await fetchResult(server.base, offerID, newcomer);

  socket.close();

  expect([
    before.state,
    refusalOf(unclaimed),
    claimed.status,
    frame,
    parseJson(linkResultReply, pending.text),
    claimOf(claim),
    approved.status,
    parseJson(linkResultReply, result.text),
    refusalOf(again),
  ]).toEqual([
    "open",
    notFound,
    200,
    { type: "linkClaimed", offerID },
    { state: "pending" },
    { device: newcomer.registration(), ecdhPub, mac },
    200,
    { state: "approved", ecdhPub, blob: wrapped },
    notFound,
  ]);
});

test("the approved device signs in and is listed as added by the approver", async () => {
  const linked = await claimedLibrary(server.base);
  const newcomer = await Device.create("newcomer");
  const offerID = await openOffer(linked);

  await claimOffer(server.base, offerID, newcomer);
  await setClock(server.base, 1_800_000_000_001);
  await approve(linked, offerID, newcomer);

  const client = new Client(server.base, linked.client.library);

  await client.signIn(newcomer);

  const prepared = await client.call(client.route("prepare"), null, null, prepareReply);
  const { devices } = await client.call(client.route("devices"), null, null, devicesReply);

  expect([prepared.deviceID, devices.map((entry) => entry.addedBy)]).toEqual([newcomer.deviceID, [null, linked.device.deviceID]]);
});

test("an offer takes three claims and burns on the fourth", async () => {
  const linked = await claimedLibrary(server.base);
  const offerID = await openOffer(linked);
  const statuses: number[] = [];

  for (let attempt = 0; attempt < 4; attempt += 1) {
    statuses.push((await claimOffer(server.base, offerID, await Device.create())).status);
  }

  expect([statuses, await linked.client.refused({ kind: "offerStatus", libraryID: linked.client.library, offerID })]).toEqual([[200, 200, 200, 404], notFound]);
});

test("an expired offer cannot be claimed", async () => {
  const linked = await claimedLibrary(server.base);
  const offerID = await openOffer(linked, 1);

  await setClock(server.base, 1_800_000_000_999);

  const before = await claimOffer(server.base, offerID, await Device.create());

  await setClock(server.base, 1_800_000_001_000);

  expect([before.status, refusalOf(await claimOffer(server.base, offerID, await Device.create()))]).toEqual([200, notFound]);
});

test("unknown offers, other claimants and cancelled offers are notFound", async () => {
  const linked = await claimedLibrary(server.base);
  const claimant = await Device.create();
  const stranger = await Device.create();
  const offerID = await openOffer(linked);

  await claimOffer(server.base, offerID, claimant);

  const wrongResult = refusalOf(await fetchResult(server.base, offerID, stranger));
  const wrongApproval = refusalOf(await approve(linked, offerID, stranger));
  const unknown = refusalOf(await claimOffer(server.base, newOfferID(), claimant));

  await linked.client.call({ kind: "cancelOffer", libraryID: linked.client.library, offerID }, null, null, okReply);

  const cancelled = refusalOf(await claimOffer(server.base, offerID, claimant));

  expect([wrongResult, wrongApproval, unknown, cancelled]).toEqual([notFound, notFound, notFound, notFound]);
});

test("only the offering device sees the offer", async () => {
  const linked = await claimedLibrary(server.base);
  const offerID = await openOffer(linked);
  const other = await Device.create();

  await claimOffer(server.base, offerID, other);
  await approve(linked, offerID, other);

  const client = new Client(server.base, linked.client.library);

  await client.signIn(other);

  expect(await client.refused({ kind: "offerStatus", libraryID: linked.client.library, offerID: await openOffer(linked) })).toEqual(notFound);
});

test("an approval that resumes after its device was revoked admits nobody", async () => {
  const linked = await claimedLibrary(server.base);
  const second = await linkDevice(linked);
  const newcomer = await Device.create("third");
  const offerID = await openOffer({ client: second.client, device: second.device, verifier: linked.verifier });

  await claimOffer(server.base, offerID, newcomer);

  const paused = await pausedSend(
    server.base,
    second.client.route("approveLink"),
    bytesOf(stringifyJson(approveRequest, { offerID, deviceID: newcomer.deviceID, label: newcomer.label, ecdhPub, blob: wrapped })),
    second.client.token,
  );

  await linked.client.call({ kind: "revokeDevice", libraryID: linked.client.library, deviceID: second.device.deviceID }, null, null, okReply);

  const refused = refusalOf(await paused.finish());
  const { devices } = await linked.client.call(linked.client.route("devices"), null, null, devicesReply);

  expect([refused, devices.some((entry) => entry.deviceID === newcomer.deviceID)]).toEqual([{ status: 401, body: { error: "unauthorized" } }, false]);
});
