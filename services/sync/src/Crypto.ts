import type { Bytes } from "./Protocol/index.ts";

export function randomBytes(count: number): Uint8Array {
  return crypto.getRandomValues(new Uint8Array(count));
}

export async function sha256(input: Bytes): Promise<Uint8Array> {
  return new Uint8Array(await crypto.subtle.digest("SHA-256", new Uint8Array(input)));
}

export function sameBytes(left: Bytes, right: Bytes): boolean {
  let difference = left.length ^ right.length;

  for (let index = 0; index < Math.max(left.length, right.length); index += 1) {
    difference |= (left[index] ?? 0) ^ (right[index] ?? 0);
  }

  return difference === 0;
}

export async function verifySignature(signPub: Bytes, signature: Bytes, message: Bytes): Promise<boolean> {
  try {
    const key = await crypto.subtle.importKey("spki", new Uint8Array(signPub), { name: "ECDSA", namedCurve: "P-256" }, false, ["verify"]);

    return await crypto.subtle.verify({ name: "ECDSA", hash: "SHA-256" }, key, new Uint8Array(signature), new Uint8Array(message));
  } catch {
    return false;
  }
}

export async function isSigningKey(signPub: Bytes): Promise<boolean> {
  try {
    await crypto.subtle.importKey("spki", new Uint8Array(signPub), { name: "ECDSA", namedCurve: "P-256" }, false, ["verify"]);

    return true;
  } catch {
    return false;
  }
}
