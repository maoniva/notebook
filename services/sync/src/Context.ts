import { type Bytes, type Codec, type DeviceID, type LibraryID, limits, type Route } from "./Protocol/index.ts";

import { sessionFor } from "./Devices.ts";
import type { Env, Settings } from "./Env.ts";
import { notFound, readJson, unauthorized } from "./Http.ts";
import { libraryState, type Meta } from "./Schema.ts";

export type LibraryRoute = Exclude<Route, { readonly kind: "health" }>;

type Group<K extends LibraryRoute["kind"]> = LibraryRoute & { readonly kind: K };

export type RecordRoute = Group<"prepare" | "pull" | "fetchRecords" | "push" | "reset" | "putBlob" | "getBlob">;

export type DeviceRoute = Group<"devices" | "revokeDevice" | "deleteLibrary">;

export type OfferRoute = Group<"createOffer" | "offerStatus" | "cancelOffer" | "approveLink">;

export type AccessRoute = Group<"challenge" | "session" | "recoveryCounter" | "recover">;

export type ClaimRoute = Group<"claimLink" | "linkResult">;

export interface LibraryContext {
  readonly sql: SqlStorage;
  readonly storage: DurableObjectStorage;
  readonly env: Env;
  readonly settings: Settings;
  readonly library: LibraryID;
  readonly sockets: () => WebSocket[];
  readonly wake: () => Promise<void>;
}

export interface Credential {
  readonly device: DeviceID;
  readonly tokenHash: Bytes;
}

export interface Signed {
  readonly meta: Meta;
  readonly device: DeviceID;
  readonly credential: Credential;
}

function isGroup<K extends LibraryRoute["kind"]>(route: LibraryRoute, kinds: readonly K[]): route is Group<K> {
  return kinds.some((kind) => kind === route.kind);
}

export function isRecordRoute(route: LibraryRoute): route is RecordRoute {
  return isGroup(route, ["prepare", "pull", "fetchRecords", "push", "reset", "putBlob", "getBlob"]);
}

export function isDeviceRoute(route: LibraryRoute): route is DeviceRoute {
  return isGroup(route, ["devices", "revokeDevice", "deleteLibrary"]);
}

export function isOfferRoute(route: LibraryRoute): route is OfferRoute {
  return isGroup(route, ["createOffer", "offerStatus", "cancelOffer", "approveLink"]);
}

export function isAccessRoute(route: LibraryRoute): route is AccessRoute {
  return isGroup(route, ["challenge", "session", "recoveryCounter", "recover"]);
}

export function isClaimRoute(route: LibraryRoute): route is ClaimRoute {
  return isGroup(route, ["claimLink", "linkResult"]);
}

export function requestBody<T>(request: Request, codec: Codec<T>): Promise<T> {
  return readJson(request, codec, limits.requestBodyBytes);
}

export function activeMeta(sql: SqlStorage): Meta | null {
  const state = libraryState(sql);

  return state.state === "active" ? state.meta : null;
}

export function commit<T>(context: LibraryContext, credential: Credential | null, work: (meta: Meta, now: number) => T): T {
  return context.storage.transactionSync(() => {
    const now = context.settings.now();
    const meta = activeMeta(context.sql);

    if (meta === null) {
      throw notFound;
    }

    if (credential !== null && sessionFor(context.sql, credential.tokenHash, now)?.deviceID !== credential.device) {
      throw unauthorized;
    }

    return work(meta, now);
  });
}
