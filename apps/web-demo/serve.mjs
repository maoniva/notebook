// PROTOTYPE: serves the built demo on this machine alone: node serve.mjs <folder> <port>.
import { createServer } from "node:http"; import { readFile, stat } from "node:fs/promises"; import { gzipSync, brotliCompressSync, constants } from "node:zlib"; import { createHash } from "node:crypto";
const [folder, port] = process.argv.slice(2), kept = new Map();
const files = { "/": ["index.html", "text/html; charset=utf-8"], "/page.js": ["page.js", "text/javascript"], "/notebook.js": ["notebook.js", "text/javascript"], "/notebook_web_demo.wasm": ["notebook_web_demo.wasm", "application/wasm"], "/emoji.ttf": ["emoji.ttf", "font/ttf"] };
async function load([name, type]) {
  const path = `${folder}/${name}`, { mtimeMs } = await stat(path);
  if (kept.get(name)?.mtimeMs !== mtimeMs) {
    const plain = await readFile(path);
    kept.set(name, { mtimeMs, type, plain, br: brotliCompressSync(plain, { params: { [constants.BROTLI_PARAM_QUALITY]: 6 } }), gzip: gzipSync(plain), tag: `"${createHash("sha256").update(plain).digest("hex").slice(0, 16)}"` });
  }
  return kept.get(name);
}
for (const file of Object.values(files)) await load(file);
createServer(async (request, response) => {
  const file = files[new URL(request.url, "http://x").pathname];
  if (!file) return response.writeHead(404).end();
  const { type, plain, br, gzip, tag } = await load(file), head = { "content-type": type, "cache-control": "no-cache", etag: tag, vary: "accept-encoding" };
  if (request.headers["if-none-match"]?.includes(tag)) return response.writeHead(304, head).end();
  const takes = request.headers["accept-encoding"] ?? "", [body, coding] = /\bbr\b/.test(takes) ? [br, "br"] : /gzip/.test(takes) ? [gzip, "gzip"] : [plain];
  response.writeHead(200, { ...head, ...(coding && { "content-encoding": coding }), "content-length": body.length }).end(body);
}).listen(Number(port), "127.0.0.1");
