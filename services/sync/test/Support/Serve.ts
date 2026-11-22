import { removeState, startServer, stateDirectory } from "./Server.ts";

const persist = await stateDirectory();

const server = await startServer({ persist, port: Number(process.env["NOTEBOOK_SYNC_PORT"] ?? "0") });

async function stop(): Promise<void> {
  await server.miniflare.dispose();
  await removeState(persist);
  process.exit(0);
}

process.on("SIGTERM", () => { void stop(); });

process.on("SIGINT", () => { void stop(); });

process.stdout.write(`sync service on ${server.base}\n`);
