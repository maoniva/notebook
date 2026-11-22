import { decodeBase64Url } from "./Base64Url.ts";
import { text } from "./Codec.ts";

declare const libraryIDBrand: unique symbol;

declare const deviceIDBrand: unique symbol;

declare const offerIDBrand: unique symbol;

declare const blobKeyBrand: unique symbol;

declare const sessionTokenBrand: unique symbol;

declare const recordNameBrand: unique symbol;

declare const recordKindBrand: unique symbol;

declare const writerBrand: unique symbol;

export type LibraryID = string & { readonly [libraryIDBrand]: true };

export type DeviceID = string & { readonly [deviceIDBrand]: true };

export type OfferID = string & { readonly [offerIDBrand]: true };

export type BlobKey = string & { readonly [blobKeyBrand]: true };

export type SessionToken = string & { readonly [sessionTokenBrand]: true };

export type RecordName = string & { readonly [recordNameBrand]: true };

export type RecordKind = string & { readonly [recordKindBrand]: true };

export type Writer = string & { readonly [writerBrand]: true };

function encodesBytes(value: string, count: number): boolean {
  return value.length === Math.ceil((count * 4) / 3) && decodeBase64Url(value)?.length === count;
}

export function isLibraryID(value: string): value is LibraryID {
  return encodesBytes(value, 16);
}

export function isDeviceID(value: string): value is DeviceID {
  return encodesBytes(value, 32);
}

export function isOfferID(value: string): value is OfferID {
  return encodesBytes(value, 16);
}

export function isBlobKey(value: string): value is BlobKey {
  return encodesBytes(value, 16);
}

export function isSessionToken(value: string): value is SessionToken {
  return encodesBytes(value, 32);
}

export function isRecordName(value: string): value is RecordName {
  return /^[A-Za-z0-9][A-Za-z0-9._:-]{0,159}$/u.test(value);
}

export function isRecordKind(value: string): value is RecordKind {
  return /^[a-z][a-z0-9]{0,15}$/u.test(value);
}

export function isWriter(value: string): value is Writer {
  return /^[A-Za-z0-9._:-]{1,64}$/u.test(value);
}

export const libraryID = text(isLibraryID, "a library ID");

export const deviceID = text(isDeviceID, "a device ID");

export const offerID = text(isOfferID, "an offer ID");

export const blobKey = text(isBlobKey, "a blob key");

export const sessionToken = text(isSessionToken, "a session token");

export const recordName = text(isRecordName, "a record name");

export const recordKind = text(isRecordKind, "a record kind");

export const writer = text(isWriter, "a writer");
