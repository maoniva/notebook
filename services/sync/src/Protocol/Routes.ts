import {
  type BlobKey,
  type DeviceID,
  isBlobKey,
  isDeviceID,
  isLibraryID,
  isOfferID,
  type LibraryID,
  type OfferID,
} from "./Identifiers.ts";

export type Method = "GET" | "POST" | "PUT" | "DELETE";

export type LibraryAction =
  | "claimLibrary"
  | "deleteLibrary"
  | "prepare"
  | "challenge"
  | "session"
  | "pull"
  | "fetchRecords"
  | "push"
  | "reset"
  | "devices"
  | "createOffer"
  | "approveLink"
  | "recoveryCounter"
  | "recover"
  | "socket";

export type Route =
  | { readonly kind: "health" }
  | { readonly kind: "claimLink" }
  | { readonly kind: "linkResult" }
  | { readonly kind: LibraryAction; readonly libraryID: LibraryID }
  | { readonly kind: "revokeDevice"; readonly libraryID: LibraryID; readonly deviceID: DeviceID }
  | { readonly kind: "offerStatus" | "cancelOffer"; readonly libraryID: LibraryID; readonly offerID: OfferID }
  | { readonly kind: "putBlob" | "getBlob"; readonly libraryID: LibraryID; readonly key: BlobKey };

export interface Endpoint {
  readonly method: Method;
  readonly path: string;
}

const libraryEndpoints: Readonly<Record<LibraryAction, readonly [Method, string]>> = {
  claimLibrary: ["POST", "claim"],
  deleteLibrary: ["DELETE", ""],
  prepare: ["GET", "prepare"],
  challenge: ["POST", "auth/challenge"],
  session: ["POST", "auth/session"],
  pull: ["POST", "pull"],
  fetchRecords: ["POST", "records"],
  push: ["POST", "push"],
  reset: ["POST", "reset"],
  devices: ["GET", "devices"],
  createOffer: ["POST", "link/offer"],
  approveLink: ["POST", "link/approve"],
  recoveryCounter: ["GET", "recovery"],
  recover: ["POST", "recover"],
  socket: ["GET", "socket"],
};

function libraryPath(library: LibraryID, rest: string): string {
  return rest === "" ? `/lib/${library}` : `/lib/${library}/${rest}`;
}

export function endpoint(route: Route): Endpoint {
  if (route.kind === "health") {
    return { method: "GET", path: "/health" };
  }

  if (route.kind === "claimLink" || route.kind === "linkResult") {
    return { method: "POST", path: route.kind === "claimLink" ? "/link/claim" : "/link/result" };
  }

  if (route.kind === "revokeDevice") {
    return { method: "DELETE", path: libraryPath(route.libraryID, `devices/${route.deviceID}`) };
  }

  if (route.kind === "offerStatus" || route.kind === "cancelOffer") {
    return { method: route.kind === "offerStatus" ? "GET" : "DELETE", path: libraryPath(route.libraryID, `link/offer/${route.offerID}`) };
  }

  if (route.kind === "putBlob" || route.kind === "getBlob") {
    return { method: route.kind === "putBlob" ? "PUT" : "GET", path: libraryPath(route.libraryID, `blob/${route.key}`) };
  }

  const [method, rest] = libraryEndpoints[route.kind];

  return { method, path: libraryPath(route.libraryID, rest) };
}

function libraryAction(method: string, rest: string): LibraryAction | null {
  for (const [action, [actionMethod, actionRest]] of Object.entries(libraryEndpoints)) {
    if (actionMethod === method && actionRest === rest && isLibraryAction(action)) {
      return action;
    }
  }

  return null;
}

function isLibraryAction(value: string): value is LibraryAction {
  return Object.hasOwn(libraryEndpoints, value);
}

function itemRoute(library: LibraryID, method: string, collection: string, item: string): Route | null {
  if (collection === "devices" && method === "DELETE" && isDeviceID(item)) {
    return { kind: "revokeDevice", libraryID: library, deviceID: item };
  }

  if (collection === "link/offer" && (method === "GET" || method === "DELETE") && isOfferID(item)) {
    return { kind: method === "GET" ? "offerStatus" : "cancelOffer", libraryID: library, offerID: item };
  }

  if (collection === "blob" && (method === "PUT" || method === "GET") && isBlobKey(item)) {
    return { kind: method === "PUT" ? "putBlob" : "getBlob", libraryID: library, key: item };
  }

  return null;
}

export function parseRoute(method: string, pathname: string): Route | null {
  if (method === "GET" && pathname === "/health") {
    return { kind: "health" };
  }

  if (method === "POST" && pathname === "/link/claim") {
    return { kind: "claimLink" };
  }

  if (method === "POST" && pathname === "/link/result") {
    return { kind: "linkResult" };
  }

  const match = /^\/lib\/([^/]+)(?:\/(.+))?$/u.exec(pathname);
  const library = match?.[1] ?? "";

  if (match === null || !isLibraryID(library)) {
    return null;
  }

  const rest = match[2] ?? "";
  const action = libraryAction(method, rest);

  if (action !== null) {
    return { kind: action, libraryID: library };
  }

  const split = rest.lastIndexOf("/");

  return split < 0 ? null : itemRoute(library, method, rest.slice(0, split), rest.slice(split + 1));
}
