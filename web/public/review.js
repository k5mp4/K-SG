// 操作レビューの台本を読み、GPUI 版の --review と同じ場面と Demo を再生する。
import { english, t } from "./lang.js";
import { catalog } from "./tutorials.js";
const escape = (s) => String(s).replaceAll("&", "&amp;").replaceAll("<", "&lt;");
const button = (label, step, title = "") =>
  `<button data-step="${step}" title="${t(title)}">${label}</button>`;
const keys = { left: "arrowleft", right: "arrowright", up: "arrowup", down: "arrowdown", space: " " };
// 右パネルの数値。台本の語から、項目のセクションと名前を引く。
const fields = {
  width: ["Stroke", "Width"],
  vertical: ["Skeleton", "Vertical"],
  horizontal: ["Skeleton", "Horizontal"],
  harai: ["Skeleton", "Harai"],
  hane: ["Skeleton", "Hane"],
  uroko: ["Skeleton", "Uroko"],
  size: ["Text", "Size"],
  tracking: ["Text", "Tracking"],
  leading: ["Text", "Leading"],
  minimum: ["Effects", "Min width"],
  anchors: ["Points", "Count"],
  angle: ["Handle", "Angle"],
  length: ["Handle", "Length"],
  reach: ["Metaball", "Reach"],
  soften: ["Metaball", "Soften"],
  smooth: ["Metaball", "Smooth"],
  weight: ["Blend", "Weight"],
  axis: ["Symmetry", "Axis angle"],
  petals: ["Symmetry", "Count"],
  count: ["Radial", "Count"],
  inner: ["Radial", "Inner"],
};
const PANELS = ["Tool", "Shape", "Effects", "Pathfinder", "Relations", "Symmetry"];
const plain = (s) => s.toLowerCase().replaceAll(" ", "");

export function parse(name, text) {
  const scene = { name, title: "", art: "", hints: [], setup: [], demo: [] };
  let steps = scene.setup;
  for (const raw of text.split("\n")) {
    const line = raw.trim();
    if (!line || line.startsWith("#")) continue;
    const [, word, rest] = line.match(/^(\S+)\s*(.*)$/);
    if (word === "title") scene.title = rest;
    else if (word === "open") scene.art = rest;
    else if (word === "try") scene.hints.push(rest);
    else if (word === "demo") steps = scene.demo;
    else steps.push([word, rest]);
  }
  return scene;
}

export function createReview(host) {
  const card = document.getElementById("review");
  const show = document.getElementById("script");
  let shortcuts = [],
    showingKeys = false,
    genres = [],
    tutorials = [],
    scenes = [],
    art = {},
    at = -1,
    run = 0,
    playing = false,
    demoing = false,
    fast = false,
    held = "none",
    pointer = null,
    pressed = false,
    caption = "",
    label = "",
    current = 0,
    failures = [];
  /** 待つ間に再生が止まったら、続きを実行しない。 */
  const wait = (ms) => {
    const mine = run;
    return fast && ms < 1000
      ? Promise.resolve()
      : new Promise((done) => setTimeout(() => run === mine && done(), ms));
  };

  function render() {
    const scene = scenes[at];
    card.hidden = !scenes.length;
    if (showingKeys) {
      card.innerHTML =
        `<div class="title"><strong>Shortcuts</strong>${button("Back", "back")}</div>` +
        `<div class="shortcuts">${shortcuts.map(([key, ja, en]) => ja
          ? `<div><kbd>${escape(key)}</kbd><span>${escape(english() ? en : ja)}</span></div>`
          : `<strong>${escape(key)}</strong>`).join("")}</div>`;
      return;
    }
    if (!scene) {
      card.innerHTML =
        `<strong>Tutorial</strong><p>${t(`${genres.length} ジャンル、${tutorials.length} 本のチュートリアルで操作を試せます。ツールごとに一連の操作を Demo で再生します。操作すると止まります。`)}</p>` +
        `<div class="steps">${button("Start tutorial", "start") + button("Shortcuts", "keys") + button("Feedback", "feedback", "感想を送る")}</div>`;
      return;
    }
    const menu = genres.map(([genre, group]) =>
      `<optgroup label="${t(genre)}">${group.map((entry) => {
        const index = tutorials.indexOf(entry);
        return `<option value="${index}" ${index === at ? "selected" : ""}>${escape(entry[0])}</option>`;
      }).join("")}</optgroup>`,
    ).join("");
    card.innerHTML =
      `<div class="title"><strong>${at < tutorials.length ? `Tutorial ${at + 1} / ${tutorials.length}` : "Review"}</strong>` +
      `<div>${button("Shortcuts", "keys") + button("Feedback", "feedback", "この場面の感想を送る") + button("Close", "leave", "チュートリアルを終える")}</div></div>` +
      `<select aria-label="${t("チュートリアルを選ぶ")}">${menu}</select>` +
      `<div class="steps">${button("Prev", "prev") + button("Next", "next")}` +
      `${button("Reset", "reset", "この場面を最初の状態に戻す") + button("Demo", "demo", "操作の手本を再生する")}</div>` +
      `<strong class="topic">${escape(t(scene.title))}</strong>` +
      `<ol>${scene.hints.map((h) => `<li>${escape(t(h)).replace(/`(.+?)`/g, "<kbd>$1</kbd>")}</li>`).join("")}</ol>`;
    mark(current);
  }
  /** 台本のポインター、説明、押したキーを重ねて見せる。 */
  function ghost() {
    show.hidden = !playing || fast;
    if (show.hidden) return;
    const [badge, text, key, arrow] = show.children;
    show.classList.toggle("demo", demoing);
    badge.hidden = !demoing;
    text.textContent = t(caption);
    key.textContent = t(label);
    text.hidden = !caption;
    key.hidden = !label;
    arrow.style.display = pointer ? "" : "none";
    arrow.classList.toggle("down", pressed);
    if (pointer) {
      const [x, y] = host.screen(pointer);
      arrow.style.transform = `translate(${x}px,${y}px)`;
    }
  }
  /** 案内の k 番目（1から）を目立たせる。0 ですべて元に戻す。 */
  function mark(k) {
    current = k;
    card.querySelectorAll("li").forEach((li, i) => {
      if (i !== k - 1) return li.removeAttribute("aria-current");
      li.setAttribute("aria-current", "step");
      li.scrollIntoView({ block: "nearest" });
    });
  }
  function fail(message) {
    failures.push(`${scenes[at].name}: ${message}`);
    console.error("Review failed", failures.at(-1));
  }
  function command(...args) {
    if (host.call(...args) === undefined) fail(`${args.join(" ")}: ${host.notice()}`);
    host.sync();
  }
  function set([section, name], value, index = null) {
    const k = host
      .studio()
      .fields.findIndex(([s, l, , , fx]) => s === section && plain(l) === plain(name) && fx === index);
    if (k < 0) fail(`${section} ${name} がありません`);
    else command("set", k, +value);
  }
  const flags = () => ({
    shiftKey: held.includes("shift"),
    altKey: held.includes("alt"),
    ctrlKey: held.includes("ctrl"),
  });
  function send(type, twice = false) {
    host.pointer(type, pointer, { ...flags(), twice });
    ghost();
  }
  async function moveTo(p, pace) {
    const from = pointer ?? p;
    // なぞる操作は途中の位置も見るので、数回に分けて動かす。
    for (let i = 1; i <= 16; i++) {
      pointer = from.map((v, k) => v + ((p[k] - v) * i) / 16);
      send("move");
      await wait(pace);
    }
  }
  function press(down, twice) {
    pressed = down;
    send(down ? "down" : "up", twice);
  }
  function relation(place, what) {
    const { ties, fields } = host.studio();
    const tie = ties[place - 1];
    const strength = ["hard", "soft", "guide", "off"].indexOf(what);
    if (!tie) fail(`関係 ${place} がありません`);
    else if (strength >= 0) command("strength", tie[0], strength);
    else if (what === "remove") command("removeRelation", tie[0]);
    else if (what === "join") command("joinRelation", tie[0]);
    else {
      const k = fields.findIndex((f) => f[0] === "Relations" && f[4] === tie[0]);
      command("set", k, +what);
    }
  }
  function effect(what, k) {
    const all = host.options.effects;
    const op = { toggle: "toggleFx", earlier: "earlier", later: "later", remove: "removeFx" }[what];
    if (op) command(op, +k);
    else if (what === "first" || what === "second") command("mode", +k, +(what === "second"));
    else if (what === "expand") command("expand");
    else
      command(
        "effect",
        all.findIndex((n) => (what === "pin" ? n === "Corner pin" : plain(n.split(" ")[0]) === what)),
      );
  }
  /** 左パネルの行をつかむ、運ぶ、離す。 */
  async function carry(word, kind, k, aside, pace) {
    const { lift } = host;
    if (word === "lift") {
      pointer = null;
      if (!lift.take(kind, +k)) fail(`${kind} ${k} の行がありません`);
      return;
    }
    if (word === "drop") {
      const fault = lift.fault();
      if (fault) fail(fault);
      return lift.drop();
    }
    const from = lift.at();
    const to = lift.place(kind, +k);
    if (!from || !to) return fail(`${kind} ${k} へ運べません`);
    to[0] += +aside;
    for (let i = 1; i <= 24; i++) {
      lift.move(...from.map((v, n) => v + ((to[n] - v) * i) / 24));
      await wait(pace);
    }
  }
  /** 左隣のパネルを運ぶ、たたむ、開閉する。 */
  async function dock(word, a, b, pace) {
    const { docks } = host;
    const kind = PANELS.find((name) => name.toLowerCase() === a);
    if (word === "take") {
      pointer = null;
      if (!docks.grab(kind)) fail(`${a} のパネルがありません`);
    } else if (word === "drop" || word === "escape") {
      if (!(word === "drop" ? docks.drop() : docks.leave())) fail("運んでいるパネルがありません");
    } else if (["fold", "toggle", "reset"].includes(word)) {
      docks[word](kind);
      host.sync();
    } else {
      const from = docks.at();
      const to = docks.spot(word, word === "to" ? a : kind, b);
      if (!from || !to) return fail(`${word} ${a ?? ""} へ運べません`);
      for (let i = 1; i <= 24; i++) {
        docks.carry(...from.map((v, n) => v + ((to[n] - v) * i) / 24));
        await wait(pace);
      }
    }
  }
  async function expect(what, value, rest) {
    if (what === "panels") {
      const found = host.docks.shown.join(" ").toLowerCase() || "none";
      if (found !== rest.slice(7)) fail(`パネルは ${rest.slice(7)} のはずが ${found}`);
      return;
    }
    if (what === "text") {
      // 改行は \n と書く。
      const wanted = rest.slice(5).replaceAll("\\n", "\n");
      const found = host.call("content");
      if (found !== wanted) fail(`文字は ${wanted} のはずが ${found}`);
      return;
    }
    const found = host.call("count", what);
    const wanted = what === "unchanged" ? 1 : +value;
    if (found === null || Math.abs(found - wanted) > 0.01)
      fail(`${what} は ${wanted} のはずが ${found}`);
  }
  async function step([word, rest], pace) {
    const [a = "", b, c] = rest.split(" ");
    const p = [+a, +b];
    const name = a && a[0].toUpperCase() + a.slice(1);
    switch (word) {
      case "key": {
        const parts = a.split("-");
        label = parts.map((k) => k[0].toUpperCase() + k.slice(1)).join(" + ");
        const key = parts.pop();
        const flag = (k) => parts.includes(k);
        host.key({
          key: keys[key] ?? key,
          shiftKey: flag("shift"),
          altKey: flag("alt"),
          ctrlKey: flag("ctrl"),
        });
        return;
      }
      case "hold":
        held = a;
        label = a === "none" ? "" : name;
        return;
      case "move":
      case "drag":
        return moveTo(p, pace);
      case "down":
        await moveTo(p, pace);
        return press(true);
      case "up":
        return press(false);
      case "click":
        await moveTo(p, pace);
        press(true);
        await wait(pace * 4);
        return press(false);
      case "double":
        await moveTo(p, pace);
        for (const twice of [false, true]) {
          press(true, twice);
          await wait(60);
          press(false);
        }
        label = "ダブルクリック";
        return;
      case "wheel":
        label = "ホイール";
        return host.wheel(pointer, -a * 100, flags());
      case "say":
        caption = rest;
        label = "";
        ghost();
        return fast ? undefined : wait(1200 + (english() ? 20 : 40) * t(rest).length);
      case "step":
        return mark(+a);
      case "shot":
        return fast ? window.reviewShot?.(scenes[at].name, rest) : undefined;
      case "expect":
        return expect(a, b, rest);
      case "type":
      case "compose":
        return host.type(rest, word === "compose");
      case "font":
        if (!(await host.font(name, b ?? "Regular"))) fail(`${rest} を読み込めません`);
        return;
      case "letters": {
        const op = {
          fonts: "fonts",
          path: "textToPath",
          split: "splitText",
          skeleton: "skeleton",
          separate: "separate",
        }[a];
        if (op) return host.action(op);
        if (a === "tight" || a === "loose") return command("letters", "Tight kana", a === "tight");
        return command("letters", name);
      }
      case "tension":
        return set(["Curve", "Tension " + a], b);
      case "radius":
        return set(
          [host.studio().fields.some((f) => f[0] === "Rectangle") ? "Rectangle" : "Corners", "Radius"],
          a,
        );
      case "twist":
      case "bevel":
      case "round":
        return set(["Effect", { twist: "Angle", bevel: "Size", round: "Round" }[word]], b, +a);
      case "param":
        return set(["Effect", a], c, +b);
      case "flare":
        return b === "swell" ? set(["Serif", b], c) : set([a.toUpperCase(), b], c);
      case "turn":
        if (a === "smooth" || a === "corner") return command("smoothTurn", +(a === "smooth"));
        return set(["Pivot rotate", "Angle"], a);
      case "lift":
      case "carry":
      case "drop":
        return carry(word, a, b, c ?? 0, pace);
      case "relation":
        return relation(+a, b);
      case "relate": {
        // 付けられない関係を試す場面もあるので、断られても失敗にしない。
        const kind = host.studio().relations.find(([n]) => n.toLowerCase() === rest);
        if (!kind) return fail(`${rest} がありません`);
        host.call("relate", kind[0]);
        return host.sync();
      }
      case "symmetry":
        if (a === "release") return command("releaseSymmetry");
        return host.symmetry(["mirror", "point", "radial"].indexOf(a));
      case "blend":
        return command(
          { "": "blend", release: "releaseBlend", expand: "expandBlend", spread: "spread" }[a],
          5,
        );
      case "part":
        if (Number.isNaN(p[0]))
          return command({ unique: "unique", detach: "detach", reset: "resetLook" }[a]);
        pointer = p;
        pressed = true;
        if (!host.part(p)) fail("置ける Part がありません");
        return ghost();
      case "edits":
        return command({ reset: "resetEdits", discard: "discardEdits", path: "makePath" }[a]);
      case "problem":
        if (a === "fix" || a === "keep") return command(a, (b ?? 1) - 1);
        return host.problem(a === "next" ? null : (b ?? 1) - 1);
      case "effect":
        return effect(a, b ?? 0);
      case "menu": {
        const { menus } = host;
        if (a === "context" || a === "radial") {
          await moveTo([+b, +c], pace);
          host.menu(a, pointer);
        } else if (a === "sub" && !menus.sub(b)) fail(`${b} のメニューを開けません`);
        else if (a === "flick" && !menus.flick(+b, +c)) fail("ラジアルメニューが開いていません");
        else if (a === "close") menus.close();
        return;
      }
      case "dock":
        return dock(a, b, c, pace);
      case "theme":
        return host.action("theme");
      case "effects":
        host.docks.effects();
        return host.sync();
      case "fill":
        return command("fill", parseInt(a, 16));
      case "align":
        return command("align", name);
      case "arrange":
        return command("arrange", name);
      case "kind":
        return command("anchor", name);
      case "balance":
        return command("balance");
      case "serif":
        if (a === "flip") return command("swap");
        return command(
          "style",
          host.options.styles.findIndex((s) => s.toLowerCase() === a),
        );
      case "curl":
        return command("curl", ["circle", "arch", "log"].indexOf(a));
      default:
        if (fields[word]) return set(fields[word], a);
        fail(`${word} は台本の行として読めません`);
    }
  }
  async function play(steps, pace, pause) {
    for (const line of steps) {
      try {
        await step(line, pace);
      } catch (error) {
        fail(`${line.join(" ")}: ${error.message}`);
      }
      ghost();
      await wait(pause);
    }
  }
  /** 場面を開き直して準備を終え、手動の操作に渡す。demo のときは続けて手本を再生する。 */
  async function begin(next, demo = false) {
    stop();
    if (!fast) host.started();
    showingKeys = false;
    at = next;
    const scene = scenes[at];
    playing = true;
    held = "none";
    pointer = null;
    pressed = false;
    caption = label = "";
    render();
    host.calm(true);
    if (host.open(scene.art, art[scene.art]) === undefined) fail(host.notice());
    if (!fast) history.replaceState(null, "", location.pathname + location.search + "#" + scene.name);
    await play(scene.setup, 1, 10);
    host.calm(fast);
    if (demo) {
      demoing = true;
      ghost();
      await wait(600);
      await play(scene.demo, 22, 450);
      host.tell("Demo が終わりました。Reset を押すと、最初の状態から試せます。");
    }
    playing = demoing = false;
    mark(0);
    ghost();
    host.sync();
  }
  function stop() {
    run++;
    if (playing) host.cancel();
    playing = demoing = false;
    pressed = false;
    mark(0);
    ghost();
  }
  /** Demo を今の状態のまま止めて、利用者に渡す。止めたときは true を返す。 */
  function interrupt() {
    if (!demoing) return false;
    stop();
    host.tell("Demo を止めました。続きから操作できます。Reset を押すと、最初の状態に戻ります。");
    return true;
  }
  function leave() {
    stop();
    showingKeys = false;
    at = -1;
    history.replaceState(null, "", location.pathname + location.search);
    render();
  }
  const start = () => host.discard(() => begin(0, true));
  card.onclick = (e) => {
    const op = e.target.closest("button")?.dataset.step;
    if (!op) return;
    e.stopPropagation();
    const turn = (d) => begin((at + d + scenes.length) % scenes.length, true);
    if (op === "keys" || op === "back") {
      interrupt();
      showingKeys = op === "keys";
      render();
    } else if (op === "start") start();
    else if (op === "prev") turn(-1);
    else if (op === "next") turn(1);
    else if (op === "leave") host.leave();
    else if (op === "feedback") host.feedback();
    else begin(at, op === "demo");
  };
  card.onchange = (e) => {
    e.stopPropagation();
    begin(+e.target.value, true);
  };
  const place = () => {
    const name = decodeURIComponent(location.hash.slice(1));
    return tutorials.findIndex(([, id, aliases]) => id === name || aliases.includes(name));
  };
  window.onhashchange = () => {
    if (place() >= 0 && place() !== at) host.discard(() => begin(place(), true));
  };
  return {
    get playing() {
      return playing;
    },
    get fast() {
      return fast;
    },
    get active() {
      return at >= 0;
    },
    get scene() {
      return scenes[at] && { name: scenes[at].name, title: scenes[at].title };
    },
    /** 準備と Demo の間は、本物のマウスとキーボードを受け付けない。Demo は interrupt で止める。 */
    blocks: (e) => playing && !e.script,
    reset: () => begin(at),
    ghost,
    render,
    start,
    leave,
    stop,
    interrupt,
    async load() {
      const response = await fetch("./scenes.json");
      if (!response.ok) throw Error(response.status);
      const data = await response.json();
      shortcuts = data.shortcuts.trim().split(/\r?\n/).map((line) => line.split("\t"));
      art = data.art;
      ({ genres, tutorials } = catalog(data.catalog));
      const scripts = new Map(data.scenes);
      scenes = tutorials.map(([, name]) => parse(name, scripts.get(name)));
      render();
      const check = new URLSearchParams(location.search).get("check");
      if (check !== null) {
        // 個別の回帰テストは旧台本の名前でも指定できる。
        if (check && !scenes.some((scene) => scene.name === check)) {
          if (!scripts.has(check)) failures.push(check);
          else scenes.push(parse(check, scripts.get(check)));
        }
        return this.check(check);
      }
      if (place() >= 0) await begin(place(), true);
    },
    /** 全場面を待ち時間なしで再生し、expect を確かめる。web/check.mjs から使う。 */
    async check(name) {
      fast = true;
      for (let k = 0; k < scenes.length; k++) {
        if (name && scenes[k].name !== name) continue;
        await begin(k);
        if (scenes[k].name === "56-direct") {
          card.querySelector('[data-step="keys"]').click();
          const list = card.querySelector(".shortcuts");
          if (!list || list.querySelectorAll("kbd").length < 4) failures.push("Shortcuts");
          await window.reviewShot?.(scenes[k].name, "shortcuts");
          card.querySelector('[data-step="back"]').click();
          if (+card.querySelector("select").value !== k) failures.push("Shortcuts Back");
        }
        playing = true;
        await play(scenes[k].demo, 0, 0);
        playing = false;
      }
      window.reviewDone?.(failures);
    },
  };
}
