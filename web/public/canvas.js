import { t } from "./lang.js";
const accent = "#4147eb",
  orange = "#f89519";
// 関係どうしを見分ける色。青は選択、赤は両立しない関係に使う。
const HUES = ["#9a4dff", "#b85c00", "#0b857a", "#c0339f", "#64780f", "#0a79b5"];
// 接続の滑らかさ。明るいテーマと暗いテーマの色。
const GRADES = {
  Smooth: ["#008369", "#47d7b2"],
  Tangent: ["#c57600", "#ffba51"],
  Corner: ["#da3856", "#ff7684"],
  Singular: ["#9298ab", "#9298ab"],
};
const PROBLEMS = { Crossing: "#d51b50", Tight: "#c57600", Spike: "#8a3fd1" };

function paint(ctx, p, scale, preview) {
  if (p.hidden || p.mask) return;
  ctx.save();
  if (p.clip) {
    ctx.beginPath();
    ctx.rect(...p.clip);
    ctx.clip();
  }
  const outline = new Path2D(p.d);
  if (p.fill) {
    ctx.globalAlpha = p.alpha;
    for (const [d, c] of p.sides) {
      ctx.fillStyle = c;
      ctx.fill(new Path2D(d));
    }
    ctx.fillStyle = p.fill;
    ctx.fill(p.fillArea === null ? outline : new Path2D(p.fillArea));
  }
  if (p.stroke && p.width > 0) {
    ctx.globalAlpha = p.lineAlpha;
    ctx.fillStyle = ctx.strokeStyle = p.stroke;
    if (p.strokeArea !== null) ctx.fill(new Path2D(p.strokeArea));
    else {
      ctx.lineWidth = p.width;
      ctx.lineCap = p.cap.toLowerCase();
      ctx.lineJoin = p.join.toLowerCase();
      ctx.stroke(outline);
    }
  }
  ctx.restore();
  if (!preview && p.kind === "Frame") {
    ctx.lineWidth = 1 / scale;
    ctx.strokeStyle = "#88889955";
    ctx.strokeRect(...p.rect);
    ctx.fillStyle = p.selected ? accent : "#777d8e";
    ctx.font = 12 / scale + "px Segoe UI";
    ctx.fillText(p.name, p.rect[0], p.rect[1] - 10 / scale);
  }
}

export function renderCanvas(canvas, state, view) {
  const {
    scale: z,
    left,
    top,
    width,
    height,
    tool,
    grid,
    preview,
    plan,
    details,
    tunni,
    look,
    pointer,
    problem,
    dark,
  } = view;
  const ctx = canvas.getContext("2d"),
    s = state.studio;
  const dpr = devicePixelRatio;
  // 別のモニターに移ると、大きさはそのままで倍率だけが変わることがある。
  const pixels = [width, height].map((v) => Math.max(1, Math.round(v * dpr)));
  if (canvas.width !== pixels[0] || canvas.height !== pixels[1])
    [canvas.width, canvas.height] = pixels;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, width, height);
  if (grid && !preview) {
    const step = s.step * z;
    ctx.fillStyle = "#8c93a14a";
    for (let x = left % step; x < width; x += step)
      for (let y = top % step; y < height; y += step) ctx.fillRect(x, y, 1.25, 1.25);
  }
  ctx.translate(left, top);
  ctx.scale(z, z);
  const byId = new Map(state.paths.map((p) => [p.id, p]));
  for (const id of s.order) paint(ctx, byId.get(id), z, preview);
  if (preview) return;
  function stroke(d, ink = accent, size = 1) {
    if (!d) return;
    ctx.strokeStyle = ink;
    ctx.lineWidth = size / z;
    ctx.stroke(new Path2D(d));
  }
  function line(x, y, u, v, c = accent) {
    ctx.beginPath();
    ctx.moveTo(x, y);
    ctx.lineTo(u, v);
    ctx.lineWidth = 1 / z;
    ctx.strokeStyle = c;
    ctx.stroke();
  }
  function dot(x, y, fill = accent, edge = "white", r = 4, square = false) {
    ctx.beginPath();
    if (square) ctx.rect(x - r / z, y - r / z, (2 * r) / z, (2 * r) / z);
    else ctx.arc(x, y, r / z, 0, 2 * Math.PI);
    ctx.fillStyle = fill;
    ctx.fill();
    ctx.lineWidth = 1.3 / z;
    ctx.strokeStyle = edge;
    ctx.stroke();
  }
  const anchor = (x, y, on = false) => dot(x, y, on ? accent : "white", on ? "white" : accent, 4, true);
  const handle = (x, y, [a, b], on = false) => {
    line(a, b, x, y);
    dot(x, y, accent, "white", on ? 5.5 : 4);
  };
  function diamond(x, y, r, fill, edge) {
    ctx.beginPath();
    for (const [u, v] of [
      [0, -r],
      [r, 0],
      [0, r],
      [-r, 0],
    ])
      ctx.lineTo(x + u / z, y + v / z);
    ctx.closePath();
    ctx.fillStyle = fill;
    ctx.fill();
    ctx.lineWidth = 1.6 / z;
    ctx.strokeStyle = edge;
    ctx.stroke();
  }
  function ring(x, y, r, ink, size = 2) {
    ctx.beginPath();
    ctx.arc(x, y, r / z, 0, 2 * Math.PI);
    ctx.lineWidth = size / z;
    ctx.strokeStyle = ink;
    ctx.stroke();
  }
  /** 文字の札。dx と dy は画面上のずれ。 */
  function flag(x, y, text, ink, dx = 0, dy = 0) {
    ctx.save();
    ctx.translate(x + dx / z, y + dy / z);
    ctx.scale(1 / z, 1 / z);
    ctx.font = "12px Segoe UI";
    const w = ctx.measureText(text).width + 14;
    ctx.fillStyle = ink;
    ctx.beginPath();
    ctx.roundRect(0, 0, w, 21, 4);
    ctx.fill();
    ctx.fillStyle = "white";
    ctx.fillText(text, 7, 15);
    ctx.restore();
  }
  /** 選んだ種類を点の形で示す。 */
  function kindMark(x, y, on, kind) {
    const [fill, edge] = on ? [accent, "white"] : ["white", accent];
    if (kind === "Symmetric") diamond(x, y, 6.5, fill, edge);
    else if (kind === "Smooth" || kind === "Auto") {
      dot(x, y, fill, edge, 5);
      if (kind === "Auto") dot(x, y, edge, edge, 1.3);
    } else dot(x, y, fill, edge, kind ? 5 : 4, true);
  }
  function emphasize(d, ink) {
    ctx.fillStyle = ink + "55";
    ctx.fill(new Path2D(d));
    stroke(d, "white", 4.5);
    stroke(d, ink, 2.2);
  }
  for (const d of look.twins ?? []) {
    stroke(d, "#9a4dff44", 7);
    stroke(d, "#9a4dff", 1.75);
  }
  if (tool === "text") {
    stroke(look.text, accent, 1.35);
    const t = s.text.typing;
    if (!t) for (const p of state.paths) if (p.selected && p.text) stroke(p.d, accent, 1.35);
    ctx.fillStyle = accent + "3c";
    for (const corners of t?.selected ?? []) {
      ctx.beginPath();
      for (const p of corners) ctx.lineTo(...p);
      ctx.fill();
    }
    const bar = ([a, b], size) => stroke(`M${a}L${b}`, accent, size);
    // 変換中の文字には下線を引く。
    for (const mark of t?.marked ?? []) bar(mark, 2);
    if (t) bar(t.caret, 1.75);
  } else if (tool === "pen") {
    stroke(state.draft, accent, 2);
    for (const [x, y, u, v, a, b] of state.nodes) {
      if (x === u && y === v) continue;
      handle(u, v, [x, y]);
      handle(a, b, [x, y]);
    }
    state.nodes.forEach(([x, y], i) => anchor(x, y, i === 0 && state.close));
  } else if (tool === "edit") {
    const p = byId.get(s.primary);
    if (p) stroke(p.source || p.d, accent);
    if (state.edges) {
      stroke(state.edges, "white", 5);
      stroke(state.edges, "#f07818", 3);
    }
    if (look.influence) {
      const { range, centers, anchors, outline } = look.influence;
      const sky = "#00a5e0";
      if (range) {
        ctx.setLineDash([6 / z, 4 / z]);
        ctx.fillStyle = sky + "10";
        for (const [x, y] of centers) {
          ring(x, y, range * z, sky + "99", 1.2);
          ctx.fill();
        }
        ctx.setLineDash([]);
      } else stroke(outline, sky + "70", 6);
      for (const [[x, y], w] of anchors) dot(x, y, sky + "66", sky, 6 + 10 * w);
    }
    ctx.setLineDash([5 / z, 4 / z]);
    for (const [a, b] of s.gaps ?? []) line(...a, ...b, "#d97e00");
    ctx.setLineDash([]);
    if (details?.comb) for (const d of details.comb) stroke(d, "#6296ab");
    if (tunni) line(...tunni[1][0], ...tunni[1][1], "#00a87e");
    for (const [x, y] of details?.rounds || []) dot(x, y, "white", orange, 3);
    for (const [[x, y], grade, locked] of details?.joints || []) {
      const conflict = locked && grade !== "Smooth";
      const ink = conflict ? "#d51b50" : GRADES[grade][+dark];
      ring(x, y, locked ? 10 : 8, ink, locked ? 2.8 : 1.8);
      if (locked) flag(x, y, conflict ? "!  G2" : "G2", conflict ? ink : "#007b65", 12, -30);
    }
    for (const [x, y, o, on] of state.handles) if (o) handle(x, y, o, on);
    // 琥珀色は基準のハンドル、ピンクはそれにそろえるハンドル。
    for (const [k, [at, from, angle]] of (look.pair ?? []).entries()) {
      const ink = k ? "#d52f79" : "#d97e00";
      line(...from, ...at, ink);
      dot(...at, ink, "white", 5.5);
      if (k && angle != null && !look.transform)
        flag(...at, angle < 0.05 ? t("平行") : angle.toFixed(1) + "°", ink, 14, -32);
    }
    for (const [x, y, o, on, kind] of state.handles) if (!o) kindMark(x, y, on, kind);
    for (const [k, [name, at, kept]] of (s.problems || []).entries()) {
      const chosen = k === problem;
      const ink = kept ? "#8b91a1" : (PROBLEMS[name] ?? "#d51b50");
      ring(...at, chosen ? 15 : 11, ink, chosen ? 3 : 2);
      if (chosen || !kept) flag(...at, chosen ? k + 1 + "  " + name : String(k + 1), ink, 11, -28);
    }
  } else if (tool === "select" && state.bounds) {
    const [x, y, w, h] = state.bounds;
    ctx.strokeStyle = accent;
    ctx.lineWidth = 1 / z;
    ctx.strokeRect(x, y, w, h);
    if (state.paths.filter((p) => p.selected).length > 1)
      for (const p of state.paths) if (p.selected) stroke(p.d, "#6368ff88");
    for (const [u, v, type] of state.grips) {
      if (type === "Rotate") {
        const dx = u - x - w / 2,
          dy = v - y - h / 2,
          len = Math.hypot(dx, dy) || 1;
        line(u - ((dx / len) * 21) / z, v - ((dy / len) * 21) / z, u, v, "#4147eb88");
      }
      if (type.startsWith("Corner")) anchor(u, v);
      else dot(u, v, type === "Rotate" ? accent : orange, "white", 4.5);
    }
    for (const [a, b] of s.rounding) dot(a, b, "white", orange, 2.6);
    for (const [at, text] of look.kinks ?? []) {
      ring(...at, 10, "#d51b50", 2.2);
      flag(...at, text, "#d51b50", 12, -30);
    }
  } else if (tool === "serif") {
    for (const d of s.edges) stroke(d, accent, 3);
    stroke(s.edge, orange, 3);
    for (const [[x, y], origin] of s.serif) handle(x, y, origin);
  } else if (tool === "width") {
    for (const [d, handles] of s.widths) {
      stroke(d, accent, 2);
      for (const [[x, y], origin] of handles) handle(x, y, origin);
    }
    stroke(s.widthPreview, orange, 2);
  } else if (tool === "build" || tool === "pivot") {
    for (const p of state.paths) if (p.selected && p.kind !== "Frame") stroke(p.d, accent, 1.35);
    const ink = look.erase ? "#e5344d" : accent;
    for (const d of look.regions ?? []) emphasize(d, ink);
    for (const [d, wide] of look.lines ?? []) {
      stroke(d, "white", Math.max(3, wide * z) + 4);
      stroke(d, ink, Math.max(3, wide * z));
    }
  }
  if (tool === "pivot") {
    const same = (a, b) => a && Math.hypot(a[0] - b[0], a[1] - b[1]) < 1e-3;
    const marks = look.arm ? [] : s.pivots.filter((p) => !same(s.center, p));
    for (const [x, y] of marks) dot(x, y, "white", "#ef408c", 5);
    if (s.center) {
      dot(...s.center, "#ef408c", "white", 6);
      ring(...s.center, 10.5, "#ef408c");
    }
  }
  if (look.arm) {
    line(...look.arm[0], ...pointer, "#ef408c");
    flag(...pointer, look.arm[1], "#d52f79", 14, -32);
  }
  if (look.transform) {
    const { text, pivot, axis, arm, parallel } = look.transform;
    const ink = axis === 0 ? "#e0384f" : axis === 1 ? "#3f8f2f" : "#5a6072";
    if (parallel) stroke(parallel, "#ef408c", 3);
    if (arm) line(...pivot, ...pointer, ink);
    else if (axis === 0) line(-left / z, pivot[1], (width - left) / z, pivot[1], ink);
    else if (axis === 1) line(pivot[0], -top / z, pivot[0], (height - top) / z, ink);
    flag(...pointer, text, ink, 16, 14);
  }
  if ((tool === "select" || tool === "edit") && s.axis.length) {
    ctx.setLineDash([7 / z, 5 / z]);
    if (s.axis.length > 1) line(...s.axis[0], ...s.axis[1], "#9a4dff");
    ctx.setLineDash([]);
    for (const [a, b] of s.axis) diamond(a, b, 7, "#9a4dff", "white");
  }
  if (tool === "select" || tool === "edit") {
    for (const [, kind, broken, signs, spans, hue] of s.marks) {
      const ink = broken ? "#d51b50" : HUES[hue];
      for (const [a, b] of spans) line(...a, ...b, ink);
      for (const [x, y] of signs) flag(x, y, kind, ink, -8 - kind.length * 3.3, -11);
    }
  }
  if (plan) {
    ctx.fillStyle = "#9946dd44";
    ctx.fill(new Path2D(plan));
    stroke(plan, "#a647d7", 2);
  }
  for (const [axis, at] of s.guides) {
    const c = "#ea4796";
    if (axis === 0) line(at, -top / z, at, (height - top) / z, c);
    else line(-left / z, at, (width - left) / z, at, c);
  }
  if (state.box) {
    ctx.fillStyle = "#4147eb20";
    ctx.strokeStyle = accent;
    ctx.lineWidth = 1 / z;
    ctx.fillRect(...state.box);
    ctx.strokeRect(...state.box);
  }
  if (look.turn != null) {
    // 回転できる場所では、中心を囲む向きの矢印をポインターの代わりに出す。
    const arc = new Path2D("M-4.5-8Q5.5 0-4.5 8M-4-3-5-8.5.5-9M-4 3-5 8.5.5 9");
    ctx.save();
    ctx.translate(...pointer);
    ctx.scale(1 / z, 1 / z);
    ctx.rotate(look.turn);
    for (const [ink, size] of [
      ["white", 5],
      ["#17191f", 2],
    ]) {
      ctx.strokeStyle = ink;
      ctx.lineWidth = size;
      ctx.stroke(arc);
    }
    ctx.restore();
  }
}
