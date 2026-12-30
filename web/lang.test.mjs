import assert from "node:assert/strict";
import { readFile, readdir } from "node:fs/promises";
import { join } from "node:path";
import { test } from "node:test";
import en from "./public/en.js";
import { translator } from "./public/lang.js";

const root = join(import.meta.dirname, "..");
const JAPANESE = /[\u3001-\u30ff\u4e00-\u9fff]/;
const read = (path) => readFile(join(root, path), "utf8");
async function files(folder, ending) {
  const all = await readdir(join(root, folder), { recursive: true });
  return all.filter((name) => name.endsWith(ending)).map((name) => join(folder, name));
}

/** 画面に出る日本語を、書いてある場所と一緒に集める。 */
async function sources() {
  const found = new Map();
  const add = (text, path) => JAPANESE.test(text) && found.set(text, path);

  for (const line of (await read("reviews/tutorials.tsv")).trim().split(/\r?\n/))
    add(line.split("\t")[0], "reviews/tutorials.tsv");

  for (const path of await files("reviews", ".review")) {
    const lines = (await read(path)).split(/\r?\n/);
    // ブラウザ版に入らない台本。
    if (lines.includes("desktop")) continue;
    for (const line of lines) {
      const said = line.match(/^(?:title|try|say) (.+?)\s*$/);
      if (said) add(said[1], path);
    }
  }

  // 関係の説明は GPUI 版だけが使う。
  const engine = [...(await files("crates/k-sg-core/src", ".rs"))];
  engine.push(...(await files("crates/k-sg-core/examples/playground", ".rs")));
  for (const path of [...engine, "crates/k-sg-core/examples/playground.rs"]) {
    const code = (await read(path))
      .split(/#\[cfg\(test\)\]\s*mod /)[0]
      .replace(/^\s*\/\/.*$/gm, "")
      .replace(/Self::\w+ => "[^"]*",/g, "");
    for (const [, text] of code.matchAll(/"((?:[^"\\]|\\.)*)"/g)) add(text, path);
  }

  const own = ["en.js", "lang.js"];
  for (const path of await files("web/public", ".js")) {
    if (own.some((name) => path.endsWith(name))) continue;
    const code = (await read(path))
      .replace(/^\s*(\/\/|\/?\*).*$/gm, "")
      // 台本の誤りを開発者に知らせる文は訳さない。
      .replace(/fail\((`[^`]*`|"[^"]*")\)/g, "");
    for (const [, text] of code.matchAll(/"([^"\n]*)"/g)) if (!/[`$]/.test(text)) add(text, path);
    for (const [, text] of code.matchAll(/\bt\(\s*"([^"]*)"/g)) add(text, path);
    for (const [, text] of code.matchAll(/t\(\s*`([^`]*)`/g)) add(text.replace(/\$\{[^}]*\}/g, "{}"), path);
  }

  const page = (await read("web/public/index.html")).replace(/\s+/g, " ");
  for (const [, text] of page.matchAll(/>([^<]+)/g)) add(text.trim(), "index.html");
  for (const [, text] of page.matchAll(/="([^"]*)"/g)) add(text, "index.html");
  return found;
}

test("画面に出る日本語のすべてに英語があり、使われていない訳はない", async () => {
  const found = await sources();
  const missing = [...found].filter(([ja]) => !(ja in en)).map(([ja, path]) => `${path}: ${ja}`);
  const unused = Object.keys(en).filter((ja) => !found.has(ja));
  assert.deepEqual({ missing, unused }, { missing: [], unused: [] });
});

test("訳に日本語が残らず、キーと値の数が原文と同じ", () => {
  const count = (text, pattern) => (text.match(pattern) ?? []).sort();
  for (const [ja, text] of Object.entries(en)) {
    assert.ok(text && !JAPANESE.test(text), ja);
    assert.deepEqual(count(text, /\{\w*\}/g), count(ja, /\{\w*\}/g), ja);
    // 同じキーは何度書いてもよい。
    const keys = (s) => [...new Set(count(s, /`.+?`/g))];
    assert.deepEqual(keys(text), keys(ja), ja);
  }
});

test("値を含む文も訳す", () => {
  const t = translator({ "点 {}か所": "Points: {}", "{a}点 / {b}点（*）": "{a} / {b} (*)", 平行: "Parallel" });
  assert.equal(t("点 12か所"), "Points: 12");
  assert.equal(t("3点 / 45点（*）"), "3 / 45 (*)");
  assert.equal(t("平行"), "Parallel");
  assert.equal(t("訳のない文"), "訳のない文");
  assert.equal(t("G2"), "G2");
});
