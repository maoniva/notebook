import { bytes, type Bytes, type Codec, integer, literal, ProtocolError, struct, tagAt } from "./Codec.ts";
import { type DeviceID, deviceID, type OfferID, offerID } from "./Identifiers.ts";
import { type DeviceRegistration, deviceLabel, deviceRegistration, ecdhPublicKeyBytes, secretBytes, timestamp } from "./Library.ts";
import { limits } from "./Limits.ts";

export interface OfferRequest {
  readonly offerID: OfferID;
  readonly expiresInSeconds: number;
}

export interface OfferReply {
  readonly offerID: OfferID;
  readonly expiresAt: number;
}

export interface LinkClaimRequest {
  readonly offerID: OfferID;
  readonly device: DeviceRegistration;
  readonly ecdhPub: Bytes;
  readonly mac: Bytes;
}

export interface OpenOffer {
  readonly state: "open";
  readonly expiresAt: number;
}

export interface ClaimedOffer {
  readonly state: "claimed";
  readonly expiresAt: number;
  readonly device: DeviceRegistration;
  readonly ecdhPub: Bytes;
  readonly mac: Bytes;
}

export interface ApprovedOffer {
  readonly state: "approved";
  readonly expiresAt: number;
}

export type OfferStatusReply = OpenOffer | ClaimedOffer | ApprovedOffer;

export interface ApproveRequest {
  readonly offerID: OfferID;
  readonly deviceID: DeviceID;
  readonly label: Bytes;
  readonly ecdhPub: Bytes;
  readonly blob: Bytes;
}

export interface LinkResultRequest {
  readonly offerID: OfferID;
  readonly deviceID: DeviceID;
}

export interface PendingLink {
  readonly state: "pending";
}

export interface ApprovedLink {
  readonly state: "approved";
  readonly ecdhPub: Bytes;
  readonly blob: Bytes;
}

export type LinkResultReply = PendingLink | ApprovedLink;

const ecdhPub = bytes(ecdhPublicKeyBytes, ecdhPublicKeyBytes);

const mac = bytes(secretBytes, secretBytes);

export const offerRequest = struct<OfferRequest>({ offerID, expiresInSeconds: integer(1, limits.offerSeconds) });

export const offerReply = struct<OfferReply>({ offerID, expiresAt: timestamp });

export const linkClaimRequest = struct<LinkClaimRequest>({ offerID, device: deviceRegistration, ecdhPub, mac });

const openOffer = struct<OpenOffer>({ state: literal("open"), expiresAt: timestamp });

const claimedOffer = struct<ClaimedOffer>({ state: literal("claimed"), expiresAt: timestamp, device: deviceRegistration, ecdhPub, mac });

const approvedOffer = struct<ApprovedOffer>({ state: literal("approved"), expiresAt: timestamp });

export const offerStatusReply: Codec<OfferStatusReply> = {
  decode(value, path) {
    switch (tagAt(value, "state", path)) {
      case "open": {
        return openOffer.decode(value, path);
      }

      case "claimed": {
        return claimedOffer.decode(value, path);
      }

      case "approved": {
        return approvedOffer.decode(value, path);
      }

      default: {
        throw new ProtocolError(`${path}.state is unknown`);
      }
    }
  },
  encode(value) {
    if (value.state === "open") {
      return openOffer.encode(value);
    }

    if (value.state === "claimed") {
      return claimedOffer.encode(value);
    }

    return approvedOffer.encode(value);
  },
};

export const approveRequest = struct<ApproveRequest>({
  offerID,
  deviceID,
  label: deviceLabel,
  ecdhPub,
  blob: bytes(1, limits.linkBlobBytes),
});

export const linkResultRequest = struct<LinkResultRequest>({ offerID, deviceID });

const pendingLink = struct<PendingLink>({ state: literal("pending") });

const approvedLink = struct<ApprovedLink>({ state: literal("approved"), ecdhPub, blob: bytes(1, limits.linkBlobBytes) });

export const linkResultReply: Codec<LinkResultReply> = {
  decode(value, path) {
    switch (tagAt(value, "state", path)) {
      case "pending": {
        return pendingLink.decode(value, path);
      }

      case "approved": {
        return approvedLink.decode(value, path);
      }

      default: {
        throw new ProtocolError(`${path}.state is unknown`);
      }
    }
  },
  encode: (value) => (value.state === "pending" ? pendingLink.encode(value) : approvedLink.encode(value)),
};
