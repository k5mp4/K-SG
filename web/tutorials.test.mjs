import assert from "node:assert/strict";
import { readdir, readFile } from "node:fs/promises";
import { test } from "node:test";
import { catalog } from "./public/tutorials.js";

const { genres, tutorials } = catalog(await readFile(new URL("../reviews/tutorials.tsv", import.meta.url), "utf8"));

test("旧 URL と統合後の台本を重複なく登録する", async () => {
  const folder = new URL("../reviews/", import.meta.url);
  const scripts = [];
  for (const file of (await readdir(folder)).filter((file) => file.endsWith(".review"))) {
    const lines = (await readFile(new URL(file, folder), "utf8")).split(/\r?\n/);
    // デスクトップ版だけの台本は scenes.json に入らないので、登録すると再生できない。
    if (!lines.includes("desktop")) scripts.push(file);
  }
  const order = tutorials.flatMap(([, id, aliases]) => [id, ...aliases]);
  assert.deepEqual(order.map((name) => name + ".review").sort(), scripts.sort());
  assert.equal(new Set(tutorials.map(([title]) => title)).size, tutorials.length);
  for (const [, lessons] of genres) {
    assert.ok(lessons.length);
    for (const [, id] of lessons) assert.ok(id);
  }
});

test("各ツールは図形を一度だけ開き、一つの Demo で全手順を案内する", async () => {
  for (const [, id] of tutorials) {
    const source = await readFile(new URL(`../reviews/${id}.review`, import.meta.url), "utf8");
    const lines = source.split(/\r?\n/);
    assert.equal(lines.filter((line) => line.startsWith("open ")).length, 1, id);
    assert.equal(lines.filter((line) => line === "demo").length, 1, id);
    const hints = lines.filter((line) => line.startsWith("try "));
    for (let i = 1; i <= hints.length; i++) assert.ok(lines.includes(`step ${i}`), id);
  }
});
