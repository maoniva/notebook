import { readFileSync } from "node:fs";
import { mkdir, mkdtemp, rm } from "node:fs/promises";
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

const deployedVars: ReadonlyMap<string, string> = new Map(
  [...readFileSync(new URL("../../wrangler.toml", import.meta.url), "utf8").matchAll(/^([A-Z_]+) = "([^"]*)"$/gmu)].map(([, name, value]): [string, string] => [name ?? "", value ?? ""]),
);

function deployed(name: string): string {
  const value = deployedVars.get(name);

  if (value === undefined) {
    throw new Error(`wrangler.toml has no ${name} in [vars]`);
  }

  return value;
}

function textBindings(options: ServerOptions): Readonly<Record<string, TextBinding>> {
  const values: readonly (readonly [string, number | string])[] = [
    ["TOMBSTONE_RETENTION_MS", options.retentionMs ?? deployed("TOMBSTONE_RETENTION_MS")],
    ["QUOTA_BYTES", options.quotaBytes ?? deployed("QUOTA_BYTES")],
    ["RATE_LIMIT_REQUESTS", options.rateLimitRequests ?? deployed("RATE_LIMIT_REQUESTS")],
    ["RATE_LIMIT_WINDOW_MS", options.rateLimitWindowMs ?? deployed("RATE_LIMIT_WINDOW_MS")],
    ["HELLO_TIMEOUT_MS", options.helloTimeoutMs ?? deployed("HELLO_TIMEOUT_MS")],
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
          exports: { Library: { type: "durable-object", storage: "sqlite" } },
          env: {
            LIBRARIES: { type: "durable-object", worker: "notebook-sync", exportName: "Library" },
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

const stateRoot =
  process.env["NOTEBOOK_SYNC_WORKER_TESTS_FOLDER"] ?? "/var/tmp/notebook-rust/sync-worker-tests";

export async function stateDirectory(): Promise<string> {
  await mkdir(stateRoot, { recursive: true });

  return mkdtemp(`${stateRoot}/state-`);
}

export async function removeState(directory: string): Promise<void> {
  await rm(directory, { recursive: true, force: true });
}
