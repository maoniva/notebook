import {
  clientFrame,
  endpoint,
  type LibraryID,
  parseJson,
  pongFrame,
  type ServerFrame,
  serverFrame,
  type SessionToken,
  stringifyJson,
} from "../../src/Protocol/index.ts";

export interface Closed {
  readonly code: number;
}

export class Socket {
  readonly frames: ServerFrame[] = [];
  readonly closed: Promise<Closed>;
  readonly #socket: WebSocket;
  #read = 0;
  #wake: (() => void) | null = null;

  private constructor(socket: WebSocket) {
    this.#socket = socket;
    this.closed = new Promise((resolve) => {
      socket.addEventListener("close", (event) => {
        resolve({ code: event.code });
        this.#wake?.();
      });
    });
    socket.addEventListener("message", (event) => {
      const text = String(event.data);

      if (text !== pongFrame) {
        this.frames.push(parseJson(serverFrame, text));
        this.#wake?.();
      }
    });
  }

  static async open(base: string, library: LibraryID): Promise<Socket> {
    const url = new URL(endpoint({ kind: "socket", libraryID: library }).path, base.replace(/^http/u, "ws"));
    const socket = new WebSocket(url);

    await new Promise<void>((resolve, reject) => {
      socket.addEventListener("open", () => {
        resolve();
      });
      socket.addEventListener("error", () => {
        reject(new Error("WebSocket failed to open"));
      });
    });

    return new Socket(socket);
  }

  async next(timeout = 5000): Promise<ServerFrame> {
    const deadline = Date.now() + timeout;

    while (this.#read >= this.frames.length) {
      const remaining = deadline - Date.now();

      if (remaining <= 0) {
        throw new Error("no WebSocket frame arrived");
      }

      await new Promise<void>((resolve) => {
        this.#wake = resolve;
        setTimeout(resolve, remaining);
      });
    }

    const frame = this.frames[this.#read];

    this.#read += 1;

    if (frame === undefined) {
      throw new Error("no WebSocket frame arrived");
    }

    return frame;
  }

  hello(token: SessionToken): Promise<ServerFrame> {
    this.#socket.send(stringifyJson(clientFrame, { type: "hello", token }));

    return this.next();
  }

  sendText(text: string): void {
    this.#socket.send(text);
  }

  pong(ping: string): Promise<string> {
    return new Promise((resolve) => {
      this.#socket.addEventListener(
        "message",
        (event) => {
          resolve(String(event.data));
        },
        { once: true },
      );
      this.#socket.send(ping);
    });
  }

  close(): void {
    this.#socket.close();
  }
}
