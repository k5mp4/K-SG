import assert from "node:assert/strict";
import { mkdtemp, readFile, readdir, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { createPlayground } from "./server.mjs";

const pixel =
  "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

async function start(t) {
  const store = await mkdtemp(join(tmpdir(), "k-sg-feedback-"));
  const server = createPlayground({ store });
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  t.after(async () => {
    server.closeAllConnections();
    server.close();
    await rm(store, { recursive: true });
  });
  const url = `http://127.0.0.1:${server.address().port}`;
  const post = (data, type = "application/json") =>
    fetch(url + "/feedback", {
      method: "POST",
      headers: { "content-type": type },
      body: typeof data === "string" ? data : JSON.stringify(data),
    });
  return { url, store, post };
}

test("感想と画像を保存する", async (t) => {
  const { store, post } = await start(t);
  const sent = { comment: " 使いやすい ", scene: "51-variations", tool: "select", screenshot: pixel };
  const response = await post(sent);
  assert.equal(response.status, 201);
  const { id } = await response.json();
  assert.deepEqual(await readdir(store), [id]);
  const saved = JSON.parse(await readFile(join(store, id, "feedback.json"), "utf8"));
  assert.equal(saved.comment, "使いやすい");
  assert.equal(saved.scene, "51-variations");
  const image = await readFile(join(store, id, "screenshot.png"));
  assert.equal(pixel.split(",")[1], image.toString("base64"));
  assert.equal((await post({ comment: "画像なし" })).status, 201);
});

test("受け取れない内容は保存しない", async (t) => {
  const { store, post, url } = await start(t);
  for (const bad of [
    "{",
    "null",
    { comment: " " },
    { comment: "x".repeat(4001) },
    { comment: "a", screenshot: "x" },
  ])
    assert.equal((await post(bad)).status, 400);
  const svg = "data:image/png;base64," + Buffer.from("<svg/>").toString("base64");
  assert.equal((await post({ comment: "a", screenshot: svg })).status, 400);
  assert.equal((await post({ comment: "a" }, "text/plain")).status, 415);
  assert.equal((await fetch(url + "/feedback")).status, 405);
  assert.deepEqual(await readdir(store), []);
});

test("大きすぎる送信と連続した送信を断る", async (t) => {
  const { store, post } = await start(t);
  // 本文を読み切る前に閉じるので、接続エラーになる場合もある。
  const large = await post({ comment: "a", screenshot: "x".repeat(9 * 1024 * 1024) }).catch(() => null);
  assert.ok(!large || large.status === 413);
  for (let k = 0; k < 10; k++) assert.equal((await post({ comment: "a" })).status, 201);
  assert.equal((await post({ comment: "a" })).status, 429);
  assert.equal((await readdir(store)).length, 10);
});

test("一覧にあるファイルだけを配信する", async (t) => {
  const { url } = await start(t);
  const page = await fetch(url + "/?check");
  assert.equal(page.status, 200);
  assert.match(page.headers.get("content-type"), /html/);
  for (const path of ["/server.mjs", "/build.ps1", "/..%2fREADME.md", "/feedback/", "/constructor"])
    assert.equal((await fetch(url + path)).status, 404);
});
