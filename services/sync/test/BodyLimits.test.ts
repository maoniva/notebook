import { claimLibraryRequest, pushRequest, type RecordDeletion, type RecordSave, stringifyJson } from "../src/Protocol/index.ts";
import { afterAll, beforeAll, expect, test } from "vitest";

import { Client, claimedLibrary, newLibraryID, refusalOf, type Reply } from "./Support/Client.ts";
import { Device } from "./Support/Device.ts";
import { recordAt, save } from "./Support/Records.ts";
import { removeState, startServer, stateDirectory, type TestServer } from "./Support/Server.ts";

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

function unchecked<T extends string>(value: string): T {
  return value as T;
}

function pushBody(saves: readonly RecordSave[], deletions: readonly RecordDeletion[] = []): string {
  return stringifyJson(pushRequest, { generation: 1, saves, deletions });
}

function answer(reply: Reply): number | string {
  return reply.status === 200 ? 200 : `${String(reply.status)} ${reply.text}`;
}

async function pushed(body: string): Promise<number | string> {
  const { client } = await claimedLibrary(server.base);

  return answer(await client.send(client.route("push"), body));
}

function badRequest(message: string): string {
  return `400 ${JSON.stringify({ error: "badRequest", message })}`;
}

const megabyte = 1_048_576;

test("a push holds at most 2,097,152 payload bytes", async () => {
  const halves = [save({ name: recordAt(1), payload: new Uint8Array(megabyte) }), save({ name: recordAt(2), payload: new Uint8Array(megabyte) })];

  expect([await pushed(pushBody(halves)), await pushed(pushBody([...halves, save({ name: recordAt(3), payload: new Uint8Array(1) })]))]).toEqual([
    200,
    badRequest("$ has more than 2097152 payload bytes"),
  ]);
});

test("a push holds at most 400 saves and deletions together", async () => {
  const saves = (count: number): RecordSave[] => Array.from({ length: count }, (_, index) => save({ name: recordAt(index + 1) }));
  const oneDeletion = [{ name: recordAt(1000), expectedVersion: null }];

  expect([await pushed(pushBody(saves(399), oneDeletion)), await pushed(pushBody(saves(400), oneDeletion))]).toEqual([200, badRequest("$ has more than 400 records")]);
});

test("a record name holds up to 160 characters and starts with a letter or digit", async () => {
  const named = (name: string): string => pushBody([save({ name: unchecked(name) })]);

  expect([await pushed(named("n".repeat(160))), await pushed(named("n".repeat(161))), await pushed(named(".note")), await pushed(named("9note"))]).toEqual([
    200,
    badRequest("$.saves[0].name must be a record name"),
    badRequest("$.saves[0].name must be a record name"),
    200,
  ]);
});

test("a record kind holds up to 16 characters and starts with a letter", async () => {
  const kinded = (kind: string): string => pushBody([{ ...save(), kind: unchecked(kind) }]);

  expect([await pushed(kinded("k".repeat(16))), await pushed(kinded("k".repeat(17))), await pushed(kinded("9kind"))]).toEqual([
    200,
    badRequest("$.saves[0].kind must be a record kind"),
    badRequest("$.saves[0].kind must be a record kind"),
  ]);
});

test("a save with an unknown field is refused", async () => {
  const { saves } = JSON.parse(pushBody([save()])) as { saves: Record<string, unknown>[] };

  expect(await pushed(JSON.stringify({ generation: 1, saves: saves.map((fields) => ({ ...fields, colour: "red" })), deletions: [] }))).toEqual(
    badRequest("$.saves[0].colour is not allowed"),
  );
});

async function claimed(body: (device: Device) => string): Promise<number | string> {
  const client = new Client(server.base, newLibraryID());

  return answer(await client.send(client.route("claimLibrary"), body(await Device.create())));
}

function labelled(length: number): (device: Device) => string {
  return (device) => stringifyJson(claimLibraryRequest, { device: { ...device.registration(), label: new Uint8Array(length).fill(108) }, verifier: new Uint8Array(32) });
}

test("a device label holds 1 to 256 bytes", async () => {
  const refused = badRequest("$.device.label must be base64url of 1 to 256 bytes");

  expect([await claimed(labelled(0)), await claimed(labelled(1)), await claimed(labelled(256)), await claimed(labelled(257))]).toEqual([refused, 200, 200, refused]);
});

test("a device with an unknown field is refused", async () => {
  const withColour = (device: Device): string => {
    const { device: fields, verifier } = JSON.parse(stringifyJson(claimLibraryRequest, { device: device.registration(), verifier: new Uint8Array(32) })) as {
      device: Record<string, unknown>;
      verifier: string;
    };

    return JSON.stringify({ device: { ...fields, colour: "red" }, verifier });
  };

  expect(await claimed(withColour)).toEqual(badRequest("$.device.colour is not allowed"));
});

test("a push whose body has an unknown key of 600 characters is refused with a message cut to 500 UTF-16 units", async () => {
  const { client } = await claimedLibrary(server.base);
  const body = `{"generation":1,"saves":[],"deletions":[],"${"k".repeat(600)}":1}`;
  const refused = refusalOf(await client.send(client.route("push"), body));

  expect([refused.status, refused.body.error, refused.body.error === "badRequest" ? refused.body.message.length : null]).toEqual([400, "badRequest", 500]);
});

test("a refusal message is never cut through a surrogate pair, so a cut before an emoji keeps 499 UTF-16 units", async () => {
  const { client } = await claimedLibrary(server.base);
  const body = `{"generation":1,"saves":[],"deletions":[],"k${"😀".repeat(300)}":1}`;
  const refused = refusalOf(await client.send(client.route("push"), body));

  expect([refused.status, refused.body.error === "badRequest" ? refused.body.message : null]).toEqual([400, `$.k${"😀".repeat(248)}`]);
});
