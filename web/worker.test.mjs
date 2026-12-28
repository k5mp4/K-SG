import assert from "node:assert/strict";
import { test } from "node:test";
import { createTestHarness } from "wrangler";

const png = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==",
  "base64",
);

/** 手元の D1 とは別の、空のデータベースで Worker を動かす。 */
async function start(t) {
  const server = createTestHarness({
    root: import.meta.dirname,
    workers: [{ configPath: "wrangler.jsonc" }],
  });
  t.after(() => server.close());
  const { origin } = (await server.listen()).url;
  const worker = server.getWorker();
  await worker.applyD1Migrations("DB");
  const { DB } = await worker.getEnv();
  let sender = 0;
  // from を省くと毎回ちがう相手として送り、回数制限にかからないようにする。
  const post = (about, image, { from = `192.0.2.${++sender}`, ...headers } = {}) => {
    const form = new FormData();
    form.set("about", typeof about === "string" ? about : JSON.stringify(about));
    if (image) form.set("screenshot", typeof image === "string" ? image : new Blob([image]));
    return fetch(origin + "/feedback", {
      method: "POST",
      headers: { origin, "cf-connecting-ip": from, ...headers },
      body: form,
    });
  };
  const rows = async () =>
    (await DB.prepare("SELECT *, hex(screenshot) AS screenshot FROM feedback").run()).results;
  return { origin, worker, DB, post, rows };
}

test("感想と画像を保存する", async (t) => {
  const { post, rows } = await start(t);
  const about = { comment: " 使いやすい ", scene: "51-variations", tool: "select" };
  const response = await post({ ...about, viewport: [1440, 900, 1.5] }, png);
  assert.equal(response.status, 201);
  const { id } = await response.json();
  const [row, ...others] = await rows();
  assert.equal(others.length, 0);
  assert.equal(row.id, id);
  assert.equal(row.comment, "使いやすい");
  assert.equal(row.scene, "51-variations");
  assert.equal(row.title, null);
  assert.equal(row.viewport, "[1440,900,1.5]");
  assert.equal(row.screenshot, png.toString("hex").toUpperCase());
  assert.equal((await post({ comment: "画像なし" })).status, 201);
  const large = Buffer.concat([png, Buffer.alloc(990_000 - png.length)]);
  assert.equal((await post({ comment: "上限の大きさ" }, large)).status, 201);
  assert.equal((await rows()).length, 3);
});

test("受け取れない内容は保存しない", async (t) => {
  const { origin, post, rows } = await start(t);
  for (const bad of ["{", "null", { comment: " " }, { comment: "x".repeat(4001) }])
    assert.equal((await post(bad)).status, 400);
  assert.equal((await post({ comment: "a" }, "x")).status, 400);
  assert.equal((await post({ comment: "a" }, Buffer.from("<svg/>"))).status, 400);
  for (const size of [990_001, 2_000_000])
    assert.equal((await post({ comment: "a" }, Buffer.concat([png], size))).status, 413);
  const other = { origin: "https://example.com" };
  assert.equal((await post({ comment: "a" }, null, other)).status, 403);
  const json = { method: "POST", headers: { origin }, body: "{}" };
  assert.equal((await fetch(origin + "/feedback", json)).status, 400);
  assert.equal((await fetch(origin + "/feedback")).status, 405);
  assert.deepEqual(await rows(), []);
});

test("連続した送信を相手ごとに断る", async (t) => {
  const { post, rows } = await start(t);
  const from = "198.51.100.1";
  const statuses = [];
  for (let k = 0; k < 4; k++) statuses.push((await post({ comment: "a" }, null, { from })).status);
  assert.deepEqual(statuses, [201, 201, 201, 429]);
  assert.equal((await post({ comment: "a" })).status, 201);
  assert.equal((await rows()).length, 4);
});

test("件数の上限で受け付けを止める", async (t) => {
  const { DB, post } = await start(t);
  await DB.prepare(
    `WITH RECURSIVE n(k) AS (SELECT 1 UNION ALL SELECT k + 1 FROM n WHERE k < 1999)
      INSERT INTO feedback (id, received, comment) SELECT k, '', '' FROM n`,
  ).run();
  assert.equal((await post({ comment: "a" })).status, 201);
  assert.equal((await post({ comment: "a" })).status, 507);
});

test("1年を過ぎた感想だけを消す", async (t) => {
  const { worker, DB, rows } = await start(t);
  const add = DB.prepare("INSERT INTO feedback (id, received, comment) VALUES (?, ?, '')");
  await DB.batch([
    add.bind("old", "2027-03-01T17:59:59.999Z"),
    add.bind("new", "2027-03-01T18:00:00.000Z"),
  ]);
  const scheduledTime = new Date("2028-03-01T18:00:00Z");
  assert.equal((await worker.scheduled({ cron: "0 18 * * *", scheduledTime })).outcome, "ok");
  assert.deepEqual((await rows()).map((row) => row.id), ["new"]);
});

test("public の中だけを配信する", async (t) => {
  const { origin } = await start(t);
  const page = await fetch(origin + "/?check");
  assert.equal(page.status, 200);
  assert.match(page.headers.get("content-type"), /html/);
  assert.equal(page.headers.get("x-content-type-options"), "nosniff");
  for (const path of [
    "/worker.js",
    "/wrangler.jsonc",
    "/migrations/0001_feedback.sql",
    "/..%2fworker.js",
    "/_headers",
    "/feedback/",
  ])
    assert.equal((await fetch(origin + path)).status, 404);
});
