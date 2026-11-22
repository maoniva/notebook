import { isLibraryID, type LibraryID, parseRoute, pingFrame, pongFrame, ProtocolError } from "./Protocol/index.ts";
import { DurableObject } from "cloudflare:workers";

import { repair, ring, wake } from "./Alarm.ts";
import type { LibraryContext } from "./Context.ts";
import { dispatch } from "./Dispatch.ts";
import { type Env, libraryHeader, type Settings, settingsOf } from "./Env.ts";
import { badRequest, notFound, Refusal, refusalReply } from "./Http.ts";
import { attach, attachmentOf, greet } from "./Sockets.ts";
import { Throttle } from "./Throttle.ts";

export class Library extends DurableObject<Env> {
  readonly #settings: Settings;
  readonly #throttle: Throttle;

  constructor(ctx: DurableObjectState, env: Env, now: () => number = Date.now) {
    super(ctx, env);
    this.#settings = settingsOf(env, now);
    this.#throttle = new Throttle(this.#settings.rateLimitRequests, this.#settings.rateLimitWindowMs);
    ctx.setWebSocketAutoResponse(new WebSocketRequestResponsePair(pingFrame, pongFrame));
  }

  override async fetch(request: Request): Promise<Response> {
    const library = request.headers.get(libraryHeader) ?? "";
    const route = parseRoute(request.method, new URL(request.url).pathname);

    if (!isLibraryID(library) || route === null || route.kind === "health") {
      return refusalReply(notFound);
    }

    const context = this.#context(library);

    await repair(context);

    try {
      return await dispatch(context, route, request, { throttle: this.#throttle, socket: (upgrade) => this.#socket(context, upgrade) });
    } catch (error) {
      if (error instanceof Refusal) {
        return refusalReply(error);
      }

      if (error instanceof ProtocolError) {
        return refusalReply(badRequest(error.message));
      }

      throw error;
    }
  }

  override async alarm(): Promise<void> {
    await ring(this.ctx.storage.sql, this.ctx.getWebSockets(), this.#settings.now(), (library) => this.#context(library));
  }

  #context(library: LibraryID): LibraryContext {
    const context: LibraryContext = {
      sql: this.ctx.storage.sql,
      storage: this.ctx.storage,
      env: this.env,
      settings: this.#settings,
      library,
      sockets: () => this.ctx.getWebSockets(),
      wake: () => wake(context),
    };

    return context;
  }

  async #socket(context: LibraryContext, request: Request): Promise<Response> {
    if (request.headers.get("upgrade")?.toLowerCase() !== "websocket") {
      return refusalReply(badRequest("expected a WebSocket upgrade"));
    }

    const pair = new WebSocketPair();

    this.ctx.acceptWebSocket(pair[1]);
    attach(pair[1], { deviceID: null, expiresAt: this.#settings.now() + this.#settings.helloTimeoutMs });
    await context.wake();

    return new Response(null, { status: 101, webSocket: pair[0] });
  }

  override async webSocketMessage(socket: WebSocket, message: string | ArrayBuffer): Promise<void> {
    if (message instanceof ArrayBuffer || attachmentOf(socket).deviceID !== null) {
      return;
    }

    await greet(socket, message, this.ctx.storage.sql, this.#settings.now);
  }

  override webSocketClose(socket: WebSocket): void {
    socket.close();
  }
}
