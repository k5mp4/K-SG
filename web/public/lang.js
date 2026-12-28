// 表示する言語。画面の文は日本語で書き、英語のときだけ en.js の訳に置き換える。
const JAPANESE = /[\u3001-\u30ff\u4e00-\u9fff]/;
const ATTRIBUTES = ["title", "placeholder", "aria-label", "alt"];
const KEY = "k-sg-language";

/** 保存できない設定のブラウザでも動くようにする。 */
export const memory = {
  get(key) {
    try {
      return localStorage.getItem(key);
    } catch {
      return null;
    }
  },
  set(key, value) {
    try {
      localStorage.setItem(key, value);
    } catch {}
  },
};

/** 訳の表から、日本語を英語にする関数を作る。{} を含む文は、値の部分をそのまま移す。 */
export function translator(words) {
  const patterns = Object.entries(words)
    .filter(([ja]) => /\{\w*\}/.test(ja))
    .map(([ja, en]) => {
      const parts = ja.split(/\{\w*\}/).map((s) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
      return [new RegExp(`^${parts.join("(.+?)")}$`), en];
    });
  return (text) => {
    if (words[text] !== undefined) return words[text];
    for (const [pattern, en] of patterns) {
      const found = pattern.exec(text);
      let k = 0;
      if (found) return en.replace(/\{\w*\}/g, () => found[++k]);
    }
    return text;
  };
}

let translate = null;
export const t = (text) => (translate && text ? translate(text) : text);
export const english = () => translate !== null;

// index.html に書いてある日本語。切り替えて戻せるように、元の文を覚えておく。
const fixed = [];
function collect() {
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode())
    if (JAPANESE.test(node.data)) {
      const [, before, text, after] = node.data.match(/^(\s*)([^]*?)(\s*)$/);
      const ja = text.replace(/\s+/g, " ");
      fixed.push(() => (node.data = before + t(ja) + after));
    }
  for (const name of ATTRIBUTES)
    for (const node of document.querySelectorAll(`[${name}]`)) {
      const ja = node.getAttribute(name);
      if (JAPANESE.test(ja)) fixed.push(() => node.setAttribute(name, t(ja)));
    }
}
async function apply(language) {
  const words = language === "en" && (await import("./en.js").catch(() => null));
  translate = words ? translator(words.default) : null;
  document.documentElement.lang = words ? "en" : "ja";
  for (const update of fixed) update();
  for (const b of document.querySelectorAll("[data-language]")) {
    b.textContent = english() ? "日本語" : "English";
    b.title = english() ? "日本語に切り替える" : "Switch to English";
  }
}
/** もう一方の言語に切り替える。次に開いたときも同じ言語にする。 */
export async function switchLanguage() {
  const next = english() ? "ja" : "en";
  await apply(next);
  memory.set(KEY, next);
  const url = new URL(location);
  url.searchParams.delete("lang");
  history.replaceState(null, "", url);
}
/** URL の ?lang=、前に選んだ言語、ブラウザの設定の順に決める。 */
export async function chooseLanguage() {
  collect();
  const asked = [new URLSearchParams(location.search).get("lang"), memory.get(KEY)];
  const known = asked.find((s) => s === "ja" || s === "en");
  await apply(known ?? (navigator.language.startsWith("ja") ? "ja" : "en"));
}
