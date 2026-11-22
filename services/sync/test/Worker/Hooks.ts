interface Gate {
  reached: boolean;
  released: boolean;
}

const gates = new Map<string, Gate>();

let frozen: number | null = null;

export function now(): number {
  return frozen ?? Date.now();
}

export function freezeClock(clockMs: number | null): void {
  frozen = clockMs;
}

async function until(holds: () => boolean): Promise<void> {
  while (!holds()) {
    await scheduler.wait(1);
  }
}

export function armGate(id: string): void {
  gates.set(id, { reached: false, released: false });
}

export async function gateReached(id: string): Promise<boolean> {
  const gate = gates.get(id);

  if (gate === undefined) {
    return false;
  }

  await until(() => gate.reached);

  return true;
}

export function releaseGate(id: string): boolean {
  const gate = gates.get(id);

  if (gate === undefined) {
    return false;
  }

  gate.released = true;
  gates.delete(id);

  return true;
}

export async function hold(id: string): Promise<void> {
  const gate = gates.get(id);

  if (gate !== undefined) {
    gate.reached = true;
    await until(() => gate.released);
  }
}

export function heldBody(id: string, body: ReadableStream<Uint8Array>): ReadableStream<Uint8Array> {
  let opened = false;

  return body.pipeThrough(
    new TransformStream<Uint8Array, Uint8Array>({
      async transform(chunk, controller) {
        if (!opened) {
          opened = true;
          await hold(id);
        }

        controller.enqueue(chunk);
      },
    }),
  );
}
