import { pushRequest, stringifyJson } from "../src/Protocol/index.ts";
import { afterAll, beforeAll, expect, test } from "vitest";

import { claimedLibrary, refusalOf } from "./Support/Client.ts";
import { setUsedBytes } from "./Support/Paused.ts";
import { save, savedVersion, secondName, texts } from "./Support/Records.ts";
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

test("the deployed quota refuses a push past 500,000,000 bytes and still answers a pull", async () => {
  const { client } = await claimedLibrary(server.base);

  await setUsedBytes(server.base, client.library, 499_999_995);

  const fits = await client.push({ generation: 1, saves: [save({ text: "12345" })], deletions: [] });
  const over = refusalOf(await client.send(client.route("push"), stringifyJson(pushRequest, { generation: 1, saves: [save({ name: secondName, text: "x" })], deletions: [] })));
  const page = await client.pull({ generation: 1, seq: 0, floor: 0 });

  expect([savedVersion(fits.results), over, texts(page.records)]).toEqual([1, { status: 507, body: { error: "quotaExceeded" } }, ["12345"]]);
});
