// 全場面を Chrome か Edge で再生し、台本の expect を確かめて target/web-review に画像を保存する。
// 使い方: node web/check.mjs [場面]
import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { withBrowser } from "./browser.mjs";

const scene = process.argv[2] ?? "";
const output = join(import.meta.dirname, "../target/web-review");
const failures = await withBrowser(
  ({ send, listen, url }) =>
    new Promise((done, fail) => {
      const crashed = [];
      async function bound({ name, payload }) {
        if (name === "sendDone") return done([...crashed, ...JSON.parse(payload)]);
        const [folder, label] = JSON.parse(payload);
        const { data } = await send("Page.captureScreenshot");
        await mkdir(join(output, folder), { recursive: true });
        await writeFile(join(output, folder, label.replaceAll(" ", "-") + ".png"), data, "base64");
        await send("Runtime.evaluate", { expression: "window.shotTaken()" });
      }
      listen((method, params) => {
        if (method === "Runtime.bindingCalled") bound(params).catch(fail);
        else if (method === "Runtime.exceptionThrown")
          crashed.push(params.exceptionDetails.exception?.description ?? params.exceptionDetails.text);
      });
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
        await send("Page.navigate", { url: `${url}?lang=ja&check=${encodeURIComponent(scene)}` });
      })().catch(fail);
    }),
);
console.log(failures.length ? "FAILED\n" + failures.join("\n") : "OK. 画像: target/web-review");
process.exitCode = +!!failures.length;
