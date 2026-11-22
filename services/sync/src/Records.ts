import {
  type Cursor,
  type FetchReply,
  type FetchRequest,
  type FetchResult,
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
  readonly deleted: number;
}

interface PageRow extends Record<string, SqlStorageValue> {
  readonly seq: number;
  readonly bytes: number;
}

export interface PushOutcome {
  readonly reply: PushReply;
  readonly cursor: Cursor | null;
}

export interface PushLimits {
  readonly now: number;
  readonly retentionMs: number;
  readonly quotaBytes: number;
}

const columns = "name, kind, parent, writer, version, seq, payload, deleted";

function storedRecord(row: RecordRow): ServerRecord {
  if (!isRecordName(row.name) || !isRecordKind(row.kind) || !isWriter(row.writer)) {
    throw new RangeError(`stored record ${row.name} is corrupt`);
  }

  return {
    name: row.name,
    kind: row.kind,
    parent: row.parent === null ? null : new Uint8Array(row.parent),
    writer: row.writer,
    version: row.version,
    payload: new Uint8Array(row.payload),
  };
}

function liveRecord(sql: SqlStorage, name: RecordName): RecordRow | undefined {
  return sql.exec<RecordRow>(`SELECT ${columns} FROM records WHERE name = ? AND deleted = 0`, name).toArray()[0];
}

function storedRow(sql: SqlStorage, name: RecordName): RecordRow | undefined {
  return sql.exec<RecordRow>(`SELECT ${columns} FROM records WHERE name = ?`, name).toArray()[0];
}

function refusedSave(current: RecordRow | undefined, save: RecordSave): PushResult | null {
  if (current === undefined) {
    return save.expectedVersion === null ? null : { status: "notFound", name: save.name };
  }

  if (save.expectedVersion === current.version) {
    return null;
  }

  return current.deleted === 1 ? { status: "tombstone", name: save.name, version: current.version } : { status: "conflict", name: save.name, server: storedRecord(current) };
}

class Batch {
  readonly #sql: SqlStorage;
  readonly #now: number;
  seq: number;
  addedBytes = 0;
  written = false;

  constructor(sql: SqlStorage, meta: Meta, now: number) {
    this.#sql = sql;
    this.#now = now;
    this.seq = meta.nextSeq;
  }

  #nextSeq(): number {
    const seq = this.seq;

    this.seq += 1;
    this.written = true;

    return seq;
  }

  #replace(current: RecordRow | undefined, payloadBytes: number): void {
    this.addedBytes += payloadBytes - (current?.payload.byteLength ?? 0);
  }

  save(save: RecordSave): PushResult {
    const current = storedRow(this.#sql, save.name);
    const refusal = refusedSave(current, save);

    if (refusal !== null) {
      return refusal;
    }

    const seq = this.#nextSeq();

    this.#replace(current, save.payload.byteLength);
    this.#sql.exec(
      `INSERT INTO records (name, kind, parent, writer, version, seq, payload, deleted, changed_at)
       VALUES (?, ?, ?, ?, ?, ?, ?, 0, ?)
       ON CONFLICT (name) DO UPDATE SET kind = excluded.kind, parent = excluded.parent, writer = excluded.writer,
         version = excluded.version, seq = excluded.seq, payload = excluded.payload, deleted = 0, changed_at = excluded.changed_at`,
      save.name,
      save.kind,
      save.parent,
      save.writer,
      seq,
      seq,
      save.payload,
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

    this.#replace(current, 0);
    this.#sql.exec(
      `UPDATE records SET parent = NULL, version = ?, seq = ?, payload = X'', deleted = 1, changed_at = ? WHERE name = ?`,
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
