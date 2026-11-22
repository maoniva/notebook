import { isLibraryID, type LibraryID } from "./Identifiers.ts";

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
  | "recoveryCounter"
  | "recover"
  | "socket";

export type Route =
  | { readonly kind: "health" }
  | { readonly kind: LibraryAction; readonly libraryID: LibraryID };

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

export function parseRoute(method: string, pathname: string): Route | null {
  if (method === "GET" && pathname === "/health") {
    return { kind: "health" };
  }

  const match = /^\/lib\/([^/]+)(?:\/(.+))?$/u.exec(pathname);
  const library = match?.[1] ?? "";

  if (match === null || !isLibraryID(library)) {
    return null;
  }

  const rest = match[2] ?? "";
  const action = libraryAction(method, rest);

  return action === null ? null : { kind: action, libraryID: library };
}
