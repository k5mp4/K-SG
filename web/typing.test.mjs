// 文字の入力を、本物のマウス、キー、日本語変換のイベントを送って確かめる。
// 書体を Google Fonts から読むので、通信が必要。先に web/build.ps1 を実行しておく。
import assert from "node:assert/strict";
import { test } from "node:test";
import { withBrowser } from "./browser.mjs";

const CTRL = 2,
  ALT = 1,
  SHIFT = 8;
const codes = { Enter: 13, Escape: 27, Backspace: 8, Delete: 46, End: 35, Home: 36 };
Object.assign(codes, { ArrowLeft: 37, ArrowUp: 38, ArrowRight: 39, ArrowDown: 40 });

test("文字の入力、変換、取り消し", { timeout: 60_000 }, () =>
  withBrowser(async ({ send, listen, url }) => {
    const crashed = [];
    listen((method, params) => {
      if (method === "Runtime.exceptionThrown") crashed.push(params.exceptionDetails);
    });
    await send("Runtime.enable");
    await send("Page.enable");
    // 最初の書体の読み込みを止め、確定済みと変換中の両方を待たせる。
    await send("Page.addScriptToEvaluateOnNewDocument", {
      source: `try { localStorage.setItem("k-sg-guide", "started"); } catch {}
        const fetchNow = window.fetch.bind(window);
        const fontGate = new Promise(resolve => window.releaseFont = resolve);
        window.fetch = async (...args) => {
          if (String(args[0]).endsWith(".ttf")) await fontGate;
          return fetchNow(...args);
        };`,
    });
    await send("Page.navigate", { url: url + "?lang=ja" });
    const ask = async (expression) =>
      (await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true })).result
        .value;
    const until = async (expression, what) => {
      for (let k = 0; k < 300; k++) {
        if (await ask(expression)) return;
        await new Promise((done) => setTimeout(done, 50));
      }
      assert.fail(what + ": " + (await ask(`document.getElementById("hint").textContent`)));
    };
    const key = async (name, modifiers = 0) => {
      const code = codes[name] ?? name.toUpperCase().charCodeAt(0);
      const plain = name.length === 1 && !(modifiers & (CTRL | ALT));
      const text = plain ? name : name === "Enter" && !modifiers ? "\r" : undefined;
      const common = { key: name, windowsVirtualKeyCode: code, modifiers };
      // 編集の命令は、画面なしモードでは自動で付かない。
      const commands = modifiers === CTRL ? { c: ["copy"], x: ["cut"], v: ["paste"] }[name] : undefined;
      await send("Input.dispatchKeyEvent", {
        type: text ? "keyDown" : "rawKeyDown",
        ...common,
        text,
        commands,
      });
      await send("Input.dispatchKeyEvent", { type: "keyUp", ...common });
    };
    const click = async (x, y, clickCount = 1) => {
      for (const type of ["mousePressed", "mouseReleased"])
        await send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount });
    };
    const value = () => ask(`document.getElementById("letters").value`);
    const layer = () => ask(`document.querySelector("#tree .name span")?.textContent ?? ""`);
    const compose = (text) =>
      send("Input.imeSetComposition", { text, selectionStart: text.length, selectionEnd: text.length });

    await until(
      `document.getElementById("sample").value === "Symbol studies" && !!document.querySelector("#tree .layer")`,
      "起動",
    );
    await ask(`document.getElementById("new").click()`);
    await key("t");
    await click(500, 300);
    assert.equal(await ask(`document.activeElement.id`), "letters");
    await key("a");
    await key("Escape");
    assert.equal(await value(), "");
    await key("t");
    await click(500, 300);
    await compose("に");
    await send("Input.insertText", { text: "日" });
    await compose("ほん");
    assert.equal(await value(), "日ほん");
    await ask("window.releaseFont()");
    await until(`document.querySelector("#tree .name span")?.textContent === "日ほん"`, "書体の読み込み");
    await send("Input.insertText", { text: "本" });
    assert.equal(await layer(), "日本");
    await key("Escape");
    await key("z", CTRL);
    assert.equal(await layer(), "");
    await key("t");
    await click(500, 300);
    assert.equal(await ask(`document.activeElement.id`), "letters");

    // 変換中の文字は、確定するまで置き換わる。
    for (const text of ["よ", "よる", "夜"]) {
      await compose(text);
      assert.equal(await layer(), text);
    }
    await send("Input.insertText", { text: "夜" });
    assert.equal(await value(), "夜");
    for (const c of ["a", "a", "b"]) await key(c);
    await key("Enter");
    await key("c");
    assert.equal(await value(), "夜aab\nc");
    // 変換を取り消すと、前の文字だけが残る。
    await compose("か");
    await compose("");
    assert.equal(await value(), "夜aab\nc");

    // 文字カーソルは、見えている行をまたいで動く。
    await key("ArrowUp");
    await key("Home");
    await key("ArrowRight");
    await compose("の");
    await send("Input.insertText", { text: "の" });
    assert.equal(await value(), "夜のaab\nc");
    await key("Backspace");
    await key("Delete");
    assert.equal(await value(), "夜ab\nc");
    await key("ArrowRight", SHIFT);
    await send("Input.insertText", { text: "😀" });
    assert.equal(await value(), "夜😀b\nc");
    await key("Backspace");
    assert.equal(await value(), "夜b\nc");
    await key("ArrowRight", ALT);
    await key("ArrowLeft", ALT);

    // 入力中の Undo は1つずつ戻り、ボタンを押しても入力を続けられる。
    await key("z", CTRL);
    await key("z", CTRL);
    await key("z", CTRL);
    assert.equal(await value(), "夜😀b\nc");
    await ask(`document.getElementById("undo").click()`);
    assert.equal(await value(), "夜ab\nc");
    assert.equal(await ask(`document.activeElement.id`), "letters");
    await key("a", CTRL);
    await key("t");
    assert.equal(await value(), "t");

    // 確定した文字は、1回の Undo で消える。
    await key("Escape");
    assert.equal(await ask(`document.getElementById("current").textContent`), "Select");
    assert.equal(await layer(), "t");
    await key("z", CTRL);
    assert.equal(await layer(), "");
    assert.equal(await ask(`document.getElementById("undo").disabled`), true);
    await key("z", CTRL | SHIFT);
    assert.equal(await layer(), "t");
    // Enter で続きを入力する。
    await key("Enter");
    await key("x");
    assert.equal(await value(), "tx");
    await click(300, 700);
    assert.equal(await layer(), "tx");
    assert.deepEqual(crashed, []);
  }),
);

test("Demo の入力中に打つと、止まって続きを入力できる", { timeout: 60_000 }, () =>
  withBrowser(async ({ send, url }) => {
    const ask = async (expression) =>
      (await send("Runtime.evaluate", { expression, returnByValue: true })).result.value;
    const until = async (expression, what) => {
      for (let k = 0; k < 600; k++) {
        if (await ask(expression)) return;
        await new Promise((done) => setTimeout(done, 50));
      }
      assert.fail(what);
    };
    const value = `document.getElementById("letters").value`;
    await send("Page.enable");
    await send("Page.navigate", { url: url + "?lang=ja#55-text" });
    await until(`${value} === "夜のとん"`, "Demo の入力");
    for (const key of ["a", "b"]) {
      const common = { key, windowsVirtualKeyCode: key.toUpperCase().charCodeAt(0) };
      await send("Input.dispatchKeyEvent", { type: "keyDown", ...common, text: key });
      await send("Input.dispatchKeyEvent", { type: "keyUp", ...common });
    }
    assert.equal(await ask(value), "夜のとんab");
    await until(`document.getElementById("script").hidden`, "Demo の停止");
  }),
);
