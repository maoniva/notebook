import { bytes, type Bytes, type Codec, flag, integer, list, literal, nullable, ProtocolError, struct, tagAt } from "./Codec.ts";
import { type BlobKey, blobKey, type RecordKind, recordKind, type RecordName, recordName, type Writer, writer } from "./Identifiers.ts";
import { limits } from "./Limits.ts";

export interface Cursor {
  readonly generation: number;
  readonly seq: number;
  readonly floor: number;
}

export interface BlobReference {
  readonly key: BlobKey;
  readonly bytes: number;
}

export interface RecordSave {
  readonly name: RecordName;
  readonly kind: RecordKind;
  readonly parent: Bytes | null;
  readonly writer: Writer;
  readonly expectedVersion: number | null;
  readonly payload: Bytes;
  readonly blob: BlobKey | null;
}

export interface RecordDeletion {
  readonly name: RecordName;
  readonly expectedVersion: number | null;
}

export interface PushRequest {
  readonly generation: number;
  readonly saves: readonly RecordSave[];
  readonly deletions: readonly RecordDeletion[];
}

export interface ServerRecord {
  readonly name: RecordName;
  readonly kind: RecordKind;
  readonly parent: Bytes | null;
  readonly writer: Writer;
  readonly version: number;
  readonly payload: Bytes;
  readonly blob: BlobReference | null;
}

export interface SavedResult {
  readonly status: "saved";
  readonly name: RecordName;
  readonly version: number;
}

export interface DeletedResult {
  readonly status: "deleted";
  readonly name: RecordName;
}

export interface ConflictResult {
  readonly status: "conflict";
  readonly name: RecordName;
  readonly server: ServerRecord;
}

export interface NotFoundResult {
  readonly status: "notFound";
  readonly name: RecordName;
}

export type FailureReason = "missingBlob";

export interface FailedResult {
  readonly status: "failed";
  readonly name: RecordName;
  readonly reason: FailureReason;
}

export type PushResult = SavedResult | DeletedResult | ConflictResult | NotFoundResult | FailedResult;

export interface PushReply {
  readonly results: readonly PushResult[];
}

export interface PullRequest {
  readonly cursor: Cursor;
}

export interface PullReply {
  readonly records: readonly ServerRecord[];
  readonly deletions: readonly RecordName[];
  readonly cursor: Cursor;
  readonly moreComing: boolean;
}

export interface FetchRequest {
  readonly generation: number;
  readonly names: readonly RecordName[];
}

export interface CurrentRecord {
  readonly status: "current";
  readonly record: ServerRecord;
}

export type FetchResult = CurrentRecord | DeletedResult | NotFoundResult;

export interface FetchReply {
  readonly results: readonly FetchResult[];
}

export const generation = integer(1, limits.generations);

export const version = integer(1, Number.MAX_SAFE_INTEGER);

export const cursor = struct<Cursor>({ generation, seq: integer(0, Number.MAX_SAFE_INTEGER), floor: integer(0, Number.MAX_SAFE_INTEGER) });

const parent = nullable(bytes(1, limits.parentBytes));

const payload = bytes(0, limits.inlinePayloadBytes);

export const blobReference = struct<BlobReference>({ key: blobKey, bytes: integer(0, limits.blobBytes) });

const recordSave = struct<RecordSave>({
  name: recordName,
  kind: recordKind,
  parent,
  writer,
  expectedVersion: nullable(version),
  payload,
  blob: nullable(blobKey),
});

const recordDeletion = struct<RecordDeletion>({ name: recordName, expectedVersion: nullable(version) });

const pushFields = struct<PushRequest>({
  generation,
  saves: list(recordSave, limits.batchRecords),
  deletions: list(recordDeletion, limits.batchRecords),
});

function checkedBatch(request: PushRequest, path: string): PushRequest {
  const names = [...request.saves.map((save) => save.name), ...request.deletions.map((deletion) => deletion.name)];

  if (names.length > limits.batchRecords) {
    throw new ProtocolError(`${path} has more than ${String(limits.batchRecords)} records`);
  }

  if (new Set(names).size !== names.length) {
    throw new ProtocolError(`${path} names a record twice`);
  }

  if (request.saves.reduce((total, save) => total + save.payload.length, 0) > limits.batchPayloadBytes) {
    throw new ProtocolError(`${path} has more than ${String(limits.batchPayloadBytes)} payload bytes`);
  }

  return request;
}

export const pushRequest: Codec<PushRequest> = {
  decode: (value, path) => checkedBatch(pushFields.decode(value, path), path),
  encode: (value) => pushFields.encode(value),
};

export const serverRecord = struct<ServerRecord>({
  name: recordName,
  kind: recordKind,
  parent,
  writer,
  version,
  payload,
  blob: nullable(blobReference),
});

const savedResult = struct<SavedResult>({ status: literal("saved"), name: recordName, version });

const deletedResult = struct<DeletedResult>({ status: literal("deleted"), name: recordName });

const conflictResult = struct<ConflictResult>({ status: literal("conflict"), name: recordName, server: serverRecord });

const notFoundResult = struct<NotFoundResult>({ status: literal("notFound"), name: recordName });

const failedResult = struct<FailedResult>({ status: literal("failed"), name: recordName, reason: literal("missingBlob") });

export const pushResult: Codec<PushResult> = {
  decode(value, path) {
    switch (tagAt(value, "status", path)) {
      case "saved": {
        return savedResult.decode(value, path);
      }

      case "deleted": {
        return deletedResult.decode(value, path);
      }

      case "conflict": {
        return conflictResult.decode(value, path);
      }

      case "notFound": {
        return notFoundResult.decode(value, path);
      }

      case "failed": {
        return failedResult.decode(value, path);
      }

      default: {
        throw new ProtocolError(`${path}.status is unknown`);
      }
    }
  },
  encode(value) {
    if (value.status === "saved") {
      return savedResult.encode(value);
    }

    if (value.status === "deleted") {
      return deletedResult.encode(value);
    }

    if (value.status === "conflict") {
      return conflictResult.encode(value);
    }

    if (value.status === "notFound") {
      return notFoundResult.encode(value);
    }

    return failedResult.encode(value);
  },
};

export const pushReply = struct<PushReply>({ results: list(pushResult, limits.batchRecords) });

export const pullRequest = struct<PullRequest>({ cursor });

export const pullReply = struct<PullReply>({
  records: list(serverRecord, limits.pullPageRecords),
  deletions: list(recordName, limits.pullPageRecords),
  cursor,
  moreComing: flag,
});

const fetchFields = struct<FetchRequest>({ generation, names: list(recordName, limits.fetchNames) });

export const fetchRequest: Codec<FetchRequest> = {
  decode(value, path) {
    const request = fetchFields.decode(value, path);

    if (request.names.length === 0) {
      throw new ProtocolError(`${path}.names is empty`);
    }

    if (new Set(request.names).size !== request.names.length) {
      throw new ProtocolError(`${path} names a record twice`);
    }

    return request;
  },
  encode: (value) => fetchFields.encode(value),
};

const currentRecord = struct<CurrentRecord>({ status: literal("current"), record: serverRecord });

export const fetchResult: Codec<FetchResult> = {
  decode(value, path) {
    switch (tagAt(value, "status", path)) {
      case "current": {
        return currentRecord.decode(value, path);
      }

      case "deleted": {
        return deletedResult.decode(value, path);
      }

      case "notFound": {
        return notFoundResult.decode(value, path);
      }

      default: {
        throw new ProtocolError(`${path}.status is unknown`);
      }
    }
  },
  encode(value) {
    if (value.status === "current") {
      return currentRecord.encode(value);
    }

    return value.status === "deleted" ? deletedResult.encode(value) : notFoundResult.encode(value);
  },
};

export const fetchReply = struct<FetchReply>({ results: list(fetchResult, limits.fetchNames) });
