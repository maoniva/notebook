import {
  type ApproveRequest,
  type DeviceID,
  isDeviceID,
  isOfferID,
  type LinkClaimRequest,
  type LinkResultReply,
  type LinkResultRequest,
  limits,
  type OfferID,
  type OfferReply,
  type OfferRequest,
  type OfferStatusReply,
} from "./Protocol/index.ts";

import { admitDevice } from "./Devices.ts";
import { badRequest, notFound, type Refusal } from "./Http.ts";

interface OfferRow extends Record<string, SqlStorageValue> {
  readonly offer_id: string;
  readonly created_by: string;
  readonly expires_at: number;
  readonly claims: number;
  readonly state: string;
  readonly claim_device_id: string | null;
  readonly claim_sign_pub: ArrayBuffer | null;
  readonly claim_label: ArrayBuffer | null;
  readonly claim_ecdh_pub: ArrayBuffer | null;
  readonly claim_mac: ArrayBuffer | null;
  readonly approve_blob: ArrayBuffer | null;
  readonly approve_ecdh_pub: ArrayBuffer | null;
}

interface OfferIDRow extends Record<string, SqlStorageValue> {
  readonly offer_id: string;
}

export type ClaimOutcome = { readonly kind: "claimed"; readonly creator: DeviceID } | { readonly kind: "gone" };

const openOffersPerLibrary = 8;

function liveOffer(sql: SqlStorage, offer: OfferID, now: number): OfferRow | undefined {
  const row = sql.exec<OfferRow>("SELECT * FROM link_offers WHERE offer_id = ?", offer).toArray()[0];

  if (row !== undefined && row.expires_at <= now) {
    sql.exec("DELETE FROM link_offers WHERE offer_id = ?", offer);

    return undefined;
  }

  return row;
}

export function deleteOffer(sql: SqlStorage, offer: OfferID): void {
  sql.exec("DELETE FROM link_offers WHERE offer_id = ?", offer);
}

export function expireOffers(sql: SqlStorage, now: number): readonly OfferID[] {
  const expired = sql
    .exec<OfferIDRow>("SELECT offer_id FROM link_offers WHERE expires_at <= ?", now)
    .toArray()
    .map((row) => row.offer_id)
    .filter((offer) => isOfferID(offer));

  sql.exec("DELETE FROM link_offers WHERE expires_at <= ?", now);

  return expired;
}

export function allOffers(sql: SqlStorage): readonly OfferID[] {
  return sql
    .exec<OfferIDRow>("SELECT offer_id FROM link_offers")
    .toArray()
    .map((row) => row.offer_id)
    .filter((offer) => isOfferID(offer));
}

export function createOffer(sql: SqlStorage, device: DeviceID, request: OfferRequest, now: number): OfferReply | Refusal {
  const open = sql.exec<OfferIDRow>("SELECT offer_id FROM link_offers").toArray().length;

  if (open >= openOffersPerLibrary) {
    return badRequest(`a library holds at most ${String(openOffersPerLibrary)} offers`);
  }

  if (sql.exec<OfferIDRow>("SELECT offer_id FROM link_offers WHERE offer_id = ?", request.offerID).toArray().length > 0) {
    return badRequest("offerID is already in use");
  }

  const expiresAt = now + request.expiresInSeconds * 1000;

  sql.exec(
    "INSERT INTO link_offers (offer_id, created_by, created_at, expires_at, claims, state) VALUES (?, ?, ?, ?, 0, 'open')",
    request.offerID,
    device,
    now,
    expiresAt,
  );

  return { offerID: request.offerID, expiresAt };
}

export function claimOffer(sql: SqlStorage, request: LinkClaimRequest, now: number): ClaimOutcome {
  const offer = liveOffer(sql, request.offerID, now);

  if (offer === undefined || offer.state === "approved" || !isDeviceID(offer.created_by)) {
    return { kind: "gone" };
  }

  if (offer.claims >= limits.offerClaims) {
    deleteOffer(sql, request.offerID);

    return { kind: "gone" };
  }

  sql.exec(
    `UPDATE link_offers SET claims = claims + 1, state = 'claimed', claim_device_id = ?, claim_sign_pub = ?, claim_label = ?,
       claim_ecdh_pub = ?, claim_mac = ? WHERE offer_id = ?`,
    request.device.deviceID,
    request.device.signPub,
    request.device.label,
    request.ecdhPub,
    request.mac,
    request.offerID,
  );

  return { kind: "claimed", creator: offer.created_by };
}

export function offerStatus(sql: SqlStorage, device: DeviceID, offer: OfferID, now: number): OfferStatusReply | Refusal {
  const row = liveOffer(sql, offer, now);

  if (row?.created_by !== device) {
    return notFound;
  }

  const claimant = row.claim_device_id;

  if (row.state === "claimed" && claimant !== null && isDeviceID(claimant)) {
    return {
      state: "claimed",
      expiresAt: row.expires_at,
      device: { deviceID: claimant, signPub: new Uint8Array(row.claim_sign_pub ?? new ArrayBuffer(0)), label: new Uint8Array(row.claim_label ?? new ArrayBuffer(0)) },
      ecdhPub: new Uint8Array(row.claim_ecdh_pub ?? new ArrayBuffer(0)),
      mac: new Uint8Array(row.claim_mac ?? new ArrayBuffer(0)),
    };
  }

  return { state: row.state === "approved" ? "approved" : "open", expiresAt: row.expires_at };
}

export function approveOffer(sql: SqlStorage, device: DeviceID, request: ApproveRequest, now: number): true | Refusal {
  const row = liveOffer(sql, request.offerID, now);

  if (row?.created_by !== device || row.state !== "claimed" || row.claim_device_id !== request.deviceID || row.claim_sign_pub === null) {
    return notFound;
  }

  admitDevice(sql, { deviceID: request.deviceID, signPub: new Uint8Array(row.claim_sign_pub), label: request.label }, device, now);
  sql.exec(
    "UPDATE link_offers SET state = 'approved', approve_blob = ?, approve_ecdh_pub = ? WHERE offer_id = ?",
    request.blob,
    request.ecdhPub,
    request.offerID,
  );

  return true;
}

export function takeResult(sql: SqlStorage, request: LinkResultRequest, now: number): LinkResultReply | Refusal {
  const row = liveOffer(sql, request.offerID, now);

  if (row === undefined || row.claim_device_id !== request.deviceID) {
    return notFound;
  }

  if (row.state !== "approved" || row.approve_blob === null || row.approve_ecdh_pub === null) {
    return { state: "pending" };
  }

  deleteOffer(sql, request.offerID);

  return { state: "approved", ecdhPub: new Uint8Array(row.approve_ecdh_pub), blob: new Uint8Array(row.approve_blob) };
}

export function cancelOffer(sql: SqlStorage, device: DeviceID, offer: OfferID, now: number): boolean {
  const row = liveOffer(sql, offer, now);

  if (row?.created_by !== device) {
    return false;
  }

  deleteOffer(sql, offer);

  return true;
}
