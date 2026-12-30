// ダウンロードした感想を見るページを作る。file: で開くので、感想は HTML に埋め込む。

// 感想は誰でも送れる。どの値も、必ずここを通してから HTML に入れる。
const escape = (value) => String(value).replace(/[&<>"']/g, (c) => `&#${c.charCodeAt()};`);
const time = (received) =>
  new Date(received).toLocaleString("ja-JP", { dateStyle: "medium", timeStyle: "short" });

function item({ id, received, comment, title, scene, screenshot }) {
  const place = title ?? scene;
  return `<li><a href="#${escape(id)}">
<span class="comment">${escape(comment)}</span>
<small>${escape(time(received))}${place ? " · " + escape(place) : ""}${screenshot ? "" : " · 画像なし"}</small>
</a></li>`;
}

function detail({ id, received, comment, title, scene, tool, viewport, browser, screenshot }) {
  const file = escape(`${id}/screenshot.png`);
  const [width, height, ratio] = viewport ?? [];
  const facts = [
    ["Received", time(received)],
    ["Scene", [title, scene].filter(Boolean).join(" / ")],
    ["Tool", tool],
    ["Viewport", viewport && `${width} × ${height}（${ratio}x）`],
    ["Browser", browser],
    ["ID", id],
  ].filter(([, value]) => value);
  return `<article id="${escape(id)}">
<p class="comment">${escape(comment)}</p>
${
  screenshot
    ? `<a class="shot" href="${file}" target="_blank" title="原寸で開く"><img src="${file}" loading="lazy" alt="画像を表示できません"></a>`
    : '<p class="none">画像は付いていません。</p>'
}
<dl>${facts.map(([name, value]) => `<dt>${name}</dt><dd>${escape(value)}</dd>`).join("")}</dl>
</article>`;
}

/** records は feedback.json の内容の配列、place は感想を取り出した場所の名前。 */
export function page(records, place) {
  const sorted = records.toSorted((a, b) => (a.received < b.received ? 1 : -1));
  return `<!doctype html>
<html lang="ja">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width">
<title>K-SG Feedback（${escape(place)}）</title>
<style>
:root {
  color-scheme: light dark;
  --bg: light-dark(white, #22242c);
  --ink: light-dark(#1b1c25, #f5f6fb);
  --muted: light-dark(#63697b, #bdc2d2);
  --line: light-dark(#e1e3ea, #393c47);
  --panel: light-dark(#f3f4f7, #30323c);
  --active: light-dark(#e9eaff, #373969);
  --accent: light-dark(#4147eb, #b1b6ff);
}
* { box-sizing: border-box; }
body {
  margin: 0;
  height: 100dvh;
  display: grid;
  grid-template: auto minmax(0, 1fr) / 300px minmax(0, 1fr);
  background: var(--bg);
  color: var(--ink);
  font: 14px/1.6 "Segoe UI", "Yu Gothic UI", sans-serif;
}
header {
  grid-column: 1 / -1;
  display: flex;
  align-items: baseline;
  gap: 12px;
  padding: 12px 20px;
  border-bottom: 1px solid var(--line);
}
h1 { margin: 0; font-size: 16px; }
header span, small, dt, .none { color: var(--muted); }
nav { overflow-y: auto; border-right: 1px solid var(--line); }
ul { margin: 0; padding: 8px; list-style: none; }
li a {
  display: block;
  padding: 8px 12px;
  border-radius: 5px;
  color: inherit;
  text-decoration: none;
}
li a:hover { background: var(--panel); }
li a[aria-current="true"] { background: var(--active); }
a:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
li .comment {
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  overflow: hidden;
}
.comment, dd { overflow-wrap: anywhere; }
small { display: block; font-size: 12px; }
main { overflow-y: auto; }
article { display: none; padding: 20px 24px 32px; }
article:target { display: block; }
article .comment { margin: 0 0 16px; max-width: 48em; font-size: 16px; white-space: pre-wrap; }
.shot { display: block; width: fit-content; max-width: 100%; color: var(--muted); }
.shot img { display: block; max-width: 100%; border: 1px solid var(--line); }
dl { display: grid; grid-template-columns: max-content minmax(0, 1fr); gap: 4px 16px; margin: 20px 0 0; font-size: 13px; }
dd { margin: 0; }
.empty { grid-column: 1 / -1; padding: 24px 20px; }
@media (max-width: 700px) {
  body { grid-template: auto minmax(0, 2fr) minmax(0, 3fr) / minmax(0, 1fr); }
  nav { border-right: 0; border-bottom: 1px solid var(--line); }
}
</style>
<header><h1>Feedback</h1><span>${escape(place)} · ${sorted.length}件</span></header>
${
  sorted.length
    ? `<nav aria-label="Feedback"><ul>
${sorted.map(item).join("\n")}
</ul></nav>
<main>
${sorted.map(detail).join("\n")}
</main>`
    : '<p class="empty">感想はまだありません。</p>'
}
<script>
const links = [...document.querySelectorAll("nav a")];
const current = () => links.findIndex((a) => a.hash === location.hash);
function mark() {
  // 削除した感想の番号が URL に残っていても、空の画面にしない。
  if (links.length && current() < 0) return location.replace(links[0].hash);
  links.forEach((a, i) => a.setAttribute("aria-current", i === current()));
  links[current()]?.focus();
}
addEventListener("hashchange", mark);
mark();
// 読み込み直後は一覧にフォーカスがないことがあるので、ページ全体で受け取る。
addEventListener("keydown", (e) => {
  const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
  if (!step) return;
  e.preventDefault();
  const next = links[current() + step];
  if (next) location.replace(next.hash);
});
</script>
</html>
`;
}
