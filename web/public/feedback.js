// 感想と画面の画像をサーバーに送る。画像は送る前に必ず見せ、外すこともできる。
import { t } from "./lang.js";
import { marker } from "./marks.js";

const $ = (id) => document.getElementById(id);
const FAR = 1600;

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
/** 画面の写しと、写した範囲。画面共有の許可を求めずに済むよう、ページの要素から組み立てる。 */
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
  for (const [node, copy] of pairs("aside, aside *"))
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
  const [out, ctx] = sheet(w, h, Math.min(devicePixelRatio, FAR / w));
  ctx.drawImage(
    await loaded("data:image/svg+xml;charset=utf-8," + encodeURIComponent(page)),
    0,
    0,
    out.width,
    out.height,
  );
  return [out, new DOMRect(0, 0, w, h)];
}
/** 画面を写せないブラウザでは、キャンバスだけを写す。 */
function canvasOnly() {
  const canvas = document.querySelector("canvas");
  const [out, ctx] = sheet(canvas.width, canvas.height, Math.min(1, FAR / canvas.width));
  ctx.drawImage(canvas, 0, 0, out.width, out.height);
  return [out, canvas.getBoundingClientRect()];
}
/** 撮った画像が、画面全体から入力欄の画像の位置まで縮むように見せる。 */
async function arrive(dialog, shot, from) {
  dialog.querySelectorAll(":scope > .taken").forEach((node) => node.remove());
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  dialog.scrollTop = 0;
  const to = $("shot").getBoundingClientRect();
  const picture = document.createElement("canvas");
  [picture.width, picture.height] = [shot.width, shot.height];
  picture.getContext("2d").drawImage(shot, 0, 0);
  const flash = document.createElement("i");
  const place = (node, { x, y, width, height }) => {
    node.className = "taken";
    node.style.cssText = `left:${x}px;top:${y}px;width:${width}px;height:${height}px`;
  };
  place(picture, to);
  place(flash, new DOMRect(0, 0, innerWidth, innerHeight));
  const rest = [...dialog.children];
  dialog.append(picture, flash);
  const full = `translate(${from.x - to.x}px,${from.y - to.y}px) scale(${from.width / to.width},${from.height / to.height})`;
  const late = { duration: 260, delay: 460, fill: "backwards", easing: "ease-out" };
  const moves = [
    picture.animate(
      [
        { transform: full, offset: 0 },
        { transform: full, offset: 0.24, easing: "cubic-bezier(.45,0,.1,1)" },
        { transform: "none", offset: 1 },
      ],
      { duration: 760 },
    ),
    flash.animate([{ opacity: 0.85 }, { opacity: 0 }], { duration: 280, fill: "forwards" }),
    dialog.animate([{ backgroundColor: "transparent", borderColor: "transparent" }, {}], late),
    dialog.animate([{ opacity: 0 }, {}], { ...late, pseudoElement: "::backdrop" }),
    ...rest.map((node) => node.animate([{ opacity: 0 }, {}], late)),
  ];
  await Promise.allSettled(moves.map((move) => move.finished));
  picture.remove();
  flash.remove();
}

const marks = marker($("shot"), $("marks"));
let opening = false;
/** context() は送る時点の場面とツールを返す。sent() は送信後に呼ぶ。 */
export async function openFeedback(context, sent) {
  const dialog = $("feedback");
  if (opening || dialog.open) return;
  opening = true;
  const [shot, from] = await picture().catch(canvasOnly);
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
  dialog.oncancel = (e) => {
    if (sending) e.preventDefault();
  };
  dialog.onkeydown = (e) => {
    // 描いている途中の Escape は印だけを取り消し、入力欄は閉じない。
    if (e.key === "Escape" && marks.cancel()) return e.preventDefault();
    const undo = (e.ctrlKey || e.metaKey) && !e.shiftKey && e.key.toLowerCase() === "z";
    if (!undo || e.target === text) return;
    e.preventDefault();
    if (attach.checked) marks.undo();
  };
  $("cancelSend").onclick = () => sending || dialog.close();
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
      if (attach.checked) body.set("screenshot", await png($("shot")));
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
