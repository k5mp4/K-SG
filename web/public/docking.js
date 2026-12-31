// 右パネルの左に出るパネル。選択に合わせて開き、名前をドラッグして左右の列や好きな位置に置ける。
// 配置は core の PanelLayout が持つ。寸法と行き先の判定は GPUI 版の crates/k-sg/src/panels.rs に合わせる。
import { memory, t } from "./lang.js";
import { ICONS } from "./menus.js";
const $ = (id) => document.getElementById(id);

/** パネルの幅と、名前の行の高さ。 */
export const WIDE = 256,
  HEAD = 34;
/** キャンバスの端からこの距離に入ると、そこに列を作る。 */
const BAND = 48;
/** 図形のために残す幅。閉じているパネルの分まで空けるのは、AMPLE が残るときだけ。 */
const ROOM = 280,
  AMPLE = 480;
/** キャンバスがこれより狭いときは、パネルを右パネルの中に並べる。 */
const TIGHT = 680;
const KEY = "k-sg-panels";

/** 表示するパネルのある列を、左右の端から順に並べる。幅 w のキャンバスの左上を原点にする。 */
export function columns(layout, shown, w) {
  const all = [];
  for (const side of ["Left", "Right"]) {
    let x = side === "Left" ? 0 : w - WIDE;
    for (const column of layout[side.toLowerCase()]) {
      const kinds = column.filter((kind) => shown.includes(kind));
      if (!kinds.length) continue;
      all.push({ side, key: column[0], kinds, x0: x, x1: x + WIDE });
      x += side === "Left" ? WIDE : -WIDE;
    }
  }
  return all;
}
/** 列に覆われていない範囲。 */
export function between(w, all) {
  let [x0, x1] = [0, w];
  for (const c of all) {
    if (c.side === "Left") x0 = Math.max(x0, c.x1);
    else x1 = Math.min(x1, c.x0);
  }
  return [x0, Math.max(x0, x1)];
}
/** (x, y) で放したときの行き先。corner はそのときのパネルの左上、areas は表示中のパネルの上端と下端。 */
export function landing([x, y], corner, w, all, areas) {
  const here = all.find((c) => x >= c.x0 && x < c.x1);
  if (here) {
    const above = here.kinds.find((kind) => areas[kind] && y < (areas[kind][0] + areas[kind][1]) / 2);
    return { Beside: { other: above ?? here.kinds.at(-1), below: !above } };
  }
  const [x0, x1] = between(w, all);
  // キャンバスの外まで運ぶと、ほかの列より外側に置く。
  if (x < x0 + BAND) return { Column: { side: "Left", inner: x >= 0 } };
  if (x >= x1 - BAND) return { Column: { side: "Right", inner: x < w } };
  return { Float: { x: corner[0], y: corner[1] } };
}
const within = (v, low, high) => Math.max(low, Math.min(high, v));
/** 名前の行がいつも手の届く場所にあるようにする。 */
export const reachable = ({ x, y }, w, h) => [
  within(x, 0, Math.max(0, w - WIDE)),
  within(y, 0, Math.max(0, h - HEAD - 8)),
];

export const glyph = (name) => `<svg viewBox="0 0 24 24"><path d="${ICONS[name]}" /></svg>`;

export function createDocking(host) {
  const root = $("panels"),
    main = root.parentElement;
  const frames = new Map(),
    lanes = new Map();
  const mark = document.createElement("div");
  mark.className = "landing";
  let layout,
    // この端末に保存する配置を使っているか。チュートリアルでは保存しない。
    own = false,
    found = { panels: [] },
    shown = [],
    waiting = false,
    adding = false,
    known = { chosen: "", used: [] },
    free = [0, 0],
    bodies = {},
    fitted = "",
    h = null;

  const tight = () => main.clientWidth < TIGHT;
  const panel = (kind) => found.panels.find((p) => p.name === kind);
  const show = (kind) =>
    layout.open.includes(kind) ? "Open" : layout.closed.includes(kind) ? "Closed" : "Auto";
  const usable = (kind) => !!panel(kind) && !panel(kind).lack;
  /** 運んでいるパネルは、列から抜けている。 */
  const docked = () => shown.filter((kind) => !(h?.moved && h.kind === kind));
  const here = () => columns(layout, docked(), main.clientWidth);

  function change(...step) {
    const next = host.call("layout", ...step);
    if (!next) return;
    layout = next;
    if (own) memory.set(KEY, JSON.stringify(layout));
  }
  /** この端末に保存した配置に戻す。 */
  function load() {
    borrow();
    const saved = memory.get(KEY);
    if (saved) layout = host.call("layout", "read", saved) ?? layout;
    own = true;
  }
  /** 最初の配置を使い、保存した配置には触れない。 */
  function borrow() {
    own = false;
    h = null;
    shown = [];
    adding = false;
    known = { chosen: "", used: [] };
    change("usual");
  }

  /** 開くパネルを、選択とツールから決める。ドラッグ中は呼ばれない。 */
  function update() {
    found = host.contents();
    const chosen = host.chosen();
    const wanted = [];
    const used = found.panels.map((p, k) => {
      if (p.lack) return 0;
      // 閉じたパネルでも、同じ図形に効果や関係を加えたときは、結果を見せる。
      if (known.chosen === chosen && p.used > known.used[k] && show(p.name) === "Closed")
        change("show", p.name, "Auto");
      const state = show(p.name);
      if (state === "Open" || (state === "Auto" && p.opens)) wanted.push(p.name);
      return p.used;
    });
    known = { chosen, used };
    // ポインターの下を覆うときは、離れるまで待つ。ダブルクリックの2回目がパネルに当たらないようにする。
    const at = tight() ? null : host.mouse();
    waiting = wanted.some((kind) => !shown.includes(kind)) && !!at && covers(at, wanted);
    shown = waiting ? wanted.filter((kind) => shown.includes(kind)) : wanted;
    free = tight() ? [0, main.clientWidth] : between(main.clientWidth, here());
    return found;
  }
  function covers([x, y], wanted) {
    const { clientWidth: w, clientHeight: tall } = main;
    const [x0, x1] = between(w, columns(layout, wanted, w));
    if (x < x0 || x >= x1) return true;
    return layout.floating.some((f) => {
      if (!wanted.includes(f.panel) || shown.includes(f.panel)) return false;
      const [left, top] = reachable(f, w, tall);
      return x >= left && x < left + WIDE && y >= top && y < top + tall / 2;
    });
  }
  /** 図形を収める範囲。パネルが開く場所を最初から空けておき、開いても図形が隠れないようにする。 */
  function room() {
    const w = main.clientWidth;
    if (tight()) return [0, w];
    const opens = found.panels.map((p) => p.name).filter((kind) => show(kind) !== "Closed");
    const clear = between(w, columns(layout, opens, w));
    return [clear, free].find(([x0, x1], k) => x1 - x0 >= [AMPLE, ROOM][k]) ?? [0, w];
  }

  // 表示。

  function head(kind) {
    const folded = layout.folded.includes(kind);
    const { used } = panel(kind) ?? {};
    const tip = tight()
      ? t("ダブルクリックでたたむ")
      : t("ドラッグで、左右の列や好きな位置に移動") + "\n" + t("ダブルクリックでたたむ");
    return `<div class="head">
      <button data-action="foldPanel" data-arg="${kind}" title="${folded ? t("開く") : t("たたむ")}" aria-expanded="${!folded}">${glyph(folded ? "next" : "down")}</button>
      <strong title="${tip}">${kind === "Tool" ? host.title() : kind}</strong>${used ? `<small>${used}</small>` : ""}
      <button data-action="closePanel" data-arg="${kind}" title="${t("閉じる")}\n${t("右の Panels で開き直せます")}">${glyph("remove")}</button></div>`;
  }
  const inner = (kind) => (layout.folded.includes(kind) ? "" : bodies[kind]);
  function frame(kind) {
    if (!frames.has(kind)) {
      const node = document.createElement("div");
      node.dataset.panel = kind;
      node.innerHTML = '<div></div><div class="panel"></div>';
      frames.set(kind, { node, html: [] });
    }
    const { node, html } = frames.get(kind);
    [head(kind), inner(kind)].forEach((text, k) => {
      if (html[k] !== text) node.children[k].innerHTML = html[k] = text;
    });
    return node;
  }
  const fill = (node, list) => {
    if (list.length !== node.children.length || list.some((child, k) => child !== node.children[k]))
      node.replaceChildren(...list);
  };
  function place(node, name, [x, y], tall) {
    node.className = "frame " + name;
    node.style.left = x + "px";
    node.style.top = y + "px";
    node.style.maxHeight = within(tall, HEAD * 3, main.clientHeight) + "px";
  }
  /** パネルを列と浮いた位置に並べ、ツールバーをその間に置く。 */
  function arrange() {
    const { clientWidth: w, clientHeight: tall } = main;
    if (tight()) {
      free = [0, w];
      root.replaceChildren();
    } else {
      const all = here();
      free = between(w, all);
      const list = all.map((c) => {
        const lane = lanes.get(c.key) ?? document.createElement("div");
        lanes.set(c.key, lane);
        lane.className = "column " + c.side.toLowerCase();
        lane.style.left = c.x0 + "px";
        fill(
          lane,
          c.kinds.map((kind) => {
            const node = frame(kind);
            node.className = "frame";
            node.removeAttribute("style");
            return node;
          }),
        );
        return lane;
      });
      for (const f of layout.floating) {
        if (!docked().includes(f.panel)) continue;
        const at = reachable(f, w, tall);
        const node = frame(f.panel);
        place(node, "floating", at, tall - at[1] - 8);
        list.push(node);
      }
      if (h?.moved && goalMark()) list.push(mark);
      fill(root, list);
    }
    main.style.setProperty("--left", free[0] + "px");
    main.style.setProperty("--right", w - free[1] + "px");
    const key = [w, ...free, $("presets").hidden].join();
    if (key !== fitted) toolbar(w);
    fitted = key;
  }
  /** ツールバーは、覆われない限り元の場所に置いたままにする。 */
  function toolbar(w) {
    const bar = $("dock");
    bar.style.left = bar.style.maxWidth = "";
    if (tight() || free[1] - free[0] === w) return;
    bar.style.maxWidth = "none";
    const half = Math.min(bar.offsetWidth / 2 + 8, (free[1] - free[0]) / 2);
    const middle = within(w / 2, free[0] + half, free[1] - half);
    bar.style.left = middle + "px";
    bar.style.maxWidth = 2 * Math.min(middle - free[0], free[1] - middle) - 12 + "px";
  }
  /** 中身を描き直す。狭い画面では、右パネルに入れる HTML を返す。 */
  function render(html) {
    bodies = html;
    arrange();
    if (!tight()) return "";
    return shown
      .map((kind) => `<div class="frame" data-panel="${kind}">${head(kind)}<div class="panel">${inner(kind)}</div></div>`)
      .join("");
  }

  // 移動。

  const origin = () => main.getBoundingClientRect();
  function take(kind, x, y, pointer = -1) {
    if (tight() || !shown.includes(kind)) return false;
    const r = frame(kind).getBoundingClientRect();
    h = { kind, pointer, from: [x, y], at: [x, y], grip: [x - r.left, y - r.top], moved: false };
    return true;
  }
  function start() {
    h.moved = true;
    document.body.classList.add("docking");
    if (h.pointer >= 0) root.setPointerCapture(h.pointer);
    const node = frame(h.kind);
    if (h.pointer < 0) {
      const arrow = document.querySelector("#script svg").cloneNode(true);
      arrow.style.cssText = `left:${h.grip[0]}px;top:${h.grip[1]}px`;
      node.append(arrow);
      h.arrow = arrow;
    }
    document.body.append(node);
  }
  /** つかんでいるあいだは true。行き先は毎回、つかんだ位置から計算する。 */
  function carry(x, y) {
    if (!h) return false;
    h.at = [x, y];
    if (!h.moved && Math.hypot(x - h.from[0], y - h.from[1]) < 4) return true;
    if (!h.moved) start();
    arrange();
    const view = origin();
    const corner = [x - h.grip[0], y - h.grip[1]];
    const areas = {};
    for (const kind of docked()) {
      const r = frame(kind).getBoundingClientRect();
      areas[kind] = [r.top - view.top, r.bottom - view.top];
    }
    const local = ([a, b]) => [a - view.left, b - view.top];
    h.areas = areas;
    h.goal = landing(local([x, y]), local(corner), main.clientWidth, here(), areas);
    place(frame(h.kind), "floating held", corner, view.bottom - Math.max(corner[1], view.top));
    arrange();
    host.draw();
    return true;
  }
  /** 行き先に出す青い帯か線。浮かせるときは出さない。 */
  function goalMark() {
    const { Column, Beside } = h.goal ?? {};
    const { clientWidth: w, clientHeight: tall } = main;
    const put = (left, top, width, height) =>
      Object.assign(mark.style, { left: left + "px", top: top + "px", width: width + "px", height: height + "px" });
    mark.classList.toggle("line", !!Beside);
    if (Column) {
      const after = host.call("layout", "try", h.kind, h.goal);
      const lane = columns(after, [...docked(), h.kind], w).find((c) => c.kinds.includes(h.kind));
      return put(lane.x0, 0, WIDE, tall);
    }
    if (Beside) {
      const lane = here().find((c) => c.kinds.includes(Beside.other));
      const y = h.areas[Beside.other][+Beside.below];
      return lane && put(lane.x0, within(y, 2, tall - 2) - 2, WIDE, 4);
    }
    return null;
  }
  function finish(keep) {
    const was = h;
    h = null;
    if (!was) return false;
    was.arrow?.remove();
    document.body.classList.remove("docking");
    if (was.moved) {
      if (was.pointer >= 0 && root.hasPointerCapture(was.pointer)) root.releasePointerCapture(was.pointer);
      frame(was.kind).remove();
      if (keep) change("place", was.kind, was.goal);
      host.sync();
    }
    return true;
  }

  $("workspace").addEventListener("pointerdown", (e) => {
    const line = e.target.closest(".frame .head");
    if (!line || e.button || h || e.target.closest("button") || host.blocks(e)) return;
    e.preventDefault();
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    take(line.closest(".frame").dataset.panel, e.clientX, e.clientY, e.pointerId);
  });
  $("workspace").addEventListener("dblclick", (e) => {
    const line = e.target.closest(".frame .head");
    if (line && !e.target.closest("button") && !host.blocks(e))
      host.action("foldPanel", line.closest(".frame").dataset.panel);
  });
  document.addEventListener("pointermove", (e) => h?.pointer === e.pointerId && carry(e.clientX, e.clientY));
  document.addEventListener("pointerup", (e) => h?.pointer === e.pointerId && finish(true));
  for (const type of ["pointercancel", "lostpointercapture"])
    document.addEventListener(type, (e) => h?.pointer === e.pointerId && finish(false));

  return {
    load,
    borrow,
    update,
    render,
    room,
    get free() {
      return free;
    },
    /** 開くのを待っているパネルがある。 */
    get waiting() {
      return waiting;
    },
    get held() {
      return !!h;
    },
    get shown() {
      return shown;
    },
    /** 種類の一覧を開いているか。使っている効果がなければ、最初から開いておく。 */
    adding: () => adding === !!panel("Effects")?.used,
    toggleAdding: () => (adding = !adding),
    /** 台本の effects。Effects パネルと、追加する種類の一覧を開くか閉じる。 */
    effects() {
      const used = !!panel("Effects")?.used;
      const open = shown.includes("Effects") && adding === used;
      adding = used && !open;
      change("show", "Effects", open ? "Auto" : "Open");
    },
    usual: () => layout.usual,
    usable,
    toggle(kind) {
      if (!usable(kind)) return;
      const { opens } = panel(kind);
      const on = shown.includes(kind);
      change("show", kind, on === opens ? (on ? "Closed" : "Open") : "Auto");
    },
    close: (kind) => change("show", kind, usable(kind) && !panel(kind).opens ? "Auto" : "Closed"),
    fold: (kind) => change("fold", kind),
    reset: () => change("reset"),
    take,
    carry,
    drop: () => finish(true),
    leave: () => finish(false),
    /** 台本が運ぶときの、つかんでいる位置と行き先。 */
    at: () => h?.at,
    grab(kind) {
      const r = shown.includes(kind) && !tight() && frame(kind).getBoundingClientRect();
      return !!r && take(kind, r.left + 70, r.top + 16);
    },
    spot(where, a, b) {
      const view = origin();
      const middle = view.top + view.height / 2;
      if (where === "left") return [view.left + free[0] + 24, middle];
      if (where === "right") return [view.left + free[1] - 24, middle];
      if (where === "to") return [view.left + +a, view.top + +b];
      if (!docked().includes(a)) return null;
      const r = frame(a).getBoundingClientRect();
      const y = where === "below" ? r.bottom - 4 : r.top + 4;
      return [r.left + r.width / 2, Math.min(y, view.bottom - 4)];
    },
    hint() {
      if (!h?.goal) return null;
      if (h.goal.Column) return "離すと、ここに列を作ってドッキング　·　Esc で取り消し";
      if (h.goal.Beside) return "離すと、線の位置にドッキング　·　Esc で取り消し";
      return "離すと、ここに浮かべます　·　左右の端かパネルの上でドッキング　·　Esc で取り消し";
    },
  };
}
