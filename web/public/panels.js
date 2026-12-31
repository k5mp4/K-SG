import { families, family } from "./fonts.js";
import { t } from "./lang.js";
import { glyph } from "./docking.js";
const $ = (id) => document.getElementById(id);
const escape = (s) =>
  String(s).replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll('"', "&quot;");
const button = (label, op, arg = "", on = false, off = false) =>
  `<button data-action="${op}" data-arg="${escape(arg)}" class="${on ? "active" : ""}" ${off ? "disabled" : ""}>${escape(label)}</button>`;
const row = (...items) => `<div class="row">${items.join("")}</div>`;
const icons = {
  Left: ["Align left", "左端をそろえます", "M3 2V22M7 5H21V10H7ZM7 14H15V19H7Z"],
  Center: ["Align center", "左右の中央をそろえます", "M12 2V5M12 10V14M12 19V22M4 5H20V10H4ZM8 14H16V19H8Z"],
  Right: ["Align right", "右端をそろえます", "M21 2V22M3 5H17V10H3ZM9 14H17V19H9Z"],
  Horizontal: ["Distribute horizontally", "左右の間隔を均等にします", "M3 2V22M21 2V22M9 6H15V18H9Z"],
  Top: ["Align top", "上端をそろえます", "M2 3H22M5 7H10V21H5ZM14 7H19V15H14Z"],
  Middle: ["Align middle", "上下の中央をそろえます", "M2 12H5M10 12H14M19 12H22M5 4H10V20H5ZM14 8H19V16H14Z"],
  Bottom: ["Align bottom", "下端をそろえます", "M2 21H22M5 3H10V17H5ZM14 9H19V17H14Z"],
  Vertical: ["Distribute vertically", "上下の間隔を均等にします", "M2 3H22M2 21H22M6 9H18V15H6Z"],
};
/** 整列と等間隔のアイコン。上段が左右、下段が上下。 */
function alignment(count) {
  if (!count) return "";
  const buttons = Object.entries(icons).map(([how, [name, text, path]]) => {
    const spreads = name.startsWith("Distribute");
    const on = count > 2 || !spreads;
    const more = on ? (count === 1 && !spreads ? "フレームに合わせます" : "") : "図形を3つ以上選択すると使えます";
    const title = [name, t(text), more && t(more)].filter(Boolean).join("\n");
    return `<button data-action="arrange" data-arg="${how}" title="${title}" aria-label="${name}" ${on ? "" : "disabled"}>
      <svg viewBox="0 0 24 24"><path d="${path}" /></svg></button>`;
  });
  return `<div class="row quad">${buttons.join("")}</div>`;
}
const section = (label, content) =>
  content ? `<section><h3>${escape(label)}</h3>${content}</section>` : "";
const choices = (op, list, active) =>
  row(...list.map((label) => button(label, op, label, active === label)));
const pair = (label, op, other, op2) => row(button(label, op), button(other, op2));
const colors = ["#1b1c21", "#fffefb", "#ff572e", "#ffb228", "#26ac82", "#4147eb", "#a64ae4"];
const folded = new Set();
let previous = {};

// 行がなめらかに動くのは、並び順か開閉が変わったとき。台本の確認中や別の図面を開いたときは動かさない。
const quiet = matchMedia("(prefers-reduced-motion: reduce)");
let still = false;
export function calm(on) {
  still = on;
}
/** 行の高さと、字下げの1段。 */
export const LINE = 31,
  INDENT = 20;
/** change で行の位置が変わったら、元の位置から滑らせる。from は、別の場所から来る行の上端。 */
export function slide(node, change, from = new Map()) {
  const lines = () => [...node.querySelectorAll("[data-row]")].filter((line) => line.offsetParent);
  if (still || quiet.matches) return change();
  const old = new Map(lines().map((line) => [line.dataset.row, line.getBoundingClientRect().top]));
  for (const [row, top] of from) old.set(row, top);
  change();
  const { top, bottom } = node.getBoundingClientRect();
  const moves = lines().map((line) => {
    for (const a of line.getAnimations()) a.cancel();
    const at = line.getBoundingClientRect().top;
    return [line, at, (old.get(line.dataset.row) ?? at) - at];
  });
  for (const [line, at, off] of moves) {
    if (Math.abs(off) < 0.5 || at < top - LINE || at > bottom) continue;
    const start = Math.max(-8 * LINE, Math.min(8 * LINE, off));
    line.animate([{ transform: `translateY(${start}px)` }, { transform: "none" }], {
      duration: 190,
      easing: "cubic-bezier(0.2, 0.75, 0.3, 1)",
    });
  }
}
// 次の描画で、運んだ行がポインターの位置から滑り込む。
let origin;
/** 運び終えた一覧を、次の描画で作り直す。 */
export function redrawTree(from) {
  origin = from;
  previous.tree = null;
}
/** 最後に一覧を合わせた行の data-row と、上からの順番。 */
let followed = {};
// 一覧の行を押したときは、ポインターの下の行を動かさない。
let pressed = false;
export function stay() {
  pressed = true;
  setTimeout(() => (pressed = false));
}
for (const id of ["tree", "ties"]) $(id).addEventListener("click", stay, true);

/** グループ全体が選ばれているもの。マスクは隠れていても数える。 */
function filledGroups(paths, parents) {
  const partial = new Set(),
    filled = new Set();
  for (const p of paths) {
    if (p.hidden && !p.mask) continue;
    for (const id of chainOf(p, parents)) (p.selected ? filled : partial).add(id);
  }
  return new Set([...filled].filter((id) => !partial.has(id)));
}
/** 図形を囲むグループの ID を外側から並べる。 */
function chainOf(p, parents) {
  const chain = [];
  for (let id = p.group; parents.has(id); id = parents.get(id)[2]) chain.unshift(id);
  return chain;
}
/** 選択を表す行を決め、選択が変わったときは、その行を隠している親を開く。 */
function follow(paths, groups, primary) {
  const p = paths.find((p) => p.id === primary);
  if (!p) return {};
  const parents = new Map(groups.map((g) => [g[0], g]));
  const filled = filledGroups(paths, parents);
  const chain = chainOf(p, parents);
  const whole = chain.findIndex((id) => filled.has(id));
  const row = whole < 0 ? String(p.id) : "g" + chain[whole];
  if (row !== followed.row && !pressed) {
    folded.delete(p.parent);
    for (const id of whole < 0 ? chain : chain.slice(0, whole)) folded.delete("g" + id);
  }
  return { row };
}
/** 選択中の行が一覧の外にあるときだけ、中央まで動かす。 */
function revealLayer() {
  const node = $("tree");
  const line = followed.row && node.querySelector(`[data-row="${followed.row}"]`);
  if (!line) return;
  const box = node.getBoundingClientRect(),
    { top, bottom, height } = line.getBoundingClientRect();
  if (top < box.top || bottom > box.bottom) node.scrollTop += top - box.top - (box.height - height) / 2;
}

/** 1行に出す関係の記号の数。残りは件数だけを出し、名前の幅を残す。 */
const SIGNS = 3;
/** 図形に付いた関係の記号。塗りつぶした記号は、選択中の図形ともつながっている。 */
function tieSigns(ties) {
  const signs = ties.slice(0, SIGNS).map(([id, symbol, name, members, on, state, hue]) => {
    const title = `${name}   ·   ${members}\n${t("クリックで、つながる図形を選択")}`;
    return `<button class="tie hue${hue} ${on ? "on" : ""} ${state}" data-action="relationShapes" data-arg="${id}" title="${escape(title)}" aria-label="${escape(name)}">${escape(symbol)}</button>`;
  });
  const rest = ties.slice(SIGNS);
  if (rest.length)
    signs.push(`<span class="tie" title="${escape(rest.map((r) => r[2]).join("\n"))}">+${rest.length}</span>`);
  return signs.join("");
}
function symbol(p) {
  const frame = p.kind === "Frame";
  const icon = frame
    ? "⌗"
    : p.group
      ? "❖"
      : { Ellipse: "◯", Rectangle: "□", Radial: "✳", Superellipse: "▢", Path: "∿" }[p.kind];
  return `<b style="color:${frame ? "inherit" : p.fill || p.stroke || "inherit"};font-size:17px">${icon}</b>`;
}
/** 関係を、つながる図形の入れ物として並べる。図形は同時に複数の関係に入れる。 */
function containers(links, paths) {
  if (!links.length) return "";
  const shapes = new Map(paths.map((p) => [p.id, p]));
  const list = links.map(([id, sign, name, strength, clash, count, items, hue]) => {
    const open = !folded.has("r" + id);
    const state = `hue${hue} ${clash ? "clash" : strength === "Off" ? "off" : ""}`;
    const on = items.some(([item]) => shapes.get(item)?.selected) ? "on" : "";
    const title = [name, t("クリックで、つながる図形を選択"), t("Layers の行をここへドラッグすると加わります")];
    const head = `<div class="layer head ${state}" data-tie="${id}">${button(open ? "⌄" : "›", "foldTie", id)}
      <button class="name" data-action="relationShapes" data-arg="${id}" title="${escape(title.join("\n"))}">
        <em class="tie ${on} ${state}">${escape(sign)}</em><span>${escape(name)}</span></button>
      <small>${strength === "Hard" ? "" : strength + "　"}${count}</small></div>`;
    if (!open) return head;
    const members = items.map(([item, free]) => {
      const p = shapes.get(item);
      const out = `<button class="out" data-action="takeOut" data-arg="${id} ${item}" title="${t("この関係から外します")}">×</button>`;
      return `<div class="layer member ${state} ${p.selected ? "active" : ""}" data-tie="${id}" data-member="${item}">
        <button class="name" data-action="layer" data-arg="${item}" title="${escape(p.name)}">${symbol(p)}<span>${escape(p.name)}</span></button>
        ${free ? out : ""}</div>`;
    });
    return head + members.join("");
  });
  return `<h3>Relations<small>${links.length}</small></h3><div class="list">${list.join("")}</div>`;
}
/** 付けたばかりの関係か、選び直した図形が入っている最初の関係を見せる。 */
function revealTie(links, selected) {
  const list = document.querySelector("#ties .list");
  // 付けたばかりの関係は最後にある。
  const added = links.length === previous.links + 1;
  if (!added && previous.selected === selected.join()) return;
  const tie = added ? links.at(-1) : links.find((r) => r[6].some(([item]) => selected.includes(item)));
  const line = tie && list?.querySelector(`[data-tie="${tie[0]}"]`);
  if (line) list.scrollTop += line.getBoundingClientRect().top - list.getBoundingClientRect().top;
}
function tree(paths, groups) {
  const shown = new Set();
  const parents = new Map(groups.map((g) => [g[0], g]));
  const filled = filledGroups(paths, parents);
  const branch = (parent, depth) =>
    paths
      .filter((p) => p.parent === parent)
      .reverse()
      .map((p) => {
        let level = depth;
        const chain = chainOf(p, parents).map((id) => parents.get(id));
        let prefix = "";
        for (const [id, name, , hidden] of chain) {
          if (!shown.has(id)) {
            prefix +=
              `<div class="layer ${filled.has(id) ? "active" : ""}" data-row="g${id}" data-depth="${level}" style="padding-left:` +
              level * INDENT +
              'px">' +
              button(folded.has("g" + id) ? "›" : "⌄", "foldGroup", id) +
              button(name || "Group", "groupLayer", id) +
              '<div class="space"></div>' +
              button(hidden ? "○" : "●", "hideGroup", id) +
              "</div>";
            shown.add(id);
          }
          if (folded.has("g" + id)) return prefix;
          level++;
        }
        const frame = p.kind === "Frame";
        const expand = !folded.has(p.id);
        const icon = frame
          ? "⌗"
          : p.text
            ? "T"
            : p.group
              ? "❖"
              : { Ellipse: "◯", Rectangle: "□", Radial: "✳", Superellipse: "▢", Path: "∿" }[p.kind];
        return (
          prefix +
          `<div class="layer ${p.selected ? "active" : ""}" data-row="${p.id}" data-depth="${level}" style="padding-left:${level * INDENT}px">
      ${frame ? button(expand ? "⌄" : "›", "fold", p.id) : ""}
      <button class="name" data-action="layer" data-arg="${p.id}" title="${escape(p.name)}">
        ${symbol(p)}<span>${escape(p.name)}</span>${p.mask ? "<em>Mask</em>" : ""}
      </button>${tieSigns(p.ties)}
      <button data-action="visible" data-arg="${p.id}" title="${t("表示を切り替える")}" class="eye ${p.hidden ? "off" : ""}">${p.hidden ? "○" : "●"}</button>
    </div>${frame && expand ? branch(p.id, depth + 1) : ""}`
        );
      })
      .join("");
  return branch(null, 0);
}

function join(id, n) {
  const count = Math.abs(n);
  const [label, text] =
    n > 0
      ? ["Add selected", t(`選択中の ${count}つを、この関係に加えます`)]
      : ["Take out selected", t(`選択中の ${count}つを、この関係から外します`)];
  return `<button data-action="joinRelation" data-arg="${id}" title="${text}">${label}</button>`;
}
function fmt(value, step) {
  const percent = step === 0.01;
  return Number((value * (percent ? 100 : 1)).toFixed(2)) + (percent ? "%" : "");
}
export function updateFields(fields) {
  document.querySelectorAll("[data-field]").forEach((input) => {
    const f = fields[input.dataset.field];
    if (f && input !== document.activeElement) input.value = fmt(f[2], f[3]);
  });
}
/** 書体と組み方。text.open は一覧に出す種類、busy は読み込み中か。 */
function textPanel(text, numbers) {
  const face = family(text.family);
  let html = `<button class="font" data-action="fonts" aria-expanded="${!!text.open}" title="${t("Google Fonts の書体を選ぶ")}">
    <span style="font-family:'${escape(text.family)}'">${escape(text.family || "Font")}</span>${text.open ? "⌃" : "⌄"}</button>`;
  if (text.open) {
    const list = families.filter((f) => f.kind === text.open);
    html +=
      choices("fontKind", ["Gothic", "Mincho"], text.open) +
      `<div class="fonts">${list
        .map(
          ({ name }) =>
            `<button data-action="fontFamily" data-arg="${name}" class="${name === text.family ? "active" : ""}" ` +
            `style="font-family:'${name}'">${name}</button>`,
        )
        .join("")}</div>`;
  }
  const styles = Object.keys(face?.styles ?? {});
  if (styles.length > 1)
    html += `<div class="row styles">${styles.map((name) => button(name, "fontStyle", name, name === text.style)).join("")}</div>`;
  const toggle = (name, on, title) =>
    button(name, "letters", name, on).replace("<button", `<button title="${t(title)}"`);
  html +=
    numbers +
    choices("letters", ["Left", "Center", "Right"], text.align) +
    row(
      toggle("Kerning", text.kerning, "文字の組み合わせごとに、書体が持つ詰め幅を使います"),
      toggle("Tight kana", text.proportional, "仮名や約物を、文字の形に合わせて詰めます (palt)"),
    ) +
    row(
      toggle(
        "Ligatures",
        text.ligatures,
        "fi などをつながった形にします。Tracking が 0 のときだけ働きます",
      ),
    );
  if (text.busy) html += `<p>${t("書体を読み込んでいます。")}</p>`;
  else if (text.family && !text.ready && text.gone)
    html += `<p class="warn">${escape(t(`${text.family} ${text.style} を読み込めません。形はそのまま使えます。文字を変えるには、別の書体を選んでください。`))}</p>`;
  if (text.missing) html += `<p class="warn">${escape(t(`この書体にない文字: ${text.missing}`))}</p>`;
  if (text.chosen && !text.typing) {
    html +=
      pair("Skeleton", "skeleton", "Separate uroko", "separate") +
      pair("Make path", "textToPath", "Split letters", "splitText");
  }
  return html;
}
/** 名前が内容と同じときに見出しを省いた節。 */
const bare = (content) => (content ? `<section>${content}</section>` : "");
/** 名前と値の組を、2つずつ並べる。 */
function tiles(all) {
  const rows = [];
  for (let k = 0; k < all.length; k += 2) rows.push(row(...all.slice(k, k + 2)));
  return rows.join("");
}
/** 右パネルの Panels に出す絵と説明。 */
const PANELS = {
  Tool: ["tool", "使用中のツールの設定"],
  Shape: ["shape", "角や頂点の数、文字など、この図形だけの数値"],
  Effects: ["effects", "エフェクトの追加と調整"],
  Pathfinder: ["union", "重なった図形の合体や切り抜き"],
  Relations: ["relations", "図形どうしでそろえる位置や大きさ"],
  Symmetry: ["mirror", "図形を対称に保つ軸"],
};
/** パネルを開閉するボタン。閉じていても、使っている数が分かる。 */
function switches(found, docks) {
  if (docks.usual() && found.panels.every((p) => p.lack)) return "";
  const all = found.panels.map(({ name, used, lack }) => {
    const [icon, about] = PANELS[name];
    const on = !lack && docks.shown.includes(name);
    return `<button data-action="panel" data-arg="${name}" class="${on ? "active" : ""}" aria-pressed="${on}" title="${name}\n${t(lack ?? about)}" ${lack ? "disabled" : ""}>
      ${glyph(icon)}<span>${name}</span>${used ? `<i>${used}</i>` : ""}</button>`;
  });
  const reset = docks.usual()
    ? ""
    : `<button data-action="resetPanels" class="reset" title="Reset layout\n${t("パネルを最初の位置に戻します")}" aria-label="Reset layout">${glyph("reset")}</button>`;
  return `<section class="switches"><h3>Panels</h3>${reset}<div>${all.join("")}</div></section>`;
}
/** 右パネルに出す基本の項目 base と、左隣に出すパネルごとの中身。 */
function contents(s, tool, p, count, options, found, docks) {
  const fields = (section, index = null) => {
    const entries = s.fields
      .map(([group, label, v, step, fx], k) =>
        group === section && fx === index
          ? `<label class="field" title="${t("横ドラッグで調整、ダブルクリックで入力")}">${escape(label)}
      <input data-field="${k}" aria-label="${escape(section + " " + label)}" value="${fmt(v, step)}"></label>`
          : "",
      )
      .join("");
    return entries ? `<div class="fields">${entries}</div>` : "";
  };
  const part = (label, more = "") => (fields(label) ? section(label, fields(label) + more) : "");
  const paint = (label, op) => {
    const c = p[op];
    let html = `<div class="row color"><input type="color" data-color="${op}" value="${c || "#4147eb"}">
      <button data-action="${op}" data-arg="${c || "#4147eb"}">${c?.toUpperCase() || "+ " + label}</button>${button("∅", op)}</div>`;
    html += fields(label);
    html +=
      '<div class="colors">' +
      colors
        .map(
          (color) =>
            `<button data-action="${op}" data-arg="${color}" title="${color}" style="background:${color}"></button>`,
        )
        .join("") +
      "</div>";
    if (op === "stroke" && c)
      html +=
        choices("cap", ["Butt", "Round", "Square"], p.cap) +
        choices("join", ["Miter", "Round", "Bevel"], p.join) +
        choices("align", ["Inside", "Center", "Outside"], p.align) +
        row(button("Outline stroke", "outline"));
    return section(label, html);
  };
  const { sealed, copy } = found;
  const frame = p?.kind === "Frame";
  const one = count === 1;

  function base() {
    if (!p)
      return tool === "text"
        ? ""
        : section(
            "Create",
            pair("Rectangle", "Rectangle", "Ellipse", "Ellipse") + pair("Frame", "Frame", "Pen", "pen"),
          );
    const arrange = [button("Flip H", "flipH"), button("Flip V", "flipV")];
    if (count > 1 && !(sealed && copy)) arrange.push(button("Group", "group"), button("Mask", "mask"));
    if (found.group && !sealed) arrange.push(button("Ungroup", "ungroup"));
    if (found.masked) arrange.push(button("Release mask", "unmask"));
    if (!found.frame && !copy && !sealed) arrange.push(button("Make part", "part"));
    if (one && !frame) arrange.push(button("Variation Grid", "variants"));
    return (
      (tool === "select" ? section("Align", alignment(s.arrange)) : "") +
      section("Transform", fields("Transform")) +
      paint("Fill", "fill") +
      paint("Stroke", "stroke") +
      section("Arrange", tiles(arrange)) +
      section("Export", pair("Export selection", "exportSelection", "Copy SVG", "copySVG"))
    );
  }
  const points = () =>
    part("Points", tiles([button("Simplify", "simplify"), ...(found.joins ? [button("Join paths", "joinPaths")] : [])]));
  function direct() {
    let html = bare(
      row(
        button("Symmetry", "mirror", "", s.mirror),
        button("Proportional", "proportional", "", s.proportional),
      ) +
        row(button("Curvature", "comb", "", s.comb), button("Joints", "joints", "", s.joints)) +
        (s.proportional
          ? row(
              button("Distance", "distance", "", !s.connected),
              button("Connected", s.connected ? "" : "connected", "", s.connected),
            )
          : "") +
        pair("Add tip points", "tips", "Harmonize", "harmonize") +
        pair("Inspect", "inspect", "Lock G2", "g2") +
        pair("Open", "open", "Join", "joinPaths") +
        row(button("Balance", "balance")),
    );
    if (s.problems)
      html += section(
        "Check",
        pair("Next", "nextProblem", "Close", "dismiss") +
          (s.problems.length ? "" : `<p>${t("問題は見つかりませんでした。")}</p>`) +
          s.problems
            .map(
              ([name, , kept], k) =>
                `<div class="row problem">${button(k + 1 + "  " + name, "showProblem", k)}` +
                `${button("Fix", "fix", k, false, kept)}${button(kept ? "Kept" : "Keep", "keep", k, kept)}</div>`,
            )
            .join(""),
      );
    if (s.kind !== null || p.kind === "Path")
      html += section("Anchor", choices("anchor", ["Corner", "Smooth", "Symmetric", "Auto"], s.kind));
    return (
      html +
      part("Curve") +
      part(
        "Handle",
        row(button("Parallel", "handles", 0), button("Perpendicular", "handles", 1)) +
          row(...["Grab", "Rotate", "Stretch"].map((k) => button(k, "transform", k))),
      ) +
      (s.edits ? "" : points())
    );
  }
  const settings = {
    text: () => bare(textPanel(s.text, fields("Text"))),
    edit: direct,
    width: () =>
      bare(
        fields("Width") +
          pair("Add stop", "addStop", "Remove stop", "removeStop") +
          pair("Reset", "resetRegion", "Remove", "removeRegion"),
      ),
    serif: () =>
      bare(
        row(...options.styles.map((name, k) => button(name, "style", k, name === s.style))) +
          (s.curl != null
            ? row(...["Circle", "Arch", "Log"].map((l, k) => button(l, "curl", k, k === s.curl)))
            : "") +
          (fields("Serif") &&
            fields("Serif") +
              pair("Flip ends", "swap", "Flip", "flipSerif") +
              row(button("Remove", "removeSerif"))),
      ) +
      part("A") +
      part("B"),
    build: () =>
      bare(
        found.regions
          ? row(button("Divide all", "divide"))
          : `<p>${t("重なった図形か、自己交差した図形を選択してください。")}</p>`,
      ),
    pivot: () =>
      bare(
        s.pivots.length || s.center
          ? fields("Pivot rotate") +
              (s.smoothTurn == null
                ? ""
                : row(
                    button("Corner", "smoothTurn", 0, !s.smoothTurn),
                    button("Smooth", "smoothTurn", 1, s.smoothTurn),
                  ))
          : `<p>${t("接している図形を2つ選択してください。")}</p>`,
      ),
  };

  /** この図形だけの数値。Part は、中に入るまで置き場所と色だけを変えられる。 */
  function shape() {
    let html = "";
    if (s.text.chosen && !sealed && tool !== "text") html += section("Text", textPanel(s.text, fields("Text")));
    if (copy) {
      const [uses, recolored, entered] = copy;
      const others = uses - 1;
      const state = entered ? t(`ほかのコピー ${others}個も変わります`) : t(`コピー ${uses}個が連動`);
      const all = [button("Detach", "detach")];
      if (others) all.unshift(button("Make unique", "unique"));
      if (recolored) all.push(button("Reset colors", "resetLook"));
      html += section("Part", (others ? `<p>${state}</p>` : "") + tiles(all));
    }
    if (sealed) return html;
    html += part("Skeleton", row(button("Expand", "expand")));
    if (one) {
      if (frame)
        html += section(
          "Frame",
          row(button("Clip content", "clip", "", s.clip), button("Fit content", "fitContent")),
        );
      html +=
        part("Rectangle", row(button("Reset corners", "resetCorners"))) +
        part("Squircle") +
        part("Radial", row(button("Edit corners", "corners", "", s.corners !== null))) +
        part("Corners");
      if (s.edits)
        html += section(
          "Edits",
          `<p>${t(`点の編集 ${s.edits[0]}か所`)}${s.edits[1] ? t(`、保留 ${s.edits[1]}か所。角の数を戻すと復活します。`) : ""}</p>` +
            (s.edits[1] ? row(button("Discard waiting", "discardEdits")) : "") +
            row(button("Reset edits", "resetEdits")),
        );
    }
    if (found.points) html += points();
    const path = [];
    if (one && !frame && !found.path) path.push(button("Make path", "makePath"));
    if (found.separates) path.push(button("Separate uroko", "separate"));
    return html + (path.length ? section("Path", row(...path)) : "");
  }

  function effect([name, hidden, mode], k, all) {
    const tool = (icon, op, label, off = false) =>
      `<button data-action="${op}" data-arg="${k}" title="${label}" aria-label="${label}" ${off ? "disabled" : ""}>${glyph(icon)}</button>`;
    let html =
      `<div class="effect ${hidden ? "off" : ""}"><h4>` +
      tool(hidden ? "closed" : "eye", "toggleFx", hidden ? "Show" : "Hide") +
      `<span>${escape(name)}</span>` +
      (all.length > 1 ? tool("up", "earlier", "Move up", !k) + tool("down", "later", "Move down", k === all.length - 1) : "") +
      tool("remove", "removeFx", "Remove") +
      "</h4>";
    if (!hidden) {
      if (mode) html += row(...mode[0].map((m, j) => button(m, "mode" + j, k, !!j === mode[1])));
      if (name === "Corner pin") {
        const editing = found.pinned === k;
        html += row(button(editing ? "Done" : "Edit pins", "pins", "", editing), button("Reset", "resetPins", k));
      }
      html += fields("Effect", k);
    }
    return html + "</div>";
  }
  function effects() {
    let html = "";
    if (!sealed && !found.frame) {
      const adding = docks.adding();
      let list = found.mixed
        ? `<p>${t("図形ごとに Effects が違うため、一覧は出せません。")}</p>`
        : s.effects.map(effect).join("");
      // 数値はツールのパネルにあるので、件数だけを出す。
      for (const [name, n] of found.elsewhere)
        list += `<button class="go" data-action="${name}"><span>${options.names[name]}</span><small>${n}</small>${glyph("next")}</button>`;
      if (p.fill || found.expandable) list += fields("Effects");
      list += row(
        `<button data-action="addFx" class="${adding ? "active" : ""}" aria-expanded="${adding}">+ Add effect</button>`,
        ...(found.expandable ? [button("Expand", "expand")] : []),
      );
      if (adding)
        list +=
          '<div class="choices">' +
          tiles([
            ...options.effects.map((name, k) => button(name, "effect", k)),
            ...(found.canMetaball ? [button("Metaball", "metaball")] : []),
            ...(found.canBlend ? [button("Blend", "blend")] : []),
          ]) +
          "</div>";
      html += bare(list);
    }
    const smooth = s.fields.find((f) => f[0] === "Metaball" && f[1] === "Smooth");
    if (found.metaball && smooth)
      html += section(
        "Metaball",
        fields("Metaball") +
          row(
            button("Round", "round", "", smooth[2] <= 0),
            button("Squircle", "squircle", "", smooth[2] > 0),
          ) +
          pair("Release", "releaseBall", "Expand", "expandBall"),
      );
    if (found.blend)
      html += part(
        "Blend",
        pair("Release", "releaseBlend", "Expand", "expandBlend") + row(button("Spread 5", "spread", 5)),
      );
    return html;
  }
  function pathfinder() {
    return bare(
      ["Fill", "Stroke"]
        .map((channel, k) => {
          const current = found.combined[k];
          if (channel === "Stroke" && !found.lined && !current) return "";
          const op = "path" + channel;
          const kinds = ["Union", "Subtract", "Intersect", "Exclude"].map((name) =>
            button(name, op, name, name === current),
          );
          return `<h4>${channel}</h4>` + tiles(kinds) + (current ? row(button("Release", op, "Release")) : "");
        })
        .join(""),
    );
  }
  function relations() {
    const ties = s.ties
      .map(
        ([id, label, strength, clash, joining, members, hue]) => `<h4><button data-action="relationShapes" data-arg="${id}" title="${t("クリックで、つながる図形を選択")}
${t("Shift＋クリックで図形を選び足すと、Add selected で加えられます")}"><i class="hue${hue} ${clash ? "clash" : strength === "Off" ? "off" : ""}"></i>${clash ? "! " : ""}${escape(label)}<span>${members}</span></button></h4>${joining ? row(join(id, joining)) : ""}<div class="row">
    <select data-strength="${id}">${["Hard", "Soft", "Guide", "Off"].map((k) => `<option ${k === strength ? "selected" : ""}>${k}</option>`).join("")}</select>${button("Remove", "removeRelation", id)}</div>${fields("Relations", id)}`,
      )
      .join("");
    if (!ties && !s.relations.some((r) => r[1]))
      return bare(`<p>${t("図形を2つ以上選択すると、そろえた位置や大きさを保てます。")}</p>`);
    return bare(ties + tiles(s.relations.map(([k, ok]) => button(k, "relate", k, false, !ok))));
  }
  const symmetry = () =>
    bare(
      s.axis.length
        ? fields("Symmetry") + row(button("Release", "releaseSymmetry"))
        : row(...["Mirror", "Point", "Radial"].map((label, n) => button(label, "symmetry", n))),
    );

  const make = {
    Tool: () => settings[tool]?.(),
    Shape: shape,
    Effects: effects,
    Pathfinder: pathfinder,
    Relations: relations,
    Symmetry: symmetry,
  };
  const empty = `<section><p>${t("この選択で使える項目はありません。")}</p></section>`;
  const bodies = docks.shown.map((kind) => [kind, make[kind]() || empty]);
  return { base: base(), bodies: Object.fromEntries(bodies) };
}

/** found は docks.update() が返す、パネルごとの使える項目。 */
export function renderPanels(state, tool, options, found, docks) {
  const s = state.studio,
    paths = state.paths;
  const count = paths.filter((p) => p.selected).length;
  const p = paths.find((p) => p.id === s.primary);
  const heading =
    count > 1
      ? t(`${count} 件を選択中`)
      : p
        ? `<span class="swatch" style="background:${p.fill || p.stroke || "transparent"}"></span><input id="rename" aria-label="Name" value="${escape(p.name)}">`
        : "Properties";
  const parts = s.parts.length
    ? "<h3>Parts</h3>" +
      s.parts
        .map(([id, name, count]) =>
          row(button(name + " · " + count, "insertPart", id), button("×", "removePart", id)),
        )
        .join("")
    : "";
  const next = follow(paths, s.groups, s.primary);
  const { base, bodies } = contents(s, tool, p, count, options, found, docks);
  // 狭い画面では、パネルも右パネルの中に並べる。
  const inside = docks.render(bodies);
  const html = {
    tree: tree(paths, s.groups),
    ties: containers(s.links, paths),
    parts,
    heading,
    panel: switches(found, docks) + inside + base,
  };
  for (const [id, markup] of Object.entries(html)) {
    if (previous[id] === markup) continue;
    const node = $(id);
    const area = () => (id === "ties" && node.querySelector(".list")) || node;
    const kept = id === "tree" || id === "ties" || previous.primary === s.primary;
    const scroll = kept ? area().scrollTop : 0;
    const change = () => {
      node.innerHTML = markup;
      area().scrollTop = scroll;
    };
    if (id === "tree" && previous.tree !== undefined) slide(node, change, origin);
    else change();
  }
  origin = undefined;
  const selected = paths.filter((p) => p.selected).map((p) => p.id);
  if (!pressed) revealTie(s.links, selected);
  previous = { ...html, primary: s.primary, selected: selected.join(), links: s.links.length };
  next.place = [...$("tree").querySelectorAll("[data-row]")].findIndex((line) => line.dataset.row === next.row);
  const moved = next.row !== followed.row || next.place !== followed.place;
  followed = next;
  if (moved && !pressed) revealLayer();
  updateFields(s.fields);
}
/** 選択が同じままでも、次の描画でその行を見せる。 */
export function refollow() {
  followed = {};
}
/** 別の図面を開いたとき、開閉と位置を最初に戻す。 */
export function resetLayers() {
  folded.clear();
  delete previous.tree;
  refollow();
  $("tree").scrollTop = 0;
}
export function unfold(id) {
  folded.delete(id.startsWith("g") ? id : +id);
}
export function fold(id) {
  if (folded.has(id)) folded.delete(id);
  else folded.add(id);
}
