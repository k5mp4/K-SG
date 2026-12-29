import { families, family } from "./fonts.js";
import { t } from "./lang.js";
const $ = (id) => document.getElementById(id);
const escape = (s) =>
  String(s).replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll('"', "&quot;");
const button = (label, op, arg = "", on = false, off = false) =>
  `<button data-action="${op}" data-arg="${escape(arg)}" class="${on ? "active" : ""}" ${off ? "disabled" : ""}>${escape(label)}</button>`;
const row = (...items) => `<div class="row">${items.join("")}</div>`;
const section = (label, content) =>
  content ? `<section><h3>${escape(label)}</h3>${content}</section>` : "";
const choices = (op, list, active) =>
  row(...list.map((label) => button(label, op, label, active === label)));
const pair = (label, op, other, op2) => row(button(label, op), button(other, op2));
const colors = ["#1b1c21", "#fffefb", "#ff572e", "#ffb228", "#26ac82", "#4147eb", "#a64ae4"];
const folded = new Set();
let previous = {};

function tree(paths, groups) {
  const shown = new Set();
  const parents = new Map(groups.map((g) => [g[0], g]));
  const branch = (parent, depth) =>
    paths
      .filter((p) => p.parent === parent)
      .reverse()
      .map((p) => {
        let level = depth;
        const chain = [];
        for (let id = p.group; parents.has(id); id = parents.get(id)[2]) chain.unshift(parents.get(id));
        let prefix = "";
        for (const [id, name, , hidden] of chain) {
          if (!shown.has(id)) {
            prefix +=
              '<div class="layer" style="padding-left:' +
              level * 20 +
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
          `<div class="layer ${p.selected ? "active" : ""}" style="padding-left:${level * 20}px">
      ${frame ? button(expand ? "⌄" : "›", "fold", p.id) : ""}
      <button class="name" data-action="layer" data-arg="${p.id}" title="${escape(p.name)}">
        <b style="color:${frame ? "inherit" : p.fill || p.stroke || "inherit"};font-size:17px">${icon}</b>
        <span>${escape(p.name)}</span>${p.mask ? "<em>Mask</em>" : ""}
      </button>
      <button data-action="visible" data-arg="${p.id}" title="${t("表示を切り替える")}" class="eye ${p.hidden ? "off" : ""}">${p.hidden ? "○" : "●"}</button>
    </div>${frame && expand ? branch(p.id, depth + 1) : ""}`
        );
      })
      .join("");
  return branch(null, 0);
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
function contents(s, tool, p, count, options) {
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
  const lettered = tool === "text" || s.text.chosen;
  const letters = lettered ? section("Text", textPanel(s.text, fields("Text"))) : "";
  if (tool === "text" && !p) return letters;
  if (!p)
    return section(
      "Create",
      pair("Rectangle", "Rectangle", "Ellipse", "Ellipse") + pair("Frame", "Frame", "Pen", "pen"),
    );
  const frame = p.kind === "Frame";
  let html = letters;
  if (count === 1 && !frame && tool !== "text")
    html += '<button class="variation" data-action="variants">Variation Grid　⇧ G</button>';
  if (tool === "edit") {
    html += section(
      "Direct selection",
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
    html += section("Curve", fields("Curve"));
    if (fields("Handle"))
      html += section(
        "Handle",
        fields("Handle") +
          row(button("Parallel", "handles", 0), button("Perpendicular", "handles", 1)) +
          row(...["Grab", "Rotate", "Stretch"].map((k) => button(k, "transform", k))),
      );
  }
  if (tool === "width")
    html += section(
      "Width",
      fields("Width") +
        pair("Add stop", "addStop", "Remove stop", "removeStop") +
        pair("Reset", "resetRegion", "Remove", "removeRegion"),
    );
  if (tool === "serif")
    html +=
      section(
        "Serif",
        row(...options.styles.map((name, k) => button(name, "style", k, name === s.style))) +
          (s.curl != null
            ? row(...["Circle", "Arch", "Log"].map((l, k) => button(l, "curl", k, k === s.curl)))
            : "") +
          (fields("Serif") &&
            fields("Serif") +
              pair("Flip ends", "swap", "Flip", "flipSerif") +
              row(button("Remove", "removeSerif"))),
      ) +
      section("A", fields("A")) +
      section("B", fields("B"));
  if (tool === "build") html += section("Shape builder", row(button("Divide all", "divide")));
  if (tool === "pivot")
    html += section(
      "Pivot rotate",
      s.pivots.length || s.center
        ? fields("Pivot rotate") +
            (s.smoothTurn == null
              ? ""
              : row(
                  button("Corner", "smoothTurn", 0, !s.smoothTurn),
                  button("Smooth", "smoothTurn", 1, s.smoothTurn),
                ))
        : `<p>${t("接している図形を2つ選択してください。")}</p>`,
    );
  if (count > 1 || p.group) {
    html += section(
      "Selection",
      pair("Group", "group", "Ungroup", "ungroup") +
        pair("Mask", "mask", "Release mask", "unmask") +
        pair("Metaball", "metaball", "Blend", "blend"),
    );
  }
  const smooth = s.fields.find((f) => f[0] === "Metaball" && f[1] === "Smooth");
  if (smooth)
    html += section(
      "Metaball",
      fields("Metaball") +
        row(
          button("Round", "round", "", smooth[2] <= 0),
          button("Squircle", "squircle", "", smooth[2] > 0),
        ) +
        pair("Release", "releaseBall", "Expand", "expandBall"),
    );
  if (fields("Blend"))
    html += section(
      "Blend",
      fields("Blend") +
        pair("Release", "releaseBlend", "Expand", "expandBlend") +
        row(button("Spread 5", "spread", 5)),
    );
  if (!frame && count > 1)
    html += section(
      "Pathfinder",
      ["Fill", "Stroke"]
        .map(
          (ch) =>
            `<h4>${ch}</h4>` +
            choices("path" + ch, ["Union", "Subtract", "Intersect", "Exclude", "Release"]),
        )
        .join(""),
    );
  if (fields("Skeleton"))
    html += section("Skeleton", fields("Skeleton") + row(button("Expand", "expand")));
  html += section("Transform", fields("Transform"));
  if (frame)
    html += section(
      "Frame",
      row(button("Clip content", "clip", "", s.clip), button("Fit content", "fitContent")),
    );
  for (const label of ["Rectangle", "Squircle", "Radial", "Corners"]) {
    if (fields(label))
      html += section(
        label,
        fields(label) +
          (label === "Radial"
            ? row(button("Edit corners", "corners", "", s.corners !== null))
            : label === "Rectangle"
              ? row(button("Reset corners", "resetCorners"))
              : ""),
      );
  }
  if (fields("Points"))
    html += section("Points", fields("Points") + row(button("Simplify", "simplify")));
  if (s.edits)
    html += section(
      "Edits",
      `<p>${t(`点の編集 ${s.edits[0]}か所`)}${s.edits[1] ? t(`、保留 ${s.edits[1]}か所。角の数を戻すと復活します。`) : ""}</p>` +
        (s.edits[1] ? row(button("Discard waiting", "discardEdits")) : "") +
        pair("Reset edits", "resetEdits", "Make path", "makePath"),
    );
  const ties = s.ties
    .map(
      ([id, label, strength, clash]) => `<h4>${clash ? "! " : ""}${escape(label)}</h4><div class="row">
    <select data-strength="${id}">${["Hard", "Soft", "Guide", "Off"].map((k) => `<option ${k === strength ? "selected" : ""}>${k}</option>`).join("")}</select>${button("Remove", "removeRelation", id)}</div>`,
    )
    .join("");
  if (s.relations.some((r) => r[1]) || ties)
    html += section(
      "Relations",
      row(...s.relations.map(([k, ok]) => button(k, "relate", k, false, !ok))) +
        fields("Relations") +
        ties,
    );
  if (!frame && count === 1)
    html += section(
      "Symmetry",
      s.axis.length
        ? fields("Symmetry") + row(button("Release", "releaseSymmetry"))
        : row(...["Mirror", "Point", "Radial"].map((label, n) => button(label, "symmetry", n))),
    );
  if (!frame) {
    const effects = s.effects
      .map(
        ([name, hidden, mode], k) =>
          `<div class="effect"><h4>${name}</h4>` +
          fields("Effect", k) +
          (mode ? row(...mode[0].map((m, j) => button(m, "mode" + j, k, !!j === mode[1]))) : "") +
          row(
            button(hidden ? "Show" : "Hide", "toggleFx", k),
            button("Remove", "removeFx", k),
            button("↑", "earlier", k),
            button("↓", "later", k),
          ) +
          "</div>",
      )
      .join("");
    html += section(
      "Effects",
      fields("Effects") +
        effects +
        `<div class="row"><select id="addFx"><option value="">+ Add effect</option>${options.effects.map((name, k) => `<option value="${k}">${name}</option>`).join("")}</select></div>` +
        pair("Corner pin", "pins", "Expand", "expand"),
    );
    if (count === 1)
      html += section("Path", pair("Make path", "makePath", "Separate uroko", "separate"));
    html += section(
      "Parts",
      (s.copy?.[0] > 1 ? `<p>${t(`コピー ${s.copy[0]}個が連動`)}</p>` : "") +
        pair("Make part", "part", "Detach", "detach") +
        row(
          button("Make unique", "unique"),
          ...(s.copy?.[1] ? [button("Reset colors", "resetLook")] : []),
        ),
    );
  }
  return (
    html +
    paint("Fill", "fill") +
    paint("Stroke", "stroke") +
    section("Arrange", pair("Flip H", "flipH", "Flip V", "flipV")) +
    section("Export", pair("Export selection", "exportSelection", "Copy SVG", "copySVG"))
  );
}

export function renderPanels(state, tool, options) {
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
  const html = {
    tree: tree(paths, s.groups),
    parts,
    heading,
    panel: contents(s, tool, p, count, options),
  };
  for (const [id, markup] of Object.entries(html)) {
    if (previous[id] === markup) continue;
    const node = $(id);
    const scroll = previous.primary === s.primary ? node.scrollTop : 0;
    node.innerHTML = markup;
    node.scrollTop = scroll;
  }
  previous = { ...html, primary: s.primary };
  updateFields(s.fields);
}
export function fold(id) {
  if (folded.has(id)) folded.delete(id);
  else folded.add(id);
}
