import { endpoint, type LibraryID, type Route, type SessionToken } from "../../src/Protocol/index.ts";

import type { Reply } from "./Client.ts";

export interface Paused {
  readonly finish: () => Promise<Reply>;
}

const reachTimeoutMs = 10_000;

async function control(base: string, action: string, id: string): Promise<void> {
  const response = await fetch(new URL(`/__test/${action}/${id}`, base), { method: "POST", signal: AbortSignal.timeout(reachTimeoutMs) });

  if (response.status !== 204) {
    throw new Error(`gate ${id} could not ${action}`);
  }
}

async function heldAt(base: string, id: string, response: Promise<Reply>): Promise<Paused> {
  const early = await Promise.race([control(base, "reached", id).then(() => null), response]);

  if (early !== null) {
    throw new Error(`the request finished with ${String(early.status)} before it reached gate ${id}`);
  }

  return {
    finish: async () => {
      await control(base, "release", id);

      return response;
    },
  };
}

function replyOf(response: Promise<Response>): Promise<Reply> {
  return response.then(async (reply) => ({ status: reply.status, text: await reply.text() }));
}

export async function setClock(base: string, clockMs: number | "real"): Promise<void> {
  await control(base, "clock", String(clockMs));
}

export async function clearAlarm(base: string, library: LibraryID): Promise<void> {
  await control(base, "clear-alarm", library);
}

export async function pausedSend(base: string, route: Route, body: Uint8Array, token: SessionToken | null): Promise<Paused> {
  const id = crypto.randomUUID();
  const { method, path } = endpoint(route);
  const headers = new Headers({ "x-notebook-test-gate": id });

  if (token !== null) {
    headers.set("authorization", `Bearer ${token}`);
  }

  await control(base, "arm", id);

  return heldAt(base, id, replyOf(fetch(new URL(path, base), { method, headers, body })));
}

export async function rowsWritten(base: string, library: LibraryID): Promise<number> {
  const response = await fetch(new URL(`/__test/rows-written/${library}`, base), { method: "POST", signal: AbortSignal.timeout(reachTimeoutMs) });

  return Number(await response.text());
}

export async function setUsedBytes(base: string, library: LibraryID, usedBytes: number): Promise<void> {
  const response = await fetch(new URL(`/__test/used-bytes/${library}?bytes=${String(usedBytes)}`, base), { method: "POST", signal: AbortSignal.timeout(reachTimeoutMs) });

  if (response.status !== 204) {
    throw new Error(`the used bytes of ${library} could not be set`);
  }
}

export async function takeWakes(base: string, library: LibraryID): Promise<number> {
  const response = await fetch(new URL(`/__test/wakes/${library}`, base), { method: "POST", signal: AbortSignal.timeout(reachTimeoutMs) });

  return Number(await response.text());
}
