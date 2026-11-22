import { type BlobKey, prepareReply, type SessionToken } from "../src/Protocol/index.ts";
import { afterAll, beforeAll, expect, test } from "vitest";

import { claimedLibrary, Client, newBlobKey } from "./Support/Client.ts";
import { linkDevice } from "./Support/Linking.ts";
import { recordAt, save, texts } from "./Support/Records.ts";
import { removeState, startServer, stateDirectory, type TestServer } from "./Support/Server.ts";
import { Socket } from "./Support/Socket.ts";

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

function tokenOf(token: SessionToken | null): SessionToken {
  if (token === null) {
    throw new Error("not signed in");
  }

  return token;
}

async function download(client: Client, key: BlobKey): Promise<readonly number[]> {
  const response = await fetch(new URL(`/lib/${client.library}/blob/${key}`, client.base), { headers: { authorization: `Bearer ${tokenOf(client.token)}` } });

  return [...new Uint8Array(await response.arrayBuffer())];
}

test("records, cursors, blobs and sessions survive a restart", async () => {
  const { client } = await claimedLibrary(server.base);
  const key = newBlobKey();

  await client.send({ kind: "putBlob", libraryID: client.library, key }, new Uint8Array([4, 5, 6]));
  await client.push({ generation: 1, saves: [save({ name: recordAt(1), text: "one", blob: key }), save({ name: recordAt(2), text: "two" })], deletions: [] });
  await server.miniflare.dispose();
  server = await startServer({ persist: state });

  const restarted = new Client(server.base, client.library);

  restarted.token = client.token;

  const page = await restarted.pull({ generation: 1, seq: 0, floor: 0 });
  const prepared = await restarted.call(restarted.route("prepare"), null, null, prepareReply);

  expect([texts(page.records), page.cursor, prepared.generation, await download(restarted, key)]).toEqual([
    ["one", "two"],
    { generation: 1, seq: 2, floor: 0 },
    1,
    [4, 5, 6],
  ]);
});

test("a hibernated library still delivers changes to its sockets", async () => {
  const linked = await claimedLibrary(server.base);
  const second = await linkDevice(linked);
  const theirs = await Socket.open(server.base, linked.client.library);

  await theirs.hello(tokenOf(second.client.token));
  await server.miniflare.unsafeEvictDurableObject("notebook-sync", "Library", { name: linked.client.library, webSockets: "hibernate" });
  await linked.client.push({ generation: 1, saves: [save()], deletions: [] });

  const frame = await theirs.next();

  theirs.close();

  expect(frame).toEqual({ type: "changesAvailable", cursor: { generation: 1, seq: 1, floor: 0 } });
});
