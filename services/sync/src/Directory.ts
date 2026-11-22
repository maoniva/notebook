import { DurableObject } from "cloudflare:workers";

import type { Env } from "./Env.ts";

interface OfferRow extends Record<string, SqlStorageValue> {
  readonly library_id: string;
}

export class Directory extends DurableObject<Env> {
  readonly #sql: SqlStorage;

  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, env);
    this.#sql = ctx.storage.sql;
    this.#sql.exec("CREATE TABLE IF NOT EXISTS offers (offer_id TEXT PRIMARY KEY, library_id TEXT NOT NULL, expires_at INTEGER NOT NULL)");
  }

  register(offer: string, library: string, expiresAt: number): boolean {
    this.#sql.exec("DELETE FROM offers WHERE expires_at <= ?", Date.now());

    return this.#sql.exec("INSERT OR IGNORE INTO offers (offer_id, library_id, expires_at) VALUES (?, ?, ?)", offer, library, expiresAt).rowsWritten > 0;
  }

  lookup(offer: string): string | null {
    return this.#sql.exec<OfferRow>("SELECT library_id FROM offers WHERE offer_id = ? AND expires_at > ?", offer, Date.now()).toArray()[0]?.library_id ?? null;
  }

  remove(offer: string): void {
    this.#sql.exec("DELETE FROM offers WHERE offer_id = ?", offer);
  }
}
