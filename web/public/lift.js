// 左パネルの行を運ぶ。Layers の中で順序を変え、Relations の入れ物に図形を出し入れする。
import { t } from "./lang.js";
import { INDENT, LINE, redrawTree, slide, stay, unfold } from "./panels.js";
const $ = (id) => document.getElementById(id);
/** 一覧の端からこの距離に入ると、一覧が動く。 */
const EDGE = 26;
const inside = (r, x, y) => x >= r.left && x <= r.right && y >= r.top && y <= r.bottom;

export function createLift(host) {
  const tree = $("tree"),
    ties = $("ties");
  let l = null;
  const rows = () => [...tree.querySelectorAll("[data-row]")];
  const list = () => ties.querySelector(".list");

  /** 行を押した。動かすまでは、ただのクリックとして扱う。 */
  function press(line, x, y, pointer) {
    const r = line.getBoundingClientRect();
    l = {
      line,
      pointer,
      row: line.dataset.row,
      tie: line.dataset.member && line.dataset.tie,
      item: line.dataset.member,
      from: [x, y],
      at: [x, y],
      grip: [x - r.left, y - r.top],
      taken: [],
    };
  }
  function start() {
    const { width } = l.line.getBoundingClientRect();
    stay();
    if (l.item) {
      l.taken = [l.item];
      host.pick(l.item);
    } else {
      l.taken = host.call("lifted", l.row) ?? [l.row];
      if (l.taken.length === 1) host.pick(l.row);
    }
    // 選び直すと行が作り直されるので、改めて探す。
    const line = l.item
      ? ties.querySelector(`[data-tie="${l.tie}"][data-member="${l.item}"]`)
      : tree.querySelector(`[data-row="${l.row}"]`);
    if (!line) return cancel();
    let skip = Infinity;
    l.rest = rows().filter((line) => {
      const depth = +line.dataset.depth;
      if (depth > skip) return false;
      skip = l.item || !l.taken.includes(line.dataset.row) ? Infinity : depth;
      return skip === Infinity;
    });
    l.depth = +(line.dataset.depth ?? 0);
    l.moved = true;
    l.ghost = line.cloneNode(true);
    l.ghost.className = "layer held";
    l.ghost.removeAttribute("data-row");
    l.ghost.style.width = Math.min(width, 220) + "px";
    l.ghost.style.paddingLeft = "8px";
    if (l.taken.length > 1) {
      const more = document.createElement("span");
      more.className = "more";
      more.textContent = l.taken.length;
      l.ghost.append(more);
    }
    l.grip[0] = Math.max(0, l.grip[0] - l.depth * INDENT);
    if (l.pointer < 0) {
      const arrow = document.querySelector("#script svg").cloneNode(true);
      arrow.style.display = arrow.style.transform = "";
      l.arrow = arrow.style;
      l.ghost.append(arrow);
    }
    document.body.append(l.ghost);
    document.body.classList.add("lifting");
    if (l.pointer >= 0) tree.setPointerCapture(l.pointer);
    requestAnimationFrame(scroll);
  }
  /** ポインターの下で放すと、何が起きるか。 */
  function goal() {
    const [x, y] = l.at;
    if (list() && inside(ties.getBoundingClientRect(), x, y)) {
      const line = [...list().children].find((line) => inside(line.getBoundingClientRect(), x, y));
      const tie = line?.dataset.tie;
      if (!tie || tie === l.tie) return null;
      return { join: tie, fault: host.call("canJoin", +tie, l.taken) };
    }
    if (l.item) {
      const free = host.links().find((r) => r[0] === +l.tie)?.[6].find((m) => m[0] === +l.item)?.[1];
      const fault = "外すと成り立たなくなります。関係ごとなくすには Remove を押してください";
      return { leave: l.tie, fault: free ? null : fault };
    }
    const box = tree.getBoundingClientRect();
    const near = { left: box.left - 20, right: box.right + 30, top: box.top - 46, bottom: box.bottom + 7 };
    if (!inside(near, x, y)) return null;
    const top = y - l.grip[1] - box.top - 7 + tree.scrollTop;
    const gap = Math.max(0, Math.round(top / LINE));
    const depth = Math.max(0, l.depth + Math.round((x - l.from[0]) / INDENT));
    const ask = gap + " " + depth;
    if (l.asked !== ask) {
      l.asked = ask;
      const all = l.rest.map((line) => [line.dataset.row, +line.dataset.depth]);
      l.found = host.call("land", l.taken, all, gap, depth);
    }
    return l.found;
  }
  function aim() {
    const next = goal();
    // 関係の名前を隠さないように、少しずらす。
    const aside = next?.join ? [36, 20] : [0, 0];
    l.ghost.style.left = l.at[0] - l.grip[0] + aside[0] + "px";
    l.ghost.style.top = l.at[1] - l.grip[1] + aside[1] + "px";
    if (l.arrow) {
      l.arrow.left = l.grip[0] - aside[0] + "px";
      l.arrow.top = l.grip[1] - aside[1] + "px";
    }
    const key = JSON.stringify(next);
    if (key === l.key) return;
    l.key = key;
    l.goal = next;
    slide(tree, arrange);
    $("layers").classList.toggle("fault", !!next?.fault);
    l.ghost.classList.toggle("fault", !!next?.fault);
    for (const line of ties.querySelectorAll("[data-tie]")) {
      line.classList.toggle("into", line.dataset.tie === next?.join);
      const own = line.dataset.member === l.item && line.dataset.tie === l.tie;
      line.classList.toggle("away", !!l.item && own && !!next?.leave);
    }
    host.draw();
  }
  /** 運ぶ行を除き、行き先に隙間を空ける。 */
  function arrange() {
    tree.querySelector(".gap")?.remove();
    const to = l.goal?.to;
    const kept = new Set(l.rest);
    for (const line of rows()) {
      line.classList.toggle("taken", !!to && !kept.has(line));
      line.classList.toggle("away", !to && !kept.has(line));
      line.classList.toggle("into", !!to && line.dataset.row === l.goal.into);
    }
    if (!to) return;
    const gap = document.createElement("div");
    gap.className = "gap";
    gap.style.marginLeft = l.goal.depth * INDENT + "px";
    const next = l.rest[l.goal.gap];
    if (next) next.before(gap);
    else tree.append(gap);
  }
  /** 端に着いたら、経過時間に合わせて一覧を動かす。 */
  function scroll(now, last = now) {
    if (!l?.moved) return;
    const [x, y] = l.at;
    for (const node of [tree, list()]) {
      const r = node?.getBoundingClientRect();
      if (!r || x < r.left - 20 || x > r.right + 20) continue;
      const push = Math.max(0, y - r.bottom + EDGE) - Math.max(0, r.top + EDGE - y);
      // 隣の一覧の上にいるときは動かさない。
      if (!push || y < r.top - EDGE * 2 || y > r.bottom + 7) continue;
      const before = node.scrollTop;
      node.scrollTop += ((push / EDGE) * 700 * Math.min(50, now - last)) / 1000;
      if (node.scrollTop !== before) aim();
    }
    requestAnimationFrame((next) => scroll(next, now));
  }
  /** 運んでいるあいだは true。 */
  function move(x, y) {
    if (!l) return false;
    l.at = [x, y];
    if (!l.moved && Math.hypot(x - l.from[0], y - l.from[1]) >= 4) start();
    if (l?.moved) aim();
    return !!l?.moved;
  }
  function finish(from) {
    const was = l;
    l = null;
    if (!was?.moved) return false;
    was.ghost.remove();
    document.body.classList.remove("lifting");
    $("layers").classList.remove("fault");
    for (const line of ties.querySelectorAll(".into, .away")) line.classList.remove("into", "away");
    if (was.pointer >= 0 && tree.hasPointerCapture(was.pointer)) tree.releasePointerCapture(was.pointer);
    redrawTree(from);
    return true;
  }
  /** 放した場所に移す。動かしていなければ false を返し、クリックに任せる。 */
  function drop() {
    if (!l?.moved) return finish();
    const { goal: to, taken, item, ghost } = l;
    const top = ghost.getBoundingClientRect().top;
    finish(new Map(item ? [] : taken.map((row, k) => [row, top + k * LINE])));
    stay();
    if (!to) return host.done();
    const name = host.links().find((r) => r[0] === +(to.join ?? to.leave))?.[2];
    if (to.fault) return host.done(to.fault);
    if (to.join) {
      if (host.call("joinLayers", +to.join, taken) === undefined) return host.done();
      return host.done(t(`${name} に加えました`));
    }
    if (to.leave) return host.takeOut(+to.leave, +item);
    if (host.call("stack", taken, to.to) !== undefined && to.into) unfold(to.into);
    host.done();
  }
  function cancel() {
    if (finish()) host.done();
  }
  function hint() {
    if (!l?.moved) return "";
    const to = l.goal;
    if (to?.fault) return to.fault;
    const name = host.links().find((r) => r[0] === +(to?.join ?? to?.leave))?.[2];
    if (to?.join) return t(`離すと ${name} に加える　·　Esc で取り消し`);
    if (to?.leave) return t(`離すと ${name} から外す　·　Esc で取り消し`);
    if (to) return "離すとここへ移動　·　左右に動かすとグループの中と外を切り替え　·　Esc で取り消し";
    return list()
      ? "Layers で順序を変更　·　Relations に重ねて関係に加える　·　Esc で取り消し"
      : "Layers の中で離すと順序を変更　·　Esc で取り消し";
  }

  document.addEventListener("pointerdown", (e) => {
    // 指でなぞる操作は、一覧のスクロールに使う。
    if (host.blocks(e) || e.button || e.pointerType === "touch") return;
    const line = e.target.closest("#tree .name, #tree [data-action=groupLayer], #ties .member .name");
    if (line) press(line.closest(".layer"), e.clientX, e.clientY, e.pointerId);
  });
  document.addEventListener("pointermove", (e) => {
    if (l?.pointer !== e.pointerId) return;
    if (e.buttons) move(e.clientX, e.clientY);
    else cancel();
  });
  document.addEventListener("pointerup", (e) => l?.pointer === e.pointerId && drop());
  document.addEventListener("pointercancel", (e) => l?.pointer === e.pointerId && cancel());

  /** 台本の行番号（1から）の位置。 */
  function place(kind, k) {
    if (kind === "canvas") {
      const r = document.querySelector("canvas").getBoundingClientRect();
      return [r.left + r.width / 2, r.top + r.height / 2];
    }
    if (kind === "relation") {
      list()?.children[k - 1]?.scrollIntoView({ block: "nearest" });
      const r = list()?.children[k - 1]?.getBoundingClientRect();
      return r && [r.left + 70, r.top + r.height / 2];
    }
    const r = tree.getBoundingClientRect();
    return [r.left + 77, r.top + 7 - tree.scrollTop + (k - 0.5) * LINE];
  }
  return {
    get active() {
      return !!l?.moved;
    },
    move,
    drop,
    cancel,
    hint,
    place,
    /** 台本で行をつかむ。 */
    take(kind, k) {
      const line = kind === "relation" ? list()?.children[k - 1] : rows()[k - 1];
      if (!line || (kind === "relation" && !line.dataset.member)) return false;
      press(line, ...place(kind, k), -1);
      return true;
    },
    at: () => l?.at,
    fault: () => (l?.goal ? l.goal.fault : "nothing would happen here"),
  };
}
