import { afterAll, beforeAll, expect, test } from "vitest";

import { claimedLibrary } from "./Support/Client.ts";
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

interface Answer {
  readonly status: number;
  readonly body: string;
  readonly allowOrigin: string | null;
}

async function answer(path: string, method: string, token: string | null): Promise<Answer> {
  const headers = new Headers({ "content-type": "application/json" });

  if (token !== null) {
    headers.set("authorization", `Bearer ${token}`);
  }

  const init: RequestInit = { method, headers };

  if (method === "POST" || method === "PUT") {
    init.body = "{}";
  }

  const response = await fetch(new URL(path, server.base), init);

  return { status: response.status, body: await response.text(), allowOrigin: response.headers.get("access-control-allow-origin") };
}

test("the routes Phase 3 cut answer notFound to a signed-in device", async () => {
  const { client, device } = await claimedLibrary(server.base);
  const library = `/lib/${client.library}`;
  const cut: readonly (readonly [string, string])[] = [
    ["PUT", `${library}/blob/AAAAAAAAAAAAAAAAAAAAAA`],
    ["GET", `${library}/blob/AAAAAAAAAAAAAAAAAAAAAA`],
    ["POST", `${library}/link/offer`],
    ["GET", `${library}/link/offer/AAAAAAAAAAAAAAAAAAAAAA`],
    ["DELETE", `${library}/link/offer/AAAAAAAAAAAAAAAAAAAAAA`],
    ["POST", `${library}/link/approve`],
    ["POST", "/link/claim"],
    ["POST", "/link/result"],
    ["GET", `${library}/devices`],
    ["DELETE", `${library}/devices/${device.deviceID}`],
    ["POST", `${library}/reset`],
  ];

  const answers = await Promise.all(cut.map(([method, path]) => answer(path, method, client.token)));

  expect(answers).toEqual(cut.map(() => ({ status: 404, body: '{"error":"notFound"}', allowOrigin: null })));
});

test("no answer carries CORS headers and OPTIONS is not answered", async () => {
  expect([await answer("/health", "GET", null), await answer("/health", "OPTIONS", null)]).toEqual([
    { status: 200, body: '{"ok":true}', allowOrigin: null },
    { status: 404, body: '{"error":"notFound"}', allowOrigin: null },
  ]);
});
