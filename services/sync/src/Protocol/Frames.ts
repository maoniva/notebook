import { type Codec, literal, ProtocolError, struct, tagAt } from "./Codec.ts";
import { type DeviceID, deviceID, type OfferID, offerID, type SessionToken, sessionToken } from "./Identifiers.ts";
import { type Cursor, cursor } from "./Records.ts";

export interface HelloFrame {
  readonly type: "hello";
  readonly token: SessionToken;
}

export type ClientFrame = HelloFrame;

export interface ReadyFrame {
  readonly type: "ready";
  readonly deviceID: DeviceID;
}

export interface ChangesAvailableFrame {
  readonly type: "changesAvailable";
  readonly cursor: Cursor;
}

export interface LinkClaimedFrame {
  readonly type: "linkClaimed";
  readonly offerID: OfferID;
}

export interface RevokedFrame {
  readonly type: "revoked";
}

export interface LibraryDeletedFrame {
  readonly type: "libraryDeleted";
}

export interface UnauthorizedFrame {
  readonly type: "unauthorized";
}

export type ServerFrame = ReadyFrame | ChangesAvailableFrame | LinkClaimedFrame | RevokedFrame | LibraryDeletedFrame | UnauthorizedFrame;

export const pingFrame = '{"type":"ping"}';

export const pongFrame = '{"type":"pong"}';

export const revokedCloseCode = 4401;

export const deletedCloseCode = 4404;

export const clientFrame: Codec<ClientFrame> = struct<HelloFrame>({ type: literal("hello"), token: sessionToken });

const readyFrame = struct<ReadyFrame>({ type: literal("ready"), deviceID });

const changesAvailableFrame = struct<ChangesAvailableFrame>({ type: literal("changesAvailable"), cursor });

const linkClaimedFrame = struct<LinkClaimedFrame>({ type: literal("linkClaimed"), offerID });

const revokedFrame = struct<RevokedFrame>({ type: literal("revoked") });

const libraryDeletedFrame = struct<LibraryDeletedFrame>({ type: literal("libraryDeleted") });

const unauthorizedFrame = struct<UnauthorizedFrame>({ type: literal("unauthorized") });

export const serverFrame: Codec<ServerFrame> = {
  decode(value, path) {
    switch (tagAt(value, "type", path)) {
      case "ready": {
        return readyFrame.decode(value, path);
      }

      case "changesAvailable": {
        return changesAvailableFrame.decode(value, path);
      }

      case "linkClaimed": {
        return linkClaimedFrame.decode(value, path);
      }

      case "revoked": {
        return revokedFrame.decode(value, path);
      }

      case "libraryDeleted": {
        return libraryDeletedFrame.decode(value, path);
      }

      case "unauthorized": {
        return unauthorizedFrame.decode(value, path);
      }

      default: {
        throw new ProtocolError(`${path}.type is unknown`);
      }
    }
  },
  encode(value) {
    if (value.type === "ready") {
      return readyFrame.encode(value);
    }

    if (value.type === "changesAvailable") {
      return changesAvailableFrame.encode(value);
    }

    if (value.type === "linkClaimed") {
      return linkClaimedFrame.encode(value);
    }

    if (value.type === "revoked") {
      return revokedFrame.encode(value);
    }

    if (value.type === "libraryDeleted") {
      return libraryDeletedFrame.encode(value);
    }

    return unauthorizedFrame.encode(value);
  },
};
