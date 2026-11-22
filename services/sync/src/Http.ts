import { type Codec, type ErrorReply, errorReply, errorStatus, parseJson, stringifyJson } from "./Protocol/index.ts";

export class Refusal extends Error {
  readonly body: ErrorReply;

  constructor(body: ErrorReply) {
    super(body.error);
    this.body = body;
  }
}

export const notFound = new Refusal({ error: "notFound" });

export const unauthorized = new Refusal({ error: "unauthorized" });

export const quotaExceeded = new Refusal({ error: "quotaExceeded" });

export function badRequest(message: string): Refusal {
  return new Refusal({ error: "badRequest", message });
}

export function jsonReply<T>(codec: Codec<T>, value: NoInfer<T>, status = 200): Response {
  return new Response(stringifyJson(codec, value), { status, headers: { "content-type": "application/json" } });
}

export function refusalReply(refusal: Refusal): Response {
  const response = jsonReply(errorReply, refusal.body, errorStatus[refusal.body.error]);

  if (refusal.body.error === "retry") {
    response.headers.set("retry-after", String(refusal.body.retryAfter));
  }

  return response;
}

export function reply<T>(codec: Codec<T>, outcome: NoInfer<T> | Refusal): Response {
  return outcome instanceof Refusal ? refusalReply(outcome) : jsonReply(codec, outcome);
}

export async function readBody(request: Request, maximum: number): Promise<Uint8Array> {
  const declared = request.headers.get("content-length");

  if (declared !== null && !(Number(declared) <= maximum)) {
    throw new Refusal({ error: "tooLarge" });
  }

  if (request.body === null) {
    return new Uint8Array(0);
  }

  let total = 0;

  const limited = request.body.pipeThrough(
    new TransformStream<Uint8Array, Uint8Array>({
      transform(chunk, controller) {
        total += chunk.byteLength;

        if (total > maximum) {
          controller.error(new Refusal({ error: "tooLarge" }));
        } else {
          controller.enqueue(chunk);
        }
      },
    }),
  );

  try {
    return new Uint8Array(await new Response(limited).arrayBuffer());
  } catch (error) {
    throw total > maximum ? new Refusal({ error: "tooLarge" }) : error;
  }
}

export async function readText(request: Request, maximum: number): Promise<string> {
  return new TextDecoder().decode(await readBody(request, maximum));
}

export async function readJson<T>(request: Request, codec: Codec<T>, maximum: number): Promise<T> {
  return parseJson(codec, await readText(request, maximum));
}

export function withCors(response: Response): Response {
  if (response.status === 101) {
    return response;
  }

  const headers = new Headers(response.headers);

  headers.set("access-control-allow-origin", "*");
  headers.set("access-control-allow-methods", "GET, POST, PUT, DELETE, OPTIONS");
  headers.set("access-control-allow-headers", "authorization, content-type");
  headers.set("access-control-max-age", "600");

  return new Response(response.body, { status: response.status, headers });
}
