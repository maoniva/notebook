import ordinary, { Library as OrdinaryLibrary } from "../../src/index.ts";
import type { Env } from "../../src/Env.ts";
import { attachmentOf } from "../../src/Sockets.ts";

import { armGate, freezeClock, gateReached, heldBody, now, releaseGate } from "./Hooks.ts";

const gateHeader = "x-notebook-test-gate";

const clearAlarmHeader = "x-notebook-test-clear-alarm";

const socketsHeader = "x-notebook-test-sockets";

const rowsWrittenHeader = "x-notebook-test-rows-written";

const usedBytesHeader = "x-notebook-test-used-bytes";

function countedCursors(sql: SqlStorage): SqlStorageCursor<Record<string, SqlStorageValue>>[] {
  const cursors: SqlStorageCursor<Record<string, SqlStorageValue>>[] = [];
  const exec = sql.exec.bind(sql);

  sql.exec = <T extends Record<string, SqlStorageValue>>(query: string, ...bindings: unknown[]): SqlStorageCursor<T> => {
    const cursor = exec<T>(query, ...bindings);

    cursors.push(cursor);

    return cursor;
  };

  return cursors;
}

export class Library extends OrdinaryLibrary {
  readonly #lastRequestCursors: SqlStorageCursor<Record<string, SqlStorageValue>>[];

  constructor(ctx: DurableObjectState, env: Env) {
    const cursors = countedCursors(ctx.storage.sql);

    super(ctx, env, now);
    this.#lastRequestCursors = cursors;
  }

  override async fetch(request: Request): Promise<Response> {
    if (request.headers.has(rowsWrittenHeader)) {
      return new Response(String(this.#lastRequestCursors.reduce((total, cursor) => total + cursor.rowsWritten, 0)));
    }

    const usedBytes = request.headers.get(usedBytesHeader);

    if (usedBytes !== null) {
      this.ctx.storage.sql.exec("UPDATE meta SET used_bytes = ?", Number(usedBytes));

      return new Response(null, { status: 204 });
    }

    if (request.headers.has(clearAlarmHeader)) {
      await this.ctx.storage.deleteAlarm();

      return new Response(null, { status: 204 });
    }

    if (request.headers.has(socketsHeader)) {
      return new Response(String(this.ctx.getWebSockets().filter((socket) => attachmentOf(socket).deviceID !== null).length));
    }

    this.#lastRequestCursors.length = 0;

    const id = request.headers.get(gateHeader);
    const body: ReadableStream<Uint8Array> | null = request.body;

    return super.fetch(id === null || body === null ? request : new Request(request.url, { method: request.method, headers: request.headers, body: heldBody(id, body) }));
  }
}

async function control(env: Env, action: string, id: string, query: URLSearchParams): Promise<Response> {
  switch (action) {
    case "rows-written": {
      return env.LIBRARIES.getByName(id).fetch(new Request("https://library/", { headers: { [rowsWrittenHeader]: "1" } }));
    }

    case "used-bytes": {
      return env.LIBRARIES.getByName(id).fetch(new Request("https://library/", { headers: { [usedBytesHeader]: query.get("bytes") ?? "0" } }));
    }

    case "clear-alarm": {
      return env.LIBRARIES.getByName(id).fetch(new Request("https://library/", { headers: { [clearAlarmHeader]: "1" } }));
    }

    case "sockets": {
      return env.LIBRARIES.getByName(id).fetch(new Request("https://library/", { headers: { [socketsHeader]: "1" } }));
    }

    case "clock": {
      freezeClock(id === "real" ? null : Number(id));

      return new Response(null, { status: 204 });
    }

    case "arm": {
      armGate(id);

      return new Response(null, { status: 204 });
    }

    case "reached": {
      return new Response(null, { status: (await gateReached(id)) ? 204 : 404 });
    }

    case "release": {
      return new Response(null, { status: releaseGate(id) ? 204 : 404 });
    }

    default: {
      return new Response(null, { status: 404 });
    }
  }
}

export default {
  fetch(request, env): Promise<Response> {
    const url = new URL(request.url);
    const [, prefix, action, id] = url.pathname.split("/");

    if (prefix === "__test" && action !== undefined && id !== undefined) {
      return control(env, action, id, url.searchParams);
    }

    return ordinary.fetch(request, env);
  },
} satisfies ExportedHandler<Env>;
