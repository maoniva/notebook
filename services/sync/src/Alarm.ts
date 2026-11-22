import { unauthorizedCloseCode } from "./Protocol/index.ts";

import type { LibraryContext } from "./Context.ts";
import { attach, nextHelloDeadline, refuse, silentSockets } from "./Sockets.ts";

function nextAlarm(sockets: readonly WebSocket[], now: number): number | null {
  const hello = nextHelloDeadline(sockets);

  return hello === null ? null : Date.now() + Math.max(0, hello - now);
}

export async function wake(context: LibraryContext): Promise<void> {
  const at = nextAlarm(context.sockets(), context.settings.now());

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

export async function ring(storage: DurableObjectStorage, sockets: readonly WebSocket[], now: number): Promise<void> {
  for (const socket of silentSockets(sockets, now)) {
    attach(socket, { deviceID: null, expiresAt: 0 });
    refuse(socket, { type: "unauthorized" }, unauthorizedCloseCode);
  }

  const at = nextAlarm(sockets, now);

  if (at !== null) {
    await storage.setAlarm(at);
  }
}
