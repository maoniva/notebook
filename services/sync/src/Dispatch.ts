import {
  activeMeta,
  isAccessRoute,
  isClaimRoute,
  isDeviceRoute,
  isOfferRoute,
  isRecordRoute,
  type LibraryContext,
  type LibraryRoute,
  type Signed,
} from "./Context.ts";
import { accessRoute, claimLibrary, deviceRoute } from "./DeviceRoutes.ts";
import { sessionFor, tokenHash } from "./Devices.ts";
import { notFound, Refusal, refusalReply, unauthorized } from "./Http.ts";
import { claimRoute, offerRoute } from "./OfferRoutes.ts";
import { recordRoute } from "./RecordRoutes.ts";
import type { Throttle } from "./Throttle.ts";

export interface Handlers {
  readonly throttle: Throttle;
  readonly socket: (request: Request) => Promise<Response>;
}

async function signedRequest(context: LibraryContext, request: Request, throttle: Throttle): Promise<Signed> {
  const token = /^Bearer ([A-Za-z0-9_-]{43})$/u.exec(request.headers.get("authorization") ?? "")?.[1];
  const hash = token === undefined ? null : await tokenHash(token);
  const meta = activeMeta(context.sql);
  const now = context.settings.now();

  if (meta === null) {
    throw notFound;
  }

  const session = hash === null ? null : sessionFor(context.sql, hash, now);

  if (session === null || hash === null) {
    throw unauthorized;
  }

  const retryAfter = throttle.retryAfter(session.deviceID, now);

  if (retryAfter !== null) {
    throw new Refusal({ error: "retry", retryAfter });
  }

  return { meta, device: session.deviceID, credential: { device: session.deviceID, tokenHash: hash } };
}

export async function dispatch(context: LibraryContext, route: LibraryRoute, request: Request, handlers: Handlers): Promise<Response> {
  if (route.kind === "claimLibrary") {
    return claimLibrary(context, request);
  }

  if (activeMeta(context.sql) === null) {
    return refusalReply(notFound);
  }

  if (route.kind === "socket") {
    return handlers.socket(request);
  }

  if (isAccessRoute(route)) {
    return accessRoute(context, route, request);
  }

  if (isClaimRoute(route)) {
    return claimRoute(context, route, request);
  }

  const signed = await signedRequest(context, request, handlers.throttle);

  if (isRecordRoute(route)) {
    return recordRoute(context, route, signed, request);
  }

  if (isOfferRoute(route)) {
    return offerRoute(context, route, signed, request);
  }

  return isDeviceRoute(route) ? deviceRoute(context, route, signed) : refusalReply(notFound);
}
