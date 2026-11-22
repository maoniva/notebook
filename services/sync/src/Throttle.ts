import type { DeviceID } from "./Protocol/index.ts";

interface Window {
  readonly start: number;
  count: number;
}

export class Throttle {
  readonly #windows = new Map<DeviceID, Window>();
  readonly #requests: number;
  readonly #windowMs: number;

  constructor(requests: number, windowMs: number) {
    this.#requests = requests;
    this.#windowMs = windowMs;
  }

  retryAfter(device: DeviceID, now: number): number | null {
    const window = this.#windows.get(device);

    if (window === undefined || now - window.start >= this.#windowMs) {
      this.#windows.set(device, { start: now, count: 1 });

      return null;
    }

    if (window.count < this.#requests) {
      window.count += 1;

      return null;
    }

    return Math.max(1, Math.ceil((window.start + this.#windowMs - now) / 1000));
  }
}
