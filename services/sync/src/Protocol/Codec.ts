import { decodeBase64Url, encodeBase64Url } from "./Base64Url.ts";

export type Json = string | number | boolean | null | readonly Json[] | JsonFields;

export interface JsonFields {
  readonly [key: string]: Json;
}

export type Bytes = Readonly<Uint8Array>;

export class ProtocolError extends Error {
  override readonly name = "ProtocolError";
}

export interface Codec<T> {
  readonly decode: (value: Json | undefined, path: string) => T;
  readonly encode: (value: T) => Json;
}

export type Fields<T> = { readonly [K in keyof T & string]-?: Codec<T[K]> };

function isText(value: unknown): value is string {
  return Object(value) !== value && String(value) === value;
}

function isFields(value: unknown): value is JsonFields {
  return value instanceof Object && !Array.isArray(value);
}

function isJson(value: unknown, depth: number): value is Json {
  if (value === null || value === true || value === false || isText(value) || Number.isFinite(value)) {
    return true;
  }

  if (depth > 16) {
    return false;
  }

  if (Array.isArray(value)) {
    return value.every((item) => isJson(item, depth + 1));
  }

  return isFields(value) && Object.values(value).every((item) => isJson(item, depth + 1));
}

export function parseJson<T>(codec: Codec<T>, body: string): T {
  let value: unknown;

  try {
    value = JSON.parse(body);
  } catch {
    throw new ProtocolError("body is not JSON");
  }

  if (!isJson(value, 0)) {
    throw new ProtocolError("body is not plain JSON");
  }

  return codec.decode(value, "$");
}

export function stringifyJson<T>(codec: Codec<T>, value: NoInfer<T>): string {
  return JSON.stringify(codec.encode(value));
}

function isJsonFields(value: Json | undefined): value is JsonFields {
  return value instanceof Object && !Array.isArray(value);
}

export function fieldsAt(value: Json | undefined, path: string): JsonFields {
  if (!isJsonFields(value)) {
    throw new ProtocolError(`${path} must be an object`);
  }

  return value;
}

export function tagAt(value: Json | undefined, tag: string, path: string): string {
  const tagValue = fieldsAt(value, path)[tag];

  if (!isText(tagValue)) {
    throw new ProtocolError(`${path}.${tag} must be text`);
  }

  return tagValue;
}

function hasEveryField<T>(value: unknown, fields: Fields<T>): value is T {
  return isFields(value) && Object.keys(fields).every((key) => key in value);
}

function fieldNames<T>(fields: Fields<T>): readonly (keyof T & string)[] {
  return Object.keys(fields).filter((key): key is keyof T & string => key in fields);
}

export function struct<T>(fields: Fields<T>): Codec<T> {
  const names = fieldNames(fields);

  return {
    decode(value, path) {
      const input = fieldsAt(value, path);
      const extra = Object.keys(input).find((key) => !Object.hasOwn(fields, key));

      if (extra !== undefined) {
        throw new ProtocolError(`${path}.${extra} is not allowed`);
      }

      const output = Object.fromEntries(names.map((name) => [name, fields[name].decode(input[name], `${path}.${name}`)]));

      if (!hasEveryField(output, fields)) {
        throw new ProtocolError(`${path} is incomplete`);
      }

      return output;
    },
    encode(value) {
      return Object.fromEntries(names.map((name) => [name, fields[name].encode(value[name])]));
    },
  };
}

export function text<T extends string>(isValid: (value: string) => value is T, description: string): Codec<T> {
  return {
    decode(value, path) {
      if (!isText(value) || !isValid(value)) {
        throw new ProtocolError(`${path} must be ${description}`);
      }

      return value;
    },
    encode: (value) => value,
  };
}

export function literal<T extends string>(expected: T): Codec<T> {
  return {
    decode(value, path) {
      if (value !== expected) {
        throw new ProtocolError(`${path} must be "${expected}"`);
      }

      return expected;
    },
    encode: (value) => value,
  };
}

export function integer(minimum: number, maximum: number): Codec<number> {
  return {
    decode(value, path) {
      if (!Number.isSafeInteger(value) || Number(value) < minimum || Number(value) > maximum) {
        throw new ProtocolError(`${path} must be an integer from ${String(minimum)} to ${String(maximum)}`);
      }

      return Number(value);
    },
    encode: (value) => value,
  };
}

export const flag: Codec<boolean> = {
  decode(value, path) {
    if (value !== true && value !== false) {
      throw new ProtocolError(`${path} must be true or false`);
    }

    return value;
  },
  encode: (value) => value,
};

export const accepted: Codec<true> = {
  decode(value, path) {
    if (value !== true) {
      throw new ProtocolError(`${path} must be true`);
    }

    return value;
  },
  encode: (value) => value,
};

export function bytes(minimum: number, maximum: number): Codec<Bytes> {
  const longest = Math.ceil((maximum * 4) / 3);

  return {
    decode(value, path) {
      const decoded = isText(value) && value.length <= longest ? decodeBase64Url(value) : null;

      if (decoded === null || decoded.length < minimum || decoded.length > maximum) {
        throw new ProtocolError(`${path} must be base64url of ${String(minimum)} to ${String(maximum)} bytes`);
      }

      return decoded;
    },
    encode: (value) => encodeBase64Url(value),
  };
}

export function nullable<T>(codec: Codec<T>): Codec<T | null> {
  return {
    decode: (value, path) => (value === null ? null : codec.decode(value, path)),
    encode: (value) => (value === null ? null : codec.encode(value)),
  };
}

export function list<T>(codec: Codec<T>, maximum: number): Codec<readonly T[]> {
  return {
    decode(value, path) {
      if (!Array.isArray(value) || value.length > maximum) {
        throw new ProtocolError(`${path} must be a list of at most ${String(maximum)} items`);
      }

      return value.map((item: Json, index) => codec.decode(item, `${path}[${String(index)}]`));
    },
    encode: (value) => value.map((item) => codec.encode(item)),
  };
}
