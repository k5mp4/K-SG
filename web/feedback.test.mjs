import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { mkdtemp, readFile, readdir, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { promisify } from "node:util";
import { page } from "./feedback-page.mjs";
import { createInbox } from "./feedback.mjs";

test("感想をダウンロードし、期限切れと依頼された1件を消す", async (t) => {
  const root = await mkdtemp(join(tmpdir(), "k-sg-inbox-"));
  t.after(() => rm(root, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 }));
  const target = ["--local", "--persist-to", join(root, "database")];
  const folder = join(root, "feedback");
  const wrangler = (...args) =>
    promisify(execFile)(
      process.execPath,
      ["node_modules/wrangler/bin/wrangler.js", "d1", ...args, ...target],
      { cwd: import.meta.dirname, env: { ...process.env, CI: "1" } },
    );
  await wrangler("migrations", "apply", "DB");
  const add = `INSERT INTO feedback (id, received, comment, viewport, screenshot) VALUES
    ('a', '2026-01-01T00:00:00.000Z', '引用符 '' と
改行', '[1440,900,1]', x'89504E47'),
    ('b', '2027-01-01T00:00:00.000Z', '画像なし', NULL, NULL),
    ('../c', '2027-01-01T00:00:00.000Z', '保存先の外', NULL, NULL)`;
  await wrangler("execute", "DB", "--command", add);

  const inbox = createInbox({ target, folder });
  assert.equal(await inbox.download(), 2);
  assert.deepEqual(await readdir(folder), ["a", "b"]);
  const saved = JSON.parse(await readFile(join(folder, "a", "feedback.json"), "utf8"));
  assert.equal(saved.comment, "引用符 ' と\n改行");
  assert.deepEqual(saved.viewport, [1440, 900, 1]);
  assert.equal((await readFile(join(folder, "a", "screenshot.png"))).toString("hex"), "89504e47");
  assert.deepEqual(await readdir(join(folder, "b")), ["feedback.json"]);
  assert.equal(await inbox.download(), 0);
  const html = await readFile(await inbox.writePage("手元"), "utf8");
  assert.ok(html.includes('src="a/screenshot.png"'));
  assert.ok(!html.includes('src="b/screenshot.png"'));
  await rm(join(folder, "index.html"));

  assert.equal(await inbox.expire(new Date("2027-06-01T00:00:00Z")), 1);
  assert.deepEqual(await readdir(folder), ["b"]);
  assert.equal(await inbox.remove("b"), true);
  assert.deepEqual(await readdir(folder), []);
  assert.equal(await inbox.remove("b"), false);
  await assert.rejects(inbox.remove("b' OR 1=1 --"));
});

test("届いた感想の文字をタグとして扱わない", () => {
  const evil = `"'><img src=x onerror=alert(1)></script><script>alert(1)</script>`;
  const record = { id: "a", received: "2026-01-01T00:00:00.000Z", screenshot: "screenshot.png" };
  for (const key of ["comment", "scene", "title", "tool", "browser"]) record[key] = evil;
  const html = page([record], "手元");
  assert.ok(!html.includes("<img src=x"));
  assert.ok(!html.includes('"\'>'));
  assert.equal(html.match(/<script>/g).length, 1);
  assert.equal(html.match(/<\/script>/g).length, 1);
});
