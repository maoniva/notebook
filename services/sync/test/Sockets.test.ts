import { libraryReply, okReply, pingFrame, pongFrame, type SessionToken } from "../src/Protocol/index.ts";
import { afterAll, beforeAll, beforeEach, expect, test } from "vitest";

import { claimedLibrary } from "./Support/Client.ts";
import { linkDevice } from "./Support/Linking.ts";
import { setClock } from "./Support/Paused.ts";
import { save } from "./Support/Records.ts";
import { removeState, startServer, stateDirectory, type TestServer } from "./Support/Server.ts";
import { Socket } from "./Support/Socket.ts";
import { pause } from "./Support/Wait.ts";

let state: string;

let server: TestServer;

beforeAll(async () => {
  state = await stateDirectory();
  server = await startServer({ persist: state, helloTimeoutMs: 1000 });
});

beforeEach(async () => {
  await setClock(server.base, 1_800_000_000_000);
});

afterAll(async () => {
  await server.miniflare.dispose();
  await removeState(state);
});

function tokenOf(token: SessionToken | null): SessionToken {
  if (token === null) {
    throw new Error("not signed in");
  }

  return token;
}

test("a socket that sends a valid token is ready for its device", async () => {
  const linked = await claimedLibrary(server.base);
  const socket = await Socket.open(server.base, linked.client.library);
  const ready = await socket.hello(tokenOf(linked.client.token));

  socket.close();

  expect(ready).toEqual({ type: "ready", deviceID: linked.device.deviceID });
});

test("a socket with a bad first frame is told unauthorized and closed", async () => {
  const linked = await claimedLibrary(server.base);
  const socket = await Socket.open(server.base, linked.client.library);

  socket.sendText('{"type":"hello","token":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"}');

  expect([await socket.next(), await socket.closed]).toEqual([{ type: "unauthorized" }, { code: 4401 }]);
});

test("pings get pongs without a session", async () => {
  const linked = await claimedLibrary(server.base);
  const socket = await Socket.open(server.base, linked.client.library);
  const pong = await socket.pong(pingFrame);

  socket.close();

  expect(pong).toEqual(pongFrame);
});

test("a push notifies the other devices' sockets and not the pusher's", async () => {
  const linked = await claimedLibrary(server.base);
  const second = await linkDevice(linked);
  const mine = await Socket.open(server.base, linked.client.library);
  const theirs = await Socket.open(server.base, linked.client.library);

  await mine.hello(tokenOf(linked.client.token));
  await theirs.hello(tokenOf(second.client.token));
  await linked.client.push({ generation: 1, saves: [save()], deletions: [] });

  const notified = await theirs.next();

  await second.client.push({ generation: 1, saves: [save({ text: "beta", version: 1 })], deletions: [] });

  const echoed = await mine.next();

  mine.close();
  theirs.close();

  expect([notified, echoed, mine.frames.length, theirs.frames.length]).toEqual([
    { type: "changesAvailable", cursor: { generation: 1, seq: 1, floor: 0 } },
    { type: "changesAvailable", cursor: { generation: 1, seq: 2, floor: 0 } },
    2,
    2,
  ]);
});

test("a reset tells the other devices to pull the new generation", async () => {
  const linked = await claimedLibrary(server.base);
  const second = await linkDevice(linked);
  const theirs = await Socket.open(server.base, linked.client.library);

  await theirs.hello(tokenOf(second.client.token));
  await linked.client.call(linked.client.route("reset"), null, null, libraryReply);

  const frame = await theirs.next();

  theirs.close();

  expect(frame).toEqual({ type: "changesAvailable", cursor: { generation: 2, seq: 0, floor: 0 } });
});

test("revoking a device sends its sockets a revoked frame and closes them", async () => {
  const linked = await claimedLibrary(server.base);
  const second = await linkDevice(linked);
  const theirs = await Socket.open(server.base, linked.client.library);

  await theirs.hello(tokenOf(second.client.token));
  await linked.client.call({ kind: "revokeDevice", libraryID: linked.client.library, deviceID: second.device.deviceID }, null, null, okReply);

  expect([await theirs.next(), await theirs.closed]).toEqual([{ type: "revoked" }, { code: 4401 }]);
});

test("deleting the library tells every socket and closes it", async () => {
  const linked = await claimedLibrary(server.base);
  const socket = await Socket.open(server.base, linked.client.library);

  await socket.hello(tokenOf(linked.client.token));
  await linked.client.call(linked.client.route("deleteLibrary"), null, null, okReply);

  expect([await socket.next(), await socket.closed]).toEqual([{ type: "libraryDeleted" }, { code: 4404 }]);
});

test("a socket that never says hello is closed after the hello timeout, even while the library hibernates", async () => {
  const linked = await claimedLibrary(server.base);
  const socket = await Socket.open(server.base, linked.client.library);

  await setClock(server.base, 1_800_000_001_000);
  await server.miniflare.unsafeEvictDurableObject("notebook-sync", "Library", { name: linked.client.library, webSockets: "hibernate" });

  expect([await socket.next(), await socket.closed]).toEqual([{ type: "unauthorized" }, { code: 4401 }]);
});

test("a ready socket outlives the hello timeout", async () => {
  const linked = await claimedLibrary(server.base);
  const second = await linkDevice(linked);
  const theirs = await Socket.open(server.base, linked.client.library);

  await theirs.hello(tokenOf(second.client.token));
  await setClock(server.base, 1_800_000_001_500);
  await pause(1500);
  await linked.client.push({ generation: 1, saves: [save()], deletions: [] });

  const frame = await theirs.next();

  theirs.close();

  expect(frame).toEqual({ type: "changesAvailable", cursor: { generation: 1, seq: 1, floor: 0 } });
});
