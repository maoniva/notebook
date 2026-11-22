import {
  type Bytes,
  type ChallengeReply,
  type ChallengeRequest,
  type DeviceEntry,
  type DeviceID,
  deviceIDFor,
  type DeviceRegistration,
  encodeBase64Url,
  isDeviceID,
  isSessionToken,
  limits,
  type SessionReply,
  type SessionRequest,
  type SessionToken,
} from "./Protocol/index.ts";

import { isSigningKey, randomBytes, sha256 } from "./Crypto.ts";
import { badRequest, Refusal, unauthorized } from "./Http.ts";

interface DeviceRow extends Record<string, SqlStorageValue> {
  readonly device_id: string;
  readonly sign_pub: ArrayBuffer;
  readonly label: ArrayBuffer;
  readonly added_at: number;
  readonly added_by: string | null;
  readonly last_seen_at: number | null;
  readonly revoked_at: number | null;
}

interface ChallengeRow extends Record<string, SqlStorageValue> {
  readonly device_id: string;
  readonly expires_at: number;
}

interface SessionRow extends Record<string, SqlStorageValue> {
  readonly device_id: string;
  readonly expires_at: number;
}

export interface Session {
  readonly deviceID: DeviceID;
  readonly expiresAt: number;
}

const outstandingChallenges = 8;

export async function checkRegistration(device: DeviceRegistration): Promise<void> {
  if (!(await isSigningKey(device.signPub))) {
    throw badRequest("signPub is not a P-256 public key");
  }

  if ((await deviceIDFor(device.signPub)) !== device.deviceID) {
    throw badRequest("deviceID is not the SHA-256 of signPub");
  }
}

function deviceRow(sql: SqlStorage, device: DeviceID): DeviceRow | undefined {
  return sql.exec<DeviceRow>("SELECT * FROM devices WHERE device_id = ?", device).toArray()[0];
}

export function admitDevice(sql: SqlStorage, device: DeviceRegistration, addedBy: DeviceID | null, now: number): void {
  sql.exec(
    `INSERT INTO devices (device_id, sign_pub, label, added_at, added_by, last_seen_at, revoked_at) VALUES (?, ?, ?, ?, ?, NULL, NULL)
     ON CONFLICT (device_id) DO UPDATE SET sign_pub = excluded.sign_pub, label = excluded.label, added_at = excluded.added_at,
       added_by = excluded.added_by, last_seen_at = NULL, revoked_at = NULL`,
    device.deviceID,
    device.signPub,
    device.label,
    now,
    addedBy,
  );
}

export function isFounder(sql: SqlStorage, device: DeviceRegistration): boolean {
  const row = deviceRow(sql, device.deviceID);

  return row?.added_by === null && row.revoked_at === null;
}

export function issueChallenge(sql: SqlStorage, request: ChallengeRequest, now: number): ChallengeReply {
  const nonce = randomBytes(32);
  const expiresAt = now + limits.challengeSeconds * 1000;

  sql.exec("DELETE FROM challenges WHERE expires_at <= ?", now);
  sql.exec(
    "DELETE FROM challenges WHERE device_id = ? AND nonce NOT IN (SELECT nonce FROM challenges WHERE device_id = ? ORDER BY expires_at DESC LIMIT ?)",
    request.deviceID,
    request.deviceID,
    outstandingChallenges - 1,
  );
  sql.exec("INSERT INTO challenges (nonce, device_id, expires_at) VALUES (?, ?, ?)", nonce, request.deviceID, expiresAt);

  return { nonce, expiresAt };
}

export function takeChallenge(sql: SqlStorage, request: SessionRequest, now: number): Uint8Array | Refusal {
  const challenge = sql.exec<ChallengeRow>("SELECT device_id, expires_at FROM challenges WHERE nonce = ?", request.nonce).toArray()[0];

  sql.exec("DELETE FROM challenges WHERE nonce = ?", request.nonce);

  if (challenge === undefined || challenge.device_id !== request.deviceID || challenge.expires_at <= now) {
    return unauthorized;
  }

  const device = deviceRow(sql, request.deviceID);

  return device === undefined ? new Refusal({ error: "notLinked" }) : new Uint8Array(device.sign_pub);
}

export interface NewSession {
  readonly token: SessionToken;
  readonly tokenHash: Uint8Array;
}

export async function newSession(): Promise<NewSession> {
  const token = encodeBase64Url(randomBytes(32));

  if (!isSessionToken(token)) {
    throw new RangeError("session token");
  }

  return { token, tokenHash: await tokenHash(token) };
}

export function openSession(sql: SqlStorage, device: DeviceID, session: NewSession, now: number): SessionReply | Refusal {
  if (deviceRow(sql, device)?.revoked_at !== null) {
    return new Refusal({ error: "deviceRevoked" });
  }

  const expiresAt = now + limits.sessionSeconds * 1000;

  sql.exec("DELETE FROM sessions WHERE expires_at <= ?", now);
  sql.exec("INSERT INTO sessions (token_hash, device_id, expires_at) VALUES (?, ?, ?)", session.tokenHash, device, expiresAt);
  sql.exec("UPDATE devices SET last_seen_at = ? WHERE device_id = ?", now, device);

  return { token: session.token, expiresAt };
}

export function tokenHash(token: string): Promise<Uint8Array> {
  return sha256(new TextEncoder().encode(token));
}

export function sessionFor(sql: SqlStorage, hash: Bytes, now: number): Session | null {
  const row = sql
    .exec<SessionRow>(
      `SELECT sessions.device_id AS device_id, sessions.expires_at AS expires_at FROM sessions
       JOIN devices ON devices.device_id = sessions.device_id
       WHERE sessions.token_hash = ? AND sessions.expires_at > ? AND devices.revoked_at IS NULL`,
      hash,
      now,
    )
    .toArray()[0];

  return row !== undefined && isDeviceID(row.device_id) ? { deviceID: row.device_id, expiresAt: row.expires_at } : null;
}

export function touchDevice(sql: SqlStorage, device: DeviceID, now: number): void {
  sql.exec("UPDATE devices SET last_seen_at = ? WHERE device_id = ?", now, device);
}

export function listDevices(sql: SqlStorage): readonly DeviceEntry[] {
  return sql
    .exec<DeviceRow>("SELECT * FROM devices ORDER BY added_at, device_id")
    .toArray()
    .flatMap((row) => {
      const addedBy = row.added_by;

      if (!isDeviceID(row.device_id) || (addedBy !== null && !isDeviceID(addedBy))) {
        return [];
      }

      return [
        {
          deviceID: row.device_id,
          label: new Uint8Array(row.label),
          addedAt: row.added_at,
          addedBy,
          lastSeenAt: row.last_seen_at,
          revokedAt: row.revoked_at,
        },
      ];
    });
}

export function revokeDevice(sql: SqlStorage, device: DeviceID, now: number): boolean {
  const row = deviceRow(sql, device);

  if (row === undefined || row.revoked_at !== null) {
    return false;
  }

  sql.exec("UPDATE devices SET revoked_at = ? WHERE device_id = ?", now, device);
  sql.exec("DELETE FROM sessions WHERE device_id = ?", device);
  sql.exec("DELETE FROM challenges WHERE device_id = ?", device);

  return true;
}
