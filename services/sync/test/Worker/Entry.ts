import ordinary, { Directory, Library as OrdinaryLibrary } from "../../src/index.ts";
import type { Env } from "../../src/Env.ts";
import { attachmentOf } from "../../src/Sockets.ts";

import { HeldBucket } from "./HeldBucket.ts";
import { armGate, freezeClock, gateReached, heldBody, now, releaseGate } from "./Hooks.ts";

export { Directory };

const gateHeader = "x-notebook-test-gate";

const clearAlarmHeader = "x-notebook-test-clear-alarm";

const socketsHeader = "x-notebook-test-sockets";

export class Library extends OrdinaryLibrary {
  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, { ...env, BLOBS: new HeldBucket(env.BLOBS) }, now);
  }

  override async fetch(request: Request): Promise<Response> {
    if (request.headers.has(clearAlarmHeader)) {
      await this.ctx.storage.deleteAlarm();

      return new Response(null, { status: 204 });
    }

    if (request.headers.has(socketsHeader)) {
      return new Response(String(this.ctx.getWebSockets().filter((socket) => attachmentOf(socket).deviceID !== null).length));
    }

    const id = request.headers.get(gateHeader);
    const body: ReadableStream<Uint8Array> | null = request.body;

    return super.fetch(id === null || body === null ? request : new Request(request.url, { method: request.method, headers: request.headers, body: heldBody(id, body) }));
  }
}

async function control(env: Env, action: string, id: string): Promise<Response> {
  switch (action) {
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
    const [, prefix, action, id] = new URL(request.url).pathname.split("/");

    if (prefix === "__test" && action !== undefined && id !== undefined) {
      return control(env, action, id);
    }

    return ordinary.fetch(request, env);
  },
} satisfies ExportedHandler<Env>;
