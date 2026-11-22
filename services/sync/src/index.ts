import {
  type Codec,
  isLibraryID,
  limits,
  linkClaimRequest,
  linkResultRequest,
  okReply,
  type OfferID,
  parseJson,
  parseRoute,
  ProtocolError,
} from "./Protocol/index.ts";

import { directoryShard, type Env, libraryHeader } from "./Env.ts";
import { badRequest, jsonReply, notFound, readText, Refusal, refusalReply, withCors } from "./Http.ts";

export { Directory } from "./Directory.ts";

export { Library } from "./Library.ts";

function forward(env: Env, library: string, request: Request, body: string | null): Promise<Response> {
  const headers = new Headers(request.headers);

  headers.set(libraryHeader, library);

  const forwarded = body === null ? new Request(request, { headers }) : new Request(request.url, { method: request.method, headers, body });

  return env.LIBRARIES.getByName(library).fetch(forwarded);
}

async function forwardByOffer<T extends { readonly offerID: OfferID }>(env: Env, request: Request, codec: Codec<T>): Promise<Response> {
  const body = await readText(request, limits.requestBodyBytes);
  const { offerID } = parseJson(codec, body);
  const library = await env.DIRECTORY.getByName(directoryShard(offerID)).lookup(offerID);

  return library === null || !isLibraryID(library) ? refusalReply(notFound) : forward(env, library, request, body);
}

async function handle(request: Request, env: Env): Promise<Response> {
  if (request.method === "OPTIONS") {
    return new Response(null, { status: 204 });
  }

  const route = parseRoute(request.method, new URL(request.url).pathname);

  if (route === null) {
    return refusalReply(notFound);
  }

  try {
    if (route.kind === "health") {
      return jsonReply(okReply, { ok: true });
    }

    if (route.kind === "claimLink" || route.kind === "linkResult") {
      return await (route.kind === "claimLink" ? forwardByOffer(env, request, linkClaimRequest) : forwardByOffer(env, request, linkResultRequest));
    }

    return await forward(env, route.libraryID, request, null);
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
  async fetch(request, env): Promise<Response> {
    return withCors(await handle(request, env));
  },
} satisfies ExportedHandler<Env>;
