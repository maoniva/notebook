import { type LibraryID, revokedCloseCode } from "./Protocol/index.ts";

import { collectBlobs, nextCollection } from "./Blobs.ts";
import type { LibraryContext } from "./Context.ts";
import { libraryState } from "./Schema.ts";
import { attach, nextHelloDeadline, refuse, silentSockets } from "./Sockets.ts";

function nextAlarm(context: LibraryContext): number | null {
  const now = context.settings.now();
  const blobs = libraryState(context.sql).state === "none" ? null : nextCollection(context.sql, now, context.settings.blobGraceMs);
  const hello = nextHelloDeadline(context.sockets());
  const delays = [...(blobs === null ? [] : [blobs]), ...(hello === null ? [] : [hello - now])];

  return delays.length === 0 ? null : Date.now() + Math.max(0, Math.min(...delays));
}

export async function wake(context: LibraryContext): Promise<void> {
  const at = nextAlarm(context);

  if (at === null) {
    return;
  }

  const current = await context.storage.getAlarm();

  if (current === null || at < current) {
    await context.storage.setAlarm(at);
  }
}

export async function repair(context: LibraryContext): Promise<void> {
  if ((await context.storage.getAlarm()) === null) {
    await wake(context);
  }
}

export async function ring(sql: SqlStorage, sockets: readonly WebSocket[], now: number, contextFor: (library: LibraryID) => LibraryContext): Promise<void> {
  for (const socket of silentSockets(sockets, now)) {
    attach(socket, { deviceID: null, expiresAt: 0 });
    refuse(socket, { type: "unauthorized" }, revokedCloseCode);
  }

  const state = libraryState(sql);

  if (state.state === "none") {
    return;
  }

  const context = contextFor(state.state === "active" ? state.meta.libraryID : state.libraryID);

  await collectBlobs(context);

  const at = nextAlarm(context);

  if (at !== null) {
    await context.storage.setAlarm(at);
  }
}
