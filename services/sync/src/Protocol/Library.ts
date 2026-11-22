import { encodeBase64Url } from "./Base64Url.ts";
import { accepted, bytes, type Bytes, integer, list, nullable, ProtocolError, struct } from "./Codec.ts";
import { type DeviceID, deviceID, isDeviceID, type LibraryID, libraryID, type SessionToken, sessionToken } from "./Identifiers.ts";
import { limits } from "./Limits.ts";
import { generation } from "./Records.ts";

export interface DeviceRegistration {
  readonly deviceID: DeviceID;
  readonly label: Bytes;
  readonly signPub: Bytes;
}

export interface ClaimLibraryRequest {
  readonly device: DeviceRegistration;
  readonly verifier: Bytes;
}

export interface LibraryReply {
  readonly libraryID: LibraryID;
  readonly generation: number;
}

export interface ChallengeRequest {
  readonly deviceID: DeviceID;
}

export interface ChallengeReply {
  readonly nonce: Bytes;
  readonly expiresAt: number;
}

export interface SessionRequest {
  readonly deviceID: DeviceID;
  readonly nonce: Bytes;
  readonly signature: Bytes;
}

export interface SessionReply {
  readonly token: SessionToken;
  readonly expiresAt: number;
}

export interface PrepareReply {
  readonly libraryID: LibraryID;
  readonly generation: number;
  readonly deviceID: DeviceID;
}

export interface DeviceEntry {
  readonly deviceID: DeviceID;
  readonly label: Bytes;
  readonly addedAt: number;
  readonly addedBy: DeviceID | null;
  readonly lastSeenAt: number | null;
  readonly revokedAt: number | null;
}

export interface DevicesReply {
  readonly devices: readonly DeviceEntry[];
}

export interface OkReply {
  readonly ok: true;
}

export const signPublicKeyBytes = 91;

export const ecdhPublicKeyBytes = 65;

export const secretBytes = 32;

export const signatureBytes = 64;

export const timestamp = integer(0, Number.MAX_SAFE_INTEGER);

export const deviceLabel = bytes(1, limits.deviceLabelBytes);

export const deviceRegistration = struct<DeviceRegistration>({
  deviceID,
  label: deviceLabel,
  signPub: bytes(signPublicKeyBytes, signPublicKeyBytes),
});

export const claimLibraryRequest = struct<ClaimLibraryRequest>({ device: deviceRegistration, verifier: bytes(secretBytes, secretBytes) });

export const libraryReply = struct<LibraryReply>({ libraryID, generation });

export const challengeRequest = struct<ChallengeRequest>({ deviceID });

export const challengeReply = struct<ChallengeReply>({ nonce: bytes(secretBytes, secretBytes), expiresAt: timestamp });

export const sessionRequest = struct<SessionRequest>({
  deviceID,
  nonce: bytes(secretBytes, secretBytes),
  signature: bytes(signatureBytes, signatureBytes),
});

export const sessionReply = struct<SessionReply>({ token: sessionToken, expiresAt: timestamp });

export const prepareReply = struct<PrepareReply>({ libraryID, generation, deviceID });

const deviceEntry = struct<DeviceEntry>({
  deviceID,
  label: deviceLabel,
  addedAt: timestamp,
  addedBy: nullable(deviceID),
  lastSeenAt: nullable(timestamp),
  revokedAt: nullable(timestamp),
});

export const devicesReply = struct<DevicesReply>({ devices: list(deviceEntry, 1_000) });

export const okReply = struct<OkReply>({ ok: accepted });

const authContext = new TextEncoder().encode("notebook/auth/v1");

export function authMessage(library: LibraryID, nonce: Readonly<Uint8Array>): Bytes {
  const libraryBytes = new TextEncoder().encode(library);
  const message = new Uint8Array(authContext.length + libraryBytes.length + nonce.length);

  message.set(authContext, 0);
  message.set(libraryBytes, authContext.length);
  message.set(nonce, authContext.length + libraryBytes.length);

  return message;
}

export async function deviceIDFor(signPub: Bytes): Promise<DeviceID> {
  const id = encodeBase64Url(new Uint8Array(await crypto.subtle.digest("SHA-256", new Uint8Array(signPub))));

  if (!isDeviceID(id)) {
    throw new ProtocolError("SHA-256 did not produce 32 bytes");
  }

  return id;
}
