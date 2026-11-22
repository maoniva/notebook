import { type BlobKey, type BlobReference, encodeBase64Url, type LibraryID } from "./Protocol/index.ts";

import type { LibraryContext } from "./Context.ts";
import { quotaExceeded, Refusal } from "./Http.ts";
import { libraryState, type Meta } from "./Schema.ts";

interface ObjectAddress {
  readonly generation: number;
  readonly key: string;
  readonly attempt: string;
}

export interface Upload extends ObjectAddress {
  readonly key: BlobKey;
}

interface DoomedRow extends Record<string, SqlStorageValue> {
  readonly generation: number;
  readonly key: string;
  readonly attempt: string;
}

interface BytesRow extends Record<string, SqlStorageValue> {
  readonly bytes: number;
}

interface AttemptRow extends Record<string, SqlStorageValue> {
  readonly attempt: string;
}

interface DueRow extends Record<string, SqlStorageValue> {
  readonly due: number | null;
}

const deleteBatch = 1000;

export function blobObjectKey(library: LibraryID, address: ObjectAddress): string {
  return `${library}/${String(address.generation)}/${address.key}/${address.attempt}`;
}

export function reserveBlob(sql: SqlStorage, generation: number, key: BlobKey, now: number): Upload {
  const upload = { generation, key, attempt: encodeBase64Url(crypto.getRandomValues(new Uint8Array(16))) };

  const reserved = sql.exec(
    "INSERT OR IGNORE INTO blobs (generation, key, attempt, state, bytes, uploaded_at) VALUES (?, ?, ?, 'uploading', 0, ?)",
    generation,
    key,
    upload.attempt,
    now,
  );

  if (reserved.rowsWritten === 0) {
    throw new Refusal({ error: "blobExists" });
  }

  return upload;
}

export function storeBlob(sql: SqlStorage, meta: Meta, upload: Upload, bytes: number, now: number, quotaBytes: number): BlobReference {
  if (meta.generation !== upload.generation) {
    throw new Refusal({ error: "generationMismatch", generation: meta.generation });
  }

  if (meta.usedBytes + bytes > quotaBytes) {
    throw quotaExceeded;
  }

  const stored = sql.exec(
    "UPDATE blobs SET state = 'stored', bytes = ?, unreferenced_at = ? WHERE generation = ? AND key = ? AND attempt = ? AND state = 'uploading'",
    bytes,
    now,
    upload.generation,
    upload.key,
    upload.attempt,
  );

  if (stored.rowsWritten === 0) {
    throw new Refusal({ error: "blobExists" });
  }

  sql.exec("UPDATE meta SET used_bytes = used_bytes + ?", bytes);

  return { key: upload.key, bytes };
}

export function forgetUpload(sql: SqlStorage, upload: Upload): void {
  sql.exec("DELETE FROM blobs WHERE generation = ? AND key = ? AND attempt = ? AND state = 'uploading'", upload.generation, upload.key, upload.attempt);
}

export function storedBlobBytes(sql: SqlStorage, generation: number, key: BlobKey): number | undefined {
  return sql.exec<BytesRow>("SELECT bytes FROM blobs WHERE generation = ? AND key = ? AND state = 'stored'", generation, key).toArray()[0]?.bytes;
}

export function storedUpload(sql: SqlStorage, generation: number, key: BlobKey): Upload | null {
  const row = sql.exec<AttemptRow>("SELECT attempt FROM blobs WHERE generation = ? AND key = ? AND state = 'stored'", generation, key).toArray()[0];

  return row === undefined ? null : { generation, key, attempt: row.attempt };
}

export function settleReferences(sql: SqlStorage, generation: number, keys: ReadonlySet<BlobKey>, now: number): boolean {
  let released = false;

  for (const key of keys) {
    if (sql.exec("SELECT 1 FROM records WHERE blob_key = ? AND deleted = 0 LIMIT 1", key).toArray().length > 0) {
      sql.exec("UPDATE blobs SET unreferenced_at = NULL WHERE generation = ? AND key = ?", generation, key);
    } else {
      const marked = sql.exec(
        "UPDATE blobs SET unreferenced_at = ? WHERE generation = ? AND key = ? AND state = 'stored' AND unreferenced_at IS NULL",
        now,
        generation,
        key,
      );

      released ||= marked.rowsWritten > 0;
    }
  }

  return released;
}

export function abandonBlobs(sql: SqlStorage): void {
  sql.exec("UPDATE blobs SET state = 'doomed'");
}

export function nextCollection(sql: SqlStorage, now: number, graceMs: number): number | null {
  const { due } = sql
    .exec<DueRow>(
      `SELECT MIN(due) AS due FROM (
         SELECT unreferenced_at + ? AS due FROM blobs WHERE state = 'stored' AND unreferenced_at IS NOT NULL
         UNION ALL SELECT uploaded_at + ? AS due FROM blobs WHERE state = 'uploading'
         UNION ALL SELECT ? AS due WHERE EXISTS (SELECT 1 FROM blobs WHERE state = 'doomed'))`,
      graceMs,
      graceMs,
      now,
    )
    .one();

  return due === null ? null : Math.max(0, due - now);
}

function doomDue(sql: SqlStorage, now: number, graceMs: number): readonly DoomedRow[] {
  const cutoff = now - graceMs;

  sql.exec("UPDATE meta SET used_bytes = used_bytes - (SELECT COALESCE(SUM(bytes), 0) FROM blobs WHERE state = 'stored' AND unreferenced_at <= ?)", cutoff);
  sql.exec("UPDATE blobs SET state = 'doomed' WHERE (state = 'stored' AND unreferenced_at <= ?) OR (state = 'uploading' AND uploaded_at <= ?)", cutoff, cutoff);

  return sql.exec<DoomedRow>("SELECT generation, key, attempt FROM blobs WHERE state = 'doomed' LIMIT ?", deleteBatch).toArray();
}

async function deletePrefix(bucket: R2Bucket, prefix: string): Promise<void> {
  for (let listing = await bucket.list({ prefix }); listing.objects.length > 0; listing = await bucket.list({ prefix })) {
    await bucket.delete(listing.objects.map((object) => object.key));
  }
}

export async function collectBlobs(context: LibraryContext): Promise<void> {
  const state = libraryState(context.sql);

  if (state.state !== "active") {
    if (state.state === "deleted") {
      await deletePrefix(context.env.BLOBS, `${state.libraryID}/`);
      context.sql.exec("DELETE FROM blobs");
    }

    return;
  }

  const { libraryID } = state.meta;
  const { now, blobGraceMs } = context.settings;
  let doomed = context.storage.transactionSync(() => doomDue(context.sql, now(), blobGraceMs));

  while (doomed.length > 0) {
    const rows = doomed;

    await context.env.BLOBS.delete(rows.map((row) => blobObjectKey(libraryID, row)));
    doomed = context.storage.transactionSync(() => {
      for (const row of rows) {
        context.sql.exec("DELETE FROM blobs WHERE generation = ? AND key = ? AND attempt = ? AND state = 'doomed'", row.generation, row.key, row.attempt);
      }

      return doomDue(context.sql, now(), blobGraceMs);
    });
  }
}
