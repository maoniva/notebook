import type { Bytes, RecoverRequest, RecoveryCounterReply } from "./Protocol/index.ts";

import { sameBytes } from "./Crypto.ts";
import { admitDevice } from "./Devices.ts";
import { notFound, type Refusal } from "./Http.ts";

interface RecoveryRow extends Record<string, SqlStorageValue> {
  readonly counter: number;
  readonly verifier: ArrayBuffer;
}

function recoveryRow(sql: SqlStorage): RecoveryRow {
  return sql.exec<RecoveryRow>("SELECT counter, verifier FROM recovery").one();
}

export function installRecovery(sql: SqlStorage, verifier: Bytes): void {
  sql.exec("INSERT INTO recovery (counter, verifier) VALUES (0, ?)", verifier);
}

export function recoveryCounter(sql: SqlStorage): RecoveryCounterReply {
  return { counter: recoveryRow(sql).counter };
}

export function recover(sql: SqlStorage, request: RecoverRequest, proofHash: Bytes, now: number): RecoveryCounterReply | Refusal {
  const current = recoveryRow(sql);

  if (!sameBytes(proofHash, new Uint8Array(current.verifier))) {
    return notFound;
  }

  admitDevice(sql, request.device, null, now);
  sql.exec("UPDATE recovery SET counter = counter + 1, verifier = ?", request.nextVerifier);

  return { counter: current.counter + 1 };
}
