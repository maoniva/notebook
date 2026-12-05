import { okReply, pingFrame, pongFrame, prepareReply } from "../src/Protocol/index.ts";
import { afterAll, beforeAll, beforeEach, expect, test } from "vitest";

import { admitDevice, claimedLibrary, tokenOf } from "./Support/Client.ts";
import { clearAlarm, setClock, takeWakes } from "./Support/Paused.ts";
import { save } from "./Support/Records.ts";
import { removeState, startServer, stateDirectory, type TestServer } from "./Support/Server.ts";
import { Socket } from "./Support/Socket.ts";
import { UnansweredCloseSocket } from "./Support/UnansweredCloseSocket.ts";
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

test("pings get pongs without a session and without waking the library", async () => {
  const linked = await claimedLibrary(server.base);
  const socket = await Socket.open(server.base, linked.client.library);

  await server.miniflare.unsafeEvictDurableObject("notebook-sync", "Library", { name: linked.client.library, webSockets: "hibernate" });
  await takeWakes(server.base, linked.client.library);

  const pong = await socket.pong(pingFrame);
  const wakesAfterPing = await takeWakes(server.base, linked.client.library);

  await linked.client.call(linked.client.route("prepare"), null, null, prepareReply);

  const wakesAfterPrepare = await takeWakes(server.base, linked.client.library);

  socket.close();

  expect([pong, wakesAfterPing, wakesAfterPrepare]).toEqual([pongFrame, 0, 1]);
});

test("a push notifies the other devices' sockets and not the pusher's", async () => {
  const linked = await claimedLibrary(server.base);
  const second = await admitDevice(linked);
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

test("deleting the library tells every socket and closes it", async () => {
  const linked = await claimedLibrary(server.base);
  const socket = await Socket.open(server.base, linked.client.library);

  await socket.hello(tokenOf(linked.client.token));
  await linked.client.call(linked.client.route("deleteLibrary"), null, null, okReply);

  expect([await socket.next(), await socket.closed]).toEqual([{ type: "libraryDeleted" }, { code: 4404 }]);
});

test("deleting the library tells a ready socket while another is still closing", async () => {
  const linked = await claimedLibrary(server.base);
  const closing = await UnansweredCloseSocket.open(server.base, linked.client.library);
  const ready = await Socket.open(server.base, linked.client.library);

  await ready.hello(tokenOf(linked.client.token));
  closing.sendText("{");

  const refusal = await closing.untilClosedByServer();
  const deleted = await linked.client.send(linked.client.route("deleteLibrary"));

  closing.destroy();

  expect([refusal, deleted, await ready.next(), await ready.closed]).toEqual([
    ['{"type":"unauthorized"}'],
    { status: 200, text: '{"ok":true}' },
    { type: "libraryDeleted" },
    { code: 4404 },
  ]);
});

test("a socket that never says hello is closed after the hello timeout, even while the library hibernates", async () => {
  const linked = await claimedLibrary(server.base);
  const socket = await Socket.open(server.base, linked.client.library);

  await setClock(server.base, 1_800_000_001_000);
  await server.miniflare.unsafeEvictDurableObject("notebook-sync", "Library", { name: linked.client.library, webSockets: "hibernate" });

  expect([await socket.next(), await socket.closed]).toEqual([{ type: "unauthorized" }, { code: 4401 }]);
});

test("a request sets the alarm again when it was lost, so a silent socket is still closed at its hello deadline", async () => {
  const linked = await claimedLibrary(server.base);
  const socket = await Socket.open(server.base, linked.client.library);

  await clearAlarm(server.base, linked.client.library);
  await setClock(server.base, 1_800_000_001_000);
  await linked.client.call(linked.client.route("prepare"), null, null, prepareReply);

  expect([await socket.next(), await socket.closed]).toEqual([{ type: "unauthorized" }, { code: 4401 }]);
});

test("a ready socket outlives the hello timeout", async () => {
  const linked = await claimedLibrary(server.base);
  const second = await admitDevice(linked);
  const theirs = await Socket.open(server.base, linked.client.library);

  await theirs.hello(tokenOf(second.client.token));
  await setClock(server.base, 1_800_000_001_500);
  await pause(1500);
  await linked.client.push({ generation: 1, saves: [save()], deletions: [] });

  const frame = await theirs.next();

  theirs.close();

  expect(frame).toEqual({ type: "changesAvailable", cursor: { generation: 1, seq: 1, floor: 0 } });
});

test("a ready socket whose session has expired is told unauthorized at the next push, in place of changesAvailable", async () => {
  const linked = await claimedLibrary(server.base);
  const second = await admitDevice(linked);
  const mine = await Socket.open(server.base, linked.client.library);

  await mine.hello(tokenOf(linked.client.token));
  await setClock(server.base, 1_800_000_000_000 + 604_800_000);
  await second.client.signIn(second.device);
  await second.client.push({ generation: 1, saves: [save()], deletions: [] });

  expect([await mine.next(), await mine.closed]).toEqual([{ type: "unauthorized" }, { code: 4401 }]);
});
