import { loadavg } from "node:os";

import type { Cursor, PushReply, RecordName } from "../src/Protocol/index.ts";
import { afterAll, beforeAll, expect, test } from "vitest";

import { type Client, claimedLibrary, tokenOf } from "./Support/Client.ts";
import { linkDevice } from "./Support/Linking.ts";
import { recordAt, save } from "./Support/Records.ts";
import { removeState, startServer, stateDirectory, type TestServer } from "./Support/Server.ts";
import { Socket } from "./Support/Socket.ts";

const samples = 10;

const warmups = 2;

const payload = new Uint8Array(2048).fill(120);

const names = Array.from({ length: 400 }, (_, index) => recordAt(index + 1));

let state: string;

let server: TestServer;

beforeAll(async () => {
  state = await stateDirectory();
  server = await startServer({ persist: state });
});

afterAll(async () => {
  await server.miniflare.dispose();
  await removeState(state);
});

function summary(label: string, timings: readonly number[]): string {
  const sorted = timings.toSorted((left, right) => left - right);
  const median = ((sorted[4] ?? 0) + (sorted[5] ?? 0)) / 2;

  const load = loadavg()
    .map((value) => value.toFixed(2))
    .join(" ");

  return `${label}: median ${median.toFixed(3)} ms, min ${(sorted[0] ?? 0).toFixed(3)}, max ${(sorted.at(-1) ?? 0).toFixed(3)}, load ${load}`;
}

function versionsOf(reply: PushReply): Map<RecordName, number> {
  const versions = new Map<RecordName, number>();

  for (const result of reply.results) {
    if (result.status === "saved") {
      versions.set(result.name, result.version);
    }
  }

  return versions;
}

interface Round {
  readonly push: number;
  readonly pull: number;
  readonly saved: number;
  readonly pulled: number;
}

class Rounds {
  versions: Map<RecordName, number>;
  cursor: Cursor;
  readonly #writer: Client;
  readonly #reader: Client;

  constructor(writer: Client, reader: Client, first: PushReply, cursor: Cursor) {
    this.#writer = writer;
    this.#reader = reader;
    this.versions = versionsOf(first);
    this.cursor = cursor;
  }

  async round(): Promise<Round> {
    const saves = names.map((name) => save({ name, payload, version: this.versions.get(name) ?? null }));
    const start = performance.now();
    const pushed = await this.#writer.push({ generation: 1, saves, deletions: [] });
    const pushedAt = performance.now();
    const page = await this.#reader.pull(this.cursor);
    const pulledAt = performance.now();

    this.versions = versionsOf(pushed);
    this.cursor = page.cursor;

    return { push: pushedAt - start, pull: pulledAt - pushedAt, saved: this.versions.size, pulled: page.records.length };
  }
}

async function delivery(writer: Client, socket: Socket, number: number): Promise<number> {
  const start = performance.now();

  await writer.push({ generation: 1, saves: [save({ name: recordAt(1000 + number) })], deletions: [] });
  await socket.next();

  return performance.now() - start;
}

test("400-record push and pull, and WebSocket delivery", async () => {
  const linked = await claimedLibrary(server.base);
  const second = await linkDevice(linked);
  const first = await linked.client.push({ generation: 1, saves: names.map((name) => save({ name, payload })), deletions: [] });
  const rounds = new Rounds(linked.client, second.client, first, (await second.client.pull({ generation: 1, seq: 0, floor: 0 })).cursor);
  const measured: Round[] = [];

  for (let round = 0; round < warmups; round += 1) {
    await rounds.round();
  }

  for (let round = 0; round < samples; round += 1) {
    measured.push(await rounds.round());
  }

  const socket = await Socket.open(server.base, second.client.library);
  const deliveries: number[] = [];

  await socket.hello(tokenOf(second.client.token));

  for (let round = 0; round < warmups; round += 1) {
    await delivery(linked.client, socket, round);
  }

  for (let round = warmups; round < warmups + samples; round += 1) {
    deliveries.push(await delivery(linked.client, socket, round));
  }

  socket.close();
  console.log(
    [
      summary("push 400 x 2048 B", measured.map((round) => round.push)),
      summary("pull 400 x 2048 B", measured.map((round) => round.pull)),
      summary("changesAvailable", deliveries),
    ].join("\n"),
  );

  expect(measured.map((round) => [round.saved, round.pulled])).toEqual(Array.from({ length: samples }, () => [400, 400]));
});
