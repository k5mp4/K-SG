// 全場面を Chrome か Edge で再生し、台本の expect を確かめて target/web-review に画像を保存する。
// 使い方: node web/check.mjs [場面]
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createPlayground } from "./server.mjs";

const scene = process.argv[2] ?? "";
const output = join(import.meta.dirname, "../target/web-review");
const programs = [
  process.env.BROWSER,
  process.env.ProgramFiles,
  process.env["ProgramFiles(x86)"],
].flatMap((root, k) =>
  !root
    ? []
    : k
      ? [
          join(root, "Google/Chrome/Application/chrome.exe"),
          join(root, "Microsoft/Edge/Application/msedge.exe"),
        ]
      : [root],
);
const program = programs.find(existsSync);
if (!program)
  throw Error("Chrome か Edge が見つかりません。環境変数 BROWSER に実行ファイルを指定してください。");

const profile = await mkdtemp(join(tmpdir(), "k-sg-check-"));
const server = createPlayground({ store: join(profile, "feedback") });
await new Promise((done) => server.listen(0, "127.0.0.1", done));
const flags = [
  "--headless=new",
  "--remote-debugging-port=0",
  `--user-data-dir=${profile}`,
  "--window-size=1440,900",
];
const browser = spawn(program, [...flags, "--no-first-run", "about:blank"], { stdio: "ignore" });
const closed = new Promise((done) => browser.once("exit", done));

async function devtools() {
  const file = join(profile, "DevToolsActivePort");
  for (let k = 0; k < 100; k++) {
    const port = await readFile(file, "utf8").then(
      (s) => s.split("\n")[0],
      () => null,
    );
    if (port) {
      const pages = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
      const page = pages.find((p) => p.type === "page");
      if (page) return page.webSocketDebuggerUrl;
    }
    await new Promise((done) => setTimeout(done, 100));
  }
  throw Error("ブラウザを操作できませんでした。");
}
let failures;
try {
  const socket = new WebSocket(await devtools());
  await new Promise((done, fail) => ((socket.onopen = done), (socket.onerror = fail)));
  const waiting = new Map();
  let id = 0;
  const send = (method, params = {}) =>
    new Promise((done, fail) => {
      waiting.set(++id, [done, fail]);
      socket.send(JSON.stringify({ id, method, params }));
    });
  failures = await new Promise((done, fail) => {
    const crashed = [];
    async function bound({ name, payload }) {
      if (name === "sendDone") return done([...crashed, ...JSON.parse(payload)]);
      const [folder, label] = JSON.parse(payload);
      const { data } = await send("Page.captureScreenshot");
      await mkdir(join(output, folder), { recursive: true });
      await writeFile(join(output, folder, label.replaceAll(" ", "-") + ".png"), data, "base64");
      await send("Runtime.evaluate", { expression: "window.shotTaken()" });
    }
    socket.onmessage = ({ data }) => {
      const { id, method, params, result, error } = JSON.parse(data);
      if (id) {
        const [ok, bad] = waiting.get(id);
        waiting.delete(id);
        error ? bad(Error(error.message)) : ok(result);
      } else if (method === "Runtime.bindingCalled") bound(params).catch(fail);
      else if (method === "Runtime.exceptionThrown")
        crashed.push(params.exceptionDetails.exception?.description ?? params.exceptionDetails.text);
    };
    setTimeout(() => fail(Error("10分以内に終わりませんでした。")), 600_000).unref();
    const setup = `
      window.reviewShot = (...args) => new Promise((done) => {
        window.shotTaken = done;
        requestAnimationFrame(() => sendShot(JSON.stringify(args)));
      });
      window.reviewDone = (failures) => sendDone(JSON.stringify(failures));`;
    (async () => {
      await send("Runtime.enable");
      await send("Page.enable");
      await send("Runtime.addBinding", { name: "sendShot" });
      await send("Runtime.addBinding", { name: "sendDone" });
      await send("Page.addScriptToEvaluateOnNewDocument", { source: setup });
      const url = `http://127.0.0.1:${server.address().port}/?check=${encodeURIComponent(scene)}`;
      await send("Page.navigate", { url });
    })().catch(fail);
  });
  socket.close();
} finally {
  browser.kill();
  await closed;
  server.closeAllConnections();
  server.close();
  await rm(profile, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 });
}
console.log(failures.length ? "FAILED\n" + failures.join("\n") : "OK. 画像: target/web-review");
process.exitCode = +!!failures.length;
