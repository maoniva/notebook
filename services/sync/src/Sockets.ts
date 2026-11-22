import {
  clientFrame,
  type DeviceID,
  isDeviceID,
  parseJson,
  revokedCloseCode,
  type ServerFrame,
  serverFrame,
  stringifyJson,
} from "./Protocol/index.ts";

import { sessionFor, tokenHash } from "./Devices.ts";

export interface SocketAttachment {
  readonly deviceID: DeviceID | null;
  readonly expiresAt: number;
}

const pending: SocketAttachment = { deviceID: null, expiresAt: 0 };

function isDeviceIDValue(value: unknown): value is DeviceID {
  return Object(value) !== value && isDeviceID(String(value));
}

function isAttachment(value: unknown): value is SocketAttachment {
  return (
    value instanceof Object &&
    "deviceID" in value &&
    "expiresAt" in value &&
    Number.isSafeInteger(value.expiresAt) &&
    (value.deviceID === null || isDeviceIDValue(value.deviceID))
  );
}

export function attachmentOf(socket: WebSocket): SocketAttachment {
  const value: unknown = socket.deserializeAttachment();

  return isAttachment(value) ? value : pending;
}

export function attach(socket: WebSocket, attachment: SocketAttachment): void {
  socket.serializeAttachment(attachment);
}

export function send(socket: WebSocket, frame: ServerFrame): void {
  socket.send(stringifyJson(serverFrame, frame));
}

export function refuse(socket: WebSocket, frame: ServerFrame, code: number): void {
  send(socket, frame);
  socket.close(code, frame.type);
}

export function broadcast(
  sockets: readonly WebSocket[],
  frame: ServerFrame,
  now: number,
  include: (device: DeviceID) => boolean,
): void {
  for (const socket of sockets) {
    const { deviceID, expiresAt } = attachmentOf(socket);

    if (deviceID !== null && expiresAt <= now) {
      attach(socket, pending);
      refuse(socket, { type: "unauthorized" }, revokedCloseCode);
    } else if (deviceID !== null && include(deviceID)) {
      send(socket, frame);
    }
  }
}

function isOpen(socket: WebSocket): boolean {
  return socket.readyState === WebSocket.OPEN;
}

export function silentSockets(sockets: readonly WebSocket[], now: number): readonly WebSocket[] {
  return sockets.filter((socket) => {
    const { deviceID, expiresAt } = attachmentOf(socket);

    return deviceID === null && expiresAt > 0 && expiresAt <= now && isOpen(socket);
  });
}

export function nextHelloDeadline(sockets: readonly WebSocket[]): number | null {
  const deadlines = sockets.flatMap((socket) => {
    const { deviceID, expiresAt } = attachmentOf(socket);

    return deviceID === null && expiresAt > 0 && isOpen(socket) ? [expiresAt] : [];
  });

  return deadlines.length === 0 ? null : Math.min(...deadlines);
}

export function closeDevice(sockets: readonly WebSocket[], device: DeviceID): void {
  for (const socket of sockets) {
    if (attachmentOf(socket).deviceID === device) {
      attach(socket, pending);
      refuse(socket, { type: "revoked" }, revokedCloseCode);
    }
  }
}

export async function greet(socket: WebSocket, message: string, sql: SqlStorage, now: () => number): Promise<void> {
  let token: string;

  try {
    token = parseJson(clientFrame, message).token;
  } catch {
    refuse(socket, { type: "unauthorized" }, revokedCloseCode);

    return;
  }

  const hash = await tokenHash(token);

  if (!isOpen(socket)) {
    return;
  }

  const session = sessionFor(sql, hash, now());

  if (session === null) {
    refuse(socket, { type: "unauthorized" }, revokedCloseCode);

    return;
  }

  attach(socket, session);
  send(socket, { type: "ready", deviceID: session.deviceID });
}
