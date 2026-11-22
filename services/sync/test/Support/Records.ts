import {
  type BlobKey,
  isRecordKind,
  isRecordName,
  isWriter,
  type PushResult,
  type RecordDeletion,
  type RecordKind,
  type RecordName,
  type RecordSave,
  type ServerRecord,
  type Writer,
} from "../../src/Protocol/index.ts";

import { bytesOf, textOf } from "./Bytes.ts";

function checked<T extends string>(value: string, isValid: (candidate: string) => candidate is T): T {
  if (!isValid(value)) {
    throw new RangeError(value);
  }

  return value;
}

export function recordAt(number: number): RecordName {
  return checked(`blk.00000000-0000-0000-0000-${String(number).padStart(12, "0")}`, isRecordName);
}

export const firstName = recordAt(1);

export const secondName = recordAt(2);

export const blockKind: RecordKind = checked("blk", isRecordKind);

export const deviceOne: Writer = checked("device-one", isWriter);

export interface SaveOptions {
  readonly name?: RecordName;
  readonly text?: string;
  readonly version?: number | null;
  readonly blob?: BlobKey | null;
  readonly payload?: Uint8Array;
}

export function save(options: SaveOptions = {}): RecordSave {
  return {
    name: options.name ?? firstName,
    kind: blockKind,
    parent: null,
    writer: deviceOne,
    expectedVersion: options.version ?? null,
    payload: options.payload ?? bytesOf(options.text ?? "alpha"),
    blob: options.blob ?? null,
  };
}

export function deletion(name: RecordName, version: number | null): RecordDeletion {
  return { name, expectedVersion: version };
}

export function texts(records: readonly ServerRecord[]): readonly string[] {
  return records.map((record) => textOf(record.payload));
}

export function savedVersion(results: readonly PushResult[]): number {
  const [result] = results;

  if (result?.status !== "saved") {
    throw new Error(`expected a saved result, got ${JSON.stringify(result)}`);
  }

  return result.version;
}
