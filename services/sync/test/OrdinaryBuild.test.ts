import { afterAll, beforeAll, expect, test } from "vitest";

import { claimedLibrary } from "./Support/Client.ts";
import { removeState, startServer, stateDirectory, type TestServer } from "./Support/Server.ts";

let state: string;

let server: TestServer;

beforeAll(async () => {
  state = await stateDirectory();
  server = await startServer({ persist: state, build: "ordinary" });
});

afterAll(async () => {
  await server.miniflare.dispose();
  await removeState(state);
});

test("the ordinary build answers notFound to the test build's hooks", async () => {
  const { client } = await claimedLibrary(server.base);
  const hooks = ["/__test/clock/1000", `/__test/used-bytes/${client.library}?bytes=1`, `/__test/rows-written/${client.library}`];
  const replies = await Promise.all(
    hooks.map(async (hook) => {
      const response = await fetch(new URL(hook, server.base), { method: "POST" });

      return { status: response.status, text: await response.text() };
    }),
  );

  expect(replies).toEqual([
    { status: 404, text: '{"error":"notFound"}' },
    { status: 404, text: '{"error":"notFound"}' },
    { status: 404, text: '{"error":"notFound"}' },
  ]);
});
