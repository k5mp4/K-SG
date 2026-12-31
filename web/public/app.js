import { renderCanvas } from "./canvas.js";
import { calm, renderPanels, updateFields, fold, refollow, resetLayers } from "./panels.js";
import { createLift } from "./lift.js";
import { createReview } from "./review.js";
import { createMenus } from "./menus.js";
import { createDocking } from "./docking.js";
import { openFeedback } from "./feedback.js";
import { createFonts, family, showNames, styleLike, FIRST } from "./fonts.js";
import { createTyping } from "./typing.js";
import { chooseLanguage, switchLanguage, t } from "./lang.js";
import { started, welcome } from "./welcome.js";
const $ = (id) => document.getElementById(id);
const canvas = document.querySelector("canvas");

const hint = $("hint");
await chooseLanguage();
const decoder = new TextDecoder();
let wasm;
try {
  const response = await fetch("./playground.wasm");
  if (!response.ok) throw Error(response.status);
  wasm = (await WebAssembly.instantiate(await response.arrayBuffer())).instance.exports;
} catch (error) {
  hint.textContent = t("編集エンジンを読み込めませんでした。ビルドと配信先を確認してください。");
  throw error;
}

let width,
  height,
  scale = 1,
  left,
  top,
  state,
  gesture,
  scrub;
let mode = 0,
  tool = "select",
  space = false,
  preview = false,
  grid = true;
let cursor, lastClick, notice, modal, symmetry, plan, details, tunni, look, glide, carry, problem;
let comb = false,
  joints = true;
// 一覧に出す書体の種類、続けてクリックした回数、新しい文字に使う書体。
let picking = false,
  clicks = 1,
  face = [FIRST.Gothic, "Regular"];
const gone = new Set();
// ポインターがキャンバスの外にあるときは、何にも重なっていないものとして扱う。
let over = false,
  held = [false, false];
const AWAY = [1e9, 1e9];
canvas.onmousedown = (e) => e.preventDefault();
const small = matchMedia("(max-width: 750px)");
let pointer = [420, 164],
  sample = $("sample").value;
const hand = () => tool === "pan" || space || preview;
const encoder = new TextEncoder();
function read(ptr) {
  return JSON.parse(decoder.decode(new Uint8Array(wasm.memory.buffer, ptr, wasm.snapshot_len())));
}
function call(...args) {
  const bytes = encoder.encode(JSON.stringify(args));
  const ptr = wasm.input(bytes.length);
  new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes);
  const result = read(wasm.dispatch(bytes.length));
  if (result.Err) notice = result.Err;
  return result.Ok;
}
const options = call("options");
const fonts = createFonts((name, style, data) => {
  const ptr = wasm.font(data.length);
  new Uint8Array(wasm.memory.buffer, ptr, data.length).set(data);
  if (call("addFont", name, style) === undefined) throw Error(notice);
});
const FAILED = "書体を Google Fonts から読み込めませんでした。通信を確認して、もう一度選んでください。";
/** 書体を読み、文字に使えるようになったら true を返す。 */
async function loadFont(name, style) {
  const file = fonts.load(name, style);
  if (fonts.busy) requestAnimationFrame(() => state && sync());
  const ok = await file;
  gone[ok ? "delete" : "add"](name + "\n" + style);
  if (!ok) notice = family(name) ? FAILED : t(`${name} は一覧にないので、文字を変えられません。`);
  return ok;
}
/** 入力中か選んでいる文字、なければこれから入力する文字の書体を変える。 */
async function setFont(name, style) {
  style = styleLike(family(name), style);
  const wanted = state?.studio.text.wanted ?? [];
  // 一緒に変わるほかの文字にも、その書体が必要になる。
  await Promise.all(wanted.map((f) => fonts.load(...f)));
  const ok = await loadFont(name, style);
  if (ok) {
    face = [name, style];
    call("font", name, style);
  }
  sync();
  return ok;
}
const typed = () => state?.studio.text.typing;
const typing = createTyping({
  typing: typed,
  screen: ([x, y]) => [left + x * scale, top + y * scale],
  sync: () => sync(),
  edit(...args) {
    notice = null;
    call(...args);
    sync();
  },
  undo: (redo) => action(redo ? "redo" : "undo"),
  end() {
    if (picking) picking = false;
    else choose("select");
    sync();
  },
});
let waits = 0;
/** 文字の入力を始める。書体がまだなければ、読んでからやり直す。文字がなければ null を返す。 */
function enterText(op, ...args) {
  const result = call(op, ...args);
  if (result?.wait) retryText(result, op, args);
  else if (result) tool = "text";
  sync();
  return result;
}
async function retryText({ wait, fresh }, op, args) {
  const turn = ++waits;
  const [, x, y] = args;
  typing.wait(x == null ? pointer : [x, y]);
  const known = !fresh || family(wait[0]);
  const ok = known ? await loadFont(...wait) : await setFont(...face);
  // 待っている間に別の場所をクリックしたり、ツールを替えたりしたら始めない。
  if (turn !== waits || !typing.waiting) return;
  const result = ok && call(op, ...args);
  if (result && !result.wait) {
    tool = "text";
    readScene();
    if (typed()) typing.resume();
    else typing.drop();
  } else typing.drop();
  sync();
}
const names = {
  select: "Select",
  edit: "Direct selection",
  pen: "Pen",
  text: "Text",
  pan: "Hand",
  build: "Shape builder",
  pivot: "Pivot",
  width: "Width",
  serif: "Serif",
};
const presets = ["Rectangle", "Ellipse", "Squircle", "Star", "Flower", "Burst", "Pinwheel"];
const shapes = [...presets, "Frame", "Radial"];
const tools = [...Object.keys(names), ...shapes];
const hints = {
  select: "金色の点をドラッグして変形　·　数値はダブルクリックで入力　·　右クリックか Tab でメニュー",
  edit: "余白からドラッグで点を囲む　·　Shift で追加　·　Alt で片側を編集",
  pen: "クリックで角、ドラッグで曲線　·　Enter で確定　·　始点で閉じる",
  text: "クリックで文字を入力　·　既存の文字はクリックで編集　·　Esc で終了",
  pivot: "輪の付いた点を中心に、図形をドラッグして回転　·　点をクリックして中心を変更",
  build: "領域をドラッグして結合　·　Alt で削除　·　Enter ですべて分割",
  width: "閉じた図形を横切るようにドラッグして幅を調整する範囲を選びます。",
  serif: "辺をクリックして先端を作成　·　ハンドルをドラッグして調整　·　T で辺を傾斜",
};
function presetIcon(name, k) {
  if (k < 3) return '<rect x="2" y="2" width="20" height="20" rx="' + [0, 10, 6][k] + '"/>';
  const count = [5, 7, 21, 12][k - 3];
  const points = Array.from({ length: 2 * count }, (_, j) => {
    const a = (j * Math.PI) / count - Math.PI / 2 + (k === 6 && j % 2 ? 0.24 : 0);
    const r = j % 2 ? 5 : 11;
    return [12 + r * Math.cos(a), 12 + r * Math.sin(a)];
  });
  return (
    '<polygon points="' +
    points.join(" ") +
    '" stroke-linejoin="round" stroke-width="' +
    (name === "Flower" ? 3 : 0.6) +
    '"/>'
  );
}
$("presets").innerHTML = presets
  .map(
    (name, k) =>
      `<button id="${name}"><svg viewBox="0 0 24 24" style="fill:currentColor">${presetIcon(name, k)}</svg>${name}</button>`,
  )
  .join("");
function readScene() {
  state = read(wasm.snapshot(scale, ...(cursor ?? [NaN, NaN])));
}
function sync(light = false) {
  readScene();
  state.studio.comb = comb;
  state.studio.joints = joints;
  const text = state.studio.text;
  text.open = picking;
  text.busy = fonts.busy;
  text.gone = gone.has(text.family + "\n" + text.style);
  // 選んだ文字の書体は、数値や文字を変える前に読んでおく。
  for (const f of text.wanted)
    if (!gone.has(f.join("\n")) && !fonts.busy) loadFont(...f).then(() => sync());
  details = !mode && tool === "edit" ? call("diagnostics", +comb + 2 * Number(joints), 0, 0, scale) : null;
  const drafting = tool === "pen" && (state.nodes.length || state.restore);
  look = observe();
  const busy = !!typed();
  $("undo").disabled = drafting ? !state.nodes.length : !state.undo && !busy;
  $("redo").disabled = drafting ? !state.restore : !state.redo && !busy;
  $("draft").hidden = tool !== "pen" || preview;
  $("finish").disabled = state.nodes.length < 2;
  $("close").disabled = !state.canClose;
  if (gesture || scrub || modal) updateFields(state.studio.fields);
  else if ((!light || docks.waiting) && !lift.active) {
    const found = docks.update();
    renderPanels(state, tool, { ...options, names }, found, docks);
  }
  draw();
  typing.show();
  if ((busy || typing.waiting) && document.activeElement === document.body && !review.playing) typing.focus();
}
/** ポインターとドラッグに応じて重ねる表示。 */
function observe() {
  if (preview) return {};
  const at = !gesture?.pan && (over || gesture || modal) ? pointer : AWAY;
  return call("overlay", tool, ...at, scale, ...held) ?? {};
}
function draw() {
  renderCanvas(canvas, state, {
    scale,
    left,
    top,
    width,
    height,
    tool,
    preview,
    grid,
    plan,
    details,
    tunni,
    look: look ?? {},
    pointer,
    problem,
    dark: document.documentElement.classList.contains("dark"),
  });
  review.ghost();
  $("zoom").textContent = Math.round(scale * 100) + "%";
  canvas.style.cursor = hand()
    ? gesture
      ? "grabbing"
      : "grab"
    : tool === "text"
      ? "text"
      : symmetry != null || shapes.includes(tool) || tool === "pen"
        ? state.close
          ? "pointer"
          : "crosshair"
        : gesture
          ? "move"
          : "default";
  if (look?.turn != null && !hand()) canvas.style.cursor = "none";
  if (look?.scale && !hand()) canvas.style.cursor = look.scale + "-resize";
  for (const id of tools) $(id).setAttribute("aria-pressed", !preview && id === (space ? "pan" : tool));
  for (const [id, on] of Object.entries({
    grid,
    preview,
    smart: state.studio.smart,
    snap: state.studio.snap,
    palette: !$("presets").hidden,
  }))
    $(id).setAttribute("aria-pressed", on);
  $("current").textContent = preview ? "Preview" : ["", "Vertex", "Edge", "Face"][mode] || names[tool] || tool;
  hint.textContent = t(
    docks.hint() ||
    lift.hint() ||
    menus.hint() ||
    notice ||
    (hand()
      ? "ドラッグで表示を移動　·　ホイールで拡大縮小"
      : symmetry != null
        ? "残す側をクリックして確定　·　Escape で取り消す"
        : modal
          ? "ポインターを動かして調整　·　Enter で確定　·　Escape で取り消す"
          : gesture || scrub
            ? "放して確定　·　Escape で取り消す"
            : mode ? "1 で頂点　·　2 で辺　·　3 で面　·　A で自動判別"
            : tool === "select" && !state.bounds
              ? "余白からドラッグで範囲選択　·　Shift で追加"
              : typing.waiting
                ? "書体を読み込んでいます。そのまま入力できます　·　Esc で取り消す"
                : tool === "text" && fonts.busy
                  ? "書体を読み込んでいます"
                  : tool === "text" && typed()
                    ? "Enter で改行　·　Alt ← → で字間を調整　·　Esc で確定"
                    : hints[tool] || "ドラッグで作成　·　Shift で縦横同寸　·　Alt で中心から描画"),
  );
  hint.title = hint.textContent;
}
function fit(selected = false, smooth = false) {
  readScene();
  docks.update();
  const [from, to] = docks.room();
  const wide = to - from;
  const [x, y, w, h] = ((selected && state.bounds) || state.artwork) ?? [0, 0, 840, 580];
  const pad = wide > 500 ? 44 : 24;
  const bottom = $("presets").hidden ? 74 : 130;
  // 狭い画面では、上に重なる案内の下に収める。
  const head = small.matches && !$("review").hidden ? $("review").offsetHeight + 26 : 0;
  const z = Math.min(
    8,
    Math.max(60, wide - pad * 2) / Math.max(w, 1),
    Math.max(60, height - bottom - 64 - head) / Math.max(h, 1),
  );
  const goal = [z, (from + to) / 2 - (x + w / 2) * z, (height - bottom + 22 + head) / 2 - (y + h / 2) * z];
  if (smooth) return glideTo(goal);
  glide = null;
  [scale, left, top] = goal;
  sync();
}
function glideTo(goal) {
  if (review.fast) {
    [scale, left, top] = goal;
    return sync(true);
  }
  if (!glide) requestAnimationFrame(step);
  glide = { goal, last: glide?.last ?? performance.now() };
}
/** GPUI 版の Camera::toward と同じ動き。経過時間から計算し、画面の更新間隔に左右されない。 */
function step(now) {
  if (!glide) return;
  const [z, x, y] = glide.goal;
  const t = 1 - Math.exp(-Math.min(0.05, Math.max(0, now - glide.last) / 1000) / 0.055);
  const next = scale * (z / scale) ** t;
  const span = 1 / z - 1 / scale;
  const part = Math.abs(span) * scale > 1e-6 ? (1 / next - 1 / scale) / span : t;
  const at = [left + pointer[0] * scale, top + pointer[1] * scale];
  const slide = (size, from, to) => {
    const [a, b] = [(size / 2 - from) / scale, (size / 2 - to) / z];
    return size / 2 - (a + (b - a) * part) * next;
  };
  [left, top] = [slide(width, left, x), slide(height, top, y)];
  scale = next;
  glide.last = now;
  if (Math.abs(Math.log(z / scale)) < 2e-4 && Math.hypot(x - left, y - top) < 0.1) {
    [scale, left, top] = glide.goal;
    glide = null;
  }
  pointer = [(at[0] - left) / scale, (at[1] - top) / scale];
  if (glide) requestAnimationFrame(step);
  sync(true);
}
function zoom(factor, x = width / 2, y = height / 2) {
  if (gesture || modal) return;
  const next = Math.max(0.005, Math.min(64, (glide?.goal[0] ?? scale) * factor));
  glideTo([next, x - ((x - left) * next) / scale, y - ((y - top) * next) / scale]);
}
/** 検査で見つかった場所を画面の中央に出す。k を省くと、残っている次の場所。 */
function showProblem(k) {
  const all = state.studio.problems ?? [];
  if (k == null) {
    const open = all.map((_, i) => i).filter((i) => !all[i][2]);
    k = open.find((i) => problem == null || i > problem) ?? open[0];
    if (k == null) notice = "残っている問題はありません。";
  }
  if (!all[k]) return sync();
  problem = k;
  const [x, y] = all[k][1];
  const [, , w, h] = state.paths.find((p) => p.id === state.studio.primary).rect;
  sync();
  const [from, to] = docks.free;
  const z = Math.min(64, Math.max(scale, Math.min(to - from, height) / (Math.max(w, h, 1e-6) * 0.4)));
  glideTo([z, (from + to) / 2 - x * z, height / 2 - y * z]);
}
function point(e) {
  const r = canvas.getBoundingClientRect();
  return [(e.clientX - r.left - left) / scale, (e.clientY - r.top - top) / scale];
}
function finishPen(closed) {
  cursor = lastClick = null;
  if (!wasm.pen_finish(closed)) {
    notice = closed ? "閉じるには曲線か3点以上が必要です。" : "異なる位置に2点以上置いてください。";
    return false;
  }
  tool = "edit";
  return true;
}
function endTyping() {
  typing.drop();
  if (typed()) {
    call("typeEnd");
    readScene();
  }
}
function choose(next, selection = 0) {
  if (next !== "text") {
    endTyping();
    picking = false;
  }
  if (tool === "pen" && next !== "pen") {
    if (state.nodes.length >= 2 && !finishPen(false)) return;
    wasm.pen_cancel();
  }
  if (["build", "pivot"].includes(tool) && next !== tool) call("leaveBuilder");
  if (next === "build" || next === "pivot") call("builder", next, ...pointer);
  if (next === "pen") call("clear");
  tunni = null;
  mode = selection;
  wasm.selection_mode(mode);
  if (next !== "edit") wasm.clear_anchors();
  preview = false;
  tool = next;
  symmetry = plan = cursor = null;
  // 最初の書体を読み始めておく。
  if (next === "text" && !state.studio.text.family) setFont(...face);
}
canvas.onpointerdown = (e) => {
  if (review.blocks(e) || gesture || scrub || (!e.isPrimary && e.pointerType === "touch")) return;
  menus.close();
  if (e.button === 2) {
    if (modal || symmetry != null) {
      endModal(false);
      symmetry = plan = null;
      return draw();
    }
    return openMenu(e);
  }
  if (e.button > 2) return;
  e.preventDefault();
  over = true;
  glide = null;
  if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
  document.querySelectorAll("aside.open").forEach((el) => el.classList.remove("open"));
  notice = null;
  const [x, y] = (pointer = point(e));
  held = [e.shiftKey, e.altKey];
  const z = scale * (e.pointerType === "touch" ? 0.55 : 1);
  const pan = hand() || e.button === 1;
  const twice =
    e.twice ||
    (!e.script &&
      lastClick &&
      lastClick.tool === tool &&
      e.timeStamp - lastClick.time < 400 &&
      Math.hypot(e.clientX - lastClick.x, e.clientY - lastClick.y) < 5);
  clicks = e.twice ? 2 : twice ? clicks + 1 : 1;
  lastClick = cursor = null;
  picking = false;
  // G、S、R の途中では、離したときに確定する。
  if (modal) return;
  if (!pan && symmetry != null) {
    call("symmetric", symmetry, x, y, z);
    symmetry = plan = null;
    return sync();
  }
  if (!mode && !pan && (tool === "select" || tool === "edit")) {
    for (const [id, , , signs] of state.studio.marks) {
      const index = signs.findIndex(([u, v]) => Math.hypot(u - x, v - y) * z < 11);
      if (index >= 0) {
        call("mark", id, index);
        return sync();
      }
    }
  }
  if (!pan && tool === "pen") {
    const first = state.nodes[0];
    const close = state.nodes.length >= 2 && Math.hypot(first[0] - x, first[1] - y) * z <= 8;
    if (close || (twice && state.nodes.length >= 2)) {
      finishPen(close);
      return sync();
    }
    const step = state.studio.step;
    const snap = (v) => (state.studio.snap ? Math.round(v / step) * step : v);
    wasm.pen_push(snap(x), snap(y));
  } else if (!pan) {
    if (!mode && twice && tool === "select") {
      if (call("enter", 0, x, y, z)) return sync();
      const letters = e.altKey || e.shiftKey ? null : enterText("typeOver", 0, x, y, z);
      if (letters === null && state.studio.primary) choose("edit");
      return sync();
    }
    if (tool === "text") {
      const started = enterText("typePress", clicks, x, y, z, e.shiftKey);
      gesture = { id: e.pointerId, letters: true, drag: started?.drag, x: e.clientX, y: e.clientY };
      if (!e.script) canvas.setPointerCapture(e.pointerId);
      return sync();
    }
    if (tool === "edit" && e.shiftKey && !e.altKey && call("pair", 0, x, y, z)) return sync();
    const pull = !mode && tool === "edit" && !e.altKey && !e.shiftKey && call("tunni", tunni?.[0] || 0, x, y, z);
    const active = pull?.[2]
      ? call("pull", pull[0], x, y, z, !!twice)
      : tool === "pivot"
        ? call("pivot", 0, x, y, z, e.shiftKey)
        : shapes.includes(tool)
          ? call("create", tool, x, y, z)
          : ["build", "serif", "width"].includes(tool)
            ? call(tool, 0, x, y, z, e.shiftKey, e.altKey)
            : wasm.begin(x, y, z, tool === "select", e.altKey, e.shiftKey, !!twice);
    if (!active) return sync();
  }
  gesture = { id: e.pointerId, pan, x: e.clientX, y: e.clientY, left, top };
  if (!e.script) canvas.setPointerCapture(e.pointerId);
  sync();
};
canvas.oncontextmenu = (e) => e.preventDefault();
const drafting = () => tool === "pen" && state.nodes.length > 0;
/** 右クリックした場所にメニューを開く。選んでいない図形の上なら、まずその図形を選ぶ。 */
function openMenu(e) {
  if (drafting() || preview || space) return;
  e.preventDefault();
  if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
  endTyping();
  glide = lastClick = notice = cursor = null;
  pointer = point(e);
  if (tool === "select" && !e.shiftKey) call("target", 0, ...pointer, scale);
  over = false;
  sync();
  menus.openContext(e.clientX, e.clientY);
}
const menus = createMenus({
  blocks: (e) => review.blocks(e),
  draw,
  view: () => canvas.getBoundingClientRect(),
  info() {
    const { kind, mirror, snap, smart, proportional, connected } = state.studio;
    const { undo, redo } = state;
    const { effects } = options;
    return {
      ...call("menu"),
      ...{ tool, comb, joints, grid, kind, mirror, snap, smart, proportional, connected, undo, redo, effects },
    };
  },
  run: (op, arg = "") => action(op, arg),
  tell(text) {
    notice = text;
    draw();
  },
  /** メニューの下にいたポインターが、キャンバスの上にあるかを見直す。 */
  closed() {
    // 台本のポインターは、本物のマウスとは別の場所にある。
    if (review.playing) over = true;
    else over = !!mouse && document.elementFromPoint(mouse.clientX, mouse.clientY) === canvas;
    if (over && !review.playing) pointer = point(mouse);
    sync(true);
  },
});
canvas.onpointermove = (e) => {
  if (review.blocks(e) || menus.open || (gesture && gesture.id !== e.pointerId)) return;
  const [x, y] = (pointer = point(e));
  over = true;
  held = [e.shiftKey, e.altKey];
  document.querySelector("output").textContent = "X " + Math.round(x) + "   Y " + Math.round(y);
  if (!gesture && symmetry != null) {
    notice = null;
    plan = call("plan", symmetry, x, y, scale);
    return draw();
  }
  if (gesture?.pan) {
    left = gesture.left + e.clientX - gesture.x;
    top = gesture.top + e.clientY - gesture.y;
    return draw();
  }
  if (gesture?.letters) {
    if (gesture.drag) call("typeDrag", 0, x, y);
    return sync();
  }
  if (gesture || modal) {
    if (tool === "pen") wasm.pen_drag(x, y, scale, e.shiftKey);
    else wasm.motion(x, y, scale, e.shiftKey, e.altKey, e.ctrlKey, e.altKey && tool === "select");
    if (tool === "edit" && tunni) tunni = call("tunni", tunni[0], x, y, scale);
    return sync();
  }
  if (!hand()) hover();
};
function hover() {
  // 離れるのを待っていたパネルを開く。
  if (docks.waiting) sync();
  if ((tool === "pen" && state.nodes.length) || tool === "serif") {
    cursor = pointer;
    return sync(true);
  }
  const before = JSON.stringify([tunni, look]);
  if (!mode && tool === "edit") tunni = held[1] ? null : call("tunni", tunni?.[0] || 0, ...pointer, scale);
  look = observe();
  if (JSON.stringify([tunni, look]) !== before) draw();
}
canvas.onpointerleave = (e) => {
  if (review.blocks(e) || menus.open) return;
  over = false;
  tunni = cursor = null;
  sync(true);
};
function end(commit) {
  if (!gesture) return;
  const g = gesture;
  gesture = null;
  if (canvas.hasPointerCapture(g.id)) canvas.releasePointerCapture(g.id);
  if (g.pan) {
    if (!commit) ({ left, top } = g);
  } else if (g.letters) {
    typing.focus();
  } else if (tool === "pen") {
    if (commit) wasm.pen_release();
    else wasm.pen_history(false);
  } else {
    if (commit) call("release", tool, ...pointer, scale, held[0]);
    else wasm.cancel();
    if (commit && shapes.includes(tool)) choose("select");
    if (tool === "build" || (tool === "pivot" && !commit)) call("builder", tool, ...pointer);
  }
  sync();
}
canvas.onpointerup = (e) => {
  if (review.blocks(e)) return;
  if (modal && !gesture && !e.button) {
    canvas.onpointermove(e);
    return endModal(true);
  }
  if (gesture?.id !== e.pointerId) return;
  if (!gesture.pan && Math.hypot(e.clientX - gesture.x, e.clientY - gesture.y) < 5)
    lastClick = { time: e.timeStamp, x: e.clientX, y: e.clientY, tool };
  // 選択中の図形をクリックし直したときも、Layers にその行を見せる。
  if (lastClick && tool === "select") refollow();
  canvas.onpointermove(e);
  end(true);
};
canvas.onpointercancel = canvas.onlostpointercapture = (e) => {
  if (gesture?.id === e.pointerId) end(false);
};
const proportionalDrag = () =>
  tool === "edit" && !!look?.influence && (modal || (gesture && !gesture.pan)) && !state.box;
function changeRange(factor, e) {
  call("range", 0, factor);
  wasm.motion(...pointer, scale, e.shiftKey, e.altKey, e.ctrlKey);
  sync();
}
canvas.onwheel = (e) => {
  e.preventDefault();
  // メニューを開いているときは、閉じるだけにする。
  if (review.blocks(e) || menus.close()) return;
  const turned = -e.deltaY * (e.deltaMode === 1 ? 33 : 1);
  const factor = (v) => Math.exp(Math.max(-1, Math.min(1, v)));
  if (proportionalDrag()) return changeRange(factor(turned * 0.0015), e);
  zoom(factor(turned * (e.ctrlKey ? 0.01 : 0.004)), e.offsetX, e.offsetY);
};
/** 左の Parts からキャンバスへ運ぶ。 */
function placePart(part, e) {
  choose("select");
  pointer = point(e);
  if (!call("pressPart", part, ...pointer, scale)) return false;
  gesture = { id: e.pointerId, pan: false, x: e.clientX, y: e.clientY, left, top };
  if (!e.script) canvas.setPointerCapture(e.pointerId);
  sync();
  return true;
}
document.addEventListener("pointerdown", (e) => {
  const b = e.target.closest('#parts [data-action="insertPart"]');
  carry = b && !review.blocks(e) ? { id: e.pointerId, part: +b.dataset.arg } : null;
});
document.addEventListener("pointermove", (e) => {
  if (carry?.id !== e.pointerId || document.elementFromPoint(e.clientX, e.clientY) !== canvas) return;
  const { part } = carry;
  carry = null;
  placePart(part, e);
});
document.addEventListener("pointerup", () => (carry = null));
/** 右パネルの左に出るパネル。 */
const docks = createDocking({
  call,
  draw,
  sync: () => sync(),
  action,
  blocks: (e) => review.blocks(e) || gesture || scrub || modal || lift.active,
  contents: () => call("contents", tool, symmetry != null),
  chosen: () => state.paths.flatMap((p) => (p.selected ? p.id : [])).join(),
  title: () => names[tool],
  /** キャンバスの上にあるマウスの位置。台本の再生中は数えない。 */
  mouse() {
    if (!over || review.playing || mouse?.target !== canvas) return null;
    const r = canvas.getBoundingClientRect();
    return [mouse.clientX - r.left, mouse.clientY - r.top];
  },
});
/** 左パネルで行を運ぶ。 */
const lift = createLift({
  call,
  draw,
  blocks: (e) => review.blocks(e) || gesture || scrub || modal,
  links: () => state.studio.links,
  /** 運ぶ行が選択に入っていなければ、その行を選ぶ。 */
  pick(row) {
    notice = lastClick = cursor = null;
    if (tool !== "edit" || row.startsWith("g")) choose("select");
    if (row.startsWith("g")) call("groupLayer", +row.slice(1), 0);
    else call("layer", +row, 0);
    sync();
  },
  done(text) {
    if (text) notice = text;
    sync();
  },
  takeOut: (tie, item) => action("takeOut", `${tie} ${item}`),
});
function historyStep(redo) {
  // 入力中は、まず入力を1つずつ戻す。
  if (typed()) {
    if (call("typeUndo", redo)) return;
    endTyping();
  }
  tunni = null;
  problem = null;
  if (tool === "pen" && (state.nodes.length || state.restore)) wasm.pen_history(redo);
  else if (redo) wasm.redo();
  else wasm.undo();
}
function endModal(commit) {
  if (!modal) return;
  modal = null;
  commit ? wasm.finish() : wasm.cancel();
  sync();
}
/** 変更があれば確かめてから apply を呼ぶ。チュートリアルの変更は捨ててよい。 */
function discard(apply) {
  endTyping();
  const changed = state.undo || state.redo || state.nodes.length || state.restore;
  if (review.active || !changed) return apply();
  const dialog = $("confirm");
  dialog.returnValue = "";
  dialog.querySelector("form").onsubmit = (e) => {
    e.preventDefault();
    dialog.close();
    if (e.submitter?.value === "ok") apply();
  };
  dialog.showModal();
}
function clear(next) {
  menus.close();
  docks.leave();
  resetLayers();
  mode = 0;
  wasm.selection_mode(0);
  gesture = scrub = modal = null;
  tool = next;
  preview = comb = picking = false;
  joints = true;
  held = [false, false];
  cursor = symmetry = plan = lastClick = notice = tunni = problem = null;
  for (const id of ["variations", "confirm"]) $(id).close();
}
function loadScene(name) {
  $("sample").value = sample;
  discard(() => {
    if (review.active) {
      review.leave();
      docks.load();
    }
    call("start", name);
    sample = $("sample").value = name;
    clear(name === "Bézier" ? "edit" : "select");
    fit();
  });
}
$("sample").onchange = (e) => {
  e.target.blur();
  loadScene(e.target.value);
};
async function exportSVG(mode) {
  const svg = call("svg", mode === "export" ? 1 : 0);
  if (!svg) return;
  if (mode === "copySVG") {
    try {
      await navigator.clipboard.writeText(svg);
      notice = "SVG をコピーしました。";
    } catch {
      notice = "SVG をコピーできませんでした。ブラウザの権限を確認してください。";
    }
    return draw();
  }
  const link = document.createElement("a");
  link.download = sample + ".svg";
  link.href = URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" }));
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
}
/** Serif の辺を、両隣の辺の向きを保って傾ける。R の途中なら傾斜に切り替える。 */
function tilt() {
  const done = call("tilt", 0, ...pointer, scale) !== undefined;
  if (done) modal = "Rotate";
  else if (modal) modal = null;
  sync();
}
function transform(kind) {
  if (modal) wasm.cancel();
  modal = call(tool === "serif" ? "serifTransform" : "transform", kind, ...pointer, scale)
    ? kind
    : null;
  sync();
}
function feedback() {
  review.stop();
  end(false);
  endScrub(false);
  endModal(false);
  endTyping();
  sync();
  openFeedback(
    () => ({
      scene: review.scene?.name ?? sample,
      title: review.scene?.title,
      tool: names[tool] ?? tool,
    }),
    () => {
      notice = "フィードバックを送信しました。ありがとうございます。";
      draw();
    },
  );
}
/** 文字の入力を続けたまま使えるボタン。 */
const KEEP = new Set(
  "undo redo fonts fontKind fontFamily fontStyle letters fit zoom plus minus palette grid theme fold foldGroup showLayers showInspector panel foldPanel closePanel resetPanels".split(
    " ",
  ),
);
function action(op, arg = "", shift = false) {
  if (op === "feedback") return feedback();
  if (gesture || scrub || modal) return;
  lastClick = notice = cursor = null;
  if (!KEEP.has(op)) endTyping();
  if (tools.includes(op)) choose(op);
  else
    switch (op) {
      case "panel":
        docks.toggle(arg);
        break;
      case "foldPanel":
        docks.fold(arg);
        break;
      case "closePanel":
        docks.close(arg);
        break;
      case "resetPanels":
        docks.reset();
        break;
      case "addFx":
        docks.toggleAdding();
        break;
      case "undo":
      case "redo":
        historyStep(op === "redo");
        break;
      case "new":
      case "reset":
        if (op === "reset" && review.active) return review.reset();
        return loadScene(op === "new" ? "Blank" : sample);
      case "theme":
        document.documentElement.classList.toggle("dark");
        break;
      case "finish":
      case "close":
        finishPen(op === "close");
        break;
      case "discard":
        wasm.pen_cancel();
        break;
      case "preview":
        preview = !preview;
        break;
      case "fonts":
        picking = !picking && (family(state.studio.text.family)?.kind ?? "Gothic");
        if (picking) showNames();
        break;
      case "fontKind":
        picking = arg;
        break;
      case "fontFamily":
        return setFont(arg, state.studio.text.style);
      case "fontStyle":
        return setFont(state.studio.text.family, arg);
      case "letters": {
        const t = state.studio.text;
        const on = { Kerning: t.kerning, "Tight kana": t.proportional, Ligatures: t.ligatures }[arg];
        call(op, arg, !on);
        break;
      }
      case "grid":
        grid = !grid;
        break;
      case "palette":
        $("presets").hidden = !$("presets").hidden;
        break;
      case "fit":
        return fit(false, true);
      case "zoom":
        return zoom(1 / scale);
      case "plus":
      case "minus":
        return zoom(op === "plus" ? 1.2 : 1 / 1.2);
      case "showLayers":
      case "showInspector": {
        const id = op === "showLayers" ? "layers" : "inspector";
        $(id).classList.toggle("open");
        $(id === "layers" ? "inspector" : "layers").classList.remove("open");
        refollow();
        break;
      }
      case "export":
      case "exportSelection":
      case "copySVG":
        exportSVG(op);
        break;
      case "variants":
        showGrid(call("variants"));
        break;
      case "fold":
        fold(+arg);
        break;
      case "foldGroup":
        fold("g" + arg);
        break;
      case "foldTie":
        fold("r" + arg);
        break;
      case "takeOut": {
        const [tie, item] = arg.split(" ").map(Number);
        const name = state.studio.links.find((r) => r[0] === tie)?.[2];
        const shape = state.paths.find((p) => p.id === item)?.name;
        if (call(op, tie, item) !== undefined) notice = t(`${shape} を ${name} から外しました`);
        break;
      }
      case "groupLayer":
        choose("select");
        call(op, +arg, +shift);
        break;
      case "insertPart":
        choose("select");
        call(op, +arg, ((docks.free[0] + docks.free[1]) / 2 - left) / scale, (height / 2 - top) / scale);
        break;
      case "comb":
        comb = !comb;
        // 曲率は Direct selection で表示する。
        if (comb && tool !== "edit") choose("edit");
        break;
      case "joints":
        joints = !joints;
        break;
      case "relationShapes":
        choose("select");
        call(op, +arg);
        break;
      case "layer":
        if (tool !== "edit") choose("select");
        call(op, +arg, +shift);
        break;
      case "remove":
        wasm.remove_selected(true);
        break;
      case "fill":
      case "stroke":
        call(op, arg ? parseInt(arg.slice(1), 16) : null);
        break;
      case "flipV":
      case "flipH":
        call("flip", +(op === "flipV"));
        break;
      case "mode0":
      case "mode1":
        call("mode", +arg, +op.slice(-1));
        break;
      case "pathFill":
      case "pathStroke":
        call("pathfinder", arg, op.slice(4));
        break;
      case "symmetry":
        choose("select");
        symmetry = +arg;
        break;
      case "transform":
        return transform(arg);
      case "tips":
      case "handles":
        call(op, +arg, ...(over ? pointer : AWAY), scale);
        break;
      case "divide":
        if (call(op) !== undefined) call("builder", tool, ...pointer);
        break;
      case "nextProblem":
        return showProblem();
      case "showProblem":
        return showProblem(+arg);
      case "inspect":
      case "dismiss":
      case "fix":
        problem = null;
        call(op, +arg);
        break;
      case "keep":
        problem = +arg;
        call(op, +arg);
        break;
      case "round":
      case "squircle":
        call(
          "set",
          state.studio.fields.findIndex((f) => f[0] === "Metaball" && f[1] === "Smooth"),
          +(op === "squircle"),
        );
        break;
      case "distance":
        if (state.studio.connected) call("connected");
        break;
      case "pins":
        choose("select");
        call("pins");
        break;
      default:
        call(op, arg !== "" && Number.isFinite(+arg) ? +arg : arg);
    }
  sync();
}
async function changeLanguage() {
  await switchLanguage();
  review.render();
  sync();
  typing.focus();
}
document.addEventListener("click", (e) => {
  const b = e.target.closest("button");
  if (b?.dataset.language != null) return changeLanguage();
  if (!b || b.closest("dialog")) return;
  if (review.blocks(e) && b.dataset.action !== "feedback") return;
  const op = b.dataset.action || b.id;
  if (op) {
    b.blur();
    action(op, b.dataset.arg, e.shiftKey);
  }
});
$("workspace").addEventListener("change", (e) => {
  if (review.blocks(e)) return;
  const t = e.target;
  if (t.dataset.field != null) {
    const k = +t.dataset.field,
      step = state.studio.fields[k][3];
    const value = Number(t.value.replace("%", ""));
    if (t.value.trim() && Number.isFinite(value)) call("set", k, value / (step === 0.01 ? 100 : 1));
    else notice = "数値を入力してください。";
    t.blur();
    updateFields(state.studio.fields);
  } else if (t.id === "rename") call("rename", t.value.trim());
  else if (t.dataset.color) return action(t.dataset.color, t.value);
  else if (t.dataset.strength) call("strength", +t.dataset.strength, t.selectedIndex);
  else return;
  sync();
});
// 数値の横ドラッグ。右パネルと、左隣のパネルで同じように使う。
function scrubbing(area) {
  area.onpointerdown = (e) => pressField(area, e);
  area.onpointermove = moveField;
  area.onpointerup = (e) => {
    if (e.pointerId === scrub?.id) endScrub(true);
  };
  area.onpointercancel = area.onlostpointercapture = (e) => {
    if (e.pointerId === scrub?.id) endScrub(false);
  };
}
scrubbing($("panel"));
scrubbing($("panels"));
function pressField(area, e) {
  const input = e.target.closest(".field")?.querySelector("input");
  if (
    review.blocks(e) ||
    !input ||
    e.button ||
    gesture ||
    modal ||
    scrub ||
    document.activeElement === input
  )
    return;
  e.preventDefault();
  if (e.detail >= 2) {
    input.focus();
    input.select();
    return;
  }
  scrub = { id: e.pointerId, start: e.clientX, k: +input.dataset.field, active: false, input, area };
  area.setPointerCapture(e.pointerId);
}
function moveField(e) {
  if (scrub?.id !== e.pointerId) return;
  const dx = e.clientX - scrub.start;
  if (!scrub.active && Math.abs(dx) < 3) return;
  if (!scrub.active) {
    scrub.step = state.studio.fields[scrub.k][3];
    scrub.active = call("scrub", scrub.k);
  }
  if (scrub.active) {
    wasm.drag(dx * scrub.step * (e.shiftKey ? 0.1 : 1), 0, false);
    sync();
  }
}
function endScrub(commit) {
  if (!scrub) return;
  const { id, input, active, area } = scrub;
  scrub = null;
  if (area.hasPointerCapture(id)) area.releasePointerCapture(id);
  if (active) commit ? wasm.finish() : wasm.cancel();
  else if (commit) {
    input.focus();
    input.select();
  }
  sync();
}

function showGrid(data, mask = 0) {
  if (!data) return;
  const dialog = $("variations");
  dialog.innerHTML =
    "<h2>Variation Grid</h2>" +
    data.axes
      .map(
        (
          [name, values],
          i,
        ) => `<div class="row"><button data-cycle="${i}">${i === 0 ? "X" : "Y"} · ${name} ↻</button>
      <div><button style="display:inline" data-adjust="${i}" value="-1">−</button> ${values.map((n) => +n.toFixed(2)).join(" / ")}
      <button style="display:inline" data-adjust="${i}" value="1">+</button></div></div>`,
      )
      .join("") +
    '<div class="cells">' +
    data.cells
      .map(
        ([d, [x, y, w, h], fill, stroke, size], i) =>
          `<button data-cell="${i}" aria-pressed="${!!(mask & (1 << i))}"><svg viewBox="${x} ${y} ${Math.max(w, 0.1)} ${Math.max(h, 0.1)}">
      <path d="${d}" fill="${fill || "none"}" stroke="${stroke || "none"}" stroke-width="${size}"/></svg></button>`,
      )
      .join("") +
    '</div><form method="dialog"><button type="button" data-feedback>Feedback</button><span class="space"></span><button>Cancel</button><button class="primary" id="expandGrid">Expand</button></form>';
  $("expandGrid").disabled = !mask;
  if (!dialog.open) dialog.showModal();
  dialog.onclick = (e) => {
    const b = e.target.closest("button");
    if (!b) return;
    const { cycle, adjust, cell } = b.dataset;
    if ("feedback" in b.dataset) feedback();
    else if (cell != null) {
      mask ^= 1 << cell;
      b.setAttribute("aria-pressed", !!(mask & (1 << cell)));
      $("expandGrid").disabled = !mask;
    } else if (cycle != null) showGrid(call("cycle", +cycle));
    else if (adjust != null) showGrid(call("adjust", +adjust, +b.value));
    else if (b.id === "expandGrid") {
      call("expandGrid", mask);
      fit();
    }
  };
}

// Demo の再生中に利用者が操作したら、止めてからその操作をそのまま受け付ける。
// 台本の入力は処理を直接呼ぶので、ここには届かない。案内のカードのボタンは自分で再生を切り替える。
let mouse = null;
function takeOver(e) {
  const kept = e.target instanceof Element && e.target.closest("#review, [data-language]");
  if (!e.isTrusted || kept || !review.interrupt()) return false;
  over = mouse?.target === canvas;
  if (over) pointer = point(mouse);
  // 文字の入力中に止めたときは、続きの文字を受け取れるようにする。
  if (e.type === "keydown") typing.focus();
  return true;
}
window.addEventListener("pointermove", (e) => (mouse = e), true);
window.addEventListener("pointerdown", takeOver, true);
window.addEventListener("wheel", (e) => e.target === canvas && takeOver(e), true);
window.addEventListener(
  "keydown",
  (e) => {
    if (["Shift", "Control", "Alt", "Meta", "Tab"].includes(e.key)) return;
    // Escape は Demo を止めるだけにし、選択やツールは変えない。
    if (takeOver(e) && e.key === "Escape") {
      e.preventDefault();
      e.stopImmediatePropagation();
    }
  },
  true,
);
window.onkeydown = (e) => {
  if (review.blocks(e) || $("feedback").open || $("welcome").open) return;
  const key = e.key.toLowerCase(),
    shift = e.shiftKey;
  if ($("variations").open) {
    const adjust = { arrowleft: [0, -1], arrowright: [0, 1], arrowup: [1, 1], arrowdown: [1, -1] }[key];
    const selector = adjust
      ? `[data-adjust="${adjust[0]}"][value="${adjust[1]}"]`
      : /^[1-9]$/.test(key)
        ? `[data-cell="${Number(key) - 1}"]`
        : key === "x" || key === "y"
          ? `[data-cycle="${Number(key === "y")}"]`
          : key === "enter"
            ? "#expandGrid"
            : null;
    if (key === "escape") {
      e.preventDefault();
      return $("variations").close();
    }
    if (selector) {
      e.preventDefault();
      $("variations").querySelector(selector).click();
    }
    return;
  }
  if ($("confirm").open) return;
  if (lift.active) {
    e.preventDefault();
    if (key === "escape") lift.cancel();
    return;
  }
  if (docks.held) {
    e.preventDefault();
    if (key === "escape") docks.leave();
    return;
  }
  if (menus.open) {
    if (["shift", "control", "alt", "meta"].includes(key)) return;
    if (key === "tab" || key === "escape") {
      e.preventDefault();
      // 押したままの Tab は、離すまで待つ。
      if (!e.repeat) menus.close();
      return;
    }
    menus.close();
  }
  if (e.target instanceof HTMLInputElement && e.target.type !== "color") {
    if (e.isComposing || e.keyCode === 229) return;
    if (key === "escape") e.target.value = e.target.defaultValue;
    if (key === "enter" || key === "escape") {
      e.preventDefault();
      e.target.blur();
    }
    return;
  }
  if ((typed() || typing.waiting) && !gesture && !scrub && !(e.target instanceof HTMLSelectElement) && typing.key(e))
    return;
  // ポインターがキャンバスの外にあるときは、Tab でボタンの間を移動できるままにする。
  if (key === "tab") {
    if (!over || e.target !== document.body || shift || e.ctrlKey || e.altKey || e.metaKey) return;
    if (gesture || scrub || modal || symmetry != null || drafting() || preview || space || typed()) return;
    e.preventDefault();
    if (e.repeat) return;
    const [x, y] = [left + pointer[0] * scale, top + pointer[1] * scale];
    const view = canvas.getBoundingClientRect();
    glide = lastClick = notice = cursor = null;
    over = false;
    sync(true);
    return menus.openRadial(view.left + x, view.top + y);
  }
  if (e.target instanceof HTMLSelectElement && ["arrowdown", "arrowup", "enter", " "].includes(key))
    return;
  if (key === "enter" && e.target instanceof HTMLButtonElement) return;
  if (key === "escape") {
    const drawing = tool === "pen" && !gesture?.pan;
    const busy = !drawing && (gesture || scrub || modal || symmetry != null);
    end(false);
    endScrub(false);
    endModal(false);
    symmetry = plan = notice = null;
    if (picking) picking = false;
    else if (preview) preview = false;
    else if (!busy && !call("escape", tool)) {
      wasm.pen_cancel();
      readScene();
      choose("select");
    }
    return sync();
  }
  if ((key === "[" || key === "]") && proportionalDrag())
    return changeRange(key === "]" ? 1.15 : 1 / 1.15, e);
  if (modal) {
    const kind = { g: "Grab", s: "Stretch", r: "Rotate" }[key];
    if (e.repeat || e.ctrlKey) return;
    if (key === "enter") return endModal(true);
    if (key === "t" && tool === "serif") return tilt();
    if (key === "x" || key === "y") call("axis", +(key === "y"));
    else if (kind && kind !== modal) return transform(kind);
    else if (kind === "Rotate" || kind === "Grab") call("slide");
    return sync();
  }
  if (gesture || scrub) return;
  if (e.ctrlKey || e.metaKey) {
    const op = {
      z: shift ? "redo" : "undo",
      y: "redo",
      a: "all",
      c: shift ? "copySVG" : "copy",
      v: "paste",
      d: "duplicate",
      j: "joinPaths",
      g: shift ? "ungroup" : "group",
      k: shift ? "detach" : "part",
      m: shift ? "unmask" : "mask",
      b: e.altKey ? "blend" : shift ? "releaseBall" : "metaball",
      "[": "lower",
      "]": "raise",
      e: shift ? "exportSelection" : "export",
      o: shift ? "outline" : null,
    }[key];
    if (!op) return;
    e.preventDefault();
    if (op === "all") {
      if (!hand() && tool !== "pen") wasm.select_all(tool !== "edit");
      return sync();
    }
    return action(op);
  }
  if (key === " ") {
    e.preventDefault();
    space = true;
    return draw();
  }
  const dir = { arrowleft: [-1, 0], arrowright: [1, 0], arrowup: [0, -1], arrowdown: [0, 1] }[key];
  if (dir && ["edit", "select"].includes(tool)) {
    e.preventDefault();
    call("nudge", +(tool === "edit"), ...dir.map((v) => v * (shift ? 10 : 1)), scale, e.repeat);
    return sync();
  }
  if (e.repeat || e.altKey) return;
  if (!hand() && (key === "delete" || key === "backspace")) {
    e.preventDefault();
    if (tool === "pen") wasm.pen_history(false);
    else if (tool === "width") call("removeStop");
    else if (tool === "serif") call("removeSerif");
    else wasm.remove_selected(tool !== "edit");
    return sync();
  }
  if (key === "enter" && tool === "pen" && !preview) {
    e.preventDefault();
    return action("finish");
  }
  if (key === "enter" && tool === "build") return action("divide");
  if (key === "enter" && tool === "select" && !hand()) {
    const chosen = state.paths.filter((p) => p.selected);
    if (chosen.length !== 1 || !chosen[0].text) return;
    e.preventDefault();
    return enterText("typeIn", chosen[0].id);
  }
  if (key === "f2" && $("rename")) {
    e.preventDefault();
    $("rename").focus();
    return $("rename").select();
  }
  if (/^[123]$/.test(key) && !gesture && !scrub) {
    lastClick = notice = null;
    choose(key === "3" ? "select" : "edit", Number(key));
    return sync();
  }
  if (key === "f" && !shift) return fit(true, true);
  if (key === "home") {
    e.preventDefault();
    return fit(false, true);
  }
  if (key === "o" && tool === "serif" && state.studio.edges.length)
    return action(shift ? "swap" : "flipSerif");
  if (shift && key === "r") return action("pivot");
  if (key === "o" && tool !== "pen") {
    call("flipAt", 0, ...pointer, scale, shift);
    return sync();
  }
  if (shift && key === "m") return action("build");
  if (shift && key === "s") return action("serif");
  if (shift && key === "g") return action("variants");
  if (key === "t" && tool === "serif" && !preview && !shift) return tilt();
  if (["edit", "serif"].includes(tool) && !preview && "gsr".includes(key))
    return action("transform", { g: "Grab", s: "Stretch", r: "Rotate" }[key]);
  if (tool === "edit" && !preview) {
    if (key === "a" && !mode) {
      wasm.select_all(false);
      return sync();
    }
    if (key === "i" || key === "t") return action("handles", +(key === "t"));
    if (key === "[" || key === "]") {
      call("range", 0, key === "[" ? 1 / 1.15 : 1.15);
      return sync();
    }
    const op = {
      j: "joints",
      k: "comb",
      l: "g2",
      y: "harmonize",
      n: "inspect",
      e: "tips",
      b: shift ? "nextMirror" : "mirror",
      d: shift ? "connected" : "proportional",
      c: "open",
    }[key];
    if (op) return action(op);
  }
  const op = {
    v: "select",
    a: "edit",
    p: "pen",
    t: "text",
    h: "pan",
    f: "Frame",
    r: "Rectangle",
    e: "Ellipse",
    u: "Squircle",
    s: "Radial",
    w: "width",
    q: "pins",
    g: "grid",
    m: "smart",
    x: "snap",
    o: shift ? "flipV" : "flipH",
    0: "zoom",
    "+": "plus",
    "=": "plus",
    "-": "minus",
  }[key];
  if (op) action(op);
};
window.onkeyup = (e) => {
  if (review.blocks(e)) return;
  if (e.key === " ") {
    space = false;
    draw();
  }
  if (e.key === "Tab") menus.release();
};
window.onblur = (e) => {
  if (review.blocks(e)) return;
  space = false;
  menus.close();
  lift.cancel();
  docks.leave();
  end(false);
  endScrub(false);
  endModal(false);
  draw();
};
function resize() {
  menus.close();
  if (!review.playing) {
    docks.leave();
    end(false);
    endScrub(false);
    endModal(false);
  }
  // 狭い画面では右パネルが隠れるので、案内をキャンバスの上に置く。
  const card = $("review"),
    home = small.matches ? document.querySelector("main") : $("inspector");
  if (card.parentElement !== home) home.prepend(card);
  width = canvas.clientWidth;
  height = canvas.clientHeight;
  // 画面のキーボードが開いても、入力中の場所を動かさない。
  if (typed()) sync();
  else fit();
}
/** 台本の入力を、本物と同じ処理に渡す。 */
function scripted([x, y], more) {
  const r = canvas.getBoundingClientRect();
  const offsetX = left + x * scale,
    offsetY = top + y * scale;
  return {
    script: true,
    pointerId: -1,
    pointerType: "mouse",
    isPrimary: true,
    button: 0,
    timeStamp: performance.now(),
    clientX: r.left + offsetX,
    clientY: r.top + offsetY,
    offsetX,
    offsetY,
    preventDefault() {},
    ...more,
  };
}
const review = createReview({
  call,
  options,
  discard,
  feedback,
  started,
  sync: () => sync(),
  studio: () => state.studio,
  notice: () => notice ?? "",
  screen: ([x, y]) => [left + x * scale, top + y * scale],
  open(name, data) {
    clear("select");
    docks.borrow();
    const done = call("scene", name, data);
    sample = $("sample").value = "Tutorial";
    fit();
    return done;
  },
  cancel() {
    menus.close();
    lift.cancel();
    docks.leave();
    end(false);
    endModal(false);
    symmetry = plan = lastClick = null;
    sync();
  },
  tell(text) {
    notice = text;
    draw();
  },
  leave: () => loadScene("Symbol studies"),
  pointer: (type, at, more) => canvas["onpointer" + type](scripted(at, more)),
  wheel: (at, deltaY, more) => canvas.onwheel(scripted(at, { ...more, deltaY, deltaMode: 0 })),
  key: (more) =>
    window.onkeydown({
      script: true,
      repeat: false,
      target: document.body,
      preventDefault() {},
      ...more,
    }),
  part: (at) => state.studio.parts.length > 0 && placePart(state.studio.parts[0][0], scripted(at)),
  problem: showProblem,
  type: (text, marked) => {
    // Web 版の書体の一覧には、名前の検索がない。
    if (!picking) typing.type(text, marked);
  },
  font: (kind, style) => setFont(FIRST[kind], style),
  action,
  lift,
  menus,
  docks,
  /** 台本のメニュー。最初の場所はキャンバスの座標で受け取る。 */
  menu(kind, at) {
    const e = scripted(at, { button: 2 });
    if (kind === "context") return openMenu(e);
    pointer = at;
    sync();
    menus.openRadial(e.clientX, e.clientY);
  },
  calm,
  symmetry: (kind) => action("symmetry", kind),
});
call("start", sample);
docks.load();
resize();
new ResizeObserver(resize).observe(canvas);
review.load().then(
  () => {
    if (review.active || review.fast) return;
    welcome({
      start: review.start,
      tell(text) {
        notice = text;
        draw();
      },
    });
  },
  (error) => {
    console.error(error);
    notice = "チュートリアルを読み込めませんでした。ビルドと配信先を確認してください。";
    draw();
  },
);
