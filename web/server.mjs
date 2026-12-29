// Playground を配信し、フィードバックを受け取って保存する。依存パッケージはない。
import { randomBytes } from "node:crypto";
import { mkdir, readFile, readdir, rename, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const MB = 1024 * 1024;
const LIMIT = {
  body: 8 * MB,
  comment: 4000,
  text: 400,
  stored: 2000,
  burst: 10,
  window: 10 * 60 * 1000,
};
const PNG = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
const PREFIX = "data:image/png;base64,";
// 一覧にないファイルは配信しない。
const script = "text/javascript; charset=utf-8";
const served = {
  "index.html": "text/html; charset=utf-8",
  "style.css": "text/css; charset=utf-8",
  "app.js": script,
  "canvas.js": script,
  "panels.js": script,
  "review.js": script,
  "feedback.js": script,
  "fonts.js": script,
  "typing.js": script,
  "scenes.json": "application/json; charset=utf-8",
  "playground.wasm": "application/wasm",
};
class Refused extends Error {
  constructor(status, message) {
    super(message);
    this.status = status;
  }
}

async function body(request) {
  const chunks = [];
  let size = 0;
  for await (const chunk of request) {
    size += chunk.length;
    if (size > LIMIT.body) throw new Refused(413, "too large");
    chunks.push(chunk);
  }
  return Buffer.concat(chunks).toString("utf8");
}
function parse(text) {
  let data;
  try {
    data = JSON.parse(text);
  } catch {
    throw new Refused(400, "not JSON");
  }
  const comment = typeof data?.comment === "string" ? data.comment.trim() : "";
  if (!comment || comment.length > LIMIT.comment) throw new Refused(400, "comment");
  const short = (v) => (typeof v === "string" ? v.slice(0, LIMIT.text) : null);
  const viewport = Array.isArray(data.viewport) ? data.viewport.slice(0, 3).map(Number) : null;
  let image = null;
  if (data.screenshot != null) {
    if (typeof data.screenshot !== "string" || !data.screenshot.startsWith(PREFIX))
      throw new Refused(400, "screenshot");
    image = Buffer.from(data.screenshot.slice(PREFIX.length), "base64");
    if (!image.subarray(0, 8).equals(PNG)) throw new Refused(400, "screenshot");
  }
  const { scene, title, tool, browser } = data;
  return {
    record: {
      comment,
      scene: short(scene),
      title: short(title),
      tool: short(tool),
      viewport,
      browser: short(browser),
      screenshot: image ? "screenshot.png" : null,
    },
    image,
  };
}

export function createPlayground({ root = import.meta.dirname, store }) {
  const recent = new Map();
  function limit(address) {
    const now = Date.now();
    for (const [key, times] of recent) if (now - times.at(-1) > LIMIT.window) recent.delete(key);
    const times = (recent.get(address) ?? []).filter((t) => now - t < LIMIT.window);
    if (times.length >= LIMIT.burst) throw new Refused(429, "too many");
    recent.set(address, [...times, now]);
  }
  async function receive(request) {
    // JSON 以外を断ると、ほかのサイトのフォームからは送れない。
    if (!request.headers["content-type"]?.startsWith("application/json"))
      throw new Refused(415, "JSON only");
    if (Number(request.headers["content-length"]) > LIMIT.body) throw new Refused(413, "too large");
    const { record, image } = parse(await body(request));
    limit(request.socket.remoteAddress);
    await mkdir(store, { recursive: true });
    if ((await readdir(store)).length >= LIMIT.stored) throw new Refused(507, "full");
    const received = new Date().toISOString();
    const id =
      received.slice(0, 19).replaceAll(/[-:]/g, "").replace("T", "-") +
      "-" +
      randomBytes(3).toString("hex");
    // 途中で止まっても、書きかけの記録が正しい記録に見えないようにする。
    const draft = join(store, "." + id);
    try {
      await mkdir(draft);
      if (image) await writeFile(join(draft, "screenshot.png"), image);
      await writeFile(
        join(draft, "feedback.json"),
        JSON.stringify({ id, received, ...record }, null, 2) + "\n",
      );
      await rename(draft, join(store, id));
    } catch (error) {
      await rm(draft, { recursive: true, force: true });
      throw error;
    }
    return id;
  }
  async function handle(request, response) {
    const { pathname } = new URL(request.url, "http://localhost");
    if (pathname === "/feedback") {
      if (request.method !== "POST") throw new Refused(405, "POST only");
      const id = await receive(request);
      response.writeHead(201, { "content-type": "application/json" });
      return response.end(JSON.stringify({ id }));
    }
    if (request.method !== "GET" && request.method !== "HEAD") throw new Refused(405, "GET only");
    const name = pathname === "/" ? "index.html" : pathname.slice(1);
    if (!Object.hasOwn(served, name)) throw new Refused(404, "not found");
    const data = await readFile(join(root, name));
    response.writeHead(200, {
      "content-type": served[name],
      "content-length": data.length,
      "cache-control": "no-cache",
      "x-content-type-options": "nosniff",
    });
    response.end(request.method === "HEAD" ? undefined : data);
  }
  return createServer((request, response) =>
    handle(request, response).catch((error) => {
      if (!(error instanceof Refused)) console.error(error);
      if (response.headersSent) return response.destroy();
      const status = error.status ?? 500;
      // 読み残した本文を待たずに接続を閉じる。
      response.writeHead(status, { "content-type": "text/plain; charset=utf-8", connection: "close" });
      response.end(status === 500 ? "error" : error.message);
    }),
  );
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const {
    HOST = "127.0.0.1",
    PORT = "7812",
    FEEDBACK_DIR = join(import.meta.dirname, "../feedback"),
  } = process.env;
  const store = resolve(FEEDBACK_DIR);
  createPlayground({ store }).listen(+PORT, HOST, () =>
    console.log(`http://${HOST}:${PORT}/  フィードバックの保存先: ${store}`),
  );
}
