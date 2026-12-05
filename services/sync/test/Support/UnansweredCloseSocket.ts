import { connect, type Socket as TcpSocket } from "node:net";

import { endpoint, type LibraryID } from "../../src/Protocol/index.ts";

const textOpcode = 0x1;

const closeOpcode = 0x8;

const frameWaitMs = 5000;

export interface ReceivedFrame {
  readonly opcode: number;
  readonly payload: Buffer;
}

function maskedTextFrame(text: string): Buffer {
  const payload = Buffer.from(text);

  if (payload.length > 125) {
    throw new RangeError("a frame this socket sends holds at most 125 bytes");
  }

  const mask = Buffer.from(crypto.getRandomValues(new Uint8Array(4)));
  const masked = payload.map((byte, index) => byte ^ (mask[index % 4] ?? 0));

  return Buffer.concat([Buffer.from([0x80 | textOpcode, 0x80 | payload.length]), mask, masked]);
}

function framesIn(buffer: Buffer): { readonly frames: readonly ReceivedFrame[]; readonly rest: Buffer } {
  const frames: ReceivedFrame[] = [];
  let frameStart = 0;

  while (frameStart + 2 <= buffer.length) {
    const opcode = (buffer[frameStart] ?? 0) & 0x0f;
    const shortPayloadLength = (buffer[frameStart + 1] ?? 0) & 0x7f;
    const headerBytes = shortPayloadLength === 126 ? 4 : 2;

    if (shortPayloadLength === 127 || frameStart + headerBytes > buffer.length) {
      break;
    }

    const payloadLength = shortPayloadLength === 126 ? buffer.readUInt16BE(frameStart + 2) : shortPayloadLength;

    if (frameStart + headerBytes + payloadLength > buffer.length) {
      break;
    }

    frames.push({ opcode, payload: buffer.subarray(frameStart + headerBytes, frameStart + headerBytes + payloadLength) });
    frameStart += headerBytes + payloadLength;
  }

  return { frames, rest: buffer.subarray(frameStart) };
}

export class UnansweredCloseSocket {
  readonly #tcp: TcpSocket;
  readonly #frames: ReceivedFrame[] = [];
  #pending: Buffer = Buffer.alloc(0);
  #wake: (() => void) | null = null;

  private constructor(tcp: TcpSocket) {
    this.#tcp = tcp;
    tcp.on("data", (chunk: Buffer) => {
      const { frames, rest } = framesIn(Buffer.concat([this.#pending, chunk]));

      this.#pending = rest;
      this.#frames.push(...frames);
      this.#wake?.();
    });
  }

  static async open(base: string, library: LibraryID): Promise<UnansweredCloseSocket> {
    const url = new URL(base);
    const tcp = connect(Number(url.port), url.hostname);
    const handshakeKey = Buffer.from(crypto.getRandomValues(new Uint8Array(16))).toString("base64");
    const path = endpoint({ kind: "socket", libraryID: library }).path;

    await new Promise<void>((resolve, reject) => {
      tcp.once("connect", resolve);
      tcp.once("error", reject);
    });
    tcp.write(`GET ${path} HTTP/1.1\r\nHost: ${url.host}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: ${handshakeKey}\r\nSec-WebSocket-Version: 13\r\n\r\n`);

    const upgradeBytes = await new Promise<Buffer>((resolve) => {
      let received = Buffer.alloc(0);
      const read = (chunk: Buffer): void => {
        received = Buffer.concat([received, chunk]);

        if (received.includes("\r\n\r\n")) {
          tcp.off("data", read);
          resolve(received);
        }
      };

      tcp.on("data", read);
    });
    const upgradeEnd = upgradeBytes.indexOf("\r\n\r\n") + 4;

    if (!upgradeBytes.subarray(0, upgradeEnd).toString().startsWith("HTTP/1.1 101")) {
      throw new Error(`the WebSocket upgrade was refused: ${upgradeBytes.subarray(0, upgradeEnd).toString()}`);
    }

    const socket = new UnansweredCloseSocket(tcp);

    tcp.emit("data", upgradeBytes.subarray(upgradeEnd));

    return socket;
  }

  sendText(text: string): void {
    this.#tcp.write(maskedTextFrame(text));
  }

  async untilClosedByServer(): Promise<readonly string[]> {
    const deadline = Date.now() + frameWaitMs;

    while (!this.#frames.some((frame) => frame.opcode === closeOpcode)) {
      const remaining = deadline - Date.now();

      if (remaining <= 0) {
        throw new Error("the server never sent a close frame");
      }

      await new Promise<void>((resolve) => {
        this.#wake = resolve;
        setTimeout(resolve, remaining);
      });
    }

    return this.#frames.filter((frame) => frame.opcode === textOpcode).map((frame) => frame.payload.toString());
  }

  destroy(): void {
    this.#tcp.destroy();
  }
}
