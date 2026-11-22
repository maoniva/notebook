import type { webcrypto } from "node:crypto";

import { type Bytes, type DeviceID, deviceIDFor, type DeviceRegistration } from "../../src/Protocol/index.ts";

import { bytesOf } from "./Bytes.ts";

export class Device {
  readonly deviceID: DeviceID;
  readonly signPub: Uint8Array;
  readonly label: Uint8Array;
  readonly #privateKey: webcrypto.CryptoKey;

  private constructor(deviceID: DeviceID, signPub: Uint8Array, privateKey: webcrypto.CryptoKey, label: string) {
    this.deviceID = deviceID;
    this.signPub = signPub;
    this.#privateKey = privateKey;
    this.label = bytesOf(label);
  }

  static async create(label = "device"): Promise<Device> {
    const keys = await crypto.subtle.generateKey({ name: "ECDSA", namedCurve: "P-256" }, false, ["sign", "verify"]);
    const signPub = new Uint8Array(await crypto.subtle.exportKey("spki", keys.publicKey));

    return new Device(await deviceIDFor(signPub), signPub, keys.privateKey, label);
  }

  registration(): DeviceRegistration {
    return { deviceID: this.deviceID, label: this.label, signPub: this.signPub };
  }

  async sign(message: Bytes): Promise<Uint8Array> {
    return new Uint8Array(await crypto.subtle.sign({ name: "ECDSA", hash: "SHA-256" }, this.#privateKey, new Uint8Array(message)));
  }
}
