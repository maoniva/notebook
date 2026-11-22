import {
  approveRequest,
  type Bytes,
  type DeviceRegistration,
  linkClaimRequest,
  linkResultRequest,
  type OfferID,
  offerReply,
  offerRequest,
  type OfferStatusReply,
  stringifyJson,
} from "../../src/Protocol/index.ts";

import { bytesOf } from "./Bytes.ts";
import { Device } from "./Device.ts";
import { Client, type Linked, newOfferID, type Reply, sendRoute } from "./Client.ts";

export const ecdhPub = new Uint8Array(65).fill(4);

export const mac = new Uint8Array(32).fill(7);

export const wrapped = bytesOf("wrapped library key");

export async function openOffer(linked: Linked, expiresInSeconds = 600): Promise<OfferID> {
  const offerID = newOfferID();

  await linked.client.call(linked.client.route("createOffer"), offerRequest, { offerID, expiresInSeconds }, offerReply);

  return offerID;
}

export function claimOffer(base: string, offerID: OfferID, device: Device): Promise<Reply> {
  return sendRoute(base, { kind: "claimLink" }, stringifyJson(linkClaimRequest, { offerID, device: device.registration(), ecdhPub, mac }));
}

export function approve(linked: Linked, offerID: OfferID, device: Device, blob: Bytes = wrapped): Promise<Reply> {
  return linked.client.send(
    linked.client.route("approveLink"),
    stringifyJson(approveRequest, { offerID, deviceID: device.deviceID, label: device.label, ecdhPub, blob }),
  );
}

export function fetchResult(base: string, offerID: OfferID, device: Device): Promise<Reply> {
  return sendRoute(base, { kind: "linkResult" }, stringifyJson(linkResultRequest, { offerID, deviceID: device.deviceID }));
}

export interface Claim {
  readonly device: DeviceRegistration;
  readonly ecdhPub: Bytes;
  readonly mac: Bytes;
}

export function claimOf(status: OfferStatusReply): Claim | null {
  return status.state === "claimed" ? { device: status.device, ecdhPub: status.ecdhPub, mac: status.mac } : null;
}

export interface LinkedDevice {
  readonly client: Client;
  readonly device: Device;
}

export async function linkDevice(linked: Linked, label = "second"): Promise<LinkedDevice> {
  const device = await Device.create(label);
  const offerID = await openOffer(linked);

  await claimOffer(linked.client.base, offerID, device);
  await approve(linked, offerID, device);
  await fetchResult(linked.client.base, offerID, device);

  const client = new Client(linked.client.base, linked.client.library);

  await client.signIn(device);

  return { client, device };
}
