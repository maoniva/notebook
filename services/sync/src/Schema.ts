import { isLibraryID, type LibraryID } from "./Protocol/index.ts";

export interface Meta {
  readonly libraryID: LibraryID;
  readonly generation: number;
  readonly nextSeq: number;
  readonly tombstoneFloor: number;
  readonly usedBytes: number;
}

export type LibraryState =
  | { readonly state: "none" }
  | { readonly state: "deleted"; readonly libraryID: LibraryID }
  | { readonly state: "active"; readonly meta: Meta };

interface MetaRow extends Record<string, SqlStorageValue> {
  readonly library_id: string;
  readonly generation: number;
  readonly next_seq: number;
  readonly tombstone_floor: number;
  readonly used_bytes: number;
  readonly deleted_at: number | null;
}

const metaTable = `CREATE TABLE IF NOT EXISTS meta (
  library_id TEXT NOT NULL,
  generation INTEGER NOT NULL,
  next_seq INTEGER NOT NULL,
  tombstone_floor INTEGER NOT NULL,
  used_bytes INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  deleted_at INTEGER
)`;

const libraryTables = [
  metaTable,
  `CREATE TABLE IF NOT EXISTS records (
    name TEXT PRIMARY KEY,
    kind TEXT NOT NULL,
    parent BLOB,
    writer TEXT NOT NULL,
    version INTEGER NOT NULL,
    seq INTEGER NOT NULL,
    payload BLOB NOT NULL,
    deleted INTEGER NOT NULL,
    changed_at INTEGER NOT NULL
  )`,
  "CREATE UNIQUE INDEX IF NOT EXISTS records_seq ON records (seq)",
  "CREATE INDEX IF NOT EXISTS records_tombstones ON records (changed_at) WHERE deleted = 1",
  `CREATE TABLE IF NOT EXISTS devices (
    device_id TEXT PRIMARY KEY,
    sign_pub BLOB NOT NULL,
    label BLOB NOT NULL,
    added_at INTEGER NOT NULL,
    added_by TEXT,
    last_seen_at INTEGER
  )`,
  `CREATE TABLE IF NOT EXISTS sessions (
    token_hash BLOB PRIMARY KEY,
    device_id TEXT NOT NULL,
    expires_at INTEGER NOT NULL
  )`,
  "CREATE INDEX IF NOT EXISTS sessions_device ON sessions (device_id)",
  `CREATE TABLE IF NOT EXISTS challenges (
    nonce BLOB PRIMARY KEY,
    device_id TEXT NOT NULL,
    expires_at INTEGER NOT NULL
  )`,
  `CREATE TABLE IF NOT EXISTS recovery (
    counter INTEGER NOT NULL,
    verifier BLOB NOT NULL
  )`,
];

const erasedTables = ["records", "devices", "sessions", "challenges", "recovery"];

export function createLibrary(sql: SqlStorage, library: LibraryID, now: number): void {
  for (const statement of libraryTables) {
    sql.exec(statement);
  }

  sql.exec("INSERT INTO meta (library_id, generation, next_seq, tombstone_floor, used_bytes, created_at) VALUES (?, 1, 1, 0, 0, ?)", library, now);
}

export function eraseLibrary(sql: SqlStorage, now: number): void {
  for (const table of erasedTables) {
    sql.exec(`DELETE FROM ${table}`);
  }

  sql.exec("UPDATE meta SET used_bytes = 0, deleted_at = ?", now);
}

export function libraryState(sql: SqlStorage): LibraryState {
  const hasMeta = sql.exec("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'meta'").toArray().length > 0;
  const row = hasMeta ? sql.exec<MetaRow>("SELECT library_id, generation, next_seq, tombstone_floor, used_bytes, deleted_at FROM meta").toArray()[0] : undefined;

  if (row === undefined) {
    return { state: "none" };
  }

  if (!isLibraryID(row.library_id)) {
    throw new RangeError("stored library ID is corrupt");
  }

  if (row.deleted_at !== null) {
    return { state: "deleted", libraryID: row.library_id };
  }

  return {
    state: "active",
    meta: { libraryID: row.library_id, generation: row.generation, nextSeq: row.next_seq, tombstoneFloor: row.tombstone_floor, usedBytes: row.used_bytes },
  };
}
