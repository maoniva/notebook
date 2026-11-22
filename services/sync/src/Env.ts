import type { Directory } from "./Directory.ts";
import type { Library } from "./Library.ts";

export interface Env {
  readonly LIBRARIES: DurableObjectNamespace<Library>;
  readonly DIRECTORY: DurableObjectNamespace<Directory>;
  readonly BLOBS: R2Bucket;
  readonly TOMBSTONE_RETENTION_MS: string;
  readonly BLOB_GRACE_MS: string;
  readonly QUOTA_BYTES: string;
  readonly RATE_LIMIT_REQUESTS: string;
  readonly RATE_LIMIT_WINDOW_MS: string;
  readonly HELLO_TIMEOUT_MS: string;
}

export interface Settings {
  readonly retentionMs: number;
  readonly blobGraceMs: number;
  readonly quotaBytes: number;
  readonly rateLimitRequests: number;
  readonly rateLimitWindowMs: number;
  readonly helloTimeoutMs: number;
  readonly now: () => number;
}

export const libraryHeader = "x-notebook-library";

function positive(name: string, value: string | undefined): number {
  const parsed = Number(value);

  if (!Number.isSafeInteger(parsed) || parsed < 1) {
    throw new RangeError(`${name} must be a positive integer`);
  }

  return parsed;
}

export function settingsOf(env: Env, now: () => number): Settings {
  return {
    retentionMs: positive("TOMBSTONE_RETENTION_MS", env.TOMBSTONE_RETENTION_MS),
    blobGraceMs: positive("BLOB_GRACE_MS", env.BLOB_GRACE_MS),
    quotaBytes: positive("QUOTA_BYTES", env.QUOTA_BYTES),
    rateLimitRequests: positive("RATE_LIMIT_REQUESTS", env.RATE_LIMIT_REQUESTS),
    rateLimitWindowMs: positive("RATE_LIMIT_WINDOW_MS", env.RATE_LIMIT_WINDOW_MS),
    helloTimeoutMs: positive("HELLO_TIMEOUT_MS", env.HELLO_TIMEOUT_MS),
    now,
  };
}

export function directoryShard(offer: string): string {
  return `offers-${offer.slice(0, 1)}`;
}
