// 右クリックのメニューとラジアルメニューを、本物のマウスとキーのイベントを送って確かめる。
// 先に web/build.ps1 を実行しておく。
import assert from "node:assert/strict";
import { test } from "node:test";
import { withBrowser } from "./browser.mjs";
import { sector } from "./public/menus.js";

test("上から時計回りに8方向を割り当てる", () => {
  assert.equal(sector(0, 0), null);
  assert.equal(sector(10, -10), null);
  const all = [[0, -80], [60, -60], [80, 0], [60, 60], [0, 80], [-60, 60], [-80, 0], [-60, -60]];
  all.forEach(([x, y], k) => assert.equal(sector(x, y), k));
});

test("右クリックと Tab のメニューから編集する", { timeout: 60_000 }, () =>
  withBrowser(async ({ send, listen, url }) => {
    const crashed = [];
    listen((method, params) => {
      if (method === "Runtime.exceptionThrown") crashed.push(params.exceptionDetails);
    });
    await send("Runtime.enable");
    await send("Page.enable");
    await send("Page.addScriptToEvaluateOnNewDocument", {
      source: `try { localStorage.setItem("k-sg-guide", "started"); } catch {}`,
    });
    await send("Page.navigate", { url: url + "?lang=ja" });
    const ask = async (expression) => {
      const { result, exceptionDetails } = await send("Runtime.evaluate", { expression, returnByValue: true });
      assert.ok(!exceptionDetails, expression);
      return result.value;
    };
    const until = async (expression, what) => {
      for (let k = 0; k < 200; k++) {
        if (await ask(expression)) return;
        await new Promise((done) => setTimeout(done, 30));
      }
      assert.fail(what + ": " + (await ask(`document.getElementById("hint").textContent`)));
    };
    const mouse = (type, x, y, button = "none") =>
      send("Input.dispatchMouseEvent", { type, x, y, button, clickCount: button === "none" ? 0 : 1 });
    const click = async ([x, y], button = "left") => {
      await mouse("mouseMoved", x, y);
      await mouse("mousePressed", x, y, button);
      await mouse("mouseReleased", x, y, button);
    };
    const codes = { Tab: 9, Escape: 27 };
    const key = async (name, type, modifiers = 0, autoRepeat = false) => {
      const windowsVirtualKeyCode = codes[name] ?? name.toUpperCase().charCodeAt(0);
      await send("Input.dispatchKeyEvent", { type, key: name, windowsVirtualKeyCode, modifiers, autoRepeat });
    };
    const press = async (name, modifiers) => {
      await key(name, "rawKeyDown", modifiers);
      await key(name, "keyUp", modifiers);
    };
    /** 要素の中央。 */
    const at = (selector) =>
      ask(`(() => { const r = document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect();
        return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
    /** 名前の項目の中央。 */
    const named = (label) =>
      ask(`(() => { const b = [...document.querySelectorAll("#menus button")].find((b) =>
          b.querySelector(".name").textContent === ${JSON.stringify(label)});
        const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
    const names = () => ask(`[...document.querySelectorAll("#menus .list .name")].map((n) => n.textContent)`);
    const layer = () => ask(`document.querySelector(".layer.active .name")?.textContent ?? null`);
    const layers = () => ask(`document.querySelectorAll("#layers .layer").length`);
    const open = `!document.getElementById("menus").hidden`;
    const undoable = `!document.getElementById("undo").disabled`;
    const effects = `!!document.querySelector('[data-action="removeFx"]')`;
    const pressed = (id) => ask(`document.getElementById("${id}").getAttribute("aria-pressed")`);
    const hint = () => ask(`document.getElementById("hint").textContent`);

    await until(`!!document.querySelector(".layer")`, "起動");
    const view = await ask(`(() => { const r = document.querySelector("canvas").getBoundingClientRect();
      return { x: r.x, y: r.y, w: r.width, h: r.height }; })()`);
    const empty = [view.x + 14, view.y + 14];

    // 起動時に選ばれている図形の位置を、数値の欄と、画面下のポインターの座標から求める。
    const first = await layer();
    const value = (name) =>
      ask(`+[...document.querySelectorAll("#panel .field")].find((f) =>
        f.textContent.trim() === "${name}").querySelector("input").value`);
    const box = [await value("X"), await value("Y"), await value("W"), await value("H")];
    await mouse("mouseMoved", view.x + 200, view.y + 200);
    const [wx, wy] = await ask(`document.querySelector("output").textContent.match(/-?\\d+/g).map(Number)`);
    const scale = (await ask(`parseFloat(document.getElementById("zoom").textContent)`)) / 100;
    const shape = [
      view.x + 200 + (box[0] + box[2] * 0.5 - wx) * scale,
      view.y + 200 + (box[1] + box[3] * 0.25 - wy) * scale,
    ];

    // 余白では、貼り付けや表示の操作が並ぶ。
    await click(empty);
    await until(`!document.querySelector(".layer.active")`, "選択の解除");
    await click(empty, "right");
    assert.deepEqual(
      await names(),
      ["Paste", "Fit all", "Grid", "Snap", "Smart guides", "Undo", "Redo"],
    );
    // 使えない項目は、押しても何も起きない。
    assert.equal(await ask(`document.querySelectorAll('#menus [aria-disabled="true"]').length`), 2);
    await click(await named("Undo"));
    assert.ok(await ask(open));
    assert.match(await hint(), /戻せる操作がありません/);
    const grid = await pressed("grid");
    await click(await named("Grid"));
    assert.ok(!(await ask(open)));
    assert.notEqual(await pressed("grid"), grid);

    // 選んでいない図形の上で右クリックすると、その図形を選んでから開く。
    await click(shape, "right");
    assert.equal(await layer(), first);
    assert.equal((await names())[0], "Effects");
    await press("Escape");
    assert.ok(!(await ask(open)), "Escape で閉じる");

    // Effects に重ねると一覧が出て、選ぶと効果が1つ付く。1回の Undo で戻る。
    await click(shape, "right");
    await mouse("mouseMoved", ...(await named("Effects")));
    await until(`!!document.querySelector("#menus .card")`, "サブメニュー");
    assert.equal(await ask(`document.querySelectorAll("#menus .card button").length`), 11);
    assert.ok(!(await ask(undoable)));
    await click(await named("Twist"));
    assert.ok(!(await ask(open)));
    assert.ok(await ask(effects), "Twist が付く");
    await press("z", 2);
    assert.ok(!(await ask(effects)) && !(await ask(undoable)), "1回の Undo で戻る");

    // 外側を押すと閉じる。ホイールは閉じるだけで、拡大縮小しない。
    await click(shape, "right");
    await click(empty);
    assert.ok(!(await ask(open)) && !(await layer()));
    await click(shape, "right");
    const zoom = await ask(`document.getElementById("zoom").textContent`);
    await send("Input.dispatchMouseEvent", { type: "mouseWheel", x: empty[0], y: empty[1], deltaX: 0, deltaY: 200 });
    await until(`!(${open})`, "ホイールで閉じる");
    assert.equal(await ask(`document.getElementById("zoom").textContent`), zoom);

    // Tab を押したまま右下へ動かして離すと、複製する。
    const count = await layers();
    await mouse("mouseMoved", ...shape);
    await key("Tab", "rawKeyDown");
    await key("Tab", "rawKeyDown", 0, true);
    assert.ok(await ask(open), "押したままでも閉じない");
    const hub = await at("#menus .hub");
    await mouse("mouseMoved", hub[0] + 60, hub[1] + 60);
    assert.match(await hint(), /Duplicate \(Ctrl\+D\)/);
    assert.equal(await layers(), count);
    await key("Tab", "keyUp");
    assert.ok(!(await ask(open)));
    assert.equal(await layers(), count + 1);
    await press("z", 2);
    assert.equal(await layers(), count);

    // 短く押すと開いたまま残り、クリックで選べる。
    await mouse("mouseMoved", ...shape);
    await press("Tab");
    assert.equal(await ask(`document.querySelector("#menus .key").textContent`), "Esc");
    const center = await at("#menus .hub");
    await click([center[0], center[1] - 84]);
    assert.equal(await ask(`document.querySelector("#menus h4").firstChild.data`), "Effects");
    await press("Tab");
    assert.ok(!(await ask(open)));

    // Curvature は Direct selection に切り替えて表示する。メニューも点の編集に変わる。
    await mouse("mouseMoved", ...shape);
    await press("Tab");
    const again = await at("#menus .hub");
    await click([again[0] - 60, again[1] - 60]);
    assert.equal(await pressed("edit"), "true");
    await click(shape, "right");
    assert.equal((await names())[0], "Anchor");
    await press("Escape");

    // G で動かしている間の右クリックは、移動の取り消しだけをする。
    await press("a");
    await press("g");
    await mouse("mouseMoved", shape[0] + 40, shape[1] + 30);
    assert.match(await hint(), /ポインターを動かして調整/);
    await click([shape[0] + 40, shape[1] + 30], "right");
    assert.ok(!(await ask(open)));
    assert.ok(!(await ask(undoable)));

    // キャンバスの外では、Tab はボタンの間の移動に使う。
    await mouse("mouseMoved", ...(await at("header")));
    await press("Tab");
    assert.ok(!(await ask(open)));
    assert.deepEqual(crashed, []);
  }),
);
