// 初めて開いた人に、Tutorial と Demo があることを知らせる。
import { memory } from "./lang.js";
const $ = (id) => document.getElementById(id);
const KEY = "k-sg-guide";

/** Tutorial を一度でも開いたら、次からは案内しない。 */
export const started = () => memory.set(KEY, "started");

/** 初回は中央の案内を開く。閉じた人には、Tutorial を開くまで起動のたびにカードを光らせる。 */
export function welcome({ start, tell }) {
  const seen = memory.get(KEY);
  if (seen === "started") return;
  const point = () => {
    const card = $("review");
    card.classList.add("nudge");
    card.addEventListener("animationend", () => card.classList.remove("nudge"), { once: true });
    tell("Tutorial のカードから、操作の手本をいつでも見られます。");
  };
  if (seen) return point();
  const dialog = $("welcome");
  const sample = dialog.querySelector("svg");
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) {
    sample.setCurrentTime(1.8);
    sample.pauseAnimations();
  }
  dialog.onclose = () => {
    if (dialog.returnValue === "start") return start();
    memory.set(KEY, "seen");
    point();
  };
  dialog.returnValue = "";
  dialog.showModal();
  dialog.querySelector(".primary").focus();
}
