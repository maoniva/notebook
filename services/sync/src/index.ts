import { okReply, parseRoute, ProtocolError } from "./Protocol/index.ts";

import { type Env, libraryHeader } from "./Env.ts";
import { badRequest, jsonReply, notFound, Refusal, refusalReply } from "./Http.ts";

export { Library } from "./Library.ts";

function forward(env: Env, library: string, request: Request): Promise<Response> {
  const headers = new Headers(request.headers);

  headers.set(libraryHeader, library);

  return env.LIBRARIES.getByName(library).fetch(new Request(request, { headers }));
}

async function handle(request: Request, env: Env): Promise<Response> {
  const route = parseRoute(request.method, new URL(request.url).pathname);

  if (route === null) {
    return refusalReply(notFound);
  }

  try {
    if (route.kind === "health") {
      return jsonReply(okReply, { ok: true });
    }

    return await forward(env, route.libraryID, request);
  } catch (error) {
    if (error instanceof Refusal) {
      return refusalReply(error);
    }

    if (error instanceof ProtocolError) {
      return refusalReply(badRequest(error.message));
    }

    console.error(error);

    return refusalReply(new Refusal({ error: "internal" }));
  }
}

export default {
  fetch: handle,
} satisfies ExportedHandler<Env>;
