import {
  authMessage,
  type Bytes,
  challengeReply,
  type Codec,
  type Cursor,
  encodeBase64Url,
  endpoint,
  type ErrorReply,
  errorReply,
  isLibraryID,
  type LibraryAction,
  type LibraryID,
  libraryReply,
  parseJson,
  type PullReply,
  pullReply,
  pullRequest,
  type FetchReply,
  fetchReply,
  type FetchRequest,
  fetchRequest,
  type PushReply,
  pushReply,
  type PushRequest,
  pushRequest,
  type Route,
  type SessionToken,
  sessionReply,
  stringifyJson,
  challengeRequest,
  sessionRequest,
  claimLibraryRequest,
  recoverRequest,
  recoveryCounterReply,
  type LibraryReply,
} from "../../src/Protocol/index.ts";

import { bytesOf, sha256 } from "./Bytes.ts";
import { Device } from "./Device.ts";

function randomID<T extends string>(count: number, isValid: (value: string) => value is T): T {
  const value = encodeBase64Url(crypto.getRandomValues(new Uint8Array(count)));

  if (!isValid(value)) {
    throw new RangeError("random ID");
  }

  return value;
}

export function newLibraryID(): LibraryID {
  return randomID(16, isLibraryID);
}

export interface Reply {
  readonly status: number;
  readonly text: string;
}

export interface Refused {
  readonly status: number;
  readonly body: ErrorReply;
}

export async function sendRoute(base: string, route: Route, body?: string | Uint8Array, token: SessionToken | null = null): Promise<Reply> {
  const { method, path } = endpoint(route);
  const headers = new Headers();

  if (token !== null) {
    headers.set("authorization", `Bearer ${token}`);
  }

  const init: RequestInit = { method, headers };

  if (body !== undefined) {
    init.body = body;
  }

  const response = await fetch(new URL(path, base), init);

  return { status: response.status, text: await response.text() };
}

export function tokenOf(token: SessionToken | null): SessionToken {
  if (token === null) {
    throw new Error("not signed in");
  }

  return token;
}

export async function challenge(client: Client, device: Device): Promise<Uint8Array> {
  const { nonce } = await client.call(client.route("challenge"), challengeRequest, { deviceID: device.deviceID }, challengeReply);

  return new Uint8Array(nonce);
}

export async function answerChallenge(client: Client, device: Device, nonce: Bytes): Promise<Reply> {
  const signature = await device.sign(authMessage(client.library, nonce));

  return client.send(client.route("session"), stringifyJson(sessionRequest, { deviceID: device.deviceID, nonce, signature }));
}

export function refusalOf(reply: Reply): Refused {
  return { status: reply.status, body: parseJson(errorReply, reply.text) };
}

export class Client {
  readonly base: string;
  readonly library: LibraryID;
  token: SessionToken | null = null;

  constructor(base: string, library: LibraryID) {
    this.base = base;
    this.library = library;
  }

  send(route: Route, body?: string | Uint8Array): Promise<Reply> {
    return sendRoute(this.base, route, body, this.token);
  }

  async call<T, R>(route: Route, request: Codec<T> | null, value: T | null, replyCodec: Codec<R>): Promise<R> {
    const reply = await this.send(route, request === null || value === null ? undefined : stringifyJson(request, value));

    if (reply.status !== 200) {
      throw new Error(`${endpoint(route).path} answered ${String(reply.status)} ${reply.text}`);
    }

    return parseJson(replyCodec, reply.text);
  }

  async refused(route: Route, body?: string | Uint8Array): Promise<Refused> {
    return refusalOf(await this.send(route, body));
  }

  route(kind: LibraryAction): Route {
    return { kind, libraryID: this.library };
  }

  claim(device: Device, verifier: Bytes): Promise<LibraryReply> {
    return this.call(this.route("claimLibrary"), claimLibraryRequest, { device: device.registration(), verifier }, libraryReply);
  }

  async signIn(device: Device): Promise<SessionToken> {
    const { nonce } = await this.call(this.route("challenge"), challengeRequest, { deviceID: device.deviceID }, challengeReply);
    const signature = await device.sign(authMessage(this.library, nonce));
    const session = await this.call(this.route("session"), sessionRequest, { deviceID: device.deviceID, nonce, signature }, sessionReply);

    this.token = session.token;

    return session.token;
  }

  push(batch: PushRequest): Promise<PushReply> {
    return this.call(this.route("push"), pushRequest, batch, pushReply);
  }

  pull(cursor: Cursor): Promise<PullReply> {
    return this.call(this.route("pull"), pullRequest, { cursor }, pullReply);
  }

  fetchRecords(request: FetchRequest): Promise<FetchReply> {
    return this.call(this.route("fetchRecords"), fetchRequest, request, fetchReply);
  }
}

export interface Linked {
  readonly client: Client;
  readonly device: Device;
  readonly verifier: Uint8Array;
}

export function recoverySecret(counter: number): Uint8Array {
  return bytesOf(`recovery-${String(counter)}`.padEnd(32, "."));
}

export async function claimedLibrary(base: string, recovery: Bytes = recoverySecret(0)): Promise<Linked> {
  const client = new Client(base, newLibraryID());
  const device = await Device.create("first");
  const verifier = await sha256(recovery);

  await client.claim(device, verifier);
  await client.signIn(device);

  return { client, device, verifier };
}

export interface AdmittedDevice {
  readonly client: Client;
  readonly device: Device;
}

export async function admitDevice(linked: Linked, label = "second"): Promise<AdmittedDevice> {
  const device = await Device.create(label);
  const client = new Client(linked.client.base, linked.client.library);
  const { counter } = await client.call(client.route("recoveryCounter"), null, null, recoveryCounterReply);

  await client.call(
    client.route("recover"),
    recoverRequest,
    { device: device.registration(), proof: recoverySecret(counter), nextVerifier: await sha256(recoverySecret(counter + 1)) },
    recoveryCounterReply,
  );
  await client.signIn(device);

  return { client, device };
}
