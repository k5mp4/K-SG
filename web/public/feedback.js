// 感想と画面の画像をサーバーに送る。画像は送る前に必ず見せ、外すこともできる。
import { t } from "./lang.js";
import { marker } from "./marks.js";

const $ = (id) => document.getElementById(id);
const FAR = 1600;
// サーバーが受け取る画像の上限（990,000バイト）より少し小さくする。
const HEAVY = 950_000;

const loaded = (src) =>
  new Promise((done, fail) => {
    const image = new Image();
    image.onload = () => done(image);
    image.onerror = () => fail(Error("画像にできませんでした"));
    image.src = src;
  });
function sheet(width, height, scale) {
  const out = document.createElement("canvas");
  out.width = Math.round(width * scale);
  out.height = Math.round(height * scale);
  const ctx = out.getContext("2d");
  ctx.fillStyle = getComputedStyle(document.body).backgroundColor;
  ctx.fillRect(0, 0, out.width, out.height);
  return [out, ctx];
}
const png = (canvas) =>
  new Promise((done, fail) =>
    canvas.toBlob((blob) => (blob ? done(blob) : fail(Error("画像にできませんでした"))), "image/png"),
  );
/** 画面の写し、写した範囲、送るときの縮小率。拡大して見られるように、送るときより細かく作る。画面共有の許可を求めずに済むよう、ページの要素から組み立てる。 */
async function picture() {
  const css = (await (await fetch("./style.css")).text()).replaceAll(":root", "html");
  const body = document.body.cloneNode(true);
  // 入力値とスクロール位置は要素の複製に含まれない。
  const pairs = (selector) => {
    const copies = body.querySelectorAll(selector);
    return [...document.body.querySelectorAll(selector)].map((node, k) => [node, copies[k]]);
  };
  for (const [node, copy] of pairs("input")) copy.setAttribute("value", node.value);
  for (const [node, copy] of pairs("select"))
    [...copy.options].forEach((o, k) => o.toggleAttribute("selected", k === node.selectedIndex));
  for (const [node, copy] of pairs("aside, aside *, #panels *"))
    if (node.scrollTop)
      for (const child of copy.children) child.style.translate = `0 ${-node.scrollTop}px`;
  const image = document.createElement("img");
  image.src = document.querySelector("canvas").toDataURL();
  image.style.cssText = "position:absolute;inset:0;width:100%;height:100%";
  body.querySelector("canvas").replaceWith(image);
  body.querySelectorAll("script, dialog:not([open])").forEach((node) => node.remove());
  const style = document.createElement("style");
  style.textContent = css + "dialog[open]{position:fixed;inset:0;margin:auto;height:max-content}";
  body.prepend(style);
  const [w, h] = [innerWidth, innerHeight];
  const page =
    `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}"><foreignObject width="100%" height="100%">` +
    `<html xmlns="http://www.w3.org/1999/xhtml" class="${document.documentElement.className}">` +
    new XMLSerializer().serializeToString(body) +
    "</html></foreignObject></svg>";
  const plain = Math.min(devicePixelRatio, FAR / w);
  const scale = Math.max(plain, Math.min(2, 2880 / w));
  const [out, ctx] = sheet(w, h, scale);
  ctx.drawImage(
    await loaded("data:image/svg+xml;charset=utf-8," + encodeURIComponent(page)),
    0,
    0,
    out.width,
    out.height,
  );
  return [out, new DOMRect(0, 0, w, h), plain / scale];
}
/** 画面を写せないブラウザでは、キャンバスだけを写す。 */
function canvasOnly() {
  const canvas = document.querySelector("canvas");
  const [out, ctx] = sheet(canvas.width, canvas.height, Math.min(1, FAR / canvas.width));
  ctx.drawImage(canvas, 0, 0, out.width, out.height);
  return [out, canvas.getBoundingClientRect(), 1];
}
/** 印を付けた画像。大きすぎるときは、受け取れる大きさまで縮める。 */
async function marked(share) {
  for (let limit = 1; ; limit *= 0.75) {
    const blob = await png(marks.result(share, limit));
    if (blob.size <= HEAVY || limit < 0.3) return blob;
  }
}
const still = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
let flight = null;
/** 画面全体の画像が、入力欄の画像の位置まで縮む動き。閉じるときは逆に再生する。 */
function fly(dialog, image, from) {
  const to = $("shot").getBoundingClientRect();
  const picture = document.createElement("canvas");
  [picture.width, picture.height] = [image.width, image.height];
  picture.getContext("2d").drawImage(image, 0, 0);
  picture.className = "taken";
  picture.style.cssText = `left:${to.x}px;top:${to.y}px;width:${to.width}px;height:${to.height}px`;
  // 拡大しているときは、見えている部分だけを切り出したところから広げる。
  const seen = $("frame").getBoundingClientRect();
  const cut = [seen.y - to.y, to.right - seen.right, to.bottom - seen.bottom, seen.x - to.x];
  const zoomed = to.width > seen.width + 1;
  const clip = (sides) => (zoomed ? { clipPath: `inset(${sides.map((v) => v + "px").join(" ")})` } : {});
  Object.assign(picture.style, clip(cut));
  const rest = [...dialog.children];
  dialog.append(picture);
  const full = `translate(${from.x - to.x}px,${from.y - to.y}px) scale(${from.width / to.width},${from.height / to.height})`;
  const late = { duration: 260, delay: 460, fill: "backwards", easing: "ease-out" };
  const moves = [
    picture.animate(
      [
        { transform: full, ...clip([0, 0, 0, 0]), offset: 0 },
        {
          transform: full,
          ...clip([0, 0, 0, 0]),
          offset: HOLD / 760,
          easing: "cubic-bezier(.45,0,.1,1)",
        },
        { transform: "none", ...clip(cut), offset: 1 },
      ],
      { duration: 760 },
    ),
    dialog.animate([{ backgroundColor: "transparent", borderColor: "transparent" }, {}], late),
    dialog.animate([{ opacity: 0 }, {}], { ...late, pseudoElement: "::backdrop" }),
    ...rest.map((node) => node.animate([{ opacity: 0 }, {}], late)),
  ];
  return {
    picture,
    moves,
    leaving: false,
    clear() {
      for (const move of moves) move.cancel();
      dialog.querySelectorAll(":scope > .taken").forEach((node) => node.remove());
      flight = null;
    },
  };
}
// 縮み始める前に、画面が光る間だけ止めておく時間。
const HOLD = 180;
async function arrive(dialog, shot, from) {
  flight?.clear();
  if (still()) return;
  dialog.scrollTop = 0;
  const mine = (flight = fly(dialog, shot, from));
  const flash = document.createElement("i");
  flash.className = "taken";
  dialog.append(flash);
  flash.animate([{ opacity: 0.85 }, { opacity: 0 }], { duration: 280, fill: "forwards" });
  await Promise.allSettled(mine.moves.map((move) => move.finished));
  if (flight === mine && !mine.leaving) mine.clear();
}
/** 入力欄を閉じ、画像を元の画面の大きさまで広げながら消す。開く途中なら、その位置から戻す。 */
async function leave(dialog, from) {
  if (flight?.leaving) return;
  if (still()) return dialog.close();
  const mine = (flight ??= fly(dialog, $("shot"), from));
  mine.leaving = true;
  // 戻るときは、開くときより少し速くする。
  const speed = 1.3;
  for (const move of mine.moves) {
    move.reverse();
    move.updatePlaybackRate(-speed);
  }
  const left = Math.max(1, (mine.moves[0].currentTime - HOLD) / speed);
  // 広がった画像は下の画面と重なるので、最後に薄くすると継ぎ目が見えない。
  const fade = Math.min(120, left);
  const last = mine.picture.animate([{ opacity: 1 }, { opacity: 0 }], {
    duration: fade,
    delay: left - fade,
    fill: "forwards",
  });
  await last.finished.catch(() => {});
  if (flight !== mine) return;
  dialog.close();
  mine.clear();
}

const marks = marker($("shot"), $("marks"));
let opening = false;
/** context() は送る時点の場面とツールを返す。sent() は送信後に呼ぶ。 */
export async function openFeedback(context, sent) {
  const dialog = $("feedback");
  if (opening || dialog.open) return;
  opening = true;
  const [shot, from, share] = await picture().catch(canvasOnly);
  opening = false;
  const about = context();
  const [text, attach, status, send] = ["comment", "attach", "sendStatus", "send"].map($);
  $("about").textContent = about.title ? `${about.scene}　${t(about.title)}` : about.scene;
  marks.open(shot);
  attach.checked = true;
  status.textContent = "";
  $("feedbackForm").hidden = false;
  $("receipt").hidden = true;
  const ready = () => (send.disabled = !text.value.trim());
  text.oninput = ready;
  ready();
  let sending = false;
  const cancel = () => {
    if (sending) return;
    if ($("feedbackForm").hidden) dialog.close();
    else leave(dialog, from);
  };
  // Android の戻る操作など、キーを使わずに閉じる場合。
  dialog.oncancel = (e) => {
    e.preventDefault();
    cancel();
  };
  dialog.onkeydown = (e) => {
    if (e.key === "Escape" && !e.isComposing) {
      // 描いている途中の Escape は印だけを取り消し、入力欄は閉じない。
      e.preventDefault();
      return marks.cancel() || cancel();
    }
    if (e.target !== text && attach.checked && marks.key(e)) e.preventDefault();
  };
  dialog.onkeyup = (e) => {
    if (e.target !== text) marks.key(e);
  };
  $("cancelSend").onclick = cancel;
  $("feedbackForm").onsubmit = async (e) => {
    e.preventDefault();
    if (sending || !text.value.trim()) return;
    sending = send.disabled = true;
    status.textContent = t("送信しています…");
    try {
      const body = new FormData();
      body.set(
        "about",
        JSON.stringify({
          comment: text.value.trim(),
          ...about,
          viewport: [innerWidth, innerHeight, devicePixelRatio],
          browser: navigator.userAgent,
        }),
      );
      if (attach.checked) body.set("screenshot", await marked(share));
      const response = await fetch("./feedback", {
        method: "POST",
        body,
        signal: AbortSignal.timeout(30000),
      });
      if (response.status === 429)
        throw Error("続けて送れる回数を超えました。1分ほど待ってから Send を押してください。");
      if (response.status === 413)
        throw Error("画像が大きすぎます。Screenshot を外して Send を押してください。");
      if (response.status === 507)
        throw Error("保存できる件数の上限に達したため、今は感想を受け取れません。");
      if (!response.ok) throw Error();
      const { id } = await response.json();
      text.value = "";
      $("receiptId").textContent = id;
      $("feedbackForm").hidden = true;
      $("receipt").hidden = false;
      $("receipt").querySelector("button").focus();
      sent();
    } catch (error) {
      const known = error.constructor === Error && error.message;
      status.textContent = t(
        known || "送信できませんでした。入力した内容は残っています。もう一度 Send を押してください。",
      );
    }
    sending = false;
    ready();
  };
  dialog.showModal();
  arrive(dialog, shot, from);
  // 狭い画面では、キーボードが画像を隠さないように入力欄を選ばない。
  if (innerWidth > 750) text.focus();
}
