// 右パネルの左に出るパネルを、本物のマウスとキーのイベントを送って確かめる。
// 先に web/build.ps1 を実行しておく。
import assert from "node:assert/strict";
import { test } from "node:test";
import { withBrowser } from "./browser.mjs";
import { between, columns, landing, reachable, WIDE } from "./public/docking.js";

const W = 800;
const layout = {
  left: [["Tool"]],
  right: [["Shape", "Pathfinder", "Relations", "Symmetry"], ["Effects"]],
};

test("表示するパネルのある列だけが、端から順に場所を取る", () => {
  const all = columns(layout, ["Tool", "Shape", "Effects", "Relations"], W);
  assert.deepEqual(all.map((c) => [c.side, c.kinds, c.x0]), [
    ["Left", ["Tool"], 0],
    ["Right", ["Shape", "Relations"], W - WIDE],
    ["Right", ["Effects"], W - 2 * WIDE],
  ]);
  assert.deepEqual(between(W, all), [WIDE, W - 2 * WIDE]);
  // 外側の列に表示するものがなければ、詰める。
  assert.equal(columns(layout, ["Effects"], W)[0].x0, W - WIDE);
  assert.deepEqual(between(W, []), [0, W]);
});

test("放した場所から行き先を決める", () => {
  const all = columns({ left: [], right: [["Shape", "Relations"]] }, ["Shape", "Relations"], W);
  const areas = { Shape: [0, 200], Relations: [200, 400] };
  const x = W - WIDE;
  const at = (...p) => landing(p, p, W, all, areas);
  const beside = (other, below) => ({ Beside: { other, below } });
  const column = (side, inner) => ({ Column: { side, inner } });
  assert.deepEqual(at(x + 9, 6), beside("Shape", false));
  assert.deepEqual(at(x + 9, 146), beside("Relations", false));
  assert.deepEqual(at(x + 9, 346), beside("Relations", true));
  assert.deepEqual(at(x + 9, 700), beside("Relations", true));
  assert.deepEqual(at(x - 10, 300), column("Right", true));
  assert.deepEqual(at(W + 30, 300), column("Right", false));
  assert.deepEqual(at(10, 300), column("Left", true));
  assert.deepEqual(at(-20, 300), column("Left", false));
  assert.deepEqual(at(300, 240), { Float: { x: 300, y: 240 } });
  assert.deepEqual(reachable({ x: 9000, y: -50 }, W, 700), [W - WIDE, 0]);
});

test("パネルの開閉、数値のドラッグ、ドッキング、配置の保存", { timeout: 60_000 }, () =>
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
      assert.fail(what);
    };
    const mouse = (type, [x, y], button = "none", clickCount = +(button !== "none")) =>
      send("Input.dispatchMouseEvent", { type, x, y, button, clickCount });
    const click = async (at, times = 1) => {
      await mouse("mouseMoved", at);
      for (let k = 1; k <= times; k++) {
        await mouse("mousePressed", at, "left", k);
        await mouse("mouseReleased", at, "left", k);
      }
    };
    /** 押したまま、途中の点を通って運ぶ。 */
    const drag = async (from, to, drop = true) => {
      await mouse("mouseMoved", from);
      await mouse("mousePressed", from, "left");
      for (let k = 1; k <= 6; k++) await mouse("mouseMoved", from.map((v, n) => v + ((to[n] - v) * k) / 6), "left");
      if (drop) await mouse("mouseReleased", to, "left");
    };
    const press = async (name, modifiers = 0) => {
      const windowsVirtualKeyCode = name === "Escape" ? 27 : name.toUpperCase().charCodeAt(0);
      for (const type of ["rawKeyDown", "keyUp"])
        await send("Input.dispatchKeyEvent", { type, key: name, windowsVirtualKeyCode, modifiers });
    };
    const box = (selector) =>
      ask(`(() => { const r = document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect();
        return [r.x, r.y, r.width, r.height]; })()`);
    const at = async (selector) => {
      const [x, y, w, h] = await box(selector);
      return [x + w / 2, y + h / 2];
    };
    const head = (kind) => `#panels [data-panel="${kind}"] .head strong`;
    const toggle = (kind) => `[data-action="panel"][data-arg="${kind}"]`;
    const inside = (selector) => ask(`[...document.querySelectorAll("${selector} [data-panel]")].map((n) => n.dataset.panel)`);
    const count = (selector) => ask(`document.querySelectorAll(${JSON.stringify(selector)}).length`);
    const text = (selector) => ask(`document.querySelector(${JSON.stringify(selector)}).textContent`);
    /** 画面の同じ点が指す、図面の座標。 */
    const under = async (p) => {
      await mouse("mouseMoved", p);
      return ask(`document.querySelector("output").textContent`);
    };
    const start = async () => {
      await send("Page.navigate", { url: url + "?lang=ja" });
      // 案内のカードが出ると、右パネルの位置が下がる。
      await until(
        `document.readyState === "complete" && !!document.querySelector(".layer.active") && !document.getElementById("review").hidden`,
        "起動",
      );
    };
    await start();
    const [vx, vy, vw, vh] = await box("canvas");
    const middle = [vx + vw * 0.35, vy + vh * 0.5];

    // 起動時の花には数値があるので、Shape だけが開く。右パネルには基本の項目が並ぶ。
    assert.deepEqual(await inside("#panels"), ["Shape"]);
    assert.deepEqual(
      await ask(`[...document.querySelectorAll("#panel h3")].map((n) => n.textContent)`),
      ["Panels", "Align", "Transform", "Fill", "Stroke", "Arrange", "Export"],
    );
    const before = await under(middle);
    await click(await at(toggle("Effects")));
    assert.deepEqual(await inside(".column.right"), ["Shape", "Effects"]);
    await click(await at('#panels [data-action="effect"][data-arg="1"]'));
    assert.equal(await count('#panels [data-action="removeFx"]'), 1);
    assert.equal(await text(toggle("Effects") + " i"), "1");
    assert.equal(await under(middle), before, "パネルが開いても図形は動かない");

    // 数値の横ドラッグは、1回の Undo で戻る。Esc では開始前に戻る。
    const input = '#panels [data-panel="Effects"] .effect input';
    const value = () => ask(`document.querySelector(${JSON.stringify(input)}).value`);
    const old = await value();
    const from = await at(input);
    await drag(from, [from[0] + 30, from[1]], false);
    assert.notEqual(await value(), old);
    await press("Escape");
    await mouse("mouseReleased", [from[0] + 30, from[1]], "left");
    assert.equal(await value(), old);
    await drag(from, [from[0] + 30, from[1]]);
    assert.notEqual(await value(), old);
    await press("z", 2);
    assert.equal(await value(), old);

    // 左端へ運ぶと青い帯が出る。Esc で元の場所に戻り、放すと列になる。
    await drag(await at(head("Effects")), [vx + 20, middle[1]], false);
    assert.deepEqual(await box(".landing"), [vx, vy, WIDE, vh]);
    assert.match(await text("#hint"), /ここに列を作ってドッキング/);
    await press("Escape");
    await mouse("mouseReleased", [vx + 20, middle[1]], "left");
    assert.deepEqual(await inside(".column.right"), ["Shape", "Effects"]);
    assert.equal(await count(".landing, body > .frame"), 0);
    await drag(await at(head("Effects")), [vx + 20, middle[1]]);
    assert.deepEqual([await inside(".column.left"), await inside(".column.right")], [["Effects"], ["Shape"]]);
    // ツールバーは、左右の列の間に収まる。
    const [bx, , bw] = await box("#dock");
    assert.ok(bx >= vx + WIDE && bx + bw <= vx + vw - WIDE, "ツールバーの位置");

    // 開き直しても、開いたパネルが同じ場所に出る。
    await start();
    assert.deepEqual(await inside(".column.left"), ["Effects"]);

    // 中ほどで放すと浮く。名前のダブルクリックでたたみ、× で閉じる。
    await drag(await at(head("Effects")), [vx + 400, vy + 60]);
    assert.equal(await count('.frame.floating[data-panel="Effects"]'), 1);
    assert.ok(await count('.floating [data-action="effect"]'));
    await click(await at(head("Effects")), 2);
    assert.equal(await count('.floating [data-action="effect"]'), 0);
    await click(await at('.floating [data-action="closePanel"]'));
    assert.equal(await count(".floating"), 0);
    await click(await at(toggle("Effects")));
    await click(await at('.floating [data-action="foldPanel"]'));
    assert.ok(await count('.floating [data-action="effect"]'));

    // Shape の上に重ねると、その上に積み重なる。Reset layout で最初の並びに戻る。
    const [sx, sy] = await box('[data-panel="Shape"]');
    await drag(await at(head("Effects")), [sx + 90, sy + 8]);
    assert.deepEqual(await inside(".column.right"), ["Effects", "Shape"]);
    await click(await at('[data-action="resetPanels"]'));
    assert.deepEqual(await inside(".column.right"), ["Shape", "Effects"]);
    assert.equal(await count('[data-action="resetPanels"]'), 0);
    await click(await at(toggle("Effects")));

    // ポインターの下を覆うパネルは、ポインターが離れてから開く。
    const layer = () => ask(`document.querySelector(".layer.active .name")?.textContent ?? null`);
    const first = await layer();
    const field = (name) =>
      ask(`+document.querySelector('#panel [aria-label="Transform ${name}"]').value`);
    const [x, y, w, h] = [await field("X"), await field("Y"), await field("W"), await field("H")];
    const [wx, wy] = (await under(middle)).match(/-?\d+/g).map(Number);
    const scale = parseFloat(await text("#zoom")) / 100;
    const flower = [middle[0] + (x + w / 2 - wx) * scale, middle[1] + (y + h / 4 - wy) * scale];
    const covered = [vx + vw - WIDE + 70, flower[1]];
    await click([vx + 14, vy + 14]);
    assert.deepEqual([await layer(), await inside("#panels")], [null, []]);
    await press("h");
    await drag(flower, covered);
    await press("v");
    await click(covered);
    assert.deepEqual([await layer(), await inside("#panels")], [first, []]);
    await mouse("mouseMoved", middle);
    assert.deepEqual(await inside("#panels"), ["Shape"]);

    // 狭い画面では、右パネルの中に並べる。
    await send("Emulation.setDeviceMetricsOverride", { width: 480, height: 800, deviceScaleFactor: 1, mobile: false });
    await until(`document.querySelectorAll("#panels > *").length === 0`, "狭い画面");
    await click(await at("#showInspector"));
    assert.deepEqual(await inside("#panel"), ["Shape"]);
    await click(await at('#panel [data-action="foldPanel"]'));
    assert.equal(await count('#panel [data-panel="Shape"] .field'), 0);
    assert.deepEqual(crashed, []);
  }),
);
