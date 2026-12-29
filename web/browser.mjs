// 検査のために、Playground を配信して Chrome か Edge の画面なしモードで開く。
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createPlayground } from "./server.mjs";

const programs = [
  process.env.BROWSER,
  ...[process.env.ProgramFiles, process.env["ProgramFiles(x86)"]].flatMap((root) =>
    root
      ? [
          join(root, "Google/Chrome/Application/chrome.exe"),
          join(root, "Microsoft/Edge/Application/msedge.exe"),
        ]
      : [],
  ),
];

/** use に、DevTools の命令を送る send、イベントを受け取る listen、ページの URL を渡す。 */
export async function withBrowser(use) {
  const program = programs.find((path) => path && existsSync(path));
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
  let socket;
  try {
    socket = new WebSocket(await devtools());
    await new Promise((done, fail) => ((socket.onopen = done), (socket.onerror = fail)));
    const waiting = new Map();
    let id = 0,
      hear = () => {};
    socket.onmessage = ({ data }) => {
      const { id, method, params, result, error } = JSON.parse(data);
      if (!id) return hear(method, params);
      const [ok, bad] = waiting.get(id);
      waiting.delete(id);
      error ? bad(Error(error.message)) : ok(result);
    };
    const send = (method, params = {}) =>
      new Promise((done, fail) => {
        waiting.set(++id, [done, fail]);
        socket.send(JSON.stringify({ id, method, params }));
      });
    return await use({
      send,
      listen: (f) => (hear = f),
      url: `http://127.0.0.1:${server.address().port}/`,
    });
  } finally {
    socket?.close();
    browser.kill();
    await closed;
    server.closeAllConnections();
    server.close();
    await rm(profile, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 });
  }
}
