const alphabet = new TextEncoder().encode("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_");

const values = new Int16Array(256).fill(-1);

for (const [index, code] of alphabet.entries()) {
  values[code] = index;
}

function digit(code: number): number {
  return alphabet[code & 63] ?? 0;
}

export function encodeBase64Url(input: Readonly<Uint8Array>): string {
  const whole = input.length - (input.length % 3);
  const remainder = input.length - whole;
  const output = new Uint8Array((whole / 3) * 4 + (remainder === 0 ? 0 : remainder + 1));
  let written = 0;

  for (let index = 0; index < whole; index += 3) {
    const triple = ((input[index] ?? 0) << 16) | ((input[index + 1] ?? 0) << 8) | (input[index + 2] ?? 0);

    output[written] = digit(triple >> 18);
    output[written + 1] = digit(triple >> 12);
    output[written + 2] = digit(triple >> 6);
    output[written + 3] = digit(triple);
    written += 4;
  }

  if (remainder > 0) {
    const triple = ((input[whole] ?? 0) << 16) | ((input[whole + 1] ?? 0) << 8);

    output[written] = digit(triple >> 18);
    output[written + 1] = digit(triple >> 12);

    if (remainder === 2) {
      output[written + 2] = digit(triple >> 6);
    }
  }

  return new TextDecoder().decode(output);
}

export function decodeBase64Url(input: string): Uint8Array | null {
  const ascii = new TextEncoder().encode(input);

  if (ascii.length !== input.length || ascii.length % 4 === 1) {
    return null;
  }

  const output = new Uint8Array(Math.floor((ascii.length * 3) / 4));
  const whole = ascii.length - (ascii.length % 4);
  let invalid = 0;
  let written = 0;

  for (let index = 0; index < whole; index += 4) {
    const first = values[ascii[index] ?? 0] ?? -1;
    const second = values[ascii[index + 1] ?? 0] ?? -1;
    const third = values[ascii[index + 2] ?? 0] ?? -1;
    const fourth = values[ascii[index + 3] ?? 0] ?? -1;
    const quad = (first << 18) | (second << 12) | (third << 6) | fourth;

    invalid |= first | second | third | fourth;
    output[written] = quad >> 16;
    output[written + 1] = quad >> 8;
    output[written + 2] = quad;
    written += 3;
  }

  const tail = invalid < 0 ? null : decodeTail(ascii, whole);

  if (tail === null) {
    return null;
  }

  output.set(tail, written);

  return output;
}

function decodeTail(ascii: Readonly<Uint8Array>, start: number): readonly number[] | null {
  const remaining = ascii.length - start;

  if (remaining === 0) {
    return [];
  }

  const first = values[ascii[start] ?? 0] ?? -1;
  const second = values[ascii[start + 1] ?? 0] ?? -1;
  const third = remaining === 3 ? (values[ascii[start + 2] ?? 0] ?? -1) : 0;

  if ((first | second | third) < 0 || (remaining === 2 ? second & 15 : third & 3) !== 0) {
    return null;
  }

  const head = (first << 2) | (second >> 4);

  return remaining === 3 ? [head, ((second & 15) << 4) | (third >> 2)] : [head];
}
