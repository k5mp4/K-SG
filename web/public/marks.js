// 送信する画像を拡大して見て、手書き、円、矢印で印を付ける。印は画像の画素の座標で持つ。
const RED = "#e0202c";
const FARTHEST = 8;

function path(ctx, { tool, points, unit }) {
  const [a, b] = [points[0], points.at(-1)];
  ctx.beginPath();
  if (tool === "circle") {
    const [rx, ry] = [Math.abs(b[0] - a[0]) / 2, Math.abs(b[1] - a[1]) / 2];
    ctx.ellipse((a[0] + b[0]) / 2, (a[1] + b[1]) / 2, rx, ry, 0, 0, 2 * Math.PI);
  } else if (tool === "arrow") {
    const angle = Math.atan2(b[1] - a[1], b[0] - a[0]);
    const head = Math.min(15 * unit, Math.hypot(b[0] - a[0], b[1] - a[1]) * 0.6);
    const wing = (turn) => [
      b[0] - head * Math.cos(angle + turn),
      b[1] - head * Math.sin(angle + turn),
    ];
    ctx.moveTo(...a);
    ctx.lineTo(...b);
    ctx.moveTo(...wing(0.5));
    ctx.lineTo(...b);
    ctx.lineTo(...wing(-0.5));
  } else {
    ctx.moveTo(...a);
    // 点と点の中間を通る曲線にして、手書きの角を丸める。
    for (let k = 1; k < points.length - 1; k++) {
      const [p, q] = [points[k], points[k + 1]];
      ctx.quadraticCurveTo(...p, (p[0] + q[0]) / 2, (p[1] + q[1]) / 2);
    }
    ctx.lineTo(...b);
  }
}
function paint(ctx, image, marks) {
  ctx.drawImage(image, 0, 0);
  ctx.lineCap = ctx.lineJoin = "round";
  for (const mark of marks) {
    path(ctx, mark);
    // どの色の図形の上でも見えるように、白で縁取る。
    for (const [color, width] of [
      ["white", 6],
      [RED, 3],
    ]) {
      ctx.strokeStyle = color;
      ctx.lineWidth = width * mark.unit;
      ctx.stroke();
    }
  }
}
/**
 * 画像を canvas に描き、ドラッグで印を付けられるようにする。
 * canvas の親は動かない窓で、拡大した画像のはみ出しを隠す。buttons は data-mark を持つボタンの親。
 */
export function marker(canvas, buttons) {
  const ctx = canvas.getContext("2d");
  const frame = canvas.parentElement;
  const touches = new Map();
  let image,
    tool = "draw",
    marks = [],
    past = [],
    drawing = null,
    pan = null,
    pinch = null,
    space = false,
    view = { zoom: 1, x: 0, y: 0 };

  function draw() {
    paint(ctx, image, drawing ? [...marks, drawing] : marks);
    refresh();
  }
  function refresh() {
    const hand = space || tool === "hand";
    canvas.style.cursor = pan ? "grabbing" : hand ? "grab" : "";
    for (const b of buttons.querySelectorAll("[data-mark]")) {
      const op = b.dataset.mark;
      if (op === "undo") b.disabled = !past.length;
      else if (op === "clear") b.disabled = !marks.length;
      else if (op === "out" || op === "fit") b.disabled = view.zoom === 1;
      else if (op === "in") b.disabled = view.zoom === FARTHEST;
      else b.setAttribute("aria-pressed", op === tool);
      if (op === "fit") b.textContent = Math.round(view.zoom * 100) + "%";
    }
  }
  /** 画像の端が窓の内側に入らない範囲で動かす。 */
  function look(zoom, x, y, smooth) {
    const { width, height } = frame.getBoundingClientRect();
    zoom = Math.max(1, Math.min(FARTHEST, zoom));
    const keep = (v, size) => Math.min(0, Math.max(size * (1 - zoom), v));
    view = { zoom, x: keep(x, width), y: keep(y, height) };
    canvas.style.transition = smooth ? "transform .13s ease-out" : "none";
    canvas.style.transform = `translate(${view.x}px,${view.y}px) scale(${zoom})`;
    refresh();
  }
  const inside = (x, y) => {
    const box = frame.getBoundingClientRect();
    return [x - box.x, y - box.y];
  };
  /** 窓の中の点 at にある画像の位置を保って拡大する。 */
  function zoomBy(factor, at) {
    if (drawing || pan || pinch) return;
    const { width, height } = frame.getBoundingClientRect();
    const [x, y] = at ?? [width / 2, height / 2];
    const zoom = Math.max(1, Math.min(FARTHEST, view.zoom * factor));
    const k = zoom / view.zoom;
    look(zoom, x - (x - view.x) * k, y - (y - view.y) * k, true);
  }
  function change(next) {
    past.push(marks);
    marks = next;
  }
  function undo() {
    if (drawing || !past.length) return;
    marks = past.pop();
    draw();
  }
  const unit = () => canvas.width / canvas.getBoundingClientRect().width;
  const whole = () => canvas.width / frame.getBoundingClientRect().width;
  function at(e) {
    const box = canvas.getBoundingClientRect();
    return [(e.clientX - box.x) * unit(), (e.clientY - box.y) * unit()];
  }
  /** 描いている途中の印を捨てる。捨てたら true。 */
  function cancel() {
    if (!drawing) return false;
    drawing = null;
    draw();
    return true;
  }
  function spread() {
    const [a, b] = [...touches.values()];
    return [
      Math.max(1, Math.hypot(a[0] - b[0], a[1] - b[1])),
      inside((a[0] + b[0]) / 2, (a[1] + b[1]) / 2),
    ];
  }
  // 中ボタンのドラッグで、ブラウザの自動スクロールを始めない。
  canvas.onmousedown = (e) => {
    if (e.button === 1) e.preventDefault();
  };
  canvas.onpointerdown = (e) => {
    if (e.pointerType === "touch") {
      touches.set(e.pointerId, [e.clientX, e.clientY]);
      canvas.setPointerCapture(e.pointerId);
      if (touches.size === 2) {
        cancel();
        pan = null;
        const [far, [x, y]] = spread();
        // 2本の指の中央にある画像の位置。
        pinch = { far, zoom: view.zoom, x: (x - view.x) / view.zoom, y: (y - view.y) / view.zoom };
      }
      if (pinch) return;
    }
    if (drawing || pan || e.button > 1) return;
    canvas.setPointerCapture(e.pointerId);
    if (e.button === 1 || space || tool === "hand") {
      e.preventDefault();
      canvas.focus({ preventScroll: true });
      pan = { pointer: e.pointerId, x: e.clientX - view.x, y: e.clientY - view.y };
      return refresh();
    }
    // 拡大中は細い線で描く。細すぎて全体で見えなくならないように、太さに下限を付ける。
    drawing = { tool, unit: Math.max(unit(), whole() / 4), points: [at(e)], pointer: e.pointerId };
    draw();
  };
  canvas.onpointermove = (e) => {
    if (touches.has(e.pointerId)) touches.set(e.pointerId, [e.clientX, e.clientY]);
    if (pinch && touches.size === 2) {
      const [far, [x, y]] = spread();
      const zoom = Math.max(1, Math.min(FARTHEST, (pinch.zoom * far) / pinch.far));
      return look(zoom, x - pinch.x * zoom, y - pinch.y * zoom);
    }
    if (e.pointerId === pan?.pointer) return look(view.zoom, e.clientX - pan.x, e.clientY - pan.y);
    if (e.pointerId !== drawing?.pointer) return;
    const events = e.getCoalescedEvents?.() ?? [];
    drawing.points.push(...(events.length ? events : [e]).map(at));
    draw();
  };
  function release(e) {
    touches.delete(e.pointerId);
    // 指を1本ずつ離す間に、残った指で描き始めない。
    if (!touches.size) pinch = null;
    if (e.pointerId === pan?.pointer) {
      pan = null;
      refresh();
    }
  }
  canvas.onpointerup = (e) => {
    release(e);
    if (e.pointerId !== drawing?.pointer) return;
    const mark = drawing;
    mark.points.push(at(e));
    drawing = null;
    const [a, b] = [mark.points[0], mark.points.at(-1)];
    // クリックだけでは円と矢印の大きさが決まらない。
    if (mark.tool === "draw" || Math.hypot(b[0] - a[0], b[1] - a[1]) > 6 * mark.unit)
      change([...marks, mark]);
    draw();
  };
  canvas.onpointercancel = canvas.onlostpointercapture = (e) => {
    release(e);
    if (e.pointerId === drawing?.pointer) cancel();
  };
  canvas.addEventListener(
    "wheel",
    (e) => {
      e.preventDefault();
      const lines = e.deltaMode === 1 ? 33 : e.deltaMode === 2 ? 300 : 1;
      // トラックパッドのピンチは Ctrl 付きの小さな値で届く。
      const speed = e.ctrlKey ? 0.01 : 0.002;
      const amount = Math.max(-150, Math.min(150, e.deltaY * lines));
      zoomBy(Math.exp(-amount * speed), inside(e.clientX, e.clientY));
    },
    { passive: false },
  );
  function act(op) {
    if (drawing) return;
    if (op === "undo") return undo();
    if (op === "in") return zoomBy(1.5);
    if (op === "out") return zoomBy(1 / 1.5);
    if (op === "fit") return zoomBy(0);
    if (op === "clear") change([]);
    else tool = op;
    draw();
  }
  buttons.onclick = (e) => {
    const op = e.target.closest("[data-mark]")?.dataset.mark;
    if (op) act(op);
  };
  return {
    open(next) {
      image = next;
      canvas.width = image.width;
      canvas.height = image.height;
      frame.style.setProperty("--ratio", image.width / image.height);
      [marks, past, drawing, pan, pinch, space] = [[], [], null, null, null, false];
      touches.clear();
      view = { zoom: 1, x: 0, y: 0 };
      canvas.style.transition = canvas.style.transform = "none";
      if (tool === "hand") tool = "draw";
      draw();
    },
    cancel,
    /** 入力欄の外で押したキー。使ったら true。 */
    key(e) {
      const key = e.key.toLowerCase();
      if (key === " " && e.target === canvas) {
        space = e.type === "keydown";
        refresh();
        return true;
      }
      if (e.type !== "keydown" || e.altKey) return false;
      const command = e.ctrlKey || e.metaKey;
      const op = command
        ? key === "z" && !e.shiftKey && "undo"
        : { "+": "in", "=": "in", "-": "out", 0: "fit" }[key];
      if (op) act(op);
      return !!op;
    },
    /**
     * 印を重ねた1枚の canvas。普段は share 倍に縮めて容量を抑え、
     * 拡大して印を付けたときは、細部が見えるように元の大きさのまま返す。
     */
    result(share, limit = 1) {
      const fine = marks.some((mark) => mark.unit < whole() * 0.7);
      const scale = (fine ? 1 : share) * limit;
      const out = document.createElement("canvas");
      out.width = Math.round(canvas.width * scale);
      out.height = Math.round(canvas.height * scale);
      const page = out.getContext("2d");
      page.imageSmoothingQuality = "high";
      page.scale(scale, scale);
      paint(page, image, marks);
      return out;
    },
  };
}
