import {
  type BlobKey,
  type Cursor,
  type FetchReply,
  type FetchRequest,
  type FetchResult,
  isBlobKey,
  isRecordKind,
  isRecordName,
  isWriter,
  limits,
  type PullReply,
  type PullRequest,
  type PushReply,
  type PushRequest,
  type PushResult,
  type RecordDeletion,
  type RecordName,
  type RecordSave,
  type ServerRecord,
} from "./Protocol/index.ts";

import { settleReferences, storedBlobBytes } from "./Blobs.ts";
import { quotaExceeded, Refusal } from "./Http.ts";
import type { Meta } from "./Schema.ts";

interface RecordRow extends Record<string, SqlStorageValue> {
  readonly name: string;
  readonly kind: string;
  readonly parent: ArrayBuffer | null;
  readonly writer: string;
  readonly version: number;
  readonly seq: number;
  readonly payload: ArrayBuffer;
  readonly blob_key: string | null;
  readonly blob_bytes: number | null;
  readonly deleted: number;
}

interface PageRow extends Record<string, SqlStorageValue> {
  readonly seq: number;
  readonly bytes: number;
}

export interface PushOutcome {
  readonly reply: PushReply;
  readonly cursor: Cursor | null;
  readonly released: boolean;
}

export interface PushLimits {
  readonly now: number;
  readonly retentionMs: number;
  readonly quotaBytes: number;
}

const columns = "name, kind, parent, writer, version, seq, payload, blob_key, blob_bytes, deleted";

function storedRecord(row: RecordRow): ServerRecord {
  const blobKey = row.blob_key;

  if (!isRecordName(row.name) || !isRecordKind(row.kind) || !isWriter(row.writer) || (blobKey !== null && !isBlobKey(blobKey))) {
    throw new RangeError(`stored record ${row.name} is corrupt`);
  }

  return {
    name: row.name,
    kind: row.kind,
    parent: row.parent === null ? null : new Uint8Array(row.parent),
    writer: row.writer,
    version: row.version,
    payload: new Uint8Array(row.payload),
    blob: blobKey === null ? null : { key: blobKey, bytes: row.blob_bytes ?? 0 },
  };
}

function liveRecord(sql: SqlStorage, name: RecordName): RecordRow | undefined {
  return sql.exec<RecordRow>(`SELECT ${columns} FROM records WHERE name = ? AND deleted = 0`, name).toArray()[0];
}

class Batch {
  readonly #sql: SqlStorage;
  readonly #now: number;
  readonly #generation: number;
  readonly touchedBlobs = new Set<BlobKey>();
  seq: number;
  addedBytes = 0;
  written = false;

  constructor(sql: SqlStorage, meta: Meta, now: number) {
    this.#sql = sql;
    this.#generation = meta.generation;
    this.#now = now;
    this.seq = meta.nextSeq;
  }

  #nextSeq(): number {
    const seq = this.seq;

    this.seq += 1;
    this.written = true;

    return seq;
  }

  #replace(current: RecordRow | undefined, next: BlobKey | null, payloadBytes: number): void {
    const previous = current?.blob_key ?? null;

    this.addedBytes += payloadBytes - (current?.payload.byteLength ?? 0);

    for (const key of [previous, next]) {
      if (key !== null && isBlobKey(key)) {
        this.touchedBlobs.add(key);
      }
    }
  }

  save(save: RecordSave): PushResult {
    const current = liveRecord(this.#sql, save.name);

    if (current !== undefined && save.expectedVersion !== current.version) {
      return { status: "conflict", name: save.name, server: storedRecord(current) };
    }

    if (current === undefined && save.expectedVersion !== null) {
      return { status: "notFound", name: save.name };
    }

    const blobBytes = save.blob === null ? null : storedBlobBytes(this.#sql, this.#generation, save.blob);

    if (blobBytes === undefined) {
      return { status: "failed", name: save.name, reason: "missingBlob" };
    }

    const seq = this.#nextSeq();

    this.#replace(current, save.blob, save.payload.byteLength);
    this.#sql.exec(
      `INSERT INTO records (name, kind, parent, writer, version, seq, payload, blob_key, blob_bytes, deleted, changed_at)
       VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 0, ?)
       ON CONFLICT (name) DO UPDATE SET kind = excluded.kind, parent = excluded.parent, writer = excluded.writer,
         version = excluded.version, seq = excluded.seq, payload = excluded.payload, blob_key = excluded.blob_key,
         blob_bytes = excluded.blob_bytes, deleted = 0, changed_at = excluded.changed_at`,
      save.name,
      save.kind,
      save.parent,
      save.writer,
      seq,
      seq,
      save.payload,
      save.blob,
      blobBytes,
      this.#now,
    );

    return { status: "saved", name: save.name, version: seq };
  }

  delete(deletion: RecordDeletion): PushResult {
    const current = liveRecord(this.#sql, deletion.name);

    if (current === undefined) {
      return { status: "deleted", name: deletion.name };
    }

    if (deletion.expectedVersion !== null && deletion.expectedVersion !== current.version) {
      return { status: "conflict", name: deletion.name, server: storedRecord(current) };
    }

    const seq = this.#nextSeq();

    this.#replace(current, null, 0);
    this.#sql.exec(
      `UPDATE records SET parent = NULL, version = ?, seq = ?, payload = X'', blob_key = NULL, blob_bytes = NULL,
         deleted = 1, changed_at = ? WHERE name = ?`,
      seq,
      seq,
      this.#now,
      deletion.name,
    );

    return { status: "deleted", name: deletion.name };
  }
}

function pruneTombstones(sql: SqlStorage, floor: number, before: number): number {
  const pruned = sql.exec<PageRow>("SELECT MAX(seq) AS seq, COUNT(*) AS bytes FROM records WHERE deleted = 1 AND changed_at < ?", before).one();

  if (pruned.bytes === 0) {
    return floor;
  }

  sql.exec("DELETE FROM records WHERE deleted = 1 AND changed_at < ?", before);
  sql.exec("UPDATE meta SET tombstone_floor = MAX(tombstone_floor, ?)", pruned.seq);

  return Math.max(floor, pruned.seq);
}

export function push(sql: SqlStorage, meta: Meta, request: PushRequest, pushLimits: PushLimits): PushOutcome | Refusal {
  if (request.generation !== meta.generation) {
    return new Refusal({ error: "generationMismatch", generation: meta.generation });
  }

  const { now, retentionMs, quotaBytes } = pushLimits;
  const batch = new Batch(sql, meta, now);
  const results = [...request.saves.map((save) => batch.save(save)), ...request.deletions.map((deletion) => batch.delete(deletion))];

  if (batch.addedBytes > 0 && meta.usedBytes + batch.addedBytes > quotaBytes) {
    throw quotaExceeded;
  }

  const floor = pruneTombstones(sql, meta.tombstoneFloor, now - retentionMs);

  if (batch.written) {
    sql.exec("UPDATE meta SET next_seq = ?, used_bytes = used_bytes + ?", batch.seq, batch.addedBytes);
  }

  return {
    reply: { results },
    cursor: batch.written ? { generation: meta.generation, seq: batch.seq - 1, floor } : null,
    released: settleReferences(sql, meta.generation, batch.touchedBlobs, now),
  };
}

interface PageEnd {
  readonly last: number | null;
  readonly moreComing: boolean;
}

function pageEnd(sql: SqlStorage, after: number): PageEnd {
  const rows = sql.exec<PageRow>("SELECT seq, length(payload) AS bytes FROM records WHERE seq > ? ORDER BY seq LIMIT ?", after, limits.pullPageRecords + 1);
  let last: number | null = null;
  let count = 0;
  let total = 0;

  for (const row of rows) {
    if (count === limits.pullPageRecords || (count > 0 && total + row.bytes > limits.pullPageBytes)) {
      return { last, moreComing: true };
    }

    last = row.seq;
    count += 1;
    total += row.bytes;
  }

  return { last, moreComing: false };
}

export function pull(sql: SqlStorage, meta: Meta, request: PullRequest): PullReply | Refusal {
  const { cursor } = request;

  if (cursor.generation !== meta.generation) {
    return new Refusal({ error: "generationMismatch", generation: meta.generation });
  }

  if (cursor.seq > 0 && ((cursor.seq < meta.tombstoneFloor && cursor.floor !== meta.tombstoneFloor) || cursor.seq >= meta.nextSeq)) {
    return new Refusal({ error: "cursorExpired" });
  }

  const { last, moreComing } = pageEnd(sql, cursor.seq);
  const rows = last === null ? [] : sql.exec<RecordRow>(`SELECT ${columns} FROM records WHERE seq > ? AND seq <= ? ORDER BY seq`, cursor.seq, last).toArray();

  return {
    records: rows.filter((row) => row.deleted === 0).map((row) => storedRecord(row)),
    deletions: rows.filter((row) => row.deleted === 1).map((row) => storedRecord(row).name),
    cursor: { generation: meta.generation, seq: last ?? cursor.seq, floor: meta.tombstoneFloor },
    moreComing,
  };
}

function fetched(sql: SqlStorage, name: RecordName): FetchResult {
  const row = sql.exec<RecordRow>(`SELECT ${columns} FROM records WHERE name = ?`, name).toArray()[0];

  if (row === undefined) {
    return { status: "notFound", name };
  }

  return row.deleted === 1 ? { status: "deleted", name } : { status: "current", record: storedRecord(row) };
}

export function fetchRecords(sql: SqlStorage, meta: Meta, request: FetchRequest): FetchReply | Refusal {
  if (request.generation !== meta.generation) {
    return new Refusal({ error: "generationMismatch", generation: meta.generation });
  }

  const results: FetchResult[] = [];
  let total = 0;

  for (const name of request.names) {
    const result = fetched(sql, name);
    const bytes = result.status === "current" ? result.record.payload.length : 0;

    if (results.length > 0 && total + bytes > limits.pullPageBytes) {
      break;
    }

    results.push(result);
    total += bytes;
  }

  return { results };
}

export function resetRecords(sql: SqlStorage): void {
  sql.exec("DELETE FROM records");
  sql.exec("UPDATE meta SET generation = generation + 1, tombstone_floor = 0, used_bytes = 0");
}
