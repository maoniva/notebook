import { type Codec, integer, literal, ProtocolError, struct, tagAt, text } from "./Codec.ts";
import { generation } from "./Records.ts";

export type PlainErrorCode =
  | "notFound"
  | "unauthorized"
  | "notLinked"
  | "cursorExpired"
  | "tooLarge"
  | "libraryExists"
  | "quotaExceeded"
  | "internal";

export type ErrorCode = PlainErrorCode | "badRequest" | "generationMismatch" | "retry";

export interface PlainError {
  readonly error: PlainErrorCode;
}

export interface BadRequestError {
  readonly error: "badRequest";
  readonly message: string;
}

export interface GenerationMismatchError {
  readonly error: "generationMismatch";
  readonly generation: number;
}

export interface RetryError {
  readonly error: "retry";
  readonly retryAfter: number;
}

export type ErrorReply = PlainError | BadRequestError | GenerationMismatchError | RetryError;

export const errorStatus: Readonly<Record<ErrorCode, number>> = {
  badRequest: 400,
  unauthorized: 401,
  notLinked: 401,
  notFound: 404,
  generationMismatch: 409,
  libraryExists: 409,
  cursorExpired: 410,
  tooLarge: 413,
  retry: 429,
  internal: 500,
  quotaExceeded: 507,
};

const plainCodes: readonly PlainErrorCode[] = [
  "notFound",
  "unauthorized",
  "notLinked",
  "cursorExpired",
  "tooLarge",
  "libraryExists",
  "quotaExceeded",
  "internal",
];

function isPlainErrorCode(value: string): value is PlainErrorCode {
  return plainCodes.some((code) => code === value);
}

const messageUnits = 500;

function isMessage(value: string): value is string {
  return value.length <= messageUnits;
}

export function fittedMessage(message: string): string {
  let fitted = "";

  for (const character of message) {
    if (fitted.length + character.length > messageUnits) {
      break;
    }

    fitted += character;
  }

  return fitted;
}

const plainError = struct<PlainError>({ error: text(isPlainErrorCode, "an error code") });

const badRequestError = struct<BadRequestError>({ error: literal("badRequest"), message: text(isMessage, "a message") });

const generationMismatchError = struct<GenerationMismatchError>({ error: literal("generationMismatch"), generation });

const retryError = struct<RetryError>({ error: literal("retry"), retryAfter: integer(1, 86_400) });

export const errorReply: Codec<ErrorReply> = {
  decode(value, path) {
    const code = tagAt(value, "error", path);

    if (code === "badRequest") {
      return badRequestError.decode(value, path);
    }

    if (code === "generationMismatch") {
      return generationMismatchError.decode(value, path);
    }

    if (code === "retry") {
      return retryError.decode(value, path);
    }

    if (!isPlainErrorCode(code)) {
      throw new ProtocolError(`${path}.error is unknown`);
    }

    return plainError.decode(value, path);
  },
  encode(value) {
    if (value.error === "badRequest") {
      return badRequestError.encode(value);
    }

    if (value.error === "retry") {
      return retryError.encode(value);
    }

    return value.error === "generationMismatch" ? generationMismatchError.encode(value) : plainError.encode(value);
  },
};
