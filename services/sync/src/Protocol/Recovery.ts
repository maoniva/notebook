import { bytes, type Bytes, integer, struct } from "./Codec.ts";
import { type DeviceRegistration, deviceRegistration, secretBytes } from "./Library.ts";

export interface RecoveryCounterReply {
  readonly counter: number;
}

export interface RecoverRequest {
  readonly device: DeviceRegistration;
  readonly proof: Bytes;
  readonly nextVerifier: Bytes;
}

const counter = integer(0, Number.MAX_SAFE_INTEGER);

export const recoveryCounterReply = struct<RecoveryCounterReply>({ counter });

export const recoverRequest = struct<RecoverRequest>({
  device: deviceRegistration,
  proof: bytes(secretBytes, secretBytes),
  nextVerifier: bytes(secretBytes, secretBytes),
});
