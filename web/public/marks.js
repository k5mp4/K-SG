// 送信する画像に、手書き、円、矢印で印を付ける。印は画像の画素の座標で持つ。
const RED = "#e0202c";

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
/** 画像を canvas に描き、ドラッグで印を付けられるようにする。buttons は data-mark を持つボタンの親。 */
export function marker(canvas, buttons) {
  const ctx = canvas.getContext("2d");
  let image,
    tool = "draw",
    marks = [],
    past = [],
    drawing = null;

  function draw() {
    ctx.drawImage(image, 0, 0);
    ctx.lineCap = ctx.lineJoin = "round";
    for (const mark of drawing ? [...marks, drawing] : marks) {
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
    for (const b of buttons.querySelectorAll("[data-mark]")) {
      const op = b.dataset.mark;
      if (op === "undo") b.disabled = !past.length;
      else if (op === "clear") b.disabled = !marks.length;
      else b.setAttribute("aria-pressed", op === tool);
    }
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
  canvas.onpointerdown = (e) => {
    if (drawing || e.button) return;
    canvas.setPointerCapture(e.pointerId);
    drawing = { tool, unit: unit(), points: [at(e)], pointer: e.pointerId };
    draw();
  };
  canvas.onpointermove = (e) => {
    if (e.pointerId !== drawing?.pointer) return;
    const events = e.getCoalescedEvents?.() ?? [];
    drawing.points.push(...(events.length ? events : [e]).map(at));
    draw();
  };
  canvas.onpointerup = (e) => {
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
  canvas.onpointercancel = canvas.onlostpointercapture = cancel;
  buttons.onclick = (e) => {
    const op = e.target.closest("[data-mark]")?.dataset.mark;
    if (!op || drawing) return;
    if (op === "undo") return undo();
    if (op === "clear") change([]);
    else tool = op;
    draw();
  };
  return {
    open(next) {
      image = next;
      canvas.width = image.width;
      canvas.height = image.height;
      [marks, past, drawing] = [[], [], null];
      draw();
    },
    undo,
    cancel,
  };
}
