import { mkdtemp, rm } from "node:fs/promises";
import { fileURLToPath } from "node:url";

import { build } from "esbuild";
import { Miniflare } from "miniflare";

import { setClock } from "./Paused.ts";

export type Build = "test" | "ordinary";

const entries: Readonly<Record<Build, string>> = {
  test: fileURLToPath(new URL("../Worker/Entry.ts", import.meta.url)),
  ordinary: fileURLToPath(new URL("../../src/index.ts", import.meta.url)),
};

const bundled = new Map<Build, Promise<string>>();

function bundle(entry: Build): Promise<string> {
  const known = bundled.get(entry);

  if (known !== undefined) {
    return known;
  }

  const built = build({
    entryPoints: [entries[entry]],
    bundle: true,
    format: "esm",
    platform: "neutral",
    target: "es2024",
    external: ["cloudflare:workers"],
    write: false,
  }).then((result) => result.outputFiles[0]?.text ?? "");

  bundled.set(entry, built);

  return built;
}

export interface ServerOptions {
  readonly persist: string;
  readonly port?: number;
  readonly retentionMs?: number;
  readonly blobGraceMs?: number;
  readonly quotaBytes?: number;
  readonly rateLimitRequests?: number;
  readonly rateLimitWindowMs?: number;
  readonly helloTimeoutMs?: number;
  readonly clockMs?: number;
  readonly build?: Build;
  readonly bindings?: Readonly<Record<string, string>>;
}

interface TextBinding {
  readonly type: "text";
  readonly value: string;
}

function textBindings(options: ServerOptions): Readonly<Record<string, TextBinding>> {
  const values: readonly (readonly [string, number])[] = [
    ["TOMBSTONE_RETENTION_MS", options.retentionMs ?? 7_776_000_000],
    ["BLOB_GRACE_MS", options.blobGraceMs ?? 86_400_000],
    ["QUOTA_BYTES", options.quotaBytes ?? 5_368_709_120],
    ["RATE_LIMIT_REQUESTS", options.rateLimitRequests ?? 1200],
    ["RATE_LIMIT_WINDOW_MS", options.rateLimitWindowMs ?? 60_000],
    ["HELLO_TIMEOUT_MS", options.helloTimeoutMs ?? 10_000],
  ];

  const extra = Object.entries(options.bindings ?? {});

  return Object.fromEntries([...values, ...extra].map(([name, value]): [string, TextBinding] => [name, { type: "text", value: String(value) }]));
}

export interface TestServer {
  readonly base: string;
  readonly miniflare: Miniflare;
}

export async function startServer(options: ServerOptions): Promise<TestServer> {
  const miniflare = new Miniflare({
    host: "127.0.0.1",
    port: options.port ?? 0,
    cf: false,
    telemetry: { enabled: false },
    resourcePersistencePath: options.persist,
    workers: [
      {
        config: {
          name: "notebook-sync",
          compatibilityDate: "2026-10-19",
          manifest: { mainModule: "index.js", modules: { "index.js": { type: "esm", contents: await bundle(options.build ?? "test") } } },
          exports: { Library: { type: "durable-object", storage: "sqlite" }, Directory: { type: "durable-object", storage: "sqlite" } },
          env: {
            LIBRARIES: { type: "durable-object", worker: "notebook-sync", exportName: "Library" },
            DIRECTORY: { type: "durable-object", worker: "notebook-sync", exportName: "Directory" },
            BLOBS: { type: "r2", name: "notebook-sync-blobs" },
            ...textBindings(options),
          },
        },
      },
    ],
  });

  const url = await miniflare.ready;

  if (options.clockMs !== undefined) {
    await setClock(url.origin, options.clockMs);
  }

  return { base: url.origin, miniflare };
}

export function stateDirectory(): Promise<string> {
  return mkdtemp("/var/tmp/notebook-sv-sync-");
}

export async function removeState(directory: string): Promise<void> {
  await rm(directory, { recursive: true, force: true });
}
